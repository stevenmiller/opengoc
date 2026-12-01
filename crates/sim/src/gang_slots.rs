// SPDX-License-Identifier: GPL-3.0-or-later
//! The number of gangs (run 82 a, Fan "up to 8 gangs" step 1; docs/fan_eight_gangs.md).
//!
//! The original always has four gang slots: game `+0x1FC + 4i` (the gang pointers), `+0x20C + i` (the free / alive
//! bytes), `+0x214 + i` (the colour slots), the save chunks 6–9 (one gang each), and every per-gang array of the
//! records (actor hostility / fear / attitude `+0x18 / +0x1C / +0x20 + g`, the gang's stances `+0x4BB + g`, the
//! block presence bytes `+0x6A + g`, …) is four entries wide. The Fan edition is to allow up to eight gangs
//! ([`MAX_GANGS`]); this module names the counts so the later steps find every site in one place. Nothing here
//! changes what the game does: [`ORIGINAL_GANGS`] is the number the sites had before, and
//! [`World::gang_count`] is the old `w.gangs.len().min(4)`.

use crate::world::World;

/// One byte per gang, [`MAX_GANGS`] wide in memory (run 82 w; the original layouts store four).
pub use formats::save::objects::GangBytes;

/// The original's gang slots (game `+0x1FC` table, chunks 6–9). Every Legacy game and every saved layout V1 has
/// exactly this many; the per-gang arrays of the records are this wide.
pub const ORIGINAL_GANGS: usize = 4;

/// The most gangs a Fan game may have (owner decision 2026-11-20, docs/ROADMAP.md V2 "up to 8 gangs"). Not used by
/// the rules yet: the per-gang arrays stay [`ORIGINAL_GANGS`] wide until the wide step (docs/fan_eight_gangs.md).
pub const MAX_GANGS: usize = 8;

/// The fewest gangs a Fan game may have (owner answer 1, docs/fan_eight_gangs.md section 5; run 82 ab).
pub const MIN_GANGS: usize = formats::save::objects::MIN_GANGS;

impl World {
    /// The gang slots in play: the world's gang slots, at most [`MAX_GANGS`] (run 82 y; was `w.gangs.len().min(4)`:
    /// a Legacy world always has four, test worlds may have fewer, a Fan world up to eight).
    pub fn gang_count(&self) -> usize {
        self.gangs.len().min(MAX_GANGS)
    }

    /// The per-gang bytes in play (run 82 w): the original's four in a game of four gangs (its `g > 3` / `g < 4`
    /// guards on the `+g` byte arrays stay exactly as they were, also for the GX9 breakaway gang 4), the gang count
    /// in a Fan game of more gangs and (run 82 ab) in a Fan game of 2..3 gangs, whose unused slots are gone: the
    /// loops over the gangs (`0..gang_bytes()`, which read each gang's object) and the per-gang writers then stop at
    /// the last gang. A world of fewer than [`MIN_GANGS`] slots (unit tests' partial worlds) keeps four.
    pub fn gang_bytes(&self) -> usize {
        match self.gang_count() {
            n @ MIN_GANGS..ORIGINAL_GANGS => n,
            n => n.max(ORIGINAL_GANGS),
        }
    }

    /// Whether this is a Fan game of fewer than the original's four gangs (2..3; run 82 ab).
    pub fn few_gangs(&self) -> bool {
        (MIN_GANGS..ORIGINAL_GANGS).contains(&self.gang_count())
    }

    /// The original's `g & 3` index guards (docs/fan_eight_gangs.md 1.6, rule 4): `g & 3` in a game of up to four
    /// gangs (Legacy, every 4-gang Fan game: the GX9 breakaway gang 4 still wraps to 0), `g` itself (kept below
    /// [`MAX_GANGS`]) in a game of more gangs.
    pub fn gang_slot_index(&self, g: usize) -> usize {
        if self.gang_count() <= ORIGINAL_GANGS {
            g & 3
        } else {
            g % MAX_GANGS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(ORIGINAL_GANGS, 4);
        assert!(MAX_GANGS >= ORIGINAL_GANGS);
        // The hood gang bits `+0x84 & 0x1F` (5 bits, 0xF = none) and the u8 gang masks (`1 << g`) hold 8 gangs.
        assert!(MAX_GANGS <= 8);
    }
}
