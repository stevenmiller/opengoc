// SPDX-License-Identifier: GPL-3.0-or-later
//! Save chunk 1: the economy object (game `+0x998`) — the state of economics.txt, RunningCosts, Income
//! Groups, Empty Land Cost, Market Share, Land Value Reductions, illegal economics and illegal profit
//! (docs/formats/tables.md gives the meaning of the record fields; the save stores them in binary).
//!
//! Loader `0x46E3A0` (records `0x46D6E0`) then `0x4FB600` (records `0x4FAE50`) in `Game_load_saved`; the
//! scenario loader `0x450F80` uses `0x445ED0` (records `0x445C40`) and `0x44A140`, which store the same
//! records **without their strings** (the names and phrases come from the text tables it reads first).

use super::header::Layout;
use super::objects::GangTable;
use crate::cur::Cur;
use crate::Result;

/// A legal business type (economics.txt record, 0x84 bytes in memory). Offsets are inside the record.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Business {
    /// `+0x00` business type name (`u8 len; char[len]`; only in [`Layout::Saved`]).
    pub name: Option<Vec<u8>>,
    /// `+0x34` Gp (profit group).
    pub profit_group: u8,
    /// `+0x35` RC (running cost group).
    pub running_cost_group: u8,
    /// `+0x36` LV Min.
    pub lv_min: u8,
    /// `+0x37` LV Max.
    pub lv_max: u8,
    /// `+0x38` Time.
    pub time: u8,
    /// `+0x3A` PR (protection).
    pub protection: u16,
    /// `+0x3C..+0x4D`: CT, Pop, Prod, Type, Size, Clothes, IC, SV, IP, bref (+0x3C..+0x45), Union, mn Pl G,
    /// mx Pl G, mn Pl P, mx Pl P, FBI Grd, Capacit (+0x46..+0x4C), group id (+0x4D).
    pub b_3c: [u8; 18],
    /// `+0x58` CC, `+0x5C` CC Min, `+0x60` CC Max, `+0x64` NP, `+0x68` Ft Max, `+0x6C` Set up.
    pub i_58: [u32; 6],
    /// `+0x70 + 2g` (u16 × 4): buildings of this type run (controlled) by gang g, counted each week by
    /// `Business_tally_week` 0x669390 (`sim::city_week::Tally::run`; not in the text file).
    /// Run 82 z: [`GangTable`] (8 gangs in memory, [`super::gang_width`] gangs in a save).
    pub b_70: GangTable<16>,
    /// `+0x78 + 2g` (u16 × 4): buildings of this type owned by gang g (0x669390, `Tally::owned`).
    pub b_78: GangTable<16>,
    /// `+0x4E..+0x52`: Liquor, Stolen, C.feit, S.plier, Consumer.
    pub b_4e: [u8; 5],
    /// `+0x80` Mn POut, `+0x81` Mx POut.
    pub pout: [u8; 2],
    /// `+0x53` (i8) the city-capacity drift momentum, `+0x54` (i8) this week's drift value (`sim::economy`,
    /// `Economy_week_drift` 0x46EE80; not in the text file, 0 in a new game).
    pub b_53: [u8; 2],
    /// The five phrases An / The / At the / Of the / On the (pointers `+0x20..+0x30`; only in
    /// [`Layout::Saved`]).
    pub phrases: Option<[Vec<u8>; 5]>,
}

/// An illegal business type (illegal economics.txt record, 0x84 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct IllegalBusiness {
    /// `+0x00` type name (only in [`Layout::Saved`]).
    pub name: Option<Vec<u8>>,
    /// `+0x41..+0x4F`: PG, CC Grp, RCG, Lvmin, Lvmax, Time, Content, Popul., IC, SV, Size, IP, bref (+0x41..
    /// +0x4D), Union (+0x4E), Capacit (+0x4F).
    pub b_41: [u8; 15],
    /// `+0x56 + 2g` (u16 × 4): buildings of this illegal type run by gang g (0x669390, `Tally::illegal_run`).
    pub b_56: GangTable<16>,
    /// `+0x5E + 2g` (u16 × 4): buildings of this illegal type owned by gang g (`Tally::illegal_owned`).
    pub b_5e: GangTable<16>,
    /// `+0x68` (Set up in the text file, an int there; 2 bytes here).
    pub u_68: u16,
    /// `+0x6C` (zeroed by the text loader).
    pub u_6c: u16,
    /// `+0x50..+0x54`: Liquor, Stolen, C.feit, S.plier, Consumer.
    pub b_50: [u8; 5],
    /// a / The / At the / Of the / On the (pointers `+0x70..+0x80`; only in [`Layout::Saved`]).
    pub phrases: Option<[Vec<u8>; 5]>,
}

/// Chunk 1.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Economy {
    /// `G+0x998` number of business types (= `businesses.len()`).
    pub total: u32,
    /// `G+0x99C + 4·slot`: types per group slot (slots 3/4 swapped against the file's ids, see tables.md).
    pub group_counts: [u32; 8],
    /// `G+0x9BC + 4·slot`: index of the first type of each group slot.
    pub group_first: [u32; 8],
    /// 16 bytes → `G+0xA1C + 4g` (economy `+0x84`, i32 × 4): buildings run by gang g (0x669390, `Tally::run_total`).
    pub e_84: GangTable<32>,
    /// 16 bytes → `G+0xA0C + 4g` (economy `+0x74`, i32 × 4): buildings owned by gang g (`Tally::owned_total`).
    pub e_74: GangTable<32>,
    pub businesses: Vec<Business>,
    /// `G+0x9DC` (economy `+0x44`). Not reachable with shipped data: 0 in every shipped file, and no instruction
    /// of the exe reads or writes game `+0x9DC` by displacement (none of the `Economy_*` functions touches economy
    /// `+0x44` either; run 47 V4).
    pub e_44: u32,
    /// `G+0xA04` (economy `+0x6C`, u8): the global income percent (economy Weak / Normal / Strong in a new city;
    /// 100 in the scenarios, 120 in the saves; `sim::business_week`).
    pub e_6c: u8,
    /// RunningCosts: 16 land-value rows × columns (`u8 columns` → `+0x4C`).
    pub running_costs: Vec<Vec<i16>>,
    /// Income Groups: 16 rows (`+0x54`).
    pub income_groups: Vec<Vec<i16>>,
    /// Empty Land Cost: 16 rows (`+0x5C`).
    pub empty_land_cost: Vec<Vec<i16>>,
    /// Market Share factors (`u8 n` → `+0x64`, bytes at `+0x68`).
    pub market_share: Vec<u8>,
    /// Land Value Reductions `+0x6D..+0x71`: fires, bombs, kills, kidnaps, robberies.
    pub land_value_reductions: [u8; 5],
    /// 15 illegal business types (`G+0xA2C`, stride 0x84).
    pub illegal: Vec<IllegalBusiness>,
    /// Illegal profit table: rows (`G+0x11E8`), columns (`G+0x11EC`), `rows × cols` ints (stored transposed,
    /// as in memory: `[c * rows + r]`).
    pub profit_rows: u32,
    pub profit_cols: u32,
    pub profit: Vec<u32>,
}

fn str8(c: &mut Cur) -> Result<Vec<u8>> {
    let n = c.u8()? as usize;
    Ok(c.take(n)?.to_vec())
}

/// A per-gang table of [`super::gang_width`] gangs (run 82 z).
fn table<const N: usize>(c: &mut Cur) -> Result<GangTable<N>> {
    Ok(GangTable::from_slice(c.take(GangTable::<N>::PER * super::gang_width())?))
}

fn arr<const N: usize>(c: &mut Cur) -> Result<[u8; N]> {
    Ok(c.take(N)?.try_into().unwrap())
}

fn phrases(c: &mut Cur, layout: Layout) -> Result<Option<[Vec<u8>; 5]>> {
    Ok(match layout {
        Layout::Saved => Some([str8(c)?, str8(c)?, str8(c)?, str8(c)?, str8(c)?]),
        Layout::Scenario => None,
    })
}

fn business(c: &mut Cur, layout: Layout) -> Result<Business> {
    let name = match layout {
        Layout::Saved => Some(str8(c)?),
        Layout::Scenario => None,
    };
    let profit_group = c.u8()?;
    let running_cost_group = c.u8()?;
    let lv_min = c.u8()?;
    let lv_max = c.u8()?;
    let time = c.u8()?;
    let protection = c.u16()?;
    let b_3c = arr::<18>(c)?;
    let mut i_58 = [0u32; 6];
    for v in &mut i_58 {
        *v = c.u32()?;
    }
    let b_70 = table::<16>(c)?;
    let b_78 = table::<16>(c)?;
    let b_4e = arr::<5>(c)?;
    let pout = arr::<2>(c)?;
    let b_53 = arr::<2>(c)?;
    let phrases = phrases(c, layout)?;
    Ok(Business {
        name,
        profit_group,
        running_cost_group,
        lv_min,
        lv_max,
        time,
        protection,
        b_3c,
        i_58,
        b_70,
        b_78,
        b_4e,
        pout,
        b_53,
        phrases,
    })
}

fn illegal(c: &mut Cur, layout: Layout) -> Result<IllegalBusiness> {
    let name = match layout {
        Layout::Saved => Some(str8(c)?),
        Layout::Scenario => None,
    };
    let b_41 = arr::<15>(c)?;
    let b_56 = table::<16>(c)?;
    let b_5e = table::<16>(c)?;
    let u_68 = c.u16()?;
    let u_6c = c.u16()?;
    let b_50 = arr::<5>(c)?;
    let phrases = phrases(c, layout)?;
    Ok(IllegalBusiness { name, b_41, b_56, b_5e, u_68, u_6c, b_50, phrases })
}

/// `u8 columns; 16 × columns × i16`.
fn table16(c: &mut Cur) -> Result<Vec<Vec<i16>>> {
    let cols = c.u8()? as usize;
    (0..16).map(|_| (0..cols).map(|_| c.i16()).collect()).collect()
}

/// Number of illegal business types (fixed in the code).
pub const ILLEGAL_TYPES: usize = 15;

pub fn parse(data: &[u8], layout: Layout) -> Result<Economy> {
    let mut c = Cur::new(data, "save chunk 1");
    let total = c.u32()?;
    let mut group_counts = [0u32; 8];
    for v in &mut group_counts {
        *v = c.u32()?;
    }
    let mut group_first = [0u32; 8];
    for v in &mut group_first {
        *v = c.u32()?;
    }
    let e_84 = table::<32>(&mut c)?;
    let e_74 = table::<32>(&mut c)?;
    if total as usize > data.len() {
        return Err(crate::Error::Invalid(format!("save chunk 1: {total} business types")));
    }
    let businesses = (0..total).map(|_| business(&mut c, layout)).collect::<Result<_>>()?;
    let e_44 = c.u32()?;
    let e_6c = c.u8()?;
    let running_costs = table16(&mut c)?;
    let income_groups = table16(&mut c)?;
    let empty_land_cost = table16(&mut c)?;
    let n = c.u8()? as usize;
    let market_share = c.take(n)?.to_vec();
    let land_value_reductions = arr::<5>(&mut c)?;
    let illegal = (0..ILLEGAL_TYPES).map(|_| illegal(&mut c, layout)).collect::<Result<_>>()?;
    let profit_rows = c.u32()?;
    let profit_cols = c.u32()?;
    let cells = (profit_rows as usize).checked_mul(profit_cols as usize).filter(|&n| n <= data.len());
    let cells = cells.ok_or_else(|| crate::Error::Invalid(format!("save chunk 1: profit table {profit_rows}x{profit_cols}")))?;
    let profit = c.u32s(cells)?;
    super::finish(&c, 1)?;
    Ok(Economy {
        total,
        group_counts,
        group_first,
        e_84,
        e_74,
        businesses,
        e_44,
        e_6c,
        running_costs,
        income_groups,
        empty_land_cost,
        market_share,
        land_value_reductions,
        illegal,
        profit_rows,
        profit_cols,
        profit,
    })
}
