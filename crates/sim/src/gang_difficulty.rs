// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan edition: a difficulty per rival gang (run 81 f, docs/fan_gang_difficulty.md; ROADMAP item 6).
//!
//! The original has one difficulty, the Opponents choice of Game Options (game `+0x25BD`: 0 Passive, 1 Normal,
//! 2 Aggressive, 3 Random). For a computer gang it decides:
//! - its personality row at the gang's construction (`Gang_ctor` 0x6CAB20, one `rand()` per gang:
//!   [`crate::succession::gang_profile`]) — new city and the successor / breakaway gangs of `Gang_succession`;
//! - how many hiring candidates it keeps and whether it hires on (`Gang_ai_hire` 0x6D7080,
//!   [`crate::gang_ai::candidates_kept`]), whether it plans more recruiting and how many Recruit orders it keeps
//!   (0x6D4690, [`crate::gang_ai::may_recruit_more`], [`crate::gang_ai::recruit_orders_kept`]);
//! - its week's allowance `+0x518` (`Gang_week_update` 0x6CFB30, [`crate::gang_week::close_books`]) and the F.B.I.
//!   suspicion multiplier (`FbiSuspicion_week` 0x4F5860, [`crate::police::fbi_suspicion_increase`]).
//!
//! The Fan edition lets the player give each rival gang its own value; [`FOLLOW`] (the default) keeps the game's.
//! The list is per gang slot ([`World::gang_difficulty`], any length: slots past its end follow the game), so it
//! grows with more gangs. Everything else that reads `+0x25BD` (the mayor's, police chief's, Person18's and
//! policemen's attitudes to the human gang, the F.B.I. agents, the HQ distance, the street groups) is about the
//! city or the player and keeps the game's value.
//!
//! The draws do not change: the new city still makes one `rand()` per gang slot in slot order, only the row range
//! of that draw is the gang's own, so a game where every gang follows the game's difficulty draws and plays exactly
//! as before (and as the Legacy edition). Kept in the save's Fan block ([`TAG`]) when any gang has its own value;
//! the Legacy edition does not load it (the personality bytes are in the gang objects anyway).

use crate::gang_ai::Opponents;
use crate::police::Difficulty;
use crate::world::World;
use std::sync::atomic::{AtomicBool, Ordering};

/// "Follow the game's difficulty" in a per-gang list.
pub const FOLLOW: u8 = 0xFF;

/// Fan block record tag of the per-gang list.
pub const TAG: u8 = 0x20;

static ENABLED: AtomicBool = AtomicBool::new(false);

/// The Fan rule's switch: the menu offers the choice and saves' records are read only with it on (off by default,
/// as in the Legacy edition and the tests). The simulation reads only the World's list, which is empty unless the
/// Fan menu or a Fan save filled it.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The difficulty byte (0..=3) for gang `slot` from a per-slot list and the game's byte.
pub fn level_in(list: &[u8], slot: usize, game: u8) -> u8 {
    match list.get(slot) {
        Some(&b) if b <= 3 => b,
        _ => game,
    }
}

/// The difficulty byte (game `+0x25BD` values) gang `slot` plays at.
pub fn level(w: &World, slot: usize) -> u8 {
    level_in(&w.gang_difficulty, slot, crate::week::difficulty_byte(w))
}

/// [`level`] as the AI's `Opponents`.
pub fn opponents(w: &World, slot: usize) -> Opponents {
    Opponents::from_byte(level(w, slot))
}

/// [`level`] as `police::Difficulty` (3 Random acts as Normal, as `crate::week::difficulty`).
pub fn difficulty(w: &World, slot: usize) -> Difficulty {
    match level(w, slot) {
        0 => Difficulty::Easy,
        2 => Difficulty::Hard,
        _ => Difficulty::Normal,
    }
}

/// The per-slot list of a single-player new game from the menu's per-rival choices (`None` = follow the game):
/// the rivals are the slots other than `local`, in ascending order (0x46B7C0 makes every slot but the human's AI).
/// Empty when every rival follows the game (the list a Legacy game has).
pub fn slots_from_rivals(rivals: &[Option<u8>], local: usize, slots: usize) -> Vec<u8> {
    if rivals.iter().all(|r| r.is_none_or(|b| b > 3)) {
        return Vec::new();
    }
    let mut it = rivals.iter();
    (0..slots).map(|s| if s == local { FOLLOW } else { it.next().copied().flatten().filter(|&b| b <= 3).unwrap_or(FOLLOW) }).collect()
}

/// The menu's per-rival choices from a per-slot list (inverse of [`slots_from_rivals`]), `rivals` long.
pub fn rivals_from_slots(list: &[u8], local: usize, slots: usize, rivals: usize) -> Vec<Option<u8>> {
    let mut out: Vec<Option<u8>> = (0..slots).filter(|&s| s != local).map(|s| list.get(s).copied().filter(|&b| b <= 3)).collect();
    out.resize(rivals, None);
    out
}

/// The Fan block record (`{u8 tag, u32 len, data}`; data: one byte per gang slot, [`FOLLOW`] or 0..=3), `None`
/// when every gang follows the game (such a game saves as before).
pub fn fan_records(w: &World) -> Option<Vec<u8>> {
    if w.gang_difficulty.iter().all(|&b| b > 3) {
        return None;
    }
    let mut out = vec![TAG];
    out.extend_from_slice(&(w.gang_difficulty.len() as u32).to_le_bytes());
    out.extend_from_slice(&w.gang_difficulty);
    Some(out)
}

/// Reads the per-gang record of a save's Fan block (other records skipped). Only with the rule on: the Legacy
/// edition loading a Fan save keeps the game's difficulty for every gang.
pub fn load_fan_records(w: &mut World, b: &[u8]) {
    if !enabled() {
        return;
    }
    let mut p = 0usize;
    while p + 5 <= b.len() {
        let tag = b[p];
        let n = u32::from_le_bytes(b[p + 1..p + 5].try_into().unwrap()) as usize;
        let Some(d) = b.get(p + 5..p + 5 + n) else { return };
        p += 5 + n;
        if tag == TAG {
            w.gang_difficulty = d.iter().map(|&v| if v <= 3 { v } else { FOLLOW }).collect();
        }
    }
}

/// The name of a difficulty byte (the Opponents buttons' texts).
pub fn name(b: u8) -> &'static str {
    match b {
        0 => "Passive",
        1 => "Normal",
        2 => "Aggressive",
        _ => "Random",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_lists() {
        assert_eq!(level_in(&[], 2, 1), 1);
        assert_eq!(level_in(&[FOLLOW, 0, FOLLOW, 2], 1, 3), 0);
        assert_eq!(level_in(&[FOLLOW, 0, FOLLOW, 2], 2, 3), 3);
        assert_eq!(level_in(&[FOLLOW, 0, FOLLOW, 2], 7, 3), 3);
        assert_eq!(slots_from_rivals(&[None, None, None], 0, 4), Vec::<u8>::new());
        assert_eq!(slots_from_rivals(&[Some(2), None, Some(0)], 0, 4), vec![FOLLOW, 2, FOLLOW, 0]);
        assert_eq!(slots_from_rivals(&[Some(3)], 2, 4), vec![3, FOLLOW, FOLLOW, FOLLOW]);
        // up to 8 gangs: seven rivals
        let r = [Some(0), None, None, None, None, None, Some(2)];
        let s = slots_from_rivals(&r, 0, 8);
        assert_eq!(s, vec![FOLLOW, 0, FOLLOW, FOLLOW, FOLLOW, FOLLOW, FOLLOW, 2]);
        assert_eq!(rivals_from_slots(&s, 0, 8, 7), r.to_vec());
        assert_eq!(rivals_from_slots(&[], 0, 4, 3), vec![None, None, None]);
    }
}
