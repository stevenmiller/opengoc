// SPDX-License-Identifier: GPL-3.0-or-later
//! Slot `+0xEC` `Gangster_leave_car` 0x4E2400 and `Person_leave_car_goal` 0x5E0780 (disassembly read in run 10,
//! `DisasmRange` 5e0780 / 4e2400; the decompiler hides the list `this` arguments).
//!
//! `Person_leave_car_goal` 0x5E0780 on the gangster (`this` = ECX):
//! - no order `+0x54` or no head goal: 0;
//! - head kind 6 (tail): the first kind-10 (vehicle) goal of its sub list `+0xC`; none, or its phase `+0xC` is 1
//!   (still walking to the door / boarding): 0. Else `GoalList_pop_head` on the SUB list (unlinks the sub head,
//!   which is the car goal only when it is first) and `GoalList_push` of the car goal at the head of his own list;
//! - head kind 10, phase != 1: kept where it is;
//! - any other head: 0.
//! - Then the car `+8` (when set) gets its vtable `+0x40` = `Vehicle_park` 0x615730, answer 1.
//!
//! `Gangster_leave_car` 0x4E2400: answer 0 → nothing more. Answer 1 → every member of the squad `+0x114` (cursor
//! `+0x11C` / `+0x130`, list order, dead ones too, no NULL check of the head goal): head kind 6 with a kind-10 goal
//! in its sub list → `GoalList_pop_head` of the sub list, then phase 1: the car goal deleted (vt `+0`(1)); else
//! pushed at the head of the member's own list. No `Vehicle_park` for the members. Returns the answer.
//!
//! Original bug (BUGS.md GQ6, run 49 a5 emulator `tests/run49_a5/leave_car_sub.txt`): when the car goal is not the
//! first of a member's sub list (he is still walking to the door: the walk goals of `Gangster_drive` stand in front
//! of it), `GoalList_pop_head` unlinks the first walk goal (leaked, not freed) and the car goal stays linked as the
//! sub list's next goal: phase 1 → deleted into the goal pool (0x79D598; its `+0x20` now chains the free blocks, the
//! next new goal anywhere takes it) while still in the list; else pushed on his own list too (its `+0x20` = his tail
//! goal, so the sub list runs into his own list). Reached when the leader leaves the car (e.g. `Tail_walk_to` within
//! 10 tiles) while a hood walks to the door. Here the first goal and the car goal are both taken out (counted stub):
//! the same live goals as the original until the hood's walk reaches the dangling block, which the port cannot
//! model. GQ6 optionally removes only the vehicle goal. Run 49 a4 lead: the leader's own case
//! needs a car goal past phase 1 behind other goals, which no writer makes (`Gangster_drive` puts the walks in front
//! of a phase-1 car goal, the phase only moves on with the car goal at the head, later pushes in front clear the sub
//! list first or need a walk head); the member loop does not test the phase first, so a hood still walking to the
//! door (phase 1, walks in front) when his gangster leaves the car hits it: likely reachable, emulator case needed.
use std::collections::VecDeque;

use super::goals::Goal;
use super::people::{self, Person, PeopleRun};
use crate::world::World;

static FIX_GQ6: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gq6(enabled: bool) {
    FIX_GQ6.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// The part of 0x5E0780 on the goal list: `Some(car handle)` (0 = none) when the answer is 1.
pub fn leave_goal(goals: &mut VecDeque<Goal>, quirk: &mut bool) -> Option<u32> {
    let h = goals.front_mut()?;
    match h.kind() {
        6 => {
            let i = h.sub.iter().position(|g| g.kind() == 10)?;
            if h.sub[i].b[0xC] == 1 {
                return None;
            }
            let car = take(&mut h.sub, i, quirk);
            let handle = car.u32(8);
            goals.push_front(car);
            Some(handle)
        }
        10 if h.b[0xC] != 1 => Some(h.u32(8)),
        _ => None,
    }
}

/// A squad member's part of 0x4E2400 on his goal list.
pub fn member_leave(goals: &mut VecDeque<Goal>, quirk: &mut bool) {
    let Some(h) = goals.front_mut() else { return };
    if h.kind() != 6 {
        return;
    }
    let Some(i) = h.sub.iter().position(|g| g.kind() == 10) else { return };
    let phase1 = h.sub[i].b[0xC] == 1;
    let car = take(&mut h.sub, i, quirk);
    if !phase1 {
        goals.push_front(car);
    }
}

/// `GoalList_pop_head` of the sub list where the original means goal `i`.
fn take(sub: &mut VecDeque<Goal>, i: usize, quirk: &mut bool) -> Goal {
    take_with(sub, i, quirk, FIX_GQ6.load(std::sync::atomic::Ordering::Relaxed))
}

fn take_with(sub: &mut VecDeque<Goal>, i: usize, quirk: &mut bool, preserve_walk: bool) -> Goal {
    if preserve_walk {
        return sub.remove(i).expect("car goal");
    }
    if i > 0 {
        *quirk = true;
        sub.pop_front();
        return sub.remove(i - 1).expect("car goal");
    }
    sub.pop_front().expect("car goal")
}

/// `Gangster_leave_car` 0x4E2400 on `p` (the person being ticked). Returns the answer of 0x5E0780.
pub fn leave_car(p: &mut Person, w: &mut World, r: &mut PeopleRun) -> bool {
    if p.order.is_none() {
        return false;
    }
    let mut quirk = false;
    let Some(car) = leave_goal(&mut p.goals, &mut quirk) else { return false };
    if let Some(c) = people::obj_of(car) {
        super::officer_die::park_car(w, r, c);
    }
    // detective slot +0xEC 0x74ADC0 / FBI leader 0x587770: their squad (+0x98 / +0x94); 0x74ADC0 is the loop of
    // 0x4E2400 on +0x98 (cursor +0xA0, flag +0xB4), line for line (decompile compared, run 49 a5); 0x587770 is the
    // same loop on +0x94 (cursor +0x9C, flag +0xB0, next +0xA0): kind-6 head, sub-list search for kind 10, phase 1
    // deleted else pushed (decompile compared, run 49 a6)
    let list = if matches!(p.body.class, 0x12 | 0x14) { "members" } else { "hoods" };
    for m in w.obj(p.id).child_list(list).to_vec() {
        if m == p.id {
            continue; // his own head is the car goal now: nothing for him in the loop
        }
        let Some(mut mp) = r.load(w, m) else { continue };
        if mp.goals.is_empty() {
            // the original reads the kind byte of a NULL head goal (address 5; no order: `GoalList_head` on address
            // 0x54) without a test: an access violation in the game (the emulator reads 0 there and goes on, run 49
            // a5 `tests/run49_a5/leave_car_empty.txt`). Run 50 a: decided by that emulator case: the kind read as 0
            // is not 6, so the member is left alone, the same as this skip; only the real game's crash differs. Not
            // reached in the saves (every member gets an order and goals from `Gangster_drive`; 489-save scan, run 49
            // a5: the 84 members of riding leaders all have goals, 3 members of leaders on foot have no order)
            r.stubs.hit("Gangster_leave_car: squad member without a goal (original reads a NULL goal)");
            continue;
        }
        member_leave(&mut mp.goals, &mut quirk);
        r.store(w, &mp);
    }
    if quirk {
        r.stubs.hit("Gangster_leave_car: car goal not first in a tail sub list (original corrupts the list)");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car_goal(phase: u8, h: u32) -> Goal {
        let mut g = Goal::new(10);
        g.b[0xC] = phase;
        g.set_u32(8, h);
        g
    }

    fn tail(sub: Vec<Goal>) -> Goal {
        let mut t = Goal::new(6);
        t.sub = sub.into();
        t
    }

    #[test]
    fn head_car_goal_kept_and_answered() {
        let mut q = false;
        let mut l: VecDeque<Goal> = vec![car_goal(2, 7)].into();
        assert_eq!(leave_goal(&mut l, &mut q), Some(7));
        assert_eq!(l.len(), 1);
        let mut l: VecDeque<Goal> = vec![car_goal(1, 7)].into();
        assert_eq!(leave_goal(&mut l, &mut q), None);
        let mut l: VecDeque<Goal> = vec![Goal::new(2)].into();
        assert_eq!(leave_goal(&mut l, &mut q), None);
        assert!(!q);
    }

    #[test]
    fn tail_sub_car_goal_moves_to_head() {
        let mut q = false;
        let mut l: VecDeque<Goal> = vec![tail(vec![car_goal(3, 9), Goal::new(2)])].into();
        assert_eq!(leave_goal(&mut l, &mut q), Some(9));
        assert_eq!(l.iter().map(Goal::kind).collect::<Vec<_>>(), vec![10, 6]);
        assert_eq!(l[1].sub.len(), 1);
        let mut l: VecDeque<Goal> = vec![tail(vec![car_goal(1, 9)])].into();
        assert_eq!(leave_goal(&mut l, &mut q), None);
        assert_eq!(l[0].sub.len(), 1);
        assert!(!q);
    }

    #[test]
    fn member_phase1_deleted_else_moved() {
        let mut q = false;
        let mut l: VecDeque<Goal> = vec![tail(vec![car_goal(1, 9)])].into();
        member_leave(&mut l, &mut q);
        assert_eq!(l.len(), 1);
        assert!(l[0].sub.is_empty());
        let mut l: VecDeque<Goal> = vec![tail(vec![car_goal(2, 9)])].into();
        member_leave(&mut l, &mut q);
        assert_eq!(l.iter().map(Goal::kind).collect::<Vec<_>>(), vec![10, 6]);
        // a head car goal of a member is left alone
        let mut l: VecDeque<Goal> = vec![car_goal(2, 9)].into();
        member_leave(&mut l, &mut q);
        assert_eq!(l.len(), 1);
        assert!(!q);
    }

    /// Run 49 a5 emulator (`tests/run49_a5/leave_car_sub.txt`): a member still walking to the door. The original
    /// leaves the second walk goal at the sub head, then the deleted (phase 1) car goal still linked; the port keeps
    /// the live part. Phase 3: the car goal on his own list, the walk goal gone.
    #[test]
    fn member_quirk_keeps_the_live_goals() {
        let mut q = false;
        let mut l: VecDeque<Goal> = vec![tail(vec![Goal::new(2), Goal::new(2), car_goal(1, 9)])].into();
        member_leave(&mut l, &mut q);
        assert!(q);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].sub.iter().map(Goal::kind).collect::<Vec<_>>(), vec![2]);
        let mut l: VecDeque<Goal> = vec![tail(vec![Goal::new(2), car_goal(3, 9)])].into();
        member_leave(&mut l, &mut q);
        assert_eq!(l.iter().map(Goal::kind).collect::<Vec<_>>(), vec![10, 6]);
        assert!(l[1].sub.is_empty());
    }

    #[test]
    fn gq6_preserves_walks_around_the_removed_vehicle() {
        for phase in [1, 3] {
            for i in 0..=2 {
                for fixed in [false, true] {
                    let mut sub = VecDeque::from([Goal::new(2), Goal::new(2)]);
                    sub[0].set_u32(8, 11);
                    sub[1].set_u32(8, 12);
                    sub.insert(i, car_goal(phase, 9));
                    let mut quirk = false;
                    let car = take_with(&mut sub, i, &mut quirk, fixed);
                    assert_eq!((car.kind(), car.u32(8), car.b[0xC]), (10, 9, phase));
                    assert_eq!(quirk, !fixed && i > 0);
                    let walks = sub.iter().map(|g| g.u32(8)).collect::<Vec<_>>();
                    assert_eq!(walks, if quirk { vec![12] } else { vec![11, 12] });
                }
            }
        }
    }

    #[test]
    fn quirk_car_goal_not_first() {
        let mut q = false;
        let mut l: VecDeque<Goal> = vec![tail(vec![Goal::new(2), car_goal(2, 9), Goal::new(2)])].into();
        assert_eq!(leave_goal(&mut l, &mut q), Some(9));
        assert!(q);
        assert_eq!(l[1].sub.len(), 1);
    }
}
