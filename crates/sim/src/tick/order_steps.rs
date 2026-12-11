// SPDX-License-Identifier: GPL-3.0-or-later
//! What a gangster (type 0x1C, also the lieutenant leading his own group) does each tick while carrying out an
//! order: `Hood1C_tick` 0x4C3DD0 without a current order (the next order of the queue, or back to base), and with
//! an order but no goals left: the order's **step function** (docs/systems/orders.md "Step functions",
//! behaviour.md section 6). The player-orderable step dispatch is wired for types 0..31 that have an original
//! handler; see `step` and the per-action modules below. Types 3, 4, 5, 10, 11, 22 and 32+ have no step handler
//! in this dispatch and advance through `Gangster_next_order`; remaining partial behavior is recorded at the
//! corresponding action, goal, and report functions, not as a whole-order stub.

use super::goals::{self, Goal};
use super::hood_goals;
use super::people::{self, order_flags, set_order_flags, Person, PeopleRun};
use crate::behaviour::Pos;
use crate::world::{ObjData, ObjId, Ref, World};

/// Order types without a step function: `Gangster_next_order` at once (3, 4, 5, 10, 11, 22 and ≥ 32).
pub fn has_no_step(order_type: u8) -> bool {
    matches!(order_type, 3 | 4 | 5 | 10 | 11 | 22) || order_type >= 32
}

/// The name of the step function of an order type (`sim::behaviour::order_step_handler` gives the address).
pub fn step_name(order_type: u8) -> &'static str {
    match order_type {
        0 => "Order_goto_step 0x4CB870",
        1 => "guard business step 0x4CBD00",
        2 => "own business step 0x4CC070",
        6 => "buy premises step 0x4CC470",
        7 => "collect protection step 0x4CD730",
        8 => "donate step 0x4CE040",
        9 => "set up business step 0x4CCEF0",
        12 => "explore step 0x4CE760",
        13 => "lie low step 0x4CEB50",
        14 => "patrol step 0x4CEF70",
        15 => "Order_recruit_step 0x4CF0A0",
        16 => "Order_return_to_base_step 0x4CED60",
        17 => "bribe step 0x4D0060",
        18 => "extort step 0x4D0B10",
        19 => "intimidate step 0x4D1200",
        20 => "kidnap step 0x4D45B0",
        21 => "raid step 0x4D2250",
        23 => "ambush step 0x4D2840",
        24 => "assault step 0x4D6060",
        25 => "bomb step 0x4D2950",
        26 => "kill step 0x4D6E40",
        27 => "smash up step 0x4D3290",
        28 => "torch step 0x4D3AB0",
        29 => "tail step 0x4D4460",
        30 => "Order_wait_step 0x4CB0C0",
        31 => "export step 0x4CB340",
        _ => "Gangster_next_order 0x4C5D70",
    }
}

const PHASE: u16 = 0x7C00;

pub(super) fn phase(f: u16) -> u16 {
    (f & PHASE) >> 10
}

pub(super) fn with_phase(f: u16, ph: u16) -> u16 {
    f & !PHASE | (ph << 10)
}

/// The squad of a gangster: the hoods of his list `+0x114`.
fn squad(w: &World, id: ObjId) -> Vec<ObjId> {
    w.obj(id).child_list("hoods").to_vec()
}

/// `Gangster_squad_ready` 0x4C5F70 (slot `+0xD0`): every hood of the squad that has an order other than "stand"
/// (4) waits: its head goal is a stop goal of mode 1 (or a tail goal whose own head is one), any kind-12 goal, or a
/// close combat goal (13) without target in phase 7 (jump table 0x4C618C / 0x4C6178: kind 12 goes straight to
/// "ready", run 49 a; it was tested like 13). Then, for his own kidnap order (type 0x14) whose target `+0x1C` has
/// `+0x84` bit 19 and an order other than 4: the victim's head goal (none: ready) takes the same test
/// (0x4C6078..0x4C6170, run 49 a).
pub fn squad_ready(w: &World, id: ObjId) -> bool {
    let waits = |g: &Goal| match g.kind() {
        1 => g.b[0xA] != 0,
        6 => g.sub.front().is_some_and(|s| s.kind() == 1 && s.b[0xA] != 0),
        12 => true,
        13 => g.u32(8) == 0 && g.b[0xC] == 7,
        _ => false,
    };
    for h in squad(w, id) {
        let Some(p) = Person::load(w, h) else { continue };
        let Some(o) = &p.order else { continue };
        if o.f_10 == 4 {
            continue;
        }
        if !p.goals.front().is_some_and(waits) {
            return false;
        }
    }
    let kidnap = Person::load(w, id).and_then(|me| me.order).is_some_and(|o| o.f_10 == 0x14);
    if kidnap {
        let victim = w.obj(id).links.iter().find(|l| l.field == "route.+0x1C").and_then(|l| l.target.obj());
        if let Some(v) = victim.and_then(|v| Person::load(w, v)) {
            if v.body.f_84 & 0x80000 != 0 && v.order.as_ref().is_some_and(|o| o.f_10 != 4) {
                if let Some(g) = v.goals.front() {
                    return waits(g);
                }
            }
        }
    }
    true
}

pub(super) fn push_stop_wait(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let mut g = Goal::new(1);
    g.b[0xA] = 1;
    p.goals.push_front(g);
    hood_goals::start_goal(p, w, r);
}

pub(super) fn r_ctx<'c>(r: &'c mut PeopleRun, w: &'c mut World) -> people::WorldCtx<'c, 'c> {
    let speed = w.game.city.g_16d8.max(1);
    people::WorldCtx { w, d: r.d, stubs: r.stubs, speed, unsaved: r.unsaved, own: None, markers: &mut *r.markers, next_order_id: &mut *r.next_order_id }
}

fn plan_to_target(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = &p.order else { return };
    let f = order_flags(o);
    let to = Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
    let from = p.body.pos;
    // +0x50 = 0 before the call (no goal clearing; the goal list is empty in an order step anyway), then 1
    r.markers.set_planned(p.id, o, true);
    p.goals.clear();
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
}

/// `Gangster_walk_to_target` 0x4C5810 (the same code as `Detective_go` 0x744A70 on the gangster's fields): with a
/// car (`+0x154`) the drive test of [`crate::patrol::point::drives`] (target more than 0x708 sub-units from the
/// car, unless it is a building near him; or across the river) → slot `+0xE8` [`super::gangster_drive::drive`] to
/// the order's target; otherwise `Order_plan` with the type set to 0 for the call (a path to `+0x14`), slot
/// `+0xC8` (copy the order to the squad) and slot `+0x80` — for a gangster `Hood_start_goal` 0x6F65C0 (vtable
/// 0x77EF60), which does nothing on an empty goal list: no `Person_start_goal` draw when he already stands at the
/// target (emulator golden drv_26).
pub fn walk_to_target(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if let (Some(car), Some(o)) = (super::gangster_drive::car(w, p.id), &p.order) {
        let to = Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
        let car_pos = w.obj(car).data.entity().map(|e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 });
        if crate::patrol::point::drives(r.d.map, p.body.pos, car_pos, to) {
            super::gangster_drive::drive(p, w, r, to);
            return;
        }
    }
    plan_to_target(p, w, r);
    super::gangster_orders::copy_order_to_squad(p, w, r);
    super::hood_goals::start_goal(p, w, r);
}

/// `Gangster_walk_squad` 0x4C56E0(-1): the gangster and every hood of his squad plan a path to the order's
/// target (the hoods' goals are cleared first), then each starts it.
pub fn walk_squad(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    walk_squad_n(p, w, r, -1);
}

/// `Gangster_walk_squad` 0x4C56E0(n) (disassembly 0x4C574B..0x4C5764): with n ≥ 1 the first n hoods of the squad do
/// not walk: each only turns towards the order's target tile (0x5D7E30, [`goals::face_tile`]) and the *gangster's* slot
/// `+0x80` runs again (ECX = himself). Callers: buy 0x4CC470 / donate 0x4CE040 / bribe / intimidate 10; raid / bomb /
/// smash / torch / recruit 1; collect 0 and all others −1 (both: everyone walks).
pub fn walk_squad_n(p: &mut Person, w: &mut World, r: &mut PeopleRun, mut n: i32) {
    let Some(o) = &p.order else { return };
    let f = order_flags(o);
    let to = Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
    let from = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, 0);
    hood_goals::start_goal(p, w, r);
    for h in squad(w, p.id) {
        if n >= 1 {
            n -= 1;
            if let Some(mut hp) = r.load(w, h) {
                let (d, d2) = goals::face_tile(r.d.anims.dirs(hp.body.anim), (hp.body.pos.x, hp.body.pos.y), (to.x, to.y));
                hp.body.dir = d;
                hp.body.dir2 = d2;
                r.store(w, &hp);
            }
            hood_goals::start_goal(p, w, r);
            continue;
        }
        let Some(mut hp) = r.load(w, h) else { continue };
        if hp.order.is_none() {
            continue;
        }
        hp.goals.clear();
        let from = hp.body.pos;
        people::plan_path(r.d.map, &mut w.rng, &mut hp.goals, from, to, ((f >> 4) & 1) as u8, 0);
        hood_goals::start_goal(&mut hp, w, r);
        r.store(w, &hp);
    }
}

/// The class byte (`+0xA`) of the current order's target `+0x1C` (`route.+0x1C`), for `Order_far_enough`.
pub(super) fn order_target_kind(w: &World, id: ObjId) -> Option<u8> {
    let t = w.obj(id).links.iter().find(|l| l.field == "route.+0x1C").and_then(|l| l.target.obj())?;
    w.obj(t).data.entity().map(|e| e.kind)
}

/// `Gangster_next_order` 0x4C5D70: the current order ends (plan order, bit 7 clear, in a gang, bit 1 and
/// `Order_far_enough`: report 0x481860 "I've completed the … order."; `Lieutenant_order_done` 0x495770; the
/// end-of-order speech slot `+0x88` is a stub), the first order of the queue `+0x88` becomes the current one (a plan
/// order with bit 1 starts with report 0x481670 "I'm about to start the … order."), slot `+0xC8` (copy to the
/// squad), slot `+0x80`. First of all `+0x150 &= ~0x10` (bit 4; no writer sets it, docs/systems/flags150.md).
pub fn next_order(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if let Some(b) = crate::street_order::b150(&mut w.obj_mut(p.id).data) {
        *b &= !0x10;
    }
    // run 35 M: `+0xB8 |= 2` on him and on every hood of his squad `+0x114` (0x4C5D85..0x4C5E1x)
    set_b8_bit1(w, p.id, true);
    if let Some(o) = &p.order {
        let f = order_flags(o);
        if f & 0x20 != 0 {
            if f & 0x80 == 0 && p.body.f_84 & 0x1F != 0xF && f & 2 != 0 && super::accountant_orders::far_enough(o.f_10, f, order_target_kind(w, p.id)) {
                crate::message_log::order_report(w, crate::message_log::KIND_ORDER_DONE, p.id, p.body.f_84, p.body.pos, o.f_10);
            }
            if f & 0x80 == 0 || f & 0x8000 != 0 {
                let lt = w.obj(p.id).link("+0xC0").and_then(Ref::obj);
                if let Some(lt) = lt {
                    let head = o.clone();
                    super::order_steps2::lieutenant_order_done(w, p.id, r, lt, &head);
                }
            }
        }
        if crate::behaviour::order_end_speech(o.f_10) {
            // slot +0x88 = Person_alarm_area 0x5DD630 in mode 1: the handlers (+0x5C) of everyone within 5 tiles
            // `p` is written back first and read again after (a hood who sees him in the handler sets his seen byte;
            // the original works in place, as `messages::send_holding`; native Multiplayer 2 week 20 tick 8750)
            let at = p.body.pos;
            r.store(w, p);
            super::squad_enter::alarm_area_mode(w, r, p.id, at, 5, 3, 0x14, 1);
            r.load_into(w, p.id, p);
        }
    }
    drop_order_pop_queue(p, w);
    if p.order.is_some() {
        super::gangster_orders::copy_order_to_squad(p, w, r);
    }
    hood_goals::start_goal(p, w, r);
}

/// The current order `+0x54` deleted (with its goals and its target `+0x1C`), then `OrderQueue_pop` 0x5691A0 of the
/// queue `+0x88` becomes the current order (with its goals and target) and, for a reported plan order (bit 0x20,
/// not 0x80, bit 2, a gang other than 0xF), `MessageLog_report_order_start` 0x481670. Shared by
/// `Gangster_next_order` 0x4C5D70 and `Gangster_cancel_order` 0x4DBF10.
pub(crate) fn drop_order_pop_queue(p: &mut Person, w: &mut World) {
    p.order = None;
    p.goals.clear();
    // the finished order object is deleted with its target `+0x1C` (run 35 B: with an empty queue the link stayed and
    // the next order made later — a return to base — had the old victim as its target; the 64-tick reference repair
    // `Route_target_alive` 0x568E80 then deleted that order, busy week sds.02 tick 2540)
    w.obj_mut(p.id).links.retain(|l| l.field != "route.+0x1C");
    // pop the queue (+0x88 = the hood base's route list, links "routes_88.step" at [route, step, 0])
    let mut start_report = None;
    let obj = w.obj_mut(p.id);
    if let Some(hb) = people::hood_base_mut(&mut obj.data) {
        if !hb.routes.is_empty() {
            let route = hb.routes.remove(0);
            let mut goals: goals::GoalQueue = route.steps.iter().map(people::goal_from_step).collect();
            for l in obj.links.iter().filter(|l| l.field == "routes_88.step" && l.at[0] == 0) {
                if let (Some(g), Some(t)) = (goals.get_mut(l.at[1] as usize), l.target.obj()) {
                    if let Some(off) = people::goal_ref_offset(g.kind()) {
                        g.set_u32(off, people::handle(t));
                    }
                }
            }
            obj.links.retain(|l| !(l.field == "routes_88.step" && l.at[0] == 0));
            // the target of the order becomes the current order's target (`route.+0x1C`)
            obj.links.retain(|l| l.field != "route.+0x1C");
            for l in obj.links.iter_mut().filter(|l| l.field == "routes_88.+0x1C" && l.at[0] == 0) {
                l.field = "route.+0x1C";
            }
            for l in obj.links.iter_mut().filter(|l| l.field == "routes_88.step" || l.field == "routes_88.+0x1C") {
                l.at[0] = l.at[0].saturating_sub(1);
            }
            let f = order_flags(&route.head);
            if f & 0x80 == 0 && f & 0x20 != 0 && f & 2 != 0 && p.body.f_84 & 0x1F != 0xF {
                start_report = Some(route.head.f_10);
            }
            p.order = Some(route.head);
            p.goals = goals;
        }
    }
    if let Some(t) = start_report {
        crate::message_log::order_report(w, crate::message_log::KIND_ORDER_START, p.id, p.body.f_84, p.body.pos, t);
    }
}

/// Run 35 M: `+0xB8` bit 1 (the saved byte `Hood::b_2`, which `Hood_load` 0x6F7D50 reads as the second bit byte) of
/// the gangster `id` and of every hood of his squad `+0x114`: set by `Gangster_next_order` 0x4C5D70, cleared by
/// phase 0 of `Order_assault_step` 0x4D6060 when `+0x150` bits 2-3 are set. Read by `Person_start_goal` 0x5D7110
/// (the body set of a hood running into a close fight, `goals::melee_run_body`).
pub(super) fn set_b8_bit1(w: &mut World, id: ObjId, on: bool) {
    let mut who = vec![id];
    who.extend(w.obj(id).child_list("hoods").iter().copied());
    for h in who {
        if let Some(hood) = crate::actions::hood_part_mut(&mut w.obj_mut(h).data) {
            hood.b_2 = if on { hood.b_2 | 1 } else { hood.b_2 & !1 };
        }
    }
}

/// `*(+0xC0 + 0x179) = 1` (0x4C3F0x in `Hood1C_tick`, 0x4CB2Ex in `Order_wait_step`): the gangster's lieutenant
/// (`+0xC0`, may be himself) is asked to reschedule; his next `Hood1F_tick` 0x496DF0 runs `Lieutenant_reschedule`
/// 0x496310 ([`crate::order_run::reschedule`]) and clears the flag. `+0x179` is saved (`f_179`). No `+0xC0`: nothing.
fn ask_reschedule(w: &mut World, id: ObjId) {
    if let Some(lt) = w.obj(id).link("+0xC0").and_then(Ref::obj) {
        if let ObjData::T1F(l) = &mut w.obj_mut(lt).data {
            l.f_179 = 1;
        }
    }
}

/// `Hood1C_tick` without a current order, mode 0 (the mode bits 2–3 of `+0x150` are not saved: 0 after a load;
/// the meeting modes 1–3 are stubs): `Gangster_next_order`; if the queue was empty and he is away from home
/// (no gang: his home tile `+0x3E/+0x3F`; in a gang: the gang's base spot nearest to him, 0x6E1350
/// [`super::pace::gang_nearest_base`]) a return-to-base order (type 0x10) — unless `+0x84` bit 7; one in a lieutenant's group
/// (`+0xB8` bit 0) asks the lieutenant to reschedule instead.
pub fn no_order(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    next_order(p, w, r);
    if p.order.is_some() {
        return;
    }
    if p.body.f_84 & 0x80 != 0 {
        return;
    }
    let gang = w.obj(p.id).link("+0x74").and_then(Ref::obj);
    let home = match gang {
        None => {
            let a = w.obj(p.id).data.actor();
            a.map(|a| Pos { x: i16::from(a.f_3e), y: i16::from(a.f_3f), sx: 0x30, sy: 0x30 })
        }
        Some(g) => super::pace::gang_nearest_base(w, g, p.body.pos),
    };
    let Some(home) = home else { return };
    if home.x == p.body.pos.x && home.y == p.body.pos.y {
        return;
    }
    // `+0xB8` bit 0 of the one ticking: a lieutenant who leads his own group runs this tick too (run 34 Y2: new
    // city seed 4 tick 70, the lieutenant asked himself to reschedule instead of walking home)
    let in_group = match &w.obj(p.id).data {
        ObjData::T1C(t) => t.base.bits_b8 & 1 != 0,
        ObjData::T1F(t) => t.base.base.bits_b8 & 1 != 0,
        _ => false,
    };
    if gang.is_some() && in_group {
        ask_reschedule(w, p.id);
        return;
    }
    let mut o = people::new_order(r.next_order_id);
    o.f_10 = 0x10;
    o.pos_14 = formats::save::objects::Pos { x: home.x, y: home.y, f_4: home.sx as u8, f_5: home.sy as u8 };
    p.order = Some(o);
    // slot +0xC8 then +0x80 (0x4C3E9x)
    super::gangster_orders::copy_order_to_squad(p, w, r);
    hood_goals::start_goal(p, w, r);
}

/// A current order without goals: its step function.
pub fn step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = &p.order else { return };
    let t = o.f_10;
    match t {
        0 => {
            if o.pos_14.x == -1 {
                p.order = None;
                return;
            }
            goto_step(p, w, r);
        }
        13 => return_step(p, w, r, false),
        16 => return_step(p, w, r, true),
        30 => wait_step(p, w, r),
        29 => super::tail::step(p, w, r),
        7 => super::order_business::step(p, w, r, 7),
        17 => super::order_business::bribe_step(p, w, r),
        6 => super::order_steps2::buy_step(p, w, r),
        24 => super::order_fight::assault_step(p, w, r),
        26 => super::order_fight::kill_step(p, w, r),
        18 => super::order_business::step(p, w, r, 0x12),
        19 => super::order_business::intimidate_step(p, w, r),
        12 => super::order_explore::explore_step(p, w, r),
        14 => block_walk_step(p, w, r, false),
        23 => block_walk_step(p, w, r, true),
        1 => super::order_steps3::guard_step(p, w, r),
        21 => super::order_steps3::raid_step(p, w, r),
        25 | 27 | 28 => super::order_steps3::attack_step(p, w, r, t),
        2 => super::order_steps4::own_business_step(p, w, r),
        8 => super::order_steps4::donate_step(p, w, r),
        9 => super::order_steps4::set_up_step(p, w, r),
        15 => super::order_steps4::recruit_step(p, w, r),
        31 => super::order_steps4::export_step(p, w, r),
        20 => super::order_steps4::kidnap_step(p, w, r),
        t if has_no_step(t) => next_order(p, w, r),
        t => r.stubs.hit(step_name(t)),
    }
}

/// The end of a goto order (flag bit 0), disassembly 0x4CBC3A..0x4CBCE5: bit 8 → `Gangster_next_order`; exactly
/// one of bits 5 / 7 → **wait** (0x1E), flags `& 0x83FE`; both without bit 15 → "stand" (4) behind a stop goal of
/// 0x20 ticks (mode 0) and slot `+0x80`; else (both with bit 15, or neither) `Lieutenant_order_done` 0x495770 of
/// his lieutenant `+0xC0` (this = the lieutenant, arguments order `+4` and him), then wait, flags `& 0x83FE | 0x8000`.
fn order_done(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = p.order.as_mut() else { return };
    let f = order_flags(o);
    if f & 0x100 != 0 {
        next_order(p, w, r);
        return;
    }
    let (plan, gather) = (f & 0x20 != 0, f & 0x80 != 0);
    if plan != gather {
        o.f_10 = 0x1E;
        set_order_flags(o, f & 0x83FE);
        return;
    }
    if plan && f & 0x8000 == 0 {
        let mut g = Goal::new(1);
        g.set_i16(8, 0x20);
        p.goals.push_front(g);
        o.f_10 = 4;
        hood_goals::start_goal(p, w, r);
        return;
    }
    let head = o.clone();
    match w.obj(p.id).link("+0xC0").and_then(Ref::obj) {
        Some(lt) => super::order_steps2::lieutenant_order_done(w, p.id, r, lt, &head),
        None => r.stubs.hit("goto done: Lieutenant_order_done 0x495770 without a lieutenant +0xC0 (the original uses NULL)"),
    }
    let o = p.order.as_mut().unwrap();
    o.f_10 = 0x1E;
    set_order_flags(o, (f & 0x83FE) | 0x8000);
}

/// Phase 0 of a goto order with bit 8 (the "stand" / flight order of `Gangster_flee_group` 0x4CB790, flags 0x110),
/// 0x4CB89x..0x4CB9xx (run 35 B, decompile + disassembly): `Gangster_threat_centre` 0x4C67A0 averages the
/// officers / enemy hoods in sight within 3 tiles, but only when his tile's kind is ≤ 0 **and** > 10 (two signed
/// tests that can never both hold: the scan never runs) — so it returns his own position, `Pos_not_equal` 0x609130
/// says "same", and the other branch (away from the threat, 0x60B1B0) is dead. The order's place becomes his
/// position; within 0x5A0 sub-units (15 tiles) of the gang's HQ (`+0x2D0`) `Pos_jitter` 0x60B470(15), else
/// `Pos_move_towards` 0x60B2D0(HQ, 15); a building place is moved to its street spot (0x607530) for the walk; not
/// in a car (slot `+0xA4`): `Order_plan` from his position (`+0x50` = 0), slot `+0xC8` (the squad copies it), slot
/// `+0x80`; in a car the walk 0x4C5810 ([`walk_to_target`]). Then the place before the street spot is kept, phase
/// 1. No squad-ready test. (Busy week Week 25.011 tick 4284: a gangster's flight order after a detective.)
fn block_walk(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let me = p.body.pos;
    let hq = super::order_business::my_gang(w, p).and_then(|g| match &w.obj(g).data {
        ObjData::Gang(d) => Some(Pos { x: d.pos_2d0.x, y: d.pos_2d0.y, sx: d.pos_2d0.f_4 as i8, sy: d.pos_2d0.f_5 as i8 }),
        _ => None,
    });
    let mut to = me;
    let d = hq.map_or(0, |h| {
        let (dx, dy) = (i64::from(goals::sub_dx(to, h)), i64::from(goals::sub_dy(to, h)));
        ((dx * dx + dy * dy) as f64).sqrt() as i32
    });
    match hq {
        Some(h) if d >= 0x5A0 => {
            // `Pos_move_towards` 0x60B2D0(HQ, 15) (as `tail::move_towards`)
            let len = d.min(15 * 0x60);
            let ang = goals::angle_to(r.d.sin, to, h) as u8;
            let corner = Pos { sx: 0, sy: 0, ..to };
            to = goals::pos_add(corner, goals::vec_x(r.d.sin, ang, len) as i16, goals::vec_y(r.d.sin, ang, len) as i16);
            crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut to);
        }
        _ => {
            let mut ctx = r_ctx(r, w);
            goals::jitter(&mut to, 15, &mut ctx);
        }
    }
    let keep = formats::save::objects::Pos { x: to.x, y: to.y, f_4: to.sx as u8, f_5: to.sy as u8 };
    let mut spot = to;
    if r.d.map.tile(spot.x.into(), spot.y.into()).is_some_and(|t| t.is_building()) {
        crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8);
    }
    if let Some(o) = p.order.as_mut() {
        o.pos_14 = formats::save::objects::Pos { x: spot.x, y: spot.y, f_4: spot.sx as u8, f_5: spot.sy as u8 };
    }
    if super::messages::busy_in_car(p) {
        walk_to_target(p, w, r);
    } else {
        plan_to_target(p, w, r);
        super::gangster_orders::copy_order_to_squad(p, w, r);
        hood_goals::start_goal(p, w, r);
    }
    if let Some(o) = p.order.as_mut() {
        o.pos_14 = keep;
        let f = order_flags(o);
        set_order_flags(o, with_phase(f, 1));
    }
}

/// `Order_goto_step` 0x4CB870: phase 0 — when the squad is ready, set off ([`walk_to_target`], run flag in the
/// in-week mode), phase 1; else wait (stop goal, mode 1). Phase 1 (arrived) — when the squad is ready:
/// `Pos_street_tile_near` 0x609F40 on the target passes → line them up ([`walk_squad`]; slot
/// `+0x8C(x, y, 0xB, 3, 0)` = the arrival alarm), phase 2; fails → [`goto_arrival_failed`]. Phase 2 — when ready:
/// done (no stop goal). Emulator golden: `order_steps4_golden::goto_golden` (run 28). Block orders (bit 8):
/// [`block_walk`].
fn goto_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = order_flags(p.order.as_ref().unwrap());
    if f & 1 != 0 {
        order_done(p, w, r);
        return;
    }
    let ready = squad_ready(w, p.id);
    match phase(f) {
        0 => {
            if f & 0x100 != 0 {
                block_walk(p, w, r);
                return;
            }
            if !ready {
                push_stop_wait(p, w, r);
                return;
            }
            // 0x4CBA18..0x4CBA8D: `+0x150 & 0xC` = 4 → run flag 0x10; a building target → `Pos_street_spot`
            // 0x607530 on the order's place itself (as the collect / guard steps: `path::street_door`), the walk
            // 0x4C5810, then the target back; phase 1
            let st = match &w.obj(p.id).data {
                ObjData::T1C(t) => t.b_0,
                ObjData::T1F(t) => t.base.b_0,
                _ => 0,
            };
            let o = p.order.as_mut().unwrap();
            if st & 0xC == 4 {
                let f = order_flags(o);
                set_order_flags(o, f | 0x10);
            }
            let keep = o.pos_14.clone();
            let to = Pos { x: keep.x, y: keep.y, sx: keep.f_4 as i8, sy: keep.f_5 as i8 };
            if r.d.map.tile(to.x.into(), to.y.into()).is_some_and(|t| (1..11).contains(&t.kind)) {
                let mut spot = to;
                if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                    let o = p.order.as_mut().unwrap();
                    o.pos_14 = formats::save::objects::Pos { x: spot.x, y: spot.y, f_4: spot.sx as u8, f_5: spot.sy as u8 };
                }
            }
            walk_to_target(p, w, r);
            if let Some(o) = p.order.as_mut() {
                o.pos_14 = keep;
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 1));
            }
        }
        1 => {
            if !ready {
                push_stop_wait(p, w, r);
                return;
            }
            // 0x4CBAC9: `Pos_street_tile_near` 0x609F40(order +0x14, gang slot) (its door scan draws)
            let me = (p.body.f_84 & 0x1F) as u8;
            let to = {
                let o = p.order.as_ref().unwrap();
                Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 }
            };
            if !super::order_business::street_tile_near(w, r, me, to.x, to.y) {
                goto_arrival_failed(p, w, r, to, me);
                return;
            }
            walk_squad(p, w, r);
            super::squad_enter::arrival_alarm(p, w, r);
            if let Some(o) = p.order.as_mut() {
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 2));
            }
        }
        2 => {
            // 0x4CBBF7: ready -> done, nothing else; not ready -> the stop goal
            if ready {
                if let Some(o) = p.order.as_mut() {
                    let f = order_flags(o);
                    set_order_flags(o, f | 1);
                }
                return;
            }
            push_stop_wait(p, w, r);
        }
        _ => {
            if let Some(o) = p.order.as_mut() {
                let f = order_flags(o);
                set_order_flags(o, f | 1);
            }
        }
    }
}

/// The failed arrival of the goto step (0x4CBB29..0x4CBBD5): for the human gang (`g_game +0x210` = gangster
/// `+0x74`) `Speech_say` 0x6ABEA0 of phrase `4 + rand() % 2` ("Targetdestroyed1/2", one CRT draw) at the
/// gangster; the order is done (bit 0); on a building target (`Pos_is_building` 0x6064C0) of a gang (slot not 0xF)
/// with flag bit 5 or 7 the gang's log gets "<order> order failed." (`MessageLog_report_order_failed` 0x481290).
fn goto_arrival_failed(p: &mut Person, w: &mut World, r: &mut PeopleRun, to: Pos, me: u8) {
    let gang = super::order_business::my_gang(w, p);
    let human = super::order_business::is_human(w, gang);
    super::sounds::human_say1(w, human, p.id, p.body.pos, super::sounds::Ph::Rand(4, 2));
    if let Some(o) = p.order.as_mut() {
        let f = order_flags(o);
        set_order_flags(o, f | 1);
    }
    if r.d.map.tile(to.x.into(), to.y.into()).is_some_and(|t| t.is_building()) {
        super::order_business::report_failed(w, r, p, me);
    }
}

/// The patrol step 0x4CEF70 (`ambush` = false) and the ambush step 0x4D2840 (true): the block grid `+0x28` empty
/// → done (bit 0). Done: patrol → `Gangster_next_order`; ambush → the same once the squad is ready.
/// Phase 0: squad not ready → wait (stop goal, mode 1, slot `+0x80`); ready → the next point
/// (0x4D9280 = [`crate::patrol::point::pick_point`]: a random set block of the grid, a random network tile in it,
/// pavement sub-tile) becomes the target `+0x14`, phase 1, and the gangster sets off — a patrolling gangster with
/// a car `+0x154` drives (slot `+0xE8`, [`super::gangster_drive::drive`]; no distance test), otherwise (and always for an ambush) [`walk_to_target`].
/// Phase 1 (arrived): bit 8 → bit 8 cleared and `Gangster_wait_order` 0x4DC130 ([`super::order_steps4::wait_order`]);
/// else back to phase 0.
/// Other phases: done.
fn block_walk_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, ambush: bool) {
    let Some(o) = p.order.as_mut() else { return };
    if crate::plans::gcount(&o.grid_28) == 0 {
        let f = order_flags(o);
        set_order_flags(o, f | 1);
    }
    let f = order_flags(o);
    if f & 1 != 0 {
        if !ambush || squad_ready(w, p.id) {
            next_order(p, w, r);
        }
        return;
    }
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let grid = o.grid_28.clone();
            // the original draws for ever (0x748830); run 49 a3: 100000 tries as the patrol callers (10000 could give
            // up early on a one-block grid: about 1600 map blocks, (1 - 1/1600)^10000 = 0.2 %; now e^-62). Only a
            // grid without a set block / network tile ends here (an original hang)
            let Some(to) = crate::patrol::point::pick_point(r.d.map, &mut w.rng, &grid, 100_000) else { return };
            let o = p.order.as_mut().unwrap();
            o.pos_14.x = to.x;
            o.pos_14.y = to.y;
            o.pos_14.f_4 = to.sx as u8;
            o.pos_14.f_5 = to.sy as u8;
            set_order_flags(o, with_phase(f, 1));
            if !ambush && super::gangster_drive::car(w, p.id).is_some() {
                super::gangster_drive::drive(p, w, r, to);
                return;
            }
            walk_to_target(p, w, r);
        }
        1 => {
            if f & 0x100 != 0 {
                set_order_flags(o, f & !0x100);
                super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
            } else {
                set_order_flags(o, with_phase(f, 0));
            }
        }
        _ => set_order_flags(o, f | 1),
    }
}

/// `Order_return_to_base_step` 0x4CED60: as goto; at the base (same tile) phase 2 and done; `+0x84` bit 23
/// moves the target first (0x60B040(25), stub). The lie-low step 0x4CEB50 (`spread` = false) is the same code
/// without that test, and its phase 1 first asks `Pos_street_tile_near` 0x609F40(order `+0x14`, gang slot): none
/// → the order is done at once (no squad walk, no arrival, no failure report; run 35 B, decompile 0x4CEB50).
fn return_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, spread: bool) {
    let f = order_flags(p.order.as_ref().unwrap());
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    let ready = squad_ready(w, p.id);
    match phase(f) {
        0 => {
            if !ready {
                push_stop_wait(p, w, r);
                return;
            }
            if spread && p.body.f_84 & 0x80_0000 != 0 {
                target_spread(p, w, r);
            }
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            if o.pos_14.x == p.body.pos.x && o.pos_14.y == p.body.pos.y {
                // 0x4CEDE0: at the place: phase 2, done, return (no walk)
                set_order_flags(o, with_phase(f, 2) | 1);
                return;
            }
            // phase 1 is written before the walk (0x4CED60 / 0x4CEB50), so the order the squad copies carries it
            set_order_flags(o, with_phase(f, 1));
            // 0x4CEE0x (run 34 Y2): a place in a building (`Pos_is_building` 0x6064C0) is moved to its street spot
            // (`Pos_street_spot` 0x607530, as `Building_street_door`) for the walk, then put back
            let saved = o.pos_14.clone();
            let mut q = Pos { x: saved.x, y: saved.y, sx: saved.f_4 as i8, sy: saved.f_5 as i8 };
            if r.d.map.tile(q.x.into(), q.y.into()).is_some_and(|t| t.is_building()) && crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut q, (p.body.f_84 & 0x1F) as u8) {
                o.pos_14 = formats::save::objects::Pos { x: q.x, y: q.y, f_4: q.sx as u8, f_5: q.sy as u8 };
            }
            walk_to_target(p, w, r);
            if let Some(o) = p.order.as_mut() {
                o.pos_14 = saved;
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 1));
            }
        }
        1 => {
            if !ready {
                push_stop_wait(p, w, r);
                return;
            }
            if !spread {
                // lie low only (0x4CEB50 phase 1): no street tile near the place -> done
                let me = (p.body.f_84 & 0x1F) as u8;
                let to = p.order.as_ref().map(|o| (o.pos_14.x, o.pos_14.y)).unwrap();
                if !super::order_business::street_tile_near(w, r, me, to.0, to.1) {
                    if let Some(o) = p.order.as_mut() {
                        let f = order_flags(o);
                        set_order_flags(o, f | 1);
                    }
                    return;
                }
            }
            walk_squad(p, w, r);
            super::squad_enter::arrival_alarm(p, w, r);
            if let Some(o) = p.order.as_mut() {
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 2));
            }
        }
        2 => {
            // 0x4CEF2x: ready -> done (no stop goal); else the stop goal and slot +0x80 (run 34 Y2: seed 4 tick 294)
            if ready {
                if let Some(o) = p.order.as_mut() {
                    let f = order_flags(o);
                    set_order_flags(o, f | 1);
                }
            } else {
                push_stop_wait(p, w, r);
            }
        }
        _ => {
            if let Some(o) = p.order.as_mut() {
                let f = order_flags(o);
                set_order_flags(o, f | 1);
            }
        }
    }
}

/// The spots of the wait order's phase 0 (0x4CB0C0, run 28 A): a local spot iterator at `at` (0x60BE40: size 0,
/// sign ±1 — one draw) moved onto the street (`Pos_on_network` 0x609060 ? `Pos_pavement_sub` 0x607E80 :
/// `Pos_spiral_to_street` 0x608B00); his next spot (`Pos_spiral_spot` 0x60BAB0) and `Path_plan` (run 0, look 0) in
/// front of his goals (not cleared), his slot `+0x80`; then each hood of `+0x114` in list order: the next spot, an
/// order (`Order_ctor`, one order id) if he has none, else `GoalList_clear`, `Path_plan`, his slot `+0x80`.
fn wait_spots(p: &mut Person, w: &mut World, r: &mut PeopleRun, at: Pos) {
    let map = r.d.map;
    let mut it = super::arrest_marker::Spot { pos: at, f_8: 0, size: 0, f_10: 0, sign: 0 };
    it.sign = if w.rng.next() & 1 == 0 { 1 } else { -1 };
    if crate::path::on_network(map, it.pos.x, it.pos.y) {
        crate::path::pavement_sub(map, &mut w.rng, &mut it.pos);
    } else {
        crate::path::spiral_to_street(map, &mut w.rng, &mut it.pos);
    }
    let s = crate::spot::next_spot(&mut it, map, &mut w.rng);
    let from = p.body.pos;
    people::plan_path(map, &mut w.rng, &mut p.goals, from, s, 0, 0);
    hood_goals::start_goal(p, w, r);
    r.store(w, p);
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let s = crate::spot::next_spot(&mut it, map, &mut w.rng);
        let Some(mut q) = r.load(w, m) else { continue };
        if q.order.is_none() {
            q.order = Some(people::new_order(r.next_order_id));
        } else {
            q.goals.clear();
            w.obj_mut(m).links.retain(|l| l.field != "route.step");
        }
        let from = q.body.pos;
        people::plan_path(map, &mut w.rng, &mut q.goals, from, s, 0, 0);
        hood_goals::start_goal(&mut q, w, r);
        r.store(w, &q);
    }
    // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
    r.load_into(w, p.id, p);
}

/// `Order_wait_step` 0x4CB0C0: phase 0 — the target becomes his own position (`+0x150 & 0xC` = 4: run flag 0x10);
/// unless slot `+0xF4` (0x4E2550: he and all his squad on the pavement or in a building), the spots near him for him and each squad hood ([`wait_spots`]); phase 1. Phase 1 — without bit 15 a stop goal of 12000 ticks (the whole
/// week), with bit 15 a 32-tick stop, the lieutenant reschedules ([`ask_reschedule`]) and the queue `+0x88` is cleared.
fn wait_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = order_flags(p.order.as_ref().unwrap());
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    match phase(f) {
        0 => {
            let pos = p.body.pos;
            let st = match &w.obj(p.id).data {
                ObjData::T1C(t) => t.b_0,
                ObjData::T1F(t) => t.base.b_0,
                _ => 0,
            };
            let o = p.order.as_mut().unwrap();
            o.pos_14 = formats::save::objects::Pos { x: pos.x, y: pos.y, f_4: pos.sx as u8, f_5: pos.sy as u8 };
            if st & 0xC == 4 {
                let f = order_flags(o);
                set_order_flags(o, f | 0x10);
            }
            // slot +0xF4 (0x4E2550): he and every hood of +0x114 stand on the pavement (0x606450) or in a building
            // (0x6064C0) -> no spots
            let map = r.d.map;
            let placed = |q: Pos| map.on_pavement(q) || map.tile(q.x.into(), q.y.into()).is_some_and(|t| t.is_building());
            let all = placed(pos)
                && w.obj(p.id).child_list("hoods").iter().all(|&m| Person::load(w, m).is_none_or(|q| placed(q.body.pos)));
            if !all {
                wait_spots(p, w, r, pos);
            }
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, with_phase(f, 1));
        }
        1 => {
            let mut g = Goal::new(1);
            if f & 0x8000 == 0 {
                g.set_i16(8, 12000);
            } else {
                g.set_i16(8, 0x20);
                ask_reschedule(w, p.id);
                if let Some(hb) = people::hood_base_mut(&mut w.obj_mut(p.id).data) {
                    hb.routes.clear();
                }
                w.obj_mut(p.id).links.retain(|l| !l.field.starts_with("routes_88."));
            }
            p.goals.push_front(g);
            hood_goals::start_goal(p, w, r);
        }
        _ => {}
    }
}

/// The "target spread" 0x60B040(25) (`this` = the current order's place `+0x14`: checked in the disassembly at all
/// five 0x19 call sites, 0x4BFCBF / 0x4C0758 / 0x4CEDCE / 0x75E9A1 / 0x75F918, `ECX` = order `+0x54` (or the case's
/// order register) `+ 0x14`): the place moves to a random enterable building near it
/// ([`crate::gang_ai_handlers7::pos_random_near_world`]).
pub(crate) fn target_spread(p: &mut Person, w: &mut World, r: &PeopleRun) {
    let Some(o) = p.order.as_mut() else { return };
    let mut q = crate::behaviour::Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
    if crate::gang_ai_handlers7::pos_random_near_world(w, r.d.map, &mut q, 25) {
        o.pos_14 = formats::save::objects::Pos { x: q.x, y: q.y, f_4: q.sx as u8, f_5: q.sy as u8 };
    }
}

#[cfg(test)]
mod step_table_tests {
    use super::*;

    /// `Gangster_next_order` 0x4C5D70 runs the next order at once for the types without a step function (3, 4, 5,
    /// 10, 11, 22 and everything 32 and above); the table of names must agree with it at both boundaries.
    #[test]
    fn every_step_function_has_a_name() {
        for t in 0u8..=255 {
            let named = !std::ptr::eq(step_name(t), step_name(32));
            assert_eq!(!has_no_step(t), named, "order type {t}");
        }
        for t in [3u8, 4, 5, 10, 11, 22, 32, 100, 255] {
            assert!(has_no_step(t), "type {t} has no step");
        }
        for t in [0u8, 1, 2, 6, 7, 8, 9, 12, 13, 18, 21, 23, 31] {
            assert!(!has_no_step(t), "type {t} has a step");
        }
    }
}
