// SPDX-License-Identifier: GPL-3.0-or-later
//! Which goal block a new goal gets: the goal pool of `Goal_ctor` 0x5614D0 (blocks from `FUN_00561740`, a free
//! list at 0x79D598 linked through `+0x20`; the deleting destructor 0x56BAB0 pushes the block back on top). A new
//! goal takes the block freed last. A tail goal (kind 6) frees its own list `+0xC` first (each goal in list
//! order) and then itself; `GoalList_clear` 0x5631B0 frees head first.
//!
//! The port only needs this for one pointer compare: `Hood1C_tick` 0x4C3DD0 case 6 reads the head goal before
//! slot `+0x58` and calls `Gangster_tail_tick` 0x5DE910 after it only when the head is the *same block* (run 37
//! A, emulator X probes at 0x4C3FBE / 0x4C4067 / 0x56BAB0 / 0x561740: busy week sadasd.01 tick 8686, lieutenant
//! 0x1846: `Gangster_flee_group` 0x4CB790 queues the reported tail order (its goals freed, the tail goal last),
//! then `Person_flee_from` allocates the flee goal in that block -> same pointer -> the tail tick pops it;
//! sds.02 tick 6656, gangster 0x1301: his tail order is not reported (no bit 5), so `Gangster_queue_current`
//! leaks it with its goals, the squad copy (`Order_copy_goals` 0x568CF0) frees his hood's tail goal, and his
//! flee goal gets that block -> another pointer -> no tail tick).
//!
//! So while a case-6 compare is pending a small model runs: the freed blocks as a stack of flags ("the block of
//! the watched head goal" or another one) and the allocations that take them. Only the frees / allocations on the
//! paths seen there are recorded (the order queue, the squad copy, the flight); other goal frees and allocations
//! inside slot `+0x58` are not (see "Run 51 g" below for why that is safe). Nor is the leak of
//! the count-bounded clears (run 50 a2, [`super::goal_rebase`]): a list rebased with an inserted path frees only
//! its `+4` count of goals, so on the original the blocks of its last goals never come back; [`free_list`] frees
//! them all. Every compare met in the goldens (run30_tick_draws, run34_busy_week, run35_chain) agrees.
//!
//! Run 51 a, what is observable: nothing saved (goal blocks are rebuilt by the loader); only these compares, i.e.
//! whether `HoodBase_tick` (kinds 1 / 2) or `Gangster_tail_tick` (case 6) runs in that tick. In those earlier
//! goldens the new passing head was a flee goal (kind 5, made by `Person_flee_from`, [`super::messages::flee_from`]). Between
//! the free of the watched head and that allocation the flight path is exact: `Gangster_flee_group` ->
//! `Gangster_take_order` (queue: recorded) -> the squad copy of an order without goals (recorded frees; the rebase
//! and `Hood_start_goal` of an empty list allocate nothing) -> `Person_flee_from` (recorded free + alloc); a
//! message flight (`Person_on_message` codes 0 / 4 / 10) frees and allocates at once.
//!
//! Run 51 g: `Order_copy_goals` in `Gangster_take_order` is recorded now (the allocations of the given goals, and
//! the free of `Gangster_wait_order`'s heap order, the only caller that passes goals). Unrecorded frees or
//! allocations before the watched head is freed cannot change the answer: the free list is a stack, so the head's
//! block goes on top of whatever lies below, and only the frees / allocations between the head's free and the flee
//! goal's allocation decide (that stretch is the exact flight path above). The one case the model cannot see is a
//! head goal freed by an unrecorded path (popped by other code in the window, e.g. a goal step ending in
//! `prune_and_look` or the enemy message) and then reused by a flee goal with nothing freed in between; the
//! compares met in the goldens all agree (run 51 a); a detector would need goal identities the port does not keep.

//! Generated-city seed 361 later also reused a stop block for a shooting head during message delivery.
//! `Hood_attack` shooting allocations are recorded for every recipient. A prepended shot moves the watched
//! stop behind it; clearing that list frees the stop last, not the new head first. The stop-case compare accepts that identity
//! regardless of the replacement kind. Other unrecorded paths retain the measurement limits above.

use super::goals::Goal;
use crate::world::ObjId;
use std::cell::RefCell;

/// The watch of one pending compare.
#[derive(Debug, Clone)]
pub struct Watch {
    /// The person whose head goal block is watched.
    person: ObjId,
    /// The watched block is still in his list (possibly behind a prepended goal).
    head_live: bool,
    head_index: usize,
    /// Freed blocks, last freed at the end: `true` = the watched head goal's block.
    free: Vec<bool>,
    /// A new goal of the watched person got the watched block.
    reused: bool,
    /// Another person whose new (head) goal got the watched block (run 57 b): when his goals are freed, that block
    /// goes back on the free list.
    carrier: Option<ObjId>,
    carrier_index: usize,
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

/// Starts watching `person`'s head goal block; returns the watch that was running before (to give back to
/// [`finish`]).
pub fn watch(person: ObjId) -> Option<Watch> {
    let x = Watch { person, head_live: true, head_index: 0, free: Vec::new(), reused: false, carrier: None, carrier_index: 0 };
    WATCH.with(|w| w.borrow_mut().replace(x))
}

/// Ends the watch: whether a new goal of the watched person got the block of his old head goal. The watch from
/// before (nested ticks) is restored.
pub fn finish(before: Option<Watch>) -> bool {
    WATCH.with(|w| {
        let mut w = w.borrow_mut();
        let reused = w.as_ref().is_some_and(|x| x.reused);
        *w = before;
        reused
    })
}

fn push_goal(x: &mut Watch, g: &Goal, watched: bool) {
    for s in &g.sub {
        push_goal(x, s, false);
    }
    x.free.push(watched);
}

/// `GoalList_clear` (or a deleted order's goals) on `owner`'s list `goals`: head first, each tail goal after its
/// own list.
pub fn free_list<'a>(owner: ObjId, goals: impl IntoIterator<Item = &'a Goal>) {
    WATCH.with(|w| {
        let mut w = w.borrow_mut();
        let Some(x) = w.as_mut() else { return };
        let mine = owner == x.person && (x.head_live || x.reused);
        let carried = x.carrier == Some(owner);
        let mut any = false;
        for (i, g) in goals.into_iter().enumerate() {
            let watched = mine && i == x.head_index || carried && i == x.carrier_index;
            push_goal(x, g, watched);
            any = true;
        }
        if owner == x.person {
            x.head_live = false;
            x.head_index = 0;
            if any {
                // A newly allocated head may itself be the watched block. Its next deletion returns that
                // block to the pool too; an empty old-order clear must not forget the current allocation.
                x.reused = false;
            }
        }
        if carried && any {
            x.carrier = None;
        }
    })
}

/// The goals of a deleted heap order that belongs to no person (the template of `Gangster_wait_order`): their blocks
/// go on the free list, none of them the watched one.
pub fn free_heap<'a>(goals: impl IntoIterator<Item = &'a Goal>) {
    WATCH.with(|w| {
        let mut w = w.borrow_mut();
        let Some(x) = w.as_mut() else { return };
        for g in goals {
            push_goal(x, g, false);
        }
    })
}

/// One new goal (`Goal_ctor`) for `owner`: takes the block freed last.
pub fn alloc(owner: ObjId) {
    WATCH.with(|w| {
        let mut w = w.borrow_mut();
        let Some(x) = w.as_mut() else { return };
        if x.free.pop() != Some(true) {
            return;
        }
        if owner == x.person {
            x.reused = true;
            x.head_index = 0;
        } else {
            // run 57 b: the block lives on in his goal (taken as his head goal)
            x.carrier = Some(owner);
            x.carrier_index = 0;
        }
    })
}

/// A new goal prepended without deleting the existing list. The watched block may move behind it.
pub fn alloc_head(owner: ObjId) {
    WATCH.with(|w| {
        let mut w = w.borrow_mut();
        let Some(x) = w.as_mut() else { return };
        if owner == x.person && (x.head_live || x.reused) {
            x.head_index += 1;
            x.head_live = true;
            x.reused = false;
        }
        if x.carrier == Some(owner) { x.carrier_index += 1; }
    });
    alloc(owner);
}

/// A new head goal for `owner` made before his old goals `old` are deleted (`Police_open_fire` 0x516770: `Order_plan`
/// on the new order, then `OrderQueue_push_front` 0x568F20 on the old one; run 57 b): the new goal takes the block
/// freed last, then the old goals go back.
pub fn alloc_then_free<'a>(owner: ObjId, old: impl IntoIterator<Item = &'a Goal>) {
    let took = WATCH.with(|w| w.borrow_mut().as_mut().map(|x| x.free.pop() == Some(true)).unwrap_or(false));
    free_list(owner, old);
    WATCH.with(|w| {
        if let Some(x) = w.borrow_mut().as_mut() {
            if owner == x.person {
                // The compare concerns the final head, not whether any intermediate head used the block.
                x.reused = took;
                x.head_index = 0;
            } else if took {
                x.carrier = Some(owner);
                x.carrier_index = 0;
            }
        }
    });
}

/// Copies of `goals` for `owner` (a goal, then its own list).
pub fn alloc_list<'a>(owner: ObjId, goals: impl IntoIterator<Item = &'a Goal>) {
    for g in goals {
        alloc(owner);
        alloc_list(owner, &g.sub);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepended_goal_preserves_a_carried_block_position() {
        let (me, other) = (ObjId(1), ObjId(2));
        let before = watch(me);
        free_list(me, &[Goal::new(1)]);
        alloc(other);
        alloc_head(other);
        free_list(other, &[Goal::new(3), Goal::new(1)]);
        alloc(me);
        assert!(finish(before));
    }

    #[test]
    fn another_replacement_does_not_keep_an_intermediate_reuse() {
        let (me, member) = (ObjId(1), ObjId(2));
        let stop = Goal::new(1);
        let shoot = Goal::new(3);
        let before = watch(me);
        alloc_then_free(me, [&stop]);
        alloc_then_free(member, [&stop]); // member's shoot takes the watched stop block
        free_list(me, [&shoot]);
        free_list(member, [&shoot]);
        alloc_then_free(me, std::iter::empty()); // own shoot now takes the watched block
        free_list(me, std::iter::empty()); // queueing an empty old order keeps that allocation
        free_list(me, [&shoot]); // the reused shoot is deleted again
        free_list(member, [&shoot]); // another block lies above it
        alloc_then_free(me, std::iter::empty());
        assert!(!finish(before));
    }

    #[test]
    fn a_reused_head_returns_the_watched_block_when_freed_again() {
        let me = ObjId(1);
        let shoot = Goal::new(3);
        let before = watch(me);
        free_list(me, [&shoot]);
        alloc(me);
        free_list(me, [&shoot]);
        alloc(me);
        assert!(finish(before));
    }

    fn tail(subs: usize) -> Goal {
        let mut g = Goal::new(6);
        for _ in 0..subs {
            g.sub.push_back(Goal::new(2));
        }
        g
    }

    #[test]
    fn the_flee_goal_gets_the_freed_tail_goal_block() {
        let me = ObjId(1);
        let before = watch(me);
        free_list(me, &[tail(3)]);
        alloc(me);
        assert!(finish(before));
    }

    #[test]
    fn a_hood_goal_freed_after_mine_is_taken_first() {
        let (me, hood) = (ObjId(1), ObjId(2));
        let before = watch(me);
        // his own goals leak (queued without bit 5): nothing freed for him; the hood's tail goal is freed
        free_list(hood, &[tail(2)]);
        alloc(me);
        assert!(!finish(before));
        // freed first, then a hood's: the hood's block is on top
        let before = watch(me);
        free_list(me, &[tail(1)]);
        free_list(hood, &[tail(0)]);
        alloc(me);
        assert!(!finish(before));
    }

    /// Run 57 b (busy v2 week 4 tick 4426, detective 0x1214 and his squad): his open fire makes the shoot goal before
    /// it frees his stop goal; a member's open fire takes the stop goal's block, the squad copy of a chase order
    /// frees it again, and his next open fire gets it back: the same pointer.
    #[test]
    fn a_member_carries_the_block_back() {
        let (me, m1, m2) = (ObjId(1), ObjId(2), ObjId(3));
        let before = watch(me);
        alloc_then_free(me, &[Goal::new(1)]);
        alloc_then_free(m1, &[Goal::new(1)]);
        free_list(me, &[Goal::new(3)]);
        free_list(m2, &[Goal::new(3)]);
        free_list(m1, &[Goal::new(3)]);
        alloc_then_free(me, &[]);
        assert!(finish(before));
        // the member's old goals freed right after he took the block are not the block
        let before = watch(me);
        alloc_then_free(me, &[Goal::new(1)]);
        alloc_then_free(m1, &[Goal::new(1)]);
        alloc_then_free(me, &[]);
        assert!(!finish(before));
    }

    #[test]
    fn only_a_one_goal_list_puts_the_head_block_on_top() {
        let me = ObjId(1);
        let before = watch(me);
        free_list(me, &[tail(0), Goal::new(2)]);
        alloc(me);
        assert!(!finish(before));
        assert!(!finish(None));
    }
}
