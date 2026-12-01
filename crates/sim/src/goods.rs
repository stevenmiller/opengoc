// SPDX-License-Identifier: GPL-3.0-or-later
//! Weekly goods delivery and sale (`GoodsWeek` 0x41E260; docs/systems/goods.md).
//!
//! Each gang has a goods ledger (game `+0x84A4 + 0x8C * gang`, the gang's `GangStats` start at its `+0x20`). Once a
//! week the goods that arrived (liquor, stolen goods, counterfeit — the business table columns "Liquor", "Stolen",
//! "C.feit") are put into the gang's buildings, what does not fit is carried over, and the ledger's three sale
//! counters are turned into money. The functions here reproduce the arithmetic and the visiting order exactly,
//! including two quirks of the original (see [`run_pass`] and docs/systems/goods.md).

/// The three kinds of goods, in the order the game handles them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Good {
    /// Ledger `+0x40/+0x64`; stored in building `+0x68` (hundredths).
    Liquor = 0,
    /// Ledger `+0x44/+0x68`.
    Stolen = 1,
    /// Ledger `+0x48/+0x6C`.
    Counterfeit = 2,
}

/// Unit price of the weekly sale (the ladder in 0x41E260): the more is sold, the lower the price.
pub fn unit_price(quantity: i32) -> i32 {
    match quantity {
        i32::MIN..=700 => 90,
        701..=1500 => 85,
        1501..=2300 => 80,
        2301..=3100 => 75,
        3101..=3900 => 70,
        3901..=4700 => 65,
        4701..=5500 => 60,
        _ => 50,
    }
}

/// Money from the weekly sale of the ledger counters `+0x7C`, `+0x80`, `+0x84`: the liquor / stolen goods /
/// counterfeit sold this week, 100 × the amount of each export delivery (flag bit 2) that arrived at an open building
/// or a kind-8 tile (`goods_delivery::goods_update`, 0x41F3D0 / 0x41F5D0 / 0x41F7D0).
/// The quantities are divided by 100, 50 and 10 (C division, truncating) and multiplied by [`unit_price`] of the
/// undivided quantity. The game adds the result to gang `+0x4F8` (weekly income) and `+0x514` (cash), in i32.
pub fn sale_income(sold: [i32; 3]) -> i32 {
    let a = (sold[0] / 100).wrapping_mul(unit_price(sold[0]));
    let b = (sold[1] / 50).wrapping_mul(unit_price(sold[1]));
    let c = (sold[2] / 10).wrapping_mul(unit_price(sold[2]));
    a.wrapping_add(b).wrapping_add(c)
}

/// The two pending counters of one good: `first` (`+0x40 + 4k`) is used up before `second` (`+0x64 + 4k`).
/// (Deliveries with flag bit 2 go to `second`: bit 2 is the `flag` argument of `GoodsLedger_add_deliveries` 0x41DB30,
/// 1 for the export plan's deliveries (0x41D830 / 0x41D930 / 0x41DA30), 0 for the weekly moves between the gang's
/// buildings of `GoodsLedger_recalc_capacity` 0x41A1D0 (`goods_ledger`); all 532 items in 517 saves are such moves:
/// flag 0, kind-2 / 6 to kind-2 tiles; run 49 d6.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pending {
    pub first: i32,
    pub second: i32,
}

impl Pending {
    pub fn total(&self) -> i32 {
        self.first.wrapping_add(self.second)
    }

    /// Takes `amount` that was put into a building: from `first` while it is non-zero, the rest from `second`
    /// (`second` may go negative, as in the original).
    pub fn take(&mut self, amount: i32) {
        if self.first == 0 {
            self.second = self.second.wrapping_sub(amount);
        } else if amount > self.first {
            let rest = amount - self.first;
            self.first = 0;
            self.second = self.second.wrapping_sub(rest);
        } else {
            self.first -= amount;
        }
    }
}

/// One building visited by a pass: whether it qualifies (vtable `+0x88` flag 0x100 set, `+0xC8` false, an owner
/// via `+0xA8` that is not a gang boss, and for the liquor pass over the gang's `+0x1FC` list also business type
/// byte `+0x54` == 0x0C) and its value: free space for the good (capacity × 10 − stored, in crates).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub eligible: bool,
    pub value: i32,
}

/// How a pass hands out goods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// Demand below the total free space: every building gets `demand × value / capacity`, plus one for the first
    /// `bonus` buildings with a non-zero value (`bonus` from [`proportional_bonus`]).
    Proportional { demand: i32, capacity: i32 },
    /// Demand at least the total free space (and the overflow pass over the gang's `+0x23C` list): every building
    /// gets its whole free space.
    Fill,
}

/// The number of +1 extras in a proportional pass: the remainder of `capacity / demand` (CRT `div` 0x76A760 with
/// the arguments in that order — not the shortfall of the rounding, an original quirk).
pub fn proportional_bonus(capacity: i32, demand: i32) -> i32 {
    let mut rem = capacity % demand;
    if capacity < 0 && rem > 0 {
        rem -= demand;
    }
    rem
}

/// Runs one pass over a list of buildings and returns the amounts put into them, in visiting order
/// `(slot index, amount)`.
///
/// `carry` is the original's register EDI, shared by all passes of one call of 0x41E260 (start with 0): it holds
/// the last amount and is only cleared after an add in a proportional pass. So in a fill pass, and in a
/// proportional pass before its first add, a building that does not qualify receives the previous amount again
/// (an original bug, reproduced). `bonus` is the counter of [`proportional_bonus`] (only used by proportional
/// passes; the counterfeit good's two lists `+0x1FC` and `+0x1DC` share one counter).
pub fn run_pass(pass: Pass, slots: &[Slot], carry: &mut i32, bonus: &mut i32) -> Vec<(usize, i32)> {
    let mut adds = Vec::new();
    for (i, s) in slots.iter().enumerate() {
        if s.eligible {
            *carry = s.value;
            if let Pass::Proportional { demand, capacity } = pass {
                if s.value != 0 {
                    *carry = demand.wrapping_mul(s.value) / capacity;
                    if *bonus != 0 {
                        *bonus -= 1;
                        *carry += 1;
                    }
                }
            }
        }
        if *carry != 0 {
            adds.push((i, *carry));
            if matches!(pass, Pass::Proportional { .. }) {
                *carry = 0;
            }
        }
    }
    adds
}

/// End of the weekly delivery: what is still pending is added to the backlog counters (`+0x4C..+0x54` and
/// `+0x70..+0x78`), as the original does after the passes.
pub fn carry_over(pending: [Pending; 3], backlog: &mut [Pending; 3]) {
    for (p, b) in pending.iter().zip(backlog.iter_mut()) {
        b.first = b.first.wrapping_add(p.first);
        b.second = b.second.wrapping_add(p.second);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_ladder() {
        assert_eq!(unit_price(-5), 90);
        assert_eq!(unit_price(700), 90);
        assert_eq!(unit_price(701), 85);
        assert_eq!(unit_price(5500), 60);
        assert_eq!(unit_price(5501), 50);
    }

    #[test]
    fn sale_income_golden() {
        // Golden values: the original 0x41E260 run in the emulator (EmuCall oracle, docs/systems/goods.md) with
        // gang +0x4F8 = 1000 and +0x514 = 5000 gave 36040/40040 and 32650/36650.
        assert_eq!(1000 + sale_income([650, 3000, 6000]), 36040);
        assert_eq!(5000 + sale_income([-150, 701, 4700]), 36650);
    }

    #[test]
    fn take_from_pending() {
        let mut p = Pending { first: 7, second: 5 };
        p.take(3);
        assert_eq!(p, Pending { first: 4, second: 5 });
        p.take(6);
        assert_eq!(p, Pending { first: 0, second: 3 });
        p.take(10);
        assert_eq!(p, Pending { first: 0, second: -7 });
    }

    #[test]
    fn proportional_pass() {
        let slots = [
            Slot { eligible: true, value: 30 },
            Slot { eligible: false, value: 99 },
            Slot { eligible: true, value: 0 },
            Slot { eligible: true, value: 70 },
        ];
        // demand 10 into capacity 100: bonus = 100 % 10 = 0 -> 3 and 7
        let (mut carry, mut bonus) = (0, proportional_bonus(100, 10));
        let adds = run_pass(Pass::Proportional { demand: 10, capacity: 100 }, &slots, &mut carry, &mut bonus);
        assert_eq!(adds, vec![(0, 3), (3, 7)]);
        // demand 7: bonus = 100 % 7 = 2 -> 30*7/100 = 2 (+1), 70*7/100 = 4 (+1)
        let (mut carry, mut bonus) = (0, proportional_bonus(100, 7));
        let adds = run_pass(Pass::Proportional { demand: 7, capacity: 100 }, &slots, &mut carry, &mut bonus);
        assert_eq!(adds, vec![(0, 3), (3, 5)]);
    }

    #[test]
    fn fill_pass_repeats_into_ineligible() {
        let slots = [Slot { eligible: true, value: 5 }, Slot { eligible: false, value: 0 }, Slot { eligible: true, value: 0 }];
        let mut carry = 0;
        let mut bonus = 0;
        let adds = run_pass(Pass::Fill, &slots, &mut carry, &mut bonus);
        assert_eq!(adds, vec![(0, 5), (1, 5)]);
        assert_eq!(carry, 0);
    }
}
