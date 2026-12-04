// SPDX-License-Identifier: GPL-3.0-or-later
//! Detectives and FBI leaders on the world: `Person12_tick` 0x743CE0 / `Person14_tick` 0x5815C0 (the goal engine
//! with the squad's tests, the order step when no goal is left, then the squad's own ticks), the order steps
//! ([`super::orders`] decides; here they act on the world), `Detective_go` 0x744A70, the squad's copy of the
//! order (virtual `+0xC8`, 0x747F90) and the squad-ready test (`+0xD0`, 0x744FE0). docs/systems/patrols.md
//! "Detective orders". Driving (virtual `+0xE8`, 0x744B60) needs the car doors (not decoded): the vehicle goals
//! are pushed and wait in their get-in phase (a stub).

use super::car_doors;
use super::officer::{self, OfficerOptions, Street};
use super::orders::{self, Investigate, PatrolStep};
use crate::behaviour::{self, Pos};
use crate::tick::goals::Goal;
use crate::tick::people::{self, Person, PeopleRun};
use crate::world::{ObjData, ObjId, World};

const PHASE: u16 = 0x7C00;

pub(crate) fn phase(p: &Person) -> u16 {
    p.order.as_ref().map_or(0, |o| (people::order_flags(o) & PHASE) >> 10)
}

pub(crate) fn set_flags(p: &mut Person, f: impl FnOnce(u16) -> u16) {
    if let Some(o) = p.order.as_mut() {
        let v = f(people::order_flags(o));
        people::set_order_flags(o, v);
    }
}

pub(crate) fn set_phase(p: &mut Person, ph: u16) {
    set_flags(p, |f| f & 0x87FF & !PHASE | (ph << 10));
}

pub(crate) fn done(p: &Person) -> bool {
    p.order.as_ref().is_some_and(|o| people::order_flags(o) & 1 != 0)
}

pub(crate) fn set_done(p: &mut Person) {
    set_flags(p, |f| f | 1);
}

pub(crate) fn target(p: &Person) -> Pos {
    p.order.as_ref().map_or(crate::path::NONE, |o| Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 })
}

pub(crate) fn set_target(p: &mut Person, t: Pos) {
    if let Some(o) = p.order.as_mut() {
        o.pos_14.x = t.x;
        o.pos_14.y = t.y;
        o.pos_14.f_4 = t.sx as u8;
        o.pos_14.f_5 = t.sy as u8;
    }
}

/// The police station (police `+0xEE8`; the saved position after the civilian part: decided run 48 b, the police
/// reader 0x44D4F0 reads the garage 0x44AB30, the civilian 0x44CF30, then `+0xEE8` (2), `+0xEEA` (2), `+0xEEC`,
/// `+0xEED`, then `+0xED8` (16) — the order of `formats` `Type21`).
pub(crate) fn station(w: &World) -> Pos {
    w.lists
        .t21
        .and_then(|id| match &w.obj(id).data {
            ObjData::T21(p) => Some(Pos { x: p.pos.x, y: p.pos.y, sx: p.pos.f_4 as i8, sy: p.pos.f_5 as i8 }),
            _ => None,
        })
        .unwrap_or(crate::path::NONE)
}

pub(crate) fn members(w: &World, id: ObjId) -> Vec<ObjId> {
    w.obj(id).child_list("members").to_vec()
}

/// `Detective_squad_ready` 0x744FE0 / 0x582710 (virtual `+0xD0`): every member without an order or with a
/// "stand" order (4) is ready; the others only with a head stop goal of mode ≠ 0 (or a tail goal whose own head
/// is one) or a kind-12 goal.
pub fn squad_ready(w: &World, id: ObjId) -> bool {
    for m in members(w, id) {
        let Some(p) = Person::load(w, m) else { continue };
        let Some(o) = &p.order else { continue };
        if o.f_10 == 4 {
            continue;
        }
        let ok = match p.goals.front() {
            None => false,
            Some(g) => match g.kind() {
                1 => g.b[0xA] != 0,
                6 => g.sub.front().is_some_and(|s| s.kind() == 1 && s.b[0xA] != 0),
                12 => true,
                _ => false,
            },
        };
        if !ok {
            return false;
        }
    }
    true
}

/// Virtual `+0xC8` (`Detective_squad_copy_order` 0x747F90 / 0x584FC0): every living member gets a copy of the
/// boss's order with its goals (`Order_copy` 0x568CF0; a member without an order object gets one), re-planned
/// from his own position (`GoalList_rebase` 0x565F00, [`crate::tick::goal_rebase`]), then his head goal starts
/// (`+0x80`).
pub fn copy_order_to_squad(p: &Person, w: &mut World, r: &mut PeopleRun, _st: &Street) {
    let Some(head) = p.order.clone() else { return };
    let target = officer::link_obj(w, p.id, "route.+0x1C");
    for m in members(w, p.id) {
        let Some(mut mp) = Person::load(w, m) else { continue };
        if mp.body.life != 0 {
            continue;
        }
        if mp.order.is_none() {
            mp.order = Some(people::new_order(r.next_order_id));
        }
        // `Order_copy` copies the ids too (run 28 A emulator golden: the members carry the boss's order id) and the
        // target `+0x1C` (run 51 o: emulator `order_fight_officer_targets_golden` foa_9..12, the member's chase
        // order names the attacker)
        mp.order = Some(head.clone());
        // his old goals go back to the goal pool, then the copies are made (run 57 b, tick::goal_pool)
        crate::tick::goal_pool::free_list(m, &mp.goals);
        crate::tick::goal_pool::alloc_list(m, &p.goals);
        mp.goals = p.goals.iter().map(crate::tick::goals::Goal::order_copy).collect(); // Goal_copy 0x5617B0 per goal
        officer::set_link(w, m, "route.+0x1C", target);
        let from = mp.body.pos;
        crate::tick::goal_rebase::rebase(&mut mp.goals, from, r.d.map, &mut w.rng); // GoalList_rebase 0x565F00
        officer::start_goal(&mut mp, w, r);
        mp.store(w);
    }
}

/// `Detective_go` 0x744A70 (leader `Leader_go` 0x5821A0): drive ([`super::point::drives`]) or walk to the order's
/// target: the order planned as a path (type 0 for the call, `Order_plan` 0x568870: the path goes in front of
/// the goals), the squad copies it, the head goal starts.
pub fn go(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let to = target(p);
    let car = w.obj(p.id).child_list("vehicle").first().copied();
    let car_pos = car.and_then(|c| w.obj(c).data.entity()).map(|e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 });
    if super::point::drives(r.d.map, p.body.pos, car_pos, to) {
        let to = target(p);
        drive(p, w, r, car.unwrap(), to);
        return;
    }
    let (run, look) = p.order.as_ref().map_or((0, 0), |o| {
        let f = people::order_flags(o);
        (((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8)
    });
    let from = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, run, look);
    copy_order_to_squad(p, w, r, st);
    officer::start_goal(p, w, r);
}

/// Virtual `+0xE8` (`Detective_drive` 0x744B60, FBI leader 0x582290: the same code with the car `+0xB4` and the
/// squad `+0x94`). In a car (slot `+0xA4`): the car (virtual `+0xE4`) goes to the argument `car_to`
/// (`Vehicle_go_to` 0x617010). Else, for him and every member (the destination is the leader's ORDER target
/// `+0x14`, not the argument: run 31 B, `Tail_walk_to` passes the tail place): the goals are cleared, a vehicle goal
/// (kind 10, phase 1, the car `+8`, the destination `+0x10`, the door part `+0x16` = `Vehicle_pick_door` 0x615410
/// for his position) pushed, the walk to the door (0x615140; run 0, look 0) planned in front of it (0x564060) and
/// the goal before the vehicle goal gets bit 0 of its `+4`; slot `+0x80`.
pub(crate) fn drive(p: &mut Person, w: &mut World, r: &mut PeopleRun, car: ObjId, car_to: Pos) {
    let to = target(p);
    if crate::tick::messages::busy_in_car(p) {
        // A kind-4 plan (trams only) would overwrite the caller's place; the car here is the detective's / FBI
        // leader's own car (`+0xA4`), never a tram, so the copy is the same as the original's (run 49 b).

        crate::police_car::go_to_world(w, r.d.map, car, &mut { car_to });
        return;
    }
    let lead_pos = p.body.pos;
    // the "found" flag of the flagging loop is shared by the leader and every member (see `board`)
    let mut found = false;
    board(p, w, r, car, to, lead_pos, &mut found);
    officer::start_goal(p, w, r);
    for m in members(w, p.id) {
        let Some(mut mp) = Person::load(w, m) else { continue };
        if mp.order.is_none() {
            mp.order = Some(people::new_order(r.next_order_id));
        }
        board(&mut mp, w, r, car, to, lead_pos, &mut found);
        officer::start_goal(&mut mp, w, r);
        mp.store(w);
    }
}

/// One person's part of [`drive`]: the goals are the walk to his car door and the vehicle goal. The door is picked for
/// `pick_from`, the LEADER's position even for the members (the original passes `this + 4` in both loops, 0x744B60 / 0x582290).
/// The list is [`crate::tick::goals::drive_list`]: under a head tail goal its own list (run 31 B).
fn board(p: &mut Person, w: &mut World, r: &mut PeopleRun, car: ObjId, to: Pos, pick_from: Pos, found: &mut bool) {
    let part = car_doors::pick_door(w, r.d.vehicle_anims, car, pick_from);
    let mut g = Goal::new(10);
    g.set_u32(8, people::handle(car));
    g.set_pos(0x10, to);
    g.b[0x16] = part;
    let door = car_doors::door_pos(w, r.d.vehicle_anims, car, part).unwrap_or(p.body.pos);
    let from = p.body.pos;
    let list = crate::tick::goals::drive_list(&mut p.goals);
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

/// The head goal of a squad member as the vehicle-goal tests read it: a tail goal (kind 6) stands for its own
/// first goal.
/// `Vehicle_go_to` 0x617010 on `car` with the place `+0x10` of the head goal (`inner`: of a tail goal's own head,
/// as [`inner_head`]). The original passes a pointer to that field, so a drive plan of kind 4 (trams only) would
/// overwrite it with the car's stop; it is written back here.
pub fn go_to_goal(w: &mut World, r: &mut PeopleRun, p: &mut Person, car: ObjId, inner: bool) {
    fn pick(p: &mut Person, inner: bool) -> Option<&mut Goal> {
        let h = p.goals.front_mut()?;
        if inner && h.kind() == 6 { h.sub.front_mut() } else { Some(h) }
    }
    let Some(mut to) = pick(p, inner).map(|g| g.pos(0x10)) else { return };
    crate::police_car::go_to_world(w, r.d.map, car, &mut to);
    if let Some(g) = pick(p, inner) {
        g.set_pos(0x10, to);
    }
}

fn inner_head(p: &Person) -> Option<&Goal> {
    let h = p.goals.front()?;
    if h.kind() == 6 { h.sub.front() } else { Some(h) }
}

/// The detective's vehicle goal in phase 1 (getting in, 0x743CE0 case 10): his door is asked for every tick; when it
/// is open and every member (and the held prisoner `+0xBC` with an order) is in (head goal a vehicle goal not in
/// phase 1), the doors close, he leaves the map (0x712810), the goal goes to phase 2, he joins the car's
/// passengers and the car drives to the goal's destination (0x617010).
fn board_wait(p: &mut Person, w: &mut World, r: &mut PeopleRun, head: &Goal) {
    let Some(car) = w.obj(p.id).child_list("vehicle").first().copied() else { return };
    let part = head.b[0x16];
    let mut ok = car_doors::door_open(w, r.d.vehicle_anims, car, part);
    car_doors::request(w, car, part);
    let inside = |q: &Person| inner_head(q).is_some_and(|g| g.kind() == 10 && g.b[0xC] != 1);
    for m in members(w, p.id) {
        if let Some(mp) = Person::load(w, m) {
            if !inside(&mp) {
                ok = false;
            }
        }
    }
    if let Some(pr) = officer::link_obj(w, p.id, if p.body.class == 0x14 { "+0xB8" } else { "+0xBC" }) {
        if let Some(pp) = Person::load(w, pr).filter(|q| q.order.is_some()) {
            if !inside(&pp) {
                ok = false;
            }
        }
    }
    if !ok {
        return;
    }
    car_doors::close_all(w, car);
    w.unlink_from_map(p.id);
    if let Some(g) = p.goals.front_mut() {
        g.b[0xC] = 2;
    }
    crate::car_riders::add_passenger(w, car, p.id);
    go_to_goal(w, r, p, car, true);
}

/// The detective's vehicle goal in phase 3 (getting out, set by the car's "arrived" message): his door is asked
/// for until it is open and no member still has a vehicle goal; then he stands at the door, leaves the passenger
/// list, the goal ends; unless a tail goal follows, the order is planned as a walk to the goal's destination, the
/// doors close, the squad copies the order (`+0xC8`) and the head goal starts.
/// The FBI leader (his own copy in `Person14_tick` 0x5815C0) does the same, but his vtable `+4` (0x77FD68) is
/// `Civilian_set_pos` 0x5D1E50 (run 34 O, read through the jump thunk 0x406A05): only he goes to the door, no draw.
fn leave_car(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, head: &Goal) {
    let Some(car) = w.obj(p.id).child_list("vehicle").first().copied() else { return };
    let part = head.b[0x16];
    let mut ok = car_doors::door_open(w, r.d.vehicle_anims, car, part);
    for m in members(w, p.id) {
        if Person::load(w, m).is_some_and(|mp| inner_head(&mp).is_some_and(|g| g.kind() == 10)) {
            ok = false;
        }
    }
    if !ok {
        car_doors::request(w, car, part);
        return;
    }
    match car_doors::door_pos(w, r.d.vehicle_anims, car, part) {
        // run 70 a: he joins his tile at the door before the members do ([`set_pos_with_squad`])
        Some(d) if p.body.class != 0x14 => set_pos_with_squad(p, w, r, d),
        Some(d) => {
            civilian_set_pos(p, r.d.map, d);
            w.place_on_map(p.id);
        }
        None => w.place_on_map(p.id),
    }
    crate::car_riders::remove_passenger(w, car, p.id);
    p.goals.pop_front();
    if p.goals.front().is_none_or(|g| g.kind() != 6) {
        if let Some(o) = p.order.as_ref() {
            // the order's target is the goal's destination for the plan, type 0 (a plain walk)
            let t = head.pos(0x10);
            let f = people::order_flags(o);
            let (run, look) = (((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
            let from = p.body.pos;
            people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, t, run, look);
        }
    }
    car_doors::close_all(w, car);
    copy_order_to_squad(p, w, r, st);
    officer::start_goal(p, w, r);
}

/// `Civilian_set_pos` 0x5D1E50 (person vtable `+4`) on a person in memory: nothing in life state 3; no tile there:
/// `+0x6C` = 0x36 (not moved); else `+0x6C` = 0x29 on a building tile, the tile's street kind on a street, and the
/// position.
fn civilian_set_pos(p: &mut Person, map: &crate::map::Map, pos: Pos) {
    if p.body.life == 3 {
        return;
    }
    match map.tile(i32::from(pos.x), i32::from(pos.y)) {
        None => p.body.tile_kind = 0x36,
        Some(t) => {
            p.body.tile_kind = if t.kind != 0 { 0x29 } else { t.street_kind };
            p.body.pos = pos;
        }
    }
}

/// The detective's vtable `+4` (`Detective_set_pos` 0x74A5B0, run 34 A; vtable 0x782360 `+4` read in the exe, run
/// 34 O; the FBI leader's `+4` is `Civilian_set_pos`, see [`leave_car`]): on a building tile
/// (`Pos_is_building` 0x6064C0) he and every squad member (their own `+4`) go to `pos`; else a ring around it
/// (`n = rand() & 3`, `Spot_reset` 0x60BE90) and `Spot_next` 0x60BAB0 gives him, then each member in squad order,
/// a spot of his own. (Tick 1908 of the real-set-up golden: the detective getting out of his car.)
/// Run 70 a: each `+4` ends in `Entity_set_pos` 0x7125C0 (leave, then join the head of the tile, also the tile he
/// stands on already), one after the other: he is listed first, then each member goes to the head of his tile
/// (emulator, Week 25.011 + 1 week + 7300 ticks reloaded, tick 97: detective 0x11F1 out of his car at (123, 124),
/// then policeman 0x10E6, who stood on that tile already, is listed before him).
pub(crate) fn set_pos_with_squad(p: &mut Person, w: &mut World, r: &mut PeopleRun, pos: Pos) {
    let map = r.d.map;
    let building = map.tile(i32::from(pos.x), i32::from(pos.y)).is_some_and(|t| (1..=11).contains(&t.kind));
    let ms = members(w, p.id);
    let n = if building { None } else { Some((w.rng.next() & 3) as i32) };
    let mut spot = crate::tick::arrest_marker::Spot::default();
    if let Some(n) = n {
        spot.reset(pos, n, &mut w.rng);
    }
    let mut next = |w: &mut World| if n.is_some() { crate::spot::next_spot(&mut spot, map, &mut w.rng) } else { pos };
    let mine = next(w);
    civilian_set_pos(p, map, mine);
    r.store(w, p);
    w.place_on_map(p.id);
    for m in ms {
        let at = next(w);
        if let Some(mut mp) = Person::load(w, m) {
            let placed = mp.body.life != 3 && map.tile(i32::from(at.x), i32::from(at.y)).is_some();
            civilian_set_pos(&mut mp, map, at);
            mp.store(w);
            if placed {
                w.place_on_map(m);
            }
        }
    }
}

/// The next queued order becomes current (`OrderQueue_pop` 0x5691A0), the squad copies it, the head goal
/// starts.
pub(crate) fn next_order(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    officer::queue_pop(p, w);
    copy_order_to_squad(p, w, r, st);
    officer::start_goal(p, w, r);
}

/// A waiting stop (mode 1) and `+0x80`.
pub(crate) fn wait_for_squad(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    officer::push_stop(p, 1, 0);
    officer::start_goal(p, w, r);
}

/// The goto / station step (0x747460 / 0x747540; the leader's 0x5846C0 / 0x5847A0 are the same code with the
/// leader's go 0x5821A0 for the detective's 0x744A70: decided run 48 b, pseudo-C diff): done
/// → the next order; phase 0 with the squad ready → phase 1 and off ([`go`]); phase 1 with the squad ready →
/// done; not ready → wait.
fn goto_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    if done(p) {
        next_order(p, w, r, st);
        return;
    }
    match phase(p) {
        0 => {
            if squad_ready(w, p.id) {
                set_phase(p, 1);
                go(p, w, r, st);
            } else {
                wait_for_squad(p, w, r);
            }
        }
        1 => {
            if squad_ready(w, p.id) {
                set_done(p);
            } else {
                wait_for_squad(p, w, r);
            }
        }
        _ => {}
    }
}

/// The wait step (0x747A30): done → at the target a 12000-tick stop, else back to phase 0; phases as goto.
fn wait_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    if done(p) {
        let t = target(p);
        if (p.body.pos.x, p.body.pos.y) == (t.x, t.y) {
            officer::push_stop(p, 0, 12000);
            officer::start_goal(p, w, r);
        } else {
            set_flags(p, |f| f & 0x83FE);
        }
        return;
    }
    goto_step(p, w, r, st);
}

/// The patrol step (0x7476E0, [`orders::patrol_step`]): the next point (`Patrol_pick_point` 0x748830) and off.
fn patrol_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let grid = p.order.as_ref().map(|o| o.grid_28.clone());
    let count = grid.as_ref().map_or(0, |g| g.data.iter().map(|b| b.count_ones()).sum::<u32>());
    let ready = phase(p) == 0 && !done(p) && count != 0 && squad_ready(w, p.id);
    match orders::patrol_step(&mut w.rng, count, done(p), u32::from(phase(p)), ready) {
        PatrolStep::Finished => {
            set_done(p);
            next_order(p, w, r, st);
        }
        PatrolStep::Next => {
            let pt = super::point::pick_point(r.d.map, &mut w.rng, grid.as_ref().unwrap(), 100_000);
            match pt {
                Some(pt) => {
                    set_target(p, pt);
                    go(p, w, r, st);
                }
                None => r.stubs.hit("Patrol_pick_point found no point (the original loops for ever)"),
            }
        }
        PatrolStep::Wait(t) => {
            officer::push_stop(p, 0, t);
            officer::start_goal(p, w, r);
        }
        PatrolStep::Idle => {}
    }
}

/// `StreetMap` on the tick's map for `Pos_building_enterable`.
pub(crate) struct Streets<'a>(pub(crate) &'a crate::map::Map);

impl behaviour::StreetMap for Streets<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<behaviour::TileView> {
        let t = self.0.tile(i32::from(x), i32::from(y))?;
        // run 56 a: a linked kind-3 / 9 part answers +0x20 / +0x88 / +0xC8 from its anchor (`Map::virtual_tile`)
        let a = self.0.virtual_tile(i32::from(x), i32::from(y))?;
        Some(behaviour::TileView {
            kind: a.kind as i8,
            flags: (a.bits38 >> 3) & 0xFFFF_07FF,
            busy: (a.bits38 & 7) as u8,
            building_type: t.building_type as i16,
            main: t.main,
            street_ok: t.flags28 & 1 != 0,
            street_kind: t.street_kind,
        })
    }
    fn door_on_side(&self, building_type: i16, side: u8) -> bool {
        self.0.doors.get(building_type as usize).is_some_and(|d| d[usize::from(side)] != -1)
    }
    fn street_kind_used(&self, kind: u8) -> bool {
        self.0.kind_has_pavement(kind)
    }
}

/// The investigation step (0x747080, [`orders::investigate_step`]) on the event `+0xC0`.
fn investigate_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let stn = station(w);
    if done(p) {
        if (p.body.pos.x, p.body.pos.y) == (stn.x, stn.y) {
            officer::push_stop(p, 1, 0);
        } else {
            set_target(p, stn);
            go(p, w, r, st);
        }
        officer::start_goal(p, w, r);
        return;
    }
    let Some(ev) = officer::link_obj(w, p.id, "+0xC0") else {
        set_done(p);
        return;
    };
    match phase(p) {
        0 => {
            if !squad_ready(w, p.id) {
                return;
            }
            let mut wit: Vec<(u32, ObjId)> = w.obj(ev).links.iter().filter(|l| l.field == "+0x1C").filter_map(|l| Some((l.at[0], l.target.obj()?))).collect();
            wit.sort_by_key(|x| x.0);
            let count = w.obj(ev).links.iter().filter(|l| l.field == "+0x1C").count() as u8;
            match orders::investigate_step(&mut w.rng, count) {
                Investigate::Done => set_done(p),
                Investigate::CrimeScene => {
                    let at = match &w.obj(ev).data {
                        ObjData::CrimeEvent(e) => Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 },
                        _ => crate::path::NONE,
                    };
                    set_target(p, at);
                    let ok = behaviour::building_enterable(&mut w.rng, &Streets(r.d.map), at.x, at.y);
                    if ok {
                        go(p, w, r, st);
                        set_phase(p, 1);
                    } else {
                        set_done(p);
                    }
                }
                Investigate::Witness(k) => {
                    let home = wit.get(usize::from(k)).and_then(|&(_, who)| w.obj(who).data.actor()).map(|a| (a.f_3e.0, a.f_3f.0));
                    let (hx, hy) = home.unwrap_or((0, 0));
                    set_target(p, Pos { x: (hx as i16), y: (hy as i16), sx: 0x30, sy: 0x30 });
                    go(p, w, r, st);
                    set_phase(p, 1);
                }
            }
        }
        1 => {
            set_flags(p, |f| f & 0x8BFF | 0x800);
            let t = p.order.as_ref().map_or(0, |o| o.f_08);
            officer::push_stop(p, 0, t);
            copy_order_to_squad(p, w, r, st);
        }
        2 => {
            set_target(p, stn);
            go(p, w, r, st);
            set_done(p);
        }
        _ => set_done(p),
    }
}

/// The body-removal step (0x747620, [`orders::body_wait`]).
fn body_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    if done(p) {
        next_order(p, w, r, st);
        return;
    }
    match phase(p) {
        0 => {
            go(p, w, r, st);
            set_phase(p, 1);
        }
        1 => {
            let base = p.order.as_ref().map_or(0, |o| o.f_08);
            let t = orders::body_wait(&mut w.rng, base);
            officer::push_stop(p, 0, t);
            copy_order_to_squad(p, w, r, st);
            officer::start_goal(p, w, r);
            set_done(p);
        }
        _ => {}
    }
}

/// The order step of a detective / leader without goals, by the order type `+0x10`.
fn order_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let Some(t) = p.order.as_ref().map(|o| o.f_10) else { return };
    let leader = p.body.class == 0x14;
    match t {
        orders::order::GOTO => {
            if target(p).x == -1 {
                p.order = None;
                officer::set_link(w, p.id, "route.+0x1C", None);
            } else {
                goto_step(p, w, r, st);
            }
        }
        orders::order::WAIT if !leader => wait_step(p, w, r, st),
        orders::order::PATROL => {
            if leader {
                // 0x5815C0: no grid test, waits with a plain stop goal
                match super::fbi::leader_patrol_step(done(p), u32::from(phase(p)), squad_ready(w, p.id)) {
                    super::fbi::LeaderPatrol::Finished => next_order(p, w, r, st),
                    super::fbi::LeaderPatrol::Next => {
                        let grid = p.order.as_ref().map(|o| o.grid_28.clone()).unwrap();
                        match super::point::pick_point(r.d.map, &mut w.rng, &grid, 100_000) {
                            Some(pt) => {
                                set_target(p, pt);
                                go(p, w, r, st);
                            }
                            None => r.stubs.hit("Fbi_pick_point found no point (the original loops for ever)"),
                        }
                    }
                    super::fbi::LeaderPatrol::WaitForSquad => wait_for_squad(p, w, r),
                    super::fbi::LeaderPatrol::Idle => {}
                }
            } else {
                patrol_step(p, w, r, st);
            }
        }
        orders::order::STATION => goto_step(p, w, r, st),
        orders::order::INVESTIGATE if !leader => investigate_step(p, w, r, st),
        orders::order::INVESTIGATE => super::steps::leader_investigate_step(p, w, r, st),
        orders::order::BODY if !leader => body_step(p, w, r, st),
        orders::order::RAID => super::steps::raid_step(p, w, r, st),
        orders::order::CHASE => super::steps::chase_step(p, w, r, st),
        orders::order::GATHER if !leader => super::steps::gather_step(p, w, r, st),
        orders::order::ESCORT => {
            // the leader's 0x583DC0 is the detective's 0x746950 with the FBI's car / HQ (emulator run 30 E, fe*)
            super::steps::escort_step(p, w, r, st)
        }
        orders::order::COURT if !leader => {}
        _ => {
            // 3, 4 and every type without a step: the order is deleted, the next one starts
            next_order(p, w, r, st);
        }
    }
}

/// `Person12_tick` 0x743CE0 / `Person14_tick` 0x5815C0 on one detective / leader of the world.
pub fn boss_tick(w: &mut World, r: &mut PeopleRun, st: &Street, id: ObjId, o: OfficerOptions) {
    if w.is_removed(id) {
        return;
    }
    // run 65 a: a pooled person (no fresh goal list / order head per detective per tick)
    let Some(mut p) = crate::tick::people::PersonPool::load(w, id) else { return };
    let mut squad = true;
    boss_step(&mut p, w, r, st, o, &mut squad);
    p.store(w);
    let flagged = p.body.flags & 0x80000 != 0;
    crate::tick::people::PersonPool::put(w, p);
    if squad && flagged {
        squad_tick(w, r, st, id, o);
    }
}

/// Slot `+0xA0` of the detective (`Detective_drop_done_marker` 0x74A960) and of the FBI leader (0x587400, the
/// same without the `+0xBC` reset), every 32 ticks: when his marker `+0x68` (an arrest marker,
/// [`crate::tick::arrest_marker`]) is done, he leaves it (marker slot `+4`), `+0x68` = 0; a current order of type
/// 0x20 is deleted (with its goals; detective: `+0xBC` = 0), and every queued order of type 0x20 is removed from
/// the queue `+0x78` (detective: `+0xBC` = 0 when one was found). Disassembly 0x74A960..0x74AA16.
pub fn drop_done_marker(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(k) = r.markers.at_68.get(&p.id).copied() else { return };
    if !r.markers.list.get(k).is_some_and(|m| m.done) {
        return;
    }
    r.markers.slot_remove(w, r.stubs, k, p.id);
    r.markers.at_68.remove(&p.id);
    let detective = p.body.class == 0x12;
    if p.order.as_ref().is_some_and(|o| o.f_10 == 0x20) {
        p.order = None;
        p.goals.clear();
        w.obj_mut(p.id).links.retain(|l| !l.field.starts_with("route."));
        if detective {
            officer::set_link(w, p.id, "+0xBC", None);
        }
    }
    let o = w.obj_mut(p.id);
    let Some(q) = officer::queue_routes(&mut o.data) else { return };
    let gone: Vec<u32> = q.iter().enumerate().filter(|(_, rt)| rt.head.f_10 == 0x20).map(|(i, _)| i as u32).collect();
    if gone.is_empty() {
        return;
    }
    q.retain(|rt| rt.head.f_10 != 0x20);
    // the queued orders' links (`routes_78.*`, index at[0]) follow their order
    o.links.retain(|l| !(l.field.starts_with("routes_78") && gone.contains(&l.at[0])));
    for l in o.links.iter_mut().filter(|l| l.field.starts_with("routes_78")) {
        l.at[0] -= gone.iter().filter(|&&g| g < l.at[0]).count() as u32;
    }
    if detective {
        officer::set_link(w, p.id, "+0xBC", None);
    }
}

/// The body of [`boss_tick`] on the boss in memory (also slot `+0x4C` from `Tail_follow`, run 31 B); `squad`
/// false: the squad's ticks are skipped.
pub(crate) fn boss_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, o: OfficerOptions, squad: &mut bool) {
    let dirs = r.d.anims.dirs(p.body.anim);
    crate::tick::civilian_wrap_frames(&mut p.body.dir, &mut p.body.dir2, dirs);
    if p.body.life != 0 && p.body.life != 4 {
        officer::engine(p, w, r, st, o);
        return;
    }
    if p.body.counter & 0x1F == 0 {
        drop_done_marker(p, w, r);
    }
    if p.order.is_none() {
        next_order(p, w, r, st);
        return;
    }
    let Some(head) = p.goals.front().cloned() else {
        order_step(p, w, r, st);
        return;
    };
    match head.kind() {
        1 => {
            if head.b[0xA] != 0 {
                let all_idle = members(w, p.id).into_iter().all(|m| {
                    w.obj(m).data.civilian().and_then(|c| c.base.route.as_ref()).is_none_or(|rt| rt.head.f_10 == 4)
                });
                if all_idle {
                    if let Some(g) = p.goals.front_mut() {
                        g.set_i16(8, 1);
                    }
                }
            }
            officer::engine(p, w, r, st, o);
        }
        6 => {
            if p.body.counter % 12 == 0 {
                let mut list = officer::seen(w, p.id);
                officer::prune(p, w, r, &mut list);
                officer::scan(p, w, r, st, &mut list, o);
                officer::set_seen(w, p.id, &list);
            }
            // run 57 d: `Person12_tick` 0x743CE0 case 6 compares the head goal POINTER read before slot +0x58 (as
            // `Hood1C_tick`, tick::goal_pool): a new head goal in the old tail goal's block passes, and
            // `Gangster_tail_tick` pops it (0x5DE93A). Newcity seed 4 week 9 tick 5326, detective 0x119F: open
            // fire, a chase, open fire again in his messages; the second shoot goal takes the tail goal's block and
            // is popped (order 3 without goals, ended at his next tick). The port kept the shoot goal, so at tick
            // 5424 lieutenant 0x1692 of gang 2 saw him shooting at a gang-2 man and stopped walking.
            let mut reused = false;
            if p.body.counter.wrapping_add(8) & 0xF == 0 {
                let before = crate::tick::goal_pool::watch(p.id);
                officer::deliver(p, w, r, st, o);
                reused = crate::tick::goal_pool::finish(before);
            }
            // (the new head must still be there: hum2 week 5 tick 3674, detective 0x11C2: a shoot goal took the block
            // and was freed again by a chase order without goals -> NULL head, no tail tick)
            if p.order.is_some() && reused && p.goals.front().is_some_and(|g| g.kind() == 3) {
                crate::tick::tail::gangster_tail_tick_other(p, w, r);
            } else if p.order.is_some() && p.goals.front() == Some(&head) {
                // Gangster_tail_tick 0x5DE910 (emulator run 30 E, cases t_tt*)
                crate::tick::tail::gangster_tail_tick(p, w, r);
            } else {
                *squad = false;
            }
        }
        10 => match head.b[0xC] {
            1 => board_wait(p, w, r, &head),
            2 => {
                officer::engine(p, w, r, st, o);
                if let Some(car) = w.obj(p.id).child_list("vehicle").first().copied() {
                    car_doors::close_all(w, car);
                    if let Some(e) = w.obj(car).data.entity() {
                        p.body.pos = Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 };
                    }
                }
            }
            3 => leave_car(p, w, r, st, &head),
            _ => {
                p.goals.pop_front();
                officer::start_goal(p, w, r);
            }
        },
        _ => officer::engine(p, w, r, st, o),
    }
}

/// The squad's ticks (0x743CE0's end, with `+0x64` bit 0x80000): a killed member (life state 2) leaves the squad
/// list `+0x98` and is appended to game list `+0x24` (run 49 b, disassembly 0x74484F: `ECX = game + 0x24`,
/// `List_append_unique` 0x409057; his life state is not changed), every other member runs his goal engine (vt `+0x4C`).
pub fn squad_tick(w: &mut World, r: &mut PeopleRun, st: &Street, id: ObjId, o: OfficerOptions) {
    crate::tick::people::squad_cursor_take(id);
    let mut squad = members(w, id);
    let mut i = 0;
    while i < squad.len() {
        let m = squad[i];
        i += 1;
        if w.obj(m).data.life_state() == Some(2) {
            for c in &mut w.obj_mut(id).children {
                if c.field == "members" {
                    c.ids.retain(|&x| x != m);
                }
            }
            w.list_add_unique(crate::world::GameList::Objects, m);
            continue;

        }
        // run 68 i: the next members' memory asked for ahead (a hint only)
        crate::tick::people::prefetch_people(w, &squad, i - 1);
        crate::draw_probe::trace_obj(w, m);
        officer::tick(w, r, st, m, o);
        crate::draw_probe::trace_obj(w, id);
        // run 53 c: the squad list's cursor (detective `+0xA0` / `+0xB4`, FBI leader `+0x9C` / `+0xB0`; loops
        // 0x7447xx / 0x581Fxx step it after the member's slot `+0x4C`) is shared with `Gangster_attack` 0x4C8520 on
        // this group and the squad open fire 0x7457B0 / 0x582EE0: such a walk inside the member's tick leaves it at
        // the end (the squad tick ends) or on a member (it goes on after him), as the gangsters' `people::squad_tick`
        match crate::tick::people::squad_tick_cursor_action(o.fix_gq10, crate::tick::people::squad_cursor_take(id)) {
            crate::tick::people::SquadTickCursorAction::Keep => {}
            crate::tick::people::SquadTickCursorAction::End => break,
            crate::tick::people::SquadTickCursorAction::After(x) => {
                let now = members(w, id);
                let Some(k) = now.iter().position(|&q| q == x) else { break };
                squad = now[k + 1..].to_vec();
                i = 0;
            }
        }
    }
}

/// `Police_tick` 0x56CDE0 and `Fbi_tick` 0x4F3CC0: every detective of the five police lists, then every FBI
/// leader ([`boss_tick`], which ticks the squads).
pub fn police_fbi_tick(w: &mut World, r: &mut PeopleRun, o: OfficerOptions) {
    police_fbi_tick_lod(w, r, o, None);
}

/// [`police_fbi_tick`] with the Fan large city's level of detail for the squads ([`crate::tick::lod::Lod::police`],
/// run 82 p; `None` or a level of detail that is off: every squad every slow tick, as the original).
pub fn police_fbi_tick_lod(w: &mut World, r: &mut PeopleRun, o: OfficerOptions, mut lod: Option<&mut crate::tick::lod::Lod>) {
    use crate::tick::lod::Tick;
    let st = Street::build(w);
    // (draw_probe: the call sites in Police_tick 0x56CDE0 / Fbi_tick 0x4F3CC0)
    let mut lists = Vec::new();
    if let Some(police) = w.lists.t21 {
        for (list, pc) in super::DETECTIVE_LISTS.into_iter().zip([0x56CDF2, 0x56CE0E, 0x56CE2A, 0x56CE46, 0x56CE62]) {
            lists.push((police, list, pc));
        }
    }
    if let Some(fbi) = w.lists.t22 {
        lists.push((fbi, "type14", 0x4F3CCC));
    }
    // Each list is walked node by node, the next node read after the call (disassembly 0x56CDEE..0x56CDFE): one who
    // leaves the list during his own tick (his node goes back to the pool with `next` = 0) ends the walk of that
    // list for this tick (run 35 B: busy week sds.02 tick 2536, a dying detective; the same walk as GW6 / GP7).
    for (owner, list, pc) in lists {
        let mut i = 0;
        loop {
            let Some(&b) = w.obj(owner).child_list(list).get(i) else { break };
            // run 68 i: the next detectives' memory asked for ahead (a hint only, as the people walk)
            crate::tick::people::prefetch_people(w, w.obj(owner).child_list(list), i);
            let speed = match lod.as_deref().map_or(Tick::Normal, |l| l.police(w, b)) {
                Tick::Normal => None,
                Tick::Skip => {
                    i += 1;
                    continue;
                }
                Tick::Fast(s) => Some(std::mem::replace(&mut w.game.city.g_16d8, s)),
            };
            crate::draw_probe::mark_obj(pc, w, b);
            boss_tick(w, r, &st, b, o);
            if let Some(s) = speed {
                w.game.city.g_16d8 = s;
            }
            if let Some(l) = lod.as_deref_mut() {
                l.note_police(w, b);
            }
            match w.obj(owner).child_list(list).iter().position(|&x| x == b) {
                Some(j) => i = j + 1,
                None => break,
            }
        }
    }
}
