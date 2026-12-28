// SPDX-License-Identifier: GPL-3.0-or-later
//! The accountant's (type 0x1A) orders (docs/systems/orders.md "Accountant / lawyer orders"): `Hood1A_tick`
//! 0x4BF5D0 (the order part), `Accountant_give_order` 0x4C0390, `Accountant_next_order` 0x4C00A0, the audit step
//! 0x4C0780 and `Order_far_enough` 0x568380. Read from the decompiler and the disassembly (the list each call
//! works on is only in the disassembly):
//! - orders are **queued** in the hood base's list `+0x88` (`routes_88` links), like a gangster's;
//! - a finished current order is **appended to `+0xFC`** (`Type1A::routes`, `routes_fc` links) with its goals
//!   deleted (`OrderList_append` 0x568FE0) — that list is the record the week end reports (0x4BEF30 → 0x6D9CA0),
//!   not a second queue.

use super::goals::{self, Goal};
use super::people::{self, order_flags, set_order_flags, Person, PeopleRun};
use crate::behaviour::Pos;
use crate::block_survey as survey;
use crate::world::{Class, Link, ObjData, ObjId, Ref, World};
use formats::save::objects::person::{Route, RouteHead};

const PHASE: u16 = 0x7C00;

fn phase(f: u16) -> u16 {
    (f & PHASE) >> 10
}

fn with_phase(f: u16, ph: u16) -> u16 {
    f & !PHASE | (ph << 10)
}

fn ctx<'c>(r: &'c mut PeopleRun, w: &'c mut World) -> people::WorldCtx<'c, 'c> {
    let speed = w.game.city.g_16d8.max(1);
    people::WorldCtx { w, d: r.d, stubs: r.stubs, speed, unsaved: r.unsaved, own: None, markers: &mut *r.markers, next_order_id: &mut *r.next_order_id }
}

/// `Order_far_enough` 0x568380 (on the order head): whether an order got far enough for the crime report at its
/// end (`Accountant_next_order`, `Gangster_next_order`): its phase (flags bits 10–14) passed a per-type step.
/// `target_kind` = the class byte (`+0xA`) of the order's target `+0x1C`, `None` without a target.
pub fn far_enough(order_type: u8, flags: u16, target_kind: Option<u8>) -> bool {
    let p = (flags >> 8) as u8 & 0x7C;
    let has = target_kind.is_some();
    let b2 = flags & 4 != 0;
    match order_type {
        0 | 1 | 2 | 9 | 0x29 => p > 7,
        6 | 7 | 0xC | 0x11 | 0x12 | 0x15 => p > 0xF,
        8 | 0x1F | 0x24 => p > 0xB,
        0xF => p > if has { 7 } else { 0x13 },
        0x13 => p > if has { 0xF } else { 0xB },
        0x14 => has && p > 0x1B,
        0x18 => match target_kind {
            None => false,
            Some(0x0F) => p > 0xF,
            Some(_) => p > 0x13,
        },
        0x19 | 0x1B | 0x1C => p > if b2 { 0xF } else { 0xB },
        0x1A => has && p > 7,
        _ => false,
    }
}

/// `OrderHead_equal` 0x5671B0 (the duplicate test of `Accountant_give_order`): same `+0x20`, target position
/// `+0x14`, target `+0x1C`, `+0x24`, type `+0x10` and block grid `+0x28`.
fn same_order(a: &RouteHead, a_target: Option<ObjId>, b: &RouteHead, b_target: Option<ObjId>) -> bool {
    a.f_20 == b.f_20
        && a.pos_14 == b.pos_14
        && a_target == b_target
        && a.f_24 == b.f_24
        && a.f_10 == b.f_10
        && a.grid_28 == b.grid_28
}

/// What [`give_order`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given {
    /// The order was taken (types goto 0, lie low 13, return 16, audit 36) and queued.
    pub queued: bool,
    /// An equal order (`0x5671B0`) was already queued (`*param_3`; it is queued again all the same).
    pub duplicate: bool,
}

/// `Accountant_give_order` 0x4C0390(head, &duplicate): the duplicate test over the queue `+0x88`; flags bit 5 (plan
/// order) set **on the given head**; goto (0) as given; lie low (13) to the gang's `+0x2D6` place; return (16) to
/// the gang's HQ `+0x2D0`; audit (36): timer `+0x08` = the `crime.txt` order time of type 36; other types refused.
/// A copy of the head (goals cleared, `0x568810`) is appended to the queue `+0x88` (`0x568FE0`, which refuses an
/// order object already in the list — never the case for the new copy) and accountant `+0x10C` = the week length
/// (game `+0x86E8`, [`crate::plans::WEEK`]). `target` is the head's `+0x1C`. The copy is a new order object (0x568670),
/// which takes an order number of its own before it gets the head's.
pub fn give_order(w: &mut World, acc: ObjId, head: &mut RouteHead, target: Option<ObjId>, next_order_id: &mut i16) -> Given {
    let mut duplicate = false;
    if let Some(hb) = w.obj(acc).data.hood_base() {
        let links = &w.obj(acc).links;
        // A visit occupies the whole week, including the journey. Never leave
        // another job behind it to be silently discarded by the weekly reset.
        if survey::enabled(w) && ((head.f_10 == survey::ORDER && !hb.routes.is_empty())
            || hb.routes.iter().any(|q| q.head.f_10 == survey::ORDER)
            || hb_current_survey(w, acc).is_some())
        {
            return Given { queued: false, duplicate: false };
        }
        for (k, q) in hb.routes.iter().enumerate() {
            let qt = links.iter().find(|l| l.field == "routes_88.+0x1C" && l.at[0] == k as u32).and_then(|l| l.target.obj());
            if same_order(&q.head, qt, head, target) {
                duplicate = true;
                break;
            }
        }
    }
    let f = order_flags(head);
    set_order_flags(head, f | 0x20);
    let gang = w.obj(acc).link("+0x74").and_then(Ref::obj);
    let gang_pos = |w: &World, hq: bool| {
        gang.and_then(|g| match &w.obj(g).data {
            ObjData::Gang(gd) => Some(if hq { gd.pos_2d0.clone() } else { gd.pos_2d6.clone() }),
            _ => None,
        })
    };
    match head.f_10 {
        0 => {}
        13 | 16 => {
            // not reachable: a null +0x74 (the original's two callers, the job card 0x5B9C00 and the retry 0x682450,
            // both act on the player gang's own accountant, whose +0x74 is that gang)
            if let Some(p) = gang_pos(w, head.f_10 == 16) {
                head.pos_14 = p;
            }
        }
        survey::ORDER if survey::enabled(w) && survey::available(w, acc) && target.is_none() => {
            head.f_08 = crate::plans::WEEK as i16;
        }
        36 => head.f_08 = w.tables.crimes.get(36).map_or(0, |c| c.order_time) as i16,
        _ => return Given { queued: false, duplicate },
    }
    let o = w.obj_mut(acc);
    let Some(hb) = people::hood_base_mut(&mut o.data) else { return Given { queued: false, duplicate } };
    let k = hb.routes.len() as u32;
    *next_order_id = next_order_id.wrapping_add(1);
    hb.routes.push(Route { head: head.clone(), steps: Vec::new() });
    if let Some(t) = target {
        o.links.push(Link { field: "routes_88.+0x1C", at: [k, 0, 0], target: Ref::To(t) });
    }
    if let ObjData::T1A(a) = &mut o.data {
        a.f_10c = crate::plans::WEEK as u32;
    }
    Given { queued: true, duplicate }
}

/// `Accountant_next_order` 0x4C00A0: a finished plan order (bits 5 + 1, gang bits `+0x84 & 0x1F` ≠ 0xF,
/// [`far_enough`]) is reported (0x481860 "I've completed the … order.", `message_log::order_report`); the current
/// order (goals deleted) is appended to the list `+0xFC`; the first order of the queue `+0x88` becomes the current
/// one (a plan order with bit 1 is announced, 0x481670 "I'm about to start the … order."); slot `+0x80` (start the
/// head goal).
pub fn next_order(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if let Some(o) = p.order.take() {
        let f = order_flags(&o);
        if f & 0x20 != 0 && p.body.f_84 & 0x1F != 0xF && f & 2 != 0 {
            let tk = w.obj(p.id).links.iter().find(|l| l.field == "route.+0x1C").and_then(|l| l.target.obj()).and_then(|t| Person::load(w, t)).map(|q| q.body.class);
            if far_enough(o.f_10, f, tk) {
                crate::message_log::order_report(w, crate::message_log::KIND_ORDER_DONE, p.id, p.body.f_84, p.body.pos, o.f_10);
            }
        }
        let obj = w.obj_mut(p.id);
        if let ObjData::T1A(a) = &mut obj.data {
            let k = a.routes.len() as u32;
            a.routes.push(Route { head: o, steps: Vec::new() });
            for l in obj.links.iter_mut().filter(|l| l.field == "route.+0x1C") {
                l.field = "routes_fc.+0x1C";
                l.at = [k, 0, 0];
            }
        }
        obj.links.retain(|l| l.field != "route.+0x1C" && l.field != "route.step");
    }
    p.goals.clear();
    // no current order, no current target: a left-over target link must not shadow the popped order's target (as
    // `lawyer_orders::next_order` and `order_steps::drop_order_pop_queue`)
    w.obj_mut(p.id).links.retain(|l| l.field != "route.+0x1C");
    // OrderQueue_pop 0x5691A0 on +0x88
    let mut start_report = None;
    let obj = w.obj_mut(p.id);
    if let Some(hb) = people::hood_base_mut(&mut obj.data) {
        if !hb.routes.is_empty() {
            let route = hb.routes.remove(0);
            let mut gl: goals::GoalQueue = route.steps.iter().map(people::goal_from_step).collect();
            for l in obj.links.iter().filter(|l| l.field == "routes_88.step" && l.at[0] == 0) {
                if let (Some(g), Some(t)) = (gl.get_mut(l.at[1] as usize), l.target.obj()) {
                    if let Some(off) = people::goal_ref_offset(g.kind()) {
                        g.set_u32(off, people::handle(t));
                    }
                }
            }
            obj.links.retain(|l| !(l.field == "routes_88.step" && l.at[0] == 0));
            for l in obj.links.iter_mut().filter(|l| l.field == "routes_88.+0x1C" && l.at[0] == 0) {
                l.field = "route.+0x1C";
            }
            for l in obj.links.iter_mut().filter(|l| l.field == "routes_88.step" || l.field == "routes_88.+0x1C") {
                l.at[0] = l.at[0].saturating_sub(1);
            }
            let f = order_flags(&route.head);
            if f & 0x20 != 0 && p.body.f_84 & 0x1F != 0xF && f & 2 != 0 {
                start_report = Some(route.head.f_10);
            }
            p.order = Some(route.head);
            p.goals = gl;
        }
    }
    if let Some(t) = start_report {
        crate::message_log::order_report(w, crate::message_log::KIND_ORDER_START, p.id, p.body.f_84, p.body.pos, t);
    }
    let has = p.order.is_some();
    let mut c = ctx(r, w);
    goals::start_goal(&mut p.body, &mut p.goals, has, &mut c);
}

/// `Accountant_clear_orders` 0x4C0E00 (Edit Order of the Audit card in viewing mode, 0x5BA630): every order of
/// his queue `+0x88` deleted (`OrderList_clear` 0x569230), the current order `+0x54` deleted (its goals with it),
/// the list `+0xFC` cleared, `+0x10C` = 0.
pub fn clear_orders(w: &mut World, acc: ObjId) {
    if w.surveys.status == Some(survey::Status::Pending) && survey::available(w,acc) {
        w.surveys.status = Some(survey::Status::Cancelled);
    }
    if let Some(mut p) = Person::load(w, acc) {
        p.order = None;
        p.goals.clear();
        p.store(w);
    }
    let obj = w.obj_mut(acc);
    if let Some(hb) = people::hood_base_mut(&mut obj.data) {
        hb.routes.clear();
    }
    if let ObjData::T1A(a) = &mut obj.data {
        a.routes.clear();
        a.f_10c = 0;
    }
    obj.links.retain(|l| !l.field.starts_with("routes_88.") && !l.field.starts_with("routes_fc.") && !l.field.starts_with("route."));
}

fn accountant_drives(map: &crate::map::Map, me: Pos, car: Option<Pos>, to: Pos) -> bool {
    crate::patrol::point::drives(map, me, car, to)
}

/// The accountant's car `+0xAC`: either the owned vehicle or the vehicle shared by his escorter.
pub fn car_of(w: &World, id: ObjId) -> Option<ObjId> {
    w.staff_vehicle(id)
}

/// The car goal (kind 10) of `Hood1A_tick` 0x4BF5D0, his car `+0xAC` (the same as the lawyer's, 0x75E0E0):
/// - phase 1 (getting in): the door part `+0x16` is asked for (0x615240) every tick; open (0x615360) → that door
///   closes (0x615260), he leaves the map (`Entity_unlink_from_map` 0x712810 at 0x4BF6CE), phase 2; unless `+0x84`
///   bit 7 he joins the car's passengers (unique) and the car drives to the goal's `+0x10` (`Vehicle_go_to`
///   0x617010);
/// - phase 2 (riding): counter + 1, slot `+0x58` when `(old counter + 9) & 0xF == 0`; he stands at the car's place;
/// - phase 3 (getting out): door open → at the door (0x615140, virtual `+4`: back on the map), out of the
///   passengers, the goal popped, the order planned to the goal's `+0x10` (type 0 and that place for the call,
///   `+0x50` = 0), slot `+0x80`, the goal deleted; else the door is asked for;
/// - any other phase: popped and deleted, slot `+0x80`.
fn vehicle_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    use crate::patrol::car_doors;
    let head = p.goals.front().unwrap().clone();
    let car = car_of(w, p.id);
    let part = head.b[0x16];
    match head.b[0xC] {
        1 => {
            let Some(car) = car else { return };
            let open = car_doors::door_open(w, r.d.vehicle_anims, car, part);
            car_doors::request(w, car, part);
            if !open {
                return;
            }
            car_doors::close(w, car, part);
            r.store(w, p);
            w.unlink_from_map(p.id);
            p.goals.front_mut().unwrap().b[0xC] = 2;
            if p.body.f_84 & 0x80 != 0 {
                return;
            }
            crate::car_riders::add_passenger(w, car, p.id);
            crate::patrol::squad::go_to_goal(w, r, p, car, false);
        }
        2 => {
            let old = p.body.counter;
            p.body.counter = old.wrapping_add(1);
            if old.wrapping_add(9) & 0xF == 0 {
                super::messages::deliver_pending(p, w, r);
            }
            if let Some(cp) = car.and_then(|c| w.obj(c).data.entity().map(|e| e.pos.clone())) {
                p.body.pos = Pos { x: cp.x, y: cp.y, sx: cp.f_4 as i8, sy: cp.f_5 as i8 };
            }
        }
        3 => {
            let Some(car) = car else { return };
            if !car_doors::door_open(w, r.d.vehicle_anims, car, part) {
                car_doors::request(w, car, part);
                return;
            }
            super::hood_goals::step_out(p, w, r, car, part);
            crate::car_riders::remove_passenger(w, car, p.id);
            p.goals.pop_front();
            let to = head.pos(0x10);
            let f = p.order.as_ref().map_or(0, order_flags);
            let from = p.body.pos;
            people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
            let has = p.order.is_some();
            let mut c = ctx(r, w);
            goals::start_goal(&mut p.body, &mut p.goals, has, &mut c);
        }
        _ => {
            p.goals.pop_front();
            let has = p.order.is_some();
            let mut c = ctx(r, w);
            goals::start_goal(&mut p.body, &mut p.goals, has, &mut c);
        }
    }
}

/// `Accountant_go` 0x4BFE00: with a car (`+0xAC`), the distance / river tests of `Detective_go` choose the
/// `Accountant_drive` path (0x4BFEE0); otherwise the order is planned on foot (`Order_plan` 0x568870, type 0 for
/// the call) and slot `+0x80` starts it. `Accountant_drive` makes the same door-walk + vehicle goal as `Lawyer_drive`.
fn go(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = &p.order else { return };
    let to = Pos {
        x: o.pos_14.x,
        y: o.pos_14.y,
        sx: o.pos_14.f_4 as i8,
        sy: o.pos_14.f_5 as i8,
    };
    if let Some(car) = car_of(w, p.id) {
        let car_pos = w.obj(car).data.entity().map(|e| Pos {
            x: e.pos.x,
            y: e.pos.y,
            sx: e.pos.f_4 as i8,
            sy: e.pos.f_5 as i8,
        });
        if accountant_drives(r.d.map, p.body.pos, car_pos, to) {
            super::lawyer_orders::drive(p, w, r, car, to);
            return;
        }
    }
    let Some(o) = &p.order else { return };
    let f = order_flags(o);
    let from = p.body.pos;
    // +0x50 = 0 before the call (no goal clearing; the step runs with an empty goal list), then 1
    r.markers.set_planned(p.id, o, true);
    p.goals.clear();
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
    let mut c = ctx(r, w);
    goals::start_goal(&mut p.body, &mut p.goals, true, &mut c);
}

/// The goto / lie low / return step of `Hood1A_tick` (types 0, 13, 16): done → [`next_order`]; phase 0 → phase 1
/// and [`go`] (return to base with `+0x84` bit 23: 0x60B040(25) on the order place +0x14 first, [`super::order_steps::target_spread`]); phase 1 (arrived) → done.
fn go_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, spread: bool) {
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    match phase(f) {
        0 => {
            set_order_flags(o, with_phase(f, 1));
            if spread && p.body.f_84 & 0x80_0000 != 0 {
                super::order_steps::target_spread(p, w, r);
            }
            go(p, w, r);
        }
        1 => set_order_flags(o, f | 1),
        _ => {}
    }
}

/// The audit step 0x4C0780 (disassembly read in run 30; emulator golden `audit_step_golden`). Phase 0: the target
/// `+0x1C` must be a lieutenant / gangster (class 0x1F / 0x1C), else done; the order's place is reset
/// (`Pos_ctor` 0x606340: sub-tiles 0x30) and set to his home tile (`+0x3E`, `+0x3F`), phase 1; a building place
/// (`Pos_is_building` 0x6064C0: tile virtual `+0x20` in 1..=11) → `Pos_street_spot` 0x607530 (the street door,
/// [`crate::path::street_door`]); [`go`] with that place, then the place (home tile, 0x30 / 0x30) is put back.
/// Phase 1 (arrived): `Pos_street_tile_near` 0x609F40(place, gang `+0x84 & 0x1F`) fails → done; passes →
/// `Path_straight` 0x565120(his position, place, run bit 4, 1) into his goals, slot `+0x80`, phase 2.
/// Phase 2: the tile at the place (`Map_tile_at` 0x664D50, virtual `+0x20`) must be of kind 3, 9 or 2, else
/// done; phase 3, accountant `+0xF4` = the target; for the local player's gang (`g_game +0x210`) "Books" (speech
/// 0xE). Phase 3: timer `+0x08` −= game speed while > 0, then done. Done in phase 3 → a stop goal
/// (`GoalList_push_stop(1, 0)`) and slot `+0x80`; done otherwise → [`next_order`].
pub fn audit_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    if f & 1 != 0 {
        if (f >> 8) as u8 & 0x7C == 0xC {
            let mut g = Goal::new(1);
            g.b[0xA] = 1;
            p.goals.push_front(g);
            let mut c = ctx(r, w);
            goals::start_goal(&mut p.body, &mut p.goals, true, &mut c);
        } else {
            next_order(p, w, r);
        }
        return;
    }
    let target = w.obj(p.id).links.iter().find(|l| l.field == "route.+0x1C").and_then(|l| l.target.obj());
    let vkind = |r: &PeopleRun, x: i16, y: i16| crate::new_city::patrol_pos::virtual_kind(r.d.map, x.into(), y.into());
    match phase(f) {
        0 => {
            let t = target.filter(|&t| matches!(w.obj(t).class, Class::T1F | Class::T1C));
            let Some(home) = t.and_then(|t| w.obj(t).data.actor().map(|a| (a.f_3e, a.f_3f))) else {
                set_order_flags(o, f | 1);
                return;
            };
            // Pos_ctor (x = y = -1, sub-tiles 0x30), then the home tile
            o.pos_14 = formats::save::objects::Pos { x: i16::from(home.0), y: i16::from(home.1), f_4: 0x30, f_5: 0x30 };
            set_order_flags(o, with_phase(f, 1));
            let place = o.pos_14.clone();
            if vkind(r, place.x, place.y).is_some_and(|k| (1..=11).contains(&k)) {
                let mut spot = Pos { x: place.x, y: place.y, sx: 0x30, sy: 0x30 };
                if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                    let o = p.order.as_mut().unwrap();
                    o.pos_14 = formats::save::objects::Pos { x: spot.x, y: spot.y, f_4: spot.sx as u8, f_5: spot.sy as u8 };
                }
            }
            go(p, w, r);
            if let Some(o) = p.order.as_mut() {
                o.pos_14 = place;
            }
        }
        1 => {
            let me = (p.body.f_84 & 0x1F) as u8;
            let to = Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
            if !super::order_business::street_tile_near(w, r, me, to.x, to.y) {
                set_order_flags(p.order.as_mut().unwrap(), f | 1);
                return;
            }
            let mut l = crate::path::GoalList::default();
            crate::path::straight(&mut l, r.d.map, p.body.pos, to, ((f >> 4) & 1) as u8, 1);
            for wk in l.goals.into_iter().rev() {
                let mut g = Goal::new(2);
                g.b[4] = wk.flag;
                g.b[8] = wk.dx as u8;
                g.b[9] = wk.dy as u8;
                g.set_pos(0xA, wk.pos);
                g.b[0x10] = wk.run;
                g.b[0x11] = wk.look;
                p.goals.push_front(g);
            }
            let mut c = ctx(r, w);
            goals::start_goal(&mut p.body, &mut p.goals, true, &mut c);
            if let Some(o) = p.order.as_mut() {
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 2));
            }
        }
        2 => {
            if !matches!(vkind(r, o.pos_14.x, o.pos_14.y), Some(3 | 9 | 2)) {
                set_order_flags(o, f | 1);
                return;
            }
            set_order_flags(o, with_phase(f, 3));
            let obj = w.obj_mut(p.id);
            obj.links.retain(|l| l.field != "+0xF4");
            if let Some(t) = target {
                obj.links.push(Link { field: "+0xF4", at: [0; 3], target: Ref::To(t) });
            }
            if super::sounds::is_local(w, p.id) {
                super::sounds::say1(w, p.id, p.body.pos, 0xE); // "Books"
            }
        }
        3 => {
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(i16::from(w.game.city.g_16d8));
            } else {
                set_order_flags(o, f | 1);
            }
        }
        _ => {}
    }
}

pub(crate) fn visited(w: &World, acc: ObjId) -> Option<survey::Visit> {
    let o = hb_current_survey(w, acc)?;
    if phase(order_flags(o)) != 2 { return None; }
    let (block, _) = crate::building_window::tile_index(w, o.pos_4a.x, o.pos_4a.y)?;
    Some(survey::Visit {
        block: block as u32,
        skills: (o.f_12 == 1).then_some([o.f_48, o.f_49]),
    })
}

fn hb_current_survey(w: &World, acc: ObjId) -> Option<&RouteHead> {
    let o = &w.obj(acc).data.hood_base()?.base.base.route.as_ref()?.head;
    (o.f_10 == survey::ORDER).then_some(o)
}

/// This order stays outside. Use the audit's normal journey, not its walk into
/// the home or its target link. Exhausting a failed path is not arrival.
fn survey_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    if phase(f) == 0 {
        let mut spot = Pos { x: o.pos_4a.x, y: o.pos_4a.y, sx: 48, sy: 48 };
        if !crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 31) as u8)
            || (spot.x / 5, spot.y / 5) != (o.pos_4a.x / 5, o.pos_4a.y / 5)
        {
            next_order(p, w, r);
            return;
        }
        o.pos_14 = formats::save::objects::Pos { x: spot.x, y: spot.y, f_4: spot.sx as u8, f_5: spot.sy as u8 };
        set_order_flags(o, with_phase(f, 1));
        go(p, w, r);
        return;
    }
    if (p.body.pos.x, p.body.pos.y) == (o.pos_14.x, o.pos_14.y) {
        // Stay outside, on duty until Accountant_week retires this route.
        set_order_flags(o, with_phase(f, 2));
    } else {
        next_order(p, w, r);
    }
}

/// `Hood1A_tick` 0x4BF5D0. Life state other than 0 / 4 → `HoodBase_tick`. No order → [`next_order`]; still
/// none, in a gang, away from his home tile (`+0x3E`, `+0x3F`) and not `+0x84` bit 7 → a return order (type 0x10)
/// to his home tile, slot `+0x80`. With goals: a head goal other than a car goal (kind 10) → `HoodBase_tick`; the
/// car goal → [`vehicle_goal`]. Without goals the order's step: goto (target x = −1:
/// the order is deleted), lie low, return ([`go_step`]), audit ([`audit_step`]), anything else → [`next_order`].
pub fn tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.order.as_ref().is_some_and(|o| o.f_10 == survey::ORDER)
        && (!survey::enabled(w) || !survey::available(w, p.id) || p.body.f_84 & 0x180080 != 0)
    {
        p.order = None;
        p.goals.clear();
        w.obj_mut(p.id).links.retain(|l| !l.field.starts_with("route."));
    }
    if p.body.life != 0 && p.body.life != 4 {
        people::hoodbase_tick(p, w, r);
        return;
    }
    if p.order.is_none() {
        next_order(p, w, r);
        if p.order.is_some() || p.body.f_84 & 0x80 != 0 {
            return;
        }
        if w.obj(p.id).link("+0x74").and_then(Ref::obj).is_none() {
            return;
        }
        let Some((hx, hy)) = w.obj(p.id).data.actor().map(|a| (i16::from(a.f_3e), i16::from(a.f_3f))) else { return };
        if p.body.pos.x == hx && p.body.pos.y == hy {
            return;
        }
        let mut o = people::new_order(r.next_order_id);
        o.f_10 = 0x10;
        o.pos_14 = formats::save::objects::Pos { x: hx, y: hy, f_4: 0x30, f_5: 0x30 };
        p.order = Some(o);
        let mut c = ctx(r, w);
        goals::start_goal(&mut p.body, &mut p.goals, true, &mut c);
        return;
    }
    if let Some(k) = p.goals.front().map(Goal::kind) {
        if k == 10 {
            vehicle_goal(p, w, r);
        } else {
            people::hoodbase_tick(p, w, r);
        }
        return;
    }
    let o = p.order.as_ref().unwrap();
    match o.f_10 {
        0 if o.pos_14.x == -1 => {
            p.order = None;
            w.obj_mut(p.id).links.retain(|l| l.field != "route.+0x1C");
        }
        0 | 13 => go_step(p, w, r, false),
        16 => go_step(p, w, r, true),
        36 => audit_step(p, w, r),
        survey::ORDER => survey_step(p, w, r),
        _ => next_order(p, w, r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn car_drive_gate_uses_fabricated_map_distances() {
        let map = crate::map::Map::from_spec("size 5 1");
        let me = Pos {
            x: 1,
            y: 0,
            sx: 48,
            sy: 48,
        };
        let car = Some(Pos {
            x: 1,
            y: 0,
            sx: 48,
            sy: 48,
        });
        let far_building = Pos {
            x: 23,
            y: 0,
            sx: 48,
            sy: 48,
        };
        let nearby_building = Pos {
            x: 2,
            y: 0,
            sx: 48,
            sy: 48,
        };

        assert!(accountant_drives(&map, me, car, far_building));
        assert!(!accountant_drives(&map, me, car, nearby_building));
        assert!(!accountant_drives(&map, me, None, far_building));
    }

    /// `Accountant_next_order` 0x4C00A0 with no current order: only the popped order's target is the current target
    /// (a left-over target link must not shadow it; the lawyer's case of private issue #1, seed 393 week 25).
    #[test]
    fn a_left_over_target_does_not_shadow_the_popped_orders_target() {
        use crate::tick::TickState;
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = ObjId(w.objects.iter().position(|o| o.class == Class::T1A).expect("an object of class T1A") as u32);
        let mut others = (0..w.objects.len() as u32).map(ObjId).filter(|&o| o != id && !w.is_removed(o) && w.obj(o).class == Class::Civilian);
        let (old, queued) = (others.next().expect("a first other person"), others.next().expect("a second other person"));
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        let mut p = r.load(&w, id).unwrap();
        p.order = None;
        p.goals.clear();
        let mut serial = 1;
        let head: RouteHead = people::new_order(&mut serial);
        let o = w.obj_mut(id);
        o.links.retain(|l| !l.field.starts_with("route.") && !l.field.starts_with("routes_88."));
        if let Some(c) = people::civ_mut(&mut o.data) {
            c.base.route = None;
        }
        let hb = people::hood_base_mut(&mut o.data).expect("accountant hood base");
        hb.routes.clear();
        hb.routes.push(Route { head, steps: Vec::new() });
        o.links.push(Link { field: "route.+0x1C", at: [0; 3], target: Ref::To(old) });
        o.links.push(Link { field: "routes_88.+0x1C", at: [0; 3], target: Ref::To(queued) });
        next_order(&mut p, &mut w, &mut r);
        let targets: Vec<Ref> = w.obj(id).links.iter().filter(|l| l.field == "route.+0x1C").map(|l| l.target).collect();
        assert_eq!(targets, vec![Ref::To(queued)], "only the popped order's target");
        assert!(p.order.is_some(), "the queued order is current");
    }

    #[test]
    fn far_enough_table() {
        // phase 2 = flags 0x0800 → (flags >> 8) & 0x7C = 8
        assert!(far_enough(0, 0x0800, None));
        assert!(!far_enough(0, 0x0400, None));
        assert!(far_enough(36, 0x0C00, None));
        assert!(!far_enough(36, 0x0800, None));
        assert!(!far_enough(0x14, 0x7C00, None));
        assert!(far_enough(0x14, 0x7C00, Some(0x1C)));
        assert!(far_enough(0x18, 0x1000, Some(0x0F)) && !far_enough(0x18, 0x1000, Some(0x1C)));
        assert!(far_enough(0x19, 0x0C00, None) && !far_enough(0x19, 0x0C04, None));
        assert!(!far_enough(13, 0x7C00, None) && !far_enough(16, 0x7C00, None));
    }
}
