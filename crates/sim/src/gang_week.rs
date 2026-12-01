// SPDX-License-Identifier: GPL-3.0-or-later
//! A gang's end-of-week bookkeeping (docs/systems/gang_week.md): the finance close (campaign cost, lawyer cost,
//! 20 % tax, accountant's cut, cash), suspicion decay, attitude decay and the "best ever" records. Read from the
//! disassembly of `Gang_week_update` 0x6CFB30 (tail at 0x6D10DA), `Accountant_tax_cut` 0x4BF180,
//! `Gang_campaign_land_value` 0x6DD210.
//!
//! Field names are gang offsets (`f_4f0` = `i32` at gang `+0x4F0`); their meanings (from the writers) are on the
//! save's gang fields (`formats::save::objects::person`, run 49 c3): A..D below; E / F / G only in part.

use crate::police::Difficulty;

/// The gang fields the finance close reads and writes (all `i32`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GangBooks {
    /// `+0x4F0`, this week's legal income (kinds 3 / 9; the FBI compares `+0x4F4` with it).
    pub f_4f0: i32,
    /// `+0x4F4`, this week's illegal income (kind-2 businesses).
    pub f_4f4: i32,
    /// `+0x4F8`, this week's other income (property sales, goods sales).
    pub f_4f8: i32,
    /// `+0x4FC`, this week's wages (`Gang_pay_wages` 0x6D3D20); the lawyer's weekly cost is added here.
    pub f_4fc: i32,
    /// `+0x500`, expense.
    pub f_500: i32,
    /// `+0x504`, expense (the election campaign cost is added here).
    pub f_504: i32,
    /// `+0x508`, expense.
    pub f_508: i32,
    /// `+0x514`, cash. Negative cash eliminates the gang in `Week_end`.
    pub cash: i32,
}

/// The gang's accountant (`Opt<type 0x1A>` at gang `+0x488`), as far as the tax step needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accountant {
    /// Intelligence byte `+0x80`.
    pub intelligence: u8,
    /// Bit 0x80 of `+0x84` set: no cut (the arrested bit, `crime_events::flag84::ARRESTED`; run 47 V2).
    pub disabled: bool,
    /// Dword at accountant `+0xF8` is non-zero: the "Evade Tax" switch (`OrgSet_evade_tax` 0x680530 stores 0 / 1 as
    /// a dword, `actions::set_evade_tax`; run 47 V2).
    pub f_f8_set: bool,
}

/// Everything besides the books that the finance close uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseInputs {
    pub human: bool,
    pub difficulty: Difficulty,
    /// Gang `+0x4CB` (running for mayor) and the sum of land values (block `+0x68`) over the gang's territory
    /// blocks (bit grid at gang `+0x54C`), see [`campaign_land_value`].
    pub campaign_land_value: Option<i32>,
    /// `Constants.txt` "election cost divisor" (global 0x902814, 4 in the shipped file). Must not be 0.
    pub election_cost_divisor: i32,
    /// Result of `0x75DA90` on the gang's `+0x48C` object (type 0x1B) if present: added to `+0x4FC`.
    /// Decoded as `gang_week_update::lawyer_bribes_week` (run 47 V2: the pointer).
    pub lawyer_cost: Option<i32>,
    pub accountant: Option<Accountant>,
}

/// Result of [`close_books`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseResult {
    pub books: GangBooks,
    /// The campaign could not be paid: gang `+0x4CB` = 0 and the gang is removed from the candidates
    /// (`Election_withdraw` 0x4BC0A0).
    pub campaign_dropped: bool,
    /// `+0x50C`: 20 % of the week's profit (0 for a loss).
    pub tax: i32,
    /// The accountant's cut (0x4BF180); also stored in the accountant's history and added to gang `+0x830`.
    pub accountant_cut: i32,
    /// `+0x510`: tax actually paid = `tax - accountant_cut`.
    pub tax_paid: i32,
    /// `+0x518`: the AI's spending budget for the next turn (the goal handlers test and lower it, e.g. Gain Money
    /// target vs. `+0x518`, hiring `+0x518 -= +0x7E`, docs/systems/gang_ai.md; run 47 V2).
    pub f_518: i32,
}

/// Campaign cost for one week: sum of land values / divisor (C division; the game crashes on divisor 0).
pub fn campaign_cost(land_value_sum: i32, divisor: i32) -> i32 {
    land_value_sum.wrapping_div(divisor)
}

/// `0x6DD210`: sum of block `+0x68` (land value byte) over the blocks whose bit is set in the gang's territory
/// grid (`+0x54C`); `blocks` row by row (`y` outer), as in the original.
pub fn campaign_land_value(territory: impl IntoIterator<Item = bool>, land_value: impl IntoIterator<Item = u8>) -> i32 {
    territory
        .into_iter()
        .zip(land_value)
        .filter(|(t, _)| *t)
        .map(|(_, v)| i32::from(v))
        .sum()
}

/// `0x4BF180`: the accountant keeps `intelligence * tax / 256` (C division, i.e. rounded toward zero) of the tax.
pub fn accountant_cut(a: Accountant, tax: i32) -> i32 {
    if a.disabled {
        return 0;
    }
    let p = i32::from(a.intelligence).wrapping_mul(tax);
    (p + ((p >> 31) & 0xFF)) >> 8
}

/// The finance part of the weekly gang update (0x6D10DA–0x6D1243), in the original order.
pub fn close_books(b: GangBooks, i: CloseInputs) -> CloseResult {
    let mut b = b;
    let mut campaign_dropped = false;
    if let Some(sum) = i.campaign_land_value {
        let cost = campaign_cost(sum, i.election_cost_divisor);
        let left = b.cash.wrapping_sub(cost);
        if left < 0 {
            campaign_dropped = true;
        } else {
            b.cash = left;
            b.f_504 = b.f_504.wrapping_add(cost);
        }
    }
    if let Some(c) = i.lawyer_cost {
        b.f_4fc = b.f_4fc.wrapping_add(c);
    }
    let profit = b
        .f_4f8
        .wrapping_sub(b.f_508)
        .wrapping_sub(b.f_504)
        .wrapping_sub(b.f_4fc)
        .wrapping_sub(b.f_500)
        .wrapping_add(b.f_4f4)
        .wrapping_add(b.f_4f0);
    let tax = if profit < 0 { 0 } else { profit.wrapping_mul(20) / 100 };
    let accountant_cut = match i.accountant {
        // 0x6D1196: no cut when `acc+0xF8 == 0 && !GangIsAi(gang)` (0x46C4B0 = GangIsAi, players byte `+0x5FC + i`
        // = 1 for a computer gang): computer gangs always use their accountant, the human only with `+0xF8` set.
        // Verified on the saves: gang 2 (computer, `+0xF8` byte 0) pays tax − cut (docs/systems/save_pairs.md).
        Some(a) if a.f_f8_set || !i.human => accountant_cut(a, tax),
        _ => 0,
    };
    let tax_paid = tax.wrapping_sub(accountant_cut);
    b.cash = b.cash.wrapping_sub(tax_paid);
    let f_518 = if i.difficulty == Difficulty::Easy {
        b.cash.wrapping_sub(b.f_4fc).wrapping_sub(b.f_500) / 2
    } else {
        b.cash.wrapping_sub(b.f_500).wrapping_sub(b.f_4fc).wrapping_mul(4) / 5
    };
    CloseResult { books: b, campaign_dropped, tax, accountant_cut, tax_paid, f_518 }
}

/// Weekly suspicion decay (0x6D04C2): `s += s / -10` (i16 C division), then at least 0.
pub fn decay_suspicion(s: i16) -> i16 {
    let r = s.wrapping_add(s / -10);
    if r < 0 { 0 } else { r }
}

/// Weekly decay of the gang's own attitude byte `+0x18 + g` toward each gang `g` (0x6D07B3): values above 90 lose
/// 4, but the gang's setter (vtable `+0x68` = 0x6DF6C0) never goes below 106 — so 91..=109 all become 106.
pub fn decay_gang_attitude(v: u8) -> u8 {
    if v <= 0x5A {
        return v;
    }
    let w = v.saturating_sub(4);
    if w < 0x6A { 0x6A } else { w }
}

/// Weekly change of byte `+0x44` of each building in the gang's list `+0x1FC` (kind-2 tiles): `(f_830 - 1000) / 1000`
/// added with byte wrap-around (0x6D130D). `f_830` = gang `+0x830` (accountant cuts are added to it).
pub fn kind2_byte_delta(f_830: i32) -> u8 {
    (f_830.wrapping_sub(1000) / 1000) as u8
}

/// The "best ever" records (signed maxima) updated at the end of the week (0x6D1249–0x6D12CC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Records {
    /// `+0x4D4`: most blocks with the gang's presence byte (block `+0x6A + gang`) non-zero.
    pub blocks: i32,
    /// `+0x4D8`: largest gang size (`Gang_size` 0x6D8B80, stored in `+0x528`).
    pub size: i32,
    /// `+0x4DC`: largest net worth (`Gang_net_worth` 0x6DD2A0, `gang_week_update::net_worth_record`; run 47 V2).
    pub f_4dc: i32,
    /// `+0x4E0`: largest `+0x4F0 + +0x4F4` (weekly income).
    pub income: i32,
}

impl Records {
    pub fn update(&mut self, blocks: i32, size: i32, v_6dd2a0: i32, f_4f0: i32, f_4f4: i32) {
        self.blocks = self.blocks.max(blocks);
        self.size = self.size.max(size);
        self.f_4dc = self.f_4dc.max(v_6dd2a0);
        self.income = self.income.max(f_4f4.wrapping_add(f_4f0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> CloseInputs {
        CloseInputs {
            human: true,
            difficulty: Difficulty::Normal,
            campaign_land_value: None,
            election_cost_divisor: 4,
            lawyer_cost: None,
            accountant: None,
        }
    }

    #[test]
    fn tax_and_cash() {
        let b = GangBooks { f_4f0: 1000, f_4f4: 2000, f_4f8: 500, f_4fc: 300, f_500: 200, cash: 10_000, ..Default::default() };
        let r = close_books(b, inputs());
        // profit 3000 -> tax 600
        assert_eq!(r.tax, 600);
        assert_eq!(r.books.cash, 9400);
        // (9400 - 200 - 300) * 4 / 5
        assert_eq!(r.f_518, 7120);
        let loss = GangBooks { f_508: 9999, ..b };
        assert_eq!(close_books(loss, inputs()).tax, 0);
    }

    #[test]
    fn accountant() {
        let a = Accountant { intelligence: 200, disabled: false, f_f8_set: false };
        assert_eq!(accountant_cut(a, 600), 468);
        assert_eq!(accountant_cut(Accountant { disabled: true, ..a }, 600), 0);
        // Human gang with f_f8 == 0: no cut; a computer gang always gets it.
        let b = GangBooks { f_4f0: 1000, cash: 0, ..Default::default() };
        let human = CloseInputs { human: true, accountant: Some(a), ..inputs() };
        assert_eq!(close_books(b, human).accountant_cut, 0);
        let ai = CloseInputs { human: false, accountant: Some(a), ..inputs() };
        assert_eq!(close_books(b, ai).accountant_cut, 156);
        let human_f8 = CloseInputs { human: true, accountant: Some(Accountant { f_f8_set: true, ..a }), ..inputs() };
        assert_eq!(close_books(b, human_f8).accountant_cut, 156);
    }

    #[test]
    fn decays() {
        assert_eq!(decay_suspicion(255), 230);
        assert_eq!(decay_suspicion(9), 9);
        assert_eq!(decay_suspicion(-5), 0);
        assert_eq!(decay_gang_attitude(90), 90);
        assert_eq!(decay_gang_attitude(91), 106);
        assert_eq!(decay_gang_attitude(200), 196);
        // no accountant savings: -1 every week
        assert_eq!(kind2_byte_delta(0), 0xFF);
        assert_eq!(kind2_byte_delta(1999), 0);
        assert_eq!(kind2_byte_delta(3500), 2);
        assert_eq!(kind2_byte_delta(-1500), 0xFE);
    }

    /// Golden values: the original code 0x6D10DA..0x6D1335 run in the emulator (EmuCall oracle mode) on the same
    /// fabricated gang; see docs/systems/gang_week.md "Verified".
    #[test]
    fn golden() {
        let b = GangBooks {
            f_4f0: 4000,
            f_4f4: 7000,
            f_4f8: 1500,
            f_4fc: 800,
            f_500: 600,
            f_504: 100,
            f_508: 250,
            cash: 20_000,
        };
        // The emulated case got the accountant's cut, so either its players byte said computer-controlled or its
        // accountant +0xF8 was set (the set-up was not recorded): with the corrected condition, f_f8_set.
        let a = Accountant { intelligence: 150, disabled: false, f_f8_set: true };
        let i = CloseInputs {
            campaign_land_value: Some(1234),
            lawyer_cost: Some(333),
            accountant: Some(a),
            ..inputs()
        };
        let r = close_books(b, i);
        assert_eq!(r.books.cash, GOLDEN_A[0]);
        assert_eq!(r.books.f_504, GOLDEN_A[1]);
        assert_eq!(r.books.f_4fc, GOLDEN_A[2]);
        assert_eq!(r.tax, GOLDEN_A[3]);
        assert_eq!(r.tax_paid, GOLDEN_A[4]);
        assert_eq!(r.f_518, GOLDEN_A[5]);
        // Easy, broke: the campaign is dropped, AI gang without accountant credit.
        let b2 = GangBooks { cash: 100, f_4f0: 50, f_508: 3000, ..Default::default() };
        let i2 = CloseInputs {
            human: false,
            difficulty: Difficulty::Easy,
            campaign_land_value: Some(4000),
            accountant: Some(a),
            ..inputs()
        };
        let r2 = close_books(b2, i2);
        assert!(r2.campaign_dropped);
        assert_eq!(r2.books.cash, GOLDEN_B[0]);
        assert_eq!(r2.tax, GOLDEN_B[1]);
        assert_eq!(r2.f_518, GOLDEN_B[2]);
    }

    // From the emulator runs (cash, +0x504, +0x4FC, tax, tax paid, +0x518); the accountant cut was 1184 in the
    // original too (accountant history +0xB0 and gang +0x830 both 1184).
    const GOLDEN_A: [i32; 6] = [18855, 408, 1133, 2021, 837, 13697];
    // (cash, tax, +0x518); gang +0x4CB was cleared.
    const GOLDEN_B: [i32; 3] = [100, 0, 50];
}
