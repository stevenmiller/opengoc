// SPDX-License-Identifier: GPL-3.0-or-later
//! Weekly population upkeep (docs/systems/population.md): new civilians (`Week_end` 0x65FA00), replacement of the
//! type-0x24 objects (0x6633F0), the walk-about "junction" objects (0x624550) and the hood attribute rolls of
//! `Population_week` 0x661160.

use crate::rng::GameRng;

/// Civilians created at the end of a week: `g_const_civilians` (0x902770, Constants.txt line 4, 2000 in the
/// shipped file) minus the length of game list `+0x04` (count `+0x10`); none if not positive. Each one is a new
/// `Civilian` (0x5D1D20) initialised by its vtable `+0x0C` (0x5D1FB0, draws random numbers) and appended to list
/// `+0x04` (0x434660, only if not already in it).
pub fn civilians_to_create(target: i32, current: i32) -> i32 {
    (target - current).max(0)
}

/// Placement of one junction object (list game `+0xC4`, 0x34 bytes) made each week by 0x624550.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JunctionPlacement {
    /// Tile (x 0..199, y 0..159); the junction gets sub-tile bytes 0x30, 0x30 (Pos ctor 0x606340).
    pub tile: (i16, i16),
    /// `+0x24`, `+0x28`: ±1 each.
    pub dir: (i32, i32),
    /// Sub-tile bytes (`Pos +4, +5`) of the two child markers `+0x2C` and `+0x30` (same tile).
    pub marker_a: (u8, u8),
    pub marker_b: (u8, u8),
}

impl JunctionPlacement {
    /// Index into the two 9-byte tables game `+0x948` (→ byte `+0x0E`) and `+0x951` (→ byte `+0x10`) that the
    /// junction and both markers copy: `(dx + 1) × 3 + (dy + 1)`.
    pub fn table_index(&self) -> usize {
        ((self.dir.0 + 1) * 3 + (self.dir.1 + 1)) as usize
    }
}

/// 0x624550: eight draws of the game RNG: tile x and y, the two directions, then four for the markers' sub-tile bytes.
pub fn place_junction(rng: &mut GameRng) -> JunctionPlacement {
    place_junction_in(crate::map_size::MapSize::FIXED, rng)
}

/// [`place_junction`] on the rule size `rule` (run 82 f: the same draws; the moduli are a Fan large city's tiles,
/// 200 / 160 otherwise).
pub fn place_junction_in(rule: crate::map_size::MapSize, rng: &mut GameRng) -> JunctionPlacement {
    let x = (rng.next() % rule.tiles_w() as i32) as i16;
    let y = (rng.next() % rule.tiles_h() as i32) as i16;
    let sign = |r: i32| if r & 1 == 0 { -1 } else { 1 };
    let dx = sign(rng.next());
    let dy = sign(rng.next());
    // the three kinds of sub-tile byte
    let low = |r: i32| (40 - r % 14) as u8; // 27..40
    let mid = |r: i32| ((r & 7) + 44) as u8; // 44..51
    let high = |r: i32| (r % 14 + 56) as u8; // 56..69
    let (r3, r4, r5, r6) = (rng.next(), rng.next(), rng.next(), rng.next());
    let (a, b) = match (dx, dy) {
        (1, 1) => ((low(r3), mid(r4)), (mid(r5), high(r6))),
        (1, _) => ((mid(r3), low(r4)), (low(r5), mid(r6))),
        (_, 1) => ((high(r3), mid(r4)), (mid(r5), low(r6))),
        _ => ((mid(r3), high(r4)), (high(r5), mid(r6))),
    };
    JunctionPlacement { tile: (x, y), dir: (dx, dy), marker_a: a, marker_b: b }
}

/// 0x6633F0: keeps three objects of type 0x24 (game list `+0x144`, count `+0x150`). Returns how many to create now
/// (each by 0x663480: a new 0x630B30 object with `+0x99 = rand() % 3 + 1`). `wait` = game `+0x84A0` (missing
/// objects still to come), `weeks` = game `+0x849C` (weeks since the loss).
pub fn type24_week(count: i32, week: i32, wait: &mut i32, weeks: &mut i32) -> i32 {
    if count == 3 {
        return 0;
    }
    let missing = 3 - count;
    if week == 0 {
        return missing.max(0);
    }
    if *wait < missing {
        *wait = missing;
        *weeks = 0;
        return 0;
    }
    *weeks += 1;
    if matches!(*weeks, 2 | 4 | 8) {
        *wait -= 1;
        return 1;
    }
    0
}

/// Base values for the 4 per-gang attributes of new hoods in 0x661160: from the building's owner (0x5A2AB0, the
/// same byte `+0x18 + gang` for both lists — the second list is meant to be fear, an original slip) or, without
/// owner, `hostility_base + rand() % hostility_range` and `fear_base + rand() % fear_range` (Constants.txt lines
/// 52/53 and 24/25), drawn alternately for gang 0..3. Returns (hostility bases, fear bases) as bytes.
pub fn attribute_bases(
    rng: &mut GameRng,
    owner: Option<[u8; 4]>,
    hostility: (i32, i32),
    fear: (i32, i32),
) -> ([u8; 4], [u8; 4]) {
    attribute_bases_with(rng, owner.map(|o| (o, o)), hostility, fear, false)
}

/// `fix_g7` uses the owner's fear bytes for fear bases; original mode duplicates hostility.
pub fn attribute_bases_with(
    rng: &mut GameRng,
    owner: Option<([u8; 4], [u8; 4])>,
    hostility: (i32, i32),
    fear: (i32, i32),
    fix_g7: bool,
) -> ([u8; 4], [u8; 4]) {
    match owner {
        Some((h, f)) => (h, if fix_g7 { f } else { h }),
        None => {
            let mut h = [0u8; 4];
            let mut f = [0u8; 4];
            for g in 0..4 {
                h[g] = (hostility.0 + rng.next() % hostility.1) as u8;
                f[g] = (fear.0 + rng.next() % fear.1) as u8;
            }
            (h, f)
        }
    }
}

/// The attributes of one new hood: per gang 0..3, hostility byte `(rand & 0xF) + base − 8` (vtable `+0x68`, a
/// byte, wraps) then fear `(rand & 0xF) + base − 8` clamped to 0..255 (0x5A42E0).
pub fn roll_attributes(rng: &mut GameRng, bases: &([u8; 4], [u8; 4])) -> ([u8; 4], [u8; 4]) {
    let mut h = [0u8; 4];
    let mut f = [0u8; 4];
    for g in 0..4 {
        h[g] = ((rng.next() & 0xF) as u8).wrapping_add(bases.0[g]).wrapping_sub(8);
        f[g] = ((rng.next() & 0xF) + i32::from(bases.1[g]) - 8).clamp(0, 255) as u8;
    }
    (h, f)
}

/// Hoods a building should house (0x661160): building kind (vtable `+0x20`) and business type (vtable `+0x12C`)
/// → (number, hood class type byte). `None` = no residents.
pub fn residents(kind: i8, business: u8, kind8_sub: u8) -> Option<(i32, u8)> {
    match (kind, business) {
        (3, 0) => Some((1, 0x1A)),
        (3, 0x39 | 0x5B) => Some((2, 0x1D)),
        (3, 0x43) => Some((5, 0x1A)),
        (3, 0x46) => Some((1, 0x1B)),
        (3, 0x7C) => Some((5, 0x1D)),
        (8, _) => match kind8_sub {
            1 => Some((5, 0x1B)),
            2 => Some((5, 0x1D)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junction_golden() {
        // Golden values: 0x624550 run in the emulator with the RNG seed (0x9008E4) set (docs/systems/population.md).
        let cases: [(u32, (i16, i16), (i32, i32), (u8, u8), (u8, u8), u32); 7] = [
            (2, (45, 96), (-1, 1), (56, 46), (50, 27), 1_732_194_826),
            (3, (48, 156), (-1, 1), (59, 45), (50, 29), 1_540_352_939),
            (4, (51, 25), (1, -1), (45, 32), (29, 44), 1_348_511_052),
            (12345, (184, 124), (1, 1), (36, 49), (49, 65), 354_763_681),
            (777, (175, 31), (1, 1), (27, 46), (48, 67), (-916_379_535i32) as u32),
            (1, (41, 67), (-1, -1), (45, 58), (68, 50), 1_924_036_713),
            (0xDEAD_BEEF, (137, 120), (-1, -1), (47, 69), (57, 49), 1_254_984_215),
        ];
        for (seed, tile, dir, a, b, after) in cases {
            let mut r = GameRng::new(seed);
            let p = place_junction(&mut r);
            assert_eq!(p, JunctionPlacement { tile, dir, marker_a: a, marker_b: b }, "seed {seed}");
            assert_eq!(r.seed, after);
            let colour = [(1, 1, 9), (-1, -1, 1), (-1, 1, 3), (1, -1, 7)].iter().find(|c| (c.0, c.1) == dir).unwrap().2;
            assert_eq!(p.table_index() + 1, colour); // the emulator's table held byte k + 1 at index k
        }
    }

    #[test]
    fn type24_schedule() {
        let (mut wait, mut weeks) = (0, 0);
        assert_eq!(type24_week(3, 5, &mut wait, &mut weeks), 0);
        assert_eq!(type24_week(2, 0, &mut wait, &mut weeks), 1);
        // lost one in week 5: replacement after 2 more weeks
        let got: Vec<i32> = [2, 2, 2, 3].iter().map(|&c| type24_week(c, 5, &mut wait, &mut weeks)).collect();
        assert_eq!(got, vec![0, 0, 1, 0]);
        assert_eq!((wait, weeks), (0, 2));
        // Golden values: 0x6633F0 in the emulator (0x663480 stubbed): (count, week, wait, weeks) -> (wait, weeks)
        for (c, w, wait0, weeks0, spawn, wait1, weeks1) in
            [(2, 5, 1, 1, 1, 0, 2), (2, 5, 0, 0, 0, 1, 0), (1, 5, 2, 3, 1, 1, 4), (4, 5, 0, 6, 0, 0, 7)]
        {
            let (mut wait, mut weeks) = (wait0, weeks0);
            assert_eq!(type24_week(c, w, &mut wait, &mut weeks), spawn);
            assert_eq!((wait, weeks), (wait1, weeks1));
        }
    }

    #[test]
    fn civilians() {
        assert_eq!(civilians_to_create(2000, 1990), 10);
        assert_eq!(civilians_to_create(2000, 2010), 0);
    }

    #[test]
    fn attributes() {
        let mut r = GameRng::new(5);
        assert_eq!(attribute_bases(&mut r, Some([5; 4]), (0, 256), (0, 128)), ([5; 4], [5; 4]));
        assert_eq!(attribute_bases_with(&mut r, Some(([5; 4], [25; 4])), (0, 256), (0, 128), true), ([5; 4], [25; 4]));
        let bases = attribute_bases(&mut r, None, (0, 256), (0, 128));
        assert!(bases.1.iter().all(|&f| f < 128));
        let (h, f) = roll_attributes(&mut r, &([3; 4], [250; 4]));
        assert!(h.iter().all(|&x| x <= 10 || x >= 251));
        assert!(f.iter().all(|&x| x >= 242));
        assert_eq!(residents(3, 0x43, 0), Some((5, 0x1A)));
        assert_eq!(residents(8, 0, 2), Some((5, 0x1D)));
    }
}
