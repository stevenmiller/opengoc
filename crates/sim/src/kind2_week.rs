// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly `+0x18` of the illegal business tiles, kinds 2 / 4 (0x6ED000, vtables 0x781600 / 0x781B58), which
//! `Block_tiles_week` 0x557A40 (`Week_end` step 15) calls for every anchor tile (helper run22e, decompile
//! re/notes/decomp/FUN_006ED000.c and the disassembly 0x6ED220..0x6ED360). In order:
//!
//! 1. a dead controller (life state 2 / 3) is dropped (`+0xAC(0)`);
//! 2. a controller that is neither a gang (0x1E) nor a hood (0x1C), or none: `Tile_week_generic` 0x527640
//!    ([`crate::legal_week`]'s generic path), then go on with 6.;
//! 3. hood / gang: people cleanup 0x61FD20; countdown `+0x35` != 0 (seller = the gang controller, else the hood's
//!    `+0x74`): first week (`+0x40` bit 0 clear) bit 0 set (0x558D00 [`crate::legal_week::redraw_on`] writes the look `+0x12` first) and the counters `+0x68`,
//!    `+0x6A`, `+0x6C` (u16, zeroed) go into the gang's statistics (game `+0x84F0 / 4 / 8 + 0x8C g`); works bit
//!    (`+0x40` bit 1): `part = +0x70 / countdown` into `+0x508` (state 4) or `+0x504`, off the cash and off `+0x70`,
//!    countdown − 1; countdown 0: 0x558EC0 (`legal_week::redraw_building`), bit 0 cleared, state 0, `+0x38` bit 14
//!    cleared, flag 0x100 set;
//! 4. flag word: 0x40 = NOT 0x100, 0x400 cleared;
//! 5. flag 0x200 (for sale): `Gang_sell_property(seller, tile)` (`sim::tile_sale`) and **return** (no reset, no FBI
//!    event, no production this week);
//! 6. `Kind2_suspicion_reset` 0x6EC950 (`sim::illegal_suspicion`);
//! 7. a controller of the hood classes (`Person_is_hood_class` 0x712D30, types 0x1A..0x1F), state 0, flag 0x100:
//!    `Fbi_new_racket_event` 0x4F7750 on the FBI object (game `+0x2A0`);
//! 8. illegal type `+0x54` 2: 0x6EC740 (counter `+0x6C`), 8: 0x6EC640 (counter `+0x68`), the weekly production.

use crate::business_week::Controller;
use crate::legal_week::LegalWeek;
use crate::world::{Class, ObjData, ObjId, Ref, World};
use formats::save::city::TileBody;

/// What the weekly `+0x18` of kinds 2 / 4 did over a run (one counter per branch).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kind2Week {
    /// Tiles that took the hood / gang branch.
    pub run: u32,
    /// Tiles whose construction countdown ran.
    pub construction: u32,
    /// Tiles whose counters went into the gang statistics (first construction week).
    pub stats_moved: u32,
    /// Sales (`Gang_sell_property` returned 1) and their money.
    pub sales: u32,
    pub sale_income: i64,
    /// Flag 0x200 tiles whose sale did nothing.
    pub sales_pending: u32,
    /// `+0x44` resets (0x6EC950).
    pub suspicion_reset: u32,
    /// FBI racket events made (0x4F7750) / found already open.
    pub fbi_events: u32,
    pub fbi_known: u32,
    /// Production runs of 0x6EC740 / 0x6EC640.
    pub produced: u32,
}

/// Racket event type of an illegal business type (the switch of 0x4F7750; type 10 and > 14 make none).
pub fn racket_event_type(t: u8) -> Option<u8> {
    Some(match t {
        0 => 0x2D,
        1 => 0x2E,
        2 => 0x2F,
        3 => 0x30,
        4 => 0x32,
        5 => 0x33,
        6 => 0x34,
        7 => 0x35,
        8 => 0x31,
        9 => 0x36,
        11 => 0x38,
        12 => 0x39,
        13 => 0x3A,
        14 => 0x37,
        _ => return None,
    })
}

/// 0x6EC640 (`type8`) / 0x6EC740: the weekly production of an open (state 0, flag 0x100) business: skills `a` / `b`
/// of a hood controller (`+0xB5` / `+0xAF`, else 1 / 1); type 8: `v = (a + b) · 10000 / 252 + 8000`, cap = record
/// capacity (`+0x4F`) · 1000, counter `+0x68`; type 2: `v = ((a + b) · 1000 / 252 + 800) >> 1`, cap · 100, counter
/// `+0x6C`. When `v + counter` reaches the cap (unsigned compare), `v = cap − counter` (may wrap) and the counter
/// becomes the cap. Returns (weekly amount `+0x4C`, new counter); `+0x50` += the amount. Closed: (0, counter).
pub fn production(type8: bool, open: bool, skills: Option<(u8, u8)>, capacity: u8, counter: u16) -> (i32, u16) {
    if !open {
        return (0, counter);
    }
    let (a, b) = skills.map_or((1u32, 1u32), |(af, b5)| (u32::from(b5), u32::from(af)));
    let (v, cap) = if type8 {
        ((((b + a) * 10000) / 0xFC + 8000) as i32, u32::from(capacity) * 1000)
    } else {
        (((((b + a) * 1000) / 0xFC + 800) as i32) >> 1, u32::from(capacity) * 100)
    };
    let u = u32::from(counter);
    if (v as u32).wrapping_add(u) < cap {
        (v, (v as u32).wrapping_add(u) as u16)
    } else {
        let v = cap.wrapping_sub(u) as i32;
        (v, (v as u32).wrapping_add(u) as u16)
    }
}

fn link(w: &World, bi: usize, k: usize) -> (Ref, Ref) {
    w.tile_links.find(bi, k).map_or((Ref::Null, Ref::Null), |t| (t.f_2c, t.f_30))
}

fn type_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

fn add(v: &mut u32, d: i32) {
    *v = (*v as i32).wrapping_add(d) as u32;
}

/// The seller / paying gang of a hood / gang controller: the gang object itself, else the hood's `+0x74`.
fn gang_of_controller(w: &World, c: ObjId) -> Option<ObjId> {
    if type_of(w, c) == 0x1E {
        Some(c)
    } else {
        w.obj(c).link("+0x74").and_then(|r| r.obj())
    }
}

/// 0x6ED000 on the anchor tile `k` of block `bi` (kind 2 or 4). `legal` collects the generic path's counters.
pub fn week_tile(w: &mut World, bi: usize, k: usize, legal: &mut LegalWeek, out: &mut Kind2Week) {
    if !matches!(w.game.city.blocks[bi].tiles[k].body, TileBody::Kind2 { .. } | TileBody::Kind4 { .. }) {
        return;
    }
    // 1. Dead controller.
    if let Some(c) = link(w, bi, k).0.obj() {
        if crate::legal_week::dead(w, c) {
            crate::tile_controller::set_controller(w, bi, k, None);
            legal.controllers_dropped += 1;
        }
    }
    let (c, o) = link(w, bi, k);
    let ctrl = c.obj();
    let hood_or_gang = ctrl.is_some_and(|id| matches!(type_of(w, id), 0x1C | 0x1E));
    if !hood_or_gang {
        // 2. The generic path (its gang is only used for the kind-1 profit, not for kind 2).
        crate::legal_week::generic(w, bi, k, 2, ctrl, o, None, legal);
    } else {
        let c = ctrl.expect("hood or gang");
        out.run += 1;
        if gang_branch(w, bi, k, c, legal, out) {
            return;
        }
    }
    // 6. Suspicion reset.
    if crate::illegal_suspicion::reset_tile_now(w, bi, k) {
        out.suspicion_reset += 1;
    }
    // 7. FBI racket event.
    let c = link(w, bi, k).0.obj();
    let (state, flags) = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } => (building.bits_38_a & 7, building.bits_38_b),
        _ => return,
    };
    if let Some(c) = c {
        if crate::election_shares::is_hood_class(type_of(w, c)) && state == 0 && flags & 0x100 != 0 {
            racket_event(w, bi, k, c, out);
        }
    }
    // 8. Production.
    let c = link(w, bi, k).0.obj();
    let ty = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.b_54,
        _ => return,
    };
    if ty == 2 || ty == 8 {
        let skills = c.and_then(|id| match crate::week::ctrl_info(w, Ref::To(id)).ctrl {
            Controller::Hood { skill_af, skill_b5, .. } => Some((skill_af, skill_b5)),
            _ => None,
        });
        let cap = w.game.economy.illegal.get(usize::from(ty)).map_or(0, |r| r.b_41[14]);
        if let TileBody::Kind2 { building, k2 } | TileBody::Kind4 { building, k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
            let open = building.bits_38_a & 7 == 0 && building.bits_38_b & 0x100 != 0;
            let i = if ty == 8 { 3 } else { 5 };
            let (v, counter) = production(ty == 8, open, skills, cap, k2.w_62[i]);
            k2.v_4c = v as u32;
            if open {
                k2.w_62[i] = counter;
                k2.v_50 = k2.v_50.wrapping_add(v as u32);
                out.produced += 1;
            }
        }
    }
}

/// Steps 3..5 for a hood / gang controller `c`. Returns true when the tile was offered for sale (the original
/// returns there).
fn gang_branch(w: &mut World, bi: usize, k: usize, c: ObjId, legal: &mut LegalWeek, out: &mut Kind2Week) -> bool {
    use crate::legal_week::{BIT0, BIT1};
    crate::legal_week::cleanup(w, bi, k, legal);
    let gang = gang_of_controller(w, c);
    let gi = gang.and_then(|g| w.gangs.iter().position(|s| s.boss == g));
    let countdown = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } => building.b_35,
        _ => return false,
    };
    if countdown != 0 {
        out.construction += 1;
        let mut moved = [0u16; 3];
        // 0x558D00 on the first week of a countdown (bit 0 still clear): it writes the tile's look `+0x12`, which
        // is saved (native comparison of a smashed-up own business, exact-orders lane: the original ends the week
        // with `+0x12` = 1 where this branch left it 0)
        if matches!(&w.game.city.blocks[bi].tiles[k].body, TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } if building.bits_40_lo & BIT0 == 0) {
            crate::legal_week::redraw_on(w, bi, k);
        }
        if let TileBody::Kind2 { building, k2 } | TileBody::Kind4 { building, k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
            if building.bits_40_lo & BIT0 == 0 {
                building.bits_40_lo |= BIT0;
                for (m, i) in moved.iter_mut().zip(3..6) {
                    *m = k2.w_62[i];
                    k2.w_62[i] = 0;
                }
            }
        }
        if moved.iter().any(|&m| m != 0) {
            out.stats_moved += 1;
        }
        for (i, &m) in moved.iter().enumerate() {
            if m != 0 {
                if let Some(s) = gi.and_then(|gi| w.gangs[gi].stats.get_mut(crate::legal_week::ledger(0x4C + 4 * i))) {
                    *s = s.wrapping_add(u32::from(m));
                }
            }
        }
        let (works, state, cost) = match &w.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind2 { building, k2 } | TileBody::Kind4 { building, k2, .. } => {
                (building.bits_40_lo & BIT1 != 0, building.bits_38_a & 7, k2.v_70 as i32)
            }
            _ => return false,
        };
        let mut cd = countdown;
        if works {
            let part = cost / i32::from(countdown);
            if let Some(g) = gang {
                if let ObjData::Gang(gd) = &mut w.obj_mut(g).data {
                    if state == 4 {
                        add(&mut gd.f_508, part);
                    } else {
                        add(&mut gd.f_504, part);
                    }
                    add(&mut gd.cash, -part);
                }
            }
            cd = countdown - 1;
            if let TileBody::Kind2 { building, k2 } | TileBody::Kind4 { building, k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                k2.v_70 = (cost - part) as u32;
                building.b_35 = cd;
            }
        }
        if cd == 0 {
            crate::legal_week::redraw_building(w, bi, k);
            if let TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                building.bits_40_lo &= !BIT0;
                building.bits_38_a = 0;
                building.bits_38_c = 0;
                building.bits_38_b |= 0x100;
            }
        }
    }
    // 4. Flag word.
    let mut flags = 0;
    if let TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
        let f = if building.bits_38_b & 0x100 == 0 { building.bits_38_b | 0x40 } else { building.bits_38_b & !0x40 };
        building.bits_38_b = f & !0x400;
        flags = f;
    }
    // 5. For sale: the controller is still set here (it was a hood / gang and nothing above drops it).
    if flags & 0x200 != 0 {
        if let Some(seller) = link(w, bi, k).0.obj().and_then(|c| gang_of_controller(w, c)) {
            match crate::tile_sale::gang_sell_property(w, seller, bi, k) {
                crate::tile_sale::Sale::Sold(v) => {
                    out.sales += 1;
                    out.sale_income += i64::from(v);
                }
                crate::tile_sale::Sale::NotSold => out.sales_pending += 1,
            }
        } else {
            out.sales_pending += 1;
        }
        return true;
    }
    false
}

/// `Fbi_new_racket_event` 0x4F7750 (this = the FBI object, game `+0x2A0`) for kind-2 tile (bi, k) run by `c`: none
/// when an FBI event (list `+0x138`) that is not dropped (state 3) lies on a kind-2 tile at the same position with
/// the same illegal type and controller, or the type has no racket event. Otherwise `CrimeEvent_new` 0x722DF0(type)
/// (state 1, age 2, room 0xF, timer = crime.txt investigation, id = counter 0x7BFC4C), owner 1 (FBI), appended to the
/// FBI events (0x435860), position = the tile (sub-tile 0x30 / 0x30: `Pos_ctor` 0x606340 on the event at 0x4F7920;
/// emulator golden `run29_weekly::racket_events_golden`), the controller
/// as perpetrator (0x723A10: room = his gang bits), evidence `+0x24` = the tile's suspicion byte `+0x44`.
fn racket_event(w: &mut World, bi: usize, k: usize, c: ObjId, out: &mut Kind2Week) {
    let Some(fbi) = w.lists.t22 else { return };
    let (x, y, ty, susp) = {
        let t = &w.game.city.blocks[bi].tiles[k];
        let (TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. }) = &t.body else { return };
        (t.base.b_4, t.base.b_5, k2.b_54, k2.b_44)
    };
    let events: Vec<ObjId> = w.obj(fbi).child_list("events").to_vec();
    for e in events {
        let ObjData::CrimeEvent(ev) = &w.obj(e).data else { continue };
        if ev.bits_14a & 0x1F == crate::crime_events::state::DROPPED {
            continue;
        }
        let Some((eb, ek)) = crate::building_window::tile_index(w, ev.pos.x, ev.pos.y) else { continue };
        let et = &w.game.city.blocks[eb].tiles[ek];
        let (TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. }) = &et.body else { continue };
        if et.base.b_7 == 2 && et.base.b_4 == x && et.base.b_5 == y && k2.b_54 == ty && link(w, eb, ek).0.obj() == Some(c) {
            out.fbi_known += 1;
            return;
        }
    }
    let Some(kind) = racket_event_type(ty) else { return };
    let inv = w.tables.crimes.get(usize::from(kind)).map_or(0, |c| c.investigation);
    let id = w.event_counter;
    w.event_counter = w.event_counter.wrapping_add(1);
    let ev = formats::save::objects::person::CrimeEvent {
        pos: formats::save::objects::Pos { x: x as i16, y: y as i16, f_4: 0x30, f_5: 0x30 },
        crime_type: kind,
        event_id: id,
        bits_14a: crate::crime_events::state::PENDING,
        bits_14b: 2,
        bits_14c: 0,
        evidence: u32::from(susp),
        weeks_left: inv,
        owner: 1,
        f_07: 0,
        room: w.obj(c).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8),
    };
    let e = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(ev)), Some((fbi, "events")));
    let ob = w.obj_mut(fbi);
    match ob.children.iter_mut().find(|l| l.field == "events") {
        Some(l) if !l.ids.contains(&e) => l.ids.push(e),
        Some(_) => {}
        None => ob.children.push(crate::world::ChildList { field: "events", ids: vec![e] }),
    }
    w.obj_mut(e).links.push(crate::world::Link { field: "+0x10", at: [0, 0, 0], target: Ref::To(c) });
    out.fbi_events += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Kind2_week` 0x6ED000 step 2: a kind-2 / 4 tile whose controller is neither a hood (0x1C) nor a gang (0x1E)
    /// runs `Tile_week_generic` 0x527640, and that path's countdown write `+0x35` - 1 is observable. The port's
    /// `legal_week::building_mut` did not know kinds 2 / 4, so the path returned at its first use and a kind-2 tile
    /// built during week 5 of the ticked loop ended the week's turn with `+0x35` 2 instead of the original's 1.
    /// Skipped without the install.
    #[test]
    fn generic_path_runs_on_a_kind_2_tile() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        let mut found = None;
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let w = World::from_save(save, tables.clone());
            let mut hit = None;
            for bi in 0..w.game.city.blocks.len() {
                for k in 0..w.game.city.blocks[bi].tiles.len() {
                    if matches!(w.game.city.blocks[bi].tiles[k].body, TileBody::Kind2 { .. } | TileBody::Kind4 { .. }) {
                        hit = Some((bi, k));
                        break;
                    }
                }
                if hit.is_some() {
                    break;
                }
            }
            if let Some((bi, k)) = hit {
                found = Some((w, bi, k));
                break;
            }
        }
        let Some((mut w, bi, k)) = found else { return };
        // the tile as a construction that has just started: countdown 2, bit 0 (0x80) and works (0x40) set; no
        // controller, so the generic path is the one that runs
        if let Some(b) = crate::legal_week::building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            b.b_35 = 2;
            b.bits_40_lo = 0xC0;
        }
        crate::tile_controller::set_controller(&mut w, bi, k, None);
        let (mut legal, mut out) = (crate::legal_week::LegalWeek::default(), Kind2Week::default());
        week_tile(&mut w, bi, k, &mut legal, &mut out);
        assert_eq!(legal.generic, 1, "the generic path ran for the kind-2 tile");
        let (cd, bits) = match &w.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } => (building.b_35, building.bits_40_lo),
            _ => panic!("the tile is still a kind 2 / 4 building"),
        };
        assert_eq!((cd, bits & 0x80), (1, 0x80), "the countdown ran 2 -> 1 and bit 0 is set");
    }

    /// `Kind2_week` step 3: the first countdown week (bit 0 of `+0x40` clear) runs 0x558D00 on the tile, which leaves
    /// the look `+0x12` = 1 (state 1 here, not the shut-down state 3). Skipped without the install.
    #[test]
    fn first_countdown_week_sets_the_look_byte() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let mut w = World::from_save(save, tables.clone());
            let hit = (0..w.game.city.blocks.len()).find_map(|bi| {
                (0..w.game.city.blocks[bi].tiles.len())
                    .find(|&k| matches!(w.game.city.blocks[bi].tiles[k].body, TileBody::Kind2 { .. }))
                    .map(|k| (bi, k))
            });
            let Some((bi, k)) = hit else { continue };
            let boss = w.gangs[0].boss;
            crate::tile_controller::set_controller(&mut w, bi, k, Some(boss));
            if let Some(b) = crate::legal_week::building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
                b.b_35 = 2;
                b.bits_38_a = 1;
                b.bits_40_lo = 0;
            }
            w.game.city.blocks[bi].tiles[k].base.path_12 = 0;
            let (mut legal, mut out) = (crate::legal_week::LegalWeek::default(), Kind2Week::default());
            week_tile(&mut w, bi, k, &mut legal, &mut out);
            assert_eq!(w.game.city.blocks[bi].tiles[k].base.path_12, 1, "look +0x12 after the countdown's first week");
            return;
        }
    }

    #[test]
    fn production_matches_save() {
        // Week 25.011 (192,57): type 8, hood skills summing to 94 -> +0x4C = 11730.
        assert_eq!(production(true, true, Some((50, 44)), 255, 0).0, 11730);
        // cap reached: the counter becomes the cap, the amount what was left.
        assert_eq!(production(true, true, Some((50, 44)), 12, 11000), (1000, 12000));
        assert_eq!(production(false, true, None, 10, 0), (403, 403));
        assert_eq!(production(false, false, None, 10, 5), (0, 5));
    }
}
