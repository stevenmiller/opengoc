// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gangster_attack` 0x4C8520 (virtual `+0x14C` of the gangsters 0x1C / 0x1F) and the hood version 0x6F7360
//! (virtual `+0x14C` of the hoods 0x1D), plus the gangster's turf answer (message 0xC, 0x4C9A60 case 0xC).
//!
//! `Gangster_attack(target)`: returns for an arrested gangster (`+0x84` bit 7) or without a target. The target's
//! group is taken like `Hood_find_enemy` 0x6F76B0 does: 0x11 / 0x13 -> the boss `+0x88`, 0x12 / 0x14 -> himself,
//! 0x1C -> himself, 0x1D -> his gangster `+0xBC`, 0x1F -> himself when he is his own lieutenant `+0xC0`, else
//! `+0xBC`; the leader and the members of the leader's list (`+0x98` / `+0x94` / `+0x114`) that pass **my** slot
//! `+0x44` (`Gangster_can_see`) are collected, at most 10 (the stack buffer); without a leader the target alone,
//! unchecked. Then I attack the first one with 0x6F7360, and my hoods (`+0x114`) in list order are given the
//! targets round robin starting with the second one (index 1 when more than one was found, else 0).
//!
//! 0x6F7360(target): nothing for an arrested / killed person (`+0x84` bit 7, `+0x24 & 0x38000000`), one that is
//! already shooting (slot `+0xB4` not -1), without a target or without a gun (weapon `+0xC4` not 1, 2, 3, 9, 10).
//! With an order and a head goal of kind 3 (shoot) or 10 (vehicle) nothing either. Otherwise (a missing order is
//! created) a **shoot goal** (kind 3, `+8` target, phase `+0xC`/`+0xD` 0, `+0xE..+0x13` copied from `+0xA..+0xF`
//! of the first walk goal if any) goes to the head of the list and the slot `+0x80` (`Hood_start_goal`) runs.
//!
//! Turf answer (code 0xC): my order type in {0xC, 0x12, 0x13, 0x15, 0x19..0x1C}, the sender a 0x1C / 0x1F of
//! another gang: `Gangster_turf_odds` 0x4C72E0 at his position. False and armed -> a chase order (type 0x1A, flag
//! 2, his position, target him) through `Gangster_take_order`; true -> `Gangster_next_order`, then an order of
//! type 0 (flag 0x10) to the flight destination `Flee_destination` 0x5D6EF0 from my position away from him.

use super::fight_counts::{turf_odds, WorldCounts};
use super::gangster_orders::{take_order, NewOrder};
use super::goals::{self, Goal, GoalQueue};
use super::people::{self, handle, order_flags, set_order_flags, PeopleRun, Person};
use crate::patrol::officer;
use crate::world::{ObjId, World};

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

/// The leader of the target's group and the name of his member list (the original's switch on the type byte).
fn leader_of(w: &World, t: ObjId) -> Option<(ObjId, &'static str)> {
    let link = |f: &str| officer::link_obj(w, t, f);
    match class_of(w, t) {
        0x11 | 0x13 => link("+0x88").map(|l| (l, "members")),
        0x12 | 0x14 => Some((t, "members")),
        0x1C => Some((t, "hoods")),
        0x1D => link("+0xBC").map(|l| (l, "hoods")),
        0x1F => {
            if link("+0xC0") == Some(t) {
                Some((t, "hoods"))
            } else {
                link("+0xBC").map(|l| (l, "hoods"))
            }
        }
        _ => None,
    }
}

/// Which of the candidates (leader first, then the members) `Gangster_attack` keeps: those that pass the slot
/// `+0x44` test, at most 10 (the stack buffer `local_28[10]`).
pub fn select_targets(passes: &[bool]) -> Vec<usize> {
    passes.iter().enumerate().filter(|(_, &p)| p).map(|(i, _)| i).take(10).collect()
}

/// The targets of `Gangster_attack` (at most 10, `local_28[]` of the original).
pub fn targets(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> Vec<ObjId> {
    targets_and_cursor(p, w, r, t).0
}

/// [`targets`] and, for a group with a leader, where the walk left the leader's shared squad cursor (gangster /
/// lieutenant list `+0x114`: cursor `+0x11C` / `+0x130`; run 53 c: detective list `+0x98`: `+0xA0` / `+0xB4`, FBI
/// leader list `+0x94`: `+0x9C` / `+0xB0`, the same walk in 0x4C8520's other two branches; see
/// [`people::squad_cursor_to_end`]): `None` = at the end, `Some(m)` = on member `m` when the 10th target was kept
/// before the end of the list (the walk stops there; 0x4C8520 loop at 0x4C8600: keep, step the cursor, stop when
/// the buffer is full). Emulator golden run 53 b (tests/run53b_goldens.rs `gangster_attack_golden`: 5..14 members,
/// the stop on a member and at the end).
fn targets_and_cursor(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> (Vec<ObjId>, Option<(ObjId, Option<ObjId>)>) {
    let Some((lead, list)) = leader_of(w, t) else { return (vec![t], None) };
    let members = w.obj(lead).child_list(list).to_vec();
    let mut kept = Vec::new();
    if super::hood_goals::can_see(p, w, r, lead) {
        kept.push(lead);
    }
    let mut cursor = None;
    for (i, &q) in members.iter().enumerate() {
        // the test has no side effects
        if super::hood_goals::can_see(p, w, r, q) {
            kept.push(q);
        }
        if kept.len() >= 10 {
            cursor = members.get(i + 1).copied();
            break;
        }
    }
    (kept, Some((lead, cursor)))
}

/// `Gangster_attack` 0x4C8520 (`p` = the gangster). Both walks use a squad list's shared cursor: the target
/// group's leader's (above) and then mine over my hoods (`+0x11C` = `+0x114`, to the end). Run 52 b: hum2 week 9
/// tick 3874, hood 0x18D1 of lieutenant 0x1463 shoots at lieutenant 0x1754, whose answer (`Gangster_attack` on
/// 0x18D1's group) runs 0x1463's cursor to the end: the emulator ticks neither 0x182C nor 0x1501 after 0x18D1.
pub fn gangster_attack(p: &mut Person, w: &mut World, r: &mut PeopleRun, target: Option<ObjId>) {
    let Some(t) = target else { return };
    if p.body.f_84 & 0x80 != 0 {
        return;
    }
    let (list, cursor) = targets_and_cursor(p, w, r, t);
    match cursor {
        Some((lead, None)) => people::squad_cursor_to_end(lead),
        Some((lead, Some(m))) => people::squad_cursor_at(lead, m),
        None => {}
    }
    let Some(&first) = list.first() else { return };
    hood_attack(p, w, r, Some(first));
    let hoods = w.obj(p.id).child_list("hoods").to_vec();
    // the walk sets the cursor to the head and the started flag `+0x130` = 1 even for an empty squad (run 54 b,
    // emulator: tests/run54b_goldens.rs lt_3, a lieutenant member without hoods)
    people::squad_cursor_to_end(p.id);
    for (m, i) in hoods.iter().zip(distribute(list.len(), hoods.len())) {
        let Some(mut mp) = r.load(w, *m) else { continue };
        // each member's own slot `+0x14C`: `Hood_attack` 0x6F7360 for a hood 0x1D, but `Gangster_attack` 0x4C8520
        // again for a gangster / lieutenant (vtables 0x77EF60 / 0x77E848; run 53 c, VtDump): a second lieutenant in
        // the list (docs/BUGS.md GQ7) attacks the target's whole group with his own squad
        if matches!(class_of(w, *m), 0x1C | 0x1F) && *m != p.id {
            gangster_attack(&mut mp, w, r, Some(list[i]));
        } else {
            hood_attack(&mut mp, w, r, Some(list[i]));
        }
        r.store(w, &mp);
    }
}

/// What 0x6F7360 looks at before it builds the shoot goal.
#[derive(Clone, Copy, Debug)]
pub struct AttackGate {
    /// `+0x84` bit 7.
    pub arrested: bool,
    /// `+0x24 & 0x38000000 != 0`.
    pub dead: bool,
    /// Slot `+0xB4` is not -1.
    pub shooting: bool,
    pub has_target: bool,
    /// Weapon byte `+0xC4`.
    pub weapon: u8,
    /// The head goal's kind when there is an order and a head goal.
    pub head_kind: Option<u8>,
}

/// The tests of 0x6F7360: true when a shoot goal is pushed.
pub fn attack_gate(g: AttackGate) -> bool {
    !(g.arrested
        || g.dead
        || g.shooting
        || !g.has_target
        || !super::messages::is_gun(g.weapon)
        || matches!(g.head_kind, Some(3 | 10)))
}

/// The shoot goal 0x6F7360 builds: `+8` the target handle, phase `+0xC` / `+0xD` 0, `+0xE..+0x13` copied from
/// `+0xA..+0xF` of the first walk goal (when there is one).
pub fn shoot_goal(target: u32, first_walk: Option<[u8; 6]>) -> Goal {
    let mut g = Goal::new(3);
    g.set_u32(8, target);
    g.b[0xC] = 0;
    g.b[0xD] = 0;
    if let Some(src) = first_walk {
        g.b[0xE..0x14].copy_from_slice(&src);
    }
    g
}

pub(super) fn push_shoot_goal(owner: ObjId, goals: &mut GoalQueue, target: u32, walk: Option<[u8; 6]>) {
    super::goal_pool::alloc_head(owner);
    goals.push_front(shoot_goal(target, walk));
}

/// The target index each attacker gets in `Gangster_attack`: the gangster himself the first one, then his hoods
/// from index 1 (0 when there is only one target), wrapping round.
pub fn distribute(targets: usize, hoods: usize) -> Vec<usize> {
    let mut i = usize::from(targets > 1);
    let mut v = Vec::new();
    for _ in 0..hoods {
        v.push(i);
        i += 1;
        if i >= targets {
            i = 0;
        }
    }
    v
}

/// Hood slot `+0x14C` 0x6F7360(target).
pub fn hood_attack(p: &mut Person, w: &mut World, r: &mut PeopleRun, target: Option<ObjId>) {
    let Some(t) = target else { return };
    let gate = AttackGate {
        arrested: p.body.f_84 & 0x80 != 0,
        dead: w.obj(p.id).data.life_state() != Some(0),
        shooting: officer::shooting_at(w, p.id) != -1,
        has_target: true,
        weapon: super::hood_goals::hood(&w.obj(p.id).data).map_or(0, |h| h.weapon),
        head_kind: if p.order.is_some() { p.goals.front().map(|g| g.kind()) } else { None },
    };
    if !attack_gate(gate) {
        return;
    }
    if p.order.is_none() {
        p.order = Some(people::new_order(r.next_order_id));
    }
    let walk = p.goals.iter().find(|g| g.kind() == 2).map(|g| g.b[0xA..0x10].try_into().expect("6 bytes"));
    push_shoot_goal(p.id, &mut p.goals, handle(t), walk);
    super::hood_goals::start_goal(p, w, r);
}

/// Order types that answer a turf message (0x4C9A60 case 0xC).
fn answers_turf(typ: u8) -> bool {
    matches!(typ, 0xC | 0x12 | 0x13 | 0x15 | 0x19 | 0x1A | 0x1B | 0x1C)
}

/// What the turf answer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turf {
    Nothing,
    /// A chase order (type 0x1A, flag 2, his position, target him).
    Chase,
    /// `Gangster_next_order`, then an order of type 0 (flag 0x10) to a flight destination.
    Retreat,
}

/// The decision of message 0xC: `typ` my order type, `class` the sender's, `odds` = `Gangster_turf_odds`.
pub fn turf_decision(typ: u8, class: u8, gangs_differ: bool, odds: bool, armed: bool) -> Turf {
    if !answers_turf(typ) || !matches!(class, 0x1C | 0x1F) || !gangs_differ {
        Turf::Nothing
    } else if odds {
        Turf::Retreat
    } else if armed {
        Turf::Chase
    } else {
        Turf::Nothing
    }
}

/// Message 0xC (a gangster / lieutenant `from` of another gang is on my turf).
pub fn turf_answer(p: &mut Person, w: &mut World, r: &mut PeopleRun, from: ObjId) {
    let Some(typ) = p.order.as_ref().map(|o| o.f_10) else { return };
    let his_flags = w.obj(from).data.hood_base().map_or(0, |h| h.flags);
    let class = class_of(w, from);
    let differs = (his_flags ^ p.body.f_84) & 0x1F != 0;
    if turf_decision(typ, class, differs, true, true) == Turf::Nothing {
        return;
    }
    let Some(e) = w.obj(from).data.entity() else { return };
    let his = crate::behaviour::Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 };
    let my_gang = crate::actions::gang_of(w, p.id);
    let my_hoods = w.obj(p.id).child_list("hoods").len() as i32; // +0x120 = the count of list +0x114 (game-list header head / tail / cursor / count +0xC)
    let odds = {
        let mut c = WorldCounts { w, r, at: his };
        let at = c.tile();
        turf_odds(&mut c, at, my_gang, my_hoods)
    };
    let armed = !odds && super::messages::armed(w, p.id);
    match turf_decision(typ, class, differs, odds, armed) {
        Turf::Nothing => return,
        Turf::Chase => {
            let head = super::gangster_orders::fight_order(r, 0x1A, Some(his));
            take_order(p, w, r, NewOrder { head, goals: GoalQueue::new(), target: Some(from) });
            return;
        }
        Turf::Retreat => {}
    }
    super::order_steps::next_order(p, w, r);
    let mut head = people::new_order(r.next_order_id);
    head.f_10 = 0;
    let (sx, sy) = (
        super::messages::sign(goals::sub_dx(his, p.body.pos)),
        super::messages::sign(goals::sub_dy(his, p.body.pos)),
    );
    let dest = {
        let mut ctx = r.ctx(w);
        goals::flee_destination(p.body.pos, i32::from(sx), i32::from(sy), &mut ctx)
    };
    head.pos_14 = formats::save::objects::Pos { x: dest.x, y: dest.y, f_4: dest.sx as u8, f_5: dest.sy as u8 };
    let f = order_flags(&head) | 0x10;
    set_order_flags(&mut head, f);
    take_order(p, w, r, NewOrder { head, goals: GoalQueue::new(), target: None });
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    #[test]
    fn shoot_prepended_before_clear_keeps_the_watched_stop_position() {
        let me = ObjId(1);
        let mut goals = GoalQueue::from([Goal::new(1)]);
        let before = super::super::goal_pool::watch(me);
        push_shoot_goal(me, &mut goals, 2, None);
        super::super::goal_pool::free_list(me, &goals);
        goals.clear();
        push_shoot_goal(me, &mut goals, 2, None);
        assert!(super::super::goal_pool::finish(before), "the old stop, not the prepended shot, is freed last");
    }

    #[test]
    fn shoot_allocations_account_for_other_actors_before_head_reuse() {
        let (watched, other) = (ObjId(1), ObjId(2));
        let before = super::super::goal_pool::watch(watched);
        super::super::goal_pool::free_list(watched, &[Goal::new(1)]);
        super::super::goal_pool::free_list(other, &[Goal::new(1)]);
        let mut other_goals = GoalQueue::new();
        push_shoot_goal(other, &mut other_goals, 3, None);
        let mut watched_goals = GoalQueue::new();
        push_shoot_goal(watched, &mut watched_goals, 3, None);
        assert!(super::super::goal_pool::finish(before), "the first shot consumes the other block, the second reuses the watched head");
    }
}
