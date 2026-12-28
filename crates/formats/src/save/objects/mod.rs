// SPDX-License-Identifier: GPL-3.0-or-later
//! Object-list chunks of the save: 5, 6–10, 14, 15, 22 (docs/formats/save_objects.md); their references
//! (chunk 12) are in [`crate::save::refs`].
//!
//! The game saves its world as C++ objects: every class has a load method (vtable slot `+0x14`) that first calls
//! the load method of its base class and then reads its own fields in a fixed order. The Rust types mirror that:
//! one struct per load method, holding its base class first (`base`) and then its own fields in read order.
//! Fields keep the type they are stored with; fields are named `f_<offset>` after the field offset in the game
//! object, and each field's doc says what is known of it (open ones are marked in their own doc). Bytes that
//! the game splits into bit fields are kept as read
//! (`bits_<offset>` = the object field the bits go to).

pub mod vehicle;
pub mod chunks;
pub mod person;
pub(crate) mod write;

pub(crate) use write::Wr;

use crate::cur::Cur;
use crate::{Error, Result};

/// Reading one value the way the game's load methods do (little-endian, no padding).
pub(crate) trait Rd: Sized {
    fn rd(c: &mut Cur) -> Result<Self>;
}

impl Rd for u8 {
    fn rd(c: &mut Cur) -> Result<Self> {
        c.u8()
    }
}
impl Rd for u16 {
    fn rd(c: &mut Cur) -> Result<Self> {
        c.u16()
    }
}
impl Rd for i16 {
    fn rd(c: &mut Cur) -> Result<Self> {
        c.i16()
    }
}
impl Rd for u32 {
    fn rd(c: &mut Cur) -> Result<Self> {
        c.u32()
    }
}
impl<const N: usize> Rd for [u8; N] {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(c.take(N)?.try_into().unwrap())
    }
}
/// `u32 count; count × T` — the common list form (`if (0 < count) do { new; load } while`).
impl<T: Rd> Rd for Vec<T> {
    fn rd(c: &mut Cur) -> Result<Self> {
        let n = c.count32()?;
        (0..n).map(|_| T::rd(c)).collect()
    }
}
/// `u32 present; if present != 0: T` — an optional sub-object (the game only tests for non-zero).
impl<T: Rd> Rd for Option<T> {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(if c.u32()? != 0 { Some(T::rd(c)?) } else { None })
    }
}
impl<T: Rd> Rd for Box<T> {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(Box::new(T::rd(c)?))
    }
}

/// Which set of load methods wrote the data: saved games use vtable slot `+0x14` (loader `0x657D90`),
/// scenarios, multiplayer scenarios and tutorials slot `+0x20` (loader `0x450F80`), an older layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Save,
    Scenario,
}

thread_local! {
    static FORMAT: std::cell::Cell<Format> = const { std::cell::Cell::new(Format::Save) };
}

pub(crate) fn format() -> Format {
    FORMAT.with(|f| f.get())
}

/// Runs `f` with the readers set to `fmt` (restored afterwards).
pub(crate) fn with_format<T>(fmt: Format, f: impl FnOnce() -> T) -> T {
    let old = FORMAT.with(|c| c.replace(fmt));
    let r = f();
    FORMAT.with(|c| c.set(old));
    r
}

/// A field stored only by the saved-game load methods (`None` in scenarios).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct SaveOnly<T>(pub Option<T>);
impl<T: Rd> Rd for SaveOnly<T> {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(SaveOnly(if format() == Format::Save { Some(T::rd(c)?) } else { None }))
    }
}

/// A field stored only by the scenario load methods (`None` in saved games).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenOnly<T>(pub Option<T>);
impl<T: Rd> Rd for ScenOnly<T> {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(ScenOnly(if format() == Format::Scenario { Some(T::rd(c)?) } else { None }))
    }
}

/// A field stored as `u32` in saved games and as `u16` in scenarios.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Wide(pub u32);
impl Rd for Wide {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(Wide(if format() == Format::Save { c.u32()? } else { c.u16()? as u32 }))
    }
}

/// The most gangs a Fan game may have (`sim::gang_slots::MAX_GANGS`; docs/fan_eight_gangs.md).
pub const MAX_GANGS: usize = 8;
/// The gang slots of the original's records (`sim::gang_slots::ORIGINAL_GANGS`).
pub const ORIGINAL_GANGS: usize = 4;
/// The fewest gangs a Fan game may have (owner answer 1, docs/fan_eight_gangs.md; run 82 ab).
pub const MIN_GANGS: usize = 2;

/// One byte per gang (run 82 w, Fan "up to 8 gangs" step 3): the original's `+g` byte arrays of four (actor
/// hostility / fear / attitude `+0x18 / +0x1C / +0x20`, civilian seen `+0x5C`, the gang's stances `+0x4BB..`), held
/// [`MAX_GANGS`] wide in memory. The original layouts store the first four bytes; the bytes of gangs 4..7 are
/// always 0 in a game of four gangs (the writer debug-checks it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[derive(canonical::Encode)]
pub struct GangBytes(pub [u8; MAX_GANGS]);
impl GangBytes {
    pub const ZERO: GangBytes = GangBytes([0; MAX_GANGS]);
    /// The original's four bytes, gangs 0..3 (the old `u32` method: every reader written for four gangs keeps
    /// reading exactly four; a site that is widened reads [`GangBytes::bytes`] or indexes `v[g]`).
    #[inline]
    pub const fn to_le_bytes(self) -> [u8; ORIGINAL_GANGS] {
        self.orig4()
    }
    /// Every gang's byte, gang 0 first.
    #[inline]
    pub const fn bytes(self) -> [u8; MAX_GANGS] {
        self.0
    }
    /// From the first `N` gangs' bytes (`N` ≤ [`MAX_GANGS`]; the rest 0).
    #[inline]
    pub fn from_le_bytes<const N: usize>(b: [u8; N]) -> GangBytes {
        let mut o = [0; MAX_GANGS];
        o[..N].copy_from_slice(&b);
        GangBytes(o)
    }
    /// The bytes of gangs 0..3 only: for the sites that are still four wide (docs/fan_eight_gangs.md step 2 names
    /// and widens them; grep `orig4`).
    #[inline]
    pub const fn orig4(self) -> [u8; ORIGINAL_GANGS] {
        [self.0[0], self.0[1], self.0[2], self.0[3]]
    }
    /// The original's four bytes as its little-endian `u32` (gang 0 in the low byte).
    #[inline]
    pub const fn low_u32(self) -> u32 {
        u32::from_le_bytes([self.0[0], self.0[1], self.0[2], self.0[3]])
    }
    /// From the original's `u32` (gangs 0..3).
    #[inline]
    pub const fn from_u32(v: u32) -> GangBytes {
        let b = v.to_le_bytes();
        GangBytes([b[0], b[1], b[2], b[3], 0, 0, 0, 0])
    }
    /// The columns a weekly drift without the world goes over (run 82 y): the original's four, or up to the last
    /// gang byte that holds anything in `words` (in a game of up to four gangs gangs 4..7 are always 0, so this is 4).
    pub fn used(words: &[GangBytes]) -> usize {
        let mut n = ORIGINAL_GANGS;
        for w in words {
            if let Some(p) = w.0.iter().rposition(|&b| b != 0) {
                n = n.max(p + 1);
            }
        }
        n
    }
    /// Every gang's byte set to `v` (the original's `0x7F7F7F7F`-style fills cover gangs 0..3 only: use
    /// [`GangBytes::from_u32`] for those).
    #[inline]
    pub const fn splat(v: u8) -> GangBytes {
        GangBytes([v; MAX_GANGS])
    }
}
impl std::ops::Index<usize> for GangBytes {
    type Output = u8;
    #[inline]
    fn index(&self, g: usize) -> &u8 {
        &self.0[g]
    }
}
impl std::ops::IndexMut<usize> for GangBytes {
    #[inline]
    fn index_mut(&mut self, g: usize) -> &mut u8 {
        &mut self.0[g]
    }
}
/// Hex as the original's `u32` (gang 0 in the low byte); with bytes past gang 3 as the whole little-endian u64.
impl std::fmt::LowerHex for GangBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let v = u64::from_le_bytes(self.0);
        if v >> 32 == 0 { std::fmt::LowerHex::fmt(&(v as u32), f) } else { std::fmt::LowerHex::fmt(&v, f) }
    }
}
impl std::fmt::UpperHex for GangBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let v = u64::from_le_bytes(self.0);
        if v >> 32 == 0 { std::fmt::UpperHex::fmt(&(v as u32), f) } else { std::fmt::UpperHex::fmt(&v, f) }
    }
}
/// Equal to the original's `u32` when gangs 4..7 are 0.
impl PartialEq<u32> for GangBytes {
    fn eq(&self, v: &u32) -> bool {
        *self == GangBytes::from_u32(*v)
    }
}
impl From<u32> for GangBytes {
    fn from(v: u32) -> GangBytes {
        GangBytes::from_u32(v)
    }
}
impl Rd for GangBytes {
    fn rd(c: &mut Cur) -> Result<Self> {
        let n = crate::save::gang_width();
        if n == ORIGINAL_GANGS {
            Ok(GangBytes::from_u32(c.u32()?))
        } else {
            let mut o = [0; MAX_GANGS];
            for b in o.iter_mut().take(n) {
                *b = c.u8()?;
            }
            Ok(GangBytes(o))
        }
    }
}

/// A per-gang table of `N / MAX_GANGS` bytes per gang (run 82 y, Fan "up to 8 gangs"): the original's tables of
/// four gangs (`+0x594`-style `4 × i32`, the FBI's `+0x170` `4 × 8` bytes, …) held [`MAX_GANGS`] wide in memory
/// (`N` = the 8-gang size). Dereferences to the whole `[u8; N]`, so `t[4 * g..4 * g + 4]` reaches every gang. Saved
/// [`crate::save::gang_width`] entries: the original's first half in every file of up to four gangs.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[derive(canonical::Encode)]
pub struct GangTable<const N: usize>(pub [u8; N]);
impl<const N: usize> GangTable<N> {
    /// Bytes per gang.
    pub const PER: usize = N / MAX_GANGS;
    /// The original's four gangs' bytes.
    pub fn orig(&self) -> &[u8] {
        &self.0[..Self::PER * ORIGINAL_GANGS]
    }
    /// The bytes a save of the current [`crate::save::gang_width`] holds.
    pub fn saved(&self) -> &[u8] {
        let n = crate::save::gang_width();
        debug_assert!(n > ORIGINAL_GANGS || self.0[Self::PER * n..].iter().all(|&b| b == 0), "per-gang table entries of gangs 4..7 do not fit the original layouts");
        &self.0[..Self::PER * n]
    }
    /// From the first gangs' bytes (the rest 0).
    pub fn from_slice(b: &[u8]) -> Self {
        let mut o = [0; N];
        o[..b.len()].copy_from_slice(b);
        GangTable(o)
    }
}
impl<const N: usize> Default for GangTable<N> {
    fn default() -> Self {
        GangTable([0; N])
    }
}
impl<const N: usize> std::fmt::Debug for GangTable<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let end = self.0.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1).max(Self::PER * ORIGINAL_GANGS);
        std::fmt::Debug::fmt(&self.0[..end], f)
    }
}
impl<const N: usize> std::ops::Deref for GangTable<N> {
    type Target = [u8; N];
    fn deref(&self) -> &[u8; N] {
        &self.0
    }
}
impl<const N: usize> std::ops::DerefMut for GangTable<N> {
    fn deref_mut(&mut self) -> &mut [u8; N] {
        &mut self.0
    }
}
impl<const N: usize> Rd for GangTable<N> {
    fn rd(c: &mut Cur) -> Result<Self> {
        let n = Self::PER * crate::save::gang_width();
        Ok(GangTable::from_slice(c.take(n)?))
    }
}

/// One `i32` per gang (run 82 y): gang `+0x594` (`Gang_ai_power`), four in the original layouts, [`MAX_GANGS`] wide
/// in memory and in a Fan V2 file of more gangs ([`crate::save::gang_width`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[derive(canonical::Encode)]
pub struct GangWords(pub [i32; MAX_GANGS]);
impl GangWords {
    /// The original's 16 bytes (gangs 0..3, little-endian i32 each).
    pub fn orig_bytes(&self) -> [u8; 16] {
        let mut o = [0; 16];
        for k in 0..ORIGINAL_GANGS {
            o[4 * k..4 * k + 4].copy_from_slice(&self.0[k].to_le_bytes());
        }
        o
    }
}
impl Rd for GangWords {
    fn rd(c: &mut Cur) -> Result<Self> {
        let mut o = [0; MAX_GANGS];
        for v in o.iter_mut().take(crate::save::gang_width()) {
            *v = c.u32()? as i32;
        }
        Ok(GangWords(o))
    }
}

/// A tile coordinate of a saved record (run 82 b, Fan large city step 4): a byte in the original layouts, u16 in the
/// Fan V2 layout ([`crate::save::wide`]). The value in memory is the u16 (a large city's tiles go past 255).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[derive(canonical::Encode)]
pub struct Coord(pub u16);
impl Rd for Coord {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(Coord(c.pos()?))
    }
}
impl From<Coord> for i32 {
    fn from(v: Coord) -> i32 {
        i32::from(v.0)
    }
}
impl From<Coord> for u16 {
    fn from(v: Coord) -> u16 {
        v.0
    }
}
impl std::fmt::Display for Coord {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl From<Coord> for u32 {
    fn from(v: Coord) -> u32 {
        u32::from(v.0)
    }
}
impl From<Coord> for usize {
    fn from(v: Coord) -> usize {
        usize::from(v.0)
    }
}
/// A tile column / row as the i16 of a map position (a tile coordinate is below 32 768 on any city).
impl From<Coord> for i16 {
    fn from(v: Coord) -> i16 {
        v.0 as i16
    }
}

/// [`Coord`] of a field whose byte 0xFF means "none" (the vehicle tile slots): [`crate::save::POS_NONE`] (0xFFFF) in
/// memory, so a large city's column 255 is a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[derive(canonical::Encode)]
pub struct CoordOr(pub u16);
impl Default for CoordOr {
    fn default() -> CoordOr {
        CoordOr(crate::save::POS_NONE)
    }
}
impl CoordOr {
    pub const NONE: CoordOr = CoordOr(crate::save::POS_NONE);
    pub const fn is_none(self) -> bool {
        self.0 == crate::save::POS_NONE
    }
}
impl From<CoordOr> for i32 {
    fn from(v: CoordOr) -> i32 {
        i32::from(v.0)
    }
}
impl From<CoordOr> for usize {
    fn from(v: CoordOr) -> usize {
        usize::from(v.0)
    }
}
impl Rd for CoordOr {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(CoordOr(c.pos_none()?))
    }
}

thread_local! {
    static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Runs a recursive reader with a nesting limit, so that corrupt data fails instead of overflowing the stack.
pub(crate) fn nested<T>(c: &mut Cur, f: impl FnOnce(&mut Cur) -> Result<T>) -> Result<T> {
    let d = DEPTH.with(|d| d.get());
    if d >= 64 {
        return Err(Error::Invalid(format!("{}: objects nested too deeply at byte {}", c.what, c.p)));
    }
    DEPTH.with(|x| x.set(d + 1));
    let r = f(c);
    DEPTH.with(|x| x.set(d));
    r
}

/// `N` values of `T` stored one after another (a fixed-size array in the object).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Fixed<T, const N: usize>(pub Vec<T>);
impl<T: Rd, const N: usize> Rd for Fixed<T, N> {
    fn rd(c: &mut Cur) -> Result<Self> {
        Ok(Fixed((0..N).map(|_| T::rd(c)).collect::<Result<_>>()?))
    }
}

/// Declares a struct whose fields are read one after another, in the order written.
macro_rules! record {
    ($(#[$m:meta])* pub struct $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name { $($(#[$fm])* pub $f: $t,)* }
        impl $crate::save::objects::Rd for $name {
            fn rd(c: &mut $crate::cur::Cur) -> $crate::Result<Self> {
                Ok(Self { $($f: <$t as $crate::save::objects::Rd>::rd(c)?,)* })
            }
        }
        impl $crate::save::objects::Wr for $name {
            fn wr(&self, w: &mut Vec<u8>) {
                $(<$t as $crate::save::objects::Wr>::wr(&self.$f, w);)*
            }
        }
    };
}
pub(crate) use record;

pub(crate) fn bad(c: &Cur, what: &str, v: u32) -> Error {
    Error::Invalid(format!("{}: unknown {what} {v:#x} at byte {}", c.what, c.p.saturating_sub(1)))
}

record! {
    /// A map position, loader `0x6062F0` (6 bytes). Used for every object's own position and for targets.
    #[derive(canonical::Encode)]
    pub struct Pos {
        /// Tile column (`-1` = not on the map).
        x: i16,
        /// Tile row (`-1` = not on the map).
        y: i16,
        /// `+4` sub-tile x inside the tile (0x30 = the centre; `sim::behaviour::Pos::sx`).
        f_4: u8,
        /// `+5` sub-tile y (`Pos::sy`).
        f_5: u8,
    }
}

/// `u32 w; u32 h; u32 n; u8 data[n]`, loader `0x4120B0` (a 2-D bit array; the same function stores the
/// used-name bitmaps of chunk 4). Object layout: `+0` data pointer, `+4` w, `+8` h, `+C` n.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct BitGrid {
    pub w: u32,
    pub h: u32,
    pub data: GridBytes,
}
impl Rd for BitGrid {
    fn rd(c: &mut Cur) -> Result<Self> {
        let w = c.u32()?;
        let h = c.u32()?;
        let n = c.u32()? as usize;
        Ok(BitGrid { w, h, data: c.take(n)?.to_vec().into() })
    }
}

/// The bytes of a [`BitGrid`], shared between clones until one is written (run 82 r: a person's load copied his
/// order's grids and his store compared them, 2 × 16 KB per gangster tick on a Huge city; now a clone is a count and
/// an unchanged grid compares by its pointer). Reads go through `Deref` to the `Vec`; a write (`DerefMut`) copies the
/// bytes first when another clone still holds them (`Arc::make_mut`), so every clone keeps its own value as before.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(canonical::Encode)]
pub struct GridBytes(std::sync::Arc<Vec<u8>>);

impl GridBytes {
    /// The bytes as an owned `Vec` (a copy when shared).
    pub fn into_vec(self) -> Vec<u8> {
        std::sync::Arc::try_unwrap(self.0).unwrap_or_else(|a| (*a).clone())
    }

    /// Whether `a` and `b` hold the same allocation (then they are equal).
    pub fn same(a: &GridBytes, b: &GridBytes) -> bool {
        std::sync::Arc::ptr_eq(&a.0, &b.0)
    }
}

impl std::ops::Deref for GridBytes {
    type Target = Vec<u8>;
    fn deref(&self) -> &Vec<u8> {
        &self.0
    }
}

impl std::ops::DerefMut for GridBytes {
    fn deref_mut(&mut self) -> &mut Vec<u8> {
        std::sync::Arc::make_mut(&mut self.0)
    }
}

impl From<Vec<u8>> for GridBytes {
    fn from(v: Vec<u8>) -> GridBytes {
        GridBytes(std::sync::Arc::new(v))
    }
}

impl std::fmt::Debug for GridBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<'a> IntoIterator for &'a GridBytes {
    type Item = &'a u8;
    type IntoIter = std::slice::Iter<'a, u8>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut GridBytes {
    type Item = &'a mut u8;
    type IntoIter = std::slice::IterMut<'a, u8>;
    fn into_iter(self) -> Self::IntoIter {
        std::sync::Arc::make_mut(&mut self.0).iter_mut()
    }
}

#[cfg(test)]
mod grid_bytes_tests {
    use super::{BitGrid, GridBytes};

    /// Run 82 r: a clone shares the bytes until one of them is written; then each keeps its own value.
    #[test]
    fn clones_share_until_written() {
        let a = BitGrid { w: 8, h: 2, data: vec![1u8, 2].into() };
        let mut b = a.clone();
        assert!(GridBytes::same(&a.data, &b.data));
        assert_eq!(a, b);
        b.data[1] = 5;
        assert!(!GridBytes::same(&a.data, &b.data));
        assert_eq!(*a.data, vec![1, 2]);
        assert_eq!(*b.data, vec![1, 5]);
        assert_ne!(a, b);
        let mut c = a.clone();
        for x in &mut c.data {
            *x = 0;
        }
        assert_eq!(*a.data, vec![1, 2]);
        assert_eq!(c.data.into_vec(), vec![0, 0]);
    }
}

impl FromIterator<u8> for GridBytes {
    fn from_iter<I: IntoIterator<Item = u8>>(it: I) -> GridBytes {
        GridBytes::from(it.into_iter().collect::<Vec<u8>>())
    }
}

impl PartialEq<Vec<u8>> for GridBytes {
    fn eq(&self, o: &Vec<u8>) -> bool {
        *self.0 == *o
    }
}

/// `u32 n; u8 data[n]` (a raw buffer; `n == 0` = no buffer).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Blob(pub Vec<u8>);
impl Rd for Blob {
    fn rd(c: &mut Cur) -> Result<Self> {
        let n = c.count32()?;
        Ok(Blob(c.take(n)?.to_vec()))
    }
}

record! {
    /// Root of all map objects (class ctor `0x712580`, vtable `0x7815A8`), load `0x7126D0`.
    #[derive(canonical::Encode)]
    pub struct Entity {
        /// `+0x0E` facing direction (e.g. the rubble piles' 0..3, `sim::damage_looks`; set to 0 for a new police chief, `sim::chief_die`).
        f_0e: u8,
        /// `+0x10` the facing drawn in the flipped street view: `StreetDraw_object` 0x5C8F80 takes `+0x10` instead of
        /// `+0x0E` when the view is flipped; the object code keeps it in step with `+0x0E` (e.g. `(dirs / 2 +
        /// facing) % dirs` in 0x548BB0, `(dirs − facing) % dirs` in 0x7113E0, 0 for projectiles 0x721DD0).
        f_10: u8,
        /// `+0x0F` animation frame (a stop goal is checked only on frame 0, `sim::tick` goals).
        f_0f: u8,
        /// `+0x0C` look / sprite base (constructors set 6, 0xF, 0x14 …; people: `looks[rand() % n] << 2` from
        /// `Body_reroll` 0x666CC0, the rubble pile 0x1F).
        f_0c: u16,
        /// `+0x11` the person's action / animation byte (debug panel "Action = …"; 2 after the weeklies,
        /// `sim::objects_week::week_anim`).
        f_11: u8,
        /// `+0x0A` class type id (the same id as the type byte of the object lists).
        kind: u8,
        /// `+0x04` position.
        pos: Pos,
    }
}

#[cfg(test)]
mod tests {
    use super::chunks::*;

    /// Every installed object chunk parses exactly (all failures listed at once).
    #[test]
    fn object_chunks_parse() {
        let Some(g) = crate::test_game_dir() else { return };
        let mut errors = Vec::new();
        let mut n = 0;
        for dir in ["Saved Games", "Scenarios", "Multiplayer Scenarios", "Tutorials"] {
            let Ok(rd) = std::fs::read_dir(g.path(dir)) else { continue };
            for e in rd {
                let p = e.unwrap().path();
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                if !p.is_file() || (dir == "Tutorials" && !name.to_lowercase().ends_with(".dat")) {
                    continue;
                }
                n += 1;
                let raw = crate::chunks::load_packed(&std::fs::read(&p).unwrap()).unwrap();
                let get = |id: u8| raw.iter().find(|c| c.id == id).unwrap().data.as_slice();
                let fmt = if dir == "Saved Games" || dir == "Tutorials" { super::Format::Save } else { super::Format::Scenario };
                let mut check = |id: u8, r: crate::Result<()>| {
                    if let Err(e) = r {
                        errors.push(format!("{dir}/{name} chunk {id}: {e}"));
                    }
                };
                check(5, super::with_format(fmt, || whole::<Chunk5>(get(5), "save chunk 5", 5).map(|_| ())));
                check(6, super::with_format(fmt, || whole::<Chunk6>(get(6), "save chunk 6", 6).map(|_| ())));
                check(7, super::with_format(fmt, || whole::<ChunkGang>(get(7), "save chunk 7", 7).map(|_| ())));
                check(8, super::with_format(fmt, || whole::<ChunkGang>(get(8), "save chunk 8", 8).map(|_| ())));
                check(9, super::with_format(fmt, || whole::<Chunk9>(get(9), "save chunk 9", 9).map(|_| ())));
                check(10, super::with_format(fmt, || whole::<Chunk10>(get(10), "save chunk 10", 10).map(|_| ())));
                check(14, super::with_format(fmt, || whole::<Chunk14>(get(14), "save chunk 14", 14).map(|_| ())));
                check(15, super::with_format(fmt, || whole::<Chunk15>(get(15), "save chunk 15", 15).map(|_| ())));
                check(22, super::with_format(fmt, || whole::<Chunk22>(get(22), "save chunk 22", 22).map(|_| ())));
            }
        }
        eprintln!("checked object chunks in {n} state files");
        assert!(errors.is_empty(), "{} failures:\n{}", errors.len(), errors.join("\n"));
    }

    /// Scratch helper: writes every chunk of every state file to `$DUMP_CHUNKS/<dir>_<file>.<id>`.
    #[test]
    #[ignore]
    fn dump_chunks() {
        let Some(out) = std::env::var_os("DUMP_CHUNKS") else { return };
        let Some(g) = crate::test_game_dir() else { return };
        for dir in ["Saved Games", "Scenarios", "Multiplayer Scenarios", "Tutorials"] {
            for e in std::fs::read_dir(g.path(dir)).unwrap() {
                let p = e.unwrap().path();
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                if !p.is_file() || (dir == "Tutorials" && !name.to_lowercase().ends_with(".dat")) {
                    continue;
                }
                for c in crate::chunks::load_packed(&std::fs::read(&p).unwrap()).unwrap() {
                    let f = std::path::Path::new(&out).join(format!("{}_{}.{}", dir.replace(' ', ""), name, c.id));
                    std::fs::write(f, &c.data).unwrap();
                }
            }
        }
    }
}

#[cfg(test)]
mod debug {
    use super::chunks::*;

    /// Debugging aid: compares the read offsets of the Rust parser with an emulator trace (`$EMU_TRACE_DIR/t<chunk>.tsv`,
    /// first column = chunk offset of every read the game made) for `Week 25.011`.
    #[test]
    #[ignore]
    fn compare_with_emulator() {
        let Some(dir) = std::env::var_os("EMU_TRACE_DIR") else { return };
        let Some(g) = crate::test_game_dir() else { return };
        let file = std::env::var("EMU_FILE").unwrap_or("Saved Games/Week 25.011".into());
        let raw = crate::chunks::load_packed(&std::fs::read(g.path(&file)).unwrap()).unwrap();
        for id in [5u8, 6, 7, 8, 9, 10, 14, 15, 22] {
            let p = std::path::Path::new(&dir).join(format!("t{id}.tsv"));
            let Ok(t) = std::fs::read_to_string(&p) else { continue };
            let emu: std::collections::BTreeSet<usize> = t.lines().filter_map(|l| l.split('\t').next()?.parse().ok()).collect();
            let data = raw.iter().find(|c| c.id == id).unwrap().data.as_slice();
            crate::cur::TRACE.with(|t| *t.borrow_mut() = Some(Vec::new()));
            let fmt = if file.starts_with("Saved") || file.starts_with("Tutorials") { super::Format::Save } else { super::Format::Scenario };
            let r = super::with_format(fmt, || match id {
                5 => whole::<Chunk5>(data, "c5", 5).map(|_| ()),
                6 => whole::<Chunk6>(data, "c6", 6).map(|_| ()),
                7 | 8 => whole::<ChunkGang>(data, "c78", id).map(|_| ()),
                9 => whole::<Chunk9>(data, "c9", 9).map(|_| ()),
                10 => whole::<Chunk10>(data, "c10", 10).map(|_| ()),
                14 => whole::<Chunk14>(data, "c14", 14).map(|_| ()),
                15 => whole::<Chunk15>(data, "c15", 15).map(|_| ()),
                _ => whole::<Chunk22>(data, "c22", 22).map(|_| ()),
            });
            let mine = crate::cur::TRACE.with(|t| t.borrow_mut().take().unwrap());
            match mine.iter().position(|o| !emu.contains(o)) {
                Some(i) => {
                    let prev: Vec<_> = mine[i.saturating_sub(8)..=i].to_vec();
                    let near: Vec<_> = emu.range(prev[0]..prev[prev.len() - 1] + 8).collect();
                    eprintln!("chunk {id}: first bad read at {} (mine {prev:?}; emu {near:?}); result {r:?}", mine[i]);
                }
                None => eprintln!("chunk {id}: all {} reads match; result {r:?}", mine.len()),
            }
        }
    }
}
