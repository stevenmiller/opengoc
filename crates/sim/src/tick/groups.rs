// SPDX-License-Identifier: GPL-3.0-or-later
//! The onlooker groups and walkers: `Group23_tick` 0x6EFCE0 (type 0x23, a group leader with its members 0x19),
//! `Person19_tick` 0x702B40 (a member), `Person19_go_to` 0x702A30 (a member sent to a crime scene) and
//! `Walker24_tick` 0x630F30 (type 0x24, walks between four way-points). docs/systems/tick.md "0x23 / 0x24 people",
//! behaviour.md section 7.
//!
//! Not saved (rebuilt as by the constructors after a load): the member's spot `+0x74` (`Pos_ctor`: (−1, −1),
//! sub-tile 0x30 / 0x30) and its "used" bit `+0x7A` (0); they are kept as `t19.spot` / `t19.used` links of the
//! member on itself. `+0x7B` (a sound counter, only written) is not kept.

use super::goals::Goal;
use super::people::{self, new_order, order_flags, set_order_flags, Person, PeopleRun};
use crate::behaviour::{self, Pos};
use crate::world::{Link, ObjData, ObjId, Ref, World};

/// `Pos_ctor` 0x606340.
const SPOT_NONE: Pos = Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 };

fn speed(w: &World) -> u8 {
    w.game.city.g_16d8.max(1)
}

fn order_target(p: &Person) -> Pos {
    p.order.as_ref().map_or(crate::path::NONE, |o| Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 })
}

fn set_order_target(p: &mut Person, t: Pos) {
    if let Some(o) = p.order.as_mut() {
        o.pos_14.x = t.x;
        o.pos_14.y = t.y;
        o.pos_14.f_4 = t.sx as u8;
        o.pos_14.f_5 = t.sy as u8;
    }
}

fn set_phase(p: &mut Person, ph: u16) {
    if let Some(o) = p.order.as_mut() {
        let f = order_flags(o);
        set_order_flags(o, f & 0x83FF | (ph << 10));
    }
}

fn phase(p: &Person) -> u16 {
    p.order.as_ref().map_or(0, |o| (order_flags(o) >> 10) & 0x1F)
}

fn is_building(w: &World, r: &PeopleRun, at: Pos) -> bool {
    let _ = w;
    r.d.map.tile(at.x.into(), at.y.into()).is_some_and(|t| t.is_building())
}

/// `Order_plan` 0x568870 for a type-0 order: the goals are cleared and a path to the order's target planned
/// (run = flag bit 4, bit 3 passed on).
fn order_plan_path(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = &p.order else { return };
    if o.f_10 != 0 {
        r.stubs.hit("Order_plan with an order type other than 0 (Walker24)");
    }
    let f = order_flags(o);
    let to = order_target(p);
    let from = p.body.pos;
    // +0x50 set from the second call on (phase 1): the goals are cleared, but they are empty here anyway
    r.markers.plan(p.id, p.order.as_ref());
    p.goals.clear();
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
}

/// `Path_straight` 0x565120(from, to, 0, 0) into the goal queue (in front).
fn straight(p: &mut Person, r: &PeopleRun, to: Pos) {
    let mut l = crate::path::GoalList::default();
    crate::path::straight(&mut l, r.d.map, p.body.pos, to, 0, 0);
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
}

/// Slot `+0x80` (`Person_start_goal` 0x5D7110): with an order one draw (`rand() & 7`) also when the goal list is
/// empty, and the facing / frame wrap in every case (run 30 J: tick 2, the 0x23 group members draw 8).
fn start_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let has = p.order.is_some();
    let mut ctx = r.ctx(w);
    super::goals::start_goal(&mut p.body, &mut p.goals, has, &mut ctx);
}

// ------------------------------------------------------------------------------------------------------------
// Walker24_tick 0x630F30
// ------------------------------------------------------------------------------------------------------------

/// `Walker24_tick` 0x630F30. Unless killed: without an order object one is made (nothing else that tick); with
/// goals `Civilian_tick`; without goals by the order's phase:
/// - 0: the next way-point (`+0x90` += 1, wraps at 4; up to 4 tries skipping unused ones, x = 0xFFFF); none used →
///   the home tile (`+0x3E`, `+0x3F`, the sub-tile of the last way-point kept); when the 4th try was needed (also
///   when it found one) `Pos_random_destination` 0x606840 from that position replaces it. The order's target =
///   it; `Building_street_door` 0x6071E0 on the order's target: found → `Order_plan` (a path to the door), phase 1,
///   and the target is set back to the undoored position; no door → nothing (tried again next tick);
/// - 1 (arrived): `Pos_building_enterable` 0x609CF0 on the target → `Order_plan` again (into the building); then
///   as phase 2;
/// - 2: a stop goal of 0x20 ticks in front (`GoalList_push_stop(0, 0x20)`) and phase 0.
pub fn walker24_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.life == 2 {
        return;
    }
    if p.order.is_none() {
        p.order = Some(new_order(r.next_order_id));
        return;
    }
    if !p.goals.is_empty() {
        people::civilian_tick(p, w, r);
        return;
    }
    match phase(p) {
        0 => {
            let ObjData::T24(t) = &w.obj(p.id).data else { return };
            let ways = [&t.pos_a, &t.pos_b, &t.pos_c, &t.pos_d].map(|q| Pos { x: q.x, y: q.y, sx: q.f_4 as i8, sy: q.f_5 as i8 });
            let (home_x, home_y) = (t.base.base.base.f_3e, t.base.base.base.f_3f);
            let mut idx = (t.f_90 & 0xFFFF) as i32;
            let mut tries = 0;
            let mut at;
            loop {
                idx += 1;
                if idx == 4 {
                    idx = 0;
                }
                tries += 1;
                at = ways[idx.clamp(0, 3) as usize];
                if at.x != -1 || tries >= 4 {
                    break;
                }
            }
            let waypoint_found = at.x != -1;
            if !waypoint_found {
                at.x = i16::from(home_x);
                at.y = i16::from(home_y);
            }
            if let ObjData::T24(t) = &mut w.obj_mut(p.id).data {
                t.f_90 = t.f_90 & 0xFFFF_0000 | (idx as u32 & 0xFFFF);
            }
            if walker24_random_destination(tries, waypoint_found, r.opts.fix_gk1) {
                if let Some(d) = people::pick_destination(r.d.map, &mut w.rng, at, 100_000) {
                    at = d;
                } else {
                    r.stubs.hit("Pos_random_destination found nothing (BUGS.md GB1: the original never returns)");
                }
            }
            let mut door = at;
            if crate::path::street_door(r.d.map, &mut w.rng, &mut door) {
                set_order_target(p, door);
                order_plan_path(p, w, r);
                set_phase(p, 1);
            } else {
                set_order_target(p, door);
                return;
            }
            set_order_target(p, at);
        }
        1 | 2 => {
            if phase(p) == 1 {
                let t = order_target(p);
                if behaviour::building_enterable(&mut w.rng, &crate::patrol::squad::Streets(r.d.map), t.x, t.y) {
                    order_plan_path(p, w, r);
                }
            }
            let mut g = Goal::new(1);
            g.set_i16(8, 0x20);
            p.goals.push_front(g);
            set_phase(p, 0);
        }
        _ => {}
    }
}

/// Whether `Walker24_tick` calls `Pos_random_destination` after its fourth way-point attempt (BUGS.md GK1).
fn walker24_random_destination(tries: i32, waypoint_found: bool, fix_gk1: bool) -> bool {
    tries == 4 && (!fix_gk1 || !waypoint_found)
}

// ------------------------------------------------------------------------------------------------------------
// Group23_tick 0x6EFCE0, Person19_tick 0x702B40
// ------------------------------------------------------------------------------------------------------------

fn spot(w: &World, id: ObjId) -> Pos {
    w.obj(id).links.iter().find(|l| l.field == "t19.spot").map_or(SPOT_NONE, |l| Pos {
        x: l.at[0] as i16,
        y: l.at[1] as i16,
        sx: (l.at[2] >> 8) as u8 as i8,
        sy: l.at[2] as u8 as i8,
    })
}

fn set_spot(w: &mut World, id: ObjId, s: Pos) {
    let o = w.obj_mut(id);
    o.links.retain(|l| l.field != "t19.spot");
    o.links.push(Link {
        field: "t19.spot",
        at: [s.x as u16 as u32, s.y as u16 as u32, (u32::from(s.sx as u8) << 8) | u32::from(s.sy as u8)],
        target: Ref::To(id),
    });
}

fn used_bit(w: &World, id: ObjId) -> bool {
    w.obj(id).links.iter().any(|l| l.field == "t19.used")
}

fn set_used_bit(w: &mut World, id: ObjId, on: bool) {
    let o = w.obj_mut(id);
    o.links.retain(|l| l.field != "t19.used");
    if on {
        o.links.push(Link { field: "t19.used", at: [0; 3], target: Ref::To(id) });
    }
}

/// The group's spot (leader `+0xCC`, the saved position of the 0x23).
fn group_spot_of(w: &World, leader: Option<ObjId>) -> Pos {
    match leader.map(|l| &w.obj(l).data) {
        Some(ObjData::T23(g)) => Pos { x: g.pos.x, y: g.pos.y, sx: g.pos.f_4 as i8, sy: g.pos.f_5 as i8 },
        _ => SPOT_NONE,
    }
}

/// `Person19_go_to` 0x702A30(member, pos): the member's spot `+0x74` = `pos`; the walk goes to a copy of it moved
/// to a street door when it is a building (`Building_street_door`, else `Pos_spiral_to_street`); his order (made
/// when missing, else its goals cleared) gets a waiting stop goal (mode 1, pushed while the type is 4) and type 0,
/// then `Path_plan` to the copy in front of it (failed: slot `+0x30`, a stub), slot `+0x80`.
fn go_to(w: &mut World, r: &mut PeopleRun, m: ObjId, to: Pos) {
    let Some(mut p) = r.load(w, m) else { return };
    let mut at = to;
    if is_building(w, r, at) && !crate::path::street_door(r.d.map, &mut w.rng, &mut at) {
        crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut at);
    }
    set_spot(w, m, to);
    if p.order.is_none() {
        p.order = Some(new_order(r.next_order_id));
    } else {
        p.goals.clear();
    }
    if let Some(o) = p.order.as_mut() {
        o.f_10 = 0;
    }
    let mut g = Goal::new(1);
    g.b[0xA] = 1;
    p.goals.push_front(g);
    let from = p.body.pos;
    if !people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, at, 0, 0) {
        r.stubs.hit("slot +0x30 of a group member without a path (0x702A30)");
    }
    start_goal(&mut p, w, r);
    r.store(w, &p);
}

/// The member search of `Group23_tick` from member `mi` on: the first free one, or, when the search runs off the
/// end of the list after an event was already handed out (`handed`), the last member whether free or not (BUGS.md
/// GY1: the original's "found" flag is never cleared). With `fix` (GY1 fixed) the search just ends (`None`).
/// `None` also when nothing was handed yet and no member is free.
pub fn gy1_pick_member(frees: &[bool], mi: usize, handed: bool, fix: bool) -> Option<usize> {
    let mut i = mi;
    while i < frees.len() && !frees[i] {
        i += 1;
    }
    if i < frees.len() {
        return Some(i);
    }
    if fix || !handed || frees.is_empty() {
        return None;
    }
    Some(frees.len() - 1)
}

/// `Group23_tick` 0x6EFCE0 (`this` = the 0x23 leader, loaded as `p`). When `(+0x44 & 0x7F) < speed`: the events
/// of its list `+0x9C` (crime scenes) are handed out in list order, one per free member in member order (alive,
/// and without order, or with order type 0x10, or standing on the leader's tile): the event leaves the list
/// (0x4FA3E0) and the member goes there ([`go_to`]). Then `Civilian_tick` on the leader and slot `+0x4C`
/// ([`person19_tick`]) of every member.
pub fn group23_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let members: Vec<ObjId> = w.obj(p.id).child_list("members").to_vec();
    if p.body.counter & 0x7F < speed(w) {
        let mut mi = 0;
        let mut handed = false;
        loop {
            let mut ev: Vec<(u32, ObjId)> =
                w.obj(p.id).links.iter().filter(|l| l.field == "+0x9C").filter_map(|l| Some((l.at[0], l.target.obj()?))).collect();
            ev.sort_by_key(|x| x.0);
            let Some(&(_, e)) = ev.first() else { break };
            let free = |w: &World, m: ObjId| {
                let Some(q) = Person::load(w, m) else { return false };
                q.body.life == 0 && (q.order.as_ref().is_none_or(|o| o.f_10 == 0x10) || (q.body.pos.x, q.body.pos.y) == (p.body.pos.x, p.body.pos.y))
            };
            let frees: Vec<bool> = members.iter().map(|&m| free(w, m)).collect();
            let Some(pick) = gy1_pick_member(&frees, mi, handed, r.opts.fix_gy1) else { break };
            mi = pick;
            // 0x4FA3E0: the event leaves the list
            let o = w.obj_mut(p.id);
            if let Some(k) = o.links.iter().position(|l| l.field == "+0x9C" && l.target.obj() == Some(e)) {
                o.links.remove(k);
            }
            let mut n = 0;
            for l in o.links.iter_mut().filter(|l| l.field == "+0x9C") {
                l.at[0] = n;
                n += 1;
            }
            let at = match &w.obj(e).data {
                ObjData::CrimeEvent(c) => Pos { x: c.pos.x, y: c.pos.y, sx: c.pos.f_4 as i8, sy: c.pos.f_5 as i8 },
                _ => SPOT_NONE,
            };
            go_to(w, r, members[mi], at);
            handed = true;
            mi += 1;
            if mi >= members.len() {
                break;
            }
        }
    }
    people::civilian_tick(p, w, r);
    // the members' ticks read the leader from the world
    r.store(w, p);
    for m in members {
        if w.is_removed(m) {
            continue;
        }
        if let Some(mut q) = r.load(w, m) {
            person19_tick(&mut q, w, r, Some(p.id));
            r.store(w, &q);
        }
    }
    // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
    r.load_into(w, p.id, p);
}

/// `Person19_tick` 0x702B40 (behaviour.md section 7). `leader` = `+0x70`.
pub fn person19_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun, leader: Option<ObjId>) {
    if p.body.life == 2 {
        return;
    }
    if p.order.is_some() {
        match p.goals.front().map(|g| (g.kind(), g.b[0xA], g.i16(8))) {
            None => {
                let to = group_spot_of(w, leader);
                set_order_target(p, to);
                let from = p.body.pos;
                people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, 0, 0);
                start_goal(p, w, r);
                people::civilian_tick(p, w, r);
            }
            Some((1, 1, n)) => {
                member_moves(p, w, r, leader, n);
            }
            Some(_) => people::civilian_tick(p, w, r),
        }
    }
    p.body.body = 6;
}

fn member_moves(p: &mut Person, w: &mut World, r: &mut PeopleRun, leader: Option<ObjId>, n: i16) {
    if let Some(o) = p.order.as_mut() {
        o.f_10 = 4;
    }
    if n == 1 {
        if !used_bit(w, p.id) {
            // the goals are deleted; the write of 0 into the freed head goal has no effect
            p.goals.clear();
        } else {
            set_used_bit(w, p.id, false);
            if let Some(o) = p.order.as_mut() {
                o.f_10 = 0x10;
            }
            let to = group_spot_of(w, leader);
            let from = p.body.pos;
            people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, 0, 0);
            start_goal(p, w, r);
        }
        return;
    }
    let mut n = n;
    if n == 0 {
        n = behaviour::group_moves(&mut w.rng);
        if let Some(g) = p.goals.front_mut() {
            g.set_i16(8, n);
        }
    }
    let speed = speed(w);
    let set_n = |p: &mut Person, v: i16| {
        if let Some(g) = p.goals.front_mut() {
            g.set_i16(8, v);
        }
    };
    if n & 1 == 0 {
        let b = &mut p.body;
        match b.action {
            7 => {
                // 0x6AC6D0 on the frame before the step (0x702B40): the "use" sound's counter `+0x7B`
                if crate::patrol::engine::fire_frame(b.body, 7, b.frame) {
                    w.count_shot(p.id);
                }
                let b = &mut p.body;
                b.frame = b.frame.wrapping_add(speed);
                if r.d.anims.frames(b.anim, b.dir) <= b.frame {
                    b.action = 2;
                    b.anim = people::anim_index(r.d.actions, b.body, 2);
                    b.frame = 0;
                    set_n(p, n - 1);
                    set_used_bit(w, p.id, true);
                }
            }
            5 => {
                b.frame = b.frame.wrapping_add(speed);
                if r.d.anims.frames(b.anim, b.dir) <= b.frame {
                    b.action = 7;
                    b.anim = people::anim_index(r.d.actions, b.body, 7);
                    b.frame = 0;
                }
            }
            _ => {
                let s = spot(w, p.id);
                let (d, d2) = super::goals::face_dirs(r.d.anims.dirs(b.anim), b.pos, s);
                b.dir = d;
                b.dir2 = d2;
                b.action = 5;
                b.anim = people::anim_index(r.d.actions, b.body, 5);
                b.frame = 0;
            }
        }
    } else {
        let s = spot(w, p.id);
        let mut at = s;
        if let Some(o) = p.order.as_mut() {
            o.f_10 = 0;
        }
        let ok = if is_building(w, r, at) {
            crate::path::street_door(r.d.map, &mut w.rng, &mut at)
        } else {
            crate::path::on_network(r.d.map, at.x, at.y)
        };
        if !ok {
            crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut at);
        }
        at.sx = behaviour::group_spot(&mut w.rng, at.sx as u8, s.sx as u8, p.body.pos.sx as u8) as i8;
        at.sy = behaviour::group_spot(&mut w.rng, at.sy as u8, s.sy as u8, p.body.pos.sy as u8) as i8;
        crate::path::pavement_sub(r.d.map, &mut w.rng, &mut at);
        straight(p, r, at);
        start_goal(p, w, r);
        // the count is decremented through the pointer to the stop goal, now behind the walk goals
        if let Some(g) = p.goals.iter_mut().find(|g| g.kind() == 1 && g.b[0xA] == 1) {
            g.set_i16(8, n - 1);
        }
    }
}

#[cfg(test)]
mod gk1_tests {
    use super::walker24_random_destination;

    #[test]
    fn gk1_original_replaces_fourth_waypoint_but_fix_only_randomizes_when_none_found() {
        assert!(walker24_random_destination(4, true, false));
        assert!(walker24_random_destination(4, false, false));
        assert!(!walker24_random_destination(4, true, true));
        assert!(walker24_random_destination(4, false, true));
        assert!(!walker24_random_destination(3, true, true));
    }
}

#[cfg(test)]
mod gy1_tests {
    use super::gy1_pick_member;

    #[test]
    fn gy1_original_sends_the_event_to_the_busy_last_member_fixed_does_not() {
        // two members, the first free, the second busy; one event already handed out to the first (mi = 1)
        let frees = [true, false];
        assert_eq!(gy1_pick_member(&frees, 1, true, false), Some(1), "original: busy last member");
        assert_eq!(gy1_pick_member(&frees, 1, true, true), None, "fixed: the search ends");
        // before anything was handed out both behave alike
        assert_eq!(gy1_pick_member(&[false, false], 0, false, false), None);
        assert_eq!(gy1_pick_member(&[false, false], 0, false, true), None);
        // a free member is found the same either way
        assert_eq!(gy1_pick_member(&[false, true], 0, true, false), Some(1));
        assert_eq!(gy1_pick_member(&[false, true], 0, true, true), Some(1));
    }
}
