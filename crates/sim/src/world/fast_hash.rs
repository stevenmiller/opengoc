// SPDX-License-Identifier: GPL-3.0-or-later
//! A fast hasher for the World's integer-keyed indexes (run 82 r): the id index (`World::reindex`, rebuilt on every
//! hood copy of a lieutenant's week), the junction index of the game links and the victim counts were hashed with
//! SipHash. These maps are only looked up (never iterated in an order that matters), so the hasher changes no result.

use std::hash::{BuildHasher, Hasher};

/// The [`BuildHasher`] of [`FastHasher`].
#[derive(Clone, Copy, Default, Debug)]
pub struct FastHash;

impl BuildHasher for FastHash {
    type Hasher = FastHasher;
    fn build_hasher(&self) -> FastHasher {
        FastHasher(0)
    }
}

/// A multiply-rotate hasher (as `rustc-hash`'s Fx) for small integer keys.
#[derive(Clone, Copy, Default, Debug)]
pub struct FastHasher(u64);

impl Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }
    #[inline]
    fn write_u8(&mut self, v: u8) {
        self.write_u64(u64::from(v));
    }
    #[inline]
    fn write_u16(&mut self, v: u16) {
        self.write_u64(u64::from(v));
    }
    #[inline]
    fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v));
    }
    #[inline]
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
    #[inline]
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
}

/// A `HashMap` with [`FastHash`].
pub type FastMap<K, V> = std::collections::HashMap<K, V, FastHash>;

/// The tile links by (block, tile) → (`+0x2C`, `+0x30`) as the scans collect them (the last entry of a key wins, as
/// `collect` into a map does); run 82 r: with [`FastHash`] (the gangs' plan scans build it per call).
pub type LinkMap = FastMap<(u32, u8), (crate::world::Ref, crate::world::Ref)>;

/// [`LinkMap`] of the World's tile links (the last entry of a key wins), shared until the links change
/// ([`crate::world::TileLinks::link_map`]).
pub fn link_map(tl: &crate::world::TileLinks) -> std::sync::Arc<LinkMap> {
    tl.link_map()
}
