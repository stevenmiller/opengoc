// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading back the bytes an [`crate::Encoder::capturing`] kept. The input is untrusted: every length is checked
//! against the bytes left and an element budget before anything is allocated, nesting is bounded, and a malformed
//! input is an error, never a panic.
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// Why a checkpoint could not be read. Deliberately short: it is shown to players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error(pub &'static str);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// Deepest nesting of collections, options and boxes accepted (the world nests far less).
pub const DEPTH: u32 = 64;
/// Memory the decoded collections may claim in total, counted from their element sizes before allocation.
pub const BUDGET: u64 = 1 << 30;

pub struct Decoder<'a> {
    input: &'a [u8],
    at: usize,
    depth: u32,
    budget: u64,
    /// The static data values, in field order, that replace an omitted [`crate::Section::Data`].
    supply: Option<VecDeque<Box<dyn Any>>>,
}

impl<'a> Decoder<'a> {
    /// A reader of bytes captured with every section kept.
    pub fn new(input: &'a [u8]) -> Self {
        Self { input, at: 0, depth: 0, budget: BUDGET, supply: None }
    }
    /// A reader of bytes captured without the data section: each data field takes the next supplied value, which
    /// must have that field's type.
    pub fn with_supply(input: &'a [u8], supply: Vec<Box<dyn Any>>) -> Self {
        Self { supply: Some(supply.into()), ..Self::new(input) }
    }
    pub fn remaining(&self) -> usize {
        self.input.len() - self.at
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        if n > self.remaining() {
            return Err(Error("Truncated checkpoint"));
        }
        let bytes = &self.input[self.at..self.at + n];
        self.at += n;
        Ok(bytes)
    }
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("exact length"))
    }
    /// A collection length: at most one element per remaining byte, and within the element budget.
    pub fn len<T>(&mut self) -> Result<usize, Error> {
        let n = u64::decode(self)?;
        if n > self.remaining() as u64 {
            return Err(Error("Checkpoint list longer than its data"));
        }
        let cost = n.saturating_mul(std::mem::size_of::<T>().max(1) as u64);
        self.budget = self.budget.checked_sub(cost).ok_or(Error("Checkpoint too large to load"))?;
        Ok(n as usize)
    }
    /// Claims `bytes` of the element budget for memory a hand-written reader is about to allocate.
    pub fn charge(&mut self, bytes: u64) -> Result<(), Error> {
        self.budget = self.budget.checked_sub(bytes).ok_or(Error("Checkpoint too large to load"))?;
        Ok(())
    }
    /// Runs `f` one nesting level deeper.
    pub fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        if self.depth >= DEPTH {
            return Err(Error("Checkpoint nested too deeply"));
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }
    /// A data-section field: the next supplied value. Checkpoints never carry the static data, so a reader without
    /// a supply cannot read one.
    pub fn data<T: 'static>(&mut self) -> Result<T, Error> {
        let v = self.supply.as_mut().and_then(VecDeque::pop_front).ok_or(Error("Missing local data"))?;
        v.downcast::<T>().map(|b| *b).map_err(|_| Error("Wrong local data"))
    }
    /// Every byte read and every supplied value used.
    pub fn finish(self) -> Result<(), Error> {
        if self.remaining() != 0 {
            return Err(Error("Trailing checkpoint data"));
        }
        if self.supply.is_some_and(|q| !q.is_empty()) {
            return Err(Error("Unused local data"));
        }
        Ok(())
    }
}

pub trait Decode: Sized {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error>;
}

/// Reads one complete value: no trailing bytes.
pub fn decode_all<T: Decode>(bytes: &[u8]) -> Result<T, Error> {
    let mut r = Decoder::new(bytes);
    let v = T::decode(&mut r)?;
    r.finish()?;
    Ok(v)
}

macro_rules! number {
    ($($t:ty),*) => { $(impl Decode for $t {
        fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
            Ok(<$t>::from_le_bytes(r.array()?))
        }
    })* };
}
number!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64);
impl Decode for usize {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        usize::try_from(u64::decode(r)?).map_err(|_| Error("Index out of range"))
    }
}
impl Decode for bool {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        match u8::decode(r)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error("A true/false value is not 0 or 1")),
        }
    }
}
impl Decode for String {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        let n = r.len::<u8>()?;
        String::from_utf8(r.take(n)?.to_vec()).map_err(|_| Error("Invalid text"))
    }
}
/// Field names are static text in the world (`"members"`, `"slots.+0x18"` ...). Each distinct name read is kept
/// once for the life of the process, so loading checkpoints again does not grow memory.
impl Decode for &'static str {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        use std::sync::{Mutex, OnceLock};
        static NAMES: OnceLock<Mutex<std::collections::HashSet<&'static str>>> = OnceLock::new();
        let n = r.len::<u8>()?;
        if n > 256 {
            return Err(Error("Field name too long"));
        }
        let text = std::str::from_utf8(r.take(n)?).map_err(|_| Error("Invalid text"))?;
        let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&known) = names.get(text) {
            return Ok(known);
        }
        if names.len() >= 65536 {
            return Err(Error("Too many field names"));
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        names.insert(leaked);
        Ok(leaked)
    }
}
impl<T: Decode> Decode for Box<T> {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        r.nested(|r| T::decode(r).map(Box::new))
    }
}
impl<T: Decode> Decode for std::sync::Arc<T> {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        r.nested(|r| T::decode(r).map(std::sync::Arc::new))
    }
}
impl<T: Decode> Decode for Option<T> {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        if bool::decode(r)? {
            r.nested(|r| T::decode(r).map(Some))
        } else {
            Ok(None)
        }
    }
}
impl<T: Decode> Decode for Vec<T> {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        let n = r.len::<T>()?;
        r.nested(|r| {
            // The length is bounded above, but grow as elements actually arrive.
            let mut v = Vec::with_capacity(n.min(4096));
            for _ in 0..n {
                v.push(T::decode(r)?);
            }
            Ok(v)
        })
    }
}
impl<T: Decode, const N: usize> Decode for [T; N] {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        let v = Vec::<T>::decode(r)?;
        v.try_into().map_err(|_| Error("Wrong fixed length"))
    }
}
impl<K: Decode + Ord, V: Decode> Decode for BTreeMap<K, V> {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        let pairs = Vec::<(K, V)>::decode(r)?;
        let n = pairs.len();
        let map: BTreeMap<K, V> = pairs.into_iter().collect();
        (map.len() == n).then_some(map).ok_or(Error("Repeated key"))
    }
}
impl<K: Decode + Ord> Decode for BTreeSet<K> {
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        let keys = Vec::<K>::decode(r)?;
        let n = keys.len();
        let set: BTreeSet<K> = keys.into_iter().collect();
        (set.len() == n).then_some(set).ok_or(Error("Repeated key"))
    }
}
impl<K, V, H> Decode for HashMap<K, V, H>
where
    K: Decode + Eq + std::hash::Hash,
    V: Decode,
    H: std::hash::BuildHasher + Default,
{
    fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> {
        let pairs = Vec::<(K, V)>::decode(r)?;
        let n = pairs.len();
        let map: HashMap<K, V, H> = pairs.into_iter().collect();
        (map.len() == n).then_some(map).ok_or(Error("Repeated key"))
    }
}

macro_rules! tuple {
    ($($t:ident),*) => {
        impl<$($t: Decode),*> Decode for ($($t,)*) {
            fn decode(r: &mut Decoder<'_>) -> Result<Self, Error> { Ok(($($t::decode(r)?,)*)) }
        }
    };
}
tuple!(A, B);
tuple!(A, B, C);
tuple!(A, B, C, D);
tuple!(A, B, C, D, E);
tuple!(A, B, C, D, E, F);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Encode, Encoder, Section};

    fn bytes<T: Encode>(v: &T) -> Vec<u8> {
        let mut out = Encoder::capturing(false);
        v.encode(&mut out);
        out.finish_with_bytes().1
    }

    #[test]
    fn round_trips_and_rejects_damage() {
        let v: (Vec<Option<u16>>, BTreeMap<u8, String>, [i32; 3], bool) =
            (vec![Some(7), None], BTreeMap::from([(2, "ab".into()), (5, String::new())]), [-1, 0, 9], true);
        let b = bytes(&v);
        assert_eq!(decode_all::<(Vec<Option<u16>>, BTreeMap<u8, String>, [i32; 3], bool)>(&b).unwrap(), v);
        // Every truncation and a trailing byte fail without panicking.
        for n in 0..b.len() {
            assert!(decode_all::<(Vec<Option<u16>>, BTreeMap<u8, String>, [i32; 3], bool)>(&b[..n]).is_err());
        }
        let mut long = b.clone();
        long.push(0);
        assert!(decode_all::<(Vec<Option<u16>>, BTreeMap<u8, String>, [i32; 3], bool)>(&long).is_err());
        // A flag other than 0 / 1.
        let mut bad = b.clone();
        *bad.last_mut().unwrap() = 2;
        assert!(decode_all::<(Vec<Option<u16>>, BTreeMap<u8, String>, [i32; 3], bool)>(&bad).is_err());
    }

    #[test]
    fn huge_lengths_fail_before_allocating() {
        let mut b = u64::MAX.to_le_bytes().to_vec();
        assert_eq!(decode_all::<Vec<u64>>(&b), Err(Error("Checkpoint list longer than its data")));
        // A length that fits the bytes but not the budget of element memory.
        b = 64u64.to_le_bytes().to_vec();
        b.extend([0u8; 64]);
        let mut r = Decoder::new(&b);
        r.budget = 63 * 8;
        assert!(Vec::<u64>::decode(&mut r).is_err());
        // Deep nesting.
        let mut deep = Vec::new();
        for _ in 0..=DEPTH {
            deep.push(1u8);
        }
        deep.push(0);
        type Deep = Option<Box<Option<Box<Option<u8>>>>>;
        let _ = decode_all::<Deep>(&deep);
        let mut r = Decoder::new(&deep);
        r.depth = DEPTH;
        assert!(Option::<u8>::decode(&mut r).is_err());
    }

    #[test]
    fn omitted_data_comes_from_the_supply() {
        let mut out = Encoder::capturing(true);
        5u8.encode(&mut out);
        out.section(Section::Data, |o| 99u32.encode(o));
        6u8.encode(&mut out);
        let (_, b) = out.finish_with_bytes();
        assert_eq!(b, [5, 6]);
        let mut r = Decoder::with_supply(&b, vec![Box::new(99u32)]);
        assert_eq!(u8::decode(&mut r).unwrap(), 5);
        assert_eq!(r.data::<u32>().unwrap(), 99);
        assert_eq!(u8::decode(&mut r).unwrap(), 6);
        r.finish().unwrap();
        let mut r = Decoder::with_supply(&b, vec![Box::new(1u16)]);
        u8::decode(&mut r).unwrap();
        assert!(r.data::<u32>().is_err());
    }
}
