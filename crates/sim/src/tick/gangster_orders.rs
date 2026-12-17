// SPDX-License-Identifier: GPL-3.0-or-later
//! Giving a gangster / lieutenant (0x1C / 0x1F) a new order in the middle of the tick (the fight decisions,
//! `tick::gang_fight`): `Gangster_take_order` 0x4C8A70, `Gangster_queue_current` 0x4C8940 and the squad copy
//! `Gangster_copy_order_to_squad` 0x4D7B90 (vtable `+0xC8` of both classes; `+0x80` is `Hood_start_goal`
//! 0x6F65C0 for both, checked with VtSlot).

use super::goals::{Goal, GoalQueue};
use super::hood_goals;
use super::people::{self, order_flags, set_order_flags, Person, PeopleRun};
use crate::patrol::officer;
use crate::world::{ObjId, World};
use formats::save::objects::person::{Route, RouteHead};

/// The phase bits 10–14 of the order flag word.
const PHASE: u16 = 0x7C00;

/// What 0x4C8940 does with the current order's phase before it is queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueReset {
    /// Phase cleared (type 1 also sets bit 0).
    Reset,
    /// Phase kept.
    Keep,
    /// Type 0x14 in phase 6: phase kept, and the order's target (with an order) stops 12000 ticks.
    KeepStopTarget,
}

/// The phase rule of `Gangster_queue_current` 0x4C8940 by order type and flag word: types 0, 2–9, 0xC–0x13,
/// 0x15, 0x17, 0x18, 0x1A–0x1F reset; 1 resets and sets bit 0; 0x14 resets below phase 6 (phase 6: the target
/// stops); 0x19 resets in phase ≤ 1, or ≤ 3 with flag bit 2; anything else (0xA, 0xB, 0x16, ≥ 0x20) is kept.
pub fn queue_reset(order_type: u8, flags: u16) -> (QueueReset, u16) {
    let phase = (flags & PHASE) >> 10;
    let r = match order_type {
        0 | 2..=9 | 0xC..=0x13 | 0x15 | 0x17 | 0x18 | 0x1A..=0x1F => QueueReset::Reset,
        1 => return (QueueReset::Reset, (flags | 1) & !PHASE),
        0x14 if phase < 6 => QueueReset::Reset,
        0x14 if phase == 6 => QueueReset::KeepStopTarget,
        0x19 if phase <= if flags & 4 != 0 { 3 } else { 1 } => QueueReset::Reset,
        _ => QueueReset::Keep,
    };
    (r, if r == QueueReset::Reset { flags & !PHASE } else { flags })
}

/// `Gangster_queue_current` 0x4C8940: the current order goes to the front of the queue `+0x88` (goals deleted,
/// `OrderQueue_push_front` 0x568F20), phase per [`queue_reset`] — but only when it has flag bit 5 (a reported
/// order). Without bit 5 the original returns and leaves `+0x54` alone; `Gangster_take_order` then overwrites
/// it (the old order object and its goals leak). Here such an order is simply dropped.
pub fn queue_current(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = p.order.as_mut() else { return };
    let f = order_flags(o);
    if f & 0x20 == 0 {
        return;
    }
    let (how, nf) = queue_reset(o.f_10, f);
    set_order_flags(o, nf);
    if how == QueueReset::KeepStopTarget {
        if let Some(t) = officer::link_obj(w, p.id, "route.+0x1C") {
            stop_target(w, r, t);
        }
    }
    push_front(p, w);
}

/// Type 0x14 in phase 6: the target, when it has an order, loses its goals (0x5631B0), gets a stop goal
/// (0x565C30(0, 12000)) and starts it (its slot `+0x80`).
fn stop_target(w: &mut World, r: &mut PeopleRun, t: ObjId) {
    let Some(mut q) = r.load(w, t) else { return };
    if q.order.is_none() {
        return;
    }
    q.goals.clear();
    officer::push_stop(&mut q, 0, 12000);
    match w.obj(t).class.type_id() {
        Some(0x1A..=0x1F) => hood_goals::start_goal(&mut q, w, r),
        Some(0x11..=0x14) => officer::start_goal(&mut q, w, r),
        _ => r.stubs.hit("0x4C8940: slot +0x80 of a stopped target that is not a hood / officer"),
    }
    r.store(w, &q);
}

/// `OrderQueue_push_front` 0x568F20 on the hood base's queue `+0x88` (links `routes_88.*`).
fn push_front(p: &mut Person, w: &mut World) {
    let Some(head) = p.order.take() else { return };
    super::goal_pool::free_list(p.id, &p.goals);
    p.goals.clear();
    let o = w.obj_mut(p.id);
    let Some(hb) = people::hood_base_mut(&mut o.data) else { return };
    hb.routes.insert(0, Route { head, steps: Vec::new() });
    for l in o.links.iter_mut().filter(|l| l.field == "routes_88.step" || l.field == "routes_88.+0x1C") {
        l.at[0] += 1;
    }
    for l in o.links.iter_mut().filter(|l| l.field == "route.+0x1C") {
        l.field = "routes_88.+0x1C";
        l.at = [0, 0, 0];
    }
    o.links.retain(|l| l.field != "route.step");
}

/// A new order for `p` (given as its head, goals and target `+0x1C`).
pub struct NewOrder {
    pub head: RouteHead,
    pub goals: GoalQueue,
    pub target: Option<ObjId>,
}

// 0x4C8AB5 calls the vehicle named by the goal before removing it from the queue.
fn keep_vehicle_goal(goals: &mut GoalQueue, park: impl FnOnce(ObjId)) -> Option<Goal> {
    let head = goals.front().filter(|g| g.kind() == 10)?;
    if let Some(car) = people::obj_of(head.u32(8)) {
        park(car);
    }
    goals.pop_front()
}

/// `Gangster_take_order` 0x4C8A70: a vehicle goal (kind 10) at the head of the current goals is kept (first park its
/// car via slot `+0x40`); the current order is queued ([`queue_current`]); a new order object (next order
/// id) gets a copy of `new` (`Order_copy_goals` 0x568CF0 → `Order_copy` 0x567220, which copies the ids as well); the kept vehicle goal gets my position
/// (`+0x10` / `+0x14`), moved onto the pavement (0x606450 no → on the network 0x609060: `Pos_pavement_sub`
/// 0x607E80, else `Pos_spiral_to_street` 0x608B00) and goes back at the head; then [`copy_order_to_squad`]
/// (slot `+0xC8`) and `Hood_start_goal` (slot `+0x80`). Always returns 1 (not modelled).
pub fn take_order(p: &mut Person, w: &mut World, r: &mut PeopleRun, new: NewOrder) {
    let car_goal = if p.order.is_some() {
        keep_vehicle_goal(&mut p.goals, |car| {
            if car.index() < w.objects.len() {
                super::officer_die::park_car(w, r, car);
            }
        })
    } else {
        None
    };
    queue_current(p, w, r);
    // Order_ctor draws an order id, `Order_copy` 0x567220 then copies the head with its ids `+4` / `+6` (run 24
    // piece S, emulator golden run24_streetsquad: the leader's and the squad's orders carry the template's id)
    let _ = people::new_order(r.next_order_id);
    // the new order object: +0x50 = 0 (Order_copy_goals leaves it), also when it takes over an id planned before
    r.markers.set_planned(p.id, &new.head, false);
    p.order = Some(new.head);
    // run 51 g: `Order_copy_goals` copies the given goals into the new order object (one `Goal_ctor` per goal, a
    // tail goal before its own list), each taking the block freed last (tick::goal_pool)
    super::goal_pool::alloc_list(p.id, &new.goals);
    p.goals = new.goals;
    officer::set_link(w, p.id, "route.+0x1C", new.target);
    if let Some(mut g) = car_goal {
        let mut at = p.body.pos;
        let map = r.d.map;
        if !map.on_pavement(at) {
            if crate::path::on_network(map, at.x, at.y) {
                crate::path::pavement_sub(map, &mut w.rng, &mut at);
            } else {
                crate::path::spiral_to_street(map, &mut w.rng, &mut at);
            }
        }
        g.set_pos(0x10, at);
        p.goals.push_front(g);
    }
    copy_order_to_squad(p, w, r);
    hood_goals::start_goal(p, w, r);
}

/// `Gangster_copy_order_to_squad` 0x4D7B90 (slot `+0xC8`): with an order, every living hood of `+0x114` gets a
/// copy of it with its goals (a new order object if he has none: one order id; the ids are copied too), re-planned from his position
/// (`GoalList_rebase` 0x565F00, [`super::goal_rebase`]), then his slot `+0x80` (`Hood_start_goal`).
pub fn copy_order_to_squad(p: &Person, w: &mut World, r: &mut PeopleRun) {
    let Some(head) = p.order.clone() else { return };
    let target = officer::link_obj(w, p.id, "route.+0x1C");
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        if mp.body.life != 0 {
            continue;
        }
        if mp.order.is_none() {
            mp.order = Some(people::new_order(r.next_order_id));
        }
        // Order_copy 0x567220 copies the ids too; +0x50 of his order object stays (Markers::order_copied)
        let old = mp.order.as_ref().map_or(0, |o| o.f_04);
        r.markers.order_copied(m, old, head.f_04);
        mp.order = Some(head.clone());
        // Order_copy_goals 0x568CF0: his old goals are deleted, then copies of the leader's are made
        super::goal_pool::free_list(m, &mp.goals);
        super::goal_pool::alloc_list(m, &p.goals);
        mp.goals = p.goals.iter().map(crate::tick::goals::Goal::order_copy).collect(); // Goal_copy 0x5617B0 per goal
        officer::set_link(w, m, "route.+0x1C", target);
        let from = mp.body.pos;
        super::goal_rebase::rebase(&mut mp.goals, from, r.d.map, &mut w.rng); // GoalList_rebase 0x565F00
        hood_goals::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_leading_vehicle_goal_parks_its_car() {
        let car = ObjId(7);
        let mut goal = Goal::new(10);
        goal.set_u32(8, people::handle(car));
        let mut goals = GoalQueue::from([Goal::new(6), goal.clone(), Goal::new(10)]);
        let mut parked = Vec::new();

        assert!(keep_vehicle_goal(&mut goals, |id| parked.push(id)).is_none());
        assert_eq!(goals.len(), 3);
        goals.pop_front();
        assert_eq!(keep_vehicle_goal(&mut goals, |id| parked.push(id)), Some(goal));
        assert_eq!(goals.len(), 1);
        // A missing handle must never select the first vehicle.
        assert!(keep_vehicle_goal(&mut goals, |id| parked.push(id)).is_some());
        assert_eq!(parked, [car]);
    }

    #[test]
    fn queue_reset_rules() {
        assert_eq!(queue_reset(0, 0x0C20), (QueueReset::Reset, 0x0020));
        assert_eq!(queue_reset(1, 0x0C20), (QueueReset::Reset, 0x0021));
        assert_eq!(queue_reset(0xA, 0x0C20), (QueueReset::Keep, 0x0C20));
        assert_eq!(queue_reset(0x14, 0x1420), (QueueReset::Reset, 0x0020));
        assert_eq!(queue_reset(0x14, 0x1820), (QueueReset::KeepStopTarget, 0x1820));
        assert_eq!(queue_reset(0x14, 0x1C20), (QueueReset::Keep, 0x1C20));
        assert_eq!(queue_reset(0x19, 0x0420), (QueueReset::Reset, 0x0020));
        assert_eq!(queue_reset(0x19, 0x0820), (QueueReset::Keep, 0x0820));
        assert_eq!(queue_reset(0x19, 0x0C24), (QueueReset::Reset, 0x0024));
        assert_eq!(queue_reset(0x19, 0x1024), (QueueReset::Keep, 0x1024));
    }
}

/// `Gangster_flee_group` 0x4CB790(scary): unless he already has a flight order (type 0 with flag bit 8), he takes
/// a stack order (`Order_ctor`: one order id used) of type 0, flags 0x110, target place (0, 0) (sub-tile bytes
/// as the constructor left them), no goals ([`take_order`]); then, when not in a car (slot `+0xA4`
/// `Person_in_car`), he and every hood of `+0x114` flee from `scary` (slot `+0xF8`, `Person_flee_from`).
pub fn flee_group(p: &mut Person, w: &mut World, r: &mut PeopleRun, scary: ObjId) {
    let mut head = people::new_order(r.next_order_id);
    if p.order.as_ref().is_some_and(|o| o.f_10 == 0 && order_flags(o) & 0x100 != 0) {
        return;
    }
    let f = order_flags(&head) | 0x110;
    set_order_flags(&mut head, f);
    head.f_10 = 0;
    head.pos_14.x = 0;
    head.pos_14.y = 0;
    take_order(p, w, r, NewOrder { head, goals: GoalQueue::new(), target: None });
    if super::messages::busy_in_car(p) {
        return;
    }
    super::messages::flee_from(p, w, r, scary);
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        super::messages::flee_from(&mut mp, w, r, scary);
        r.store(w, &mp);
    }
}

/// The `+0x84 & 0x1F` of the lawyer (gang `+0x48C`) of `id`'s gang; `None` without a gang or a lawyer.
pub fn lawyer_gang(w: &World, id: ObjId) -> Option<u8> {
    let g = crate::actions::gang_of(w, id)?;
    // run 35 B: the lawyer is the gang object's child "t1b" (the world builder takes the saved copy out of the
    // gang's data, so `d.t1b` was always empty and every gang counted as one without a lawyer; busy week sds.02
    // tick 1854: a torch thrower saw a bought detective)
    let l = w.obj(g).child_list("t1b").first().copied()?;
    w.obj(l).data.hood_base().map(|h| (h.flags & 0x1F) as u8)
}

fn entity_pos(w: &World, id: ObjId) -> Option<crate::behaviour::Pos> {
    let e = w.obj(id).data.entity()?;
    Some(crate::behaviour::Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

/// `Gangster_fight_officers` 0x4CA5E0(officer) on the world: line of sight from me to him
/// (`Pos_line_of_sight` 0x609200, flag 0), armed (slot `+0x148`), the counts `Gang_strength_near(my gang)` and
/// `Officers_near(my position)` (`tick::fight_counts`), then [`super::gang_fight::officers_choice`]: a chase
/// order (heap `Order_ctor`: one order id; type 0x1A, flag 2, his position, target him) through
/// [`take_order`], or [`flee_group`].
pub fn fight_officers(p: &mut Person, w: &mut World, r: &mut PeopleRun, officer: ObjId) {
    use super::fight_counts::{gang_strength_near, officers_near, WorldCounts};
    use super::gang_fight::{officers_choice, Outcome};
    let Some(his) = entity_pos(w, officer) else { return };
    let sees = {
        let ctx = r.ctx(w);
        super::goals::line_of_sight(&ctx, p.body.pos, his, false)
    };
    let armed = sees && super::messages::armed(w, p.id);
    let (mut mine, mut officers) = (0, 0);
    if armed {
        let lawyer = lawyer_gang(w, p.id);
        let gang = (p.body.f_84 & 0x1F) as u8;
        let mut c = WorldCounts { w, r, at: p.body.pos };
        let at = c.tile();
        mine = gang_strength_near(&mut c, at, gang);
        officers = officers_near(&mut c, at, lawyer);
    }
    let chasing = p.order.as_ref().is_some_and(|o| o.f_10 == 0x1A);
    match officers_choice(sees, armed, mine, officers, chasing) {
        Outcome::Chase => {
            let mut head = people::new_order(r.next_order_id);
            head.f_10 = 0x1A;
            let f = order_flags(&head) | 2;
            set_order_flags(&mut head, f);
            head.pos_14 = formats::save::objects::Pos { x: his.x, y: his.y, f_4: his.sx as u8, f_5: his.sy as u8 };
            take_order(p, w, r, NewOrder { head, goals: GoalQueue::new(), target: Some(officer) });
        }
        Outcome::Flee => flee_group(p, w, r, officer),
        _ => {}
    }
}

/// A heap order for a fight action (`Order_ctor`: one order id): `typ`, target him, with `chase` also flag 2 and
/// his position.
pub(super) fn fight_order(r: &mut PeopleRun, typ: u8, his: Option<crate::behaviour::Pos>) -> RouteHead {
    let mut head = people::new_order(r.next_order_id);
    head.f_10 = typ;
    if let Some(his) = his {
        let f = order_flags(&head) | 2;
        set_order_flags(&mut head, f);
        head.pos_14 = formats::save::objects::Pos { x: his.x, y: his.y, f_4: his.sx as u8, f_5: his.sy as u8 };
    }
    head
}

/// `Gangster_fight_gang` 0x4CA710(other, table_type, code) on the world ([`super::gang_fight::gang_choice`] and
/// [`super::gang_fight::action`]): my state from my order / head goal, his head goal kind, his slot `+0xB4`,
/// `Other_officers_near` 0x4C6A10 at my position; the odds from my order, my attitude to his gang (0x5A4400),
/// my intelligence, `Gang_strength_near` of both gangs at my position (as bytes), his hood count `+0x120` (the
/// length of his `+0x114` list), my gang's stance byte towards his gang. Slot `+0x14C` (`Gangster_attack`
/// 0x4C8520, 1006 bytes) and the player's log 0x480700 are stubs.
pub fn fight_gang(p: &mut Person, w: &mut World, r: &mut PeopleRun, other: ObjId, table_type: u8, code: u8) {
    use super::fight_counts::{ent, gang_strength_near, other_officers_near, WorldCounts};
    use super::gang_fight::{action, gang_choice, my_state, odds_base, Choice, Odds, Outcome};
    let Some(hp) = r.load(w, other) else { return };
    let his_pos = hp.body.pos;
    let my_gang = (p.body.f_84 & 0x1F) as u8;
    let his_gang = (hp.body.f_84 & 0x1F) as u8;
    let his_shooting = officer::shooting_at(w, other);
    let head = p.goals.front().map(|g| (g.kind(), people::obj_of(g.u32(8)) == Some(other)));
    let me = my_state(p.order.as_ref().map(|o| o.f_10), head);
    let his_head = hp.order.as_ref().and(hp.goals.front()).map(|g| g.kind());
    let lawyer = lawyer_gang(w, p.id);
    let my_order = p.order.as_ref().map(|o| (order_flags(o), officer::link_obj(w, p.id, "route.+0x1C").map(|t| ent(w, t))));
    let others = {
        let mut c = WorldCounts { w, r, at: p.body.pos };
        let at = c.tile();
        other_officers_near(&mut c, at, lawyer, my_order)
    };
    let Some(choice) = gang_choice(my_gang, his_gang, his_shooting, others, me, his_head, table_type) else { return };
    let a = match choice {
        Choice::FightNearest => {
            let enemy = hood_goals::find_enemy(p, w, r, None);
            super::attack::gangster_attack(p, w, r, enemy);
            return;
        }
        Choice::Act(a) => a,
    };
    if a == super::gang_fight::Action::Answer && my_gang != 0xF && his_shooting != 0xF && his_shooting != -1 {
        crate::message_log::fight(w, p.id, p.body.f_84, his_pos);
    }
    let attitude = crate::police_week::actor_attitude_in(w, p.id, his_gang) as u8;
    let intelligence = w.obj(p.id).data.hood_base().map_or(0, |b| b.intelligence);
    let base = odds_base(p.order.as_ref().map(|o| (o.f_10, order_flags(o) & 2 != 0)), attitude, intelligence);
    let (mine, his) = {
        let mut c = WorldCounts { w, r, at: p.body.pos };
        let at = c.tile();
        (gang_strength_near(&mut c, at, my_gang) as u8, gang_strength_near(&mut c, at, his_gang) as u8)
    };
    let his_hoods = w.obj(other).child_list("hoods").len() as u8;
    // my gang's byte `+0x4BB + his gang` (0x4CAD34): for a gangless him (0xF) the stance weight towards gang 3
    // (run 48 a; before, 0). A gangless me (no `+0x74`) would be a null read in the original: 0 here.
    let war = crate::actions::gang_of(w, p.id)
        .and_then(|g| match &w.obj(g).data {
            crate::world::ObjData::Gang(d) => Some(super::squad_enter::gang_byte_4bb(d, his_gang)),
            _ => None,
        })
        .unwrap_or(0);
    let armed = super::messages::armed(w, p.id);
    let odds = Odds { base, mine, his, his_hoods, war, armed };
    match action(a, odds, code) {
        Outcome::Fight => super::attack::gangster_attack(p, w, r, Some(other)),
        Outcome::Flee => flee_group(p, w, r, other),
        Outcome::Chase => {
            let head = fight_order(r, 0x1A, Some(his_pos));
            take_order(p, w, r, NewOrder { head, goals: GoalQueue::new(), target: Some(other) });
        }
        Outcome::Raid => {
            let head = fight_order(r, 0x1D, None);
            take_order(p, w, r, NewOrder { head, goals: GoalQueue::new(), target: Some(other) });
        }
        Outcome::Nothing => {}
    }
}
