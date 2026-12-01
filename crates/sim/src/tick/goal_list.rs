// SPDX-License-Identifier: GPL-3.0-or-later
//! Goal-list edits of the path planner's output: `GoalList_smooth` 0x563670 (called after a path is planned by
//! `Civilian_new_walk` 0x5D25A0, the gangster's squad walk 0x4C5550 and others) with its two passes
//! `GoalList_drop_null_walks` 0x563B40 and `GoalList_merge_walks` 0x5633F0 (docs/systems/behaviour.md section 12).
//! **Verified** in the emulator (EmuMap on fabricated goal lists, `tools/smoothcases.py`; golden tests below).

use super::{pos_add, sub_dx, sub_dy, Goal, GoalQueue};
use crate::behaviour::Pos;

/// What the smoothing found besides its result.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SmoothReport {
    /// Times the merge pass hit bug GS2 (a backward step after a straight walk, with a goal before it; the
    /// original corrupts the list — see [`merge_walks`]).
    pub gs2: u32,
}

fn walk_dest(g: &Goal) -> Pos {
    g.pos(0xA)
}

/// `GoalList_drop_null_walks` 0x563B40: removes every walk goal whose destination is "off the map" (`Pos_ctor`
/// (−1, −1, 0x30, 0x30)) or whose direction is (0, 0). Original quirk (reproduced): the goal right after a
/// removed one is not looked at.
pub fn drop_null_walks(goals: &mut GoalQueue) {
    let mut i = 0;
    while i < goals.len() {
        let g = &goals[i];
        if g.kind() == 2 && (walk_dest(g) == crate::path::NONE || (g.b[8] == 0 && g.b[9] == 0)) {
            goals.remove(i);
        }
        i += 1;
    }
}

fn plain_walks(a: &Goal, b: &Goal) -> bool {
    a.kind() == 2 && b.kind() == 2 && a.b[4] & 2 == 0 && b.b[4] & 2 == 0
}

/// `GoalList_merge_walks` 0x5633F0 (`start` = the walker's position): over each pair (previous, current) of
/// plain walk goals (kind 2, `+4` bit 1 clear): the same direction and destination → the previous one is
/// dropped; both straight along x (or both along y) in the same direction → when the current destination lies
/// ahead of the start of the previous leg (the destination of the goal before it, else `start`), the previous
/// goal takes the current destination and the current one is dropped; otherwise the previous one is dropped.
///
/// Bug **GS2** (BUGS.md, proposed): in that last case, when the previous goal has a goal before it, the original
/// writes the current goal into the previous goal's own back link instead of its predecessor's forward link: the
/// predecessor keeps pointing at the freed goal record and the current goal's back link points at itself. Not
/// reproducible here (the freed record is reused by the pool); the goal is removed cleanly and the hit counted in
/// `rep.gs2`. Run 51 g probe (`tests/run51g_gs2_probe.rs`, ignored): 120 000 walker plans on the shipped saves, no
/// backward pair; only a runaway plan (300 goals, off the map; seen on a map without its assets) made one.
pub fn merge_walks(goals: &mut GoalQueue, start: Pos, rep: &mut SmoothReport) {
    if goals.len() < 2 {
        return;
    }
    let mut p = 0;
    while p + 1 < goals.len() {
        let c = p + 1;
        if !plain_walks(&goals[p], &goals[c]) {
            p = c;
            continue;
        }
        let (pdx, pdy) = (goals[p].i8(8), goals[p].i8(9));
        let (cdx, cdy) = (goals[c].i8(8), goals[c].i8(9));
        if cdx == pdx && cdy == pdy && walk_dest(&goals[c]) == walk_dest(&goals[p]) {
            goals.remove(p);
            continue;
        }
        let from = if p > 0 { walk_dest(&goals[p - 1]) } else { start };
        let along = if pdx != 0 {
            (pdy == 0 && cdx == pdx && cdy == 0).then(|| sub_dx(from, walk_dest(&goals[c])) / i32::from(pdx))
        } else {
            (pdy != 0 && cdx == 0 && cdy == pdy).then(|| sub_dy(from, walk_dest(&goals[c])) / i32::from(pdy))
        };
        match along {
            None => p = c,
            Some(d) if d > 0 => {
                let dest = walk_dest(&goals[c]);
                goals[p].set_pos(0xA, dest);
                goals.remove(c);
            }
            Some(_) => {
                if p > 0 {
                    rep.gs2 += 1;
                }
                goals.remove(p);
            }
        }
    }
}

/// `GoalList_smooth` 0x563670 (`start` = the walker's position): [`drop_null_walks`]; with two or more goals
/// [`merge_walks`], then corners are cut: for each pair of plain walk goals where a straight x leg is followed by a
/// straight y leg (or y then x), with `a` = the length of the first leg (from the destination of the goal before
/// it, else `start`) and `b` = the length of the second (sub-units):
/// - `a > 8` and `b > 8`: the corner is rounded: the first leg ends 8 sub-units early and a new diagonal walk goal
///   (`+4` bit 1, direction = first leg's x / second leg's y (or the reverse), the second leg's action `+0x10`)
///   goes to the point 8 sub-units into the second leg;
/// - `a > 8`, `b ≤ 8`: the second leg becomes diagonal (bit 1) and the first ends `b` early;
/// - `a ≤ 8`, `b > 8`: the first leg becomes diagonal (bit 1) and ends `a` into the second leg's direction.
///
/// The pair after an inserted goal starts with the old second leg.
pub fn smooth(goals: &mut GoalQueue, start: Pos) -> SmoothReport {
    let mut rep = SmoothReport::default();
    drop_null_walks(goals);
    if goals.len() < 2 {
        return rep;
    }
    merge_walks(goals, start, &mut rep);
    let mut p = 0;
    while p + 1 < goals.len() {
        let c = p + 1;
        let mut next = c;
        if plain_walks(&goals[p], &goals[c]) {
            let (pdx, pdy) = (goals[p].i8(8), goals[p].i8(9));
            let (cdx, cdy) = (goals[c].i8(8), goals[c].i8(9));
            let from = if p > 0 { walk_dest(&goals[p - 1]) } else { start };
            let pd = walk_dest(&goals[p]);
            let cd = walk_dest(&goals[c]);
            // x then y (x_first) or y then x
            let turn = if pdx != 0 {
                (pdy == 0 && cdx == 0 && cdy != 0).then_some(true)
            } else {
                (pdy != 0 && cdx != 0 && cdy == 0).then_some(false)
            };
            if let Some(x_first) = turn {
                let (a, b) = if x_first {
                    (sub_dx(from, pd).abs(), sub_dy(pd, cd).abs())
                } else {
                    (sub_dy(from, pd).abs(), sub_dx(pd, cd).abs())
                };
                // 16-bit products as the original (IMUL AX, r16)
                let mul = |s: i8, n: i32| i16::from(s).wrapping_mul(n as i16);
                if a > 8 && b > 8 {
                    let mut n = Goal::new(2);
                    n.b[4] |= 2;
                    if x_first {
                        n.set_pos(0xA, pos_add(pd, 0, mul(cdy, 8)));
                        (n.b[8], n.b[9]) = (pdx as u8, cdy as u8);
                    } else {
                        n.set_pos(0xA, pos_add(pd, mul(cdx, 8), 0));
                        (n.b[8], n.b[9]) = (cdx as u8, pdy as u8);
                    }
                    n.b[0x10] = goals[c].b[0x10];
                    let np = if x_first { pos_add(pd, mul(pdx, 8).wrapping_neg(), 0) } else { pos_add(pd, 0, mul(pdy, 8).wrapping_neg()) };
                    goals[p].set_pos(0xA, np);
                    goals.insert(c, n);
                    next = c + 1;
                } else if a > 8 {
                    goals[c].b[4] |= 2;
                    let np = if x_first {
                        goals[c].b[8] = pdx as u8;
                        pos_add(pd, mul(pdx, b).wrapping_neg(), 0)
                    } else {
                        goals[c].b[9] = pdy as u8;
                        pos_add(pd, 0, mul(pdy, b).wrapping_neg())
                    };
                    goals[p].set_pos(0xA, np);
                } else if b > 8 {
                    goals[p].b[4] |= 2;
                    let np = if x_first {
                        goals[p].b[9] = cdy as u8;
                        pos_add(pd, 0, mul(cdy, a))
                    } else {
                        goals[p].b[8] = cdx as u8;
                        pos_add(pd, mul(cdx, a), 0)
                    };
                    goals[p].set_pos(0xA, np);
                }
            }
        }
        p = next;
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (flag +4, kind +5, dx +8, dy +9, x, y, sx, sy, run +0x10, look +0x11)
    type Rec = (u8, u8, i8, i8, i16, i16, i8, i8, u8, u8);

    struct GoldSmooth {
        name: &'static str,
        start: (i16, i16, i8, i8),
        goals: &'static [Rec],
        out: &'static [Rec],
    }

    fn goal(r: &Rec) -> Goal {
        let mut g = Goal::new(r.1);
        g.b[4] = r.0;
        g.b[8] = r.2 as u8;
        g.b[9] = r.3 as u8;
        g.set_pos(0xA, Pos { x: r.4, y: r.5, sx: r.6, sy: r.7 });
        g.b[0x10] = r.8;
        g.b[0x11] = r.9;
        g
    }

    fn rec(g: &Goal) -> Rec {
        let d = g.pos(0xA);
        (g.b[4], g.b[5], g.i8(8), g.i8(9), d.x, d.y, d.sx, d.sy, g.b[0x10], g.b[0x11])
    }

    #[test]
    fn smoothing_matches_the_original() {
        if GOLD_SMOOTH.is_empty() {
            eprintln!("skipped: no GoalList_smooth goldens here (tools/smoothcases.py)");
            return;
        }
        let mut gs2 = 0;
        for c in GOLD_SMOOTH {
            let mut goals: GoalQueue = c.goals.iter().map(goal).collect();
            let (x, y, sx, sy) = c.start;
            let rep = smooth(&mut goals, Pos { x, y, sx, sy });
            gs2 += rep.gs2;
            let got: Vec<Rec> = goals.iter().map(rec).collect();
            assert_eq!(got, c.out, "{}", c.name);
        }
        assert_eq!(gs2, 0);
    }

    include!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/goal_list_gold.rs"));
}
