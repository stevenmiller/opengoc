// SPDX-License-Identifier: GPL-3.0-or-later
//! End-of-week rules for the city map (docs/systems/city_week.md): per-block lot development and land-value
//! rescale (`Block_week` 0x5511A0), weekly property flags / sales (`City_property_flags_week` 0x6654C0), the
//! business ownership tally (`Business_tally_week` 0x669390) and the judge/attorney top-up (`Court_staff_top_up`
//! 0x663080).

/// Tile kinds (byte `+0x07` of a map tile, virtual `+0x20`) that `Block_week` tests. The full list is in
/// `map::kind` and `building_remove` (0 street, 6 group slot 3, 7 charity,
/// 12 / 13 plain); run 49 d5 (was a verify note).
pub mod kind {
    /// Empty building lot (class 0x523FD0).
    pub const LOT: u8 = 1;
    /// Illegal business: the block centre class 0x6EC160 (`map::kind::CENTRE`; economics record of type `+0x54`,
    /// gang list `+0x1FC`).
    pub const ILLEGAL: u8 = 2;
    /// Legal business (business type `+0x44`); its linked parts are kind 3 too.
    pub const BUSINESS: u8 = 3;
    /// Housing of a residential block (`building_construct::lot_houses`: anchor + linked parts, group slot 7,
    /// supply record `first[7]`).
    pub const K9: u8 = 9;
}

/// What `Block_week` needs to know about one tile of a 5 × 5 block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockTile {
    pub kind: u8,
    /// Non-anchor part of a multi-tile building (virtual `+0x11C` != 0; only kinds 3 and 9 have it).
    pub linked: bool,
}

/// Tiles `Block_week` works on ("open" = 0 in the game's local array), index `k = row * 5 + col` in pointer order.
/// First pass (`rebuilt == false`): kind 3/9 anchors, kind 2, and kind-1 lots except the centre tile (row 2, col 2).
/// After a lot was built on, the array is recomputed with `rebuilt == true`: then every kind-1 tile counts, the
/// centre too (a quirk of the copied code).
pub fn open_tiles(tiles: &[BlockTile; 25], rebuilt: bool) -> [bool; 25] {
    let mut out = [false; 25];
    for (k, t) in tiles.iter().enumerate() {
        let centre = k == 12;
        out[k] = ((t.kind == kind::BUSINESS || t.kind == kind::K9) && !t.linked)
            || t.kind == kind::ILLEGAL
            || (t.kind == kind::LOT && (rebuilt || !centre));
    }
    out
}

/// Second pass: an open lot's countdown byte (`+0x34`, virtuals `+0xB8`/`+0xBC`) drops by 1 per week until 0.
/// At 0, an unowned lot (no controller, virtual `+0xA8`) gets a new building (third pass, `TODO`: 0x550830,
/// 0x54F6B0 (uses rand), 0x550A70, 0x54FA60).
pub fn lot_countdown(timer: u8) -> u8 {
    timer.saturating_sub(1)
}

/// Number of buildings in a block: kind 3/9 anchors (the tail of 0x5511A0).
pub fn count_buildings(tiles: &[BlockTile; 25]) -> u8 {
    tiles.iter().filter(|t| (t.kind == kind::BUSINESS || t.kind == kind::K9) && !t.linked).count() as u8
}

/// Land-value rescale when the number of buildings changed (tail of 0x5511A0). `lv` = block `+0x68`,
/// `old` = `+0x6E` (last count), `min` = `+0x6F`, `n` = [`count_buildings`]. Returns the new (`+0x68`, `+0x6E`).
/// `lv * n / old` is stored as a byte (wraps above 255); nothing changes while `old == 0` (so a block whose stored
/// count is 0 never updates it again — as in the original).
pub fn rescale_land_value(lv: u8, old: u8, min: u8, n: u8) -> (u8, u8) {
    if old == n || old == 0 {
        return (lv, old);
    }
    let v = ((i32::from(lv) * i32::from(n)) / i32::from(old)) as u8;
    (if v < min { min } else { v }, n)
}

/// `Illegal_business_week` 0x6EC580 (kind-2 tile, called by `Block_week` with the block's land value), after
/// its income `+0x64` and costs `+0x66` were computed (0x6ED5C0, 0x6ED7A0 — `TODO`): returns (profit, trend).
/// profit = income − costs (i16) → `+0x46` and `+0x5E`; trend byte `+0x5D` goes down 1 on a loss (not below 0) and
/// up 1 on a gain (not above 16). The profit is credited to the controller: a hood of type 0x1C → its `+0x134`;
/// a gang → `+0x4F4` (so `+0x4F4` is the gang's illegal income) and cash `+0x514`. Type `+0x54 == 15`: nothing.
pub fn illegal_week_profit(income: i16, costs: i16, trend: u8) -> (i16, u8) {
    let p = income.wrapping_sub(costs);
    (p, profit_trend(i32::from(p), trend))
}

pub(crate) fn profit_trend(p: i32, trend: u8) -> u8 {
    if p < 0 && trend != 0 {
        trend - 1
    } else if p > 0 && trend < 0x10 {
        trend + 1
    } else {
        trend
    }
}

/// `City_property_flags_week` 0x6654C0 for one building anchor of kind 1..=10: the flag word (virtual `+0x88` =
/// bits 3..13 of `+0x38`) gets bit 0x40 = NOT bit 0x100; bit 0x200 means the building is sold this week
/// (`Gang_sell_property` 0x6D8E60 on its controller's gang: cash and `+0x4F8` += its value (virtual `+0xE8`)).
/// Returns (new flags, sold).
pub fn property_flags_week(flags: u16) -> (u16, bool) {
    let f = if flags & 0x100 != 0 { flags & !0x40 } else { flags | 0x40 };
    (f, f & 0x200 != 0)
}

/// `Court_staff_top_up` 0x663080: how many new people of a kind to create so that the list holds the number from
/// Constants.txt (type 0x15: `g_const_judges` 0x9028E4 vs game `+0xF0`, list `+0xE4`; type 0x16:
/// `g_const_attorneys` 0x902764 vs `+0x110`, list `+0x104`). Never removes any.
pub fn staff_to_create(target: i32, current: i32) -> i32 {
    target.wrapping_sub(current).max(0)
}

/// Economy record index of a building for the tally (0x669390), from its kind:
/// `first[slot]` = game `+0x9BC + 4 slot` (first record of an economics group), `total` = game `+0x998`.
/// `sub` = the kind's sub-type: kind 2/4: illegal type (tile byte `+0x54`), kind 3/5: business type (virtual
/// `+0x12C`, byte `+0x44`), kind 7: 0x55EBD0() (dword `+0x44`), kind 8: 0x6FD860() (byte `+0x44`). Indices
/// `>= total` are illegal businesses.
pub fn tally_record(kind: u8, sub: i32, first: &[i32; 8], total: i32) -> Option<i32> {
    let s = sub;
    Some(match kind {
        1 => first[2],
        2 | 4 => s + total,
        3 | 5 => s + first[0],
        6 => first[3],
        7 => s + first[5],
        8 => s + first[6],
        9 => first[7],
        _ => return None,
    })
}

/// Per-gang counts made by 0x669390. `owned` = owner (virtual `+0xB0`) is gang g; `run` = controller (virtual
/// `+0xA8`, a hood of type 0x1C counts for its gang `+0x74`) is gang g.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// Business records (`total` of them): `[record][gang]` → record `+0x78 + 2g` (u16).
    /// Run 82 z: [`MAX_GANGS`] wide (gangs past the count of [`tally`] stay 0).
    pub owned: Vec<[u16; MAX_GANGS]>,
    /// → record `+0x70 + 2g`.
    pub run: Vec<[u16; MAX_GANGS]>,
    /// The 15 illegal records: `+0x5E + 2g` / `+0x56 + 2g` (u16).
    pub illegal_owned: Vec<[u16; MAX_GANGS]>,
    pub illegal_run: Vec<[u16; MAX_GANGS]>,
    /// Game `+0xA0C + 4g` (i32): buildings owned per gang; `+0xA1C + 4g`: run per gang.
    pub owned_total: [i32; MAX_GANGS],
    pub run_total: [i32; MAX_GANGS],
}

use crate::gang_slots::MAX_GANGS;

/// Builds the tally from all building anchors: `(record, owner gang, controller gang)`, for the first `gangs` gangs
/// (`World::gang_bytes`: the original's four in a game of up to four gangs).
pub fn tally(total: usize, gangs: usize, buildings: impl IntoIterator<Item = (i32, Option<u8>, Option<u8>)>) -> Tally {
    let mut t = Tally {
        owned: vec![[0; MAX_GANGS]; total],
        run: vec![[0; MAX_GANGS]; total],
        illegal_owned: vec![[0; MAX_GANGS]; 15],
        illegal_run: vec![[0; MAX_GANGS]; 15],
        owned_total: [0; MAX_GANGS],
        run_total: [0; MAX_GANGS],
    };
    for (r, owner, run) in buildings {
        for g in 0..gangs.min(MAX_GANGS) as u8 {
            let gi = usize::from(g);
            let (o, c) = if (r as usize) < total {
                (&mut t.owned[r as usize][gi], &mut t.run[r as usize][gi])
            } else {
                let i = r as usize - total;
                (&mut t.illegal_owned[i][gi], &mut t.illegal_run[i][gi])
            };
            if owner == Some(g) {
                *o = o.wrapping_add(1);
                t.owned_total[gi] += 1;
            }
            if run == Some(g) {
                *c = c.wrapping_add(1);
                t.run_total[gi] += 1;
            }
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(n3: usize) -> [BlockTile; 25] {
        let mut b = [BlockTile::default(); 25];
        b[0].kind = kind::LOT;
        b[12].kind = kind::LOT;
        for t in b.iter_mut().skip(1).take(n3) {
            t.kind = kind::BUSINESS;
        }
        b
    }

    /// Golden: 0x5511A0 run in the emulator on a fabricated block (lots at k = 0 and the centre with timer 5,
    /// ten kind-3 anchors, the rest kind 0): land value 100/old 8/min 30 -> 125, count 10; 50/20/30 -> 30, 10;
    /// the corner lot's timer 5 -> 4, the centre lot's stays 5.
    #[test]
    fn block_golden() {
        let b = block(10);
        assert_eq!(count_buildings(&b), 10);
        assert_eq!(rescale_land_value(100, 8, 30, 10), (125, 10));
        assert_eq!(rescale_land_value(50, 20, 30, 10), (30, 10));
        let open = open_tiles(&b, false);
        assert!(open[0] && !open[12]);
        assert_eq!(lot_countdown(5), 4);
        assert!(open_tiles(&b, true)[12]);
    }

    #[test]
    fn rescale_quirks() {
        assert_eq!(rescale_land_value(200, 10, 0, 20), (144, 20)); // 400 as a byte
        assert_eq!(rescale_land_value(77, 0, 0, 5), (77, 0));
        assert_eq!(rescale_land_value(77, 5, 0, 5), (77, 5));
    }

    #[test]
    fn illegal_profit() {
        assert_eq!(illegal_week_profit(500, 200, 16), (300, 16));
        assert_eq!(illegal_week_profit(500, 200, 3), (300, 4));
        assert_eq!(illegal_week_profit(100, 200, 0), (-100, 0));
        assert_eq!(illegal_week_profit(100, 200, 5), (-100, 4));
        assert_eq!(illegal_week_profit(7, 7, 5), (0, 5));
        // Golden: 0x6EC580 in the emulator (income/cost helpers stubbed, gang controller with +0x4F4 = 1000,
        // cash 50): 500/200/trend 3 -> 300, 4, gang +0x4F4 1300, cash 350; 100/250/0 -> -150, 0, 850, -100.
        assert_eq!(illegal_week_profit(500, 200, 3), (300, 4));
        assert_eq!(illegal_week_profit(100, 250, 0), (-150, 0));
    }

    #[test]
    fn flags_and_staff() {
        assert_eq!(property_flags_week(0), (0x40, false));
        assert_eq!(property_flags_week(0x140), (0x100, false));
        assert_eq!(property_flags_week(0x200), (0x240, true));
        assert_eq!(staff_to_create(12, 9), 3);
        assert_eq!(staff_to_create(12, 15), 0);
    }

    #[test]
    fn tally_counts() {
        let first = [0, 117, 150, 151, 152, 153, 156, 170];
        assert_eq!(tally_record(3, 5, &first, 171), Some(5));
        assert_eq!(tally_record(2, 3, &first, 171), Some(174));
        assert_eq!(tally_record(10, 0, &first, 171), None);
        let t = tally(171, 4, [(5, Some(0), Some(1)), (5, Some(0), None), (174, None, Some(2)), (5, Some(4), Some(4))]);
        assert_eq!(t.owned[5], [2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(t.run[5], [0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(t.illegal_run[3], [0, 0, 1, 0, 0, 0, 0, 0]);
        assert_eq!((t.owned_total, t.run_total), ([2, 0, 0, 0, 0, 0, 0, 0], [0, 1, 1, 0, 0, 0, 0, 0]));
        // run 82 z: a game of more gangs counts gang 4 (the GX9 breakaway gang 4 of a 4-gang game is not counted)
        let t = tally(171, 5, [(5, Some(4), Some(4))]);
        assert_eq!((t.owned[5][4], t.run[5][4], t.owned_total[4]), (1, 1, 1));
    }
}
