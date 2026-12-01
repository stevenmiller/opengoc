// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gangster_club_tail_test` 0x4E1F00 (gangster / lieutenant slot `+0xDC`(pos, ?, target)): whether a gangster
//! tailing someone into a club may follow him in. Read from the decompiler and the disassembly (the tile walked is
//! the **target's** tile, `EDI` = `Map_tile_at(target +4, +6)` at 0x4E2050):
//! - the tile at `pos` must be a club (kind 3, business 0x39 / 0x5B: [`super::tail::club_tile`]), else 0;
//! - `best` = the highest intimidation (`+0xB2`, skill 6) of the gangster and the hoods of his squad `+0x114`
//!   (the walk uses the unsaved cursor `+0x11C` / `+0x130`);
//! - a hood-class target (0x1A..0x1F) gives the gang `t = +0x84 & 0x1F` (else 0xF) and, for 0x1C / 0x1D / 0x1F,
//!   `stealth = +0xB0 >> 2` (skill 4);
//! - "may go in" is cleared for a boss target (0x1E) or one on a kind-2 tile whose `+0x54` is 10;
//! - for every entity of the target's tile (head first) that is a plain hood (0x1D) without a gang (`+0x84 & 0x1F
//!   == 0xF`): `score = (att(t) − att(own gang)) / 8 − stealth + best` (C division, `Actor_attitude` 0x5A4400 of
//!   that hood); score > 0x10 → 2 at once when score ≥ 0x30 and "may go in", else the result becomes 1.
//!
//! Verified against the emulator (`club_tail_golden`, tools/clubtailcases.py). The caller is the tail goal's
//! phase 1 (0x5DE990 / 0x5DF4C0, `sim::tick::tail::phase1_decide`), called with his own position.

use crate::behaviour::Pos;
use crate::world::{ObjData, ObjId, World};

/// The decision of 0x4E1F00 without the world. `rivals` = for each gangless 0x1D hood of the target's tile in
/// list order its (attitude towards the target's gang `t`, attitude towards the gangster's own gang).
pub fn decide(on_club: bool, best: u8, stealth: u8, may_enter: bool, rivals: &[(u8, u8)]) -> u8 {
    if !on_club {
        return 0;
    }
    let mut r = 0;
    for &(att_t, att_own) in rivals {
        let score = (i32::from(att_t) - i32::from(att_own)) / 8 - i32::from(stealth) + i32::from(best);
        if score > 0x10 {
            if score >= 0x30 && may_enter {
                return 2;
            }
            r = 1;
        }
    }
    r
}

fn skill(d: &ObjData, k: usize) -> u8 {
    match d {
        ObjData::T1C(t) => t.base.skills[k],
        ObjData::T1F(t) => t.base.base.skills[k],
        ObjData::Hood(h) => h.skills[k],
        _ => 0,
    }
}

/// `Actor_attitude` 0x5A4400 of `id` towards gang g: `(hostility − fear + 256) >> 1`, 128 for g > 3.
fn attitude(w: &World, id: ObjId, g: u8) -> u8 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 128;
    }
    w.obj(id).data.actor().map_or(128, |a| {
        crate::election::attitude(a.hostility[usize::from(g)], a.fear[usize::from(g)])
    })
}

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn f84(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.hood_base().map_or(0, |h| h.flags)
}

/// 0x4E1F00 on the world: `me` = the gangster (his gang `+0x84 & 0x1F`), `pos` = the tile tested for a club,
/// `target` = the person he tails.
pub fn club_tail_test(w: &World, me: ObjId, pos: Pos, target: ObjId) -> u8 {
    if !super::tail::club_tile(w, pos) {
        return 0;
    }
    let mut best = skill(&w.obj(me).data, 6);
    for &h in w.obj(me).child_list("hoods") {
        best = best.max(skill(&w.obj(h).data, 6));
    }
    let tc = class_of(w, target);
    let (mut tg, mut stealth) = (0xF, 0);
    if (0x1A..0x20).contains(&tc) {
        tg = (f84(w, target) & 0x1F) as u8;
        if matches!(tc, 0x1C | 0x1D | 0x1F) {
            stealth = skill(&w.obj(target).data, 4) >> 2;
        }
    }
    let tpos = w.obj(target).data.entity().map(|e| (e.pos.x, e.pos.y));
    let bar = tpos.is_some_and(|(x, y)| {
        use formats::save::city::TileBody;
        let c = &w.game.city;
        let bw = c.blocks_w as i32;
        let (x, y) = (i32::from(x), i32::from(y));
        x >= 0
            && y >= 0
            && x < bw * 5
            && c.blocks.get(((y / 5) * bw + x / 5) as usize).and_then(|b| b.tiles.get(((y % 5) * 5 + x % 5) as usize)).is_some_and(
                |t| matches!(&t.body, TileBody::Kind2 { k2, .. } if k2.b_54 == 10),
            )
    });
    let may_enter = tc != 0x1E && !bar;
    let own = (f84(w, me) & 0x1F) as u8;
    let rivals: Vec<(u8, u8)> = tpos
        .map(|(x, y)| w.tile_people.at(x, y).to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&e| class_of(w, e) == 0x1D && f84(w, e) & 0x1F == 0xF)
        .map(|e| (attitude(w, e, tg), attitude(w, e, own)))
        .collect();
    decide(true, best, stealth, may_enter, &rivals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decide_rules() {
        assert_eq!(decide(false, 255, 0, true, &[(255, 0)]), 0);
        assert_eq!(decide(true, 0x11, 0, true, &[(128, 128)]), 1);
        assert_eq!(decide(true, 0x10, 0, true, &[(128, 128)]), 0);
        assert_eq!(decide(true, 0x30, 0, true, &[(128, 128)]), 2);
        assert_eq!(decide(true, 0x30, 0, false, &[(128, 128)]), 1);
        // C division truncates towards zero: -7 / 8 = 0
        assert_eq!(decide(true, 0x11, 0, true, &[(0, 7)]), 1);
        assert_eq!(decide(true, 0x11, 0, true, &[(0, 8)]), 0);
    }
}
