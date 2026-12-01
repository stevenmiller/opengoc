// SPDX-License-Identifier: GPL-3.0-or-later
//! Profit numbers of the building window for the building kinds that are not legal / illegal businesses
//! (docs/systems/legal_business.md): the tile virtual `+0x108` of kinds 1 / 8 / 10 (0x529480), kind 6 (0x52D6F0)
//! and kind 7 (0x55F540), and the market of kind 2/4 (0x4FB880). Kinds 3/9 and 2/4 read their saved weekly
//! profit (`sim::business_week`).
//!
//! Golden values: `tools/legalbiz_cases.py` (EmuCall oracle on fabricated tiles).

use crate::business_week::{percent_of, Controller};
use crate::world::World;

/// The land band of a land value (`+0x68 >> 4` of a block).
pub fn band(land: u8) -> usize {
    usize::from(land >> 4)
}

/// The bits of the save byte `bits_40_lo` that hold the tile's land band (tile `+0x40` bits 2..5, the same bit
/// places): the save does not keep them (the save writer masks them out).
pub const BAND_BITS: u8 = 0x3C;

/// The runtime land band of a building tile: bits 2..5 of tile `+0x40` (getter `0x5294C0`, setter 0x5294A0),
/// kept in the otherwise unused bits 2..5 of `bits_40_lo`. Set from the block's land value `+0x68 >> 4` of the
/// tile's own position bytes ([`crate::legal_week::bytes_land`]) by the weekly tile updates (the generic path
/// 0x527640 inline, 0x52D330 / 0x55F270 with a hood / gang controller), the kind-6 construction start 0x52C820 and
/// the kind-7 set-up 0x55E8B0 (run 50 d: no other caller of 0x5294A0 in the all-dump). Run 50 d4: the building
/// tile ctor 0x523FD0 clears `+0x40` bits 0..23 and the reader 0x5241B0 writes only bits 0, 1, 6..23, so after a
/// load the band is 0 (the window shows the band-0 profit) until the first week end; probe over 539 saves: bits
/// 2..5 of the saved byte are 0 in all 3 997 084 building tiles.
pub fn tile_band(b: &formats::save::city::Building) -> usize {
    usize::from((b.bits_40_lo & BAND_BITS) >> 2)
}

/// 0x5294A0 with the land value `land`: the band bits := `land >> 4`.
pub fn set_band(b: &mut formats::save::city::Building, land: u8) {
    b.bits_40_lo = (b.bits_40_lo & !BAND_BITS) | ((land >> 4) << 2);
}

/// Cost table (game `+0x9E8`) cell `col` of the row of `band`: 0 when the band or column is out of range.
fn cell(costs: &[Vec<i16>], band: usize, col: usize) -> i16 {
    costs.get(band).and_then(|r| r.get(col)).copied().unwrap_or(0)
}

/// Virtual `+0x108` of kinds 1 / 8 / 10 (0x529480): `-cell 7` of the band's cost row (an `i16`).
pub fn profit_kind1(costs: &[Vec<i16>], band: usize) -> i16 {
    cell(costs, band, 7).wrapping_neg()
}

/// Virtual `+0x108` of kind 6 (0x52D6F0): `-cell 6` of the band's cost row.
pub fn profit_kind6(costs: &[Vec<i16>], band: usize) -> i16 {
    cell(costs, band, 6).wrapping_neg()
}

/// Virtual `+0x108` of kind 7 (0x55F540): 0 without a controller and owner; else
/// `-((cost[band][rec +0x45] + (state == 0 ? rec +0x42 : 0)) * pct / 100)` with `pct` = 100, or for a hood / gang
/// controller the percent table entry of the record's `+0x70 + 2 g` share ([`percent_of`]). `col` (`+0x45`) is read from the record game
/// `+0x9E0`[`+0x9D0` + type `+0x44`] (`+0x9D0` = first type of group slot 5), but `extra` (`+0x42`) and `share` from
/// record [type] without the base (a quirk of the original, like the illegal costs). `has_owner` is the `+0x30` test.
#[allow(clippy::too_many_arguments)]
pub fn profit_kind7(
    ctrl: Controller,
    has_owner: bool,
    costs: &[Vec<i16>],
    band: usize,
    col: u8,
    extra: u8,
    state: u8,
    share: i16,
    pct_table: &[u8],
) -> i32 {
    if matches!(ctrl, Controller::None) && !has_owner {
        return 0;
    }
    let base = i32::from(cell(costs, band, usize::from(col)));
    let e = if state & 7 == 0 { i32::from(extra) } else { 0 };
    let pct = match ctrl {
        Controller::Hood { .. } | Controller::Gang => i32::from(percent_of(share, pct_table)),
        _ => 100,
    };
    (base + e).wrapping_mul(pct) / -100
}

/// The kind 2/4 market of the window (`+0x158`, virtual 0x4FB880 on the type `+0x54`): the illegal profit table
/// cell of the record's counter (`u16 +0x6C` in the save; the original keeps an `i32` while it runs). Decided run 51
/// d, no difference reachable: the writers are +0x40 per construction (`building_construct`, `new_city::build`) and
/// the removal's 0x557AF0 step (`building_remove::np`, floored at 0x20, never negative), and the column `>> 6` is
/// capped at the table's rows; the two widths part only above 0xFFFF (1024 net constructions of one type in one
/// session), and the original's own save writes the low 16 bits too.
pub fn market_illegal(w: &World, kind: u8) -> i32 {
    let e = &w.game.economy;
    let Some(r) = e.illegal.get(usize::from(kind)) else { return 0 };
    let rows = e.profit_rows as i32;
    if rows <= 0 {
        return 0;
    }
    // run 82 ae, FL2: the count / the area on a Fan large city
    let v = w.map_size().illegal_column(r.u_6c).min(rows - 1);
    e.profit.get((i32::from(r.b_41[1]) * rows + v).max(0) as usize).map_or(0, |&p| p as i32)
}

/// The gang a tile belongs to for [`security`] (the local of 0x524720): the owner's gang byte `+0xF8` when there
/// is an owner, else `+0x84 & 0x1F` of a controller of type 0x1C..0x1F, else 0xF ("nobody": police and FBI count).
pub fn security_gang(owner_gang: Option<u8>, has_owner: bool, ctrl: Option<(u8, u8)>) -> u8 {
    if has_owner {
        return owner_gang.unwrap_or(0);
    }
    match ctrl {
        Some((0x1C..=0x1F, g)) => g & 0x1F,
        _ => 0xF,
    }
}

/// Virtual `+0xE4` of every building tile (0x524720): the number of people on the tile's list that guard it, at
/// most 15. `people` = (type byte `+0x0A`, `+0x84` gang bits). Police / investigators 0x11 / 0x12 and FBI 0x13 /
/// 0x14 count only while `gang == 0xF`; hoods 0x1C..0x1F count when `+0x84 & 0x1F == gang`.
pub fn security(gang: u8, people: &[(u8, u32)]) -> u8 {
    let mut n: i32 = 0;
    for &(class, bits) in people {
        let hit = match class {
            0x11..=0x14 => gang == 0xF,
            0x1C..=0x1F => (bits & 0x1F) as u8 == gang,
            _ => false,
        };
        if hit {
            n += 1;
        }
    }
    n.min(15) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cost table of `tools/legalbiz_cases.py`: cell c of band b = 1000 b + 10 c (cell 7: -500); percent table 60 80 100 130.
    fn table() -> Vec<Vec<i16>> {
        (0..16).map(|b| (0..16).map(|c| 1000 * b + 10 * c - if c == 7 { 500 } else { 0 }).collect()).collect()
    }
    const PCT: [u8; 4] = [60, 80, 100, 130];
    const HOOD: Controller = Controller::Hood { skill_af: 0, skill_b5: 0, bonus: 0 };

    /// EmuCall oracle values (0x529480, 0x52D6F0, 0x55F540).
    #[test]
    fn golden() {
        let t = table();
        assert_eq!(profit_kind1(&t, 0), 430);
        assert_eq!(profit_kind1(&t, 5), -4570);
        assert_eq!(profit_kind1(&t, 15), -14570);
        assert_eq!(profit_kind6(&t, 2), -2060);
        assert_eq!(profit_kind6(&t, 15), -15060);
        // (ctrl, owner, band, col, extra, state, share) -> value
        let k7 = |c, o, band: usize, col, extra, state, share| profit_kind7(c, o, &t, band, col, extra, state, share, &PCT);
        assert_eq!(k7(HOOD, false, 3, 3, 9, 0, 4), GOLDEN[0]);
        assert_eq!(k7(Controller::Gang, false, 7, 4, 8, 0, 1), GOLDEN[1]);
        assert_eq!(k7(Controller::Gang, false, 15, 3, 0, 4, 0), GOLDEN[2]);
        assert_eq!(k7(HOOD, false, 0, 3, 10, 0, 0), GOLDEN[3]);
        assert_eq!(k7(HOOD, false, 9, 3, 9, 0, 9), GOLDEN[4]);
        assert_eq!(k7(Controller::Other, false, 4, 4, 9, 0, 4), GOLDEN[5]);
        assert_eq!(k7(Controller::None, true, 4, 4, 9, 0, 4), GOLDEN[6]);
        assert_eq!(k7(Controller::None, false, 4, 4, 9, 0, 4), GOLDEN[7]);
    }
    const GOLDEN: [i32; 8] = [-3950, -4228, -9018, -24, -11750, -4049, -4049, 0];

    #[test]
    fn security_counts() {
        let p = [(0x11, 0), (0x1C, 2), (0x1F, 2), (0x1C, 3), (0x15, 2), (0x14, 0)];
        assert_eq!(security(0xF, &p), 2);
        assert_eq!(security(2, &p), 2);
        assert_eq!(security(3, &p), 1);
        assert_eq!(security(1, &[(0x1C, 1); 20]), 15);
        assert_eq!(security_gang(Some(1), true, Some((0x1C, 2))), 1);
        assert_eq!(security_gang(None, false, Some((0x1C, 0x22))), 2);
        assert_eq!(security_gang(None, false, Some((0x15, 2))), 0xF);
    }
}
