// SPDX-License-Identifier: GPL-3.0-or-later
//! The gangster's drive: virtual `+0xE8` of the gangster (0x1C) and lieutenant (0x1F) classes, `Gangster_drive`
//! 0x4C5940 (helper run9_drive; vtables 0x77EF60 / 0x77E848, `VtSlot.java`). Called with a place by
//! `Gangster_walk_to_target` 0x4C5810 (the order's target `+0x14`), the patrol step 0x4CEF70, the export step
//! 0x4CB340 (the delivery vehicle, phase 1) and `Tail_walk_to` 0x5E03A0. The same code as `Detective_drive`
//! 0x744B60 ([`crate::patrol::squad`]) with the gangster's fields: car `+0x154`, squad `+0x114`, and the place
//! as an argument (the detective takes his order's target).
//!
//! - In a car (slot `+0xA4` `Person_in_car` 0x5DDD60: an order and a vehicle goal, under a tail goal its own head,
//!   not in phase 3): his car (slot `+0xE4` `Gangster_car` 0x4E23F0 = `+0x154`) goes to the place (`Vehicle_go_to`
//!   0x617010).
//! - Else, for him and then every hood of `+0x114` (in list order, dead ones too): the goals (under a head tail goal
//!   its own list `+0xC`, run 31 B) are cleared, a vehicle
//!   goal (kind 10, phase 1, `+8` = HIS car, `+0x10` = the place, `+0x16` = `Vehicle_pick_door` 0x615410 for HIS
//!   position — the leader's `this + 4` in both loops, as the detective) is pushed, the walk to that door
//!   (`Vehicle_door_pos` 0x615140; `Path_plan` 0x564060, run 0, look 0) is planned in front of it, the goal before
//!   the vehicle goal gets bit 0 of its `+4` (only for the first person with such a walk: the loop's flag is set once
//!   per call, run 32 B), then slot `+0x80` (start the head goal). A hood without an order
//!   gets a new order object (`Order_ctor` 0x568670) first.
//!
//! What comes next is the vehicle goal of `Hood1C_tick` ([`super::hood_goals::gangster_vehicle_tick`]: board,
//! ride, get out) and of the hoods (`Hood_tick`).

use super::goals::Goal;
use super::people::{self, Person, PeopleRun};
use crate::behaviour::Pos;
use crate::patrol::car_doors;
use crate::world::{ObjId, Ref, World};

/// Slot `+0xE4` `Gangster_car` 0x4E23F0: the car `+0x154`.
pub fn car(w: &World, id: ObjId) -> Option<ObjId> {
    w.obj(id).link("+0x154").and_then(Ref::obj)
}

/// `Gangster_drive` 0x4C5940 (slot `+0xE8`) on `p` (the person being ticked) to `to`.
pub fn drive(p: &mut Person, w: &mut World, r: &mut PeopleRun, to: Pos) {
    let my_car = car(w, p.id);
    if super::messages::busy_in_car(p) {
        match my_car {
            // with a kind-4 plan (trams only) the original overwrites the caller's place; run 49 a3: not reachable, a
            // gangster's car +0x154 is a car / truck: the port writes drive plans of kind 0 only and the 4 saves hold
            // kind 0 or none on every car and truck
            Some(c) => crate::police_car::go_to_world(w, r.d.map, c, &mut { to }),
            // not reachable (run 49 a): every slot +0xE8 caller has a car +0x154 - `Tail_walk_to` 0x5E03A0 tests
            // slot +0xE4 first (0x5E03C3; the port's car tail 0x5DE990 runs only with one), `walk_to_target` and
            // order_steps test `car()`, order_steps4 sets it just before; the original would call a NULL Vehicle_go_to
            None => r.stubs.hit("Gangster_drive: in a car without a car +0x154 (original: NULL Vehicle_go_to)"),
        }
        return;
    }
    let lead_pos = p.body.pos;
    // the "found" flag of the flagging loop is shared by the leader and every member (see `board`)
    let mut found = false;
    board(p, w, r, my_car, to, lead_pos, &mut found);
    super::hood_goals::start_goal(p, w, r);
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        if m == p.id {
            continue;
        }
        let Some(mut mp) = r.load(w, m) else { continue };
        if mp.order.is_none() {
            mp.order = Some(people::new_order(r.next_order_id));
        }
        board(&mut mp, w, r, my_car, to, lead_pos, &mut found);
        super::hood_goals::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
}

/// One person's part of [`drive`]: the goals become the walk to the car door and the vehicle goal. `pick_from` is
/// the leader's position (also for the hoods). Without a car (not reachable, see [`drive`]: the original would read
/// the NULL car's parts, `Vehicle_pick_door` at 0x4C5940) the vehicle goal has no car and door part 0, and the walk
/// goes to his own position.
/// The list is [`super::goals::drive_list`]: under a head tail goal its own list (0x4C599A..0x4C59B6, run 31 B).
fn board(p: &mut Person, w: &mut World, r: &mut PeopleRun, car: Option<ObjId>, to: Pos, pick_from: Pos, found: &mut bool) {
    let part = car.map_or(0, |c| car_doors::pick_door(w, r.d.vehicle_anims, c, pick_from));
    let mut g = Goal::new(10);
    g.set_u32(8, car.map_or(0, people::handle));
    g.set_pos(0x10, to);
    g.b[0x16] = part;
    let door = car.and_then(|c| car_doors::door_pos(w, r.d.vehicle_anims, c, part)).unwrap_or(p.body.pos);
    let from = p.body.pos;
    let list = super::goals::drive_list(&mut p.goals);
    list.clear();
    list.push_front(g);
    people::plan_path(r.d.map, &mut w.rng, list, from, door, 0, 0);
    // The goal before the vehicle goal gets bit 0 of `+4`, but the original's loop flag (`found`) is set once for the
    // whole call and never cleared: after the first person whose list has a walk in front of the vehicle goal (the
    // leader, normally) no member's goal is flagged (run 32 B, emulator with the real door table: gangster_drive_golden).
    if !*found {
        if let Some(i) = list.iter().position(|g| g.kind() == 10) {
            if i > 0 {
                list[i - 1].b[4] |= 1;
                *found = true;
            }
        }
    }
}
