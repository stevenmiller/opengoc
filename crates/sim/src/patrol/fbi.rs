// SPDX-License-Identifier: GPL-3.0-or-later
//! The FBI's side (docs/systems/patrols.md, "FBI"): agents (type 0x13, `Person13_tick` 0x425A90) run the
//! policeman's goal engine with their own copies (`Fbi_pick_target` 0x428E70, scans 0x4281C0 / 0x4284B0, consider
//! 0x428060); leaders (type 0x14, `Person14_tick` 0x5815C0) run their orders and squads like detectives. The
//! differences that matter are here.

use crate::rng::GameRng;

/// `Fbi_start_arrest_team` 0x4F6ED0 (FBI weekly, for a solved FBI event; `this` = the FBI, argument = the
/// event): a random agent of the pool `+0xD8` (`rand() % count`; the list is walked from the nearer end, which
/// names the same agent) becomes a leader (type 0x14, `Person14_ctor`, copied by 0x585A80, added to `+0xB8`)
/// with a raid order (type 0x15, run flag) on the event's tile and `+0xBC` = the event; then up to **7** more
/// random agents (`rand() % count` each, the draw made before the count test, so 1 + 1 + 7 draws with a big
/// pool) join his squad `+0x94` (`+0x88` = the leader). Every hood (0x1A..0x1F) standing on the event's tile is
/// flagged wanted (0x40). The leader gets a new car (type 0x0C/0x0D class `0x60FCA0`, model 0x11, FBI car list
/// `+0x158`). Returns the indices into the pool **as it is when each one is taken** (leader first), `None` when
/// the pool is empty (no draw).
pub fn arrest_team(rng: &mut GameRng, pool_len: usize) -> Option<(usize, Vec<usize>)> {
    if pool_len == 0 {
        return None;
    }
    let mut n = pool_len as i32;
    let leader = (rng.next() % n) as usize;
    n -= 1;
    let mut members = Vec::new();
    let mut pick = if n > 0 { Some((rng.next() % n) as usize) } else { None };
    while let Some(k) = pick {
        if members.len() >= 7 {
            break;
        }
        members.push(k);
        n -= 1;
        pick = if n > 0 { Some((rng.next() % n) as usize) } else { None };
    }
    Some((leader, members))
}

/// The FBI leader's patrol order (0x5815C0, type 0xE): no "grid empty" test and no random wait — with the squad
/// not ready a stop goal of mode 1 (until released); ready: the next point `Fbi_pick_point` 0x585860 (the same
/// code as the police's [`super::point::pick_point`]) and `Leader_go` 0x5821A0. Done (bit 0): the next queued
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderPatrol {
    Finished,
    Next,
    WaitForSquad,
    Idle,
}

pub fn leader_patrol_step(done: bool, phase: u32, squad_ready: bool) -> LeaderPatrol {
    if done {
        LeaderPatrol::Finished
    } else if phase != 0 {
        LeaderPatrol::Idle
    } else if squad_ready {
        LeaderPatrol::Next
    } else {
        LeaderPatrol::WaitForSquad
    }
}

/// The FBI leader's investigation order (type 0x21, 0x5844A0) — no random numbers, unlike the detective's:
/// - done: a stop goal of 12000 ticks;
/// - without an event (`+0xBC`): done;
/// - phase 0: to the event's tile (0x609CF0 must let him enter, else done); a street tile → phase 2 with witness
///   index `+0x20` = 0 at once; a building → the order's timer `+0x08` = game `+0x1B18` and phase 1;
/// - phase 1: the timer runs down by the game speed; then phase 2 — no witnesses: done; else to the home tile
///   (`+0x3E`, `+0x3F`) of witness `+0x20`, index + 1;
/// - phase 2: while the timer is > 0 it runs down; then the next witness's home, or done after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderInvestigate {
    Done,
    /// Go to the home of this witness (index).
    Witness(u8),
    Wait,
}

pub fn leader_investigate_phase2(timer: &mut i16, speed: u8, index: &mut u8, witnesses: u8) -> LeaderInvestigate {
    if *timer >= 1 {
        *timer = timer.wrapping_sub(i16::from(speed));
        return LeaderInvestigate::Wait;
    }
    if *index < witnesses {
        let k = *index;
        *index += 1;
        LeaderInvestigate::Witness(k)
    } else {
        LeaderInvestigate::Done
    }
}

/// `Fbi_agent_cool_down` 0x429750 (virtual `+0xFC` of agents; the leader's 0x587190 also runs it on his squad):
/// for each gang g the 4-bit counter at `+0x90` bits `8 + 4g` is set to 10 when bits g and g + 4 are both set,
/// else counts down to 0; then bits 0–3 are copied to bits 4–7 and cleared. Decided run 48 b: bits 0–3 are set by
/// 0x429690 every 32 ticks when the agent stands in gang g's territory (`officer::fbi_territory_bits`), so the
/// counter is 10 after two checks in a row inside gang g's area and runs down outside it.
pub fn cool_down(bits_90: u32) -> u32 {
    let mut v = bits_90;
    for g in 0..4 {
        let shift = 8 + 4 * g;
        let counter = (v >> shift) & 0xF;
        if v & (1 << g) != 0 && v & (0x10 << g) != 0 {
            v = (v & !(0xF << shift)) | (0xA << shift);
        } else if counter != 0 {
            v = (v & !(0xF << shift)) | ((counter - 1) << shift);
        }
    }
    v = (v & !0xF0) | ((v & 0xF) << 4);
    v & !0xF
}
