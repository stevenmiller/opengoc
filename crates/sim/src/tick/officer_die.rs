// SPDX-License-Identifier: GPL-3.0-or-later
//! Slot `+0x30` (die) of the officers (helper "officerdie"; docs/systems/officer_die.md):
//! - policemen 0x11 `Policeman_die` 0x51B400 / agents 0x13 `Agent_die` 0x429990 ([`base_die`]): only in life
//!   state 0 or 4; with an order whose head goal is a shoot goal (kind 3) at the order's target, or a tail goal
//!   (kind 6) with "target in sight" (`+0x18` bit 6), the boss `+0x88` gets slot `+0x5C(target, 5)` (count the
//!   squad's tail goals); the policeman then clears the tail goal's bit 6 (the agent does not); then
//!   `Person_die` 0x5DB940 ([`super::hood_goals::person_die`]);
//! - detectives 0x12 `Detective_die` 0x7450F0 / FBI leaders 0x14 `Leader_die` 0x582820 ([`boss_die`]): out of
//!   the car's passengers (`+0xB8` / `+0xB4`, list `+0x28`); the first squad member in life state 0 (list `+0x98` /
//!   `+0x94`) becomes the new boss (a new object copied from him with his game id; his old object is retired,
//!   class 0x11 / 0x13 in life state 3; run 37 D2, was a class change in place): the dead boss's order with its goals and queued orders, car, target (`+0xBC` / `+0xB8`; a
//!   gangster / lieutenant (FBI also 0x1A, 0x1B, 0x1D) target gets `+0xA4` = new boss), the rest of the squad
//!   (`+0x88` = new boss), the held object `+0x68`; a detective's attitudes are refreshed (slot `+0x9C` 0x74A8D0:
//!   `hostility − fear − 6` as a byte), he takes the dead one's place in the police patrol cells (0x579850) and is
//!   appended to the police list that holds the dead one (`+0x118 … +0x198`); a leader is appended to the FBI
//!   list `+0xB8`. Without a living member: out of the patrol cell (detective), car slot `+0x40` when riding
//!   (`Vehicle_park` 0x615730, [`park_car`]), the car back to the car pool (police `+0xD8` / FBI `+0x118` = the saved
//!   `vehicles` lists of the police / FBI objects, `PtrList_add_unique` 0x42C4B0). Then the event link
//!   (`+0xC0` / `+0xBC`) is cleared and the base die above runs.
//!
//! Original bug GP6 (BUGS.md; disassembly 0x582B87..0x582DDB): the FBI leader's car is handed to the new leader
//! but `+0xB4` is not cleared, so it is also put into the FBI car pool `+0x118` (the detective's code clears
//! `+0xB8`). Reproduced (the car is the new leader's `vehicle` child and also listed in the FBI's `vehicles`);
//! `PeopleOptions::fix_gp6` leaves it out of the pool.

use super::people::{self, PeopleRun, Person};
use crate::patrol::officer::{link_obj, set_link};
use crate::world::{ChildList, Class, Link, ObjData, ObjId, Ref, World};
use formats::save::objects::person::{Type12, Type14};

fn life(w: &World, id: ObjId) -> Option<u8> {
    w.obj(id).data.civilian().map(|c| c.base.base.bits_24b)
}

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

/// Slot `+0x30` of an officer (class 0x11..=0x14) stored in the world.
pub fn die(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(l) = life(w, id) else { return };
    if l != 0 && l != 4 {
        return;
    }
    if matches!(class_of(w, id), 0x12 | 0x14) {
        boss_die(w, r, id);
    }
    base_die(w, r, id);
}

/// What the head goal of a dying officer makes him tell his boss (0x51B400 / 0x429990 before `Person_die`):
/// `Some((target, clear_bit6))` for slot `+0x5C(target, 5)`. `order_target` is the order's `+0x1C`.
pub fn boss_notice(has_order: bool, head: Option<&super::goals::Goal>, order_target: Option<ObjId>, policeman: bool) -> Option<(ObjId, bool)> {
    if !has_order {
        return None;
    }
    let h = head?;
    let t = people::obj_of(h.u32(8))?;
    match h.kind() {
        3 if order_target == Some(t) => Some((t, false)),
        6 if h.u32(0x18) & 0x40 != 0 => Some((t, policeman)),
        _ => None,
    }
}

/// The whole decision of 0x51B400 / 0x429990: `None` when the life state is not 0 or 4 (nothing happens), else
/// `Some(notice)`: the boss message ([`boss_notice`], only with a boss) and then `Person_die`.
pub fn base_die_plan(life: u8, policeman: bool, has_order: bool, head: Option<&super::goals::Goal>, order_target: Option<ObjId>, has_boss: bool) -> Option<Option<(ObjId, bool)>> {
    if life != 0 && life != 4 {
        return None;
    }
    Some(boss_notice(has_order, head, order_target, policeman).filter(|_| has_boss))
}

/// `Policeman_die` 0x51B400 / `Agent_die` 0x429990.
pub fn base_die(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(mut p) = r.load(w, id) else { return };
    let policeman = matches!(p.body.class, 0x11 | 0x12);
    let boss = link_obj(w, id, "+0x88");
    let target = link_obj(w, id, "route.+0x1C");
    let Some(notice) = base_die_plan(p.body.life, policeman, p.order.is_some(), p.goals.front(), target, boss.is_some()) else {
        return;
    };
    if let (Some((t, clear)), Some(b)) = (notice, boss) {
        super::messages::send(w, r, b, Some(t), 5);
        if clear {
            if let Some(g) = p.goals.front_mut() {
                let v = g.u32(0x18) & !0x40;
                g.set_u32(0x18, v);
            }
        }
    }
    super::hood_goals::person_die(&mut p, w, r);
    r.store(w, &p);
}

fn child_list_mut<'a>(w: &'a mut World, o: ObjId, field: &'static str) -> &'a mut Vec<ObjId> {
    let ob = w.obj_mut(o);
    if let Some(i) = ob.children.iter().position(|c| c.field == field) {
        return &mut ob.children[i].ids;
    }
    ob.children.push(ChildList { field, ids: Vec::new() });
    &mut ob.children.last_mut().unwrap().ids
}

/// Moves `o` to the end of `owner`'s child list `field` (out of its old owner's list).
fn move_child(w: &mut World, o: ObjId, owner: ObjId, field: &'static str) {
    if let Some((old, f)) = w.obj(o).owner {
        if let Some(c) = w.obj_mut(old).children.iter_mut().find(|c| c.field == f) {
            c.ids.retain(|&x| x != o);
        }
    }
    let l = child_list_mut(w, owner, field);
    if !l.contains(&o) {
        l.push(o);
    }
    w.obj_mut(o).owner = Some((owner, field));
}

/// The patrol cell 0x579850 takes from the officer's patrol order (type 0x0E): his current order when it is one,
/// else the **last** 0x0E of his queue (the loop 0x5798C4.. overwrites the cell per match); none: `None` (nothing
/// happens). The cell is the mean cell `BitGrid_mean_cell` 0x411FF0 of the order's block grid `+0x28`
/// (0x57987C / 0x5798E0), `x / 4`, `y / 4` (signed), index `x/4 · 8 + y/4` (police `+0x1D8 + index · 0x20`, as the
/// `grid` links). An empty grid leaves the original's two stack words unset (counted stub; nothing happens here).
fn patrol_cell(w: &World, r: &mut PeopleRun, p: &Person) -> Option<u32> {
    let grid = if let Some(o) = p.order.as_ref().filter(|o| o.f_10 == 0x0E) {
        &o.grid_28
    } else {
        let routes = match &w.obj(p.id).data {
            ObjData::T11(t) => &t.routes,
            ObjData::T12(t) => &t.base.routes,
            _ => return None,
        };
        &routes.iter().rev().find(|r| r.head.f_10 == 0x0E)?.head.grid_28
    };
    let Some((x, y)) = crate::plans::gcentre(grid) else {
        r.stubs.hit("Police_cell_replace: empty patrol grid (original reads unset stack words)");
        return None;
    };
    u32::try_from((x / 4) * 8 + y / 4).ok()
}

/// `Police_cell_replace` 0x579850(dead, new): with a patrol order, the dead detective leaves the patrol cell of
/// that order ([`patrol_cell`]; run 49 a2, was the cell that holds him) and `new` (if any) is appended to the same
/// cell; when that cell does not hold him nothing happens (0x5798F0.. returns before `new` is added).
fn cell_replace(w: &mut World, police: ObjId, d: ObjId, cell: u32, new: Option<ObjId>) {
    if !w.obj(police).links.iter().any(|l| l.field == "grid" && l.at[0] == cell && l.target.obj() == Some(d)) {
        return;
    }
    let o = w.obj_mut(police);
    let mut left: Vec<Link> = o.links.iter().filter(|l| l.field == "grid" && l.at[0] == cell && l.target.obj() != Some(d)).cloned().collect();
    left.sort_by_key(|l| l.at[1]);
    if let Some(n) = new {
        if !left.iter().any(|l| l.target.obj() == Some(n)) {
            left.push(Link { field: "grid", at: [cell, 0, 0], target: Ref::To(n) });
        }
    }
    for (k, l) in left.iter_mut().enumerate() {
        l.at[1] = k as u32;
    }
    o.links.retain(|l| !(l.field == "grid" && l.at[0] == cell));
    o.links.extend(left);
}

/// `Detective_die` 0x7450F0 / `Leader_die` 0x582820 up to the base die (see the module doc).
fn boss_die(w: &mut World, r: &mut PeopleRun, d: ObjId) {
    let Some(dp) = r.load(w, d) else { return };
    let fbi = dp.body.class == 0x14;
    let in_car = super::messages::busy_in_car(&dp);
    let car = w.obj(d).child_list("vehicle").first().copied();
    if let Some(c) = car {
        crate::car_riders::remove_passenger(w, c, d);
    }
    // 0x745157 / 0x5829C3: he leaves his arrest marker `+0x68` at once (slot `+4`); the link stays for a successor
    if let Some(k) = r.markers.at_68.get(&d).copied() {
        r.markers.slot_remove(w, r.stubs, k, d);
    }
    let police = if fbi { w.lists.t22 } else { w.lists.t21 };
    let members = w.obj(d).child_list("members").to_vec();
    let succ = members.iter().copied().find(|&m| life(w, m) == Some(0));
    let mut car_left = car;
    match succ {
        None => {
            if let (false, Some(pol)) = (fbi, police) {
                if let Some(cell) = patrol_cell(w, r, &dp) {
                    cell_replace(w, pol, d, cell, None);
                }
            }
            if let (true, Some(c)) = (in_car, car) {
                // 0x618D40 → car vtable +0x40 = `Vehicle_park` 0x615730 (find a stop near the car and drive there)
                park_car(w, r, c);
            }
        }
        Some(m) => {
            if let Some(n) = promote(w, r, &dp, m, fbi, police) {
                if in_car {
                    // 0x745305..0x745310 (detective) / 0x582B77..0x582B82 (FBI leader): `Entity_unlink_from_map`
                    // 0x712810 on the new boss ([EBP-0x10]), then on the promoted member ([EBP-0x18] / [EBP-0x14])
                    // when the dead boss was in a car (run 54 c; as `Gangster_die`, run 52 a)
                    w.unlink_from_map(n);
                    w.unlink_from_map(m);
                }
                if let Some(c) = car {
                    move_child(w, c, n, "vehicle");
                    crate::car_riders::add_passenger(w, c, n);
                    // BUGS.md GP6: the leader's `+0xB4` is not cleared after the hand-over (the detective's
                    // `+0xB8` is), so the car also goes into the FBI car pool below
                    if !fbi || r.opts.fix_gp6 {
                        car_left = None;
                    }
                }
            }
        }
    }
    if let (Some(c), Some(pool)) = (car_left, police) {
        // PtrList_add_unique 0x42C4B0 on the police's +0xD8 / the FBI's +0x118 (the "vehicles" lists); then my
        // +0xB8 / +0xB4 = 0
        if w.obj(c).owner.is_some_and(|(o, f)| o == d && f == "vehicle") {
            move_child(w, c, pool, "vehicles");
        } else {
            // GP6: the car stays the new leader's (`vehicle` child) and is listed in the pool as well
            let l = child_list_mut(w, pool, "vehicles");
            if !l.contains(&c) {
                l.push(c);
            }
        }
    }
    if let Some(c) = car {
        child_list_mut(w, d, "vehicle").retain(|&x| x != c);
    }
    set_link(w, d, if fbi { "+0xBC" } else { "+0xC0" }, None);
}

/// A truck or car with its model (the template index: a car's kind, 3 for a truck).
fn road_vehicle(d: &ObjData) -> Option<(&formats::save::objects::vehicle::Vehicle, usize)> {
    match d {
        ObjData::Car(car) => Some((&car.base, usize::from(car.kind))),
        ObjData::Truck(truck) => Some((&truck.base, 3)),
        _ => None,
    }
}

/// Car slot `+0x40` (the same function in the car and truck vtables, 0x780560 / 0x780728) = `Vehicle_park` 0x615730 ([`crate::vehicle_route::park_with`]) on the car `c` of the World.
/// The map is read-only in the people tick: the park runs on a copy (only when it can get past its early returns;
/// the tile marks queued so far in this tick applied first) and its `+0x2C` changes are queued in
/// [`World::tile_marks`] for the end of the tick. Nobody reads them stale (run 51 a): in the people tick the tile
/// flags `+0x2C` are read by this park (every caller: officer / gangster / lieutenant deaths, `leave_car`, the
/// messages) and `police_car::go_to_map`, which apply the queued marks first, by `vehicle_leave::apply` (the
/// same), and by the walkers' kerb test (`walk_rules::kerb_busy`, the lane counters), which applies them too
/// since run 51 a ([`super::goals::GoalCtx::tile_marks`]); the vehicles of the tick ran before the people
/// (`run_tick` A2..A4) and the marks are on the map before the next tick. The tile-slot calls of each `Vehicle_set_destination` (0x614040 before the
/// route, 0x6145C0 after it, run 35 M2) run on the car's slot state (`+0x84..`, `+0x128`, `+0x140`, `+0x144`,
/// `+0x148`, the turn bits of the World's drive kit) as in the vehicle tick; `Junction_leave` 0x47C910 when 0x6145C0
/// says so. Emulator: `tests/vehicle_park_slots.rs` (`tools/parkslotcase.py`).
pub fn park_car(w: &mut World, r: &mut PeopleRun, c: ObjId) {
    use crate::tick::vehicle_run::{pack_158, pack_60, unpack_158, unpack_54, unpack_60};
    use crate::tick::vehicle_slots_run::{self as vs, JWorld};
    use formats::save::objects::vehicle as sv;
    let to_pos = |p: &formats::save::objects::Pos| crate::behaviour::Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 };
    let sv_pos = |p: crate::behaviour::Pos| formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 };
    let (mut v, me_class) = {
        let Some((b, model)) = road_vehicle(&w.obj(c).data) else { return };
        let v = crate::vehicle_route::ParkVehicle {
            pos: to_pos(&b.base.pos),
            heading: b.f_48[2],
            dirs: w.values.vehicle_templates.get(model * 11).copied().unwrap_or(16),
            flags54: unpack_54(b.b_0),
            flags60: unpack_60(b.b_1),
            flags158: unpack_158(b.bits_158),
            state4f: b.f_48[7],
            dest: to_pos(&b.pos),
            queue: b
                .waypoints
                .iter()
                .map(|x| {
                    let [b8, b9] = x.f_08.unwrap_or([0, 0]);
                    crate::path::Waypoint { kind: x.head.kind, pos: to_pos(&x.head.pos), b8, b9, dx: x.head.f_0a as i8, dy: x.head.f_0b as i8 }
                })
                .collect(),
        };
        (v, b.base.kind)
    };
    let mut slot_state = None;
    let res = if v.queue.first().is_some_and(|x| x.kind != 2) {
        let mut map = r.d.map.clone();
        for k in &w.tile_marks {
            if let Some(mut t) = map.tile_mut(k.x.into(), k.y.into()) {
                t.flags2c = (t.flags2c & !k.clear) | k.set;
            }
        }
        let before = map.clone();
        let turns = w.drive_kit.as_ref().and_then(|k| k.slot_turns.get(&c).copied()).unwrap_or([0; 12]);
        let s = {
            let Some((b, _)) = road_vehicle(&w.obj(c).data) else { return };
            vs::load_slots(b, &w.obj(c).links, &map, turns)
        };
        // the router reads the game tables (a copy: the slot calls' Junction_leave writes the junctions)
        let game = w.game.clone();
        w.tile_people.dirty.mark_all();
        let World { rng, objects, game: gm, game_links, tile_people, .. } = w;
        let mut hook = PeopleSlots { s, jw: JWorld { game: gm, glinks: game_links, objects: &mut *objects }, tiles: tile_people, me: c, me_class };
        let res = crate::vehicle_route::park_with(&mut map, &game, rng, &mut v, &mut hook);
        if res.routed > 0 {
            slot_state = Some(hook.s);
        }
        let tw = before.tiles_w().max(1) as usize;
        for (i, (a, b)) in before.tiles.iter().zip(map.tiles.iter()).enumerate() {
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark {
                    x: (i % tw) as i16,
                    y: (i / tw) as i16,
                    clear: a.flags2c & !b.flags2c,
                    set: b.flags2c & !a.flags2c,
                });
            }
        }
        res
    } else {
        v.flags60 &= !0x40;
        crate::vehicle_route::Parked::default()
    };
    if res.route_failed {
        r.stubs.hit("Vehicle_route: runaway search (GR1-GR3)");
    }
    w.tile_people.dirty.mark(c);
    let ob = &mut w.objects[c.index()];
    let b = match &mut ob.data {
        ObjData::Car(car) => &mut car.base,
        ObjData::Truck(truck) => &mut truck.base,
        _ => return,
    };
    if let Some(s) = &slot_state {
        // the stopping gap of Vehicle_fill_slots (+0x54 bits 3–6), as the vehicle tick
        b.b_0 = crate::tick::vehicle_run::pack_54((unpack_54(b.b_0) & !0x78) | (s.flags_54 & 0x78));
        let turns = vs::store_slots(b, &mut ob.links, s);
        if let Some(k) = w.drive_kit.as_mut() {
            k.slot_turns.insert(c, turns);
        }
    }
    b.b_1 = pack_60(v.flags60);
    b.bits_158 = pack_158(v.flags158);
    b.f_48[7] = v.state4f;
    b.pos = sv_pos(v.dest);
    // the saved +0xC words stay with the way-points kept at the front (the park only cuts or replaces the queue)
    let old = std::mem::take(&mut b.waypoints);
    b.waypoints = v
        .queue
        .iter()
        .enumerate()
        .map(|(i, q)| sv::Waypoint {
            head: sv::WaypointHead {
                pos: sv_pos(q.pos),
                kind: q.kind,
                f_0a: q.dx as u8,
                f_0b: q.dy as u8,
                f_0c: old.get(i).filter(|o| o.head.kind == q.kind).map_or(0, |o| o.head.f_0c),
            },
            f_08: if q.kind <= 2 { Some([q.b8, q.b9]) } else { None },
        })
        .collect();
}

/// The car's tile slots for [`park_car`] (the slot calls of `Vehicle_set_destination`).
pub(crate) struct PeopleSlots<'a> {
    pub(crate) s: crate::tick::vehicle::slots::SlotState,
    pub(crate) jw: crate::tick::vehicle_slots_run::JWorld<'a>,
    pub(crate) tiles: &'a crate::world::TilePeople,
    pub(crate) me: ObjId,
    pub(crate) me_class: u8,
}

impl crate::vehicle_route::SetDestSlots for PeopleSlots<'_> {
    fn release(&mut self, map: &mut crate::map::Map, pos: crate::behaviour::Pos, old: &[crate::path::Waypoint]) {
        crate::tick::vehicle::slots::slot0_release(&self.s, pos, old, map);
    }
    fn fill(&mut self, map: &mut crate::map::Map, rng: &mut crate::rng::GameRng, pos: crate::behaviour::Pos, queue: &[crate::path::Waypoint], state4f: u8) {
        crate::tick::vehicle_slots_run::refill(&mut self.s, pos, queue, map, self.tiles, &mut self.jw, rng, self.me, self.me_class, state4f);
    }
}

/// 0x7451F9..0x74567D / 0x582A8D..0x582DC2: the member `m` (already out of nothing; he leaves the dead boss's
/// squad here, 0x57E1C0 / `List_remove_value`) is copied into a **new object** (`operator new` 0xCC + `Person11_ctor`
/// + detective vtable 0x782360 + `Policeman_copy` 0x519900 / 0xC8 + `Person13_ctor` + leader vtable 0x77FD68 +
/// 0x427E60), type 0x12 / 0x14, `+0x88` = 0; a detective's attitudes (slot `+0x9C` 0x74A8D0, as
/// [`crate::police_week::detective_copy`]: `+0x71` / `+0x72` / `+0x90` the ctor's 0, the `+0x64` bits of the civilian
/// copy). The copy keeps the member's game id (`Actor_copy`) and its `Entity_copy` calls the new detective's vt `+4`
/// (`Detective_set_pos` 0x74A5B0) with the member's position: the draws of
/// [`crate::police_week::area_copy_draws`] (a leader's vt `+4` takes none). Order serials: the copy deep-copies the
/// member's route `+0x54` and queue `+0x78` (one each), the copied route is then deleted; a new `Order_ctor` for the
/// dead boss's order (`Order_copy_goals` 0x568CF0: the dead one's ids copied over it) and one per order of his
/// queue (`OrderQueue_copy` 0x569660). Then (detective) `Police_cell_replace`, the target `+0xBC` / `+0xB8`, the
/// message pairs (not saved) and the member's **vt `+8`** (policeman 0x51B5F0 = his orders freed + Civilian 0x5DC040,
/// [`crate::police_week::retire_policeman`]; agent: [`crate::actions::retire`]): the old object stays in game list
/// `+0x24` in life state 3 with class 0x11 / 0x13, so a fight sweep that holds it drops it (run 37 D2, emulator:
/// `tests/run37_sqenter_real.rs` police cases; before, the member was promoted in place and fought on). The rest of
/// the squad, the held object and the force's list (detective: the police list that holds the dead one; leader:
/// FBI `+0xB8`, 0x45EA70) go to the new object. Returns the new boss, `None` when `m` is not of the member class.
fn promote(w: &mut World, r: &mut PeopleRun, dp: &Person, m: ObjId, fbi: bool, police: Option<ObjId>) -> Option<ObjId> {
    let d = dp.id;
    let at = r.load(w, m).map(|p| p.body.pos);
    // run 73 f: both copied below (the member's data, the dead one's route links) as the store left them (live table)
    w.objects.flush_obj(m);
    w.objects.flush_obj(d);
    // the member's copy: his route and queue copied (serials), then the route deleted and the queue replaced
    let (copied, data, class) = match (&w.obj(m).data, &w.obj(d).data) {
        (ObjData::T11(t), ObjData::T12(b)) if !fbi => {
            let mut base = (**t).clone();
            let copied = usize::from(base.base.base.route.is_some()) + base.routes.len();
            crate::police_week::detective_copy(&mut base);
            base.base.base.route = None;
            base.routes = b.base.routes.clone();
            (copied, ObjData::T12(Box::new(Type12 { base, members: Vec::new(), vehicle: None })), Class::T12)
        }
        (ObjData::T13(t), ObjData::T14(b)) if fbi => {
            let mut base = (**t).clone();
            let copied = usize::from(base.base.base.route.is_some()) + base.routes.len();
            // +0x71 / +0x72 are Person13_ctor's 0 (0x427E60 does not copy them), as `fbi_new_leader`
            (base.f_71, base.f_72) = (0, 0);
            base.base.base.base.base.kind = 0x14;
            base.base.base.route = None;
            base.routes = b.base.routes.clone();
            (copied, ObjData::T14(Box::new(Type14 { base, members: Vec::new(), vehicle: None })), Class::T14)
        }
        _ => {
            r.stubs.hit("officer die: squad member of an unexpected class");
            return None;
        }
    };
    // out of the dead boss's squad
    child_list_mut(w, d, "members").retain(|&x| x != m);
    if w.obj(m).owner.is_some_and(|(o, f)| o == d && f == "members") {
        w.obj_mut(m).owner = None;
    }
    let mut spot = None;
    if !fbi {
        if let Some(at) = at {
            let mut rng = w.rng;
            spot = crate::police_week::area_copy_draws(r.d.map, &mut rng, at);
            w.rng = rng;
        }
    }
    for _ in 0..copied {
        let _ = people::new_order(r.next_order_id);
    }
    // the copied links (not the boss +0x88, not the deleted route's); the dead boss's order and queue references
    let mut links: Vec<Link> = w
        .obj(m)
        .links
        .iter()
        .filter(|l| l.field != "+0x88" && !l.field.starts_with("route.") && !l.field.starts_with("routes_78"))
        .cloned()
        .collect();
    links.extend(w.obj(d).links.iter().filter(|l| l.field.starts_with("route.") || l.field.starts_with("routes_78")).cloned());
    // run 57 b: the dead boss's message stack (`+0xC4` / leader `+0xC0`) is copied over the new one's, in order
    // (`PairList_copy` 0x401069 at 0x7453D6 / 0x582C3D; busy v2 week 4 tick 4642: the new detective 0x1136 delivers
    // the dead one's undelivered messages)
    links.retain(|l| l.field != "patrol.msgq");
    links.extend(w.obj(d).links.iter().filter(|l| l.field == "patrol.msgq").cloned());
    let n = w.add_object(class, data, None);
    w.obj_mut(n).links = links;
    // the detective's vt +4 put him on the spot's tile list; the copied position is not a move (run 40 a)
    if let (Some(s), Some(at)) = (spot, at) {
        w.tile_people.join_off_pos(n, (s.x, s.y), (at.x, at.y));
    }
    for f in ["members", "vehicle"] {
        w.obj_mut(n).children.push(ChildList { field: f, ids: Vec::new() });
    }
    if dp.order.is_some() {
        // Order_ctor for the copy with the goals
        let _ = people::new_order(r.next_order_id);
    }
    let queued = match &w.obj(d).data {
        ObjData::T12(t) => t.base.routes.len(),
        ObjData::T14(t) => t.base.routes.len(),
        _ => 0,
    };
    for _ in 0..queued {
        let _ = people::new_order(r.next_order_id);
    }
    if let Some(mut np) = r.load(w, n) {
        np.order = dp.order.clone();
        np.goals = dp.goals.iter().map(super::goals::Goal::order_copy).collect(); // 0x568CF0: Goal_copy 0x5617B0 per goal
        r.store(w, &np);
    }
    if let (false, Some(pol)) = (fbi, police) {
        if let Some(cell) = patrol_cell(w, r, dp) {
            cell_replace(w, pol, d, cell, Some(n));
        }
    }
    // the target / prisoner
    let tf = if fbi { "+0xB8" } else { "+0xBC" };
    if let Some(t) = link_obj(w, d, tf) {
        set_link(w, n, tf, Some(t));
        let tc = class_of(w, t);
        let hood = if fbi { matches!(tc, 0x1A..=0x1D | 0x1F) } else { matches!(tc, 0x1C | 0x1F) };
        if hood {
            set_link(w, t, "+0xA4", Some(n));
        }
    }
    // the member's vt +8
    if fbi {
        crate::actions::retire(w, m);
    } else {
        crate::police_week::retire_policeman(w, m);
    }
    // the rest of the squad
    for mm in w.obj(d).child_list("members").to_vec() {
        set_link(w, mm, "+0x88", Some(n));
        move_child(w, mm, n, "members");
    }
    // 0x7454F9 / 0x582D60: the arrest marker `+0x68` is the new boss's now, and he joins its list (slot `+8`)
    if let Some(k) = r.markers.at_68.remove(&d) {
        r.markers.at_68.insert(n, k);
        r.markers.slot_add(w, r.stubs, k, n);
    }
    // the force's lists: appended where the dead boss is (he stays in it)
    if let Some(pol) = police {
        let field = if fbi {
            Some("type14")
        } else {
            crate::patrol::DETECTIVE_LISTS.iter().copied().find(|f| w.obj(pol).child_list(f).contains(&d))
        };
        if let Some(f) = field {
            move_child(w, n, pol, f);
        }
    }
    w.reindex();
    w.sync_tile(n);
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tick::goals::Goal;

    fn goal(kind: u8, target: u32, f18: u32) -> Goal {
        let mut g = Goal::new(kind);
        g.set_u32(8, target);
        g.set_u32(0x18, f18);
        g
    }

    /// The man who takes a dead detective's or F.B.I. leader's place takes his place on the arrest marker too
    /// (0x7450F0, 0x582820), so the arrested hood is still held.
    #[test]
    fn a_successor_takes_over_the_arrest_marker() {
        use crate::tick::arrest_marker::Marker;
        use crate::tick::TickState;
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let mut tested = 0;
        for class in [crate::world::Class::T12, crate::world::Class::T14] {
            let boss = (0..w.objects.len() as u32).map(ObjId).find(|&o| w.obj(o).class == class && w.obj(o).child_list("members").iter().any(|&m| life(&w, m) == Some(0)));
            let Some(boss) = boss else { continue };
            let mut state = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
            let data = people::TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
            r.markers.list.push(Marker { people: vec![boss], ..Marker::default() });
            r.markers.at_68.insert(boss, 0);
            die(&mut w, &mut r, boss);
            let people = r.markers.list[0].people.clone();
            assert_eq!(people.len(), 1, "{class:?}");
            assert_ne!(people[0], boss);
            assert_eq!(w.obj(people[0]).class, class);
            assert_eq!(r.markers.at_68.get(&people[0]), Some(&0));
            assert_eq!(r.markers.at_68.get(&boss), None);
            tested += 1;
        }
        assert!(tested > 0, "a boss with a squad");
    }

    /// The boss notice of 0x51B400 / 0x429990: shoot goal at the order's target, tail goal in sight.
    #[test]
    fn boss_notice_cases() {
        let t = ObjId(6);
        let h = people::handle(t);
        assert_eq!(boss_notice(true, Some(&goal(3, h, 0)), Some(t), true), Some((t, false)));
        assert_eq!(boss_notice(true, Some(&goal(3, h, 0)), Some(ObjId(7)), true), None);
        assert_eq!(boss_notice(true, Some(&goal(3, 0, 0)), None, true), None);
        assert_eq!(boss_notice(true, Some(&goal(6, h, 0x40)), None, true), Some((t, true)));
        assert_eq!(boss_notice(true, Some(&goal(6, h, 0x40)), None, false), Some((t, false)));
        assert_eq!(boss_notice(true, Some(&goal(6, h, 0x3F)), None, true), None);
        assert_eq!(boss_notice(true, Some(&goal(2, h, 0x40)), Some(t), true), None);
        assert_eq!(boss_notice(false, Some(&goal(3, h, 0)), Some(t), true), None);
    }

    /// 18 EmuCases runs of 0x51B400 (policeman) and 0x429990 (agent) on a fabricated officer / order / goal / boss
    /// (boss slot `+0x5C` = 0x5A40C0, `Person_die` thunk 0x408864 stubbed; spec in docs/systems/officer_die.md):
    /// (name, life, kind, goal target set, order target = goal target, flags +0x18, boss) →
    /// (police: boss told, flags after; agent: boss told, flags after; `Person_die` reached).
    #[test]
    fn base_die_golden() {
        #[rustfmt::skip]
        let cases: [(&str, u8, u8, bool, bool, u32, bool, bool, u32, bool, u32, bool); 9] = [
            ("shoot_at_target", 0, 3, true, true, 0, true,      true, 0, true, 0, true),
            ("shoot_other", 0, 3, true, false, 0, true,         false, 0, false, 0, true),
            ("shoot_null", 0, 3, false, true, 0, true,          false, 0, false, 0, true),
            ("tail_seen", 0, 6, true, false, 0x41, true,        true, 0x01, true, 0x41, true),
            ("tail_unseen", 0, 6, true, false, 0x3F, true,      false, 0x3F, false, 0x3F, true),
            ("tail_noboss", 0, 6, true, false, 0x41, false,     false, 0x41, false, 0x41, true),
            ("dying", 1, 3, true, true, 0, true,                false, 0, false, 0, false),
            ("burning", 4, 6, true, false, 0x40, true,          true, 0, true, 0x40, true),
            ("walk", 0, 2, true, true, 0x40, true,              false, 0x40, false, 0x40, true),
        ];
        let t = ObjId(0x30);
        for (name, life, kind, gt, ot, fl, boss, p_told, p_fl, a_told, a_fl, dies) in cases {
            let g = goal(kind, if gt { people::handle(t) } else { 0 }, fl);
            // the shoot_null case: order target 0 = goal target 0 (no target: no message)
            let otarget = if ot && gt { Some(t) } else if ot { None } else { Some(ObjId(0x31)) };
            for (policeman, told, after) in [(true, p_told, p_fl), (false, a_told, a_fl)] {
                let plan = base_die_plan(life, policeman, true, Some(&g), otarget, boss);
                assert_eq!(plan.is_some(), dies, "{name} {policeman}");
                let n = plan.flatten();
                assert_eq!(n.is_some(), told, "{name} {policeman}");
                let got = if n.is_some_and(|x| x.1) { fl & !0x40 } else { fl };
                assert_eq!(got, after, "{name} {policeman}");
                if let Some((who, _)) = n {
                    assert_eq!(who, t);
                }
            }
        }
    }
}

#[cfg(test)]
mod park_tests {
    use super::*;

    /// A truck parks like a car, with its own template (model 3).
    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn trucks_are_road_vehicles_too() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let w = World::from_save(save, tables);
        let truck = w.objects.iter().find(|o| matches!(o.data, ObjData::Truck(_))).expect("a truck");
        assert_eq!(road_vehicle(&truck.data).map(|v| v.1), Some(3));
        let car = w.objects.iter().find(|o| matches!(o.data, ObjData::Car(_))).expect("a car");
        assert!(road_vehicle(&car.data).is_some());
    }
}
