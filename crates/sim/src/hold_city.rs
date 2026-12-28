// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan "Hold the city" (run 82 z, Fan "up to 8 gangs" step 6; owner answers 2026-11-21, docs/fan_eight_gangs.md
//! section 5): two optional game-end rules, both off by default and Fan only (the Legacy edition never sets them).
//!
//! - **Win ("Hold the city")**: the player wins at a week end when his gang has controlled at least [`SHARE_PCT`] %
//!   of the city's controllable business buildings for [`WEEKS`] week ends in a row.
//! - **Loss ("A rival holds the city")**: the player loses when a rival gang has done the same.
//!
//! The buildings are those `Business_tally_week` 0x669390 counts (every anchor tile of kind 1..10 with a business
//! record, `crate::week::tally_items`); a building is the gang's when its controller is (the tally's "run"
//! count). The denominator is every such building of the city, held or not. Checked in `Week_end` right after the
//! original's `GameEnd_check` 0x666F40, only when that ends nothing: the win first, then the loss. The options and
//! each gang's run of week ends are kept in the save's Fan block ([`fan_records`], tag [`TAG_HOLD_CITY`]); a game
//! with both options off writes no record, so it saves as before.

use crate::gang_slots::MAX_GANGS;
use crate::world::World;

/// The share of the controllable business buildings a gang must hold (owner: fixed 60 %).
pub const SHARE_PCT: i64 = 60;
/// The week ends in a row it must hold them.
pub const WEEKS: u8 = 4;
/// The ending code (`Week_end` report, game `+0x16D0`) of the win (past the original's 1..15).
pub const ENDING_WIN: u8 = 16;
/// The ending code of the loss.
pub const ENDING_LOSS: u8 = 17;
/// The Fan block record.
pub const TAG_HOLD_CITY: u8 = 0x22;

/// The options and the runs of week ends (World field `hold_city`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct HoldCity {
    /// "Hold the city" (win).
    pub win: bool,
    /// "A rival holds the city" (loss).
    pub loss: bool,
    /// Week ends in a row each gang slot held [`SHARE_PCT`] % (saturating).
    pub streak: [u8; MAX_GANGS],
}

impl HoldCity {
    pub fn any(&self) -> bool {
        self.win || self.loss
    }
}

/// Whether `held` of `total` buildings reach the share (`total` 0: never).
pub fn holds(held: i64, total: i64) -> bool {
    total > 0 && held * 100 >= SHARE_PCT * total
}

/// The buildings each gang slot controls, and the city's total.
pub fn counts(w: &World) -> ([i64; MAX_GANGS], i64) {
    let items = crate::week::tally_items(w);
    let mut held = [0i64; MAX_GANGS];
    for &(_, _, run) in &items {
        if let Some(g) = run.map(usize::from).filter(|&g| g < MAX_GANGS) {
            held[g] += 1;
        }
    }
    (held, items.len() as i64)
}

/// The week-end step: updates each gang's run and returns the ending ([`ENDING_WIN`] / [`ENDING_LOSS`]) or 0. `me` is
/// the player's gang slot. Nothing (and no change) with both options off.
pub fn week_end(w: &mut World, me: usize) -> u8 {
    if !w.hold_city.any() {
        return 0;
    }
    let (held, total) = counts(w);
    let n = w.gang_count();
    for g in 0..MAX_GANGS {
        let alive = g < n && crate::week::gang_alive(w, g);
        let s = &mut w.hold_city.streak[g];
        *s = if alive && holds(held[g], total) { s.saturating_add(1) } else { 0 };
    }
    let h = &w.hold_city;
    if h.win && h.streak.get(me).is_some_and(|&s| s >= WEEKS) {
        return ENDING_WIN;
    }
    if h.loss && (0..n).any(|g| g != me && h.streak[g] >= WEEKS) {
        return ENDING_LOSS;
    }
    0
}

/// The Fan block record (`None` with both options off): `u8 flags` (bit 0 win, bit 1 loss), `u8 n`, `n` runs.
pub fn fan_records(w: &World) -> Option<Vec<u8>> {
    let h = &w.hold_city;
    if !h.any() {
        return None;
    }
    let mut d = vec![u8::from(h.win) | u8::from(h.loss) << 1, MAX_GANGS as u8];
    d.extend_from_slice(&h.streak);
    let mut out = vec![TAG_HOLD_CITY];
    out.extend_from_slice(&(d.len() as u32).to_le_bytes());
    out.extend_from_slice(&d);
    Some(out)
}

/// Reads [`fan_records`] from a save's Fan block (other records skipped).
pub fn load_fan_records(w: &mut World, b: &[u8]) {
    let mut p = 0usize;
    while p + 5 <= b.len() {
        let tag = b[p];
        let n = u32::from_le_bytes(b[p + 1..p + 5].try_into().unwrap()) as usize;
        let Some(d) = b.get(p + 5..p + 5 + n) else { return };
        p += 5 + n;
        if tag == TAG_HOLD_CITY && d.len() >= 2 {
            let mut h = HoldCity { win: d[0] & 1 != 0, loss: d[0] & 2 != 0, ..HoldCity::default() };
            for (k, &s) in d[2..].iter().take(usize::from(d[1]).min(MAX_GANGS)).enumerate() {
                h.streak[k] = s;
            }
            w.hold_city = h;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_rule() {
        assert!(holds(60, 100) && holds(3, 5) && !holds(59, 100) && !holds(0, 0));
    }
}
