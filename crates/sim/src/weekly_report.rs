// SPDX-License-Identifier: GPL-3.0-or-later
//! Weekly statistics: city heat map normalisation and power shares (`Week_end` 0x65FA00, `PowerShare_week`
//! 0x6608E0), the "most wanted" list (`MostWanted_week` 0x5C4C20) and the 8-week history graph
//! (`History_week` 0x43B370). See docs/systems/weekly_report.md.

/// Block values `+0x76` (i16) scaled to 0..255 into the byte `+0x74` (start of `Week_end`): `v × 255 / max`, max over
/// all blocks (at least 0); all bytes are 0 when the maximum is 0. C division, so negative values give negative
/// results, stored as a byte.
pub fn normalise_blocks(values: &[i16]) -> Vec<u8> {
    let max = values.iter().map(|&v| i32::from(v)).fold(0, i32::max);
    values
        .iter()
        .map(|&v| if max == 0 { 0 } else { (i32::from(v) * 255 / max) as u8 })
        .collect()
}

/// What 0x6608E0 reads of one gang (a gang that is missing or out of the game counts as `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerInputs {
    /// `+0x514` cash.
    pub cash: i32,
    /// People in the gang (0x6D8B80: boss, advisors and the counts of the member lists).
    pub people: i32,
    /// Set bits of the gang's territory grid `+0x54C` (`BitGrid_count` 0x4125C0: one bit per block in the
    /// gang's territory, the grid `actions::in_area` / 0x6096B0 tests and the election shares count).
    pub grid_bits: i32,
}

/// One gang's power: `cash / 1000` (truncating; 20 000 from a cash of 20 000 000 on) + people + grid bits / 3.
pub fn power(p: &PowerInputs) -> i64 {
    let cash = if p.cash < 20_000_000 { i64::from(p.cash / 1000) } else { 20_000 };
    cash + i64::from(p.people) + i64::from(p.grid_bits / 3)
}

/// Shares in percent written to game `+0x2598` (u32 ×4, the low half of each i64): `power × 100 / total`,
/// total forced to 1 when it is not positive (so shares can exceed 100 or be negative).
pub fn power_shares<const N: usize>(gangs: [Option<PowerInputs>; N]) -> [i32; N] {
    power_shares_of(&gangs).try_into().unwrap()
}

/// [`power_shares`] over any number of gang slots (run 82 y).
pub fn power_shares_of(gangs: &[Option<PowerInputs>]) -> Vec<i32> {
    let mut total: i64 = gangs.iter().flatten().map(power).sum();
    if total <= 0 {
        total = 1;
    }
    gangs.iter().map(|g| g.map_or(0, |p| (power(&p) * 100 / total) as i32)).collect()
}

/// The six most suspicious people (game `+0x1E4`, count `+0x2EE4`), rebuilt every week. `T` identifies a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MostWanted<T> {
    pub slots: [Option<(T, i16)>; 6],
    pub count: usize,
}

impl<T: Clone> Default for MostWanted<T> {
    fn default() -> Self {
        MostWanted { slots: Default::default(), count: 0 }
    }
}

impl<T: Clone> MostWanted<T> {
    /// 0x5C52E0: offers a person with suspicion `s` (i16 `+0x7C`); `excluded` = flag 0x80 of `+0x84`. Only
    /// `s > 9` counts. The list stays sorted by suspicion, high first; equal values keep the earlier one first.
    pub fn offer(&mut self, who: T, s: i16, excluded: bool) {
        if s <= 9 || excluded {
            return;
        }
        let lower = |e: &Option<(T, i16)>| e.as_ref().is_some_and(|(_, v)| *v < s);
        if self.count == 0 {
            self.slots[0] = Some((who, s));
            self.count = 1;
        } else if self.count == 6 {
            if lower(&self.slots[5]) {
                let i = self.slots.iter().position(lower).unwrap_or(5);
                self.slots[i..].rotate_right(1);
                self.slots[i] = Some((who, s));
            }
        } else {
            let i = self.slots[..self.count].iter().position(lower).unwrap_or(self.count);
            self.slots[i..].rotate_right(1);
            self.slots[i] = Some((who, s));
            self.count += 1;
        }
    }
}

/// One gang's column of a week in the history (0x18 bytes at report `+0x20 + 0x60·week + 0x18·gang`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HistoryRow {
    /// Net worth (0x6DD2A0).
    pub net_worth: i32,
    /// Blocks with byte `+0x6A + gang` set.
    pub blocks: i32,
    /// Gang `+0x528` minus one for each advisor (`+0x488`, `+0x48C`) present.
    pub hoods: i32,
    /// 0x43B990: average (C division) of byte `+0x9C` over the gang's people = the average **loyalty**
    /// (person `+0x9C`, `formats::save::objects::person`; lists `+0x13C`, `+0x15C`, the lieutenants `+0xFC` and each
    /// lieutenant's hoods `+0x1A0`).
    pub f_0c: i32,
    /// Gang `+0x834`.
    pub f_10: i32,
    /// Gang suspicion (i16 `+0x7C`).
    pub suspicion: i32,
}

/// The bytes per week of the report's history block (report `+0x20`): 0x18 per gang slot of the save's per-gang
/// width (`formats::save::gang_width_of`: 0x60 in a game of up to four gangs, the original's; 0xC0 for 5..8 gangs,
/// run 82 z: a 5- or 6-gang game wrote 5 or 6 columns that its save's reader, 8 wide, could not read back).
pub const fn history_stride(gangs: usize) -> usize {
    0x18 * formats::save::gang_width_of(gangs)
}

/// The weekly history of `g_last_week_report` 0x7C0038: 8 weeks (`+0x20`, 0x300 bytes), count `+0x320`, and
/// `+0x324` = number of blocks with `+0x64` in 1..=18 when the history was first written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct History {
    /// `[week][gang slot]` ([`crate::gang_slots::MAX_GANGS`] wide since run 82 y; the report keeps
    /// `World::gang_bytes` columns per week, [`history_stride`]).
    pub weeks: [[HistoryRow; crate::gang_slots::MAX_GANGS]; 8],
    pub count: i32,
    pub f_324: i32,
}

impl History {
    /// 0x43B370. `rows[g]` = the new column of gang `g` (`None` = no gang: all zero); `gone[g]` = gang `g`'s flags
    /// `+0x24 & 0x38000000 == 0x10000000` (its column is then cleared in all 8 weeks, keyed by gang `+0xF8`);
    /// `blocks_1_18` = blocks with `+0x64` in 1..=18.
    pub fn push_week<const N: usize>(&mut self, rows: [Option<HistoryRow>; N], gone: [Option<usize>; N], blocks_1_18: i32) {
        self.push_week_of(&rows, &gone, blocks_1_18)
    }

    /// [`History::push_week`] over any number of gang slots (run 82 y).
    pub fn push_week_of(&mut self, rows: &[Option<HistoryRow>], gone: &[Option<usize>], blocks_1_18: i32) {
        let mut slot = self.count;
        if slot == 8 {
            slot = 7;
            self.weeks.rotate_left(1);
        }
        let w = &mut self.weeks[slot as usize];
        for (g, r) in rows.iter().enumerate().take(crate::gang_slots::MAX_GANGS) {
            w[g] = r.unwrap_or_default();
        }
        if self.f_324 == 0 {
            self.f_324 = blocks_1_18;
        }
        if self.count < 8 {
            self.count += 1;
        }
        for &idx in gone.iter().flatten() {
            if idx < rows.len().max(4) {
                for week in self.weeks.iter_mut() {
                    week[idx] = HistoryRow::default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_map() {
        assert_eq!(normalise_blocks(&[0, 10, 20, -4]), vec![0, 127, 255, (-51i32) as u8]);
        assert_eq!(normalise_blocks(&[0, -3]), vec![0, 0]);
    }

    #[test]
    fn power_shares_golden() {
        // Golden values: the original 0x6608E0 run in the emulator on the same gangs (docs/systems/weekly_report.md).
        let g = |cash, people, grid_bits| Some(PowerInputs { cash, people, grid_bits });
        assert_eq!(power_shares([g(5_000_000, 5, 12), g(-2500, 1, 0), None, g(30_000_000, 1, 0)]), [20, 0, 0, 79]);
        assert_eq!(power_shares([g(0, 1, 0), None, g(-5000, 1, 0), g(0, 1, 0)]), [100, 0, -400, 100]);
        assert_eq!(power_shares([g(19_999_999, 3, 6), g(1000, 10, 32), g(999, 1, 0), g(20_000_000, 1, 0)]), [49, 0, 0, 49]);
    }

    #[test]
    fn most_wanted() {
        let mut m = MostWanted::default();
        for (who, s) in [(1, 50), (2, 9), (3, 80), (4, 50), (5, 20), (6, 30), (7, 10), (8, 60), (9, 10)] {
            m.offer(who, s, false);
        }
        m.offer(10, 99, true);
        let ids: Vec<i32> = m.slots.iter().map(|e| e.unwrap().0).collect();
        assert_eq!(ids, vec![3, 8, 1, 4, 6, 5]);
        assert_eq!(m.count, 6);
    }

    #[test]
    fn history_rolls_after_8_weeks() {
        let mut h = History::default();
        for k in 0..10 {
            let r = HistoryRow { net_worth: k, ..Default::default() };
            h.push_week([Some(r), None, Some(r), Some(r)], [None; 4], 5);
        }
        assert_eq!(h.count, 8);
        assert_eq!(h.weeks[0][0].net_worth, 2);
        assert_eq!(h.weeks[7][0].net_worth, 9);
        assert_eq!(h.f_324, 5);
        h.push_week([None; 4], [None, None, Some(2), None], 0);
        assert!(h.weeks.iter().all(|w| w[2] == HistoryRow::default()));
        assert_eq!(h.weeks[6][0].net_worth, 9);
    }
}
