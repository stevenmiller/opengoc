// SPDX-License-Identifier: GPL-3.0-or-later
//! `GoalList_rebase` 0x565F00 (`start` = the walker's position): the goal list is re-planned from a new position.
//! The path to the first walk (0x565E40), the walks the smoothing had cut into diagonals made straight again
//! (0x563BD0), then every goal is fixed from the end of the one before (0x562990: random pavement sub-position
//! for straight walks, a path for diagonal ones, a recursive rebase for tail goals) or, for walks flagged `+4`
//! bit 0, replaced by straight legs (0x565120, flag 1); at the end the list is smoothed (0x563670).
//! Used by the squad copies (`gangster_orders::copy_order_to_squad`, `patrol::squad`, `squad_walk`).
//! The original's list counter (`+4`) is not kept up to date by 0x562990 when it inserts a path (the goal splices
//! the path's goals but the last in front of itself through `+0x24` / `+0x20`; it does not know its list), so the
//! count stays short by the inserted goals. Run 50 a2 (decompile dump): the count is read only by the count-bounded
//! clears (`GoalList_clear` 0x5631B0, `Order_reset` 0x568810, `Order_plan` 0x568870, `Order_copy_goals` 0x568CF0,
//! 0x568F20, `OrderQueue_append` 0x568FE0: they free `count` goals from the head, then zero head / tail / count, so
//! the goals past the count are leaked, never freed) and the debug line "%i Goals" (0x719F90); `GoalList_pop_head` /
//! `GoalList_remove` only decrement it and `Order_copy_goals` copies by the links (the copy's count is right). No
//! gameplay reader: here only the goals matter. What the leak changes is which goal blocks go back to the pool:
//! that is part of the goal-pool model's open point ([`super::goal_pool`]). A diagonal goal at the head of its list: the original's inserted path goals are
//! unreachable from the list head (reproduced: they are dropped).

use super::goals::{self, sub_dx, sub_dy, Goal, GoalQueue};
use crate::behaviour::Pos;
use crate::map::Map;
use crate::rng::GameRng;

fn sign(v: i32) -> u8 {
    v.signum() as i8 as u8
}

fn to_goals(l: crate::path::GoalList) -> Vec<Goal> {
    l.goals
        .into_iter()
        .map(|w| {
            let mut g = Goal::new(2);
            g.b[4] = w.flag;
            g.b[8] = w.dx as u8;
            g.b[9] = w.dy as u8;
            g.set_pos(0xA, w.pos);
            g.b[0x10] = w.run;
            g.b[0x11] = w.look;
            g
        })
        .collect()
}

/// `Path_straight` 0x565120(from, to, run, flag) as goals in walking order.
fn straight(map: &Map, from: Pos, to: Pos, run: u8, flag: u8) -> Vec<Goal> {
    let mut l = crate::path::GoalList::default();
    crate::path::straight(&mut l, map, from, to, run, flag);
    to_goals(l)
}

/// `Path_plan` 0x564060(from, to, run, 0) as goals in walking order. `already`: the goals the original's list
/// holds before (its `+4` count, which caps the search at 300 goals in all).
fn plan(map: &Map, rng: &mut GameRng, from: Pos, to: Pos, run: u8, already: usize) -> Vec<Goal> {
    let mut l = crate::path::GoalList { extra: already as i16, ..Default::default() };
    crate::path::plan(&mut l, map, rng, from, to, run, 0);
    to_goals(l)
}

/// `GoalList_plan_to_first_walk` 0x565E40: the first walk goal (also inside a tail goal's list) gets a path from
/// `from` in front of the list.
pub fn plan_to_first_walk(goals: &mut GoalQueue, from: Pos, map: &Map, rng: &mut GameRng) {
    let mut dest = None;
    for g in goals.iter() {
        if g.kind() == 2 {
            dest = Some((g.pos(0xA), g.b[0x10]));
            break;
        }
        if g.kind() == 6 {
            if let Some(s) = g.sub.iter().find(|s| s.kind() == 2) {
                dest = Some((s.pos(0xA), s.b[0x10]));
                break;
            }
        }
    }
    if let Some((to, run)) = dest {
        for g in plan(map, rng, from, to, run, goals.len()).into_iter().rev() {
            goals.push_front(g);
        }
    }
}

/// Pass count after which [`unsmooth`] gives up where the original 0x563BD0 never returns (the game hangs; golden case
/// rb3 of `tests/rebase_cases` times out in the emulator inside 0x563BD0).
pub const UNSMOOTH_HANG_PASSES: u32 = 10_000;

/// 0x563BD0 (`GoalList_unsmooth`, name proposed): undoes the diagonal goals of the smoothing. After the null walks
/// are dropped (0x563B40), for each pair (a, b) of walk goals (`b`'s flag bit 1 cleared; the head's too): a diagonal
/// `a` followed by a straight `b` loses one axis (its destination on that axis = the end of the goal before);
/// at the end of a run of walks a straight `a` followed by a diagonal `b` takes `b`'s destination on `b`'s axis
/// and `b` loses it. Passes repeat while a diagonal walk is left (100 passes; after that the original goes on from
/// the goal after the first diagonal walk and can loop forever: docs/BUGS.md, here stopped at
/// [`UNSMOOTH_HANG_PASSES`]).
pub fn unsmooth(goals: &mut GoalQueue, start: Pos) {
    goals::list::drop_null_walks(goals);
    if goals.len() < 2 {
        return;
    }
    goals[0].b[4] &= !2;
    let mut prev = start;
    let mut passes = 0;
    // the pair (a, i) = (iVar5, iVar6): normally a = i - 1; after the 100th pass see UNSMOOTH_HANG_PASSES
    let mut a = 0;
    let mut i = 1;
    while i < goals.len() {
        goals[i].b[4] &= !2;
        if goals[a].kind() == 2 && goals[i].kind() == 2 {
            let (adx, ady) = (goals[a].b[8], goals[a].b[9]);
            let (bdx, bdy) = (goals[i].b[8], goals[i].b[9]);
            let last_walk = i + 1 >= goals.len() || goals[i + 1].kind() != 2;
            let mut fall = false; // 0x563CA3
            if adx == 0 {
                fall = true;
            } else if ady != 0 && bdx == 0 && bdy != 0 {
                let g = &mut goals[a];
                g.b[9] = 0;
                g.set_i16(0xC, prev.y);
                g.b[0xF] = prev.sy as u8;
            } else if ady == 0 || bdx == 0 || bdy != 0 {
                fall = true;
            } else {
                let g = &mut goals[a];
                g.b[8] = 0;
                g.set_i16(0xA, prev.x);
                g.b[0xE] = prev.sx as u8;
            }
            if fall && last_walk {
                if adx != 0 {
                    if ady == 0 && bdx != 0 && bdy != 0 {
                        let (bx, bsx) = (goals[i].i16(0xA), goals[i].b[0xE]);
                        goals[i].b[8] = 0;
                        goals[a].set_i16(0xA, bx);
                        goals[a].b[0xE] = bsx;
                    }
                } else if ady != 0 && bdx != 0 && bdy != 0 {
                    let (by, bsy) = (goals[i].i16(0xC), goals[i].b[0xF]);
                    goals[i].b[9] = 0;
                    goals[a].set_i16(0xC, by);
                    goals[a].b[0xF] = bsy;
                }
            }
            prev = goals[a].pos(0xA);
        }
        a = i;
        i += 1;
        if i >= goals.len() {
            passes += 1;
            let Some(d) = goals.iter().position(|g| g.kind() == 2 && g.b[8] != 0 && g.b[9] != 0) else { break };
            if passes < 100 {
                prev = start;
                a = 0;
                i = 1;
            } else if passes < UNSMOOTH_HANG_PASSES {
                // Original quirk: the search loop leaves its pointer on the goal after the first diagonal walk, and the
                // outer loop goes on from there (a = the last goal, prev not reset) until that diagonal is the last goal.
                i = d + 1;
            }
        }
    }
}

/// 0x562990 on the goal at `idx` (`prev` = the end of the goal before; the goals before `idx` are untouched).
/// Returns the index the goal has afterwards (a path planned for a diagonal walk is inserted before it).
fn fix_goal(goals: &mut GoalQueue, idx: usize, prev: Pos, map: &Map, rng: &mut GameRng) -> usize {
    match goals[idx].kind() {
        2 if goals[idx].b[4] & 1 == 0 => {
            let (dx, dy) = (goals[idx].b[8], goals[idx].b[9]);
            if dy == 0 || dx == 0 {
                let x_leg = dy == 0;
                let a = goals[idx].pos(0xA);
                let mut cand = if x_leg { Pos { x: a.x, y: prev.y, sx: a.sx, sy: prev.sy } } else { Pos { x: prev.x, y: a.y, sx: prev.sx, sy: a.sy } };
                let base = if x_leg { a.sx } else { a.sy };
                let mut tries = 0;
                while tries <= 0x18 {
                    let even = rng.next() & 1 == 0;
                    let k = (rng.next() & 3) as i16 * 8;
                    let c = i16::from(base) + if even { -k } else { k };
                    if x_leg {
                        cand.sx = c as i8;
                    } else {
                        cand.sy = c as i8;
                    }
                    if (0..0x60).contains(&c) {
                        tries += 1;
                        if map.on_pavement(cand) {
                            break;
                        }
                    }
                }
                goals[idx].set_pos(0xA, cand);
                if x_leg {
                    goals[idx].b[8] = sign(sub_dx(prev, cand));
                } else {
                    goals[idx].b[9] = sign(sub_dy(prev, cand));
                }
            } else {
                let (to, run) = (goals[idx].pos(0xA), goals[idx].b[0x10]);
                let mut path = plan(map, rng, prev, to, run, 0); // 0x562990 plans into a new list
                match path.len() {
                    0 => {}
                    1 => {
                        let g = path.remove(0);
                        copy_walk(&mut goals[idx], &g);
                    }
                    n => {
                        let last = path.pop().unwrap();
                        copy_walk(&mut goals[idx], &last);
                        if idx > 0 {
                            for (k, g) in path.into_iter().enumerate() {
                                goals.insert(idx + k, g);
                            }
                            return idx + n - 1;
                        }
                        // at the head the inserted goals are unreachable (see the module comment)
                    }
                }
            }
            idx
        }
        6 => {
            let mut sub = std::mem::take(&mut goals[idx].sub);
            rebase(&mut sub, prev, map, rng);
            goals[idx].sub = sub;
            idx
        }
        _ => idx,
    }
}

/// 0x5617B0 for kind 2: `+4`, `+5`, `+8`, `+9`, `+0xA..+0xF`, `+0x10`, `+0x11`.
fn copy_walk(a: &mut Goal, from: &Goal) {
    for o in [4, 5, 8, 9, 0xA, 0xB, 0xC, 0xD, 0xE, 0xF, 0x10, 0x11] {
        a.b[o] = from.b[o];
    }
}

/// `GoalList_rebase` 0x565F00. Always true.
pub fn rebase(goals: &mut GoalQueue, start: Pos, map: &Map, rng: &mut GameRng) -> bool {
    plan_to_first_walk(goals, start, map, rng);
    unsmooth(goals, start);
    let mut prev = start;
    let mut i = 0;
    let mut p = 0;
    while i < goals.len() {
        let mut cur = i;
        let mut done = false;
        if goals[p].kind() == 2 {
            let from = if p == i { prev } else { goals[p].pos(0xA) };
            let first_flagged = p == i && goals[i].b[4] & 1 != 0;
            let pair = p != i && goals[i].kind() == 2 && goals[p].b[4] & 1 == 0 && goals[i].b[4] & 1 != 0;
            if first_flagged || pair {
                let legs = straight(map, from, goals[i].pos(0xA), goals[i].b[0x10], 1);
                if !legs.is_empty() {
                    let n = legs.len();
                    goals.remove(i);
                    for (k, g) in legs.into_iter().enumerate() {
                        goals.insert(i + k, g);
                    }
                    cur = i + n - 1;
                    prev = goals[cur].pos(0xA);
                }
                done = true;
            }
        }
        if !done {
            cur = fix_goal(goals, i, prev, map, rng);
            prev = goals[cur].pos(0xA);
        }
        p = cur;
        i = cur + 1;
    }
    goals::list::smooth(goals, start);
    true
}
