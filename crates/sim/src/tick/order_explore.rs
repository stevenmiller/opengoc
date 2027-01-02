// SPDX-License-Identifier: GPL-3.0-or-later
//! The **explore** order step (order type 12, 0x4CE760; disassembly 0x4CE760..0x4CEB26, run 24 piece N).
//!
//! Phases (flag bits 10-14), bit 0 → `Gangster_next_order`:
//! - 0: squad not ready → wait (stop goal, slot `+0x80`). Else the next building: `Order_pick_tile` 0x4D8950 with
//!   the type-12 test of 0x4D8EA0 (block bit of the grid `+0x28`, kind 1..11, `Pos_building_enterable`, the gang
//!   has not been in it: virtual `+0x90(g)`, flag bit 1 clear) becomes the target `+0x14`. Nothing found (the
//!   gangster's own position, `Pos_not_equal` 0x609130 false) → phase 4. Else he walks to the street spot of the
//!   building (`Pos_street_spot` 0x607530 on the target, then `Gangster_walk_to_target` 0x4C5810), the target is
//!   put back to the building, phase 1.
//! - 1: squad not ready → wait. `Pos_street_tile_near` 0x609F40 and the rival check 0x4DD1B0 on the target pass →
//!   with flag bit 8: bit 8 cleared and `Gangster_wait_order` 0x4DC130; else the squad walks (0x4C56E0(−1)), slot
//!   `+0x8C(x, y, 0xB, 3, 0)`, phase 2. Fail → (human gang: `Speech_say` with one CRT `rand()`) the tile at the
//!   gangster's own position (kind 1..11) gets flag bit 1, phase 0.
//! - 2: phase 3, the squad enters the building (`Squad_enter_building` 0x665A90).
//! - 3: the timer `+0x08` > 0 → minus the game speed `+0x16D8`. Else the tile at his position (kind 1..11): the
//!   gang's bit (virtual `+0x94`), its controller (class 0x1C / 0x1E) is marked known to the gang
//!   (`HoodBase_mark_known` 0x4615A0), and the block's kind-2 building 0x4C63E0; then `BitGrid_set` on the grid
//!   `+0x38` at his tile, the timer = the crime table's order time, phase 0.
//! - 4 and others: done (bit 0).
//!
//! Emulator golden: `tools/explorecase.py`, `crates/sim/tests/run24_explore_golden.rs`.

use super::order_business::{
    class_byte, controller_at, idx, is_human, kind, links, my_gang, order_pos, pick_tile, rivals_ok, set_flags, set_gang_bit, set_order_pos,
    street_tile_near,
};
use super::order_steps::{next_order, phase, push_stop_wait, squad_ready, walk_squad, walk_to_target, with_phase};
use super::people::{order_flags, set_order_flags, PeopleRun, Person};
use crate::world::{ObjId, World};

const EXPLORE: u8 = 12;

/// Virtual `+0x90(g)` (0x5256A0): bit g of the building's `+0x28` (only bits 0..3: 0 for g > 3); a linked part
/// forwards.
pub(super) fn gang_bit(w: &World, bi: usize, k: usize, g: u8) -> bool {
    let (bi, k) = super::order_business::fwd(w, bi, k);
    super::order_business::bld(w, bi, k).is_some_and(|b| crate::gang_bits::knows(w, bi, k, b.bits_28, usize::from(g)))
}

/// `HoodBase_mark_known` 0x4615A0(g) on a tile's controller of class 0x1C / 0x1E: `+0x84 |= 0x100 << g` (g < 4).
/// The controller can be the gangster himself (his HQ; emulator golden x_big): then his loaded copy `p` too.
fn mark_controller(p: &mut Person, w: &mut World, c: Option<ObjId>, g: u8) {
    let Some(c) = c else { return };
    if matches!(class_byte(w, c), 0x1C | 0x1E) && g >= 4 {
        crate::gang_bits::hood_mark(w, c, usize::from(g));
    } else if matches!(class_byte(w, c), 0x1C | 0x1E) && g < 4 {
        if let Some(hb) = super::people::hood_base_mut(&mut w.obj_mut(c).data) {
            hb.flags |= 1 << (8 + g);
        }
        if c == p.id {
            p.body.f_84 |= 1 << (8 + g);
        }
    }
}

/// 0x4C63E0(his position): the centre tile of his block is a kind-2 building whose main tile (`+0x56`, `+0x58`)
/// is his tile and his stealth (`+0xB0`) + the building's `+0x44` is above 60 → the gang's bit and the controller
/// marked known (as phase 3 on his own tile).
fn big_building(p: &mut Person, w: &mut World, me: u8) -> bool {
    let (x, y) = (p.body.pos.x, p.body.pos.y);
    let (cx, cy) = (x - x % 5 + 2, y - y % 5 + 2);
    let Some((bi, k)) = idx(w, cx, cy) else { return false };
    let main = match &w.game.city.blocks[bi].tiles[k].body {
        formats::save::city::TileBody::Kind2 { k2, .. } if kind(w, bi, k) == 2 => Some((k2.rec_56.a as i16, k2.rec_56.b as i16, k2.b_44)),
        _ => None,
    };
    let Some((mx, my, b44)) = main else { return false };
    let stealth = super::hood_goals::hood(&w.obj(p.id).data).map_or(0, |h| h.skills[4]);
    let threshold = 0x3Cu8;
    if mx != x || my != y || u32::from(stealth) + u32::from(b44) <= u32::from(threshold) {
        return false;
    }
    let method = crate::incidents::DiscoveryMethod::Front { x: i32::from(x), y: i32::from(y), stealth, rating: b44, threshold };
    set_gang_bit(w, bi, k, me, p.id, method);
    let (c, _) = links(w, bi, k);
    mark_controller(p, w, c, me);
    true
}

/// The explore step 0x4CE760.
pub fn explore_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = p.order.as_ref() else { return };
    let f = order_flags(o);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pick = pick_tile(w, r, p, EXPLORE);
            set_order_pos(p, pick);
            let pos = p.body.pos;
            if pick.x == pos.x && pick.y == pos.y && pick.sx == pos.sx && pick.sy == pos.sy {
                let o = p.order.as_mut().unwrap();
                set_order_flags(o, (f & 0x93FF) | 0x1000);
                return;
            }
            // Pos_street_spot 0x607530 on the target (as the collect step), the walk, the building back
            if let Some((bi, k)) = idx(w, pick.x, pick.y) {
                if (1..11).contains(&kind(w, bi, k)) {
                    let mut spot = pick;
                    if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                        set_order_pos(p, spot);
                    }
                }
            }
            walk_to_target(p, w, r);
            set_order_pos(p, pick);
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, with_phase(f, 1));
        }
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let me = (p.body.f_84 & 0x1F) as u8;
            let to = order_pos(p);
            if street_tile_near(w, r, me, to.x, to.y) && rivals_ok(w, r.d.map, p, to.x, to.y) {
                let o = p.order.as_mut().unwrap();
                let f = order_flags(o);
                if f & 0x100 != 0 {
                    set_order_flags(o, f & !0x100);
                    super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
                    return;
                }
                walk_squad(p, w, r);
                super::squad_enter::arrival_alarm(p, w, r);
                let o = p.order.as_mut().unwrap();
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 2));
                return;
            }
            let human = is_human(w, my_gang(w, p));
            super::order_business::say(w, p, human, super::sounds::Ph::Rand(4, 2)); // "Targetdestroyed1/2"
            if let Some((bi, k)) = idx(w, p.body.pos.x, p.body.pos.y) {
                if (1..12).contains(&kind(w, bi, k)) {
                    let fl = super::order_business::flags(w, bi, k);
                    set_flags(w, bi, k, fl | 2);
                }
            }
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, f & 0x83FF);
        }
        2 => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, (f & 0x8FFF) | 0xC00);
            super::squad_enter::enter(p, w, r);
        }
        3 => {
            let o = p.order.as_mut().unwrap();
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(i16::from(w.game.city.g_16d8));
                return;
            }
            let me = (p.body.f_84 & 0x1F) as u8;
            let (x, y) = (p.body.pos.x, p.body.pos.y);
            if let Some((bi, k)) = idx(w, x, y) {
                if (1..12).contains(&kind(w, bi, k)) {
                    set_gang_bit(w, bi, k, me, p.id, crate::incidents::DiscoveryMethod::Explore);
                    // virtual +0xA8: kinds 6 / 7 ask their anchor tile (0x52D030 / 0x55ED70; golden r_k6c)
                    let c = controller_at(w, r.d.map, x, y);
                    mark_controller(p, w, c, me);
                    big_building(p, w, me);
                }
            }
            let ty = p.order.as_ref().unwrap().f_10;
            let reload = w.tables.crimes.get(usize::from(ty)).map_or(0, |c| c.order_time) as i16;
            let o = p.order.as_mut().unwrap();
            crate::plans::gset(&mut o.grid_38, i32::from(x), i32::from(y));
            o.f_08 = reload;
            let f = order_flags(o);
            set_order_flags(o, f & 0x83FF);
        }
        _ => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, f | 1);
        }
    }
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    use crate::incidents::{DiscoveryMethod as Via, Recorder};
    use crate::tick::building_attack::map_pos;
    use crate::world::{Ref, TileLink};
    use canonical::Encode;
    use formats::save::city::TileBody;

    /// Two controlled addresses in the same block. Set the link and threshold inputs
    /// explicitly so the test does not depend on the scenario's skill or business rolls.
    fn setup() -> (World, usize, usize, Person) {
        let dir = formats::GameDir::locate(&[]).expect("test asset copy");
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let hq = &crate::week::gang_data(&w, 0).pos_2d0;
        let (bi, centre) = idx(&w, hq.x, hq.y).unwrap();
        assert_eq!(centre, 12);
        let k = w.game.city.blocks[bi].tiles.iter().position(|t| matches!(t.kind, 3 | 9) && t.a == -1).unwrap();
        let owner = Ref::To(w.gangs[0].boss);
        for i in [centre, k] {
            w.tile_links.retain(|l| (l.block as usize, l.tile as usize) != (bi, i));
            w.tile_links.push(TileLink { block: bi as u32, tile: i as u8, f_2c: owner, f_30: owner });
            crate::buildings::building_mut(&mut w.game.city.blocks[bi].tiles[i].body).unwrap().bits_28 &= 0xF0;
        }
        let (x, y) = map_pos(&w, bi, k);
        let TileBody::Kind2 { k2, .. } = &mut w.game.city.blocks[bi].tiles[centre].body else { panic!() };
        (k2.rec_56.a, k2.rec_56.b, k2.b_44) = (x as _, y as _, 50);
        let id = w.obj(w.gangs[1].boss).child_list("t1f_a")[0];
        let mut p = Person::load(&w, id).unwrap();
        (p.body.pos.x, p.body.pos.y) = (x, y);
        let mut order = super::super::people::new_order(&mut w.order_serial);
        order.f_10 = EXPLORE;
        p.order = Some(order);
        (w, bi, k, p)
    }

    #[test]
    #[ignore = "requires the scenario and tables"]
    fn discovery_keeps_the_first_visitor_and_only_a_successful_front_check() {
        let (base, bi, k, p) = setup();
        let run = |mut w: World, mut p: Person| {
            let map = w.place_map_shared();
            let (x, y) = map_pos(&w, bi, k);
            rivals_ok(&mut w, &map, &mut p, x, y);
            let second = w.gangs[1].boss;
            set_gang_bit(&mut w, bi, k, 1, second, Via::Explore);
            super::super::hood_goals::hood_mut(&mut w.obj_mut(p.id).data).unwrap().skills[4] = 10;
            assert!(!big_building(&mut p, &mut w, 1));
            w.game.city.g_16dc = w.game.city.g_16dc.wrapping_add(1);
            super::super::hood_goals::hood_mut(&mut w.obj_mut(p.id).data).unwrap().skills[4] = 11;
            assert!(big_building(&mut p, &mut w, 1));
            assert!(big_building(&mut p, &mut w, 1));
            // Losing the address later in this same tick must not rewrite its discovery.
            crate::tile_controller::set_owner(&mut w, bi, 12, None);
            assert!(!gang_bit(&w, bi, 12, 1));
            let mut enc = canonical::Encoder::new();
            w.encode(&mut enc);
            enc.finish()
        };
        let mut recorder = Recorder::default();
        let expected = run(base.clone(), p.clone());
        let visitor = p.id;
        let tick = base.game.city.g_16dc;
        let (x, y) = map_pos(&base, bi, k);
        assert_eq!(expected, recorder.capture(|| run(base, p)));
        let got: Vec<_> = recorder.drain_discoveries().collect();
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|d| d.slot == 1 && d.target_gang == 0 && d.actor.as_ref().unwrap().id == visitor));
        assert!(!got[0].hq && got[1].hq);
        assert_eq!(got[0].tick, tick);
        assert_eq!(got[1].tick, tick.wrapping_add(1));
        assert_eq!(got[0].method, Via::Approach { order: Some(EXPLORE) });
        assert_eq!(got[1].method, Via::Front { x: i32::from(x), y: i32::from(y), stealth: 11, rating: 50, threshold: 60 });
    }

    #[test]
    #[ignore = "requires the scenario and tables"]
    fn discovery_distinguishes_publicity_and_control_and_excludes_protection() {
        use formats::save::report::{Entry, EntryData};
        let (mut w, bi, k, p) = setup();
        let (x, y) = map_pos(&w, bi, k);
        let mut recorder = Recorder::default();
        let event = Entry { kind: 14, v0: 0, data: EntryData::Plain { d: x as u16, e: y as u16 } };
        w.game.report.entries = vec![event.clone(), event];
        recorder.capture(|| crate::news::learn_report_buildings(&mut w, true));
        let items: Vec<_> = recorder.drain_discoveries().collect();
        assert!(!items.is_empty());
        assert!(items.iter().all(|d| d.actor.is_none() && d.method == Via::Newspaper { construction: true }));
        assert_eq!(items.iter().filter(|d| d.slot == items[0].slot).count(), 1);
        let new = w.gangs[1].boss;
        recorder.capture(|| crate::tile_controller::set_controller(&mut w, bi, k, Some(new)));
        let items: Vec<_> = recorder.drain_discoveries().collect();
        assert_eq!(items.len(), 1);
        assert!(items[0].hq && items[0].actor.is_none());
        assert_eq!(items[0].method, Via::Control);
        w.tile_links.iter_mut().find(|l| (l.block as usize, l.tile as usize) == (bi, k)).unwrap().f_2c = Ref::Null;
        recorder.capture(|| set_gang_bit(&mut w, bi, k, 2, p.id, Via::Explore));
        assert_eq!(recorder.drain_discoveries().count(), 0);
    }
}
