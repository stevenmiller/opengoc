// SPDX-License-Identifier: GPL-3.0-or-later
//! Versioned boundary fingerprints, and the lossless multiplayer checkpoint bytes made by the same field walk.
//! Neither is a save encoder; never normalise live state.
pub use canonical_derive::Encode;
mod decode;
pub use decode::{decode_all, Decode, Decoder, Error};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const SCHEMA: u32 = 1;
pub const NAMES: [&str; 8] = [
    "schedule", "world", "objects", "gangs", "city", "random", "ticks", "data",
];
pub type Hash = [u8; 32];
pub type Sections = [Hash; NAMES.len()];

#[derive(Clone, Copy)]
pub enum Section {
    Schedule,
    World,
    Objects,
    Gangs,
    City,
    Random,
    Ticks,
    Data,
}

pub struct Encoder {
    section: Section,
    streams: [Sha256; NAMES.len()],
    /// The bytes fed, in order, when capturing a checkpoint ([`Encoder::capturing`]).
    capture: Option<Vec<u8>>,
    /// Leave the static data section out of the captured bytes; [`Decoder`] takes it from the local copy.
    omit_data: bool,
}

impl Encoder {
    pub fn new() -> Self {
        Self {
            section: Section::Schedule,
            streams: std::array::from_fn(|n| {
                Sha256::new()
                    .chain_update(SCHEMA.to_le_bytes())
                    .chain_update([n as u8])
            }),
            capture: None,
            omit_data: false,
        }
    }
    /// An encoder that also keeps the bytes it hashes. With `omit_data` the [`Section::Data`] bytes are hashed but
    /// not kept: a checkpoint carries no static tables, and the reader supplies them from its own installation.
    pub fn capturing(omit_data: bool) -> Self {
        Self { capture: Some(Vec::new()), omit_data, ..Self::new() }
    }
    pub fn section(&mut self, section: Section, write: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(&mut self.section, section);
        write(self);
        self.section = old;
    }
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.streams[self.section as usize].update(bytes);
        if let Some(out) = &mut self.capture {
            if !(self.omit_data && matches!(self.section, Section::Data)) {
                out.extend_from_slice(bytes);
            }
        }
    }
    pub fn finish(self) -> Sections {
        self.streams.map(|s| s.finalize().into())
    }
    /// The digest and the captured bytes (empty unless [`Encoder::capturing`]).
    pub fn finish_with_bytes(mut self) -> (Sections, Vec<u8>) {
        let bytes = self.capture.take().unwrap_or_default();
        (self.finish(), bytes)
    }
}
pub fn hash(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}
pub fn differences(a: &Sections, b: &Sections) -> Vec<&'static str> {
    NAMES
        .into_iter()
        .enumerate()
        .filter_map(|(i, name)| (a[i] != b[i]).then_some(name))
        .collect()
}

pub trait Encode {
    fn encode(&self, out: &mut Encoder);
}

macro_rules! number {
    ($($t:ty),*) => { $(impl Encode for $t {
        fn encode(&self, out: &mut Encoder) { out.bytes(&self.to_le_bytes()); }
    })* };
}
number!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64);
impl Encode for usize {
    fn encode(&self, out: &mut Encoder) {
        (*self as u64).encode(out);
    }
}
impl Encode for bool {
    fn encode(&self, out: &mut Encoder) {
        (*self as u8).encode(out);
    }
}
impl Encode for str {
    fn encode(&self, out: &mut Encoder) {
        self.len().encode(out);
        out.bytes(self.as_bytes());
    }
}
impl Encode for String {
    fn encode(&self, out: &mut Encoder) {
        self.as_str().encode(out);
    }
}
impl<T: Encode + ?Sized> Encode for &T {
    fn encode(&self, out: &mut Encoder) {
        (**self).encode(out);
    }
}
impl<T: Encode + ?Sized> Encode for Box<T> {
    fn encode(&self, out: &mut Encoder) {
        (**self).encode(out);
    }
}
impl<T: Encode + ?Sized> Encode for std::sync::Arc<T> {
    fn encode(&self, out: &mut Encoder) {
        (**self).encode(out);
    }
}
impl<T: Encode> Encode for Option<T> {
    fn encode(&self, out: &mut Encoder) {
        self.is_some().encode(out);
        if let Some(v) = self {
            v.encode(out);
        }
    }
}
impl<T: Encode> Encode for [T] {
    fn encode(&self, out: &mut Encoder) {
        self.len().encode(out);
        for v in self {
            v.encode(out);
        }
    }
}
impl<T: Encode, const N: usize> Encode for [T; N] {
    fn encode(&self, out: &mut Encoder) {
        self.as_slice().encode(out);
    }
}
impl<T: Encode> Encode for Vec<T> {
    fn encode(&self, out: &mut Encoder) {
        self.as_slice().encode(out);
    }
}
impl<K: Encode, V: Encode> Encode for BTreeMap<K, V> {
    fn encode(&self, out: &mut Encoder) {
        self.len().encode(out);
        for pair in self {
            pair.encode(out);
        }
    }
}
impl<K: Encode> Encode for BTreeSet<K> {
    fn encode(&self, out: &mut Encoder) {
        self.len().encode(out);
        for key in self {
            key.encode(out);
        }
    }
}
impl<K: Encode + Ord, V: Encode, H> Encode for HashMap<K, V, H> {
    fn encode(&self, out: &mut Encoder) {
        let mut entries: Vec<_> = self.iter().collect();
        entries.sort_unstable_by_key(|(k, _)| *k);
        entries.encode(out);
    }
}

macro_rules! tuple {
    ($($t:ident:$n:tt),*) => {
        impl<$($t: Encode),*> Encode for ($($t,)*) {
            fn encode(&self, out: &mut Encoder) { $(self.$n.encode(out);)* }
        }
    };
}
tuple!(A:0,B:1);
tuple!(A:0,B:1,C:2);
tuple!(A:0,B:1,C:2,D:3);
tuple!(A:0,B:1,C:2,D:3,E:4);
tuple!(A:0,B:1,C:2,D:3,E:4,F:5);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_are_sorted_but_lists_are_not() {
        let digest = |v: HashMap<u32, Vec<u8>>| {
            let mut out = Encoder::new();
            out.section(Section::City, |e| v.encode(e));
            out.finish()
        };
        let a = digest(HashMap::from([(3, vec![1, 2]), (2, vec![])]));
        assert_eq!(a, digest(HashMap::from([(2, vec![]), (3, vec![1, 2])])));
        let b = digest(HashMap::from([(3, vec![2, 1]), (2, vec![])]));
        assert_eq!(differences(&a, &b), ["city"]);
    }
}
