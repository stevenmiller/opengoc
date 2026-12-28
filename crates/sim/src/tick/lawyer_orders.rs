// SPDX-License-Identifier: GPL-3.0-or-later
//! The lawyer's (type 0x1B) orders: `Hood1B_tick` 0x75E0E0 (the order part), `Lawyer_next_order` 0x75EEA0,
//! `Lawyer_go` 0x75EC00, `Lawyer_drive` 0x75ED20 and the orders that finish at once (go straight 0x761CC0, run for
//! office, back to crime, drop out). Read from the decompiler and the disassembly (docs/systems/lawyer_orders.md):
//! - orders are queued in the hood base's list `+0x88` like the accountant's; a finished order is appended to
//!   **`+0x110`** (`Type1B::routes`, `routes_110` links; 0x75EEE8 `LEA ECX,[ESI+0x110]`), goals deleted;
//! - the lawyer's car is `+0xEC` ([`World::staff_vehicle`]).
//!
//! Run 22 F: bribe officials 0x75F940 ([`bribe_officials`]), employ police 0x75FFF0 ([`employ_police`], with the
//! policeman search on the walk 0x7607C0 / 0x760690, `Detective_bribe` 0x74A090 and the bribe list 0x75D3B0), the
//! election object (game `+0x2554`, chunk 23: [`crate::election_week::load`] / `store`) for run for office / drop
//! out, and the last-week report entries 0xF / 0x10 / 0x11 / 0x12 (0x439470 / 0x439560 / 0x439650 / 0x439740).
//!
//! Successful attorney-case bribes reveal the event's witnesses and jurors for the first gang slot represented among
//! its perpetrators (0x7250F0 / 0x5DDCD0 / 0x5A4870). The squealer case (0x7615F0), saved bribed flag (0x5A3B50),
//! target spread 0x60B040(25), and the speech's CRT draws are wired.

use super::goals::{self, Goal};
use super::people::{self, order_flags, set_order_flags, Person, PeopleRun};
use crate::behaviour::Pos;
use crate::patrol::car_doors;
use crate::world::{ObjData, ObjId, Ref, World};
use formats::save::objects::person::Route;

const PHASE: u16 = 0x7C00;

fn phase(f: u16) -> u16 {
    (f & PHASE) >> 10
}

/// The phase-0 → phase-1 write of 0x75E0E0: `flags & 0xFFFF87FF | 0x400` (bit 10 kept, bits 11–14 cleared).
fn to_phase1(f: u16) -> u16 {
    f & 0x87FF | 0x400
}

fn ctx<'c>(r: &'c mut PeopleRun, w: &'c mut World) -> people::WorldCtx<'c, 'c> {
    let speed = w.game.city.g_16d8.max(1);
    people::WorldCtx { w, d: r.d, stubs: r.stubs, speed, unsaved: r.unsaved, own: None, markers: &mut *r.markers, next_order_id: &mut *r.next_order_id }
}

fn start(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let has = p.order.is_some();
    let mut c = ctx(r, w);
    goals::start_goal(&mut p.body, &mut p.goals, has, &mut c);
}

fn car_of(w: &World, id: ObjId) -> Option<ObjId> {
    w.staff_vehicle(id)
}

fn gang_of(w: &World, id: ObjId) -> Option<ObjId> {
    w.obj(id).link("+0x74").and_then(Ref::obj)
}

fn gang_mut(w: &mut World, g: ObjId) -> Option<&mut formats::save::objects::person::Gang> {
    match &mut w.obj_mut(g).data {
        ObjData::Gang(d) => Some(d),
        _ => None,
    }
}

fn entity_pos(w: &World, id: ObjId) -> Option<Pos> {
    w.obj(id).data.entity().map(|e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

/// `Lawyer_next_order` 0x75EEA0: the finished plan order (bits 5 + 1, `+0x84 & 0x1F` ≠ 0xF,
/// `Order_far_enough`) is reported (0x481860 "I've completed the … order."); the current order (goals deleted) is
/// appended to `+0x110`; the queue `+0x88` is popped (0x5691A0; a plan order with bit 1 is announced, 0x481670
/// "I'm about to start the … order."); slot
/// `+0x80` (start the head goal).
pub fn next_order(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if let Some(o) = p.order.take() {
        let f = order_flags(&o);
        if f & 0x20 != 0 && p.body.f_84 & 0x1F != 0xF && f & 2 != 0 {
            let tk = w
                .obj(p.id)
                .links
                .iter()
                .find(|l| l.field == "route.+0x1C")
                .and_then(|l| l.target.obj())
                .and_then(|t| Person::load(w, t))
                .map(|q| q.body.class);
            if super::accountant_orders::far_enough(o.f_10, f, tk) {
                crate::message_log::order_report(w, crate::message_log::KIND_ORDER_DONE, p.id, p.body.f_84, p.body.pos, o.f_10);
            }
        }
        let obj = w.obj_mut(p.id);
        if let ObjData::T1B(a) = &mut obj.data {
            let k = a.routes.len() as u32;
            a.routes.push(Route { head: o, steps: Vec::new() });
            for l in obj.links.iter_mut().filter(|l| l.field == "route.+0x1C") {
                l.field = "routes_110.+0x1C";
                l.at = [k, 0, 0];
            }
        }
        obj.links.retain(|l| l.field != "route.+0x1C" && l.field != "route.step");
    }
    p.goals.clear();
    // With no current order the original has no current target either: a target link left behind by an order the
    // port ended elsewhere must not shadow the popped order's own target (seed 393 week 25: a queued bribe of a
    // detective went to the police chief of an old order). As `order_steps::drop_order_pop_queue`.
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
    start(p, w, r);
}

/// `Lawyer_go` 0x75EC00: with a car (`+0xEC`) the test of `Detective_go` ([`crate::patrol::point::drives`]: the
/// order's place more than 0x708 sub-units from the car on an axis — unless it is a building within 0x708 of
/// himself — or across the river) sends him to drive ([`drive`]); otherwise the order is planned as a path
/// (`Order_plan` 0x568870 with the type set to 0 for the call, `+0x50` = 0) and slot `+0x80` starts it.
fn go(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = &p.order else { return };
    let to = Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
    let car = car_of(w, p.id);
    if let Some(c) = car {
        if crate::patrol::point::drives(r.d.map, p.body.pos, entity_pos(w, c), to) {
            drive(p, w, r, c, to);
            return;
        }
    }
    let f = order_flags(o);
    // +0x50 = 0 before the call (no goal clearing), then 1 (Markers::order_planned)
    r.markers.set_planned(p.id, o, true);
    let from = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
    start(p, w, r);
}

/// `Lawyer_drive` 0x75ED20: a vehicle goal (kind 10; car `+8`, destination `+0x10` = the order's place, door part
/// `+0x16` picked for his own position, `Vehicle_pick_door` 0x615410) pushed in front, the walk to that door
/// (`Vehicle_door_pos` 0x615140, `Path_plan` run 0 look 0) in front of it, the goal before the vehicle goal gets
/// bit 0 of `+4`; slot `+0x80`. Unlike the detective / gangster drives (`tick::goals::drive_list`) the list is
/// always his own and is not cleared: no tail-goal rule (disassembly 0x75ED20..0x75EE59, run 32 E). The bit-0 scan
/// starts at the second goal (0x75EDF3..0x75EE3E), so with no walk a later, older vehicle goal is the one found.
pub(super) fn drive(p: &mut Person, w: &mut World, r: &mut PeopleRun, car: ObjId, to: Pos) {
    let part = car_doors::pick_door(w, r.d.vehicle_anims, car, p.body.pos);
    let mut g = Goal::new(10);
    g.set_u32(8, people::handle(car));
    g.set_pos(0x10, to);
    g.b[0x16] = part;
    p.goals.push_front(g);
    let door = car_doors::door_pos(w, r.d.vehicle_anims, car, part).unwrap_or(p.body.pos);
    let from = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, door, 0, 0);
    if let Some(i) = p.goals.iter().skip(1).position(|g| g.kind() == 10) {
        p.goals[i].b[4] |= 1;
    }
    start(p, w, r);
}

/// The goto / lie low / return step (types 0, 13, 16): done → [`next_order`]; phase 0 → phase 1 and [`go`]
/// (return with `+0x84` bit 23: 0x60B040(25) on the order place +0x14 first, [`super::order_steps::target_spread`]); phase 1 (arrived) → done.
fn go_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, spread: bool) {
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    match phase(f) {
        0 => {
            set_order_flags(o, to_phase1(f));
            if spread && p.body.f_84 & 0x80_0000 != 0 {
                super::order_steps::target_spread(p, w, r);
            }
            go(p, w, r);
        }
        1 => set_order_flags(o, f | 1),
        _ => {}
    }
}

fn set_done(p: &mut Person) {
    if let Some(o) = p.order.as_mut() {
        let f = order_flags(o);
        set_order_flags(o, f | 1);
    }
}

/// Go straight (order 0x27, 0x761CC0): the order is done; the gang's `+0x4E8` (weeks gone straight) 0 → 1 and
/// then every AI gang's stance towards this gang (`+0x4BB + g`) = 3 (the four gang slots game `+0x1FC..+0x208`,
/// `GangIsAi`); report entry kind 0x10 (0x439560, [`report_entry`]); [`next_order`].
fn go_straight(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    set_done(p);
    let gi = usize::from(p.body.f_84 as u8 & 0x1F);
    if let Some(g) = gang_of(w, p.id) {
        let first = gang_mut(w, g).is_some_and(|d| {
            let z = d.lawyer_weeks == 0;
            if z {
                d.lawyer_weeks = 1;
            }
            z
        });
        if first && gi < w.gang_bytes() {
            for k in 0..w.gang_count() {
                if crate::week::gang_is_ai(w, k) {
                    let id = w.gangs[k].boss;
                    if let ObjData::Gang(d) = &mut w.obj_mut(id).data {
                        d.stance[gi] = 3;
                    }
                }
            }
        }
    }
    report_entry(w, 0x10, p.body.f_84);
    next_order(p, w, r);
}

/// `LastWeekReport_add` 0x439470 / 0x439560 / 0x439650 / 0x439740 (kinds 0xF / 0x10 / 0x11 / 0x12): a report entry
/// (`+0` = 0) with a one-byte buffer holding the gang index `+0x84 & 0x1F`, appended to the game's report (`+0x428`
/// count + 1).
fn report_entry(w: &mut World, kind: u32, f_84: u32) {
    use formats::save::report::{Entry, EntryData};
    w.game.report.entries.push(Entry { kind, v0: 0, data: EntryData::Byte { b: (f_84 & 0x1F) as u8 } });
}

/// The election object (game `+0x2554`) as an [`crate::election::Election`] with gang indices (the gang slots hold
/// gang objects; 0x4BC040 compares their index byte `+0xF8`, i.e. the gang), plus the loaded race to write back.
fn election_of(w: &World) -> (crate::election_week::Race<ObjId>, crate::election::Election) {
    let race = crate::election_week::load(w);
    let mut e = crate::election::Election { week: race.week, hold: race.hold, count: race.count, ..Default::default() };
    for k in 0..4 {
        e.gangs[k] = race.gangs[k].and_then(|o| w.gangs.iter().position(|s| s.boss == o)).map(|i| i as u8);
    }
    (race, e)
}

/// Writes the gang slots and the count of `e` back into the election ([`crate::election_week::store`]).
fn election_store(w: &mut World, mut race: crate::election_week::Race<ObjId>, e: &crate::election::Election) {
    for k in 0..4 {
        race.gangs[k] = e.gangs[k].and_then(|i| w.gangs.get(usize::from(i)).map(|s| s.boss));
    }
    race.count = e.count;
    crate::election_week::store(w, &race);
}

/// Run for office (0x28): done; unless the gang (`+0x74`) is a candidate already (0x4BCCC0: the four gang slots of
/// the election) it is marked running (`+0x4CB` = 1) and entered (`Election_enter` 0x4BC040,
/// [`crate::election::Election::enter`]); report entry kind 0xF (0x439470); [`next_order`].
fn run_for_office(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    set_done(p);
    if let Some(g) = gang_of(w, p.id) {
        let (race, mut e) = election_of(w);
        if !race.gangs.contains(&Some(g)) {
            if let Some(d) = gang_mut(w, g) {
                d.running_for_mayor = 1;
            }
            if let Some(gi) = w.gangs.iter().position(|s| s.boss == g) {
                e.enter(gi as u8);
                election_store(w, race, &e);
            }
        }
    }
    report_entry(w, 0xF, p.body.f_84);
    next_order(p, w, r);
}

/// Back to crime (0x2A): done (when there is an order); the gang's `+0x4E8` = 0; report entry kind 0x12
/// (0x439740); [`next_order`].
fn back_to_crime(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    set_done(p);
    if let Some(g) = gang_of(w, p.id) {
        if let Some(d) = gang_mut(w, g) {
            d.lawyer_weeks = 0;
        }
    }
    report_entry(w, 0x12, p.body.f_84);
    next_order(p, w, r);
}

/// Drop out of the running (0x2B): done; a candidate gang (0x4BCCC0) gets `+0x4CB` = 0 and `Election_withdraw`
/// 0x4BC0A0 ([`crate::election::Election::withdraw`]); report entry kind 0x11 (0x439650); [`next_order`].
fn drop_out(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    set_done(p);
    if let Some(g) = gang_of(w, p.id) {
        let (race, mut e) = election_of(w);
        if race.gangs.contains(&Some(g)) {
            if let Some(d) = gang_mut(w, g) {
                d.running_for_mayor = 0;
            }
            if let Some(gi) = w.gangs.iter().position(|s| s.boss == g) {
                e.withdraw(gi as u8);
                election_store(w, race, &e);
            }
        }
    }
    report_entry(w, 0x11, p.body.f_84);
    next_order(p, w, r);
}

// ---------------------------------------------------------------------------------------------------------------
// Officials: bytes of the actor part, prices, events
// ---------------------------------------------------------------------------------------------------------------

/// The type byte `+0x0A` of an object (the class; 0x20 / 0x21 for the mayor / the police chief).
fn type_of(w: &World, t: ObjId) -> u8 {
    w.obj(t).class.type_id().unwrap_or(0)
}

/// `+0x24 & 0x38000000` clear.
fn alive(w: &World, t: ObjId) -> bool {
    !w.is_removed(t) && w.obj(t).data.life_state() == Some(0)
}

fn gang_byte(word: crate::gang_slots::GangBytes, g: u8) -> u8 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        0
    } else {
        word[usize::from(g)]
    }
}

/// `Actor_hostility` 0x5A2AB0 (`+0x18 + g`).
fn hostility(w: &World, t: ObjId, g: u8) -> u8 {
    w.obj(t).data.actor().map_or(0, |a| gang_byte(a.hostility, g))
}

/// `Actor_fear` 0x5A42B0 (`+0x1C + g`).
fn fear(w: &World, t: ObjId, g: u8) -> u8 {
    w.obj(t).data.actor().map_or(0, |a| gang_byte(a.fear, g))
}

/// 0x5A4380: the stored attitude byte `+0x20 + g` (the squeal value).
fn squeal(w: &World, t: ObjId, g: u8) -> u8 {
    w.obj(t).data.actor().map_or(0, |a| gang_byte(a.attitude, g))
}

/// `Actor_attitude` 0x5A4400 (128 for g > 3).
fn attitude(w: &World, t: ObjId, g: u8) -> u8 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 128;
    }
    crate::election::attitude(hostility(w, t, g), fear(w, t, g))
}

/// Writes byte g (0..3) of the actor word chosen by `f`.
fn set_actor_byte(w: &mut World, t: ObjId, g: u8, v: u8, f: fn(&mut formats::save::objects::person::Actor) -> &mut crate::gang_slots::GangBytes) {
    if usize::from(g) >= w.gang_bytes() {
        return;
    }
    if let Some(a) = w.obj_mut(t).data.actor_mut() {
        f(a)[usize::from(g)] = v;
    }
}

/// `Actor_hostility_add` 0x5A2B10 (virtual `+0x6C`): `+0x18 + g` += d (a short), clamped 0..255.
fn hostility_add(w: &mut World, t: ObjId, g: u8, d: i16) {
    let v = (i32::from(hostility(w, t, g)) + i32::from(d)).clamp(0, 255) as u8;
    set_actor_byte(w, t, g, v, |a| &mut a.hostility);
}

/// `Actor_set_hostility` 0x5A2C50 (virtual `+0x68`): `+0x18 + g` = v (the low byte).
fn set_hostility(w: &mut World, t: ObjId, g: u8, v: i32) {
    set_actor_byte(w, t, g, v as u8, |a| &mut a.hostility);
}

/// `Actor_set_gang_attr2` 0x405E7F: `+0x1C + g` = v clamped 0..255.
fn set_fear(w: &mut World, t: ObjId, g: u8, v: i32) {
    set_actor_byte(w, t, g, v.clamp(0, 255) as u8, |a| &mut a.fear);
}

/// The officers' `+0x90` (bits 0..3: on gang g's payroll; `Detective_on_payroll` 0x406DF7 / 0x51B320).
fn payroll_bits(d: &mut ObjData) -> Option<&mut u8> {
    match d {
        ObjData::T11(t) => Some(&mut t.bits_90),
        ObjData::T12(t) => Some(&mut t.base.bits_90),
        _ => None,
    }
}

fn on_payroll(w: &World, t: ObjId, g: u8) -> bool {
    if g >= 4 && matches!(w.obj(t).data, ObjData::T11(_) | ObjData::T12(_)) {
        return crate::gang_bits::officer_bit(w, t, usize::from(g));
    }
    let b = match &w.obj(t).data {
        ObjData::T11(x) => x.bits_90,
        ObjData::T12(x) => x.base.bits_90,
        _ => 0,
    };
    g < 4 && b & (1 << g) != 0
}

/// The first event of `owner`'s list (`+0xF8` police, `+0x138` FBI) whose `field` (`+0x30` judge, `+0x34`
/// attorney) is `t` (`Police_event_of_judge` 0x579600, `Police_event_of_attorney` 0x5796B0, FBI 0x4F87C0 /
/// 0x4F8870).
fn event_with(w: &World, owner: Option<ObjId>, field: &str, t: ObjId) -> Option<ObjId> {
    let owner = owner?;
    w.obj(owner)
        .child_list("events")
        .iter()
        .copied()
        .find(|&e| !w.is_removed(e) && crate::court_week::linked(w, e, field).first() == Some(&t))
}

/// The event whose jury (`+0x3C`) holds actor `t` when his `+0x24` bit 15 (on a jury, saved bit byte 5) is set:
/// police list `+0xF8` first (0x579540), then the FBI's `+0x138` (0x4F86F0).
fn juror_event(w: &World, t: ObjId) -> Option<ObjId> {
    let on_jury = w.obj(t).data.actor().is_some_and(|a| a.bits_24.0.get(5).is_some_and(|&b| b & 1 != 0));
    let find = |owner: Option<ObjId>| {
        w.obj(owner?).child_list("events").iter().copied().find(|&e| !w.is_removed(e) && crate::court_week::linked(w, e, "+0x3C").contains(&t))
    };
    on_jury.then(|| find(w.lists.t21).or_else(|| find(w.lists.t22))).flatten()
}

/// The event of a witness for 0x5DD7C0: none without the `+0x64` bit 16, else the first police event holding him in
/// its witness slots, else the first FBI one.
fn witness_case_event(w: &World, t: ObjId) -> Option<ObjId> {
    if super::order_chain::flags64(w, t) & super::order_chain::WITNESS == 0 {
        return None;
    }
    super::order_chain::witness_event(w, t)
}

/// Police event first, then the FBI's.
fn event_police_fbi(w: &World, field: &str, t: ObjId) -> Option<ObjId> {
    event_with(w, w.lists.t21, field, t).or_else(|| event_with(w, w.lists.t22, field, t))
}

/// 0x7250F0: whether a person is marked as known to `gang` (actor bits `+0x24` bits 24–26, or otherwise
/// civilian bits `+0x64` bits 13–15). The stored value is one-based; the original supports gang slots 0..3 here.
fn case_gang_mark(data: &ObjData, gang: u8) -> bool {
    if gang >= 4 {
        return false;
    }
    let mark = match data {
        ObjData::Actor(a) => a.bits_24.0.get(6).copied(),
        d => d.civilian().map(|c| c.bits_64[6]),
    };
    mark == Some(gang + 1)
}

#[derive(Clone, Copy)]
enum CaseMarkerField {
    Actor,
    Civilian,
}

/// Set the one-based case gang marker via 0x5A4870 (jurors) / 0x5DDCD0 (witnesses). Other bits are left intact.
fn set_case_gang_mark(data: &mut ObjData, gang: u8, field: CaseMarkerField) {
    if gang >= 4 {
        return;
    }
    let marker = gang + 1;
    match field {
        CaseMarkerField::Actor => {
            if let Some(a) = data.actor_mut() {
                if let Some(b) = a.bits_24.0.get_mut(6) {
                    *b = marker;
                }
            }
        }
        CaseMarkerField::Civilian => {
            if let Some(c) = data.civilian_mut() {
                c.bits_64[6] = marker;
            }
        }
    }
}

/// 0x724D50 scans the perpetrator list once for each slot 0..3; the first present gang is the case attribution.
fn first_case_gang(perpetrator_gangs: &[u8]) -> Option<u8> {
    (0u8..4).find(|g| perpetrator_gangs.contains(g))
}

/// `Lawyer_bribe_officials`' accepted attorney branch (0x75F940): reveal every event witness (`+0x1C`) and juror
/// (`+0x3C`) not already marked for the briber's gang. Each receives the first case gang's one-based marker. The
/// intermediate virtual `0x725110` is an empty function in this build.
fn reveal_case_people(w: &mut World, e: ObjId, briber_gang: u8) {
    let perpetrators = crate::court_week::linked(w, e, "+0x10");
    let perpetrator_gangs: Vec<_> = perpetrators
        .iter()
        .map(|&id| w.obj(id).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8))
        .collect();
    let Some(case_gang) = first_case_gang(&perpetrator_gangs) else { return };
    for id in crate::court_week::linked(w, e, "+0x1C") {
        if !case_gang_mark(&w.obj(id).data, briber_gang) {
            set_case_gang_mark(&mut w.obj_mut(id).data, case_gang, CaseMarkerField::Civilian);
        }
    }
    for id in crate::court_week::linked(w, e, "+0x3C") {
        if !case_gang_mark(&w.obj(id).data, briber_gang) {
            set_case_gang_mark(&mut w.obj_mut(id).data, case_gang, CaseMarkerField::Actor);
        }
    }
}

fn evidence(w: &World, e: ObjId) -> i32 {
    match &w.obj(e).data {
        ObjData::CrimeEvent(x) => x.evidence as i32,
        _ => 0,
    }
}

/// The event is dropped: `+0x14 = & 0xFFFFFFE3 | 3` (state 3) and `+0x28` (weeks left) = 1 (with an
/// `EventLog.txt` line when logging is on).
fn drop_event(w: &mut World, e: ObjId) {
    if let ObjData::CrimeEvent(x) = &mut w.obj_mut(e).data {
        x.bits_14a = (x.bits_14a & 0xE3) | 3;
        x.weeks_left = 1;
    }
}

/// BUGS.md GL11 (gameplay improvement): the event a detective works on when it is a police event in the state
/// under investigation that names a hood of gang `gi`. The detective's event is the one `Order_bribe_step` 0x75F940 drops
/// on an accepted bribe (`Police_event_of_detective` 0x579770, the first event of the police list whose `+0x2C` is
/// him) and the one his price 0x74AA20 reads, so only that event counts. `None` for a detective who is dead, works
/// on no event, on one of another state, or on one with no hood of the gang. A solved event can still have an
/// assigned detective: dropping it after court entry cancels the case at the next court progression (0x485030:
/// verdict 3, case state 3 and weeks 1; event state 7), rather than continuing the trial. The investigated-only
/// restriction is deliberate; `court_week::tests::sync_rules` covers the dropped-event cancellation.
pub fn gang_case_of_detective(w: &World, det: ObjId, gi: usize) -> Option<ObjId> {
    if w.is_removed(det) || type_of(w, det) != 0x12 || !alive(w, det) {
        return None;
    }
    let e = crate::gang_ai_handlers3::event_of_detective(w, det)?;
    let investigated = matches!(&w.obj(e).data, ObjData::CrimeEvent(x) if x.bits_14a & 0x1F == crate::crime_events::state::INVESTIGATING);
    (investigated && crate::gang_ai_handlers2::event_has_gang(w, e, gi)).then_some(e)
}

/// BUGS.md GL11: every detective of the police list who works on a case of gang `gi` ([`gang_case_of_detective`]),
/// by object id, with his event. The lawyer's Bribe Officials list takes them when the switch is on.
pub fn gang_case_detectives(w: &World, gi: usize) -> Vec<(ObjId, ObjId)> {
    let Some(police) = w.lists.t21 else { return Vec::new() };
    let mut v: Vec<(ObjId, ObjId)> = w
        .obj(police)
        .child_list("type12.2")
        .iter()
        .filter_map(|&d| gang_case_of_detective(w, d, gi).map(|e| (d, e)))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The bribe price, virtual `+0x64(g)` of the official: police 0x51B290, detective 0x74AA20, judge 0x487220,
/// attorney 0x4FBF20, mayor 0x4C3250 (civilian part vtable 0x77EE00), police chief 0x579820, religious leader 0x469250,
/// reporter and his people 0x702F30. The judge / attorney
/// case price uses game byte `+0x1705 + 0x20 * crime type` = crime record `+0x0D` (records at `+0x16F8`), crime.txt
/// "sentence" (run 47 J: the emulator case prices of `run25_bribe::bribe_price_golden` hold with it and fail with
/// the suspicion column `+0x0C`).
pub fn bribe_price(w: &World, t: ObjId, g: u8) -> i32 {
    let c = &w.tables.constants;
    let att = i32::from(attitude(w, t, g));
    let gi = usize::from(g);
    let plain = |m: i32, b: i32| att * m / 0xFF + b;
    let case = |e: ObjId, m: i32, b: i32| {
        let ty = match &w.obj(e).data {
            ObjData::CrimeEvent(x) => usize::from(x.crime_type),
            _ => 0,
        };
        let s = w.tables.crimes.get(ty).map_or(0, |r| i32::from(r.sentence));
        (s * 0x11 + att + evidence(w, e)).wrapping_mul(m) / 0x2FD + b
    };
    let has = |e: &ObjId| crate::gang_ai_handlers2::event_has_gang(w, *e, gi);
    match type_of(w, t) {
        0x11 => plain(c.police_bribe_multiplier, c.police_bribe_base),
        0x12 => {
            let ev = crate::gang_ai_handlers3::event_of_detective(w, t).filter(has).map(|e| evidence(w, e));
            crate::gang_ai_handlers3::detective_price(att as u8, ev, c)
        }
        0x15 => match event_police_fbi(w, "+0x30", t).filter(has) {
            Some(e) => case(e, c.judge_case_bribe_multiplier, c.judge_case_bribe_base),
            None => plain(c.judge_bribe_multiplier, c.judge_bribe_base),
        },
        0x16 => match event_police_fbi(w, "+0x34", t).filter(has) {
            Some(e) => case(e, c.attorney_case_bribe_multiplier, c.attorney_case_bribe_base),
            None => plain(c.attorney_bribe_multiplier, c.attorney_bribe_base),
        },
        // Actor (business owner) 0x5A45B0: on a jury (`+0x24` bit 15) of an event (police, then FBI: 0x579540 /
        // 0x4F86F0) with our gang (0x724D50): the owner case price, else the owner price (run 44 J)
        0x0F => match juror_event(w, t).filter(has) {
            Some(e) => (evidence(w, e) + att).wrapping_mul(c.owner_case_bribe_multiplier) / 0x1FE + c.owner_case_bribe_base,
            None => plain(c.owner_bribe_multiplier, c.owner_bribe_base),
        },
        0x20 => plain(c.mayor_bribe_multiplier, c.mayor_bribe_base),
        // the religious leader 0x469250 (vtable 0x77E5B8), the reporter 0x702F30 (vtable 0x781748) and his people
        // (type 0x19, vtable 0x781E58: the same 0x702F30): the plain price, no case price (run 46 J, emulator cases
        // `run46_bribe_price::people_price_golden`)
        0x18 => plain(c.religious_leader_bribe_multiplier, c.religious_leader_bribe_base),
        0x19 | 0x23 => plain(c.reporter_bribe_multiplier, c.reporter_bribe_base),
        0x21 => crate::gang_ai_handlers3::chief_price(att as u8, c),
        // the civilian classes 0x5DD7C0 (residents 0x10, hoods, gangsters, lieutenants, staff, agents ...): a witness
        // (`+0x64` bit 16) of an event (police, then FBI: 0x579470 / 0x4F8620, the first one holding him; no
        // fallback to the FBI when the police event lacks our gang) with our gang (0x724D50) pays the people case
        // price (run 45 J, emulator cases `run45_human_arm::civilian_case_price_golden`)
        _ => match witness_case_event(w, t).filter(has) {
            Some(e) => (evidence(w, e) + att).wrapping_mul(c.people_case_bribe_multiplier) / 0x1FE + c.people_case_bribe_base,
            None => plain(c.people_bribe_multiplier, c.people_bribe_base),
        },
    }
}

fn is_human(w: &World, p: &Person) -> bool {
    super::order_business::is_human(w, gang_of(w, p.id))
}

/// The speech 0x6ABEA0 of the human gang's lawyer (`tick::sounds`): "Offer" and the answer `second` of `to`
/// (voice 0 without one), whose CRT `rand()` draws `second` makes.
fn speech(w: &mut World, p: &Person, to: Option<ObjId>, second: impl FnOnce(&mut World) -> u8) {
    let h = is_human(w, p);
    let g2 = to.map_or(0, |t| super::sounds::gender(w, t));
    super::sounds::human_say(w, h, p.id, p.body.pos, |w, g| [(0xD, g), (second(w), g2), super::sounds::NO]);
}

static FIX_GL5: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GL5 fix (docs/BUGS.md): the official's answer to the lawyer's bribe the right way round (refused
/// "NoBribe" / "HuhNoWay1", accepted "OkNormal1..3").
pub fn set_fix_gl5(on: bool) {
    FIX_GL5.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn fix_gl5() -> bool {
    FIX_GL5.load(std::sync::atomic::Ordering::Relaxed)
}

/// A refused bribe of a squealer (`+0x20 + g` > 200): `Hood_commit_crime_simple` 0x7615F0 creates a crime event
/// at the lawyer with the order and the official as witness; the official's `+0x24` += 5, its id goes to 0x43AED0,
/// and `+0x24` bit 20 + g is set by 0x5A4780.
fn squealer(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    super::crime_commit::tip_simple(p, w, r, t);
}

// ---------------------------------------------------------------------------------------------------------------
// Bribe officials (0x29)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_bribe_step` 0x75F940 (bribe officials, 0x29), the target the order's `+0x1C`:
/// - done → a stop goal (`GoalList_push_stop`(1, 0)) and slot `+0x80` (the order is not finished here);
/// - phase 0: a policeman, detective, judge, attorney, the mayor or the police chief (types 0x11, 0x12, 0x15,
///   0x16, 0x20, 0x21) → the order's place is his home tile (`+0x3E`, `+0x3F`; sub-tile 0x30), phase 1, [`go`];
///   any other type → done;
/// - phase 1 (arrived): no target, a dead one or the place not a building (tile kind 1..10) → done. His attitude
///   (0x5A4400) above the lawyer's `+0x80` + 0x30 → refused: speech (one CRT draw, human gang), done, his
///   hostility + 0x10, a squealer's crime event ([`squealer`]), the order-failed report (0x481290) unless gang 0xF. Else
///   accepted: phase 2, speech (one CRT draw); a detective's event (0x579770) or a judge's (police, then FBI) is
///   dropped ([`drop_event`]); an attorney's event: its witnesses and jurors should be shown to the gang (still
///   missing); with no such event (and for police, the mayor, the chief) hostility × 80 % and fear × 110 %; then
///   the price (virtual `+0x64`, [`bribe_price`]) leaves the gang's cash `+0x514` for `+0x500`, and the official is
///   marked bribed (virtual `+0x34`, saved actor bitfield byte 7);
/// - phase 2: the timer `+8` counts down by the game speed `+0x16D8`; at ≤ 0 → done.
pub fn bribe_officials(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = order_flags(p.order.as_ref().unwrap());
    if f & 1 != 0 {
        crate::patrol::officer::push_stop(p, 1, 0);
        start(p, w, r);
        return;
    }
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    match phase(f) {
        0 => {
            let ty = target.map_or(0, |t| type_of(w, t));
            if matches!(ty, 0x11 | 0x12 | 0x15 | 0x16 | 0x20 | 0x21) {
                let t = target.unwrap();
                let (hx, hy) = w.obj(t).data.actor().map_or((0, 0), |a| (i16::from(a.f_3e), i16::from(a.f_3f)));
                let o = p.order.as_mut().unwrap();
                o.pos_14 = formats::save::objects::Pos { x: hx, y: hy, f_4: 0x30, f_5: 0x30 };
                set_order_flags(o, to_phase1(f));
                go(p, w, r);
            } else {
                // no target at all: the original reads the type byte at `[+0x1C] + 10` with no null test (decompile
                // 0x75F940 phase 0, run 47 J: an access violation); the port ends the order instead
                set_done(p);
            }
        }
        1 => bribe_meet(p, w, r, target),
        2 => {
            let speed = i16::from(w.game.city.g_16d8);
            let o = p.order.as_mut().unwrap();
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(speed);
            } else {
                set_order_flags(o, f | 1);
            }
        }
        _ => {}
    }
}

/// Phase 1 of [`bribe_officials`].
fn bribe_meet(p: &mut Person, w: &mut World, r: &mut PeopleRun, target: Option<ObjId>) {
    let Some(t) = target.filter(|&t| alive(w, t)) else {
        set_done(p);
        return;
    };
    let o = p.order.as_ref().unwrap();
    let (x, y, ty) = (o.pos_14.x, o.pos_14.y, o.f_10);
    let building = r.d.map.tile(x.into(), y.into()).is_some_and(|tile| (1..=10).contains(&tile.kind));
    if !building {
        set_done(p);
        return;
    }
    let g = (p.body.f_84 & 0x1F) as u8;
    let intel = u32::from(w.obj(p.id).data.hood_base().map_or(0, |h| h.intelligence));
    if u32::from(attitude(w, t, g)) > intel + 0x30 {
        // refused, yet the answer is "OkNormal1..3" and the accepted branch below says "NoBribe" / "HuhNoWay1":
        // the two answers are swapped in 0x75F940 (decompile; the gangster's bribe 0x4D0060 has them the right way
        // round). Original bug GL5 (run 47 V), kept; `set_fix_gl5` swaps them back (one CRT draw either way).
        if fix_gl5() {
            speech(w, p, Some(t), |w| if w.crt.next() & 2 == 0 { 0x41 } else { 0x46 });
        } else {
            speech(w, p, Some(t), |w| super::sounds::roll(w, 0x31, 3));
        }
        set_done(p);
        hostility_add(w, t, g, 0x10);
        squealer(p, w, r, t);
        if g != 0xF {
            crate::message_log::order_report(w, crate::message_log::KIND_ORDER_FAILED, p.id, p.body.f_84, p.body.pos, ty);
        }
        return;
    }
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    set_order_flags(o, (f & 0x8BFF) | 0x800);
    // accepted: "NoBribe" when the draw's bit 1 is clear, else "HuhNoWay1" (as the decompile; bug GL5 above)
    if fix_gl5() {
        speech(w, p, Some(t), |w| super::sounds::roll(w, 0x31, 3));
    } else {
        speech(w, p, Some(t), |w| if w.crt.next() & 2 == 0 { 0x41 } else { 0x46 });
    }
    let soften = match type_of(w, t) {
        0x11 | 0x20 | 0x21 => true,
        0x12 => match crate::gang_ai_handlers3::event_of_detective(w, t) {
            Some(e) => {
                drop_event(w, e);
                false
            }
            None => true,
        },
        0x15 => match event_police_fbi(w, "+0x30", t) {
            Some(e) => {
                drop_event(w, e);
                false
            }
            None => true,
        },
        0x16 => match event_police_fbi(w, "+0x34", t) {
            Some(e) => {
                reveal_case_people(w, e, g);
                false
            }
            None => true,
        },
        _ => false,
    };
    if soften {
        let h = i32::from(hostility(w, t, g));
        set_hostility(w, t, g, h * 0x50 / 100);
        let fe = i32::from(fear(w, t, g));
        set_fear(w, t, g, fe * 0x6E / 100);
    }
    let price = bribe_price(w, t, g);
    if let Some(gang) = gang_of(w, p.id) {
        if let Some(d) = gang_mut(w, gang) {
            d.cash = d.cash.wrapping_sub(price as u32);
            d.f_500 = d.f_500.wrapping_add(price as u32);
        }
    }
    if let Some(a) = w.obj_mut(t).data.actor_mut() {
        super::order_business::set_bribed_flag(&mut a.bits_24.0, g);
    }
}

// ---------------------------------------------------------------------------------------------------------------
/// Fan edition (docs/fan_orders_qol.md, run 82 m): an Employ police order sharing the week with other week-long jobs
/// (`human_turn::lawyer_week` gave it the timer `+8` = the order time / their number, above 0 and below the order
/// time) counts its share down by the game speed every tick; spent, between two walks of phase 0 (not in a car, not
/// on the way to a meeting), it ends so the lawyer goes on to the next job. The original's timer of this order is
/// the whole week (or 0) and is never read: then nothing changes.
fn employ_police_share_spent(p: &mut Person, w: &World) -> bool {
    let Some(o) = p.order.as_mut() else { return false };
    let time = w.tables.crimes.get(0x26).map_or(0, |c| c.order_time);
    if o.f_10 != 0x26 || order_flags(o) & 1 != 0 || o.f_08 <= 0 || i32::from(o.f_08) >= time {
        return false;
    }
    o.f_08 = o.f_08.saturating_sub(i16::from(w.game.city.g_16d8)).max(0);
    // still above 0 keeps the test above true next tick; at 0 it ends at the first moment it may
    if o.f_08 > 0 {
        return false;
    }
    o.f_08 = 1;
    order_flags(o) & PHASE == 0 && p.goals.front().map(Goal::kind) != Some(10)
}

// Employ police (0x26)
// ---------------------------------------------------------------------------------------------------------------

/// 0x760560: a place in the order's area (bit grid `+0x28`, one bit per block): a block `rand() % blocks_w`,
/// `rand() % blocks_h` (the map's size) until its bit is set, then tiles `5·block + (rand() % 5, rand() % 5)` until
/// one is walkable (`Pos_walkable`(1), [`crate::path::walkable`]); the sub-tile position (0x30, 0x30) goes through
/// [`crate::path::pavement_sub`]. The original loops for ever without a set block or a walkable tile; here `None`
/// after `max_tries`.
pub fn pick_place(map: &crate::map::Map, rng: &mut crate::rng::GameRng, grid: &formats::save::objects::BitGrid, max_tries: u32) -> Option<Pos> {
    let mut tries = 0;
    loop {
        let bx = rng.next() % map.blocks_w;
        let by = rng.next() % map.blocks_h;
        tries += 1;
        if crate::territory::bit(grid, bx, by) {
            let (x0, y0) = ((bx * 5) as i16, (by * 5) as i16);
            loop {
                let dx = (rng.next() % 5) as i16;
                let dy = (rng.next() % 5) as i16;
                if crate::path::walkable(map, x0 + dx, y0 + dy, 1) {
                    let mut p = Pos { x: x0 + dx, y: y0 + dy, sx: 0x30, sy: 0x30 };
                    crate::path::pavement_sub(map, rng, &mut p);
                    return Some(p);
                }
                tries += 1;
                if tries >= max_tries {
                    return None;
                }
            }
        }
        if tries >= max_tries {
            return None;
        }
    }
}

/// 0x75D3B0 (`this` = the lawyer): unless `t` is on gang g's payroll already (`+0x90` bit g) a bribe entry
/// (`+0` = attitude / 2 + 0x32, `+4` = t, `+8` = 0) is appended to the lawyer's list `+0xCC`
/// ([`crate::resources::bribes`]), t's hostility drops by half (virtual `+0x6C` with −hostility / 2) and his
/// `+0x90` bit g is set (0x51B320).
fn add_bribe(w: &mut World, lawyer: ObjId, g: u8, t: ObjId) {
    if std::env::var_os("WF_TRACE_PAIRS").is_some() { eprintln!("ADD_BRIBE lawyer={} target={}", w.obj(lawyer).game_id.unwrap_or(lawyer.0), w.obj(t).game_id.unwrap_or(t.0)); }
    // run 82 z: gangs 4..7 of a game of more gangs bribe too (World::gang_bytes = 4 in a game of up to four gangs)
    if usize::from(g) >= w.gang_bytes() || on_payroll(w, t, g) {
        return;
    }
    let f_0 = u32::from(attitude(w, t, g) >> 1) + 0x32;
    let obj = w.obj_mut(lawyer);
    if let ObjData::T1B(a) = &mut obj.data {
        let k = a.pairs.len() as u32;
        a.pairs.push(formats::save::objects::person::Type1BPair { f_0, f_8: 0 });
        obj.links.push(crate::world::Link { field: "pairs.+4", at: [k, 0, 0], target: Ref::To(t) });
    }
    let h = hostility(w, t, g);
    hostility_add(w, t, g, -i16::from(h >> 1));
    if g >= 4 {
        if payroll_bits(&mut w.obj_mut(t).data).is_some() {
            crate::gang_bits::set_officer_bit(w, t, usize::from(g), true);
        }
    } else if let Some(b) = payroll_bits(&mut w.obj_mut(t).data) {
        *b |= 1 << g;
    }
}

/// `FUN_0075fff0` (employ police, 0x26); a done order goes to [`next_order`] in [`tick`]:
/// - phase 0: the order's place is a random walkable place of its area ([`pick_place`]) and [`go`] (the phase
///   stays 0: he walks from place to place, looking for policemen on the way, [`look_for_police`]);
/// - phase 1 (the meeting is over): the detective (the order's `+0x1C`) and every member of his squad (`+0x98`)
///   go on the lawyer's bribe list ([`add_bribe`]), the detective gets message 1 from the lawyer (virtual `+0x5C`:
///   the waiting squad is released), the order goes back to phase 0 (`& 0xFFFF83FF`) and the human gang's lawyer
///   speaks (one CRT draw).
pub fn employ_police(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let o = p.order.as_ref().unwrap();
    let f = order_flags(o);
    match phase(f) {
        0 => {
            let grid = o.grid_28.clone();
            match pick_place(r.d.map, &mut w.rng, &grid, 100_000) {
                Some(pt) => {
                    let o = p.order.as_mut().unwrap();
                    o.pos_14 = formats::save::objects::Pos { x: pt.x, y: pt.y, f_4: pt.sx as u8, f_5: pt.sy as u8 };
                    go(p, w, r);
                }
                None => r.stubs.hit("lawyer employ police: no place in the order's area (the original loops for ever)"),
            }
        }
        1 => {
            let g = (p.body.f_84 & 0x1F) as u8;
            let Some(det) = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C") else {
                // not reachable (code-read, run 47 V): decompile 0x75FFF0 reads `[+0x1C]` with no null test, but
                // phase 1 is only set by look_for_police together with the target; within a week people are never
                // deleted (dead ones stay), and the week-end `Civilian_week_fix_refs` 0x5DD6B0 either re-points the
                // target or drops the whole route. Kept as a quiet return.
                return;
            };
            add_bribe(w, p.id, g, det);
            for m in w.obj(det).child_list("members").to_vec() {
                if !w.is_removed(m) {
                    add_bribe(w, p.id, g, m);
                }
            }
            super::messages::send(w, r, det, Some(p.id), 1);
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, f & 0x83FF);
            // "OkNormal1..3" in the lawyer's voice (0x75FFF0)
            let h = is_human(w, p);
            super::sounds::human_say1(w, h, p.id, p.body.pos, super::sounds::Ph::Rand(0x31, 3));
        }
        _ => {}
    }
}

fn pos_of(w: &World, id: ObjId) -> Option<Pos> {
    w.obj(id).data.entity().map(|e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

/// 0x760690 (`this` = the lawyer) on tile (x, y): only a street tile (kind 0). The first person on it (tile list
/// head first) who is a policeman (0x11) or a detective (0x12), on no payroll of the lawyer's gang (`+0x90` bit g;
/// the policemen's `+0x94` bit g, set by `Police_take_bribe` 0x51B030 and not kept, is taken as clear), alive and
/// in his line of sight (`Pos_line_of_sight` 0x609200, flag 0) ends the tile: a policeman gives his detective
/// (`+0x88`, possibly none), a detective himself. Other people are skipped.
fn police_on_tile(p: &Person, w: &mut World, r: &mut PeopleRun, x: i16, y: i16) -> Option<ObjId> {
    if !r.d.map.tile(x.into(), y.into()).is_some_and(|t| t.kind == crate::map::kind::STREET) {
        return None;
    }
    let g = (p.body.f_84 & 0x1F) as u8;
    for id in w.tile_people.at(x, y).to_vec() {
        if w.is_removed(id) || id == p.id {
            continue;
        }
        let ty = type_of(w, id);
        if ty != 0x11 && ty != 0x12 {
            continue;
        }
        if on_payroll(w, id, g) || !alive(w, id) {
            continue;
        }
        let Some(at) = pos_of(w, id) else { continue };
        let seen = {
            let ctx = r.ctx(w);
            goals::line_of_sight(&ctx, p.body.pos, at, false)
        };
        if !seen {
            continue;
        }
        return if ty == 0x11 { crate::patrol::officer::boss(w, id) } else { Some(id) };
    }
    None
}

/// 0x7607C0: his own tile, then the square rings 1..9 around it (per ring: columns x − r and x + r for
/// y − r..=y + r, then rows y − r and y + r for x − r + 1..x + r − 1), the first [`police_on_tile`] found.
pub fn find_police(p: &Person, w: &mut World, r: &mut PeopleRun) -> Option<ObjId> {
    let (x, y) = (p.body.pos.x, p.body.pos.y);
    if let Some(d) = police_on_tile(p, w, r, x, y) {
        return Some(d);
    }
    for k in 1..10i16 {
        for dy in -k..=k {
            if let Some(d) = police_on_tile(p, w, r, x - k, y + dy) {
                return Some(d);
            }
            if let Some(d) = police_on_tile(p, w, r, x + k, y + dy) {
                return Some(d);
            }
        }
        for dx in -k + 1..k {
            if let Some(d) = police_on_tile(p, w, r, x + dx, y - k) {
                return Some(d);
            }
            if let Some(d) = police_on_tile(p, w, r, x + dx, y + k) {
                return Some(d);
            }
        }
    }
    None
}

/// `GoalList_push_watch` 0x565790(mode, ticks, target).
fn push_watch(p: &mut Person, mode: u8, ticks: i16, t: ObjId) {
    let mut g = Goal::new(12);
    g.b[0xA] = mode;
    g.set_i16(8, ticks);
    g.set_u32(0xC, people::handle(t));
    p.goals.push_front(g);
}

/// The walk to the next spot of `spot`, a watch of `lawyer` for 12000 ticks and the walk back (the plans of
/// `Detective_bribe` 0x74A090, run 0).
fn meet_plan(q: &mut Person, w: &mut World, r: &mut PeopleRun, spot: &mut crate::tick::arrest_marker::Spot, lawyer: ObjId) {
    let s = crate::spot::next_spot(spot, r.d.map, &mut w.rng);
    let here = q.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut q.goals, s, here, 0, 0);
    push_watch(q, 0, 12000, lawyer);
    people::plan_path(r.d.map, &mut w.rng, &mut q.goals, here, s, 0, 0);
}

/// `Detective_bribe` 0x74A090 (detective virtual `+0x104`, lawyer, spot): his hostility − fear towards the gang
/// above the lawyer's `+0x80` → hostility + 0x10, refused. Else his event (`+0xC0`) is dropped when one of its
/// perpetrators is of the gang (0x724D50, [`drop_event`]); without an order he gets a new one (`Order_ctor`); he
/// walks to the next spot, watches the lawyer for 12000 ticks and walks back ([`meet_plan`]), so does every member
/// of his squad (`+0x98`) that has an order (then their slot `+0x80`), then his slot `+0x80`; accepted.
pub fn detective_bribe(det: ObjId, lawyer: &Person, w: &mut World, r: &mut PeopleRun, spot: &mut crate::tick::arrest_marker::Spot) -> bool {
    let g = (lawyer.body.f_84 & 0x1F) as u8;
    let intel = i32::from(w.obj(lawyer.id).data.hood_base().map_or(0, |h| h.intelligence));
    if i32::from(hostility(w, det, g)) - i32::from(fear(w, det, g)) > intel {
        hostility_add(w, det, g, 0x10);
        return false;
    }
    if let Some(e) = crate::patrol::officer::link_obj(w, det, "+0xC0") {
        if crate::gang_ai_handlers2::event_has_gang(w, e, usize::from(g)) {
            drop_event(w, e);
        }
    }
    let Some(mut dp) = r.load(w, det) else { return true };
    if dp.order.is_none() {
        dp.order = Some(people::new_order(r.next_order_id));
    }
    meet_plan(&mut dp, w, r, spot, lawyer.id);
    r.store(w, &dp);
    for m in w.obj(det).child_list("members").to_vec() {
        if w.is_removed(m) {
            continue;
        }
        let Some(mut mp) = r.load(w, m) else { continue };
        if mp.order.is_none() {
            continue;
        }
        meet_plan(&mut mp, w, r, spot, lawyer.id);
        crate::patrol::officer::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
    let Some(mut dp) = r.load(w, det) else { return true };
    crate::patrol::officer::start_goal(&mut dp, w, r);
    r.store(w, &dp);
    true
}

/// The walk branch of 0x75E0E0 during employ police (walk head goal, order 0x26 in phase 0, `+0x44 & 0xF` ≠ 0):
/// [`find_police`]; a detective found → a spot iterator at him (0x60BE40: one draw for its side), moved to a free
/// street tile (`Pos_nearest_free_tile` 0x608B00) and its first spot (`Pos_spiral_spot` 0x60BAB0) as the meeting
/// place; [`detective_bribe`] (virtual `+0x104`). Accepted: the order's target = him, phase 1, goals cleared, a
/// watch of him for `rand() % 0xA0 + 0xA0` ticks, the walk (run) to the meeting place in front, slot `+0x80`,
/// speech. Refused: speech, a squealer's crime event ([`squealer`]).
pub fn look_for_police(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(det) = find_police(p, w, r) else { return };
    let Some(at) = pos_of(w, det) else { return };
    let sign = if w.rng.next() & 1 == 0 { 1 } else { -1 };
    let mut spot = crate::tick::arrest_marker::Spot { pos: at, f_8: 0, size: 0, f_10: 0, sign };
    crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut spot.pos);
    let meet = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
    if detective_bribe(det, p, w, r, &mut spot) {
        crate::patrol::officer::set_link(w, p.id, "route.+0x1C", Some(det));
        let o = p.order.as_mut().unwrap();
        let f = order_flags(o);
        set_order_flags(o, to_phase1(f));
        p.goals.clear();
        let t = (w.rng.next() % 0xA0 + 0xA0) as i16;
        push_watch(p, 0, t, det);
        let from = p.body.pos;
        people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, meet, 1, 0);
        start(p, w, r);
        // "Offer" alone (0x75E0E0)
        let h = is_human(w, p);
        super::sounds::human_say(w, h, p.id, p.body.pos, |_, g| [(0xD, g), super::sounds::NO, super::sounds::NO]);
    } else {
        // "Offer", "NoPayola" (voice 0)
        speech(w, p, None, |_| 0x42);
        squealer(p, w, r, det);
    }
}

/// The vehicle goal (kind 10) of 0x75E0E0, his own car `+0xEC`:
/// - phase 1 (getting in): the door part `+0x16` is asked for (0x615240) every tick; open (0x615360) → that door
///   closes (0x615260), he leaves the map (`Entity_unlink_from_map` 0x712810), phase 2; unless `+0x84` bit 7 he
///   joins the car's passengers (unique) and the car drives to the goal's destination (`Vehicle_go_to` 0x617010);
/// - phase 2 (riding): counter + 1, slot `+0x58` when `(old counter + 9) & 0xF == 0`; he stands at the car's place;
/// - phase 3 (getting out, set by message 6): door open → he steps out at the door (`+4` = set position, back on
///   the map), leaves the passenger list, the goal is popped and deleted, the order is planned as a walk to the
///   goal's destination (type 0 and place = destination for the call), slot `+0x80`; else the door is asked for;
/// - any other phase: the goal is popped and deleted, slot `+0x80`.
fn vehicle_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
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
            w.unlink_from_map(p.id);
            if let Some(g) = p.goals.front_mut() {
                g.b[0xC] = 2;
            }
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
            if let Some(cp) = car.and_then(|c| entity_pos(w, c)) {
                p.body.pos = cp;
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
            start(p, w, r);
        }
        _ => {
            p.goals.pop_front();
            start(p, w, r);
        }
    }
}

/// `Hood1B_tick` 0x75E0E0. Life state other than 0 / 4 → `HoodBase_tick`. No order → [`next_order`]; still none,
/// in a gang, away from his home tile (`+0x3E`, `+0x3F`) and not `+0x84` bit 7 → a return order (0x10) to his
/// home tile, slot `+0x80`. With goals: the vehicle goal → [`vehicle_goal`]; a walk (kind 2) during employ police
/// (0x26, phase 0, `counter & 0xF` ≠ 0) looks for a policeman to bribe ([`look_for_police`]), then `HoodBase_tick`;
/// any other goal → `HoodBase_tick`. Without goals the order's step by type: goto (x = −1: the order is
/// deleted), lie low, return ([`go_step`]); 0x26 [`employ_police`] (done → the next order, 0x75FFF0), 0x29
/// [`bribe_officials`]; 0x27 [`go_straight`]; 0x28 [`run_for_office`]; 0x2A
/// [`back_to_crime`]; 0x2B [`drop_out`]; 4 and every other type → [`next_order`].
pub fn tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.life != 0 && p.body.life != 4 {
        people::hoodbase_tick(p, w, r);
        return;
    }
    if p.order.is_none() {
        next_order(p, w, r);
        if p.order.is_some() || p.body.f_84 & 0x80 != 0 {
            return;
        }
        if gang_of(w, p.id).is_none() {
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
        start(p, w, r);
        return;
    }
    if employ_police_share_spent(p, w) {
        // Fan edition: his share of the week is used up: on to the next job
        p.goals.clear();
        set_done(p);
    }
    if let Some(k) = p.goals.front().map(Goal::kind) {
        match k {
            10 => vehicle_goal(p, w, r),
            2 => {
                let o = p.order.as_ref().unwrap();
                if p.body.counter & 0xF != 0 && o.f_10 == 0x26 && order_flags(o) & PHASE == 0 {
                    look_for_police(p, w, r);
                }
                people::hoodbase_tick(p, w, r);
            }
            _ => people::hoodbase_tick(p, w, r),
        }
        return;
    }
    let o = p.order.as_ref().unwrap();
    let done = order_flags(o) & 1 != 0;
    match o.f_10 {
        0 if o.pos_14.x == -1 => {
            p.order = None;
            w.obj_mut(p.id).links.retain(|l| l.field != "route.+0x1C");
        }
        0 | 13 => go_step(p, w, r, false),
        16 => go_step(p, w, r, true),
        0x26 if done => next_order(p, w, r),
        0x26 => employ_police(p, w, r),
        0x29 => bribe_officials(p, w, r),
        0x27 => go_straight(p, w, r),
        0x28 => run_for_office(p, w, r),
        0x2A => back_to_crime(p, w, r),
        0x2B => drop_out(p, w, r),
        _ => next_order(p, w, r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An attorney reveals two people on a synthetic police case. Check the same resident through
    /// both orders, including GO5 (0x4DE030), and make sure the other witness stays on the list.
    #[test]
    fn contacts_after_the_attorney_reveals_a_witness() {
        use crate::tick::order_chain::{bribe_witness, flags64, intimidate_witness, set_flags64, witness_event, WITNESS};
        use crate::world::{Class, Link};
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let police = w.lists.t21.unwrap();
        let boss = w.gangs[0].boss;
        let sender = w.obj(boss).child_list("t1f_a")[0];
        let people: Vec<_> = w.lists.residents.iter().copied()
            .filter(|&p| w.obj(p).class == Class::Civilian && witness_event(&w, p).is_none())
            .take(2).collect();
        assert_eq!(people.len(), 2);
        let (target, other) = (people[0], people[1]);
        // The event helper defaults to FBI ownership. Put this case on the police list.
        let e = crate::police_week::business_event(&mut w, police, 0x1C, 0, 0, Some(boss));
        let ObjData::CrimeEvent(event) = &mut w.obj_mut(e).data else { unreachable!() };
        event.owner = 0;
        event.evidence = 103;
        for (i, &person) in people.iter().enumerate() {
            set_flags64(&mut w, person, WITNESS | 1);
            w.obj_mut(e).links.push(Link { field: "+0x1C", at: [i as u32, 0, 0], target: Ref::To(person) });
        }
        reveal_case_people(&mut w, e, 0);
        let marked = WITNESS | (1 << 13) | 1;
        assert_eq!(flags64(&w, target), marked);
        assert_eq!(witness_event(&w, target), Some(e));

        // Original intimidation looks up the sender. A payment by an unrelated gang also does nothing.
        intimidate_witness(&mut w, sender, target, false);
        bribe_witness(&mut w, target, 1);
        assert_eq!(crate::court_week::linked(&w, e, "+0x1C"), people);
        assert_eq!(evidence(&w, e), 103);
        assert_eq!(flags64(&w, target), marked);

        for pay in [true, false] {
            let mut branch = w.clone();
            if pay {
                bribe_witness(&mut branch, target, 0);
            } else {
                intimidate_witness(&mut branch, sender, target, true);
            }
            assert_eq!(crate::court_week::linked(&branch, e, "+0x1C"), [other]);
            assert_eq!(evidence(&branch, e), 83);
            assert_eq!(flags64(&branch, target), 1);
            assert_eq!(flags64(&branch, other), marked);
            assert_eq!(witness_event(&branch, target), None);
            assert_eq!(witness_event(&branch, other), Some(e));
            bribe_witness(&mut branch, target, 0);
            assert_eq!(evidence(&branch, e), 83);
        }
    }

    #[test]
    fn getting_out_updates_the_lawyers_street_kind() {
        use crate::tick::TickState;
        use crate::world::Class;
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = ObjId(w.objects.iter().position(|o| o.class == Class::T1B).expect("lawyer") as u32);
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        let (car, door, kind) = w.objects.iter().enumerate().find_map(|(i, o)| {
            if o.class != Class::Car { return None; }
            let car = ObjId(i as u32);
            let door = car_doors::door_pos(&w, vehicle_anims, car, u8::MAX)?;
            let tile = map.tile(door.x.into(), door.y.into())?;
            (tile.kind == 0).then_some((car, door, tile.street_kind))
        }).expect("car on a street");
        w.set_staff_escort_vehicle(id, Some(car));
        let mut p = r.load(&w, id).unwrap();
        p.body.tile_kind = kind.wrapping_add(1);
        let mut goal = Goal::new(10);
        goal.b[0xC] = 3;
        goal.b[0x16] = u8::MAX;
        goal.set_pos(0x10, door);
        p.goals.push_front(goal);
        vehicle_goal(&mut p, &mut w, &mut r);
        assert_eq!(p.body.tile_kind, kind);
        assert_eq!(w.tile_people.tile_of(id), Some((door.x, door.y)));
    }

    /// `Lawyer_next_order` 0x75EEA0 with no current order: the popped order's own target becomes the current target,
    /// even when an order the port ended elsewhere left its target link behind (private issue #1, seed 393 week 25:
    /// the queued bribe of a detective had gone to the police chief of an old order).
    #[test]
    fn a_left_over_target_does_not_shadow_the_popped_orders_target() {
        use crate::tick::TickState;
        use crate::world::{Class, Link};
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = ObjId(w.objects.iter().position(|o| o.class == Class::T1B).expect("lawyer") as u32);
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
        let mut head = people::new_order(&mut serial);
        head.f_10 = 0x29;
        let o = w.obj_mut(id);
        o.links.retain(|l| !l.field.starts_with("route.") && !l.field.starts_with("routes_88."));
        if let Some(c) = people::civ_mut(&mut o.data) {
            c.base.route = None;
        }
        let hb = people::hood_base_mut(&mut o.data).expect("lawyer hood base");
        hb.routes.clear();
        hb.routes.push(Route { head, steps: Vec::new() });
        o.links.push(Link { field: "route.+0x1C", at: [0; 3], target: Ref::To(old) });
        o.links.push(Link { field: "routes_88.+0x1C", at: [0; 3], target: Ref::To(queued) });
        next_order(&mut p, &mut w, &mut r);
        let targets: Vec<Ref> = w.obj(id).links.iter().filter(|l| l.field == "route.+0x1C").map(|l| l.target).collect();
        assert_eq!(targets, vec![Ref::To(queued)], "only the popped order's target");
        assert_eq!(p.order.as_ref().map(|o| o.f_10), Some(0x29), "the queued order is current");
    }

    #[test]
    fn phase_one_write() {
        assert_eq!(to_phase1(0x0000), 0x0400);
        assert_eq!(to_phase1(0x0020), 0x0420);
        // bits 11-14 cleared, bit 10 kept
        assert_eq!(to_phase1(0x7C22), 0x0422);
    }

    #[test]
    fn attorney_case_reveal_uses_one_based_actor_and_civilian_markers() {
        let mut civilian = ObjData::Civilian(Box::new(crate::world::ctor_civilian(formats::save::header::Layout::Saved)));
        let mut actor = match &civilian {
            ObjData::Civilian(c) => c.base.base.clone(),
            _ => unreachable!(),
        };
        actor.base.kind = 0x0F;
        let mut actor = ObjData::Actor(Box::new(actor));

        set_case_gang_mark(&mut actor, 2, CaseMarkerField::Actor);
        assert!(case_gang_mark(&actor, 2));
        assert!(!case_gang_mark(&actor, 1));
        assert_eq!(match &actor { ObjData::Actor(a) => a.bits_24.0[6], _ => unreachable!() }, 3);

        set_case_gang_mark(&mut civilian, 1, CaseMarkerField::Civilian);
        assert!(case_gang_mark(&civilian, 1));
        assert!(!case_gang_mark(&civilian, 2));
        assert_eq!(match &civilian { ObjData::Civilian(c) => c.bits_64[6], _ => unreachable!() }, 2);

        // The original virtual methods only accept gang slots 0..3; invalid slots are no-ops / false.
        set_case_gang_mark(&mut actor, 4, CaseMarkerField::Actor);
        assert!(!case_gang_mark(&actor, 4));
        assert!(case_gang_mark(&actor, 2));
    }

    /// Discussion 15 (issue #98) item 1, on a saved game of the install (skipped without it): the accepted bribe of an
    /// attorney (`reveal_case_people`) marks the case's witnesses and jurors in the same step, for the event the
    /// police / FBI search finds first for that attorney, and a second bribe of the same attorney changes no mark.
    /// A case with no witnesses reveals only its jurors, as the install's saves hold them: in every save, every
    /// event in court is an F.B.I. one with 12 jurors and no witness (docs/status/discussion15-round3.md).
    #[test]
    #[ignore = "requires the game install and the Week 11.011 save"]
    fn attorney_bribe_reveals_witnesses_and_jurors_together_and_a_repeat_changes_nothing() {
        let g = formats::GameDir::locate(&[]).expect("selected game install");
        let tables = formats::tables::Tables::load(&g).expect("game tables");
        let save = formats::save::parse(&std::fs::read(g.path("Saved Games").join("Week 11.011")).expect("save")).expect("parse");
        let mut w = World::from_save(save, tables).after_game_load();
        let fbi = w.lists.t22.expect("the F.B.I.");
        let (e, da) = w
            .obj(fbi)
            .child_list("events")
            .iter()
            .copied()
            .find_map(|e| {
                let da = crate::court_week::linked(&w, e, "+0x34").first().copied()?;
                (crate::court_week::linked(&w, e, "+0x3C").len() == 12).then_some((e, da))
            })
            .expect("an F.B.I. event in court with an attorney and a jury");
        assert_eq!(event_police_fbi(&w, "+0x34", da), Some(e), "the bribe finds this event for the attorney");
        let jurors = crate::court_week::linked(&w, e, "+0x3C");
        assert!(crate::court_week::linked(&w, e, "+0x1C").is_empty(), "an F.B.I. case has no witness");
        // give the case two witnesses (civilians), as a police case that was solved would hold
        let civs: Vec<ObjId> = (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !w.is_removed(id) && w.obj(id).class == crate::world::Class::Civilian)
            .take(2)
            .collect();
        assert_eq!(civs.len(), 2);
        for (i, &c) in civs.iter().enumerate() {
            w.obj_mut(e).links.push(crate::world::Link { field: "+0x1C", at: [i as u32, 0, 0], target: Ref::To(c) });
        }
        let perp_gangs: Vec<u8> = crate::court_week::linked(&w, e, "+0x10")
            .iter()
            .map(|&id| w.obj(id).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8))
            .collect();
        let Some(gang) = first_case_gang(&perp_gangs) else { panic!("the case names no gang: {perp_gangs:?}") };
        let witness_mark = |w: &World, id: ObjId| ((crate::tick::order_chain::flags64(w, id) >> 13) & 7) as u8;
        let juror_mark = |w: &World, id: ObjId| w.obj(id).data.actor().map_or(0, |a| a.bits_24.0[6] & 7);
        let marks = |w: &World| (civs.iter().map(|&c| witness_mark(w, c)).collect::<Vec<_>>(), jurors.iter().map(|&j| juror_mark(w, j)).collect::<Vec<_>>());
        for &c in &civs {
            w.obj_mut(c).data.civilian_mut().unwrap().bits_64[6] = 0;
        }
        for &j in &jurors {
            w.obj_mut(j).data.actor_mut().unwrap().bits_24.0[6] = 0;
        }
        assert_eq!(marks(&w), (vec![0, 0], vec![0; 12]), "nothing is revealed before the bribe");
        reveal_case_people(&mut w, e, gang);
        let first = marks(&w);
        assert_eq!(first, (vec![gang + 1; 2], vec![gang + 1; 12]), "one accepted bribe reveals witnesses and jurors together");
        reveal_case_people(&mut w, e, gang);
        assert_eq!(marks(&w), first, "a second bribe of the same attorney changes no mark");
    }

    #[test]
    fn attorney_case_attribution_chooses_lowest_present_gang_slot() {
        assert_eq!(first_case_gang(&[3, 2]), Some(2));
        assert_eq!(first_case_gang(&[3, 0, 2]), Some(0));
        assert_eq!(first_case_gang(&[0xF, 7]), None);
    }
}
