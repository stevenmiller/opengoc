// SPDX-License-Identifier: GPL-3.0-or-later
//! Mouse-wheel zoom between the map views (owner play-test 2026-12-20 23:03). An OpenGOC addition, not original
//! behaviour: the original reads no wheel (`Input_poll_mouse` 0x765760 takes the mouse's x / y moves and buttons,
//! never its z). On by default; the launcher's Advanced page turns it off with `--no-wheel-zoom`.
//!
//! The views form a ladder, nearest first: the street view, the Rooftop view, the City Plan (the same switches as
//! the views' strip buttons). A notch towards the player (wheel delta > 0) zooms in one rung, away zooms out one
//! rung; the new view opens centred on the map point under the cursor. The organiser's map windows have the two
//! upper rungs (Rooftop window <-> City Plan window). The Fan edition's street pixel zoom (1x .. 3x, run 81 a) is
//! the rungs below the street view: the wheel goes through it first and leaves the street view only from 1x.
//!
//! One rung per notch, with a short cooldown after a view change so a fast spin does not skip views. The wheel's
//! other uses come first (the organiser's lists, GU33; a mod that asked for the wheel).

use std::sync::atomic::{AtomicBool, Ordering};

/// The launcher's switch (`--no-wheel-zoom` turns it off).
pub const FLAG_OFF: &str = "--no-wheel-zoom";
/// Windows' wheel delta of one notch.
pub const NOTCH: i32 = 120;
/// After a view change, further notches are dropped for this long (ms): one spin, one rung.
pub const COOLDOWN_MS: u64 = 250;

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Whether the wheel zooms (the launcher's "Mouse wheel zoom" box).
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// The setting from the command line: on unless `--no-wheel-zoom` is given.
pub fn from_args(args: &[String]) -> bool {
    !args.iter().any(|a| a == FLAG_OFF)
}

/// A rung of the zoom ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Street,
    Rooftop,
    Plan,
}

impl Level {
    /// The rung one step in (`dir` > 0) or out (`dir` < 0) of this one; `None` past either end (or `dir` 0).
    /// `street`: whether the street view is a rung (the organiser's map windows have no street view).
    pub fn step(self, dir: i32, street: bool) -> Option<Level> {
        use Level::*;
        let to = match (self, dir.signum()) {
            (Plan, 1) => Rooftop,
            (Rooftop, 1) if street => Street,
            (Rooftop, -1) => Plan,
            (Street, -1) => Rooftop,
            _ => return None,
        };
        Some(to)
    }
}

/// Turns raw wheel deltas into at most one step at a time: deltas add up to a notch (finer wheels send less than
/// 120), a turn the other way starts again, and after a step the wheel is ignored for [`COOLDOWN_MS`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Notches {
    acc: i32,
    /// When the last step was taken (ms on the caller's clock).
    last: Option<u64>,
}

impl Notches {
    /// A wheel turn of `delta` at time `now` (ms): `Some(1)` (in) / `Some(-1)` (out) when it completes a notch
    /// outside the cooldown, else `None`.
    pub fn turn(&mut self, delta: i32, now: u64) -> Option<i32> {
        if self.cooling(now) {
            self.acc = 0;
            return None;
        }
        if delta.signum() != self.acc.signum() {
            self.acc = 0;
        }
        self.acc += delta;
        if self.acc.abs() < NOTCH {
            return None;
        }
        let dir = self.acc.signum();
        self.acc = 0;
        Some(dir)
    }

    /// Records a step taken at `now` (a view change, or a Fan pixel zoom step before a view change): the
    /// cooldown starts.
    pub fn stepped(&mut self, now: u64) {
        self.last = Some(now);
        self.acc = 0;
    }

    /// Within the cooldown of the last step.
    pub fn cooling(&self, now: u64) -> bool {
        self.last.is_some_and(|t| now < t.saturating_add(COOLDOWN_MS))
    }

    /// Forget a half-turned notch (the wheel went somewhere else).
    pub fn reset(&mut self) {
        self.acc = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_goes_one_rung_each_way() {
        use Level::*;
        assert_eq!(Street.step(-1, true), Some(Rooftop));
        assert_eq!(Rooftop.step(-1, true), Some(Plan));
        assert_eq!(Plan.step(-1, true), None, "nothing past the City Plan");
        assert_eq!(Plan.step(1, true), Some(Rooftop));
        assert_eq!(Rooftop.step(1, true), Some(Street));
        assert_eq!(Street.step(1, true), None, "nothing nearer than the street view");
        // the organiser's map windows: Rooftop <-> City Plan only
        assert_eq!(Rooftop.step(1, false), None);
        assert_eq!(Plan.step(1, false), Some(Rooftop));
        assert_eq!(Rooftop.step(-1, false), Some(Plan));
        // big deltas are still one rung
        assert_eq!(Street.step(-5, true), Some(Rooftop));
        assert_eq!(Street.step(0, true), None);
    }

    #[test]
    fn one_step_per_notch_and_a_cooldown() {
        let mut n = Notches::default();
        assert_eq!(n.turn(NOTCH, 1000), Some(1));
        n.stepped(1000);
        // a fast spin: the next notches inside the cooldown are dropped
        assert_eq!(n.turn(NOTCH, 1040), None);
        assert_eq!(n.turn(NOTCH, 1100), None);
        assert_eq!(n.turn(NOTCH, 1000 + COOLDOWN_MS - 1), None);
        // after it the next notch steps again
        assert_eq!(n.turn(NOTCH, 1000 + COOLDOWN_MS), Some(1));
        n.stepped(1000 + COOLDOWN_MS);
        assert_eq!(n.turn(-NOTCH, 2000), Some(-1));
    }

    #[test]
    fn fine_wheels_add_up_and_a_reversal_starts_again() {
        let mut n = Notches::default();
        assert_eq!(n.turn(40, 0), None);
        assert_eq!(n.turn(40, 1), None);
        assert_eq!(n.turn(40, 2), Some(1));
        assert_eq!(n.turn(80, 3), None);
        // the other way: the 80 in does not count against it
        assert_eq!(n.turn(-80, 4), None);
        assert_eq!(n.turn(-40, 5), Some(-1));
        // a turn not followed by a step leaves no cooldown
        assert!(!n.cooling(6));
        // a double notch in one event is one step
        assert_eq!(n.turn(2 * NOTCH, 7), Some(1));
        n.reset();
        assert_eq!(n.turn(60, 8), None);
    }

    #[test]
    fn the_switch_follows_the_flag() {
        assert!(from_args(&["game.exe".into()]));
        assert!(from_args(&["--wheel-zoom".into()]), "only the off flag counts");
        assert!(!from_args(&["game.exe".into(), FLAG_OFF.into()]));
    }
}
