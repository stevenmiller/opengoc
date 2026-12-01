// SPDX-License-Identifier: GPL-3.0-or-later
//! New buildings on empty lots during the weekly turn (docs/systems/lot_build.md): the free-run measure
//! `Lot_free_run` 0x550830, the business choice `Lot_pick_business` 0x54F6B0 (uses rand), the retry loop of
//! `Block_week` 0x5511A0 around it, and the shape / block-type decisions of `Lot_build` 0x54FA60.

use crate::rng::GameRng;

/// What these functions read from one tile of a 5 × 5 block (index `row * 5 + col`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LotTile {
    /// Kind byte `+0x07` (virtual `+0x20`), compared as a signed char.
    pub kind: i8,
    /// Byte `+0x34` (virtual `+0xB8`): lot countdown (kind 1) / the same byte of other kinds.
    pub countdown: u8,
    /// Business type byte `+0x44` (virtual `+0x12C`); only read for kinds 3 and 9.
    pub business: u8,
}

/// The fields of an economics record (`game+0x9E0`, stride 0x84) used here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LotRecord {
    /// `i32 +0x58`.
    pub demand: i32,
    /// `i32 +0x64` (+0x200 when such a building is put up by 0x54FA60 for record `first[3]`, −0x40 when one is
    /// cleared by 0x550A70).
    pub supply: i32,
    /// Size byte `+0x40`: 1 = one lot, 3 = three lots along a side, 8/9 = the whole 3 × 3 inner square.
    pub size: u8,
    /// Land-value range bytes `+0x36` / `+0x37`.
    pub lv_min: u8,
    pub lv_max: u8,
}

/// The economics table globals used by 0x54F6B0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EconGroups {
    /// `game+0x9BC + 4i`: first record of group i.
    pub first: [i32; 8],
    /// `game+0x99C` / `+0x9A0`: number of records in groups 0 and 1.
    pub count0: i32,
    pub count1: i32,
}

impl EconGroups {
    /// `count0 + count1`: the value returned for "nothing fits" (Block_week compares it as a byte).
    pub fn none(&self) -> i32 {
        self.count0.wrapping_add(self.count1)
    }
}

const KIND_LOT: i8 = 1;
const KIND_BUSINESS: i8 = 3;
const KIND_9: i8 = 9;

/// `Lot_free_run` 0x550830 (`this` = block): the largest building size allowed at (row, col). 8 for the centre.
/// Otherwise walks the ring of the 8 inner tiles (rows/cols 1..3) counter-clockwise starting next to (row, col)
/// and counts: kind-1 lots (+1 even when the walk then stops on them), kind-3/9 tiles of one business with the same
/// byte `+0x34`; it stops at the first tile that breaks the run (other kind, kind outside 1..10, different
/// `+0x34`) or when the count exceeds 7. The start tile counts as 1. `None` for a start outside the inner ring
/// (the original then runs with uninitialised step variables; Block_week only calls it for lots, which lie there).
pub fn free_run(tiles: &[LotTile; 25], row: i32, col: i32) -> Option<u8> {
    if row == 2 && col == 2 {
        return Some(8);
    }
    let mut n: u8 = 1;
    let start = tiles[(row * 5 + col) as usize];
    let mut need_ref = !(start.kind == KIND_BUSINESS || start.kind == KIND_9);
    let mut ref_business = start.business;
    let mut ref_count = start.countdown;
    let (mut dr, mut dc) = match (row, col) {
        (1, 1) | (2, 1) => (1, 0),
        (1, 2) | (1, 3) => (0, -1),
        (2, 3) | (3, 3) => (-1, 0),
        (3, 1) | (3, 2) => (0, 1),
        _ => return None,
    };
    let (mut r, mut c) = (row, col);
    // The original loops until it returns; a kind-1 start is passed once per lap, so it always ends. The cap only
    // guards against inputs the game never builds.
    for _ in 0..64 {
        r += dr;
        c += dc;
        if !(1..=3).contains(&r) || !(1..=3).contains(&c) {
            r -= dr;
            c -= dc;
            (dr, dc) = (-dc, dr);
            r += dr;
            c += dc;
        }
        let t = tiles[(r * 5 + c) as usize];
        if t.kind == KIND_BUSINESS || t.kind == KIND_9 {
            if need_ref {
                ref_business = t.business;
                ref_count = t.countdown;
                if ref_count == 0 {
                    return Some(n);
                }
                need_ref = false;
            }
            if t.business != ref_business || t.countdown != ref_count {
                return Some(n);
            }
            n += 1;
        } else {
            if t.kind == KIND_LOT {
                n += 1;
            }
            if t.kind < 1 || t.kind > 10 || t.countdown != ref_count {
                return Some(n);
            }
        }
        if n > 7 {
            return Some(n);
        }
    }
    Some(n)
}

/// `Lot_pick_business` 0x54F6B0 (`this` = block): the economics record of a new building, chosen by the block
/// type (`i32 +0x64`) and its land value (byte `+0x68`); `max_size` = [`free_run`]. Returns `None` for a block
/// type the switch does not handle (the original then reads uninitialised locals).
///
/// Candidates: base `b`, start offset `o`, count `m` per block type (types 1/2/3/0x27 return `first[7]`, type 10
/// `first[3]` at once): 4 / 7 / 9 → `b = first[1]`, `o = 0x8E / 0x8B / 0x7C − b`, `m = count1`, max size 9;
/// 0xB..0xE → `b = first[1]`, `o = rand() % count1`, `m = count1`, max size 9; 0xF..0x12 → `b = first[0]`,
/// `o = rand() % count0`, `m = count0`; 0x31 / 0x32 / 0x37 → `b = first[0]`, `o = 0x1F / 0x43 / 0x44 − b`,
/// `m = count0`. For `i = 0..m`: record `b + (i + o) % m` fits if `(demand << 15) / (supply + 32) > 0x8000`
/// (i32, wrapping shift), size ≤ max size and `lv_min ≤ land value ≤ lv_max`; a fitting record is taken unless an
/// inner tile (rows/cols 1..3) of kind 3 with countdown 0 has business type == the low byte of `o` (the original
/// compares with the offset, not the record). After each candidate `o += 1`, and `o = 0` when it reaches
/// `count0 + count1` — so with `i` also rising, the walk skips every other record. Nothing found → `none()`.
pub fn pick_business(
    tiles: &[LotTile; 25],
    block_type: i32,
    land_value: u8,
    max_size: i32,
    g: &EconGroups,
    recs: &[LotRecord],
    rng: &mut GameRng,
) -> Option<i32> {
    let mut max_size = max_size;
    let (base, mut off, m) = match block_type {
        1 | 2 | 3 | 0x27 => return Some(g.first[7]),
        10 => return Some(g.first[3]),
        4 | 7 | 9 => {
            max_size = 9;
            let k = match block_type {
                4 => 0x8E,
                7 => 0x8B,
                _ => 0x7C,
            };
            (g.first[1], k - g.first[1], g.count1)
        }
        0xB..=0xE => {
            max_size = 9;
            (g.first[1], rng.next() % g.count1, g.count1)
        }
        0xF..=0x12 => (g.first[0], rng.next() % g.count0, g.count0),
        0x31 | 0x32 | 0x37 => {
            let k = match block_type {
                0x31 => 0x1F,
                0x32 => 0x43,
                _ => 0x44,
            };
            (g.first[0], k - g.first[0], g.count0)
        }
        _ => return None,
    };
    let mut i = 0;
    while i < m {
        let idx = base + (i + off) % m;
        let r = recs[idx as usize];
        let fits = (r.demand << 15) / (r.supply.wrapping_add(0x20)) > 0x8000
            && i32::from(r.size) <= max_size
            && r.lv_min <= land_value
            && land_value <= r.lv_max;
        if fits {
            let dup = (1..4).any(|row| {
                (1..4).any(|col| {
                    let t = tiles[row * 5 + col];
                    t.kind == KIND_BUSINESS && t.business == off as u8 && t.countdown == 0
                })
            });
            if !dup {
                return Some(i32::from((base as u8).wrapping_add(((i + off) % m) as u8)));
            }
        }
        off += 1;
        if off == g.none() {
            off = 0;
        }
        i += 1;
    }
    Some(g.none())
}

/// The choice loop of `Block_week` 0x5511A0 for a kind-1 lot at (row, col) with countdown 0 and no controller:
/// `max = free_run`, then `t = pick_business` again while record `t` has size 3 and the spot is not (1, 1); it
/// keeps a size-3 `t` at (3, 1), (3, 3) and (1, 3), and gives up after 100 calls. Returns the record as the byte
/// the game keeps, or `None` when nothing is built (`t` == the byte `count0 + count1`).
#[allow(clippy::too_many_arguments)]
pub fn choose_record(
    tiles: &[LotTile; 25],
    row: i32,
    col: i32,
    block_type: i32,
    land_value: u8,
    g: &EconGroups,
    recs: &[LotRecord],
    rng: &mut GameRng,
) -> Option<u8> {
    let max = i32::from(free_run(tiles, row, col)?);
    let mut tries = 0;
    let mut t;
    loop {
        t = pick_business(tiles, block_type, land_value, max, g, recs, rng)? as u8;
        if recs[t as usize].size != 3 || (row == 1 && col == 1) {
            break;
        }
        if (row == 3 && (col == 1 || col == 3)) || (row == 1 && col == 3) {
            break;
        }
        tries += 1;
        if tries > 99 {
            break;
        }
    }
    if tries == 100 {
        t = g.none() as u8;
    }
    (t != g.none() as u8).then_some(t)
}

/// Size-3 placement of `Lot_build` 0x54FA60: the three lots (indices) a size-3 building takes at a corner
/// (row, col), with the `(corner, direction)` passed to 0x552910 (corner 0 = (1,1), 6 = (1,3), 2 = (3,1),
/// 4 = (3,3)). Every lot must be kind 1 with the countdown of the corner tile. First choice / fallback:
/// (1,1) column 1 down / row 1; (1,3) row 1 / column 3; (3,1) row 3 / column 1; (3,3) column 3 / row 3.
/// `None`: not a corner, or neither line is free (nothing is built).
pub fn size3_shape(tiles: &[LotTile; 25], row: i32, col: i32) -> Option<([usize; 3], u8, i8)> {
    let c = tiles[(row * 5 + col) as usize].countdown;
    let free = |s: &[usize; 3]| s.iter().all(|&k| tiles[k].kind == KIND_LOT && tiles[k].countdown == c);
    let (corner, a, b): (u8, [usize; 3], [usize; 3]) = match (row, col) {
        (1, 1) => (0, [6, 11, 16], [6, 7, 8]),
        (1, 3) => (6, [8, 7, 6], [8, 13, 18]),
        (3, 1) => (2, [16, 17, 18], [16, 11, 6]),
        (3, 3) => (4, [18, 13, 8], [18, 17, 16]),
        _ => return None,
    };
    if free(&a) {
        Some((a, corner, 1))
    } else if free(&b) {
        Some((b, corner, -1))
    } else {
        None
    }
}

/// Block-type re-roll of `Lot_build` after a size-1 or size-3 building: a block whose type (`i32 +0x64`) is
/// outside 0xF..0x12 becomes `(rand() & 3) + 0xF`; no draw otherwise.
pub fn reroll_small(block_type: i32, rng: &mut GameRng) -> i32 {
    if !(0xF..=0x12).contains(&block_type) {
        (rng.next() & 3) + 0xF
    } else {
        block_type
    }
}

/// Block type after a size-8/9 building (record `t`) in `Lot_build`, and whether it draws: `t < first[1]`:
/// 0x31 / 0x32 / 0x37 for records 0x1F / 0x43 / 0x44, else 0x3A; `first[1] ≤ t < first[2]`: 4 / 9 / 7 for
/// 0x8E / 0x7C / 0x8B, else `(rand() & 3) + 0xB`; `t == first[3]`: 10; otherwise 0x3A (for `t == first[7]`
/// 0x545A40 runs afterwards, `TODO`).
pub fn block_type_after_big(t: i32, g: &EconGroups, rng: &mut GameRng) -> i32 {
    if t < g.first[1] {
        match t {
            0x1F => 0x31,
            0x43 => 0x32,
            0x44 => 0x37,
            _ => 0x3A,
        }
    } else if t < g.first[2] {
        match t {
            0x8E => 4,
            0x7C => 9,
            0x8B => 7,
            _ => (rng.next() & 3) + 0xB,
        }
    } else if t == g.first[3] {
        10
    } else {
        0x3A
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lots() -> [LotTile; 25] {
        let mut t = [LotTile::default(); 25];
        for r in 1..4 {
            for c in 1..4 {
                t[r * 5 + c] = LotTile { kind: 1, countdown: 0, business: 0 };
            }
        }
        t
    }

    #[test]
    fn free_run_basics() {
        let mut t = lots();
        assert_eq!(free_run(&t, 2, 2), Some(8));
        assert_eq!(free_run(&t, 1, 1), Some(8));
        // a street tile (kind 0) two steps down column 1 from (1,1): (2,1) counts, (3,1)... kind 0 stops
        t[16].kind = 0;
        assert_eq!(free_run(&t, 1, 1), Some(2));
        assert_eq!(free_run(&t, 0, 0), None);
    }

    #[test]
    fn size3() {
        let mut t = lots();
        assert_eq!(size3_shape(&t, 1, 1), Some(([6, 11, 16], 0, 1)));
        t[11].kind = 3;
        assert_eq!(size3_shape(&t, 1, 1), Some(([6, 7, 8], 0, -1)));
        assert_eq!(size3_shape(&t, 2, 1), None);
    }

    /// Golden values: the original 0x550830 / 0x54F6B0 run in the emulator (EmuCall oracle mode) on a fabricated
    /// block (tiles with the real kind-1 / kind-3 vtables 0x77F710 / 0x780AC0) and economics table (see
    /// docs/systems/lot_build.md, "Verified").
    #[test]
    fn matches_the_original() {
        let mut a = lots();
        a[6] = LotTile { kind: 3, countdown: 2, business: 7 };
        a[11] = a[6];
        assert_eq!(free_run(&a, 1, 2), Some(4));
        assert_eq!(free_run(&lots(), 1, 1), Some(8));
        let mut c = lots();
        c[17].kind = 2;
        assert_eq!(free_run(&c, 3, 3), Some(8));

        let g = EconGroups { first: [0, 4, 7, 5, 0, 0, 0, 9], count0: 4, count1: 3 };
        let rec = |demand, supply, size, lv_min, lv_max| LotRecord { demand, supply, size, lv_min, lv_max };
        let recs = [
            rec(100, 0, 1, 0, 255),
            rec(100, 0, 3, 0, 255),
            rec(100, 0, 1, 50, 60),
            rec(10, 0, 1, 0, 255),
            rec(100, 0, 8, 0, 255),
            rec(100, 5000, 1, 0, 255),
            rec(100, 0, 9, 0, 255),
        ];
        let mut e = lots();
        e[7] = LotTile { kind: 3, countdown: 0, business: 1 };
        e[8] = LotTile { kind: 3, countdown: 0, business: 2 };
        e[13] = LotTile { kind: 3, countdown: 0, business: 3 };
        // (tiles, block type, land value, max size, seed) -> (result, seed after)
        let cases: [(&[LotTile; 25], i32, u8, i32, u32, i32, u32); 7] = [
            (&lots(), 0xF, 100, 2, 12345, 0, (-1_650_445_800i32) as u32),
            (&e, 0xF, 55, 3, 999, 0, 216_329_998),
            (&e, 0x10, 100, 3, 4242, 1, 910_374_157),
            (&lots(), 0xB, 100, 1, 777, 4, 168_819_112),
            (&lots(), 0x31, 100, 9, 1, 1, 1),
            (&lots(), 10, 100, 9, 1, 5, 1),
            (&lots(), 9, 100, 1, 1, 4, 1),
        ];
        for (t, ty, lv, max, seed, want, seed_after) in cases {
            let mut rng = GameRng::new(seed);
            assert_eq!(pick_business(t, ty, lv, max, &g, &recs, &mut rng), Some(want), "type {ty:#x} seed {seed}");
            assert_eq!(rng.seed, seed_after);
        }
        // 0x54FA60(1, 1, record 0 of size 1) on block type 0 with the business setup 0x6268D0 stubbed: one draw,
        // block type 15, seed 12345 -> -1650445800.
        let mut rng = GameRng::new(12345);
        assert_eq!(reroll_small(0, &mut rng), 15);
        assert_eq!(rng.seed, (-1_650_445_800i32) as u32);
        assert_eq!(reroll_small(16, &mut rng), 16);
        assert_eq!(rng.seed, (-1_650_445_800i32) as u32);
    }
}
