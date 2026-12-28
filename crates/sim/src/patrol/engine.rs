// SPDX-License-Identifier: GPL-3.0-or-later
//! The decoded pieces of the officers' goal engines `Person11_tick` 0x516A70 (policemen 0x11, detectives 0x12
//! through `Person12_tick`) and `Person13_tick` 0x425A90 (FBI agents 0x13, leaders 0x14) that decide something:
//! the schedule of the periodic checks ([`schedule`]), `Officer_keep_pace` 0x51AB90 / 0x429120 ([`keep_pace`]),
//! the shoot goal's phase setter 0x5192D0 / 0x427810 ([`set_shoot_phase`]), its reach test (virtual `+0xC0`,
//! 0x51B220 / 0x429930, [`can_shoot`]), the firing frame 0x6AC6D0 ([`fire_frame`]) and the die goal's fall
//! facing ([`fall_facing`]). docs/systems/patrols.md "Goal engine". The engine itself (on the world) is
//! [`super::officer`].
//!
//! Functions marked **verified** were run in the emulator (`tools/patrolcase.py`, golden tests in
//! `crates/sim/tests/patrol_golden.rs`).

use crate::behaviour::Pos;
use crate::tick::goals::{Body, Goal, GoalCtx};

/// Which goal-engine copy runs (the two copies differ in a few places, listed at each function).
pub use super::notice::Force;

/// What the goal engine does periodically, by the head goal's kind and the person's counter `+0x44`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Schedule {
    /// Prune the seen list (virtual `+0x48`, `Actor_prune_seen` 0x5A3F10) and scan for the head goal
    /// (`Officer_scan_for_goal` 0x51A430 / 0x4289C0: stop / shoot / kind 7 → ring scan, walk → cone scan).
    pub scan: bool,
    /// `Officer_keep_pace` 0x51AB90 / 0x429120.
    pub keep_pace: bool,
    /// Virtual `+0x58` (`Actor_deliver_pending`: the pending person `+0x48` goes to the message handler).
    pub deliver: bool,
    /// Pick a target and react (walk goals).
    pub react: bool,
}

/// The periodic checks of the goal engine (0x516A70 / 0x425A90). `counter` is `+0x44` as the check sees it:
/// stop goals (kind 1) increment it first and pass the new value; walk (2) and tail (6) goals use it as it is
/// (`Civilian_behave` increments it later in the same tick). `speed` = game `+0x16D8` (1..3).
/// - stop: scan when `counter & 0x1F == 0`; deliver when `(counter + 8) & 0xF == 0`.
/// - walk: scan when `(counter + 0x10) & 0x1F == 0`; keep pace when `counter % (20 / speed) == 0`; deliver
///   when `counter & 0xF == 0` (police) or `counter % 18 == 0` (FBI — the FBI copy's only schedule difference;
///   patrols.md used to give 18 as the FBI scan period); react when `counter & 0x3F == 0`.
/// - tail: scan when `counter % 12 == 0`; keep pace as walk; deliver when `(counter + 8) & 0xF == 0`.
/// - vehicle goal (10) in phase 2 (riding): scan as stop (counter incremented first), deliver as stop.
pub fn schedule(force: Force, kind: u8, counter: u8, speed: u8) -> Schedule {
    let pace = |c: u8| u32::from(c) % (20 / u32::from(speed.max(1))).max(1) == 0;
    match kind {
        1 | 10 => Schedule { scan: counter & 0x1F == 0, deliver: counter.wrapping_add(8) & 0xF == 0, ..Default::default() },
        2 => Schedule {
            scan: counter.wrapping_add(0x10) & 0x1F == 0,
            keep_pace: pace(counter),
            deliver: match force {
                Force::Police => counter & 0xF == 0,
                Force::Fbi => counter % 0x12 == 0,
            },
            react: counter & 0x3F == 0,
        },
        6 => Schedule {
            scan: counter % 12 == 0,
            keep_pace: pace(counter),
            deliver: counter.wrapping_add(8) & 0xF == 0,
            react: false,
        },
        _ => Schedule::default(),
    }
}

/// Which scan `Officer_scan_for_goal` 0x51A430 / 0x4289C0 runs for the head goal's kind: stop (1), shoot (3)
/// and kind 7 → the standing ring scan; walk (2) → the cone scan along the walk goal's direction; anything else
/// (tail 6, vehicle 10, …) → none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanKind {
    Ring,
    Cone,
    None,
}

pub fn scan_kind(head_kind: u8) -> ScanKind {
    match head_kind {
        1 | 3 | 7 => ScanKind::Ring,
        2 => ScanKind::Cone,
        _ => ScanKind::None,
    }
}

// ------------------------------------------------------------------------------------------------------------
// Keep pace
// ------------------------------------------------------------------------------------------------------------

/// A walk goal (kind 2) as `Officer_keep_pace` sees it: its direction (`+8`, `+9`) and run byte (`+0x10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkView {
    pub dx: i8,
    pub dy: i8,
    pub run: u8,
}

impl WalkView {
    pub fn of(g: &Goal) -> WalkView {
        WalkView { dx: g.i8(8), dy: g.i8(9), run: g.b[0x10] }
    }
}

/// The head goal "for walking": the head itself, or for a tail goal (kind 6) the head of its own list.
pub fn walking_goal(goals: &std::collections::VecDeque<Goal>) -> Option<&Goal> {
    let h = goals.front()?;
    if h.kind() == 6 {
        h.sub.front()
    } else {
        Some(h)
    }
}

/// Inputs of [`keep_pace`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaceInput {
    /// Alive (life state 0), has a detective / leader (`+0x88`) and an order: otherwise nothing happens.
    pub active: bool,
    /// `+0x11` action (0 walk, 1 run, 2 stand).
    pub action: u8,
    pub me: Pos,
    /// My head goal for walking ([`walking_goal`]) when it is a walk goal.
    pub mine: Option<WalkView>,
    /// The detective's position.
    pub boss: Pos,
    /// The detective has an order (`+0x54`).
    pub boss_has_order: bool,
    /// The detective's head goal for walking: `None` without one, else `Some(kind, walk fields)`.
    pub boss_goal: Option<(u8, WalkView)>,
    /// `Pos_on_pavement` 0x606450 of my position (only used for the stop).
    pub on_pavement: bool,
}

/// What [`keep_pace`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Nothing,
    /// `+0x11` = this action and `+0x59` = its animation (0 walk, 1 run).
    Action(u8),
    /// A 20-tick stop goal (`GoalList_push_stop(0, 0x14)`) and virtual `+0x80` (start it): he waits for the
    /// detective to catch up.
    Stop,
}

/// `Officer_keep_pace` 0x51AB90 (FBI copy 0x429120, identical): a squad member walking (head walk goal) stays
/// level with his detective along the axis they walk on. `v` = the detective's lead in sub-units along that
/// axis (`(boss − me)` on x when the detective's walk goal has `dx ≠ 0`, else on y) times the detective's
/// direction on it. **Verified** (patrolcase.py "pace").
/// - My walk goal walks (`+0x10` = 0): the detective must walk too (has an order, head walk goal with run 0) and
///   neither goal may be diagonal, else action 0. Action 0: `v > 0x40` → run (1); `v < −0x40` on pavement →
///   [`Pace::Stop`]. Action 1: `v < −0x20` on pavement → stop; `|v| < 0x20` → walk. Action 2: `v > 0x2A` → run;
///   `|v| < 0x20` → walk.
/// - My walk goal runs: the detective must have an order and a walk goal (any run byte) and neither goal may be
///   diagonal, else action 1. Action 0: `v > 0x40` → run; action 1: `v < −0x20` → walk.
pub fn keep_pace(i: &PaceInput) -> Pace {
    if !i.active {
        return Pace::Nothing;
    }
    let Some(mine) = i.mine else { return Pace::Nothing };
    let walking = mine.run == 0;
    let reset = Pace::Action(if walking { 0 } else { 1 });
    if !i.boss_has_order {
        return reset;
    }
    let Some((kind, boss)) = i.boss_goal else { return reset };
    if kind != 2 || (walking && boss.run != 0) {
        return reset;
    }
    if (boss.dx != 0 && boss.dy != 0) || (mine.dx != 0 && mine.dy != 0) {
        return reset;
    }
    let (c, d) = if boss.dx == 0 {
        (boss.dy, (i32::from(i.boss.y) - i32::from(i.me.y)) * 0x60 - i32::from(i.me.sy) + i32::from(i.boss.sy))
    } else {
        (boss.dx, (i32::from(i.boss.x) - i32::from(i.me.x)) * 0x60 - i32::from(i.me.sx) + i32::from(i.boss.sx))
    };
    let v = d.wrapping_mul(i32::from(c));
    if walking {
        match i.action {
            0 => {
                if v > 0x40 {
                    Pace::Action(1)
                } else if v < -0x40 && i.on_pavement {
                    Pace::Stop
                } else {
                    Pace::Nothing
                }
            }
            1 => {
                if v < -0x20 && i.on_pavement {
                    Pace::Stop
                } else if v.abs() < 0x20 {
                    Pace::Action(0)
                } else {
                    Pace::Nothing
                }
            }
            2 => {
                if v > 0x2A {
                    Pace::Action(1)
                } else if v.abs() < 0x20 {
                    Pace::Action(0)
                } else {
                    Pace::Nothing
                }
            }
            _ => Pace::Nothing,
        }
    } else {
        match i.action {
            0 if v > 0x40 => Pace::Action(1),
            1 if v < -0x20 => Pace::Action(0),
            _ => Pace::Nothing,
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// the shooting goal
// ------------------------------------------------------------------------------------------------------------

/// The shoot goal's phases (goal `+0xC`).
pub mod phase {
    /// Decide: in reach → draw (1), else approach (4).
    pub const START: u8 = 0;
    /// Draw the weapon (action 6) until the animation ends.
    pub const DRAW: u8 = 1;
    /// Turn towards the target (action 8), one facing step a tick.
    pub const AIM: u8 = 2;
    /// Fire (action 7): a shot each time the animation wraps.
    pub const FIRE: u8 = 3;
    /// Run towards the target (action 1 / 0x32) until in reach for 10 ticks.
    pub const APPROACH: u8 = 4;
    /// Put the weapon away (action 10).
    pub const HOLSTER: u8 = 5;
}

/// `0x5D7A30`: facing to 16 directions (`dir = 2·dir & 0xF`, `dir2 = dir + 8 & 0xF`).
pub fn facing16(b: &mut Body) {
    b.dir = b.dir.wrapping_mul(2) & 0xF;
    b.dir2 = b.dir.wrapping_add(8) & 0xF;
}

/// `0x5D7A10`: facing back to 8 directions (`dir = dir >> 1 & 7`, `dir2 = dir + 4 & 7`).
pub fn facing8(b: &mut Body) {
    b.dir = (b.dir >> 1) & 7;
    b.dir2 = b.dir.wrapping_add(4) & 7;
}

/// The (body set `+0x58`, action `+0x11`) of a shoot phase, `None` for an unknown one: the phase tables 0x519450
/// (police: the body set is kept; APPROACH with a gun out is action 0x32) and 0x4279A4 (FBI: DRAW, AIM, FIRE and
/// HOLSTER take the weapon as body set, START 7 / 0 by `+0x64` bit 0x40000, APPROACH keeps it and is always action 1).
fn shoot_stance(force: Force, new: u8, body: u8, flags: u32, weapon: u8) -> Option<(u8, u8)> {
    let action = match new {
        phase::START => 1,
        phase::DRAW => 6,
        phase::AIM => 8,
        phase::FIRE => 7,
        phase::APPROACH if force == Force::Police && body != 0 && body != 7 => 0x32,
        phase::APPROACH => 1,
        phase::HOLSTER => 10,
        _ => return None,
    };
    let body = match (force, new) {
        (Force::Police, _) | (_, phase::APPROACH) => body,
        (Force::Fbi, phase::START) => if flags & 0x40000 != 0 { 7 } else { 0 },
        (Force::Fbi, _) => weapon,
    };
    Some((body, action))
}

/// `Officer_set_shoot_phase` 0x5192D0 (police) / 0x427810 (FBI), `weapon` = `+0x73`. Only when the head goal is a shoot goal
/// (`g`; `None` skips to the end): frame 0, the shot counter `+0x74` = 0 (not modelled: written, never read by
/// the engine), DRAW becomes AIM when the body set `+0x58` already is the weapon; leaving DRAW for AIM turns the
/// facing to 16 directions, leaving AIM for HOLSTER or FIRE for APPROACH / HOLSTER back to 8; then the action by
/// phase (START 1, DRAW 6, AIM 8, FIRE 7, APPROACH 1 for body 0 / 7 else 0x32 — with the goal's `+0xD` = 10 —,
/// HOLSTER 10) and its animation. Always at the end: a facing beyond the animation's direction count folds to 8
/// directions; a frame beyond either facing's frame count becomes 0. **Verified** (patrolcase.py "phase", police).
/// The two forces differ only in the body set and action of a phase ([`shoot_stance`]).
pub fn set_shoot_phase(b: &mut Body, g: Option<&mut Goal>, mut new: u8, weapon: u8, force: Force, ctx: &dyn GoalCtx) {
    if let Some(g) = g {
        b.frame = 0;
        if new == phase::DRAW && b.body == weapon {
            new = phase::AIM;
        }
        match g.b[0xC] {
            1 if new == 2 => facing16(b),
            2 if new == 5 => facing8(b),
            3 if new == 4 || new == 5 => facing8(b),
            _ => {}
        }
        g.b[0xC] = new;
        if let Some((body, action)) = shoot_stance(force, new, b.body, b.flags, weapon) {
            (b.body, b.action) = (body, action);
        }
        if new == phase::APPROACH {
            g.b[0xD] = 10;
        }
        b.anim = ctx.anim_index(b.body, b.action);
    }
    let dirs = ctx.dir_count(b.anim);
    if dirs <= b.dir || dirs <= b.dir2 {
        facing8(b);
    }
    if ctx.frame_count(b.anim, b.dir) <= b.frame || ctx.frame_count(b.anim, b.dir2) <= b.frame {
        b.frame = 0;
    }
}

/// `Shot_frame` 0x6AC6D0(body set, action, frame): the frame of the firing animation on which the shot sounds
/// (the engine then counts `+0x74` up): pistol-less hands 0 / 11 actions 15–16 at frame 4; rifle 1 and shotgun 2
/// at 5; tommy gun 3 at 1; bat / club 4, 5 at 4; camera 6 at 7; pistol 9 at 1; two pistols 10 at 0 and 3; any
/// body set with action 12 at 4 or action 14 at 8.
pub fn fire_frame(body: u8, action: u8, frame: u8) -> bool {
    let by_body = match body {
        0 | 0xB => (0xF..0x11).contains(&action) && frame == 4,
        1 | 2 => frame == 5,
        3 | 9 => frame == 1,
        4 | 5 => frame == 4,
        6 => frame == 7,
        10 => frame == 0 || frame == 3,
        _ => false,
    };
    by_body || (action == 0xC && frame == 4) || (action == 0xE && frame == 8)
}

/// Virtual `+0xC0` of the officers (0x51B220 / 0x429930): the target position is in line of sight
/// (`Pos_line_of_sight` 0x609200, flag 0) and the weapon `+0x73` has a hit chance > 0 at `distance / 0x60` tiles
/// (`HitTable_gun` 0x5A80A0).
pub fn can_shoot(hit: &formats::tables::combat::WeaponTable, weapon: u8, distance: i32, in_sight: bool) -> bool {
    in_sight && crate::combat::gun_row(weapon).is_some_and(|r| crate::combat::hit_chance(hit, r, distance / 0x60) > 0)
}

/// Keep target selection and the eventual shot on the same weapon row.
pub(crate) fn can_shoot_with_tables(tables: &formats::tables::Tables, weapon: u8, distance: i32, in_sight: bool) -> bool {
    in_sight && crate::combat::firearm_row(&tables.hit_table, &tables.damage_table, weapon)
        .is_some_and(|row| crate::combat::hit_chance(&tables.hit_table, row, distance / 0x60) > 0)
}

/// The die goal (kind 4) when the fall animation has ended the first time (goal `+0xA` = 0, not burning): the
/// body lies in a diagonal-free facing — `dir = (dir >> 1)·2`, plus 1 unless the action was 0x17..0x1A — with
/// `dir2 = dir + 4 & 7`, action 0xD (lying), frame 0, and `+0xA` = 1. Returns (dir, dir2).
pub fn fall_facing(dir: u8, action: u8) -> (u8, u8) {
    let mut d = (dir >> 1).wrapping_mul(2);
    if !(0x17..=0x1A).contains(&action) {
        d = d.wrapping_add(1);
    }
    (d, d.wrapping_add(4) & 7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules() {
        assert!(schedule(Force::Police, 1, 0x20, 1).scan);
        assert!(schedule(Force::Police, 1, 0x18, 1).deliver);
        let s = schedule(Force::Police, 2, 0, 1);
        assert!(s.react && s.deliver && s.keep_pace && !s.scan);
        assert!(schedule(Force::Police, 2, 0x30, 1).scan);
        assert!(schedule(Force::Fbi, 2, 36, 1).deliver);
        assert!(!schedule(Force::Fbi, 2, 32, 1).deliver);
        assert!(schedule(Force::Police, 2, 10, 2).keep_pace);
        assert!(!schedule(Force::Police, 2, 10, 3).keep_pace);
        assert!(schedule(Force::Police, 6, 24, 1).scan);
        assert_eq!(scan_kind(6), ScanKind::None);
    }

    #[test]
    fn fall() {
        assert_eq!(fall_facing(5, 0x13), (5, 1));
        assert_eq!(fall_facing(5, 0x18), (4, 0));
        assert_eq!(fall_facing(0, 0x0), (1, 5));
    }

    /// 0x5192D0 against 0x427810. A paired replay (week 18): an F.B.I. agent with weapon 9 went from FIRE to APPROACH
    /// with action 1 in the original.
    #[test]
    fn shoot_stances_of_police_and_fbi() {
        let police = |new, body| shoot_stance(Force::Police, new, body, 0, 9).unwrap();
        let fbi = |new, body, flags| shoot_stance(Force::Fbi, new, body, flags, 9).unwrap();
        assert_eq!((police(phase::APPROACH, 9), police(phase::APPROACH, 0)), ((9, 0x32), (0, 1)));
        assert_eq!((fbi(phase::APPROACH, 9, 0), fbi(phase::APPROACH, 0, 0)), ((9, 1), (0, 1)));
        assert_eq!((fbi(phase::START, 9, 0), fbi(phase::START, 9, 0x40000)), ((0, 1), (7, 1)));
        for (new, action) in [(phase::DRAW, 6), (phase::AIM, 8), (phase::FIRE, 7), (phase::HOLSTER, 10)] {
            assert_eq!((police(new, 0), fbi(new, 0, 0)), ((0, action), (9, action)));
        }
        assert_eq!(shoot_stance(Force::Fbi, 6, 9, 0, 9), None);
    }

    #[test]
    fn fire_frames() {
        assert!(fire_frame(9, 7, 1));
        assert!(!fire_frame(9, 7, 2));
        assert!(fire_frame(10, 7, 3));
        assert!(fire_frame(0, 0xF, 4) && !fire_frame(0, 7, 4));
        assert!(fire_frame(7, 0xE, 8));
    }
}
