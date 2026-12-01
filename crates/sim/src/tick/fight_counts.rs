// SPDX-License-Identifier: GPL-3.0-or-later
//! The world counts behind the gangsters' fight decisions (docs/systems/tick.md "Gang fight decisions",
//! `tick::gang_fight`): `Gang_strength_near` 0x4C6600, `Officers_near` 0x4C6E00, `Other_officers_near` 0x4C6A10
//! and `Gangster_turf_odds` 0x4C72E0. No random draws, no writes; golden cases from the emulator
//! (`tools/fightcountcases.py`, test `fight_counts_golden`).
//!
//! Shared shape: the tile under the position (`Map_tile_at` 0x664D50; none → 0 / false). Its kind (tile slot
//! `+0x20`, a signed byte) in 1..=10 (a building) → only that tile's entity list `+0x20` (head to tail, iterator
//! 0x61EF40 / 0x61EF60) is looked at, **without** a line of sight. Otherwise every tile of the square ±r around
//! the position (x outer, y inner) whose kind is exactly 0 (a street) is looked at, and an entity counts only
//! when `Pos_line_of_sight` 0x609200(from = the entity's position, to = the position, flag 0) holds. Life state
//! is not checked anywhere (a killed person still in the list counts).
//!
//! Officers: 0x11 / 0x13 (squad members) only with a boss `+0x88`; 0x12 / 0x14 always. Police (0x11 / 0x12) are
//! skipped when my gang has a lawyer (gang `+0x48C`) and the officer is on the payroll of the lawyer's gang
//! (0x75D390 → `Detective_on_payroll` 0x51B2C0: officer `+0x90` bit (lawyer `+0x84` & 0x1F), gangs 0–3 only).

/// One entity of a tile list, as the counts see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ent<I> {
    pub id: I,
    /// Type byte `+0x0A`.
    pub class: u8,
    /// `+0x84` (gang in bits 0–4).
    pub f_84: u32,
    /// Officers: the boss `+0x88`.
    pub boss: Option<I>,
    /// Officers: the payroll bits `+0x90`.
    pub payroll: u32,
    /// People: the gang object `+0x74` (compared by identity in 0x4C72E0).
    pub gang_obj: Option<I>,
}

/// What the counts read from the world.
pub trait CountWorld {
    type Id: Copy + Eq;
    /// Kind of the tile at (x, y) (slot `+0x20` as a signed byte), `None` off the map.
    fn tile_kind(&self, x: i32, y: i32) -> Option<i8>;
    /// The tile's entity list `+0x20`, head first.
    fn tile_ents(&self, x: i32, y: i32) -> Vec<Ent<Self::Id>>;
    /// `Pos_line_of_sight` 0x609200 from the entity's position to `to` (the counts' position), flag 0.
    fn sees(&mut self, e: &Ent<Self::Id>, to: (i32, i32)) -> bool;
}

fn building(k: i8) -> bool {
    (1..=10).contains(&k)
}

/// Visit the entities by the shared rule; `f` returns true to stop (the bool functions' early return).
fn scan<W: CountWorld>(w: &mut W, pos: (i32, i32), r: i32, mut f: impl FnMut(&mut W, &Ent<W::Id>, bool) -> bool) {
    let Some(k) = w.tile_kind(pos.0, pos.1) else { return };
    if building(k) {
        for e in w.tile_ents(pos.0, pos.1) {
            if f(w, &e, false) {
                return;
            }
        }
        return;
    }
    for x in pos.0 - r..=pos.0 + r {
        for y in pos.1 - r..=pos.1 + r {
            if w.tile_kind(x, y) != Some(0) {
                continue;
            }
            for e in w.tile_ents(x, y) {
                if f(w, &e, true) {
                    return;
                }
            }
        }
    }
}

/// `Gang_strength_near` 0x4C6600 (this = a person at `pos`, arg = gang byte): gangsters / hoods / lieutenants
/// (0x1C, 0x1D, 0x1F) with `+0x84 & 0x1F == gang`, radius 10. Gang 0xF (none) → 0.
pub fn gang_strength_near<W: CountWorld>(w: &mut W, pos: (i32, i32), gang: u8) -> i32 {
    if gang == 0xF {
        return 0;
    }
    let mut n = 0;
    scan(w, pos, 10, |w, e, los| {
        if matches!(e.class, 0x1C | 0x1D | 0x1F) && (!los || w.sees(e, pos)) && e.f_84 & 0x1F == u32::from(gang) {
            n += 1;
        }
        false
    });
    n
}

/// Officer `e` is on the payroll of the lawyer's gang (`lawyer_gang`: lawyer `+0x84` & 0x1F; `None`: no lawyer).
fn bought<I>(e: &Ent<I>, lawyer_gang: Option<u8>) -> bool {
    // bits 24..27: gangs 4..7 of a game of more gangs (run 82 z)
    lawyer_gang.is_some_and(|g| (g < 4 && e.payroll >> g & 1 != 0) || ((4..8).contains(&g) && e.payroll >> (20 + g) & 1 != 0))
}

/// `Officers_near` 0x4C6E00 (radius 5): police 0x11 with a boss and 0x12 unless bought, FBI 0x13 with a boss and
/// 0x14. `lawyer_gang`: my gang's lawyer (gang `+0x48C`) `+0x84 & 0x1F`, `None` without a lawyer.
pub fn officers_near<W: CountWorld>(w: &mut W, pos: (i32, i32), lawyer_gang: Option<u8>) -> i32 {
    let mut n = 0;
    scan(w, pos, 5, |w, e, los| {
        let hit = match e.class {
            0x11 => e.boss.is_some() && !bought(e, lawyer_gang),
            0x12 => !bought(e, lawyer_gang),
            0x13 => e.boss.is_some(),
            0x14 => true,
            _ => false,
        };
        if hit && (!los || w.sees(e, pos)) {
            n += 1;
        }
        false
    });
    n
}

/// `Other_officers_near` 0x4C6A10 (radius 10): an officer other than the one my order is about. `order`: my
/// order (`+0x54`) as (flag word `+0x0C`, the target `+0x1C` as an entity): flag bit 1 (0x2) → false at once;
/// a target of class 0x11 / 0x13 excludes its squad (officers whose boss `+0x88` equals the target's boss), of
/// class 0x12 / 0x14 the target itself; no order / target / another class: the excluded "boss" is null, so
/// 0x11 / 0x13 without a boss do not count. Same payroll rule as [`officers_near`].
pub fn other_officers_near<W: CountWorld>(w: &mut W, pos: (i32, i32), lawyer_gang: Option<u8>, order: Option<(u16, Option<Ent<W::Id>>)>) -> bool {
    // one value: 0x11 / 0x13 compare their boss +0x88 with it, 0x12 / 0x14 themselves
    let mut excl = None;
    if let Some((flags, target)) = order {
        if flags & 2 != 0 {
            return false;
        }
        if let Some(t) = target {
            match t.class {
                0x11 | 0x13 => excl = t.boss,
                0x12 | 0x14 => excl = Some(t.id),
                _ => {}
            }
        }
    }
    let mut found = false;
    scan(w, pos, 10, |w, e, los| {
        let hit = match e.class {
            0x11 => e.boss != excl && !bought(e, lawyer_gang),
            0x12 => Some(e.id) != excl && !bought(e, lawyer_gang),
            0x13 => e.boss != excl,
            0x14 => Some(e.id) != excl,
            _ => false,
        };
        found = hit && (!los || w.sees(e, pos));
        found
    });
    found
}

/// `Gangster_turf_odds` 0x4C72E0 (this = me, arg = a position): only on a building tile (kind 1..=10), the
/// gangsters / hoods (0x1C, 0x1D; not lieutenants) of another gang object (`+0x74` ≠ mine) on that tile:
/// `count * 5 <= my hoods (+0x120) * 4 + 4`. Off the map or on a street the count is 0 (→ true unless `+0x120` < −1).
pub fn turf_odds<W: CountWorld>(w: &mut W, pos: (i32, i32), my_gang_obj: Option<W::Id>, my_hoods: i32) -> bool {
    let mut n: i32 = 0;
    if w.tile_kind(pos.0, pos.1).is_some_and(building) {
        for e in w.tile_ents(pos.0, pos.1) {
            if matches!(e.class, 0x1C | 0x1D) && e.gang_obj != my_gang_obj {
                n += 1;
            }
        }
    }
    n.wrapping_mul(5) <= my_hoods.wrapping_mul(4).wrapping_add(4)
}

// ------------------------------------------------------------------------------------------------------------
// On the world
// ------------------------------------------------------------------------------------------------------------

use super::goals;
use super::people::PeopleRun;
use crate::behaviour::Pos;
use crate::world::{ObjId, World};

/// [`CountWorld`] on the world: the map's tile kinds, the tile lists `World::tile_people`, the people's fields.
/// `at`: the full position the counts are made for (the line of sight needs its sub-tile bytes; the counts'
/// `pos` argument must be its tile).
pub struct WorldCounts<'w, 'r, 'a, 'b> {
    pub w: &'w mut World,
    pub r: &'r mut PeopleRun<'a, 'b>,
    pub at: Pos,
}

impl WorldCounts<'_, '_, '_, '_> {
    /// The tile of `at`, the `pos` argument of the counts.
    pub fn tile(&self) -> (i32, i32) {
        (self.at.x.into(), self.at.y.into())
    }
}

pub fn ent(w: &World, id: ObjId) -> Ent<ObjId> {
    let d = &w.obj(id).data;
    let class = d.entity().map_or(0, |e| e.kind);
    let is_officer = (0x11..=0x14).contains(&class);
    Ent {
        id,
        class,
        f_84: d.hood_base().map_or(0, |h| h.flags),
        boss: if is_officer { crate::patrol::officer::boss(w, id) } else { None },
        payroll: if is_officer { crate::patrol::officer::bits_90(w, id) | u32::from(w.wide_bits.officer_bits.get(&id).copied().unwrap_or(0)) << 24 } else { 0 },
        gang_obj: if (0x1A..0x20).contains(&class) { crate::actions::gang_of(w, id) } else { None },
    }
}

fn pos_of(w: &World, id: ObjId) -> Option<Pos> {
    let e = w.obj(id).data.entity()?;
    Some(Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

impl CountWorld for WorldCounts<'_, '_, '_, '_> {
    type Id = ObjId;
    fn tile_kind(&self, x: i32, y: i32) -> Option<i8> {
        self.r.d.map.tile(x, y).map(|t| t.kind as i8)
    }
    fn tile_ents(&self, x: i32, y: i32) -> Vec<Ent<ObjId>> {
        let (Ok(x), Ok(y)) = (i16::try_from(x), i16::try_from(y)) else { return vec![] };
        self.w.tile_people.at(x, y).iter().map(|&id| ent(self.w, id)).collect()
    }
    fn sees(&mut self, e: &Ent<ObjId>, to: (i32, i32)) -> bool {
        let _ = to; // = the tile of self.at
        let Some(from) = pos_of(self.w, e.id) else { return false };
        let to = self.at;
        let ctx = self.r.ctx(self.w);
        goals::line_of_sight(&ctx, from, to, false)
    }
}

#[cfg(test)]
mod predicate_tests {
    use super::*;

    /// `Pos_is_building`'s game kinds (`building`, 1..=10; kind 11 is the bridge): a kind-11 tile is not a building
    /// for the near counts, a kind-10 one is.
    #[test]
    fn building_kinds() {
        for k in 1i8..=10 {
            assert!(building(k), "kind {k}");
        }
        for k in [-1i8, 0, 11, 12, 0x7F] {
            assert!(!building(k), "kind {k}");
        }
    }

    /// `Detective_on_payroll` 0x51B2C0's test (`+0x90`` payroll bits): gang 0-3 → bits 0-3, the Fan gangs 4-7 → bits
    /// 20 + g = 24-27 (run 82 z); without a lawyer nothing is bought.
    #[test]
    fn bought_reads_the_payroll_bits_by_gang() {
        let e = |payroll: u32| Ent::<u32> { id: 0, class: 0x11, f_84: 0, boss: None, payroll, gang_obj: None };
        assert!(!bought(&e(0), None), "no lawyer: never bought");
        assert!(!bought(&e(0), Some(0)));
        assert!(bought(&e(1), Some(0)));
        assert!(bought(&e(1 << 3), Some(3)));
        assert!(!bought(&e(1 << 4), Some(3)), "gang 3 is bit 3, not bit 4");
        assert!(bought(&e(1 << 24), Some(4)), "gang 4 is bit 20 + 4");
        assert!(bought(&e(1 << 27), Some(7)), "gang 7 is bit 20 + 7");
        assert!(!bought(&e(1 << 23), Some(7)));
        assert!(!bought(&e(1 << 24), Some(8)), "gang 8 has no payroll bit");
    }
}
