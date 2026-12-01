// SPDX-License-Identifier: GPL-3.0-or-later
//! The end of `Game_new_city` 0x654C50 after the police (seed 1, emulator draws 1269682..1269866):
//! `Fbi_investigations` 0x4F5AE0 (rest of row 0x65653D), 4 x `Gang_week_update` 0x6CFB30 (rows 0x656552,
//! 0x65656B, 0x656584, 0x65659D) and `Economy_capacity_shake` 0x46F070 (row 0x6565C3).
//!
//! All three are ported ([`fbi_investigations_rest`], [`gang_start_car_weeks`], [`capacity_shake`]); seed 1 is
//! draw-exact through the end (tests `fbi_investigations_seed1`, `gang_start_cars_seed1`, `new_city_end_seed1`).
//! What the emulator shows on seed 1:
//! - `Fbi_investigations` (after the event lists `+0x138`, empty here): 1 draw (0x4F6092, `rand() & 3`, the first
//!   gang of the sweep), 12 sweep draws (0x4F6155, one per person `Gang_list_people` 0x6D93B0 lists: boss `+0x488`,
//!   second `+0x48C`, then the lists `+0x13C`, `+0x15C`, `+0x1BC`, `+0xFC` (the HQ lieutenant), ...; 3 per gang),
//!   then 4 draws in 0x4F6220 (0x4F63E2: the accountant check, one per gang: the HQ run by the lieutenant).
//! - each `Gang_week_update`: 4 draws, the gang's start car `Car0D_week` 0x5FA3D0 → `Vehicle_week_reset`
//!   0x615B90 (`Pos_lane_spot` 0x607B10 2, `Vehicle_fill_slots` 0x6145C0 1, 0x615D15 1;
//!   `crate::vehicle_week::vehicle_week` on a car object placed by `Vehicle_place_at` 0x614E10 at the gang's
//!   `+0x2D0`). The rest of `Gang_week_update` on a new city takes no draws (emulator: only the car's 4; the
//!   end-of-`Game_new_city` seed equals the emulator's in `new_city_settings::settings_golden` and the seed goldens
//!   of `run33_newcity`); of it only the books are computed here (run 34 T: [`block_weeks`] = `Block_week` on the World for
//!   the HQ's takings, [`start_books`] for the wages and the finance close; every gang field of the 12 emulator
//!   goldens equal), not the suspicion / list weeklies. [`hq_takings`] is the closed form of the HQ's two tiles
//!   (run 29) the build used before.

use crate::rng::GameRng;
use crate::world::{Class, ObjData, ObjId, World};
use formats::save::objects::vehicle::Car;

/// The fixed skills `+0xAC..+0xB5` of the HQ lieutenant (type 0x1C; `super::hq::lieutenant_init`; the HQ pass
/// 0x6566A0 writes them out of order: `+0xAD` 8, `+0xAE` 0, `+0xAF` 0x28, `+0xB0` 0x14, `+0xB1` 8, `+0xB2` 0x10,
/// `+0xB5` 0x28, `+0xB4` 8, `+0xAC` 4, `+0xB3` 4; run 29: wage demand 96 for every gang = emulator `+0x4FC`).
pub const LIEUTENANT_SKILLS: [u8; 10] = [4, 8, 0, 0x28, 0x14, 8, 0x10, 4, 8, 0x28];

/// The fixed intelligence `+0x80` of the HQ lieutenant.
pub const LIEUTENANT_INTELLIGENCE: u8 = 0x80;

/// One person of the FBI sweep (`Gang_list_people` 0x6D93B0).
#[derive(Clone, Copy, Debug, Default)]
pub struct SweepPerson {
    /// `+0xA0` (bits 0–4: cop kills).
    pub a0: u32,
    /// Suspicion (`i16`).
    pub suspicion: i16,
    /// `+0x84` (0x40 wanted, 0x20 cop killer).
    pub f84: u32,
}

/// The controller (virtual `+0xA8`) of one legal business of a gang's list `+0x1DC`, as the accountant check
/// reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Runner {
    /// Person type `+0x0A`.
    pub kind: u8,
    /// Skill bytes `+0xAF`, `+0xB0`, `+0xB5`.
    pub skills: [u8; 3],
    /// `0x628580 + 0x628840 + 0x628B10` and `0x628650 + 0x628910 + 0x628BD0` of the business: its stocks `+0x64`,
    /// `+0x66`, `+0x68` (liquor, stolen goods, counterfeit money) its economics record deals in (record flags
    /// `+0x4E`, `+0x4F`, `+0x50`), and the room left for them (record `+0x4C` capacity ×1000 / ×100 minus the stocks, decompiles). A record with none of
    /// the three flags gives 0 / 0 (0 in a new city).
    pub sums: (i32, i32),
}

/// What [`fbi_investigations_rest`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FbiRest {
    pub start_gang: u8,
    pub swept: u32,
    pub wanted: u32,
    pub accountant_checks: u32,
    /// Checks that passed (`10 < rand() % 10 + 10·a / (a + b)`): the original then adds the business to a list
    /// (0x434F60, by 0x628A90 / 0x6287C0); not modelled (`TODO`), never true in a new city.
    pub accountant_hits: u32,
}

/// The end of `Fbi_investigations` 0x4F5AE0 from 0x4F6092 (`fbi_b4` = the FBI object's byte `+4`):
/// 1. `rand() & 3` = the first gang; the people of gang `(start + i) & 3`, `i = 0..3`, go into one list
///    (`people[g]` in `Gang_list_people` order);
/// 2. the sweep (as [`crate::crime_events::fbi_sweep`]): `+0xA0 & 0x1F < 11` → `(rand() & 0x3F) + 200 <
///    suspicion` makes him wanted (`+0x84 |= 0x40`); otherwise `+0x84 |= 0x20`, no draw;
/// 3. 0x4F6750 (no draws on seed 1, not decoded: `TODO`), then 0x4F6220: for each gang `g` in play (game
///    `+0x20C + g`), each legal business of `+0x1DC` whose controller is type 0x1C with `+0xAF + +0xB0 + +0xB5 +
///    0x3F < fbi_b4`: one draw `rand() % 10`, compared with `10·a / max(a + b, 1)` ([`Runner::sums`]). The list
///    sorts that follow (`List_sort` 0x40232E) take no draws.
pub fn fbi_investigations_rest(
    rng: &mut GameRng,
    fbi_b4: u8,
    people: &mut [Vec<SweepPerson>; 4],
    runners: &[Vec<Runner>; 4],
    in_play: [bool; 4],
) -> FbiRest {
    let mut out = FbiRest { start_gang: (rng.next() & 3) as u8, ..FbiRest::default() };
    for i in 0..4 {
        let g = (usize::from(out.start_gang) + i) & 3;
        for p in people[g].iter_mut() {
            out.swept += 1;
            if p.a0 & 0x1F < 0xB {
                if (rng.next() & 0x3F) + 200 < i32::from(p.suspicion) {
                    p.f84 |= 0x40;
                    out.wanted += 1;
                }
            } else {
                p.f84 |= 0x20;
            }
        }
    }
    for g in 0..4 {
        if !in_play[g] {
            continue;
        }
        for r in &runners[g] {
            let s = u32::from(r.skills[0]) + u32::from(r.skills[1]) + u32::from(r.skills[2]) + 0x3F;
            if r.kind != 0x1C || s >= u32::from(fbi_b4) {
                continue;
            }
            let (a, b) = r.sums;
            let d = if a + b == 0 { 1 } else { a + b };
            out.accountant_checks += 1;
            if 10 < rng.next() % 10 + a.wrapping_mul(10) / d {
                out.accountant_hits += 1;
            }
        }
    }
    out
}

/// What [`gang_start_car_weeks`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarWeeks {
    /// Cars given their weekly.
    pub cars: u32,
    /// Cars on which a branch [`crate::vehicle_week::vehicle_week`] does not model applied.
    pub partial: u32,
}

/// The four `Gang_week_update` 0x6CFB30 calls of a new city (rows 0x656552 .. 0x65659D), as far as they draw: the
/// gang's start cars' weekly `Car0D_week` 0x5FA3D0 ([`crate::vehicle_week::vehicle_week`]) on the car objects
/// made at step 22 ([`gang_start_car`]); `cars` lists them in gang order (`+0x19C` order within a gang).
pub fn gang_start_car_weeks(w: &mut World, cars: &[ObjId]) -> CarWeeks {
    let mut out = CarWeeks::default();
    for &id in cars {
        let mut map = w.place_map();
        out.cars += 1;
        if !crate::vehicle_week::vehicle_week(w, &mut map, id) {
            out.partial += 1;
        }
    }
    out
}

/// A gang's start car of `Gang_new_city_members` 0x6CC190 (step 22, before its boss): `Car0D_ctor` 0x5FA0D0 (colour
/// draw `rand() & 0xF` into `+0x54` bits 3..6), `Car0D_set_model(0)`, virtual `+0x3C` `Vehicle_place_at` 0x614E10
/// at the gang's HQ centre `+0x2D0` (sub 0x30 / 0x30), `+0x60` bit 7 draw; the car goes into the gang's vehicles
/// `+0x19C` (`police_car::new_gang_car`). `gang` = the gang object. Returns the car and its colour.
pub fn gang_start_car(w: &mut World, proto: &Car, gang: ObjId, hq: (i32, i32)) -> Option<(ObjId, u8)> {
    let at = crate::behaviour::Pos { x: hq.0 as i16, y: hq.1 as i16, sx: 0x30, sy: 0x30 };
    let id = new_start_car(w, proto, gang, at)?;
    let ObjData::Car(c) = &w.obj(id).data else { return None };
    let colour = ((crate::tick::vehicle_run::unpack_54(c.base.b_0) >> 3) & 0xF) as u8;
    Some((id, colour))
}

/// `police_car::new_gang_car` (model 0); it copies a car of the World, so the first one is made on a copy of the
/// World that holds `proto` (a car of the scenario) and moved over.
fn new_start_car(w: &mut World, proto: &Car, owner: ObjId, at: crate::behaviour::Pos) -> Option<ObjId> {
    if w.objects.iter().any(|o| matches!(o.data, ObjData::Car(_))) {
        let map = w.place_map_shared();
        return crate::police_car::new_gang_car(w, &map, owner, at, 0);
    }
    let mut wc = w.clone();
    wc.add_object(Class::Car, ObjData::Car(Box::new(proto.clone())), None);
    let map = wc.place_map_shared();
    let id = crate::police_car::new_gang_car(&mut wc, &map, owner, at, 0)?;
    let data = wc.objects[id.index()].data.clone();
    w.game.city.g_16f4 = wc.game.city.g_16f4;
    w.tile_marks = wc.tile_marks;
    w.rng = wc.rng;
    Some(w.add_object(Class::Car, data, Some((owner, "vehicles"))))
}

/// `Economy_capacity_shake` 0x46F070 (fastcall, `this` = the economy, game `+0x998`): for the business types of
/// group slots 0, 1, 3 and 7 (first `+0x24 + 4·slot`, count `+0x04 + 4·slot`), in type order, city capacity CC
/// (`+0x58`) = `(rand() % 21 + 90) · CC / 100` (C division), clamped to CC Min `+0x5C` (if below) or CC Max
/// `+0x60` (if above). One draw per type (seed 1: 117 + 33 + 1 + 1 = 152).
pub fn capacity_shake(w: &mut World) {
    let e = &mut w.game.economy;
    for slot in [0usize, 1, 3, 7] {
        let (first, n) = (e.group_first[slot] as usize, e.group_counts[slot] as usize);
        for k in first..first + n {
            let r = w.rng.next();
            let Some(b) = e.businesses.get_mut(k) else { continue };
            let (cc, lo, hi) = (b.i_58[0] as i32, b.i_58[1] as i32, b.i_58[2] as i32);
            let mut v = (r % 21 + 90).wrapping_mul(cc) / 100;
            if v < lo {
                v = lo;
            } else if hi < v {
                v = hi;
            }
            b.i_58[0] = v as u32;
        }
    }
}

/// What `Block_week` 0x5511A0 (`Game_new_city` runs it on every block between the drifts and the police, decomp
/// lines 1151..1165) books on one gang's books: only its two HQ tiles pay the gang (EmuNewCity5 set1 end map: every
/// other tile a gang owns has a type-0x0F controller, so its profit goes to the business's bank).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HqTakings {
    /// `LegalBusiness_week` 0x626DC0 on the HQ building (controller = the HQ lieutenant, type 0x1C): income −
    /// costs into his `+0x134`, which his `Gangster_week` 0x4C3AA0 (no skim: hostility = fear = 0x80) books into gang
    /// `+0x4F0` (kind 3 / 9). Set1: 1063 − 450 = 613 for every gang.
    pub legal: i32,
    /// `Illegal_business_week` 0x6EC580 on the HQ centre (`TileKind2`, type 10 = `TileKind2_set_type` 0x6EC500(10),
    /// controller and owner = the gang): no income for a gang controller, costs `IllegalBusiness_costs` 0x6ED7A0;
    /// gang `+0x4F4` and cash `+=` profit. Set1: −110 for every gang.
    pub illegal: i32,
}

/// `Block_week` 0x5511A0 on every block of the new city (`Game_new_city` rows 0x6564D4..0x656512, after the drifts),
/// on the World ([`crate::week::block_week_single`] per block in array order), with `economy` = the economy as
/// the drifts left it (the build runs this after the later steps that change the records: the tally and
/// `Economy_capacity_shake`; `Block_week` itself only reads it here). Each business tile gets its week (income,
/// costs, profit, bank, stocks, trend); the HQ building's profit goes to its runner's `+0x134` (type 0x1C) and the
/// HQ centre's (kind 2, controller the gang) to the gang's `+0x4F4` and cash. Returns per gang [`HqTakings`] (the
/// runner's legal takings, the gang's illegal profit), the runners, the counts and whether it drew.
///
/// The build runs it after the police / FBI weeklies, the start cars' weeks, the tally and the shake instead of in
/// place (the HQ runners are made after them, for the order serials); run 34 Y showed the order cannot matter on a
/// new city: `Block_week` draws only to build a lot or to clear a bankrupt business, and on a fresh city
/// - the only kind-1 lots are block centres (slot (2, 2): `centre_building`, the houses' 0x54C090 branch; the small
///   lots of 0x54C090 are kind 10), which the first pass leaves out, so no lot is built (and the second, "rebuilt"
///   pass never comes);
/// - a bank never goes below 0: the set-up banks are record `+0x68` × 10..90 % (or × 0..50 %) / 100 ≥ 0, the close
///   of a bank-credited business clamps at 0 (`legal_week_close`), a hood / gang credited one keeps its bank, so the
///   clear test (bank < 0) never holds;
/// - the land-value rescale never runs (the new blocks' building count `+0x6E` is 0);
/// - it writes only business-tile week fields, the runner's `+0x134` and the gang's `+0x4F4` / cash, none of which
///   the steps in between read (the FBI accountant check reads the stocks: 0 before and after, stocks only
///   decrease), and of what it reads they change only the economy records (swapped in here) and kind-8 controllers.
/// [`BlockWeek::draws`] and the counts are checked on many cities by `run34_newcity_week::block_week_order`.
pub fn block_weeks(w: &mut World, economy: &formats::save::economy::Economy) -> BlockWeek {
    let kept = std::mem::replace(&mut w.game.economy, economy.clone());
    let seed = w.rng.seed;
    let before: Vec<(Option<ObjId>, i32, i32)> = (0..w.gangs.len()).map(|g| gang_takings(w, g)).collect();
    let mut counts = crate::week::WeekCounts::default();
    for bi in 0..w.game.city.blocks.len() {
        let c = crate::week::block_week_single(w, bi);
        counts.legal_businesses += c.legal_businesses;
        counts.illegal_businesses += c.illegal_businesses;
        counts.lot_countdowns += c.lot_countdowns;
        counts.lots_to_build += c.lots_to_build;
        counts.businesses_cleared += c.businesses_cleared;
        counts.land_value_rescaled += c.land_value_rescaled;
    }
    w.game.economy = kept;
    let mut out = BlockWeek { counts, drew: w.rng.seed != seed, ..BlockWeek::default() };
    for (g, &(runner, legal0, illegal0)) in before.iter().enumerate() {
        let (_, legal, illegal) = gang_takings(w, g);
        out.takings.push(HqTakings { legal: legal.wrapping_sub(legal0), illegal: illegal.wrapping_sub(illegal0) });
        out.runners.push(runner);
    }
    out
}

/// `f` on the World with `economy` in place of its own (put back afterwards): the week tail's steps that run
/// before `Economy_capacity_shake` / the tally in the original but after them in the build.
pub fn with_economy<T>(w: &mut World, economy: &formats::save::economy::Economy, f: impl FnOnce(&mut World) -> T) -> T {
    let kept = std::mem::replace(&mut w.game.economy, economy.clone());
    let out = f(w);
    w.game.economy = kept;
    out
}

/// What [`block_weeks`] did.
#[derive(Clone, Debug, Default)]
pub struct BlockWeek {
    /// Per gang slot.
    pub takings: Vec<HqTakings>,
    /// Per gang slot: the HQ runner.
    pub runners: Vec<Option<ObjId>>,
    pub counts: crate::week::WeekCounts,
    /// The generator moved (a lot built or a business cleared: never on a new city, see [`block_weeks`]).
    pub drew: bool,
}

/// The gang's HQ runner (the first type-0x1C object of its list `+0x1BC`, World child list `t1c`), his `+0x134` and
/// the gang's `+0x4F4`.
fn gang_takings(w: &World, g: usize) -> (Option<ObjId>, i32, i32) {
    let Some(boss) = w.gangs.get(g).map(|s| s.boss) else { return (None, 0, 0) };
    let runner = w.obj(boss).child_list("t1c").first().copied();
    let legal = runner.map_or(0, |r| match &w.obj(r).data {
        ObjData::T1C(h) => h.f_134 as i32,
        _ => 0,
    });
    let illegal = match &w.obj(boss).data {
        ObjData::Gang(d) => d.illegal_income as i32,
        _ => 0,
    };
    (runner, legal, illegal)
}

/// The HQ size byte `+0x4C` (vt `+0x128` = 0x628D20 writes its argument there): 0x55 for a house, 0x76 / 0x71 /
/// 0x6C for a business of income group 15 / 16 / 17 (the HQ pass's new look argument).
pub fn hq_size(group: i32) -> u8 {
    match group {
        15 => 0x76,
        16 => 0x71,
        17 => 0x6C,
        _ => 0x55,
    }
}

/// [`HqTakings`] of gang `g` (`+0xF8` = `g`; its lieutenant's `+0x84 & 0x1F` = `g` too, `Gang_add_member`):
/// `building` / `centre` = the HQ tiles, `land_*` = their blocks' land values `+0x68` (`Block_week` passes the
/// block's), `record` = the HQ building's business record `+0x44` (a house: the residential record
/// `group_first[7]`, set1 170), `size` = [`hq_size`]. Read on the economy before `Economy_capacity_shake` (the
/// city capacity `+0x58` is the record's `mult`).
///
/// The HQ building's stocks `+0x66` / `+0x68` are 0: the kind-3 base constructor 0x626520 (also run by the house
/// ctor 0x58E880) zeroes both (`+0x66` word, `+0x68` dword; run 48 E), and the takings agree with the emulator
/// (set1: income 1063); a business HQ (kind 3, group 15..17) cannot occur (no income cell of the shipped table is 15..17,
/// run 34 Y2 `business_hq_is_unreachable`); the HQ tiles' own fields (`+0x46`, `+0x56`,
/// trend, bank) are not written back to the World's tiles.
pub fn hq_takings(e: &formats::save::economy::Economy, g: usize, record: u8, size: u8, land_building: u8, land_centre: u8) -> HqTakings {
    use crate::business_week::*;
    let cell = |t: &[Vec<i16>], land: u8, col: u8| t.get(usize::from(land >> 4)).and_then(|r| r.get(usize::from(col))).copied().unwrap_or(0);
    // gangs 4..7: their counts (0 in a game of up to four gangs, as the original's g > 3)
    let share = |b_70: &[u8; 16]| if g < crate::gang_slots::MAX_GANGS { i16::from_le_bytes([b_70[2 * g], b_70[2 * g + 1]]) } else { 0 };
    let mut out = HqTakings::default();
    if let Some(r) = e.businesses.get(usize::from(record)) {
        let lt = Controller::Hood { skill_af: LIEUTENANT_SKILLS[3], skill_b5: LIEUTENANT_SKILLS[9], bonus: 0 };
        let li = LegalIncomeIn {
            land_income: cell(&e.income_groups, land_building, r.profit_group),
            size,
            mult: r.i_58[0] as i32,
            div: r.i_58[3] as i32,
            add: r.b_3c[8],
            econ_pct: e.e_6c,
            stock68: 0,
            stock66: 0,
        };
        // a zero divisor faults in the original; no shipped record has one
        let income = if li.div == 0 { 0 } else { legal_income(true, false, lt, &li).income };
        let costs = legal_costs(lt, true, cell(&e.running_costs, land_building, r.b_3c[9]), r.b_3c[6], 0, share(&r.b_70), &e.market_share);
        out.legal = i32::from(legal_week_close(income, costs, lt, 0, 0).profit);
    }
    const HQ_TYPE: usize = 10;
    if let Some(r) = e.illegal.get(HQ_TYPE) {
        // the costs index the legal record array with the illegal type (quirk, as `crate::week`)
        let sh = e.businesses.get(HQ_TYPE).map_or(0, |b| share(&b.b_70));
        let costs = illegal_costs(Controller::Gang, true, cell(&e.running_costs, land_centre, r.b_41[12]), r.b_41[8], 0, sh, &e.market_share);
        out.illegal = i32::from(crate::city_week::illegal_week_profit(0, costs, 8).0);
    }
    out
}

/// What the week tail's `Gang_week_update` 0x6CFB30 leaves in a new-city gang's allowance `+0x518` (read from the
/// emulator's gang dump, EmuNewCity5 set1: `Gang_init`'s `money / 2` does not survive): the full weekly update runs
/// on the new gangs, so its finance close (`crate::gang_week::close_books`, [`crate::gang_week`]) sees the cash
/// after the week's takings (`+0x4F0` legal, `+0x4F4` illegal, [`hq_takings`]) and after `Gang_pay_wages`
/// 0x6D3D20 (`wage_bill` = [`super::people::start_wage_bill`]; full, half or nothing as
/// [`crate::hoods::pay_wages`]; the paid amount is `+0x4FC`), and subtracts the wages once more:
/// `(money + legal + illegal − wages − wages) · 4 / 5` (Opponents 1..3; `/ 2` at 0). Step 22 then puts the cash
/// `+0x514` back to its old value (docs/systems/new_city.md), so only `+0x518` (and the books `+0x4F0..`) keep the
/// week. Tax: 20 % of a positive week profit (none in set1).
pub fn start_allowance(money: i32, legal: i32, illegal: i32, wage_bill: i32, difficulty: crate::police::Difficulty) -> i32 {
    start_books(money, legal, illegal, wage_bill, difficulty).f_518
}

/// [`start_allowance`] with the whole finance close (books after it: `+0x4FC` = wages paid, tax).
pub fn start_books(money: i32, legal: i32, illegal: i32, wage_bill: i32, difficulty: crate::police::Difficulty) -> crate::gang_week::CloseResult {
    use crate::gang_week::{close_books, CloseInputs, GangBooks};
    let cash = money.wrapping_add(legal).wrapping_add(illegal);
    let paid = crate::hoods::pay_wages(wage_bill, cash).amount;
    let books = GangBooks { f_4f0: legal, f_4f4: illegal, f_4fc: paid, cash: cash.wrapping_sub(paid), ..GangBooks::default() };
    let inputs = CloseInputs {
        human: false,
        difficulty,
        campaign_land_value: None,
        election_cost_divisor: 4,
        lawyer_cost: None,
        accountant: None,
    };
    close_books(books, inputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EmuNewCity5 set1 (money 7500, Opponents 1): the four gangs' `+0x4F0`, `+0x4F4`, `+0x4FC` and `+0x518` at the
    /// end of `Game_new_city` (cash `+0x514` = 7500 for all four).
    #[test]
    fn start_allowance_set1() {
        let n = crate::police::Difficulty::Normal;
        let got: Vec<i32> = [1280, 1309, 1387, 1305].iter().map(|&w| start_allowance(7500, 613, -110, w, n)).collect();
        assert_eq!(got, vec![4354, 4308, 4183, 4314]);
    }
}
