// SPDX-License-Identifier: GPL-3.0-or-later
//! The goal-tree handlers of the computer gangs (docs/systems/gang_ai.md, "Goal handlers").
//!
//! The handlers walk the map and the object lists, so most of them can only run on a full world model. What is
//! here are the decisions whose inputs are a handful of numbers: which child a node creates, the money and stock
//! rules, the attack strategies and their random draws, the income classification of the rival intel records,
//! and the original bugs GA4–GA10 (each with a fix flag, `false` = play like the original).

use crate::rng::GameRng;

/// Debug names of the 61 node types (0x678900): 0..=56 are read from the install's exe (the AI log's names); 57–60
/// have handlers but no name, ours in brackets.
pub static GOAL_NAMES: GoalNames = GoalNames { cell: std::sync::OnceLock::new() };

/// [`GOAL_NAMES`]: an array of the names, built on first use (indexable, `.get(i)`, `.iter()`).
pub struct GoalNames {
    cell: std::sync::OnceLock<[&'static str; 61]>,
}

impl std::ops::Deref for GoalNames {
    type Target = [&'static str; 61];
    fn deref(&self) -> &[&'static str; 61] {
        self.cell.get_or_init(|| {
            const OWN: [&str; 4] = ["(Attack LBusiness)", "(Attack Accounts)", "(Stop Winner)", "(Hit Boss)"];
            let e = formats::tables::exe::ExeTexts::install();
            std::array::from_fn(|i| if i < 57 { e.goal_name(i).unwrap_or("?") } else { OWN[i - 57] })
        })
    }
}

/// What a handler returns to `GangTreeNode_expand` 0x6773F0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expand {
    /// 0: failed — the parent drops all its children and re-plans.
    Failed = 0,
    /// 1: planned / waiting for children.
    Planned = 1,
    /// 2: done — the node is removed.
    Done = 2,
}

/// Node types that no code ever creates (their handlers are dead): Legal Businesses, Attack Buildings, Attack
/// People, Police, Mayor, Recruit Known, Take Over Protection, Reporters, Religious. Evade Tax (4), Export Goods
/// (9) and Trade Goods (10) are created by Gain Money but have no handler (they fail at once).
pub const NEVER_CREATED: [u8; 9] = [17, 27, 28, 33, 35, 47, 48, 51, 52];

// ---------------------------------------------------------------------------------------------------------------
// Gain Money (1), Dump Assets (19)

/// Table 0x7BAE68: per personality byte `+0x4B6` (0..3), six (child type, the node's target money must exceed
/// this) pairs in order of preference. 4, 9, 10 have no handler.
pub const GAIN_MONEY_OPTIONS: [[(u8, i32); 6]; 4] = [
    [(15, 0), (12, 0), (4, 0), (6, 2000), (9, 0), (10, 0)],
    [(6, 2000), (4, 0), (15, 0), (12, 0), (9, 0), (10, 0)],
    [(6, 2000), (15, 0), (12, 0), (4, 0), (9, 0), (10, 0)],
    [(15, 0), (4, 0), (6, 2000), (12, 0), (9, 0), (10, 0)],
];

/// Dump Assets (19, 0x691DD0) children by `+0x4B6` (table 0x7BAF28): Sell Empty Land, Sack People, Close
/// Business, Sell Business — each only if no node of the type is in the tree. 20 and 5 always fail.
pub const DUMP_ASSETS_CHILDREN: [[u8; 4]; 4] = [[21, 20, 5, 13], [21, 20, 5, 13], [5, 21, 13, 20], [5, 21, 13, 20]];

/// Gain Money (0x695CE0) without children: `None` = the target is reached (budget `+0x518` ≥ target `+0x08`,
/// done), else the children it tries in order, each created with `+0x08` = target and kept if its handler does
/// not fail; the first one kept ends the list. First pass: the row's types not yet in the tree (tree byte
/// `+0x0C + type`) whose minimum is below the target; second pass: the same ignoring the tree, except Set Up
/// Illegal; last Dump Assets (19). Verified in the emulator (5 cases).
pub fn gain_money_attempts(row: u8, target: i32, budget: i32, in_tree: &[bool; 61]) -> Option<Vec<u8>> {
    if target <= budget {
        return None;
    }
    let opts = &GAIN_MONEY_OPTIONS[usize::from(row & 3)];
    let mut out: Vec<u8> = opts.iter().filter(|&&(t, min)| !in_tree[usize::from(t)] && min < target).map(|&(t, _)| t).collect();
    out.extend(opts.iter().filter(|&&(t, min)| t != 6 && min < target).map(|&(t, _)| t));
    out.push(19);
    Some(out)
}

/// Gain Money with children (re-run every turn): its children are deleted (re-plan next turn) when an option
/// ranked before the first child's type is now possible (not in the tree, minimum below the target).
pub fn gain_money_replan(row: u8, target: i32, first_child: u8, in_tree: &[bool; 61]) -> bool {
    for &(t, min) in &GAIN_MONEY_OPTIONS[usize::from(row & 3)] {
        if t == first_child {
            return false;
        }
        if !in_tree[usize::from(t)] && min < target {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------
// Expand Territory (14)

/// Expand Territory's data: `+0x08` blocks wanted in all, `+0x0A` blocks held at the last run (both i16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExpandTerritory {
    pub target: i16,
    pub held: i16,
}

impl ExpandTerritory {
    /// One run of 0x676690 with the gang's current block count (`BitGrid_count(+0x54C)`). On the first run
    /// (`held` = 0) the creator's `+0x08` (blocks to add) becomes a total. `Some(n)`: an Extort (15) child with
    /// `+0x08` = n blocks still wanted (the node is planned while the child lives); `None`: done.
    /// Verified in the emulator.
    pub fn run(&mut self, blocks: i16) -> Option<i16> {
        if self.held == 0 {
            self.target = self.target.wrapping_add(blocks);
        }
        self.held = blocks;
        if self.held < self.target {
            Some(self.target - self.held)
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Protection (18): Increase Protection (8)

/// Increase Protection (0x694A70), per block: the average attitude (0x5A4400) towards us of the controllers of the
/// block's inner tiles that we hold → the level stored in block byte `+0x65 + gang`: below 120 → 3, below 171 →
/// 2, else 1. (No controller: nothing is written.)
pub fn protection_level(average_attitude: i32) -> u8 {
    if average_attitude < 0x78 {
        3
    } else if average_attitude < 0xAB {
        2
    } else {
        1
    }
}

/// The protection set on our kind-3/9 tiles controlled by a type-0x0F person of ours (vt `+0x138`):
/// `PR (economics record +0x3A) × level × 50 / 100`.
pub fn protection_value(pr: i16, level: u8) -> i32 {
    i32::from(pr) * i32::from(level) * 0x32 / 100
}

// ---------------------------------------------------------------------------------------------------------------
// Costs used by the business handlers

/// Price of a lot or a set-up at a block with land value byte `v` (block `+0x68`, the high nibble counts):
/// `base × (v/16 + 15) / 15` (Set Up Legal with the type's "Set up" `+0x6C`; Set Up Illegal / New HQ on an empty
/// lot with economics record 150's `+0x6C`).
pub fn site_cost(base: i32, land_value: u8) -> i32 {
    base * (i32::from(land_value >> 4) + 15) / 15
}

/// The money a Donate order gives (0x55EC80): `land value nibble × 1250 + 2500`.
pub fn donation_amount(land_value: u8) -> i32 {
    i32::from(land_value >> 4) * 1250 + 2500
}

// ---------------------------------------------------------------------------------------------------------------
// Attack Enemy (26) and the attack nodes 54–60

/// `GangIntel_income_type` 0x6DF4C0 (weekly, from `Gang_week_update`): which attack node Attack Enemy uses
/// against gang g (intel record `+0x00`). `robbery` = g `+0x83C`, `protection` = g `+0x838`, `businesses` = the
/// sum of g's illegal businesses' i16 `+0x46` and its legal ones' vt `+0x154`. 54 Attack Robbery, 55 Attack
/// IBusiness, 56 Attack Protection, 57 (attack legal businesses). Verified in the emulator (5 cases).
pub fn income_type(robbery: i32, protection: i32, businesses: i32) -> u8 {
    if robbery > 0 {
        if robbery <= protection {
            if protection <= businesses { 55 } else { 56 }
        } else if robbery <= businesses {
            55
        } else {
            54
        }
    } else if protection < 0 {
        if businesses >= 0 { 55 } else { 57 }
    } else if businesses < protection {
        56
    } else {
        55
    }
}

/// The three attack nodes that pick a strategy from tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackKind {
    /// 55 Attack IBusiness (0x73C3B0) and 57 (0x73DEE0): strategies 0..4.
    Business,
    /// 56 Attack Protection (0x73D500): strategies 0..3.
    Protection,
}

impl AttackKind {
    /// rand() % 10 → strategy for War, Aggression, Cease Fire, and the strategy without a draw (Peace/Alliance).
    fn tables(self) -> ([u8; 10], [u8; 10], [u8; 10], u8) {
        match self {
            AttackKind::Business => (
                [0, 0, 0, 1, 1, 1, 2, 2, 3, 4],
                [0, 1, 1, 2, 2, 2, 2, 3, 3, 4],
                [1, 2, 2, 3, 3, 3, 4, 4, 4, 4],
                4,
            ),
            AttackKind::Protection => (
                [0, 0, 0, 0, 0, 1, 1, 1, 2, 3],
                [0, 0, 0, 1, 1, 1, 1, 2, 2, 3],
                [1, 1, 2, 2, 2, 3, 3, 3, 3, 3],
                3,
            ),
        }
    }
}

/// The strategies an attack node uses this turn against a gang we hold `stance` towards: one pass, two at War;
/// the second pass takes the first strategy − 1 (or + 1 from 0). 55/57 skip it all when the intel list of the
/// target's businesses is empty (no draws).
///
/// Bug GA4 (verified in the emulator): the `switch (stance)` has no `break`s, so War draws three numbers
/// (War, Aggression and Cease Fire tables) and Aggression two, and only the Cease Fire draw counts — the War and
/// Aggression tables are dead and strategy 0 only comes from the second pass. `fix_ga4`: one draw from the
/// stance's own table.
pub fn attack_strategies(kind: AttackKind, stance: u8, rng: &mut GameRng, fix_ga4: bool) -> Vec<u8> {
    let (war, aggression, cease_fire, default) = kind.tables();
    let first = match stance {
        2..=4 if fix_ga4 => {
            let t = match stance {
                4 => &war,
                3 => &aggression,
                _ => &cease_fire,
            };
            t[rng.below(10) as usize]
        }
        2..=4 => {
            // War and Aggression draw from their own tables, then fall through to the next case
            if stance == 4 {
                let _ = war[rng.below(10) as usize];
            }
            if stance >= 3 {
                let _ = aggression[rng.below(10) as usize];
            }
            cease_fire[rng.below(10) as usize]
        }
        _ => default,
    };
    let mut out = vec![first];
    if stance == 4 {
        out.push(if first == 0 { 1 } else { first - 1 });
    }
    out
}

/// The order types a strategy of 55 / 57 gives against each business the intel record lists (`+0x14` illegal /
/// `+0x34` legal list): 0 torch (28) the business and, for 55, its linked legal tile, at most 27 orders; 1 kill
/// (26) their controllers, at most 18; 2 explore (12) their blocks; 3 raid (21), at most 27; 4 bomb (25, flag 4)
/// up to 27 uncontrolled buildings of those blocks picked with `rand() % n` each.
pub const BUSINESS_STRATEGY_ORDER: [u8; 5] = [28, 26, 12, 21, 25];

/// 56's strategies: 0 smash up / torch / bomb (27 / 28 / 25 by temper 0 / 1 / 2) once per 11 × 11-block area of
/// the target's known territory; 1 raid (21) up to 27 random protected buildings (intel `+0x74`, `rand() % n`
/// each); 2 patrols (0x675A30, 8 blocks each, priority − 1); 3 extortion (18) of the whole known territory.
pub const PROTECTION_SMASH_BY_TEMPER: [u8; 3] = [27, 28, 25];

// ---------------------------------------------------------------------------------------------------------------
// Rob Business (12)

/// The picks of Rob Business (0x691F10): `gang size / 2` raids, each at candidate `rand() % n` of the remaining
/// `n` (`rand() % 100` when n ≥ 100), removed from the list after the pick. Returns indices into the original
/// candidate list. Nothing (and the node fails) when there is no candidate.
///
/// Bug GA5 (disassembly 0x691FD7..): nothing stops the loop when the candidates run out, so `rand() % 0` raises a
/// divide error (the original crashes) — `Err` here. `fix_ga5`: stop when the list is empty.
pub fn rob_business_picks(candidates: usize, gang_size: i32, rng: &mut GameRng, fix_ga5: bool) -> Result<Vec<usize>, DivideByZero> {
    let mut left: Vec<usize> = (0..candidates).collect();
    let mut out = Vec::new();
    if left.is_empty() {
        return Ok(out);
    }
    for _ in 0..gang_size / 2 {
        if left.is_empty() {
            if fix_ga5 {
                break;
            }
            return Err(DivideByZero);
        }
        let n = left.len() as i32;
        let k = if n < 100 { rng.below(n) } else { rng.below(100) };
        out.push(left.remove(k as usize));
    }
    Ok(out)
}

/// The original raised a divide-by-zero exception here (crash).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DivideByZero;

/// Manpower of the raids: `Tile_gang_bits(HQ tile, gang) + 2` (see [`tile_gang_bits`]).
pub fn raid_manpower(bits: u8) -> u8 {
    bits.wrapping_add(2)
}

// ---------------------------------------------------------------------------------------------------------------
// Consolidate Territory (24)

/// `Tile_gang_bits` 0x528FB0: the 2-bit field of gang g in tile byte `+0x3C`, used as extra manpower by
/// Consolidate Territory, Rob Business and the attack nodes. Bug GA10 (code-read): the field is masked but not
/// shifted down, so gangs 1–3 get 4×, 16×, 64× the value (gang 3 up to 192 men). `fix_ga10`: shift it down.
/// The field is the tile's attack counter of gang g: `Tile_attack_counter_bump` 0x529000 takes it 0 → 1, any other
/// value → 3 when the gang's people attack the building (`tick::building_attack`, `tick::order_report`);
/// the ctor 0x523FD0, `Tile_set_controller` 0x525710, `TileBuilding_reset` 0x5280F0 clear it, `TileBuilding_copy` 0x527A40 copies it
/// (the byte writes to a tile's `+0x3C` in the exe, InsnGrep run 50 c). 16..25 of ~6 110 buildings hold one in the shipped saves.
/// [`tile_gang_bits`] of map tile (x, y) whose `+0x3C` is `byte`; gangs 4..7 of a game of more gangs read their
/// counter from [`crate::gang_bits::tile_attack`] (run 82 z).
pub fn tile_gang_bits_at(w: &crate::world::World, x: i32, y: i32, byte: u8, gang: u8, fix_ga10: bool) -> u8 {
    if gang >= 4 {
        return crate::building_window::tile_index(w, x as i16, y as i16).map_or(0, |(bi, k)| crate::gang_bits::tile_attack(w, bi, k, usize::from(gang)));
    }
    tile_gang_bits(byte, gang, fix_ga10)
}

pub fn tile_gang_bits(byte: u8, gang: u8, fix_ga10: bool) -> u8 {
    if gang > 3 {
        return 0;
    }
    let v = byte & (3 << (2 * gang));
    if fix_ga10 { v >> (2 * gang) } else { v }
}

/// Consolidate Territory's orders around the HQ (0x4B0C40, priority bonus −2): when a street spot next to the HQ
/// is found (0x607530, which draws `rand() % 4` and up to two `rand() % 12`), a goto (0) with manpower m + 1 and
/// then m + 3 guard (1) orders of 4 men at the HQ (m = [`tile_gang_bits`] of the HQ tile); then always a patrol
/// (14) of the HQ block with 2 men. Returns (goto manpower, number of guard orders). Then, at priority 0, every
/// legal business (`+0x1DC`, re-sorted by profit group with a random pivot when there are ≥ 2) gets a guard order
/// (m + 1 men) and, when a street spot is found, a goto (m + 1).
pub fn consolidate_hq_orders(m: u8) -> (u8, u32) {
    (m.wrapping_add(1), u32::from(m) + 3)
}

// ---------------------------------------------------------------------------------------------------------------
// Buy weapons (45), Buy Vehicles (46)

/// Price table set by the game constructor 0x650EE0 (u16 game `+0x2542..`): weapons 3000, 2000, 750, 750, 100,
/// 500 and vehicles 3000, 3000, 5000 (0x651A39..0x651A9E); 0x530E00 indexes them. No other code writes game
/// `+0x2542..+0x2553` (no loader, run 48 C FieldUses), so these constants are the prices of every game.
pub const DEFAULT_WEAPON_PRICES: [i32; 6] = [3000, 2000, 750, 750, 100, 500];
pub const DEFAULT_VEHICLE_PRICES: [i32; 3] = [3000, 3000, 5000];

/// The gang's weapon stock as Buy weapons reads it: `+0x32C` (weapon 10), `+0x330` (9), `+0x334` (2), `+0x338`
/// (1), `+0x33C` (3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeaponStock {
    pub w10: i32,
    pub w9: i32,
    pub w2: i32,
    pub w1: i32,
    pub w3: i32,
}

/// What Buy weapons did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyWeapons {
    /// Nothing bought (returns 0: the node is dropped and made again next week).
    Nothing,
    /// Money spent (returns 0 as well).
    Bought,
    /// Not enough money: a Gain Money child with this target (returns 1 when the child is kept).
    NeedMoney(i32),
}

/// Buy weapons (0x4B76B0), money from the budget `+0x518` and the cash `+0x514`. Verified in the emulator.
///
/// With fewer weapons than members (n missing) it pays `price[4]` (100) for each — all n if the budget allows,
/// else as many as it can plus a Gain Money child for `100 × n`. With enough weapons and fewer than three per
/// weapon 9, the mix (percent of each of 10, 3, 1, 2 among the non-9 weapons) picks a price: weapon 1 under 25 %
/// → `price[2]`, weapon 3 under 40 % → `price[1]`, weapon 10 under 15 % → `price[0]`, else `price[3]`; two are
/// bought if the budget is above twice the price.
///
/// Bug GA6: the first case never adds the weapons it paid for, and the second always adds the two to weapon 1
/// (`+0x338`), whatever was paid. `fix_ga6`: add the missing weapons to weapon 1 and the pair to the weapon whose price
/// was paid. Which type the first case meant is not observable (the original adds nothing there): weapon 1 is a
/// choice of the fix (run 50 c). With an overdrawn budget the original's count is negative and only the money moves;
/// `fix_ga6` buys nothing then.
pub fn buy_weapons(
    stock: &mut WeaponStock,
    gang_size: i32,
    budget: &mut i32,
    cash: &mut i32,
    prices: &[i32; 6],
    fix_ga6: bool,
) -> BuyWeapons {
    let total = stock.w1 + stock.w3 + stock.w10 + stock.w9 + stock.w2;
    let missing = gang_size - total;
    if missing >= 1 {
        let p = prices[4];
        let mut affordable = *budget / p;
        if fix_ga6 {
            // an overdrawn budget buys nothing: a negative count would sell weapons the gang does not have
            affordable = affordable.max(0);
        }
        if missing < affordable {
            *budget -= missing * p;
            *cash -= missing * p;
            if fix_ga6 {
                stock.w1 += missing;
            }
            return BuyWeapons::Bought;
        }
        let spent = affordable * p;
        *budget -= spent;
        *cash -= spent;
        if fix_ga6 {
            stock.w1 += affordable;
        }
        return BuyWeapons::NeedMoney(p * missing);
    }
    if total >= stock.w9 * 3 {
        return BuyWeapons::Nothing;
    }
    let rest = total - stock.w9;
    let pct = |v: i32| if rest < 1 { 0 } else { v * 100 / rest };
    let (price, slot) = if pct(stock.w1) < 25 {
        (prices[2], 1)
    } else if pct(stock.w3) < 40 {
        (prices[1], 3)
    } else if pct(stock.w10) < 15 {
        (prices[0], 10)
    } else {
        (prices[3], 2)
    };
    let cost = price * 2;
    if cost >= *budget {
        return BuyWeapons::Nothing;
    }
    *budget -= cost;
    *cash -= cost;
    let target = if fix_ga6 {
        match slot {
            3 => &mut stock.w3,
            10 => &mut stock.w10,
            2 => &mut stock.w2,
            _ => &mut stock.w1,
        }
    } else {
        &mut stock.w1
    };
    *target += 2;
    BuyWeapons::Bought
}

/// What Buy Vehicles (0x4B79B0) does when the planning flagged a missing car (gang `+0x58C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyVehicle {
    /// A car of this model bought for this price and parked at the HQ (done).
    Car { model: u8, price: i32 },
    /// Gain Money child for the dearer model's price.
    NeedMoney(i32),
}

/// Buy Vehicles: with the dearer price (`vehicle[2]`, 5000) affordable, `rand() & 1` picks model 0 (for
/// `vehicle[0]`) or model 1 (for `vehicle[2]`); with only `vehicle[0]` affordable, model 0 without a draw. Every
/// bought car goes into the gang's vehicles `+0x19C` (0x42C4B0 = `PtrList_add_unique`, or the same inlined;
/// `crate::police_car::new_gang_car`; run 49 c4).
pub fn buy_vehicle(budget: i32, prices: &[i32; 3], rng: &mut GameRng) -> BuyVehicle {
    if prices[2] <= budget {
        if rng.next() & 1 == 0 {
            BuyVehicle::Car { model: 0, price: prices[0] }
        } else {
            BuyVehicle::Car { model: 1, price: prices[2] }
        }
    } else if prices[0] <= budget {
        BuyVehicle::Car { model: 0, price: prices[0] }
    } else {
        BuyVehicle::NeedMoney(prices[2])
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Assets (41)

/// The end of Assets (0x4B3C50): a Gain Money child with a target of 10 000 000 when the wage bill exceeds the
/// income. Bug GA7 (disassembly 0x4B42D8): the difference `wage bill − illegal income (+0x4F4) − legal income
/// (+0x4F0)` is computed on the low bytes only, so the test is "low byte ≠ 0" (when no Gain Money child exists)
/// and the "> 500" alternative can never hold. `fix_ga7`: the full difference, > 0 without a Gain Money child or
/// > 500 with one. The intended test cannot be observed (the only reader is this byte compare); the fix's form is a
/// choice (run 50 c).
pub fn assets_wants_money(wage_bill: i32, illegal_income: i32, legal_income: i32, has_gain_money: bool, fix_ga7: bool) -> bool {
    if fix_ga7 {
        let d = wage_bill - illegal_income - legal_income;
        return (!has_gain_money && d > 0) || d > 500;
    }
    let d = (wage_bill as u8).wrapping_sub(illegal_income as u8).wrapping_sub(legal_income as u8);
    (!has_gain_money && d != 0) || u32::from(d) > 500
}

/// HQ safety (0x4B5DA0, part of Assets): the HQ (or hideaway) tile, an illegal business known to another gang,
/// is given up when it is flagged 0x20, damaged, or `rand() % 20 == 0` (drawn only when another gang knows it and
/// the first two do not hold).
pub fn hq_compromised(flag_0x20: bool, damaged: bool, known_to_other: bool, rng: &mut GameRng) -> bool {
    flag_0x20 || damaged || (known_to_other && rng.below(20) == 0)
}

/// Racket upkeep (0x4B4500): a business owner (type 0x0F) of ours is disloyal when his attitude towards us is
/// above `3 × caution + 140`; the gang then intimidates (19, temper 0), torches (28, temper 1) or bombs (25,
/// temper 2) them.
pub fn owner_disloyal(attitude: u8, caution: u8) -> bool {
    u32::from(attitude) > u32::from(caution) * 3 + 0x8C
}

// ---------------------------------------------------------------------------------------------------------------
// Obtain Info (29)

/// Obtain Info's search budget: `max(1, (hour length − 1000) / (game +0x1878 × 8 + 1900)) × 9` blocks (unsigned
/// division).
pub fn info_search_budget(hour_length: u32, game_1878: u32) -> u32 {
    ((hour_length.wrapping_sub(1000)) / (game_1878.wrapping_mul(8).wrapping_add(1900))).max(1) * 9
}

/// Obtain Info with nothing known of the target's buildings: the search starts at the target's HQ (own HQ for
/// gang 15) moved by `rand() % 100 − 50` in x, then in y, clamped to 0..199 / 0..159 (tile units).
pub fn info_search_centre(hq: (i16, i16), rng: &mut GameRng) -> (i16, i16) {
    info_search_centre_in(crate::map_size::MapSize::FIXED, hq, rng)
}

/// [`info_search_centre`] clamped to the rule size's tiles (run 82 f: 200 × 160 unless a Fan large city).
pub fn info_search_centre_in(rule: crate::map_size::MapSize, hq: (i16, i16), rng: &mut GameRng) -> (i16, i16) {
    let x = (hq.0.wrapping_add((rng.below(100) - 50) as i16)).clamp(0, rule.tiles_w() as i16 - 1);
    let y = (hq.1.wrapping_add((rng.below(100) - 50) as i16)).clamp(0, rule.tiles_h() as i16 - 1);
    (x, y)
}

/// … then snapped by 0x60B040 within `(256 − gang +0x80) / 6 + 50` (1 if that is 0).
pub fn info_search_radius(gang_80: u8) -> i32 {
    let r = (0x100 - i32::from(gang_80)) / 6 + 0x32;
    if r == 0 { 1 } else { r }
}

// ---------------------------------------------------------------------------------------------------------------
// Officials (31), Court Cases (34), Elections (50)

/// Officials (0x4B10F0): with a police object (game `+0x29C`), the PoliceChief (38) child is wanted when, with
/// `v[g]` = the police chief's (`+0x48`) hostility − fear towards gang g, `v[me] + (temper − 1) × 64 > 128`, or more than two gangs
/// have a lower value than ours and that sum is > 0.
pub fn officials_wants_police_chief(v: &[i32], me: usize, temper: u8) -> bool {
    let better_liked = v.iter().filter(|&&x| x < v[me]).count();
    let s = v[me] + (i32::from(temper) - 1) * 0x40;
    s > 0x80 || (better_liked > 2 && s > 0)
}

/// Court Cases (0x4B2E90): the weight of an open case = from its involved people of our gang (`+0x84 & 0x1F`),
/// the **last** one's: accountant / lawyer / lieutenant 3, gangster / hood `(skill +0x10C > 32) + 1`, boss 4; any
/// other type of ours aborts the handler (`None`). `people`: (type, vt `+0x10C`) of ours in list order.
pub fn case_importance(people: &[(u8, i32)]) -> Option<i32> {
    let mut w = 0;
    for &(t, s) in people {
        w = match t {
            0x1A | 0x1B | 0x1F => 3,
            0x1C | 0x1D => i32::from(s > 0x20) + 1,
            0x1E => 4,
            _ => return None,
        };
    }
    Some(w)
}

/// Elections (0x6AFA90): a candidate who is not leading withdraws when his votes are at most 4/5 of the leader's.
pub fn election_withdraws(my_votes: i32, leader_votes: i32) -> bool {
    my_votes <= (leader_votes << 2) / 5
}

/// Elections: the gang only enters when it holds at least `g_const_election_min_blocks`, fewer than 4 candidates
/// run (game `+0x2555` ≤ 3) and its cash `+0x514` exceeds the weekly cost (campaign land value / divisor).
pub fn election_may_enter(blocks: i32, min_blocks: i32, candidates: u8, cash: i32, cost: i32) -> bool {
    blocks >= min_blocks && candidates <= 3 && cash > cost
}

// ---------------------------------------------------------------------------------------------------------------
// Dead handlers kept for reference (never created, see NEVER_CREATED)

/// Take Over Protection (48, 0x73C020): among the other gangs we are not at Peace with (stance ≠ 1; Alliance
/// counts), the one we are most hostile to (strictly more replaces; the first one found starts). `present`: the
// game slot holds a gang (the original has no such test; not reachable: the handler is never created, and the four
/// slots always hold a gang object; run 47 V2).
pub fn take_over_target(me: usize, stance: &[u8], hostility: &[u8], present: &[bool]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for g in 0..present.len() {
        if g == me || stance[g] == 1 || !present[g] {
            continue;
        }
        if best.map_or(true, |b| hostility[b] < hostility[g]) {
            best = Some(g);
        }
    }
    best
}

/// Recruit Known (47, 0x73BB10): runs when the gang has more than `(6 − temper) × 5` members and then
/// `rand() & 7 == 0` (drawn only when the size test passes).
pub fn recruit_known_runs(gang_size: i32, temper: u8, rng: &mut GameRng) -> bool {
    gang_size > (6 - i32::from(temper)) * 5 && rng.next() & 7 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(types: &[u8]) -> [bool; 61] {
        let mut t = [false; 61];
        for &x in types {
            t[usize::from(x)] = true;
        }
        t
    }

    /// Golden values: 0x695CE0 in the emulator (EmuTrace, `GangTreeNode_expand` stubbed to "kept"), the first
    /// child created and its target.
    #[test]
    fn gain_money_golden() {
        assert_eq!(gain_money_attempts(0, 5000, 1000, &tree(&[])).unwrap()[0], 15);
        assert_eq!(gain_money_attempts(0, 1500, 1000, &tree(&[15, 12])).unwrap()[0], 4);
        assert_eq!(gain_money_attempts(1, 1500, 1000, &tree(&[4])).unwrap()[0], 15);
        assert_eq!(gain_money_attempts(0, 5000, 5000, &tree(&[])), None);
        // every option already in the tree: second pass, Set Up Illegal skipped
        assert_eq!(gain_money_attempts(2, 5000, 0, &tree(&[4, 6, 9, 10, 12, 15])).unwrap()[0], 15);
        assert_eq!(gain_money_attempts(2, 1500, 0, &tree(&[])).unwrap(), vec![15, 12, 4, 9, 10, 15, 12, 4, 9, 10, 19]);
        assert!(gain_money_replan(0, 5000, 12, &tree(&[])));
        assert!(!gain_money_replan(0, 5000, 12, &tree(&[15])));
        assert!(!gain_money_replan(1, 1500, 4, &tree(&[])));
    }

    /// Golden values: 0x676690 in the emulator (child Extort kept; 7 blocks held).
    #[test]
    fn expand_territory_golden() {
        let mut e = ExpandTerritory { target: 10, held: 0 };
        assert_eq!(e.run(7), Some(10));
        assert_eq!(e, ExpandTerritory { target: 17, held: 7 });
        let mut e = ExpandTerritory { target: 11, held: 3 };
        assert_eq!(e.run(7), Some(4));
        assert_eq!(e, ExpandTerritory { target: 11, held: 7 });
        let mut e = ExpandTerritory { target: 7, held: 4 };
        assert_eq!(e.run(7), None);
    }

    /// Golden values: 0x6DF4C0 in the emulator on a fabricated gang (two illegal businesses 100 + 200).
    #[test]
    fn income_type_golden() {
        assert_eq!(income_type(0, 250, 300), 55);
        assert_eq!(income_type(0, 500, 300), 56);
        assert_eq!(income_type(400, 100, 300), 54);
        assert_eq!(income_type(0, -10, -50), 57);
        assert_eq!(income_type(200, 250, 300), 55);
    }

    /// Golden values: 0x73D500 (Attack Protection) in the emulator, seed 0x1234: War draws three numbers
    /// (15256, 25789, 4789), Aggression two, Cease Fire one, Peace none (GA4).
    #[test]
    fn attack_strategy_golden() {
        let mut r = GameRng::new(0x1234);
        assert_eq!(attack_strategies(AttackKind::Protection, 4, &mut r, false), vec![3, 2]);
        assert_eq!(r.seed, 313_876_441);
        let mut r = GameRng::new(0x1234);
        assert_eq!(attack_strategies(AttackKind::Protection, 3, &mut r, false), vec![3]);
        assert_eq!(r.seed, 1_690_128_974);
        let mut r = GameRng::new(0x1234);
        assert_eq!(attack_strategies(AttackKind::Protection, 2, &mut r, false), vec![3]);
        assert_eq!(r.seed, 999_831_591);
        let mut r = GameRng::new(0x1234);
        assert_eq!(attack_strategies(AttackKind::Protection, 1, &mut r, false), vec![3]);
        assert_eq!(r.seed, 0x1234);
        // fixed: one draw from the War table (15256 % 10 = 6 -> 1)
        let mut r = GameRng::new(0x1234);
        assert_eq!(attack_strategies(AttackKind::Protection, 4, &mut r, true), vec![1, 0]);
        assert_eq!(r.seed, 999_831_591);
        let mut r = GameRng::new(0x1234);
        assert_eq!(attack_strategies(AttackKind::Business, 4, &mut r, false), vec![4, 3]);
    }

    #[test]
    fn overdrawn_budget_buys_no_weapons() {
        let start = WeaponStock { w10: 0, w9: 0, w2: 0, w1: 1, w3: 0 };
        let run = |fix| {
            let (mut st, mut budget, mut cash) = (start, -900, 5000);
            let r = buy_weapons(&mut st, 4, &mut budget, &mut cash, &DEFAULT_WEAPON_PRICES, fix);
            (st, budget, cash, r)
        };
        let ask = BuyWeapons::NeedMoney(DEFAULT_WEAPON_PRICES[4] * 3);
        // with the fix nothing is bought, sold or paid; the money goal is still made
        assert_eq!(run(true), (start, -900, 5000, ask));
        // the original's arithmetic is kept without it
        assert_eq!(run(false), (start, 0, 5900, ask));
    }

    /// Golden values: 0x4B76B0 in the emulator (Gang_size stubbed): money, stock and the Gain Money target.
    #[test]
    fn buy_weapons_golden() {
        let p = DEFAULT_WEAPON_PRICES;
        let (mut b, mut c) = (5000, 5000);
        let mut s = WeaponStock::default();
        assert_eq!(buy_weapons(&mut s, 10, &mut b, &mut c, &p, false), BuyWeapons::Bought);
        assert_eq!((b, c, s), (4000, 4000, WeaponStock::default()));
        let (mut b, mut c) = (500, 500);
        assert_eq!(buy_weapons(&mut s, 10, &mut b, &mut c, &p, false), BuyWeapons::NeedMoney(1000));
        assert_eq!((b, c), (0, 0));
        let mut s = WeaponStock { w10: 1, w9: 2, w2: 0, w1: 1, w3: 1 };
        let (mut b, mut c) = (10000, 10000);
        assert_eq!(buy_weapons(&mut s, 4, &mut b, &mut c, &p, false), BuyWeapons::Bought);
        assert_eq!((b, c, s.w1, s.w3), (6000, 6000, 3, 1));
        let mut s = WeaponStock { w10: 1, w9: 2, w2: 0, w1: 1, w3: 1 };
        let (mut b, mut c) = (3000, 3000);
        assert_eq!(buy_weapons(&mut s, 4, &mut b, &mut c, &p, false), BuyWeapons::Nothing);
        assert_eq!((b, s.w1), (3000, 1));
        // fixed: the pair goes to weapon 3, the missing ones to weapon 1
        let mut s = WeaponStock { w10: 1, w9: 2, w2: 0, w1: 1, w3: 1 };
        let (mut b, mut c) = (10000, 10000);
        buy_weapons(&mut s, 4, &mut b, &mut c, &p, true);
        assert_eq!((s.w1, s.w3), (1, 3));
        let mut s = WeaponStock::default();
        let (mut b, mut c) = (5000, 5000);
        buy_weapons(&mut s, 10, &mut b, &mut c, &p, true);
        assert_eq!(s.w1, 10);
    }

    #[test]
    fn rob_business_ga5() {
        let mut r = GameRng::new(7);
        assert_eq!(rob_business_picks(1, 6, &mut r, false), Err(DivideByZero));
        let mut r = GameRng::new(7);
        assert_eq!(rob_business_picks(1, 6, &mut r, true), Ok(vec![0]));
        let mut r = GameRng::new(7);
        let mut r2 = GameRng::new(7);
        let a = r2.below(5) as usize;
        let picks = rob_business_picks(5, 4, &mut r, false).unwrap();
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0], a);
        assert_eq!(rob_business_picks(0, 8, &mut r, false), Ok(vec![]));
    }

    #[test]
    fn small_rules() {
        assert_eq!(tile_gang_bits(0b1011_0110, 1, false), 4);
        assert_eq!(tile_gang_bits(0b1011_0110, 1, true), 1);
        assert_eq!(tile_gang_bits(0xC0, 3, false), 192);
        assert_eq!(consolidate_hq_orders(0), (1, 3));
        assert!(assets_wants_money(0x1_0100, 0x80, 0x80, false, false) == false);
        assert!(assets_wants_money(0x1_0100, 0x80, 0x80, false, true));
        assert!(assets_wants_money(300, 20, 30, false, false));
        assert!(!assets_wants_money(5000, 100, 100, true, false));
        assert!(assets_wants_money(5000, 100, 100, true, true));
        assert_eq!(site_cost(1000, 0x3F), 1200);
        assert_eq!(donation_amount(0x2A), 5000);
        assert_eq!(protection_level(119), 3);
        assert_eq!(protection_level(170), 2);
        assert_eq!(protection_level(171), 1);
        assert_eq!(protection_value(40, 3), 60);
        assert!(officials_wants_police_chief(&[200, 10, 10, 10], 0, 0));
        assert!(!officials_wants_police_chief(&[150, 200, 200, 200], 0, 0));
        assert!(officials_wants_police_chief(&[150, 10, 10, 10], 0, 0));
        assert!(officials_wants_police_chief(&[150, 200, 200, 200], 0, 1));
        assert_eq!(case_importance(&[(0x1E, 0), (0x1D, 40)]), Some(2));
        assert_eq!(case_importance(&[(0x1E, 0), (0x21, 0)]), None);
        assert!(election_withdraws(80, 100));
        assert!(!election_withdraws(81, 100));
        assert_eq!(take_over_target(0, &[0, 1, 3, 0], &[0, 250, 120, 200], &[true; 4]), Some(3));
        assert_eq!(info_search_budget(12000, 0), 45);
        assert_eq!(info_search_radius(255), 50);
        let mut r = GameRng::new(1);
        let mut r2 = GameRng::new(1);
        let (dx, dy) = (r2.below(100) - 50, r2.below(100) - 50);
        assert_eq!(info_search_centre((10, 150), &mut r), ((10 + dx as i16).clamp(0, 199), (150 + dy as i16).clamp(0, 159)));
        let mut r = GameRng::new(3);
        assert!(!recruit_known_runs(30, 0, &mut r));
        assert_eq!(r.seed, 3);
        assert_eq!(NEVER_CREATED.len(), 9);
        assert_eq!(GOAL_NAMES[60], "(Hit Boss)");
        for row in DUMP_ASSETS_CHILDREN {
            let mut s = row;
            s.sort();
            assert_eq!(s, [5, 13, 20, 21]);
        }
    }
}
