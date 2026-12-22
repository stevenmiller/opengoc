// SPDX-License-Identifier: GPL-3.0-or-later
//! Weekly income and running costs of legal businesses (tile kinds 3/9) and illegal businesses (kind 2)
//! (docs/systems/business_week.md). Pure integer arithmetic, no random numbers.
//!
//! The functions take the scalars the original reads (record fields, table cells) so the caller does the
//! look-ups; field offsets are given on each argument.

/// What a tile's controller (virtual `+0xA8` = tile `+0x2C`) is, by its object type byte `+0x0A`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Controller {
    /// No controller (null).
    None,
    /// A hood (type 0x1C): its skill bytes `+0xAF`, `+0xB5` and the income bonus `i16 +0x7E`.
    Hood { skill_af: u8, skill_b5: u8, bonus: i16 },
    /// A gang (type 0x1E).
    Gang,
    /// Any other object type.
    Other,
}

/// The income formulas run only when the tile's state (`+0x38 & 7`) is 0, it has a controller that is not a gang
/// directly, and none of bits 0xE0 of its flag word (virtual `+0x88` = `(+0x38 >> 3)`) is set; otherwise the
/// income is 0 unless the caller forces it (the `force` argument; the weekly updates pass 0).
pub fn income_active(state: u8, flags: u16, ctrl: Controller) -> bool {
    state & 7 == 0 && flags & 0xE0 == 0 && !matches!(ctrl, Controller::None | Controller::Gang)
}

/// Skill multiplier (percent) of the controller: hood `(af + b5) * k / 126 + 80`, otherwise 100.
/// `k` = 20 for legal, 50 for illegal businesses.
fn skill_mult(ctrl: Controller, k: i32) -> i32 {
    match ctrl {
        Controller::Hood { skill_af, skill_b5, .. } => (i32::from(skill_af) + i32::from(skill_b5)) * k / 126 + 80,
        _ => 100,
    }
}

/// Index into the percent table game `+0xA00` (length byte game `+0x9FC`): `v = share; if v != 0 { v -= 1 }`,
/// capped at `len - 1`. `share` is an `i16` of the economics record at `+0x70 + 2 g` (g = the controller's gang).
/// A negative share would read before the table in the original; callers never pass one.
pub fn percent_of(share: i16, table: &[u8]) -> u8 {
    let mut v = i32::from(share);
    if v != 0 {
        v -= 1;
    }
    let n = table.len() as i32;
    if n <= v {
        v = n - 1;
    }
    table[v as usize]
}

/// Running costs (shared by 0x627C50 and 0x6ED7A0): `(base + extra) * percent / 100`, stored as `i16`.
/// `base` = cell of the cost table (game `+0x9E8`)[land value >> 4]; `extra` = a record byte, only while the
/// tile's state is 0; `percent` = 100 without a hood/gang controller, else [`percent_of`].
pub fn running_costs(base: i16, extra: u8, state: u8, percent: u8) -> i16 {
    let e = if state & 7 == 0 { i32::from(extra) } else { 0 };
    ((i32::from(base) + e) * i32::from(percent) / 100) as i16
}

/// Inputs of `LegalBusiness_income` 0x627A20 (`this` = kind 3/9 tile, record `r` = (game `+0x9E0`)[`+0x44`]).
#[derive(Clone, Copy, Debug)]
pub struct LegalIncomeIn {
    /// (game `+0x9F0`)[land value >> 4][`r+0x34`].
    pub land_income: i16,
    /// Tile `u8 +0x4C`.
    pub size: u8,
    /// `i32 r+0x58`.
    pub mult: i32,
    /// `i32 r+0x64` (the original divides by `r+0x64 * 10000`; 0 would fault).
    pub div: i32,
    /// `u8 r+0x44`.
    pub add: u8,
    /// Game `u8 +0xA04` (a global income percent).
    pub econ_pct: u8,
    /// Tile `u16 +0x68` and `u16 +0x66` (stocks that boost the income while they last).
    pub stock68: u16,
    pub stock66: u16,
}

/// Result of an income computation: the new `i16` income and the two stock words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Income {
    pub income: i16,
    pub stock68: u16,
    pub stock66: u16,
}

/// `LegalBusiness_income` 0x627A20 (arg `force` = the second argument; `LegalBusiness_week` passes 0).
pub fn legal_income(active: bool, force: bool, ctrl: Controller, i: &LegalIncomeIn) -> Income {
    let (mut s68, mut s66) = (i.stock68, i.stock66);
    if !active && !force {
        return Income { income: 0, stock68: s68, stock66: s66 };
    }
    let m = i64::from(skill_mult(ctrl, 20));
    let p = i64::from(i.size)
        .wrapping_mul(m)
        .wrapping_mul(i64::from(i.mult))
        .wrapping_mul(i64::from(i.land_income));
    let d = i64::from(i.div.wrapping_mul(10000));
    let mut v = (p / d) as i16;
    v = v.wrapping_add(i16::from(i.add));
    if !force {
        let q = v / 30;
        if i32::from(s68) > i32::from(q) {
            v = q.wrapping_mul(10).wrapping_add(v);
            s68 = s68.wrapping_sub(q as u16);
        } else {
            v = (s68 as i16).wrapping_mul(10).wrapping_add(v);
            s68 = 0;
        }
        let q = v / 6;
        if i32::from(s66) > i32::from(q) {
            v = v.wrapping_add(q.wrapping_mul(2));
            s66 = s66.wrapping_sub(q as u16);
        } else {
            v = v.wrapping_add((s66 as i16).wrapping_mul(2));
            s66 = 0;
        }
    }
    let v = (i32::from(i.econ_pct) * i32::from(v) / 100) as i16;
    Income { income: v, stock68: s68, stock66: s66 }
}

/// `LegalBusiness_costs` 0x627C50: 0 when the tile has neither a controller nor an owner (`+0x30`); `share` =
/// `i16 r+0x70 + 2 * (controller+0x84 & 0x1F)` (only read for a hood/gang controller).
pub fn legal_costs(
    ctrl: Controller,
    has_owner: bool,
    base: i16,
    extra: u8,
    state: u8,
    share: i16,
    pct_table: &[u8],
) -> i16 {
    match ctrl {
        Controller::None if !has_owner => 0,
        Controller::Hood { .. } | Controller::Gang => running_costs(base, extra, state, percent_of(share, pct_table)),
        _ => running_costs(base, extra, state, 100),
    }
}

/// Inputs of `IllegalBusiness_income` 0x6ED5C0 (`this` = kind 2 tile, type `t` = `+0x54`, record
/// `r` = game `+0xA2C + 0x84 t`).
#[derive(Clone, Copy, Debug)]
pub struct IllegalIncomeIn {
    /// Tile type `u8 +0x54`.
    pub kind: u8,
    /// (game `+0x9F0`)[land value >> 4][`r+0x41`].
    pub land_income: i16,
    /// [`illegal_profit`] of the type (0x4FB880).
    pub profit: i32,
    /// Tile `u8 +0x5C`.
    pub size: u8,
    /// Game `u8 +0xA04`.
    pub econ_pct: u8,
    /// `u8 r+0x4C`.
    pub add: u8,
    /// Tile `u16 +0x68` (type 12 only: a stock that is used up).
    pub stock68: u16,
    /// Tile `i16 +0x66` (the costs, as stored before this call).
    pub costs: i16,
}

/// `IllegalProfit_lookup` 0x4FB880 (`this` = game `+0xA2C`): `rows` = `i32 +0x7BC`, `table` = `+0x7C4` (i32s),
/// `counter` = `i32 r+0x6C`, `row` = `u8 r+0x42`: `table[row * rows + min(counter >> 6, rows - 1)]`.
pub fn illegal_profit(counter: i32, row: u8, rows: i32, table: &[i32]) -> i32 {
    let mut v = counter >> 6;
    if rows <= v {
        v = rows - 1;
    }
    table[(i32::from(row) * rows + v) as usize]
}

// G9. The standalone simulation defaults to original arithmetic.
static FIX_G9: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_g9(on: bool) {
    FIX_G9.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn income_product(ctrl: Controller, i: &IllegalIncomeIn) -> (i64, i16) {
    let (m, bonus) = match ctrl {
        Controller::Hood { bonus, .. } => (skill_mult(ctrl, 50), bonus),
        _ => (100, 0),
    };
    let p = i64::from(i.size)
        .wrapping_mul(i64::from(m))
        .wrapping_mul(i64::from(i.profit))
        .wrapping_mul(i64::from(i.land_income));
    (p / 1_000_000, bonus)
}

/// G9: keep the full profit for the manager. Only the saved tile fields are signed words.
pub(crate) fn settlement(active: bool, ctrl: Controller, i: &IllegalIncomeIn, costs: i16, trend: u8) -> (i16, u16, i32, u8) {
    settle_with(active, ctrl, i, costs, trend, FIX_G9.load(std::sync::atomic::Ordering::Relaxed))
}

fn settle_with(active: bool, ctrl: Controller, i: &IllegalIncomeIn, costs: i16, trend: u8, fix: bool) -> (i16, u16, i32, u8) {
    const CASINO: u8 = 1;
    if !fix || i.kind != CASINO || !active {
        let (income, stock, _) = illegal_income(active, false, ctrl, i);
        let (profit, next) = crate::city_week::illegal_week_profit(income, costs, trend);
        return (income, stock, i32::from(profit), next);
    }
    let (base, bonus) = income_product(ctrl, i);
    let gross = base * i64::from(i.econ_pct) / 100 + i64::from(i.add) + i64::from(bonus);
    let profit = (gross - i64::from(costs)).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let stored = gross.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
    (stored, i.stock68, profit, crate::city_week::profit_trend(profit, trend))
}

/// `IllegalBusiness_income` 0x6ED5C0. Returns the income (`+0x64`), the new `+0x68`, and for type 12 the new
/// profit `+0x46 = income - costs` (other types leave `+0x46` alone).
pub fn illegal_income(active: bool, force: bool, ctrl: Controller, i: &IllegalIncomeIn) -> (i16, u16, Option<i16>) {
    if !active && !force {
        return (0, i.stock68, None);
    }
    let (base, bonus) = income_product(ctrl, i);
    let v = base as i16;
    let mut v = (i32::from(i.econ_pct) * i32::from(v) / 100) as i16;
    v = v.wrapping_add(i16::from(i.add));
    if !matches!(i.kind, 2 | 8 | 10) {
        v = v.wrapping_add(bonus);
    }
    let mut s68 = i.stock68;
    let mut p46 = None;
    if i.kind == 12 {
        if i32::from(s68) > i32::from(v) {
            s68 = s68.wrapping_sub(v as u16);
        } else {
            v = s68 as i16;
            s68 = 0;
        }
        p46 = Some(v.wrapping_sub(i.costs));
    }
    (v, s68, p46)
}

/// `IllegalBusiness_costs` 0x6ED7A0: 0 when the tile has neither a controller nor an owner. `base` = (game
/// `+0x9E8`)[land >> 4][`r+0x4D`], `extra` = `r+0x49`, `share` = `i16` (game `+0x9E0`)`+0x70 + 0x84 t + 2 g` with
/// g = `+0xF8` of the controlling gang (a hood's gang is its `+0x74`). The original crashes (reads the type of a
/// null controller) when there is an owner but no controller; this returns the 100 % costs then.
pub fn illegal_costs(
    ctrl: Controller,
    has_owner: bool,
    base: i16,
    extra: u8,
    state: u8,
    share: i16,
    pct_table: &[u8],
) -> i16 {
    legal_costs(ctrl, has_owner, base, extra, state, share, pct_table)
}

/// Where `LegalBusiness_week` credits the week's profit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Credit {
    /// Hood `+0x134` += profit.
    Hood,
    /// Gang `+0x4F0` (legal income) and cash `+0x514` += profit.
    Gang,
    /// The business's own bank `i32 +0x48` (no controller, or not a hood/gang).
    Bank,
}

/// Result of [`legal_week_close`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegalClose {
    /// `+0x56` and `+0x58` = income `+0x5C` − costs `+0x5E` (i16).
    pub profit: i16,
    pub credit: Credit,
    /// New `+0x48`.
    pub bank: i32,
    /// New trend byte `+0x50` (only changed on the bank path: −1 on a loss if > 0, +1 on a gain if < 15).
    pub trend: u8,
    /// Bank went negative: countdown `+0x34` = 8 (virtual `+0xBC`), virtual `+0xD8(1)` (bit 4 of `+0x28`),
    /// bank = 0, and the week counter `+0x5A` is not advanced.
    pub bankrupt: bool,
}

/// `LegalBusiness_week` 0x626DC0 after the income (0x627A20 with force 0) and costs (0x627C50); see the doc for
/// the steps before (type 0x96 skipped; a running countdown is decremented instead). Also sets `+0x51 = 1`, and
/// unless bankrupt `+0x5A += 1`.
pub fn legal_week_close(income: i16, costs: i16, ctrl: Controller, bank: i32, trend: u8) -> LegalClose {
    let profit = income.wrapping_sub(costs);
    let credit = match ctrl {
        Controller::Hood { .. } => Credit::Hood,
        Controller::Gang => Credit::Gang,
        _ => Credit::Bank,
    };
    if credit != Credit::Bank {
        return LegalClose { profit, credit, bank, trend, bankrupt: false };
    }
    let b = bank.wrapping_add(i32::from(profit));
    let t = if profit < 0 && trend != 0 {
        trend - 1
    } else if profit > 0 && trend < 0xF {
        trend + 1
    } else {
        trend
    };
    if b < 0 {
        LegalClose { profit, credit, bank: 0, trend: t, bankrupt: true }
    } else {
        LegalClose { profit, credit, bank: b, trend: t, bankrupt: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casino_profit_is_wide_until_the_save_fields() {
        let mut input = IllegalIncomeIn {
            kind: 1, land_income: 12_000, profit: 300, size: 100,
            econ_pct: 100, add: 10, stock68: 17, costs: 0,
        };
        let run = |i: &IllegalIncomeIn, fix| settle_with(true, Controller::Other, i, 500, 8, fix);
        assert_eq!(run(&input, false), (-29_526, 17, -30_026, 7));
        assert_eq!(run(&input, true), (i16::MAX, 17, 35_510, 9));
        input.econ_pct = 50;
        assert_eq!(run(&input, true), (18_010, 17, 17_510, 9));
        input.kind = 3;
        assert_eq!(run(&input, true), run(&input, false));
        input.kind = 1;
        input.land_income = 1;
        assert_eq!(run(&input, true), run(&input, false));
        assert_eq!(settle_with(false, Controller::Other, &input, 500, 8, true), (0, 17, -500, 7));
    }

    #[test]
    fn trend_and_bankrupt() {
        let c = legal_week_close(10, 30, Controller::None, 15, 3);
        assert_eq!(c, LegalClose { profit: -20, credit: Credit::Bank, bank: 0, trend: 2, bankrupt: true });
        let c = legal_week_close(30, 10, Controller::Other, 0, 15);
        assert_eq!(c, LegalClose { profit: 20, credit: Credit::Bank, bank: 20, trend: 15, bankrupt: false });
        let c = legal_week_close(5, 10, Controller::Gang, 7, 0);
        assert_eq!((c.profit, c.credit, c.bank), (-5, Credit::Gang, 7));
    }

    const PCT: [u8; 6] = [100, 90, 80, 70, 60, 50];
    const HOOD: Controller = Controller::Hood { skill_af: 200, skill_b5: 150, bonus: 25 };

    /// One `LegalBusiness_week` run: (income, stock68, stock66, costs, close). Record: `+0x34` 5, `+0x42` 12,
    /// `+0x44` 9, `+0x45` 3, `+0x58` 1500, `+0x64` 3; game `+0xA04` = 95.
    #[allow(clippy::too_many_arguments)]
    fn legal(
        ctrl: Controller,
        owner: bool,
        state: u8,
        land_income: i16,
        cost_base: i16,
        share: i16,
        size: u8,
        s68: u16,
        s66: u16,
        bank: i32,
        trend: u8,
    ) -> (Income, i16, LegalClose) {
        let i = LegalIncomeIn {
            land_income,
            size,
            mult: 1500,
            div: 3,
            add: 9,
            econ_pct: 95,
            stock68: s68,
            stock66: s66,
        };
        let inc = legal_income(income_active(state, 0, ctrl), false, ctrl, &i);
        let c = legal_costs(ctrl, owner, cost_base, 12, state, share, &PCT);
        (inc, c, legal_week_close(inc.income, c, ctrl, bank, trend))
    }

    /// Golden values: the original 0x626DC0 (with its 0x627A20 / 0x627C50) run in the emulator (EmuCall oracle)
    /// on a fabricated kind-3 tile (vtable 0x780AC0), economics record, tables and hood/gang (setup
    /// in docs/systems/business_week.md). Hood skills 200/150 -> multiplier 135; percent table [100,90,..,50].
    #[test]
    fn golden_legal_week() {
        // L1: hood, land row 400, costs 250 + 12, share 4 -> 70 %: income 18077, costs 183, hood +0x134 += 17894
        let (inc, c, cl) = legal(HOOD, false, 0, 400, 250, 4, 7, 4, 40, 1000, 5);
        assert_eq!(inc, Income { income: 18077, stock68: 0, stock66: 0 });
        assert_eq!(c, 183);
        assert_eq!(cl, LegalClose { profit: 17894, credit: Credit::Hood, bank: 1000, trend: 5, bankrupt: false });
        // L2: no controller, gang owner, bank 100: income 0 (stocks kept), costs 262, bankrupt (countdown 8,
        // +0x28 = 0x10, bank 0, trend 4, +0x5A not advanced)
        let (inc, c, cl) = legal(Controller::None, true, 0, 400, 250, 4, 7, 4, 40, 100, 5);
        assert_eq!(inc, Income { income: 0, stock68: 4, stock66: 40 });
        assert_eq!(c, 262);
        assert_eq!(cl, LegalClose { profit: -262, credit: Credit::Bank, bank: 0, trend: 4, bankrupt: true });
        // L3: gang controller (no income), state 1 (no extra), share 20 -> clamped -> 50 %: gang 5000 -> 4875
        let (inc, c, cl) = legal(Controller::Gang, false, 1, 400, 250, 20, 7, 4, 40, 1000, 5);
        assert_eq!((inc.income, c, cl.profit, cl.credit), (0, 125, -125, Credit::Gang));
        // L4: land row 1 (100), costs 60 + 12, stocks 500 / 900 partly used: 3423, 433, 450; costs 50
        let (inc, c, cl) = legal(HOOD, false, 0, 100, 60, 4, 3, 500, 900, 1000, 5);
        assert_eq!(inc, Income { income: 3423, stock68: 433, stock66: 450 });
        assert_eq!((c, cl.profit), (50, 3373));
        // L6: other controller type: multiplier 100, costs 100 %, bank path 0 -> 13160, trend stays 15
        let (inc, c, cl) = legal(Controller::Other, false, 0, 400, 250, 4, 7, 4, 40, 0, 15);
        assert_eq!((inc.income, c), (13422, 262));
        assert_eq!(cl, LegalClose { profit: 13160, credit: Credit::Bank, bank: 13160, trend: 15, bankrupt: false });
    }

    /// Golden values: the original 0x6ED5C0 / 0x6ED7A0 run in the emulator on a fabricated kind-2 tile (vtable
    /// 0x781600): size 6, land row 400, `+0x68` 100, `+0x66` 30; profit table rows = 4,
    /// [10,20,30,50,60,1000,70,80,90,100,110,300].
    #[test]
    fn golden_illegal() {
        let tab = [10, 20, 30, 50, 60, 1000, 70, 80, 90, 100, 110, 300];
        let inp = |kind, profit, add| IllegalIncomeIn {
            kind,
            land_income: 400,
            profit,
            size: 6,
            econ_pct: 95,
            add,
            stock68: 100,
            costs: 30,
        };
        // I1: type 12, hood (mult 218, bonus 25), counter 0x150 row 2 -> 300: income capped by the stock
        let p = illegal_profit(0x150, 2, 4, &tab);
        assert_eq!(p, 300);
        let a = income_active(0, 0, HOOD);
        assert_eq!(illegal_income(a, false, HOOD, &inp(12, p, 7)), (100, 0, Some(70)));
        // I2: type 3, counter 0x40 row 1 -> 1000
        let p = illegal_profit(0x40, 1, 4, &tab);
        assert_eq!(illegal_income(a, false, HOOD, &inp(3, p, 4)), (525, 100, None));
        // I3: type 8, gang controller, forced; counter 0x1000 clamped -> 50
        let p = illegal_profit(0x1000, 0, 4, &tab);
        let g = Controller::Gang;
        assert_eq!(illegal_income(income_active(0, 0, g), true, g, &inp(8, p, 1)), (12, 100, None));
        // I4: gang controller, not forced -> 0
        assert_eq!(illegal_income(income_active(0, 0, g), false, g, &inp(12, 300, 7)), (0, 100, None));
        // C1: hood whose gang has share 2 -> 90 %: (250 + 12) * 90 / 100
        assert_eq!(illegal_costs(HOOD, false, 250, 12, 0, 2, &PCT), 235);
        // C2: gang, share 0 -> 100 %, state 1 (no extra 5)
        assert_eq!(illegal_costs(g, false, 250, 5, 1, 0, &PCT), 250);
        // C3: other controller type -> 100 %
        assert_eq!(illegal_costs(Controller::Other, false, 250, 12, 0, 1, &PCT), 262);
    }

    #[test]
    fn percent_table() {
        let t = [10u8, 20, 30];
        assert_eq!(percent_of(0, &t), 10);
        assert_eq!(percent_of(1, &t), 10);
        assert_eq!(percent_of(3, &t), 30);
        assert_eq!(percent_of(9, &t), 30);
    }
}
