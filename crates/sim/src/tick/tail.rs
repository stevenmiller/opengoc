// SPDX-License-Identifier: GPL-3.0-or-later
//! Gangsters tailing someone (helper "tail"): the tail order's step function 0x4D4460 (order type 29) and, in
//! [`gangster_tail_tick`] 0x5DE910 with the car version 0x5DE990 ([`tail_car`]) and the foot version 0x5DF4C0
//! ([`tail_foot`]) of the gangster's tail goal.

use super::goals::{self, Goal};
use super::people::{self, handle, order_flags, set_order_flags, Person, PeopleRun};
use crate::behaviour::Pos;
use crate::path;
use crate::world::{ObjId, World};

/// The goal flags `+0x18` written by `GoalList_push_tail` 0x565B00(target, pos, a, b): `a & 7 | (b & 7) << 3`.
pub fn tail_bits(a: u8, b: u8) -> u32 {
    u32::from(a & 7) | u32::from(b & 7) << 3
}

/// What the tail step does with the order flags `+0x0C` (phase in bits 10–14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAct {
    /// Bit 0 set: `Gangster_next_order` 0x4C5D70.
    Next,
    /// Phase ≥ 1: bit 0 set (done next tick).
    Done(u16),
    /// Phase 0, squad ready: `+0x20` = 0, phase 1 (bits 11–14 cleared), a tail goal pushed.
    Push(u16),
    /// Phase 0, squad not ready: a stop goal (`GoalList_push_stop(1, 0)`) and slot `+0x80`.
    Wait,
}

/// The flag part of the tail step 0x4D4460.
pub fn step_decide(flags: u16, ready: bool) -> StepAct {
    if flags & 1 != 0 {
        return StepAct::Next;
    }
    if (flags & 0x7C00) >> 10 != 0 {
        return StepAct::Done(flags | 1);
    }
    if ready {
        StepAct::Push(flags & 0x87FF | 0x400)
    } else {
        StepAct::Wait
    }
}

/// The tail step 0x4D4460 (order type 29, a gangster / lieutenant without goals): see [`step_decide`]. Pushing:
/// a tail goal (kind 6) on the order's target `+0x1C` at `+0x14`, flags [`tail_bits`](1, 3 if `+0x150` bits 2–3
/// else 4); its "in sight" bit 0x40 is clear (new goal), so slot `+0xBC(0x10, 0, target)` looks for him
/// ([`super::hood_goals::search`]; the gangsters' vtable 0x77EF60 slot `+0xBC` is the hoods' 0x6F7230): found →
/// bit 0x40 and the order's `+0x20` = squad size (`+0x120`) + 1. Then slot `+0xC8` (squad copy 0x4D7B90) and
/// slot `+0x80` (start the head goal).
pub fn step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = &p.order else { return };
    let ready = super::order_steps::squad_ready(w, p.id);
    match step_decide(order_flags(o), ready) {
        StepAct::Next => super::order_steps::next_order(p, w, r),
        StepAct::Done(f) => set_order_flags(p.order.as_mut().unwrap(), f),
        StepAct::Wait => {
            let mut g = Goal::new(1);
            g.b[0xA] = 1;
            p.goals.push_front(g);
            super::hood_goals::start_goal(p, w, r);
        }
        StepAct::Push(f) => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, f);
            o.f_20 = formats::save::objects::Wide(0);
            let at = crate::behaviour::Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
            let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
            let mode = if flags_150(w, p.id) & 0xC == 0 { 4 } else { 3 };
            let mut g = Goal::new(6);
            g.set_u32(8, target.map_or(0, handle));
            g.set_pos(0x10, at);
            g.set_u32(0x18, tail_bits(1, mode));
            p.goals.push_front(g);
            if super::hood_goals::search(p, w, r, target).is_some() {
                let b = p.goals[0].u32(0x18);
                p.goals[0].set_u32(0x18, b | 0x40);
                let n = w.obj(p.id).child_list("hoods").len() as u32;
                p.order.as_mut().unwrap().f_20 = formats::save::objects::Wide(n + 1);
            }
            super::gangster_orders::copy_order_to_squad(p, w, r);
            super::hood_goals::start_goal(p, w, r);
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// The gangster's tail goal (kind 6)
// ------------------------------------------------------------------------------------------------------------

fn target(p: &Person) -> Option<ObjId> {
    p.goals.front().and_then(|g| people::obj_of(g.u32(8)))
}

fn alive(w: &World, id: ObjId) -> bool {
    !w.is_removed(id) && w.obj(id).data.life_state() == Some(0)
}

/// The tail goal's dead-target step (`+0x24 & 0x38000000`, the same in `Hood_tail_tick` 0x5DE7D0 and the car /
/// foot tails 0x5DE990 / 0x5DF4C0): a target that is not alive is looked up by its id (`Game_object_by_id`
/// 0x664E30 on `+0x40`) and kept when the object found is alive, else dropped (run 37 A3: busy week sadasd.01
/// tick 8772, detective 0x1204 follows the new object of his tail target's id; the port dropped it).
pub(crate) fn refresh_target(w: &World, t: ObjId) -> Option<ObjId> {
    if alive(w, t) {
        return Some(t);
    }
    crate::fix_refs::lookup_self(w, t).filter(|&n| alive(w, n))
}

fn pos_of(w: &World, id: ObjId) -> Option<Pos> {
    let e = w.obj(id).data.entity()?;
    Some(Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn is_building(r: &PeopleRun, t: Pos) -> bool {
    r.d.map.tile(t.x.into(), t.y.into()).is_some_and(|x| x.is_building())
}

/// `Pos_distance` 0x60ACF0 in sub-units (truncated square root).
fn distance(a: Pos, b: Pos) -> i32 {
    let (dx, dy) = (i64::from(goals::sub_dx(a, b)), i64::from(goals::sub_dy(a, b)));
    ((dx * dx + dy * dy) as f64).sqrt() as i32
}

/// The seen byte `+0x5C + g` of `t` (g = 0xF: none).
fn seen_byte(w: &World, t: ObjId, g: u8) -> u8 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 0;
    }
    w.obj(t).data.civilian().map_or(0, |c| c.seen_by_gang[usize::from(g)])
}

/// Slot `+0xEC` `Gangster_leave_car` 0x4E2400 ([`super::leave_car::leave_car`]): a car goal (kind 10, not in
/// phase 1) at the head of his list or in his tail goal's sub list → the car parks, the squad's car goals leave
/// their tail sub lists, answer 1.
fn leave_car(p: &mut Person, w: &mut World, r: &mut PeopleRun) -> bool {
    super::leave_car::leave_car(p, w, r)
}

/// The tail goal ends: slot `+0xEC` (in a car: wait), else popped (0x563150) and slot `+0x80`.
fn end_tail(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if leave_car(p, w, r) {
        return;
    }
    p.goals.pop_front();
    super::messages::start_goal(p, w, r);
}

fn pop_start(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    p.goals.pop_front();
    super::messages::start_goal(p, w, r);
}

/// Path_plan 0x564060(own position → `to`, run, 0) into the tail goal's sub list (cleared first), slot `+0xCC`
/// ([`super::squad_walk::squad_walk`]) and slot `+0x80`.
fn plan_sub(p: &mut Person, w: &mut World, r: &mut PeopleRun, to: Pos, run: u8) {
    let from = p.body.pos;
    if let Some(g) = p.goals.front_mut() {
        g.sub.clear();
        people::plan_path(r.d.map, &mut w.rng, &mut g.sub, from, to, run, 0);
    }
    super::squad_walk::squad_walk(p, w, r);
    super::messages::start_goal(p, w, r);
}

/// `Tail_walk_to` 0x5E03A0(pos, run): with a car (`+0x154`, slot `+0xE4`) and more than 10 tiles away he drives
/// (slot `+0xE8`: gangsters / lieutenants [`super::gangster_drive::drive`] to `pos`; detectives / FBI leaders
/// `Detective_drive` 0x744B60 / 0x582290 ([`crate::patrol::squad::drive`]), whose vehicle goals go to their
/// order's target); in a car goal
/// (slot `+0xEC` and the head is kind 10) nothing; else a path into the tail goal's sub list (the head is the tail
/// goal here), slot `+0xCC`, slot `+0x80`.
fn walk_to(p: &mut Person, w: &mut World, r: &mut PeopleRun, to: Pos, car: bool) {
    if car && distance(p.body.pos, to) / 0x60 > 10 {
        if matches!(p.body.class, 0x1C | 0x1F) {
            super::gangster_drive::drive(p, w, r, to);
        } else if let Some(c) = w.obj(p.id).child_list("vehicle").first().copied() {
            // detectives / FBI leaders (run 31 B): `Detective_drive` 0x744B60 / 0x582290; the vehicle goals go to
            // the order's target, only a car he already rides in goes to `to`
            crate::patrol::squad::drive(p, w, r, c, to);
        }
        return;
    }
    if leave_car(p, w, r) && p.goals.front().is_some_and(|g| g.kind() == 10) {
        return;
    }
    plan_sub(p, w, r, to, 1);
}

fn sub_empty(p: &Person) -> bool {
    p.goals.front().is_none_or(|g| g.sub.is_empty())
}

fn set_phase(p: &mut Person, ph: u8) {
    if let Some(g) = p.goals.front_mut() {
        g.b[0x1C] = ph;
    }
}

/// The tail goal's `+0x10` place set to `t`.
fn set_place(p: &mut Person, t: Pos) {
    set_tail_place(&mut p.goals, t);
}

fn set_tail_place(goals: &mut super::goals::GoalQueue, t: Pos) {
    // Tail_walk_to can move a vehicle goal in front of the captured tail goal.
    if let Some(g) = goals.iter_mut().find(|g| g.kind() == 6) {
        g.set_pos(0x10, t);
    }
}

/// Slot `+0xBC(0x10, 0, t)` of the tailer: hoods `Hood_search` 0x6F7230, detectives / FBI leaders
/// `Officer_find_near` 0x51A550 / 0x428AE0 (run 30 E).
fn look_find(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    if matches!(p.body.class, 0x11..=0x14) {
        return crate::patrol::steps::find_near(p, w, r, t);
    }
    super::hood_goals::search(p, w, r, Some(t)).is_some()
}

/// Slot `+0x44` on `t`: hoods [`super::hood_goals::can_see`], detectives / FBI leaders `Police_can_see` 0x5199B0 /
/// 0x427FE0 (run 30 E).
fn look_see(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    if matches!(p.body.class, 0x11..=0x14) {
        return crate::patrol::officer::can_see(w, r, p.body.pos, t);
    }
    super::hood_goals::can_see(p, w, r, t)
}

/// Slot `+0xE4` (his car): a gangster's / lieutenant's `+0x154`, a detective's `+0xB8` / FBI leader's `+0xB4` (list
/// `vehicle`; run 30 E).
fn has_car(w: &World, p: &Person) -> bool {
    if matches!(p.body.class, 0x12 | 0x14) {
        return !w.obj(p.id).child_list("vehicle").is_empty();
    }
    w.obj(p.id).link("+0x154").and_then(crate::world::Ref::obj).is_some()
}

/// `Gangster_tail_tick` 0x5DE910 on a head that is not a tail goal: a new goal in the block of the tail goal
/// `Hood1C_tick` read before (`tick::goal_pool`). Its order-type switch's default pops the head and deletes it
/// (`GoalList_pop_head` from 0x5DE93A, emulator X probes run 36 A4; no slot `+0x80`). A tail order type would
/// run the car / foot tail code on that goal: not reproduced (a counted stub).
pub fn gangster_tail_tick_other(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let _ = w;
    let t = p.order.as_ref().map_or(0, |o| o.f_10);
    if matches!(t, 0x0F | 0x14 | 0x18 | 0x1A | 0x1D) {
        r.stubs.hit("Gangster_tail_tick on a new goal in the old tail goal's block with a tail order type");
        return;
    }
    super::goal_pool::free_list(p.id, p.goals.front());
    p.goals.pop_front();
}

/// `Gangster_tail_tick` 0x5DE910 (the head goal is a tail goal): for orders 0xF, 0x14, 0x18, 0x1A, 0x1D the car
/// version 0x5DE990 when he has a car (`+0x154`, slot `+0xE4`), else the foot version 0x5DF4C0; any
/// other order type pops the goal and slot `+0x80`.
pub fn gangster_tail_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.goals.front().is_none_or(|h| h.kind() != 6) {
        return;
    }
    let t = p.order.as_ref().map_or(0, |o| o.f_10);
    if !matches!(t, 0x0F | 0x14 | 0x18 | 0x1A | 0x1D) {
        pop_start(p, w, r);
        return;
    }
    if has_car(w, p) {
        tail_car(p, w, r);
    } else {
        tail_foot(p, w, r);
    }
}

/// The gangster's tail goal with a car, 0x5DE990 (also detectives 0x12 / 0x14; other classes return at once).
/// Goal fields: `+8` target, `+0xC` sub list, `+0x10` place, `+0x18` bits 0–2 kind of tail, 3–5 mode, bit 6 in
/// sight, `+0x1C` phase.
/// - The gang g: `+0x84 & 0x1F` (0xF for detectives). A dead target is looked up by id and dropped when dead;
///   none → slot `+0xEC`, pop, slot `+0x80`.
/// - Every `32 / speed` ticks (offset 16): not in sight → slot `+0xBC(0x10, 0, target)` → bit 6 and message 2 to
///   himself; in sight and slot `+0x44` lost → bit 6 cleared and message 5 (both recount the order's `+0x20`).
/// - `seen` = the target's seen byte for g. The order's `+0x20` < 1 and not on the target's building tile:
///   phase 4 and the target on a building tile → phase 2, place = target, walk there and `Tail_follow`; `seen`
///   and phase ≠ 2 → the same. Otherwise (`+0x20` ≥ 1 or with him in a building): `close`; a phase ≠ 4 becomes
///   4, slot `+0xEC`, the sub list cleared, slots `+0xCC`, `+0x80`.
/// - Phases: see the code (0 start by mode, 1 near a club / spot slots `+0xDC` / `+0xE0` (stubs), 2 follow,
///   3 lost, 4 close by kind 1–4), then `Tail_follow` 0x5E0160.
pub fn tail_car(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let g: u8 = match p.body.class {
        0x12 | 0x14 => 0xF,
        0x1C | 0x1F => (p.body.f_84 & 0x1F) as u8,
        _ => return,
    };
    if let Some(t) = target(p) {
        if !alive(w, t) {
            let n = refresh_target(w, t);
            if let Some(h) = p.goals.front_mut() {
                h.set_u32(8, n.map_or(0, handle));
            }
        }
    }
    let Some(t) = target(p) else {
        end_tail(p, w, r);
        return;
    };
    let Some(tp) = pos_of(w, t) else {
        end_tail(p, w, r);
        return;
    };
    let speed = w.game.city.g_16d8.max(1);
    let per = (32 / u32::from(speed)).max(1);
    if (u32::from(p.body.counter) + 0x10) % per == 0 {
        let bits = p.goals.front().map_or(0, |h| h.u32(0x18));
        if bits & 0x40 == 0 {
            // slot +0xBC(0x10, 0, target): the decompiler shows two arguments, but the target is pushed before the
            // branch (0x5DEA92 `PUSH EDI`; the other branch's slot +0x44 takes the same push; run 35 M, disassembly)
            if look_find(p, w, r, t) {
                p.goals[0].set_u32(0x18, bits | 0x40);
                super::messages::on_message(p, w, r, Some(p.id), 2);
            }
        } else if !look_see(p, w, r, t) {
            p.goals[0].set_u32(0x18, bits & !0x40);
            super::messages::on_message(p, w, r, Some(p.id), 5);
        }
        if p.goals.front().is_none_or(|h| h.kind() != 6) {
            // not reachable (run 49 a3): codes 2 / 5 from himself are dropped by the hood, person and staff handlers
            // (`from` = himself) and only counted by `Gangster_on_message` 0x4C9A60 (count_tails); the head stays
            return;
        }
    }
    let car = true;
    let seen = g != 0xF && seen_byte(w, t, g) != 0;
    let me = p.body.pos;
    let count = p.order.as_ref().map_or(0, |o| o.f_20.0 as i32);
    let mut close = false;
    if count < 1 && !((tp.x, tp.y) == (me.x, me.y) && is_building(r, me)) {
        let ph = p.goals[0].b[0x1C];
        if (ph == 4 && is_building(r, tp)) || (seen && ph != 2) {
            set_phase(p, 2);
            set_place(p, tp);
            walk_to(p, w, r, tp, car);
            follow_captured_tail(p, w, r);
            return;
        }
    } else {
        close = true;
        if p.goals[0].b[0x1C] != 4 {
            set_phase(p, 4);
            if leave_car(p, w, r) {
                return;
            }
            p.goals[0].sub.clear();
            super::squad_walk::squad_walk(p, w, r);
            super::messages::start_goal(p, w, r);
        }
    }
    if p.goals.front().is_none_or(|h| h.kind() != 6) {
        // not reachable (run 49 a4): slot +0x80 never pops or replaces a kind-6 head - `Hood_start_goal` 0x6F65C0
        // pops only an unarmed shoot head (kind 3), the officers' 0x519470 / 0x4279C0 and `Person_start_goal`
        // 0x5D7110 pop nothing; slot +0xCC (squad walk) edits the hoods' lists, slot +0xEC answering 0 changes none
        return;
    }
    let bits = p.goals[0].u32(0x18);
    let mode = (bits >> 3) & 7;
    let place = p.goals[0].pos(0x10);
    match p.goals[0].b[0x1C] {
        0 => {
            match mode {
                1..=3 => {
                    if place.x == -1 {
                        end_tail(p, w, r);
                        return;
                    }
                    set_phase(p, 2);
                }
                4 => {}
                _ => {
                    end_tail(p, w, r);
                    return;
                }
            }
            if g == 0xF {
                if place.x == -1 {
                    end_tail(p, w, r);
                    return;
                }
                set_phase(p, 2);
                set_place(p, tp);
                walk_to(p, w, r, tp, car);
            } else {
                let tc = class_of(w, t);
                let tg = w.obj(t).data.hood_base().map_or(0, |h| h.flags & 0x1F) as u8;
                let hood = (0x1A..0x20).contains(&tc);
                if place.x == -1
                    || (hood && tc != 0x1E && (tc != 0x1C || flags_150(w, t) & 1 == 0) && (tg != 0xF || tc == 0x1D))
                {
                    set_phase(p, 1);
                } else {
                    set_phase(p, 2);
                    set_place(p, tp);
                    walk_to(p, w, r, tp, car);
                }
            }
        }
        1 => {
            if sub_empty(p) && !phase1(p, w, r, t, true) {
                return;
            }
        }
        2 => {
            if !seen {
                if sub_empty(p) {
                    if (me.x, me.y) == (place.x, place.y) {
                        set_phase(p, 3);
                        // 0x60B2D0(target, 0x14): from his position towards the target, at most 20 tiles
                        let to = move_towards(w, r, me, tp, 0x14);
                        walk_to(p, w, r, to, car);
                    } else {
                        walk_to(p, w, r, place, car);
                    }
                }
            } else if sub_empty(p) {
                walk_to(p, w, r, place, car);
            } else {
                if distance(me, tp) - distance(me, place) < 0 {
                    walk_to(p, w, r, place, car);
                }
                set_place(p, tp);
            }
        }
        3 => {
            if sub_empty(p) {
                if mode == 4 && g != 0xF {
                    set_phase(p, 1);
                } else {
                    end_tail(p, w, r);
                    return;
                }
            }
        }
        4 => {
            if !close {
                set_phase(p, 2);
                p.goals[0].sub.clear();
                super::squad_walk::squad_walk(p, w, r);
                super::messages::start_goal(p, w, r);
            } else {
                set_place(p, tp);
                let same_bld = (tp.x, tp.y) == (me.x, me.y) && is_building(r, me);
                match bits & 7 {
                    1 => close_follow(p, w, r, tp),
                    2 => {
                        pop_start(p, w, r);
                        return;
                    }
                    3 | 4 => {
                        // slots +0xC4 0x4E1D30 / +0xD8 0x4E1E30 (tick::order_fight)
                        let strong = if bits & 7 == 3 { super::order_fight::strong_c4(p, w, r, c4_at(w, t, tp)) } else { super::order_fight::strong_d8(p, w, r, tp) };
                        if strong || same_bld {
                            pop_start(p, w, r);
                            return;
                        }
                        if sub_empty(p) {
                            plan_sub(p, w, r, tp, 1);
                        }
                    }
                    _ => {
                        pop_start(p, w, r);
                        return;
                    }
                }
            }
        }
        _ => {
            pop_start(p, w, r);
            return;
        }
    }
    follow_captured_tail(p, w, r);
}

fn follow_captured_tail(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    // 0x5DF45A passes the captured tail goal even if walk_to put a car goal ahead of it.
    if let Some(i) = p.goals.iter().position(|h| h.kind() == 6) {
        super::hood_goals::tail_follow_at(p, w, r, i);
    }
}

/// Phase 4, tail kind 1 (keep close): no sub goal → a path to the target; a stop goal (kind 1) and more than
/// 0x120 sub-units (3 tiles) off in x or y → a new path; otherwise within 0xC0 (2 tiles) both ways → slot `+0xF4`
/// ([`squad_settled`]; yes: a 16-tick stop in the sub list, slot `+0xCC`, `+0x80`); farther, a walk goal (kind 2) walking away from him (its step bytes
/// `+8` / `+9` opposite to the sign of the offset) → a new path; any other goal → a new path.
fn close_follow(p: &mut Person, w: &mut World, r: &mut PeopleRun, tp: Pos) {
    let me = p.body.pos;
    let Some(h) = p.goals[0].sub.front() else {
        plan_sub(p, w, r, tp, 1);
        return;
    };
    let (dx, dy) = (goals::sub_dx(me, tp).abs(), goals::sub_dy(me, tp).abs());
    match h.kind() {
        1 => {
            if dx > 0x120 || dy > 0x120 {
                plan_sub(p, w, r, tp, 1);
            }
        }
        _ if dx < 0xC0 && dy < 0xC0 => {
            // slot +0xF4 (run 35 M2): yes → the sub list cleared, a 16-tick stop goal (0, 0x10), slot +0xCC, +0x80
            if squad_settled(p, w, r) {
                if let Some(g) = p.goals.front_mut() {
                    g.sub.clear();
                    let mut s = super::goals::Goal::new(1);
                    s.set_i16(8, 0x10);
                    g.sub.push_front(s);
                }
                super::squad_walk::squad_walk(p, w, r);
                super::messages::start_goal(p, w, r);
            }
        }
        2 => {
            if walking_away(h, me, tp) {
                plan_sub(p, w, r, tp, 1);
            }
        }
        _ => plan_sub(p, w, r, tp, 1),
    }
}

/// Slot `+0xF4` of the tailing classes (run 35 M2, disassembly): gangsters / lieutenants 0x4E2550 (squad `+0x114`),
/// detectives 0x74AF20 (`+0x98`), FBI leaders 0x5878C0 (`+0x94`): he and every squad member stand on pavement
/// (`Pos_on_pavement` 0x606450) or on a building tile (`Pos_is_building` 0x6064C0). Run 36 H: emulator cases
/// (`tests/run36_squad_settled.rs`, `tools/settledcases.py`): 48 direct calls of 0x4E2550 (gangsters 0x12B3, 0x1316,
/// lieutenant 0x19D1) and 0x74AF20 (detective 0x10B5) with him and up to three added members on pavement, street and
/// building tiles at random sub-tile spots, the answer equal (the FBI leader's 0x5878C0 has no case). Run 36 F3: the
/// whole tick through the tail goal on foot (`melee_golden::tail_foot_golden`, `tools/meleecases.py gentail`): 66 cases of
/// `Hood1C_tick`, 7 of them settled (stop goal pushed), the others not, equal.
pub fn squad_settled(p: &Person, w: &World, r: &PeopleRun) -> bool {
    let map = r.d.map;
    let ok = |pos: Pos| map.on_pavement(pos) || map.tile(pos.x.into(), pos.y.into()).is_some_and(|t| t.is_building());
    let mut res = ok(p.body.pos);
    let list = match p.body.class {
        0x1C | 0x1F => "hoods",
        _ => "members",
    };
    for m in w.obj(p.id).child_list(list).to_vec() {
        if let Some(e) = w.obj(m).data.entity() {
            if !ok(Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 }) {
                res = false;
            }
        }
    }
    res
}

/// A walk goal (kind 2) whose step bytes `+8` / `+9` point away from `tp` (0x608010 / 0x608050: the signs of the
/// offset from his position): `Pos_sign_dx`(this = his `+4`, arg = the head goal's place `+0x10`, = `tp` after
/// `set_place`), 0x5DFDA7..0x5DFDBC (foot) and 0x5DF20C..0x5DF221 (car), run 49 a.
fn walking_away(h: &Goal, me: Pos, tp: Pos) -> bool {
    let sx = goals::sub_dx(me, tp).signum();
    let sy = goals::sub_dy(me, tp).signum();
    let (bx, by) = (i32::from(h.i8(8)), i32::from(h.i8(9)));
    (bx != 0 && bx + sx == 0) || (by != 0 && by + sy == 0)
}

// ------------------------------------------------------------------------------------------------------------
// The tail goal on foot, 0x5DF4C0
// ------------------------------------------------------------------------------------------------------------

/// Slot `+0xCC` ([`super::squad_walk::squad_walk`]) and slot `+0x80` (start the head goal).
fn cc_start(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    super::squad_walk::squad_walk(p, w, r);
    super::messages::start_goal(p, w, r);
}

/// 0x564060(his position → `to`, run, 0) into the tail goal's sub list (pushed in front, not cleared).
fn plan_raw(p: &mut Person, w: &mut World, r: &mut PeopleRun, to: Pos, run: u8) {
    let from = p.body.pos;
    if let Some(g) = p.goals.front_mut() {
        people::plan_path(r.d.map, &mut w.rng, &mut g.sub, from, to, run, 0);
    }
}

/// 0x565C30(mode, ticks) on the tail goal's sub list: a stop goal in front.
fn sub_push_stop(p: &mut Person, mode: u8, ticks: i16) {
    if let Some(h) = p.goals.front_mut() {
        let mut g = Goal::new(1);
        g.b[0xA] = mode;
        g.set_i16(8, ticks);
        h.sub.push_front(g);
    }
}

fn sub_clear(p: &mut Person) {
    if let Some(h) = p.goals.front_mut() {
        h.sub.clear();
    }
}

/// Phase 4 kinds 3 / 4 after the strength test: no sub goal → a path to the place (not cleared), slots `+0xCC`,
/// `+0x80`; a walk goal walking away from the target → cleared, new path, slots `+0xCC`, `+0x80`.
fn close_walk(p: &mut Person, w: &mut World, r: &mut PeopleRun, tp: Pos) {
    let me = p.body.pos;
    match p.goals[0].sub.front() {
        None => {
            plan_raw(p, w, r, tp, 1);
            cc_start(p, w, r);
        }
        Some(h) if h.kind() == 2 && walking_away(h, me, tp) => plan_sub(p, w, r, tp, 1),
        Some(_) => {}
    }
}

/// The gangster's tail goal on foot, 0x5DF4C0 (also detectives 0x12 / 0x14). The same shape as [`tail_car`] but
/// the paths are planned straight into the goal's sub list (0x5631B0 clear, 0x564060) and the goal pops without
/// the car test (slot `+0xEC`). Differences from the car version:
/// - Not close: phase 4 with the target on a building tile → sub list cleared, a path (run 0) to him, slots
///   `+0xCC`, `+0x80`, `Tail_follow`, done. `seen` and phase ≠ 2 → phase 2, place = target, the sub list cleared
///   (no path: phase 2 plans it), slots `+0xCC`, `+0x80`, on to the phases.
/// - Phase 0 modes 1–3 with a place: phase 2 and return (no `Tail_follow`).
/// - Phase 1: own tile a club 0x60B900 / spot slots `+0xDC` / `+0xE0` with a 0x50-tick stop (stub: waits).
/// - Phase 3 done in mode 4 → phase 1, the sub list cleared, slots `+0xCC`, `+0x80`.
/// - Phase 4 kinds 3 / 4 also re-plan when the walk goal walks away from him.
pub fn tail_foot(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let g: u8 = match p.body.class {
        0x12 | 0x14 => 0xF,
        0x1C | 0x1F => (p.body.f_84 & 0x1F) as u8,
        _ => return,
    };
    if let Some(t) = target(p) {
        if !alive(w, t) {
            let n = refresh_target(w, t);
            if let Some(h) = p.goals.front_mut() {
                h.set_u32(8, n.map_or(0, handle));
            }
        }
    }
    let (Some(t), Some(tp)) = (target(p), target(p).and_then(|t| pos_of(w, t))) else {
        pop_start(p, w, r);
        return;
    };
    let speed = w.game.city.g_16d8.max(1);
    let per = (32 / u32::from(speed)).max(1);
    if (u32::from(p.body.counter) + 0x10) % per == 0 {
        let bits = p.goals[0].u32(0x18);
        if bits & 0x40 == 0 {
            // slot +0xBC(0x10, 0, target): the decompiler shows two arguments, but the target is pushed before the
            // branch (0x5DF5AE `PUSH EBX`; the other branch's slot +0x44 takes the same push; run 35 M, disassembly)
            if look_find(p, w, r, t) {
                p.goals[0].set_u32(0x18, bits | 0x40);
                super::messages::on_message(p, w, r, Some(p.id), 2);
            }
        } else if !look_see(p, w, r, t) {
            p.goals[0].set_u32(0x18, bits & !0x40);
            super::messages::on_message(p, w, r, Some(p.id), 5);
        }
        if p.goals.front().is_none_or(|h| h.kind() != 6) {
            return; // not reachable: as the car version above (codes 2 / 5 to himself never pop the head)
        }
    }
    let seen = g != 0xF && seen_byte(w, t, g) != 0;
    let me = p.body.pos;
    let count = p.order.as_ref().map_or(0, |o| o.f_20.0 as i32);
    let mut close = false;
    if count < 1 && !((tp.x, tp.y) == (me.x, me.y) && is_building(r, me)) {
        let ph = p.goals[0].b[0x1C];
        if ph == 4 && is_building(r, tp) {
            set_phase(p, 2);
            sub_clear(p);
            set_place(p, tp);
            plan_raw(p, w, r, tp, 0);
            cc_start(p, w, r);
            super::hood_goals::tail_follow(p, w, r);
            return;
        }
        if seen && ph != 2 {
            set_phase(p, 2);
            set_place(p, tp);
            sub_clear(p);
            cc_start(p, w, r);
        }
    } else {
        close = true;
        if p.goals[0].b[0x1C] != 4 {
            set_phase(p, 4);
            sub_clear(p);
            cc_start(p, w, r);
        }
    }
    if p.goals.front().is_none_or(|h| h.kind() != 6) {
        return; // not reachable (run 49 a4): as the car version above (slot +0x80 keeps a kind-6 head)
    }
    let bits = p.goals[0].u32(0x18);
    let mode = (bits >> 3) & 7;
    let place = p.goals[0].pos(0x10);
    match p.goals[0].b[0x1C] {
        0 => match mode {
            1..=3 => {
                if place.x == -1 {
                    pop_start(p, w, r);
                } else {
                    set_phase(p, 2);
                }
                return;
            }
            4 => {
                let to_one = if g == 0xF {
                    if place.x == -1 {
                        pop_start(p, w, r);
                        return;
                    }
                    false
                } else {
                    let tc = class_of(w, t);
                    let tg = w.obj(t).data.hood_base().map_or(0, |h| h.flags & 0x1F) as u8;
                    let hood = (0x1A..0x20).contains(&tc);
                    place.x == -1
                        || (hood && tc != 0x1E && (tc != 0x1C || flags_150(w, t) & 1 == 0) && (tg != 0xF || tc == 0x1D))
                };
                if to_one {
                    set_phase(p, 1);
                } else {
                    set_phase(p, 2);
                    set_place(p, tp);
                    plan_sub(p, w, r, tp, 1);
                }
            }
            _ => {
                pop_start(p, w, r);
                return;
            }
        },
        1 => {
            if sub_empty(p) && !phase1(p, w, r, t, false) {
                return;
            }
        }
        2 => {
            if !seen {
                if sub_empty(p) {
                    if (me.x, me.y) != (place.x, place.y) {
                        plan_sub(p, w, r, place, 1);
                    } else {
                        set_phase(p, 3);
                        // 0x60B2D0(target, 0x14): as in the car version
                        let to = move_towards(w, r, me, tp, 0x14);
                        plan_raw(p, w, r, to, 1);
                        cc_start(p, w, r);
                    }
                }
            } else if sub_empty(p) {
                plan_sub(p, w, r, place, 1);
            } else {
                if distance(me, tp) - distance(me, place) < 0 {
                    plan_sub(p, w, r, place, 1);
                }
                set_place(p, tp);
            }
        }
        3 => {
            if sub_empty(p) {
                if mode == 4 && g != 0xF {
                    set_phase(p, 1);
                    sub_clear(p);
                    cc_start(p, w, r);
                } else {
                    pop_start(p, w, r);
                    return;
                }
            }
        }
        4 => {
            if !close {
                set_phase(p, 2);
                sub_clear(p);
                cc_start(p, w, r);
            } else {
                set_place(p, tp);
                let same_bld = (tp.x, tp.y) == (me.x, me.y) && is_building(r, me);
                match bits & 7 {
                    1 => close_follow(p, w, r, tp),
                    3 | 4 => {
                        // slots +0xC4 0x4E1D30 / +0xD8 0x4E1E30 (tick::order_fight)
                        let strong = if bits & 7 == 3 { super::order_fight::strong_c4(p, w, r, c4_at(w, t, tp)) } else { super::order_fight::strong_d8(p, w, r, tp) };
                        if strong || same_bld {
                            pop_start(p, w, r);
                            return;
                        }
                        close_walk(p, w, r, tp);
                    }
                    _ => {
                        pop_start(p, w, r);
                        return;
                    }
                }
            }
        }
        _ => {
            pop_start(p, w, r);
            return;
        }
    }
    if p.goals.front().is_some_and(|h| h.kind() == 6) {
        super::hood_goals::tail_follow(p, w, r);
    }
}

/// The saved tile at (x, y) (blocks of 5 × 5, the file order of `Map::from_game`).
fn save_tile(w: &World, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    if x < 0 || y < 0 || x >= bw * 5 {
        return None;
    }
    let b = c.blocks.get(((y / 5) * bw + x / 5) as usize)?;
    b.tiles.get(((y % 5) * 5 + x % 5) as usize)
}

/// 0x60B900: the tile at `t` is a kind-3 building whose business (slot `+0x12C`, `+0x44`) is 0x5B or 0x39
/// (the clubs that house hoods).
pub fn club_tile(w: &World, t: Pos) -> bool {
    use formats::save::city::TileBody;
    save_tile(w, t.x.into(), t.y.into())
        .is_some_and(|x| matches!(&x.body, TileBody::Kind3 { k3, .. } if matches!(k3.b_44, 0x39 | 0x5B)))
}

/// Slot `+0xE0` 0x4E2130(target): a spot to watch the target from. With a target less than 15 tiles away
/// (`Pos_distance / 0x60`) who is not class 0x1E and not on a kind-2 tile with `+0x54` == 10: his position (when
/// he is not in a building `path::spiral_to_street` 0x608B00 moves it to the nearest street tile). Otherwise (far:
/// first 0x60B2D0 towards him by `intelligence(+0x80) · tiles / 256` tiles; no target) 0x60B950(order `+0x28`)
/// ([`super::watch_spot::far_spot`]) picks a random club tile as the spot.
fn watch_spot(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: Option<ObjId>) -> Option<Pos> {
    use formats::save::city::TileBody;
    let me = p.body.pos;
    let mut spot = me;
    let mut far_target = None;
    if let Some(t) = t {
        let tp = pos_of(w, t)?;
        let kind2_10 = save_tile(w, tp.x.into(), tp.y.into())
            .is_some_and(|x| matches!(&x.body, TileBody::Kind2 { k2, .. } if k2.b_54 == 10));
        let dist = distance(me, tp) / 0x60;
        if dist < 0xF && class_of(w, t) != 0x1E && !kind2_10 {
            let mut tp = tp;
            if !is_building(r, tp) {
                path::spiral_to_street(r.d.map, &mut w.rng, &mut tp);
            }
            return Some(tp);
        }
        far_target = Some((tp, dist));
    }
    if let Some((tp, dist)) = far_target {
        // 0x60B2D0(target, intelligence * tiles / 256): from his position towards the target
        let intel = i32::from(w.obj(p.id).data.hood_base().map_or(0, |h| h.intelligence));
        spot = move_towards(w, r, me, tp, (intel * dist) / 256);
    }
    // 0x60B950(order +0x28): the random spot in the order's area (`this` = the spot so far)
    let c = &w.game.city;
    let (mw, mh) = (c.blocks_w as i32 * 5, c.blocks_h as i32 * 5);
    let order = p.order.as_mut()?;
    let wr: &World = w;
    super::watch_spot::far_spot(mw, mh, |x, y| club_tile(wr, Pos { x: x as i16, y: y as i16, sx: 0, sy: 0 }), &mut order.grid_28, &mut spot);
    Some(spot)
}

/// `Pos_move_towards` 0x60B2D0 on `from` (`this`): the vector at the angle to `to` (0x60A970), as long as the
/// distance but at most `max` tiles, added to the corner of `from`'s tile, then `Pos_spiral_to_street` 0x608B00 (run 34 AE: the original's last call,
/// emulator: a busy week's car tail draws its two `Pos_pavement_sub` numbers there). The length is
/// `__ftol(FSQRT(dx² + dy²))` of the sub-tile differences (`FILD` of the 32-bit sum; disassembly 0x60B2DD..0x60B336,
/// run 50 a), the same as [`distance`] (the sum stays below 2³¹ on the map, the f64 root truncates the same way).
pub(super) fn move_towards(w: &mut World, r: &PeopleRun, from: Pos, to: Pos, max: i32) -> Pos {
    let d = distance(from, to).min(max * 0x60);
    let ang = goals::angle_to(r.d.sin, from, to) as u8;
    // the vector goes from the tile's corner: `this`'s own sub-tile position is not added (emulator, run 34 AE)
    let corner = Pos { sx: 0, sy: 0, ..from };
    let mut at = goals::pos_add(corner, goals::vec_x(r.d.sin, ang, d) as i16, goals::vec_y(r.d.sin, ang, d) as i16);
    path::spiral_to_street(r.d.map, &mut w.rng, &mut at);
    at
}

/// What phase 1 does once its sub list is empty (0x5DED8F car / 0x5DF8B1 foot, read from the disassembly).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase1 {
    /// Go to the slot `+0xE0` spot (with the target or, `with_target` false, without); on foot a 0x50-tick
    /// stop goal (0x565C30(0, 0x50)) is pushed before the path. `follow` = phase 2 and place = the target.
    Spot { with_target: bool, stop: bool, follow: bool },
    /// Club result 2: phase 2, place = the target; car: `Tail_walk_to`(place); foot: sub list cleared, slots
    /// `+0xCC`, `+0x80` (no path: phase 2 plans it next tick).
    Follow,
    /// Any other club result: car slot `+0xEC` then pop; foot pop; slot `+0x80`; return (no `Tail_follow`).
    Pop,
}

/// The phase-1 decision: `on_club` = 0x60B900 on his own tile, `club` = slot `+0xDC` 0x4E1F00(own pos, target)
/// ([`super::club_tail::club_tail_test`]), `spot_club` = 0x60B900 on the `+0xE0`(target) spot (asked only for
/// club result 1). Not on a club: the spot near the target (+ stop). Result 0: the spot without target (+ stop).
/// Result 1: the spot near the target; when that spot is no club phase 2 / place = target (no stop), else the
/// stop. The car version never pushes the stop goal.
pub fn phase1_decide(on_club: bool, club: u8, spot_club: bool, car: bool) -> Phase1 {
    if !on_club {
        return Phase1::Spot { with_target: true, stop: !car, follow: false };
    }
    match club {
        0 => Phase1::Spot { with_target: false, stop: !car, follow: false },
        1 => Phase1::Spot { with_target: true, stop: !car && spot_club, follow: !spot_club },
        2 => Phase1::Follow,
        _ => Phase1::Pop,
    }
}

/// Phase 1 (the sub list is empty) of the car (0x5DE990) and foot (0x5DF4C0) versions: see [`phase1_decide`].
/// Returns false when the goal ended (the caller returns without `Tail_follow`).
fn phase1(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, car: bool) -> bool {
    let me = p.body.pos;
    let on_club = club_tile(w, me);
    let club = if on_club { super::club_tail::club_tail_test(w, p.id, me, t) } else { 0 };
    let first = match (on_club, club) {
        (true, 2) | (true, 3..) => None,
        (true, 0) => watch_spot(p, w, r, None),
        _ => watch_spot(p, w, r, Some(t)),
    };
    let spot_club = first.is_some_and(|s| club_tile(w, s));
    let tp = pos_of(w, t);
    match phase1_decide(on_club, club, spot_club, car) {
        Phase1::Pop => {
            if car {
                end_tail(p, w, r);
            } else {
                pop_start(p, w, r);
            }
            false
        }
        Phase1::Follow => {
            let Some(tp) = tp else { return true };
            set_phase(p, 2);
            set_place(p, tp);
            if car {
                walk_to(p, w, r, tp, car);
            } else {
                sub_clear(p);
                cc_start(p, w, r);
            }
            true
        }
        Phase1::Spot { stop, follow, .. } => {
            // the original always gets a spot; `watch_spot` gives none without an order or a target without an entity
            // part. Run 49 a3: not reachable (the tail goal lives in the order's goal list, `Person::store` keeps goals
            // only with an order; the target `+0x1C` is a person)
            let Some(s) = first else { return true };
            if follow {
                if let Some(tp) = tp {
                    set_place(p, tp);
                }
                set_phase(p, 2);
            }
            if car {
                walk_to(p, w, r, s, car);
            } else {
                if stop {
                    sub_push_stop(p, 0, 0x50);
                }
                plan_raw(p, w, r, s, 1);
                cc_start(p, w, r);
            }
            true
        }
    }
}

/// `+0x150` of a gangster / lieutenant (bit 0 business, bits 2–3 order mode; the mode bits are not saved).
fn flags_150(w: &World, id: ObjId) -> u8 {
    match &w.obj(id).data {
        crate::world::ObjData::T1C(t) => t.b_0,
        crate::world::ObjData::T1F(t) => t.base.b_0,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_place_does_not_overwrite_a_vehicle_goal_inserted_ahead() {
        let old = Pos { x: 20, y: 30, sx: 10, sy: 11 };
        let to = Pos { x: 40, y: 50, sx: 12, sy: 13 };
        let mut car = Goal::new(10);
        car.set_pos(0x10, old);
        let mut goals = [car, Goal::new(6)].into_iter().collect();
        set_tail_place(&mut goals, to);
        assert_eq!(goals[0].pos(0x10), old);
        assert_eq!(goals[1].pos(0x10), to);
    }

    #[test]
    fn step_flags() {
        assert_eq!(step_decide(0x0401, true), StepAct::Next);
        assert_eq!(step_decide(0x0800, true), StepAct::Done(0x0801));
        assert_eq!(step_decide(0x0020, false), StepAct::Wait);
        assert_eq!(step_decide(0x8120, true), StepAct::Push(0x8520));
        assert_eq!(tail_bits(1, 4), 0x21);
        assert_eq!(tail_bits(1, 3), 0x19);
    }

    #[test]
    fn phase1_rules() {
        use Phase1::*;
        // foot (0x5DF8B1..0x5DFA51)
        assert_eq!(phase1_decide(false, 0, false, false), Spot { with_target: true, stop: true, follow: false });
        assert_eq!(phase1_decide(true, 0, true, false), Spot { with_target: false, stop: true, follow: false });
        assert_eq!(phase1_decide(true, 1, true, false), Spot { with_target: true, stop: true, follow: false });
        assert_eq!(phase1_decide(true, 1, false, false), Spot { with_target: true, stop: false, follow: true });
        assert_eq!(phase1_decide(true, 2, false, false), Follow);
        assert_eq!(phase1_decide(true, 3, false, false), Pop);
        // car (0x5DED8F..0x5DEEF6): never a stop goal
        assert_eq!(phase1_decide(false, 0, false, true), Spot { with_target: true, stop: false, follow: false });
        assert_eq!(phase1_decide(true, 1, true, true), Spot { with_target: true, stop: false, follow: false });
        assert_eq!(phase1_decide(true, 1, false, true), Spot { with_target: true, stop: false, follow: true });
    }
}

/// The position kind 3 of the tail (both versions, 0x5DE990 / 0x5DF4C0, run 35 B2) hands to slot `+0xC4`: for a
/// policeman / F.B.I. agent (0x11 / 0x13) his boss's `+0x88`, for a plain hood (0x1D) his gangster's `+0xBC`, else
/// (or when that field is empty) the target's own (busy week 2 tick 8304: a detective tailing a squad hood).
fn c4_at(w: &World, t: ObjId, tp: Pos) -> Pos {
    let field = match class_of(w, t) {
        0x11 | 0x13 => Some("+0x88"),
        0x1D => Some("+0xBC"),
        _ => None,
    };
    field
        .and_then(|f| crate::patrol::officer::link_obj(w, t, f))
        .and_then(|o| pos_of(w, o))
        .unwrap_or(tp)
}
