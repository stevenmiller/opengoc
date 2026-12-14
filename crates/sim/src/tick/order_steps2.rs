// SPDX-License-Identifier: GPL-3.0-or-later
//! `Lieutenant_order_done` 0x495770 (called by `Gangster_next_order` 0x4C5D70 when a plan order ends): takings of a
//! protection order move from the gangster to the lieutenant, the schedule slots of the finished plan are freed and
//! the plan records the end state of its order. Code-read (decompile `re/notes/decomp/behaviour/495770.c`).
//!
//! - Extort (0x12) / collect protection (7): the gangster's takings `+0x134` go to the lieutenant's `+0x180` (week:
//!   gang `+0x4F4`, hoods.md); gang `+0x838` (protection income of the week, runtime only:
//!   [`World::gang_week_takings`]`[slot][0]`, gang = the lieutenant's `+0x74`) gets the **lieutenant's own** `+0x134`
//!   after the move (not the gangster's amount: original quirk OD1, reproduced; `PeopleOptions::fix_od1` adds the
//!   amount moved). Raid (0x15): same, gang `+0x83C` (`[slot][1]`).
//! - Then `Lieutenant_schedule_cleanup` 0x494D50 on the lieutenant ([`crate::order_run::schedule_cleanup`]; call at
//!   0x49579D with `ECX` = `ESI` = this, raw bytes `8B CE E8 ..`), before the plan walk below (run 51 a).
//! - Plan with the same order id (`+0x06`): its counter `+0x20` = the order's counter. This walks the week copies
//!   `+0x258` (`plans_b`, made by `order_run` / 0x48FF60) only; the schedule hours name those copies.
//! - Order flag bit 5 (report), bit 7 clear (not a gathering order): every hour of every slot that points at the
//!   plan is cleared; a slot whose person is the gangster or one of his hoods gets state 0 (free); the plan gets the
//!   order's head (`0x567220`: phase / flags, timer, counter, place) and `+0x50` = 1.
//!   Bit 7 set (gathering): slots of the gangster and his hoods → state 0, or 2 (waiting) when bit 6 is clear.
//! - Last: lieutenant `+0x179` = 1 (reschedule).

use super::people::{order_flags, PeopleRun};
use crate::world::{ObjData, ObjId, World};
use formats::save::objects::person::{Plan, RouteHead};

/// The plan that carries the order's id.
fn same_plan(p: &Plan, h: &RouteHead) -> bool {
    p.head.f_06 == h.f_06
}

/// The week copy the end of order `h` is written to: (index, whether it carries the order's id). The walk
/// (0x495835..0x4958B0) stops at the first plan with the id; when there is none (the schedule cleanup just before can
/// have removed it) its pointer is left on the **last** plan, which then takes the ended order. None for an empty list.
fn ended_plan(plans: &[Plan], h: &RouteHead) -> Option<(usize, bool)> {
    match plans.iter().position(|p| same_plan(p, h)) {
        Some(k) => Some((k, true)),
        None => plans.len().checked_sub(1).map(|k| (k, false)),
    }
}

/// `Lieutenant_order_done` for gangster `g` (`p`, whose order `head` just ended) and lieutenant `lt`.
pub fn lieutenant_order_done(w: &mut World, g: ObjId, r: &mut PeopleRun, lt: ObjId, head: &RouteHead) {
    order_done_world_with(w, g, lt, head, r.opts.fix_od1);
}

/// The world changes of [`lieutenant_order_done`] (original behaviour, OD1 reproduced).
pub fn order_done_world(w: &mut World, g: ObjId, lt: ObjId, head: &RouteHead) {
    order_done_world_with(w, g, lt, head, false);
}

/// [`order_done_world`]; `fix_od1` (BUGS.md OD1) adds the amount moved to the gang counter instead of the
/// lieutenant's own `+0x134`.
pub fn order_done_world_with(w: &mut World, g: ObjId, lt: ObjId, head: &RouteHead, fix_od1: bool) {
    let t = head.f_10;
    let flags = order_flags(head);
    if matches!(t, 7 | 0x12 | 0x15) {
        let moved = match &mut w.obj_mut(g).data {
            ObjData::T1C(x) => std::mem::take(&mut x.f_134),
            ObjData::T1F(x) => std::mem::take(&mut x.base.f_134),
            _ => 0,
        };
        let own = if let ObjData::T1F(l) = &mut w.obj_mut(lt).data {
            l.f_180 = l.f_180.wrapping_add(moved);
            l.base.f_134
        } else {
            0
        };
        // gang (+0x74 of the lieutenant) +0x838 (types 7 / 0x12) or +0x83C (0x15)
        let gang = w.obj(lt).link("+0x74").and_then(crate::world::Ref::obj);
        if let Some(i) = gang.and_then(|b| w.gangs.iter().position(|s| s.boss == b)) {
            let v = &mut w.gang_week_takings[i][usize::from(t == 0x15)];
            *v = v.wrapping_add(if fix_od1 { moved } else { own } as i32);
        }
    }
    // run 51 a: `Lieutenant_schedule_cleanup` 0x494D50 on the lieutenant (call 0x49579D, `ECX` = `ESI` = this)
    crate::order_run::schedule_cleanup(w, lt);
    // the week copies `+0x258` with the order's id (their schedule hours are freed below)
    let mut found: Vec<i32> = Vec::new();
    let mut ended = None;
    if let ObjData::T1F(l) = &mut w.obj_mut(lt).data {
        ended = ended_plan(&l.plans_b, head);
        if let Some((k, true)) = ended {
            l.plans_b[k].head.f_20 = head.f_20.clone();
        }
        found = l.plans_b.iter().filter(|pl| same_plan(pl, head)).map(|pl| pl.f_68 as i32).collect();
    }
    if flags & 0x20 != 0 {
        let mut copied = None;
        let mine: Vec<ObjId> = std::iter::once(g).chain(w.obj(g).child_list("hoods").iter().copied()).collect();
        let n = match &w.obj(lt).data {
            ObjData::T1F(l) => l.slots.len(),
            _ => 0,
        };
        let persons: Vec<Option<ObjId>> = (0..n)
            .map(|k| w.obj(lt).links.iter().find(|l| l.field == "slots.+0" && l.at == [k as u32, 0, 0]).and_then(|l| l.target.obj()))
            .collect();
        if let ObjData::T1F(l) = &mut w.obj_mut(lt).data {
            for (k, s) in l.slots.iter_mut().enumerate() {
                if flags & 0x80 == 0 {
                    for h in s.hours.iter_mut() {
                        if h.is_some_and(|id| found.contains(&(id as i32))) {
                            *h = None;
                        }
                    }
                }
                if persons[k].is_some_and(|x| mine.contains(&x)) {
                    s.f_0c = if flags & 0x80 == 0 || flags & 0x40 != 0 { 0 } else { 2 };
                }
            }
            if flags & 0x80 == 0 {
                if let Some((k, _)) = ended {
                    let pl = &mut l.plans_b[k];
                    // `Order_copy` 0x567220 is a whole-head copy: flags / phase, timer, counter, place and both grids
                    // (`+0x28` the area, `+0x38` the work grid). It was copied field by field without the grids, so a
                    // type-18 plan whose order had allocated its 200 x 160 `+0x38` grid (take_plan_order 0x4C8BB0
                    // case 0x12; the queued order carries it) kept an empty grid while the original's held the
                    // order's (the ticked loop, week 2: first at tick 13312, one plan's `plans_b[].head.grid_38`, and
                    // the week's chunk-18 report entries that copy the order's grids).
                    pl.head = head.clone();
                    pl.f_50 = 1;
                    copied = Some(k);
                }
            }
        }
        // the head copy carries the order's target too, so a plan overwritten by another order's end now names that
        // order's target (and the next cleanup drops it when that target is dead)
        if let Some(k) = copied {
            let target = w.obj(g).link("route.+0x1C").and_then(crate::world::Ref::obj);
            crate::plans::world::set_plan_link(w, lt, "plans_b.head", k, target);
        }
    }
    if let ObjData::T1F(l) = &mut w.obj_mut(lt).data {
        l.f_179 = 1;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Buy premises (6): Order_buy_step 0x4CC470
// ---------------------------------------------------------------------------------------------------------------

use super::goals::Goal;
use super::order_business as ob;
use super::order_steps::{next_order, phase, push_stop_wait, squad_ready, walk_to_target, with_phase};
use super::people::{set_order_flags, Person};

/// `Order_buy_step` 0x4CC470 (order type 6, a gangster without goals). Flag bit 0 (done): a gangster running a
/// business (`+0x150` bit 0) waits (stop goal), otherwise `Gangster_next_order`. Phases (bits 10-14):
/// 0 squad ready → walk to the street spot next to the building (the order keeps the building's position), phase 1;
/// 1 `Pos_street_tile_near` 0x609F40 on the place (else failed: report, done), a block-walk request (bit 8) → bit cleared + 0x4DC130 ([`super::order_steps4::wait_order`]),
/// the rival check 0x4DD1B0 → squad walks in (`0x4C56E0(10)`, slot `+0x8C`), phase 2; 2 → phase 3 + the squad enters
/// (0x665A90: stub); 3 the building of the order's place (kind 1..11): when no gang controls it (virtual `+0x58`)
/// and its flag `+0x28` bit 4 (virtual `+0xDC`) is set the gangster stands 500 ticks, phase 4 — the order is done
/// either way (flag bit 0), a controlled building is a failure (sound, report). The money `+0x20` is not spent
/// here: it is paid by the order's weekly result `Order_buy_finish` 0x4CC8F0 (slot `+0x160` 0x4C7DE0, order 6;
/// [`super::order_report`] `buy_result`, gang `+0x514` -= price); other phases: done.
pub fn buy_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = p.order.as_ref() else { return };
    let f = order_flags(o);
    if f & 1 != 0 {
        let biz = match &w.obj(p.id).data {
            ObjData::T1C(t) => t.b_0 & 1 != 0,
            ObjData::T1F(t) => t.base.b_0 & 1 != 0,
            _ => false,
        };
        if !biz {
            next_order(p, w, r);
        } else {
            push_stop_wait(p, w, r);
        }
        return;
    }
    let me = (p.body.f_84 & 0x1F) as u8;
    let human = ob::is_human(w, ob::my_gang(w, p));
    let fail = |p: &mut Person, w: &mut World, r: &mut PeopleRun| {
        // speech 4 + (rand & 1) ("Targetdestroyed1/2") for the human gang, the failed report, order done
        ob::say(w, p, human, super::sounds::Ph::Rand(4, 2));
        ob::report_failed(w, r, p, me);
        let o = p.order.as_mut().unwrap();
        let f = order_flags(o);
        set_order_flags(o, f | 1);
    };
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            // phase 1 is written before the walk (0x4CC470), so the order the squad copies carries it
            if let Some(o) = p.order.as_mut() {
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 1));
            }
            let pos = ob::order_pos(p);
            if let Some((bi, k)) = ob::idx(w, pos.x, pos.y) {
                if (1..11).contains(&ob::kind(w, bi, k)) {
                    let mut spot = pos;
                    if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                        ob::set_order_pos(p, spot);
                    }
                }
            }
            walk_to_target(p, w, r);
            ob::set_order_pos(p, pos);
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, with_phase(f, 1));
        }
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = ob::order_pos(p);
            // `Pos_street_tile_near` 0x609F40 with the gang slot (run 35 B: was `Pos_building_enterable` 0x609CF0;
            // decompile 0x4CC470 phase 1, busy week sadasd.01 tick 9186)
            if !ob::street_tile_near(w, r, me, pos.x, pos.y) {
                fail(p, w, r);
                return;
            }
            if f & 0x100 != 0 {
                set_order_flags(p.order.as_mut().unwrap(), f & !0x100);
                super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
                return;
            }
            if !ob::rivals_ok(w, r.d.map, p, pos.x, pos.y) {
                return;
            }
            super::order_steps::walk_squad_n(p, w, r, 10);
            super::squad_enter::arrival_alarm(p, w, r);
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, with_phase(f, 2));
        }
        2 => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, with_phase(f, 3));
            super::squad_enter::enter(p, w, r);
        }
        3 => {
            let pos = ob::order_pos(p);
            let mut stand = false;
            if let Some((bi, k)) = ob::idx(w, pos.x, pos.y) {
                if (1..=11).contains(&ob::kind(w, bi, k)) {
                    let controlled = (0..4u8).any(|g| ob::controlled_by(w, r.d.map, bi, k, g));
                    if !controlled {
                        ob::say(w, p, human, super::sounds::Ph::Fixed(0xF)); // "BuyPremises"
                        // Slot +0xDC on a linked tile forwards to the anchor (0x6B7990).
                        let (bi, k) = ob::fwd(w, bi, k);
                        let for_sale = ob::bld(w, bi, k).is_some_and(|b| b.bits_28 & 0x10 != 0);
                        if for_sale {
                            stand = true;
                        } else {
                            // 0x4CC7CC: vt +0xDC = 0 -> `+0x150 |= 1` (he runs it; the done step then waits)
                            match &mut w.obj_mut(p.id).data {
                                ObjData::T1C(t) => t.b_0 |= 1,
                                ObjData::T1F(t) => t.base.b_0 |= 1,
                                _ => {}
                            }
                        }
                        let o = p.order.as_mut().unwrap();
                        let f = order_flags(o);
                        set_order_flags(o, (f & 0x93FF) | 0x1000);
                    } else {
                        ob::say(w, p, human, super::sounds::Ph::Rand(4, 2));
                        ob::report_failed(w, r, p, me);
                    }
                }
            }
            if stand {
                let mut g = Goal::new(1);
                g.set_i16(8, 500);
                // GoalList_push_stop(0, 500) at 0x4CC7E7 only: no slot +0x80 / start (buy_golden, run 32 C)
                p.goals.push_front(g);
            }
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, f | 1);
        }
        _ => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, f | 1);
        }
    }
}

#[cfg(test)]
mod buy_tests {
    use super::*;
    use crate::tick::{people, TickState};
    use crate::world::Ref;
    use formats::save::city::TileBody;

    #[test]
    fn buy_order_reads_the_anchor_flag_on_a_linked_tile() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped linked buy test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = ObjId(w.objects.iter().position(|o| matches!(o.data, ObjData::T1F(_))).unwrap() as u32);
        let (bi, part) = w.tile_links.iter().find_map(|l| {
            let (bi, k) = (l.block as usize, l.tile as usize);
            let t = &w.game.city.blocks[bi].tiles[k];
            (t.kind == 3 && t.a >= 0).then_some((bi, k))
        }).unwrap();
        let (_, anchor) = ob::fwd(&w, bi, part);
        assert_ne!(part, anchor);
        w.tile_links.find_mut(bi, anchor).unwrap().f_2c = Ref::Null;
        let bw = w.game.city.blocks_w as usize;
        let mut st = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut st;
        let d = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        // Force opposite flags on the two tiles and try each as the order's destination.
        for (k, closed) in [(part, true), (part, false), (anchor, true), (anchor, false)] {
            for (i, bit) in [(part, !closed), (anchor, closed)] {
                let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[bi].tiles[i].body else { unreachable!() };
                building.bits_28 = (building.bits_28 & !0x10) | (u8::from(bit) << 4);
            }
            let ObjData::T1F(lt) = &mut w.obj_mut(id).data else { unreachable!() };
            lt.base.b_0 &= !1;
            let mut p = r.load(&w, id).unwrap();
            p.goals.clear();
            let mut o = people::new_order(r.next_order_id);
            o.f_10 = 6;
            o.pos_14.x = (bi % bw * 5 + k % 5) as i16;
            o.pos_14.y = (bi / bw * 5 + k / 5) as i16;
            set_order_flags(&mut o, with_phase(0, 3));
            p.order = Some(o);
            buy_step(&mut p, &mut w, &mut r);
            let ObjData::T1F(lt) = &w.obj(id).data else { unreachable!() };
            assert_eq!(lt.base.b_0 & 1 != 0, !closed);
            assert_eq!(p.goals.front().map(|g| (g.kind(), g.i16(8))), closed.then_some((1, 500)));
        }
    }
}

#[cfg(test)]
mod same_plan_tests {
    use super::*;

    fn plan(serial6: i16) -> Plan {
        let mut head = crate::tick::people::new_order(&mut 0);
        head.f_06 = serial6;
        Plan { head, f_50: 0, f_54: 0, f_5c: 0, f_60: 0, f_64: 0, f_68: 7 }
    }

    /// The end of an order goes to the first week copy with its id, else to the last copy in the list.
    #[test]
    fn order_done_without_a_matching_plan_writes_the_last_one() {
        let mut head = crate::tick::people::new_order(&mut 0);
        head.f_06 = 42;
        assert_eq!(ended_plan(&[plan(41), plan(42), plan(42)], &head), Some((1, true)));
        assert_eq!(ended_plan(&[plan(40), plan(41)], &head), Some((1, false)));
        assert_eq!(ended_plan(&[], &head), None);
    }

    /// `Lieutenant_order_done` 0x495770 matches the week copy by the order's head `+6` (`+0x68` ids are the plan's
    /// own): the ended order's head is found by that serial, and a different serial finds nothing.
    #[test]
    fn order_done_matches_the_plan_by_the_head_serial() {
        let mut head = crate::tick::people::new_order(&mut 0);
        head.f_06 = 42;
        assert!(same_plan(&plan(42), &head));
        assert!(!same_plan(&plan(41), &head));
        // the plan's own id (+0x68) is not what matches
        let mut p = plan(42);
        p.f_68 = 999;
        assert!(same_plan(&p, &head));
    }
}

#[cfg(test)]
mod order_done_copy_tests {
    use super::*;
    use formats::save::objects::BitGrid;

    /// `Lieutenant_order_done` 0x495770 takes the *whole* ended order head into the plan's week copy
    /// (`Order_copy` 0x567220: phase / flags, timer, counter, place and both bit grids). The ticked loop's week 2
    /// is where this showed: the original's `plans_b[].head.grid_38` of a type-18 plan holds the 200 x 160 grid its
    /// order allocated (`Gangster_take_plan_order` 0x4C8BB0 case 18), and the field compare of the ticked loop's
    /// checkpoint at tick 16384 of week 2 is 0 differences with this copy in place (`docs/status/sim-tick.md`,
    /// 2026-11-27). Any installed state file with week copies is used; skipped without the install.
    #[test]
    fn order_done_copies_the_whole_head_with_both_grids() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        let mut worlds: Vec<World> = Vec::new();
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            if let Ok(s) = formats::save::parse(&bytes) {
                worlds.push(World::from_save(s, tables.clone()));
            }
        }
        let ids = |w: &World| (0..w.objects.len() as u32).map(ObjId).collect::<Vec<_>>();
        // a world, a lieutenant with an owner and a week copy (`+0x258`), and a gangster of the same world
        let mut found = None;
        for mut w in worlds {
            let Some(lt) = ids(&w).into_iter().find(|&id| {
                w.obj(id).owner.is_some() && matches!(&w.obj(id).data, ObjData::T1F(t) if !t.plans_b.is_empty())
            }) else {
                continue;
            };
            let Some(gst) = ids(&w).into_iter().find(|&id| matches!(&w.obj(id).data, ObjData::T1C(_))) else { continue };
            found = Some((w, lt, gst));
            break;
        }
        let Some((mut w, lt, gst)) = found else { return };
        let serial = match &w.obj(lt).data {
            ObjData::T1F(t) => t.plans_b[0].head.f_06,
            _ => unreachable!(),
        };
        // the ended order's head with its own values and both grids (4000 bytes each, as `take_plan_order` makes them)
        let mut head = crate::tick::people::new_order(&mut 0);
        head.f_06 = serial;
        head.f_08 = 0x1234;
        let grid = |bit: usize| {
            let mut d = vec![0u8; 4000];
            d[bit] = 1;
            BitGrid { w: 200, h: 160, data: d.into() }
        };
        head.grid_28 = grid(7);
        head.grid_38 = grid(1999);
        // flag bit 5 (report) runs the copy; bit 7 clear (not a gathering order)
        crate::tick::people::set_order_flags(&mut head, 0x20);
        order_done_world_with(&mut w, gst, lt, &head, false);
        let plan = match &w.obj(lt).data {
            ObjData::T1F(t) => t.plans_b.iter().find(|p| p.head.f_06 == serial).cloned(),
            _ => None,
        };
        let plan = plan.expect("the plan is kept");
        assert_eq!(plan.head.grid_28, head.grid_28, "the area grid comes with the copy");
        assert_eq!(plan.head.grid_38, head.grid_38, "the work grid comes with the copy");
        assert_eq!(plan.head.f_08, 0x1234, "the timer comes with the copy");
        assert_eq!(plan.f_50, 1, "0x495770 marks the plan as recorded");
    }
}
