// SPDX-License-Identifier: GPL-3.0-or-later
//! The detective's order steps (`Person12_tick` 0x743CE0 → by the order type `+0x10`; FBI leaders 0x5815C0 the
//! same with their own copies) — the parts that draw random numbers or decide something. Each step runs while
//! the detective has no goal left (the goal engine runs first); the order's phase is bits 10–14 of `+0x0C`, bit 0
//! = done. docs/systems/patrols.md, "Detective orders".

use crate::rng::GameRng;

/// Order types of detectives / FBI leaders (`0x745860` turns an order template into a queued order; the tick
/// dispatches on the same values).
pub mod order {
    /// Go to a place (0x747460).
    pub const GOTO: u8 = 0x00;
    /// Go and wait there (0x747A30; arrived: a stop goal of 12000 ticks).
    pub const WAIT: u8 = 0x01;
    /// Patrol the blocks of the order's bit grid `+0x28` (0x7476E0, [`super::patrol_step`]).
    pub const PATROL: u8 = 0x0E;
    /// Return to the station (0x747540; the template takes the station position police `+0xEE8`).
    pub const STATION: u8 = 0x10;
    /// Raid a building and arrest every gang hood there (0x7477D0, [`super::raid_step`]).
    pub const RAID: u8 = 0x15;
    /// Kill / chase a person (0x747B30; given to the squad when a stopped hood resists).
    pub const CHASE: u8 = 0x1A;
    /// Guard / gather at a place (0x747290: waits until a squad member reaches the place, else a 12000-tick stop).
    pub const GATHER: u8 = 0x1E;
    /// Escort a prisoner to the station (0x746950).
    pub const ESCORT: u8 = 0x20;
    /// Investigate the event `+0xC0` (0x747080, [`super::investigate_step`]).
    pub const INVESTIGATE: u8 = 0x21;
    /// Remove a body (0x747620, [`super::body_wait`]).
    pub const BODY: u8 = 0x22;
    /// Escort to court (0x23): the tick does nothing for it.
    pub const COURT: u8 = 0x23;
}

/// One step of the patrol order (0x7476E0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatrolStep {
    /// The grid has no bit left (`BitGrid_count` 0x4125C0 = 0) or the order was done: it is deleted, the next
    /// queued order (0x5691A0) becomes current, the squad is told (virtual `+0xC8`), the next goal starts.
    Finished,
    /// Phase 0, the squad is ready (virtual `+0xD0`, 0x744FE0: every member without order or standing, i.e. a
    /// head goal "stop" with mode 1, or a tail goal whose sub-goal is such a stop, or a kind-12 goal): the
    /// order's target becomes `Patrol_pick_point` and the detective sets off ([`super::point::drives`]). The phase
    /// stays 0, so the next idle tick picks the next point.
    Next,
    /// Phase 0, the squad is not ready: a stop goal of `0x30 + (rand() & 0x3F)` ticks (1 draw).
    Wait(i16),
    /// Phase ≠ 0: nothing.
    Idle,
}

pub fn patrol_step(rng: &mut GameRng, grid_count: u32, done: bool, phase: u32, squad_ready: bool) -> PatrolStep {
    if grid_count == 0 || done {
        return PatrolStep::Finished;
    }
    if phase != 0 {
        return PatrolStep::Idle;
    }
    if squad_ready {
        PatrolStep::Next
    } else {
        PatrolStep::Wait((rng.next() & 0x3F) as i16 + 0x30)
    }
}

/// The first step of the investigation order (0x747080, phase 0 with a ready squad): `rand() % 3` —
/// 0: done at once; 1: go to the crime's tile (event `+0x00`), when 0x609CF0 lets him enter, else done;
/// 2: go to the home tile (`+0x3E`, `+0x3F`, sub-tile 0x30, 0x30) of a random witness (`rand() % count`, a second
/// draw; done when the event has no witness). Phase 1 (arrived): a stop goal of the order's `+0x08` ticks and
/// phase 2; phase 2: back to the station (police `+0xEE8`) and done. When done: at the station → a stop goal
/// (mode 1, waits for new orders), else walk / drive to the station. Without an event (`+0xC0` = 0) the order is
/// done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Investigate {
    Done,
    CrimeScene,
    /// Index of the witness whose home he visits.
    Witness(u8),
}

pub fn investigate_step(rng: &mut GameRng, witnesses: u8) -> Investigate {
    match rng.next() % 3 {
        0 => Investigate::Done,
        1 => Investigate::CrimeScene,
        _ if witnesses == 0 => Investigate::Done,
        _ => Investigate::Witness((rng.next() % i32::from(witnesses)) as u8),
    }
}

/// The body-removal order (0x747620), phase 1: a stop goal of `order +0x08 + rand() % 100` ticks, the squad is
/// told, the order is done (1 draw). Phase 0 sets off to the body (`Detective_go`) and enters phase 1.
pub fn body_wait(rng: &mut GameRng, base: i16) -> i16 {
    base.wrapping_add((rng.next() % 100) as i16)
}

/// The raid order (0x7477D0). Phase 0 (squad ready): when the target building can be entered (0x609CF0) the
/// detective sets off (`Detective_go`, keeping the order's target) and enters phase 1, else the order is done.
/// Phase 1 (squad ready again, i.e. arrived): enterable → phase 3, the "raid" speech (virtual `+0x88(5, 3, 0x17)`),
/// virtual `+0x8C` on the target tile and a sound; else done. Phase 3: the order's counter `+0x08` runs down by
/// the game speed; at ≤ 0 the order is done and `Detective_arrest_at_tile` 0x748C20 arrests every gang hood on
/// the target tile (crime_events.md). Done (bit 0) with a ready squad: the next queued order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaidStep {
    Wait,
    ArrestNow,
}

pub fn raid_step(counter: &mut i16, speed: u8) -> RaidStep {
    if *counter < 1 {
        RaidStep::ArrestNow
    } else {
        *counter = counter.wrapping_sub(i16::from(speed));
        RaidStep::Wait
    }
}
