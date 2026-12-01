// SPDX-License-Identifier: GPL-3.0-or-later
//! Economy (docs/systems/economy.md).

use crate::rng::GameRng;

/// The fields of one business type record (`economics.txt`, 0x84 bytes, array at economy `+0x48`) that the
/// weekly city-capacity drift reads and writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CapacityDrift {
    /// `+0x53` (i8): drift momentum. Starts at 0 in a new game (not in the text file); saved in chunk 1.
    pub trend: i8,
    /// `+0x54` (i8): this week's drift value (`trend` + random); kept for display / the next save only.
    pub last: i8,
    /// `+0x58` CC: city capacity.
    pub capacity: i32,
    /// `+0x5C` CC Min (only used for the step size: the capacity is **not** clamped to min..max).
    pub capacity_min: i32,
    /// `+0x60` CC Max (as above).
    pub capacity_max: i32,
}

/// Group slots whose records drift every week, in the order the game processes them (`0x46EE80`): code slots
/// 0 commercial, 1 industrial, 3 warehouse (file id 4), 7 interactive residential. Slots 2 (empty land),
/// 4 (residential, file id 3), 5 (charity) and 6 (municipal) never change.
pub const DRIFTING_SLOTS: [usize; 4] = [0, 1, 3, 7];

/// The amount the capacity moves per week: 1 % of the middle of CC Min..CC Max, rounded up for positive values
/// (`((min + max) >> 1) + 99) / 100`, arithmetic shift, C division; 32-bit wrapping as in the original).
pub fn capacity_step(capacity_min: i32, capacity_max: i32) -> i32 {
    (capacity_min.wrapping_add(capacity_max) >> 1).wrapping_add(99) / 100
}

/// One record's weekly drift (one `rand()` call).
///
/// `last = trend + (rand() % 101 - 50)` in 8-bit arithmetic; if `last < 0` the capacity **rises** by the step
/// and the trend goes down by 1; if `last > 0` the capacity falls and the trend goes up; 0 changes nothing.
/// The trend therefore keeps growing in one direction until it wraps around at -128 / 127 (i8 overflow, as coded).
pub fn weekly_capacity_drift(rec: &mut CapacityDrift, rng: &mut GameRng) {
    let step = capacity_step(rec.capacity_min, rec.capacity_max);
    let r = rng.next() % 101; // 0..=100
    let delta = (r as u8).wrapping_sub(50) as i8;
    let last = rec.trend.wrapping_add(delta);
    rec.last = last;
    if last < 0 {
        rec.capacity = rec.capacity.wrapping_add(step);
        rec.trend = rec.trend.wrapping_sub(1);
    } else if last > 0 {
        rec.capacity = rec.capacity.wrapping_sub(step);
        rec.trend = rec.trend.wrapping_add(1);
    }
}

/// The whole weekly step (`Economy_week_drift` 0x46EE80, `this` = economy object game `+0x998`): every record
/// of the slots in [`DRIFTING_SLOTS`], slot by slot, records in array order. `first[s]` / `count[s]` are the
/// economy's `+0x24 + 4s` / `+0x04 + 4s`. A slot with `count <= 0` is skipped.
pub fn weekly_drift_all(
    records: &mut [CapacityDrift],
    first: &[i32; 8],
    count: &[i32; 8],
    rng: &mut GameRng,
) {
    for &s in &DRIFTING_SLOTS {
        let start = first[s];
        for i in 0..count[s].max(0) {
            weekly_capacity_drift(&mut records[(start + i) as usize], rng);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_rounding() {
        assert_eq!(capacity_step(800, 1200), 10);
        assert_eq!(capacity_step(0, 0), 0);
        assert_eq!(capacity_step(0, 2), 1);
        assert_eq!(capacity_step(30_000, 70_001), 500);
        // negative values: C division truncates toward zero
        assert_eq!(capacity_step(-1000, -3000), -19);
    }

    #[test]
    fn single_record_directions() {
        // rand() after srand(1) = 41 -> 41 % 101 - 50 = -9
        let mut rng = GameRng::new(1);
        let mut r = CapacityDrift { trend: 0, last: 0, capacity: 1000, capacity_min: 800, capacity_max: 1200 };
        weekly_capacity_drift(&mut r, &mut rng);
        assert_eq!(r, CapacityDrift { trend: -1, last: -9, capacity: 1010, ..r });
        // next rand() = 18467 -> 18467 % 101 = 85 -> +35; -1 + 35 = 34 > 0
        weekly_capacity_drift(&mut r, &mut rng);
        assert_eq!((r.trend, r.last, r.capacity), (0, 34, 1000));
    }

    /// Golden values: the original `0x46EE80` run in the emulator (EmuCall oracle mode) on fabricated records
    /// with the RNG seed 0x9008E4 = 12345 (see docs/systems/economy.md, "Verified").
    #[test]
    fn matches_the_original() {
        let rec = |trend: i8, capacity: i32, min: i32, max: i32| CapacityDrift {
            trend,
            last: 0,
            capacity,
            capacity_min: min,
            capacity_max: max,
        };
        let mut recs = [
            rec(0, 1000, 800, 1200),
            rec(127, 500, 0, 0),
            rec(-5, 50_000, 30_000, 70_001),
            rec(-128, -100, -1000, -3000),
            rec(3, 7, 1, 2),
            rec(9, 123, 0, 0), // slot 2: never touched
        ];
        let mut first = [0; 8];
        let mut count = [0; 8];
        (first[0], count[0]) = (0, 2);
        (first[1], count[1]) = (2, 1);
        (first[3], count[3]) = (3, 1);
        (first[7], count[7]) = (4, 1);
        (first[2], count[2]) = (5, 1);
        let mut rng = GameRng::new(12345);
        weekly_drift_all(&mut recs, &first, &count, &mut rng);
        let got: Vec<(i8, i8, i32)> = recs.iter().map(|r| (r.trend, r.last, r.capacity)).collect();
        assert_eq!(got, GOLDEN);
        assert_eq!(rng.seed, GOLDEN_SEED);
    }

    const GOLDEN: [(i8, i8, i32); 6] =
        [(-1, -41, 1010), (126, -104, 500), (-6, -15, 50_500), (-127, 84, -81), (4, 24, 6), (9, 0, 123)];
    const GOLDEN_SEED: u32 = (-1_765_508_516i32) as u32;
}
