// SPDX-License-Identifier: GPL-3.0-or-later
//! Hoods: generation of new hoods, skill summaries, wages and loyalty, recruiting, gang size and the wage bill
//! (docs/systems/hoods.md). Read from `HoodGen_roll` 0x4F2730, `HoodBase_week` 0x460300, the skill methods of
//! the hood vtables (0x6F95C0, 0x6F9620, 0x6FA0A0, 0x461B20), the recruit order 0x4CF0A0, `Gang_size` 0x6D8B80,
//! `Gang_wage_bill` 0x6D3B20 and `Gang_pay_wages` 0x6D3D20.
//!
//! Person offsets used here (all hood classes share the `HoodBase` part):
//! `+0x18 + g` hostility towards gang `g`, `+0x1C + g` fear of gang `g` (actor bytes), `+0x7C` suspicion (`i16`),
//! `+0x7E` wage paid (`i16`), `+0x80` intelligence, `+0x84` flags (bits 0–4 gang index, 0xF = no gang),
//! `+0x9A` wage demanded (`i16`), `+0x9C` loyalty, `+0x9D` weeks counter, `+0xAC..+0xB5` skills (0x1C/0x1D/0x1F).

use crate::rng::GameRng;
use crate::world::{ObjData, ObjId, World};
use formats::tables::hoods::CharacterGeneration;

/// The hood classes (type byte `+0x0A`), named after the debug panel 0x719F90.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoodClass {
    /// 0x1A "accountant" (gang `+0x488`).
    Accountant,
    /// 0x1B "lawyer" (gang `+0x48C`).
    Lawyer,
    /// 0x1C "gangster": a gang member under a lieutenant, or one running a business.
    Gangster,
    /// 0x1D: a plain hood (gang member without a role, or a person for hire).
    Hood,
    /// 0x1E "gang leader": the gang object itself.
    Boss,
    /// 0x1F "lieutenant".
    Lieutenant,
}

impl HoodClass {
    pub fn from_type(t: u8) -> Option<HoodClass> {
        Some(match t {
            0x1A => HoodClass::Accountant,
            0x1B => HoodClass::Lawyer,
            0x1C => HoodClass::Gangster,
            0x1D => HoodClass::Hood,
            0x1E => HoodClass::Boss,
            0x1F => HoodClass::Lieutenant,
            _ => return None,
        })
    }

    /// Classes with the ten skill bytes `+0xAC` (the others rate everything by intelligence).
    pub fn has_skills(self) -> bool {
        matches!(self, HoodClass::Gangster | HoodClass::Hood | HoodClass::Lieutenant)
    }

    /// Base of the weekly wage demand (0x460300): 100 for accountant, lawyer and lieutenant, 50 for hoods and
    /// gangsters, 0 for the boss (who never demands a wage).
    pub fn wage_base(self) -> i32 {
        match self {
            HoodClass::Accountant | HoodClass::Lawyer | HoodClass::Lieutenant => 100,
            HoodClass::Gangster | HoodClass::Hood => 50,
            HoodClass::Boss => 0,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Generation

/// Result of [`roll`] (`HoodGen_roll` 0x4F2730).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rolled {
    /// Index of the `Character Generation` type used.
    pub kind: usize,
    /// `+0x80`.
    pub intelligence: u8,
    /// `+0xAC..`, only for persons of type 0x1C, 0x1D, 0x1F (no random draws otherwise).
    pub skills: Option<[u8; 10]>,
}

/// Weighted pick of a hood type: `r = rand() % total`, then walk the types subtracting weights while
/// `r >= weight` (0x4F2730 with type −1). A total of 0 is a divide error in the original (panics here).
pub fn roll_kind(cg: &CharacterGeneration, rng: &mut GameRng) -> usize {
    let mut r = rng.below(cg.total_weight);
    let mut k = 0;
    // The original stops as soon as r reaches 0 (so a type of weight 0 after the pick is skipped too).
    while r != 0 {
        let w = cg.types[k].weight;
        if r < w {
            break;
        }
        r -= w;
        k += 1;
    }
    k
}

/// `HoodGen_roll` 0x4F2730 (`this` = the `Character Generation` table at game `+0x86EC`): picks a type unless
/// `forced` is given, then intelligence = min + rand() % range and, when `with_skills` (person type 0x1C, 0x1D or
/// 0x1F), skill slot `i` = min[i] + rand() % range[i], in slot order. The sums are stored as bytes (wrap mod 256).
/// Skill row `i` of the table goes to slot `i` (`formats::tables::hoods::SKILL_SLOTS`): BUGS.md G1.
pub fn roll(cg: &CharacterGeneration, forced: Option<usize>, with_skills: bool, rng: &mut GameRng) -> Rolled {
    let kind = forced.unwrap_or_else(|| roll_kind(cg, rng));
    let t = &cg.types[kind];
    let intelligence = t.intelligence_min.wrapping_add(rng.below(t.intelligence_range)) as u8;
    let skills = with_skills.then(|| {
        let mut s = [0u8; 10];
        for (i, v) in s.iter_mut().enumerate() {
            *v = t.skill_min[i].wrapping_add(rng.below(t.skill_range[i])) as u8;
        }
        s
    });
    Rolled { kind, intelligence, skills }
}

// ---------------------------------------------------------------------------------------------------------------
// Skill summaries (hood vtable slots +0x10C, +0x110, +0x13C)

/// The skills of a person as the rating methods see them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Abilities {
    pub intelligence: u8,
    /// `None` for accountant, lawyer and boss (their slots +0x10C / +0x110 return `intelligence >> 2`).
    pub skills: Option<[u8; 10]>,
}

impl Abilities {
    /// Intelligence on the 0..63 skill scale (0x461B20 / 0x461B30: `+0x80 >> 2`).
    pub fn intelligence_skill(&self) -> i32 {
        i32::from(self.intelligence >> 2)
    }

    /// Slot +0x10C: 0x6F95C0 = (intelligence/4 + sum of the ten skills) / 11 (C division); 0x461B20 otherwise.
    pub fn average(&self) -> i32 {
        match &self.skills {
            Some(s) => (self.intelligence_skill() + s.iter().map(|&v| i32::from(v)).sum::<i32>()) / 11,
            None => self.intelligence_skill(),
        }
    }

    /// Slot +0x110: 0x6F9620 = max(intelligence/4, best skill); 0x461B30 (`intelligence >> 2`) otherwise.
    pub fn highest(&self) -> i32 {
        match &self.skills {
            Some(s) => self.intelligence_skill().max(i32::from(*s.iter().max().unwrap())),
            None => self.intelligence_skill(),
        }
    }

    /// Slot +0x13C: 0x6FA0A0 = number of skills above 52 (rating 8 and up); 0x463440 returns 0 for the others.
    pub fn strong_skills(&self) -> i32 {
        match &self.skills {
            Some(s) => s.iter().filter(|&&v| v > 0x34).count() as i32,
            None => 0,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Weekly wage demand and loyalty (HoodBase_week 0x460300, for hoods that belong to a gang)

/// What the weekly wage/loyalty step reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WageInputs {
    pub class: HoodClass,
    pub abilities: Abilities,
    /// Hostility byte `+0x18 + g` towards the hood's own gang.
    pub hostility: u8,
    /// Fear byte `+0x1C + g` of the hood's own gang.
    pub fear: u8,
}

/// The wage a hood thinks he is worth this week:
/// `base + (intelligence + highest − fear + hostility + average) / 4 + 10 × strong skills` (C division).
pub fn wage_demand(i: &WageInputs) -> i32 {
    let a = &i.abilities;
    let sum = i32::from(a.intelligence) + (a.highest() - i32::from(i.fear)) + i32::from(i.hostility) + a.average();
    i.class.wage_base() + sum / 4 + a.strong_skills() * 10
}

/// Hood fields changed by [`wage_week`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WageState {
    /// `+0x7E` wage paid (set by the player / AI, 0x4633B0; equal to the demand when hired, 0x6D8D10).
    pub paid: i16,
    /// `+0x9A` wage demanded.
    pub demanded: i16,
    /// `+0x9C` loyalty.
    pub loyalty: u8,
}

/// Result of [`wage_week`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WageOutcome {
    pub state: WageState,
    /// Underpaid by more than 20: hostility towards the own gang +4 (vtable +0x6C = 0x5A2B10, clamped 0..255).
    pub hostility_up: bool,
}

/// 0x460300 (part): the demand never falls below the wage paid and is raised to the new `demand` only when that
/// is more than 20 above it. Then, with `gap = demanded − paid`: `gap ≤ 0` → loyalty +4; `1..=20` → nothing;
/// `> 20` → loyalty falls by 4, 8, 16, 32 or 64 for `paid × 100 / demanded` ≥ 77, ≥ 52, ≥ 27, ≥ 2, below 2, and
/// hostility towards the gang rises by 4. Loyalty is clamped to 0..255.
pub fn wage_week(s: WageState, demand: i32) -> WageOutcome {
    let mut demanded = s.demanded;
    if demanded < s.paid {
        demanded = s.paid;
    }
    if i32::from(demanded) + 20 < demand {
        demanded = demand as i16;
    }
    let gap = i32::from(demanded) - i32::from(s.paid);
    let mut loyalty = s.loyalty;
    let mut hostility_up = false;
    if gap < 21 {
        if gap < 1 {
            loyalty = loyalty.saturating_add(4);
        }
    } else {
        let pct = i32::from(s.paid) * 100 / i32::from(demanded);
        let delta = match pct {
            77.. => -4,
            52..=76 => -8,
            27..=51 => -16,
            2..=26 => -32,
            _ => -64,
        };
        loyalty = (i32::from(loyalty) + delta).clamp(0, 255) as u8;
        hostility_up = true;
    }
    WageOutcome { state: WageState { paid: s.paid, demanded, loyalty }, hostility_up }
}

/// After [`wage_week`]: a hood that is not under arrest (`+0x84 & 0x80`) leaves the gang (0x6D87A0) when his
/// loyalty is below 16 or the "leave" flag `+0x84 & 0x100000` is set.
pub fn leaves_gang(loyalty: u8, arrested: bool, leave_flag: bool) -> bool {
    !arrested && (loyalty < 16 || leave_flag)
}

/// `+0x7C` suspicion decay of every hood per week (0x460300; same formula as the gang's, `gang_week`):
/// `s + s / −10`, not below 0.
pub fn decay_suspicion(s: i16) -> i16 {
    let v = s.wrapping_add(s / -10);
    v.max(0)
}

/// `+0xA0` ageing of every hood per week (0x460300, run 35 M3; the saved byte holds all 8 bits): bits 5–7 count
/// the weeks; when they are full (7) they wrap to 0 and bits 0–4 (the cop-killer count,
/// [`crate::crime_events::cop_killer_add`]) fall by 1 unless 0. Emulator: `tests/run35_week_fields.rs` (the saved
/// `+0xA0` of every hood after `Week_end` equal on the three shipped saves).
pub fn age_a0(a0: u8) -> u8 {
    if a0 & 0xE0 == 0xE0 {
        let v = a0 & 0x1F;
        if v != 0 { v - 1 } else { 0 }
    } else {
        a0.wrapping_add(0x20)
    }
}

/// The full hood-base weekly step for a gang member, as far as numbers go (0x460300, gang `+0x74` set).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberWeek {
    pub wage: WageOutcome,
    /// `+0x7C` after the decay.
    pub suspicion: i16,
    /// `+0x9D` + 1 unless already 255.
    pub weeks: u8,
    /// Hostility towards the own gang afterwards.
    pub hostility: u8,
    pub leaves: bool,
}

/// Inputs of [`member_week`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberState {
    pub wage_inputs: WageInputs,
    pub wage: WageState,
    pub suspicion: i16,
    pub weeks: u8,
    pub arrested: bool,
    pub leave_flag: bool,
}

pub fn member_week(m: &MemberState) -> MemberWeek {
    let weeks = if m.weeks != 0xFF { m.weeks + 1 } else { 0xFF };
    let suspicion = decay_suspicion(m.suspicion);
    let wage = wage_week(m.wage, wage_demand(&m.wage_inputs));
    let hostility = if wage.hostility_up { m.wage_inputs.hostility.saturating_add(4) } else { m.wage_inputs.hostility };
    let leaves = leaves_gang(wage.state.loyalty, m.arrested, m.leave_flag);
    MemberWeek { wage, suspicion, weeks, hostility, leaves }
}

// ---------------------------------------------------------------------------------------------------------------
// Recruiting (order "recruit", 0x4CF0A0 phase 3)

/// `Constants.txt` lines 178–180.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecruitConstants {
    /// 0x902908 (40): added to the recruiter's intelligence before comparing with a hood's best skill.
    pub intelligence_add: i32,
    /// 0x902728 (36): added to the gang size before comparing with the candidate's average skill.
    pub gang_size_add_average: i32,
    /// 0x902AA8 (45): added to the gang size before comparing with the candidate's best skill.
    pub gang_size_add_highest: i32,
}

impl RecruitConstants {
    pub fn from_constants(c: &formats::tables::Constants) -> RecruitConstants {
        RecruitConstants {
            intelligence_add: c.recruit_intelligence_add,
            gang_size_add_average: c.recruit_gang_size_add_average,
            gang_size_add_highest: c.recruit_gang_size_add_highest,
        }
    }
}

/// Whether a person for hire (type 0x1A, 0x1B or 0x1D with no gang, `+0x84 & 0x1F == 0xF`) in the building
/// joins the recruiter's gang:
/// 1. refused if his hostility towards the gang exceeds `128 + recruiter intelligence / 2`;
/// 2. a plain hood (0x1D) refuses if his best skill exceeds `(recruiter intelligence + 40) / 4`;
/// 3. otherwise he joins if average ≤ gang size + 36 and best ≤ gang size + 45 (gang size = [`gang_size`]).
pub fn recruit_accepts(
    c: &RecruitConstants,
    recruiter_intelligence: u8,
    candidate: HoodClass,
    candidate_abilities: &Abilities,
    hostility_to_gang: u8,
    gang_size: i32,
) -> bool {
    let intel = i32::from(recruiter_intelligence);
    if (intel >> 1) + 0x80 < i32::from(hostility_to_gang) {
        return false;
    }
    if candidate == HoodClass::Hood && (intel + c.intelligence_add) / 4 < candidate_abilities.highest() {
        return false;
    }
    candidate_abilities.average() <= c.gang_size_add_average + gang_size
        && candidate_abilities.highest() <= c.gang_size_add_highest + gang_size
}

/// At most this many people join per recruit visit (the loop of 0x4CF0A0 stops at 5).
pub const RECRUITS_PER_VISIT: i32 = 5;

// ---------------------------------------------------------------------------------------------------------------
// Business takings (0x1C week 0x4C3AA0, lieutenant week 0x48E140)

/// `Actor_attitude` 0x5A4400: `(hostility − fear + 256) >> 1` (128 = neutral).
pub fn attitude(hostility: u8, fear: u8) -> i32 {
    (i32::from(hostility) - i32::from(fear) + 0x100) >> 1
}

/// The part of a week's takings a hood keeps for himself: only when hostility − fear towards his gang is at
/// least 65 and he is paid less than he demands: `attitude × takings >> 8` (32-bit product).
pub fn skim(hostility: u8, fear: u8, paid: i16, demanded: i16, takings: i32) -> Option<i32> {
    if i32::from(hostility) - i32::from(fear) < 0x41 || demanded <= paid {
        return None;
    }
    Some(((attitude(hostility, fear) as u32).wrapping_mul(takings as u32) as i32) >> 8)
}

/// Result of [`gangster_takings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Takings {
    /// New `+0x138` (= the week's takings `+0x134`; `+0x134` becomes 0).
    pub takings: i32,
    /// New `+0x13C` (skimmed).
    pub skimmed: i32,
    /// Added to the gang's cash `+0x514` and to `+0x4F4` (business kind 2) or `+0x4F0` (kinds 3 / 9).
    pub to_gang: i32,
}

/// 0x4C3AA0, branch for a gangster running a business (`+0x150 & 1`): `+0x134` holds the week's takings.
/// **Original quirk (BUGS.md G8):** when hostility − fear ≥ 65 but he is paid in full, `+0x13C` is *not*
/// cleared, so last week's skim is kept back again (`fix_stale_skim` = false reproduces it). A negative skim
/// becomes 0.
pub fn gangster_takings(
    hostility: u8,
    fear: u8,
    paid: i16,
    demanded: i16,
    takings: i32,
    old_skim: i32,
    fix_stale_skim: bool,
) -> Takings {
    let skimmed = if i32::from(hostility) - i32::from(fear) < 0x41 {
        0
    } else if paid < demanded {
        let s = ((attitude(hostility, fear) as u32).wrapping_mul(takings as u32) as i32) >> 8;
        s.max(0)
    } else if fix_stale_skim {
        0
    } else {
        old_skim
    };
    Takings { takings, skimmed, to_gang: takings.wrapping_sub(skimmed) }
}

// ---------------------------------------------------------------------------------------------------------------
// Gang size and wage bill on the world model

fn hood_base_of(w: &World, id: ObjId) -> Option<&formats::save::objects::person::HoodBase> {
    w.obj(id).data.hood_base()
}

fn count(w: &World, id: ObjId, field: &str) -> i32 {
    w.obj(id).child_list(field).len() as i32
}

/// `Gang_size` 0x6D8B80 (stored weekly in gang `+0x528`): the boss, accountant, lawyer, the gang's hood lists
/// `+0x13C`, `+0x15C`, its lieutenants (`+0xFC`, `+0x11C`) with their lists `+0x1A0`, `+0x1E0`, `+0x1C0`, `+0x114`
/// and the `+0x114` hoods of each of their gangsters, its gangsters `+0x1BC` with their `+0x114` hoods.
/// Recruits waiting in `+0x27C` are not counted.
pub fn gang_size(w: &World, gang: ObjId) -> i32 {
    let g = w.obj(gang);
    let mut n = 1 + count(w, gang, "t1a") + count(w, gang, "t1b");
    n += count(w, gang, "hoods_a") + count(w, gang, "hoods_b");
    for field in ["t1f_a", "t1f_b"] {
        n += count(w, gang, field);
        for &l in g.child_list(field) {
            n += count(w, l, "hoods_a") + count(w, l, "hoods_b") + count(w, l, "type1c") + count(w, l, "hoods");
            for &c in w.obj(l).child_list("type1c") {
                n += count(w, c, "hoods");
            }
        }
    }
    n += count(w, gang, "t1c");
    for &c in g.child_list("t1c") {
        n += count(w, c, "hoods");
    }
    n
}

/// `Gang_wage_bill` 0x6D3B20: sum of the wages paid (`i16 +0x7E`) of accountant, lawyer, every lieutenant and his
/// lists `+0x1A0`, `+0x1E0`, `+0x1C0` (gangsters and their `+0x114` hoods), the hood lists `+0x13C`, `+0x15C` and
/// the gangsters `+0x1BC` (not their hoods). Unlike [`gang_size`] it skips a lieutenant's own `+0x114` list and the
/// hoods of the gang's direct gangsters. Run 49 d5 probe (487 saves): a lieutenant's own `+0x114` is filled (546 of
/// 11 900 lieutenant instances), so those hoods are left out of the bill as in the code read; the direct gangsters'
/// `+0x114` lists were always empty (21 477).
pub fn wage_bill(w: &World, gang: ObjId) -> i32 {
    let g = w.obj(gang);
    let wage = |id: ObjId| hood_base_of(w, id).map_or(0, |h| i32::from(h.wage_paid as i16));
    let sum = |ids: &[ObjId]| ids.iter().map(|&i| wage(i)).sum::<i32>();
    let mut total = sum(g.child_list("t1a")) + sum(g.child_list("t1b"));
    for field in ["t1f_a", "t1f_b"] {
        for &l in g.child_list(field) {
            let lo = w.obj(l);
            total += wage(l) + sum(lo.child_list("hoods_a")) + sum(lo.child_list("hoods_b"));
            for &c in lo.child_list("type1c") {
                total += wage(c) + sum(w.obj(c).child_list("hoods"));
            }
        }
    }
    total + sum(g.child_list("hoods_a")) + sum(g.child_list("hoods_b")) + sum(g.child_list("t1c"))
}

/// How much of the wage bill a gang could pay (`Gang_pay_wages` 0x6D3D20, called with 1 by `Gang_week_update`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WagePayment {
    /// Paid in full: gang `+0x51C` = 2.
    Full,
    /// Only half could be paid: `+0x51C` = 1; every member's hostility towards the gang +8 and loyalty −16.
    Half,
    /// Nothing paid: `+0x51C` = 0; hostility +32 and loyalty −48 for every member.
    None,
}

/// Result of [`pay_wages`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WagesPaid {
    pub payment: WagePayment,
    /// Taken from the cash `+0x514` and added to the wage expense `+0x4FC`.
    pub amount: i32,
    /// Change of every member's hostility towards the own gang (vtable +0x6C) — 0x6D3E70 walks the same lists
    /// as the wage bill (also the lieutenants' own `+0x114` and the gangsters' hoods).
    pub hostility_delta: i32,
    /// Change of every member's loyalty `+0x9C` (0x463400, clamped) — 0x6D40A0, the wage-bill lists.
    pub loyalty_delta: i32,
}

/// 0x6D3D20(1): pay `bill` in full when the cash covers it, else half (C division) when that is covered, else
/// nothing. `bill` = [`wage_bill`].
pub fn pay_wages(bill: i32, cash: i32) -> WagesPaid {
    if bill <= cash {
        WagesPaid { payment: WagePayment::Full, amount: bill, hostility_delta: 0, loyalty_delta: 0 }
    } else if bill / 2 <= cash {
        WagesPaid { payment: WagePayment::Half, amount: bill / 2, hostility_delta: 8, loyalty_delta: -16 }
    } else {
        WagesPaid { payment: WagePayment::None, amount: 0, hostility_delta: 32, loyalty_delta: -48 }
    }
}

/// The members [`wage_bill`] adds up, in its order (the loyalty walk 0x6D40A0 uses the same lists).
fn wage_bill_members(w: &World, gang: ObjId) -> Vec<ObjId> {
    let g = w.obj(gang);
    let mut v: Vec<ObjId> = g.child_list("t1a").iter().chain(g.child_list("t1b")).copied().collect();
    for field in ["t1f_a", "t1f_b"] {
        for &l in g.child_list(field) {
            let lo = w.obj(l);
            v.push(l);
            v.extend(lo.child_list("hoods_a").iter().chain(lo.child_list("hoods_b")));
            for &c in lo.child_list("type1c") {
                v.push(c);
                v.extend(w.obj(c).child_list("hoods"));
            }
        }
    }
    v.extend(g.child_list("hoods_a").iter().chain(g.child_list("hoods_b")).chain(g.child_list("t1c")));
    v
}

/// `Gang_pay_wages` 0x6D3D20(1) on the World (called by `Gang_week_update` after `+0x528` = size, before the
/// finance close): [`wage_bill`], [`pay_wages`]; the amount leaves the cash `+0x514` and is added to the wage
/// expense `+0x4FC`; `+0x51C` = 2 / 1 / 0; on a short payment every wage-bill member's loyalty `+0x9C` changes
/// (clamped 0..255). The hostility towards the own gang on a short payment (vtable `+0x6C`, walk 0x6D3E70, which
/// the original runs before the loyalty walk) is the caller's: `gang_week_update::wage_hostility` with
/// [`WagesPaid::hostility_delta`] (week.rs, run35_week_fields goldens). Returns the payment.
pub fn gang_pay_wages(w: &mut World, gang: ObjId) -> WagesPaid {
    let bill = wage_bill(w, gang);
    let ObjData::Gang(g) = &w.obj(gang).data else {
        return WagesPaid { payment: WagePayment::Full, amount: 0, hostility_delta: 0, loyalty_delta: 0 };
    };
    let p = pay_wages(bill, g.cash as i32);
    if let ObjData::Gang(g) = &mut w.obj_mut(gang).data {
        g.cash = (g.cash as i32).wrapping_sub(p.amount) as u32;
        g.wages = (g.wages as i32).wrapping_add(p.amount) as u32;
        g.wage_mode.0 = Some(match p.payment {
            WagePayment::Full => 2,
            WagePayment::Half => 1,
            WagePayment::None => 0,
        });
    }
    if p.loyalty_delta != 0 {
        for m in wage_bill_members(w, gang) {
            use ObjData::*;
            let hb = match &mut w.obj_mut(m).data {
                T1A(x) => &mut x.base,
                T1B(x) => &mut x.base,
                T1C(x) => &mut x.base.base,
                Hood(x) => &mut x.base,
                T1F(x) => &mut x.base.base.base,
                _ => continue,
            };
            hb.loyalty = (i32::from(hb.loyalty) + p.loyalty_delta).clamp(0, 255) as u8;
        }
    }
    p
}

/// The wage-related fields of a hood object of the world (for tests and tools).
pub fn wage_state(w: &World, id: ObjId) -> Option<WageState> {
    let h = hood_base_of(w, id)?;
    Some(WageState { paid: h.wage_paid as i16, demanded: h.wage_demanded as i16, loyalty: h.loyalty })
}

/// Hood class and abilities of a world object.
pub fn abilities(w: &World, id: ObjId) -> Option<(HoodClass, Abilities)> {
    let o = w.obj(id);
    let class = HoodClass::from_type(o.class.type_id()?)?;
    let h = o.data.hood_base()?;
    let skills = match &o.data {
        ObjData::Hood(p) => Some(p.skills),
        ObjData::T1C(p) => Some(p.base.skills),
        ObjData::T1F(p) => Some(p.base.base.skills),
        _ => None,
    };
    Some((class, Abilities { intelligence: h.intelligence, skills }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::tables::hoods::HoodType;

    /// The fabricated table of the emulator runs (docs/systems/hoods.md, "Verification").
    fn table() -> CharacterGeneration {
        let t = |weight, imin, irange, smin: [i32; 10], srange: [i32; 10]| HoodType {
            weight,
            intelligence_min: imin,
            intelligence_range: irange,
            skill_min: smin,
            skill_range: srange,
        };
        let types = vec![
            t(3, 50, 40, std::array::from_fn(|i| i as i32 * 5), std::array::from_fn(|i| 10 + i as i32)),
            t(5, 100, 7, std::array::from_fn(|i| 20 + i as i32), std::array::from_fn(|i| 3 * i as i32 + 1)),
            t(2, 10, 200, std::array::from_fn(|i| i as i32), [50; 10]),
        ];
        CharacterGeneration { total_weight: 10, types, g1_available: false }
    }

    /// Golden values from `HoodGen_roll` 0x4F2730 run in the emulator (EmuCall oracle) on the table above:
    /// (seed, person has skills, forced type, intelligence, skills, seed afterwards).
    #[test]
    fn roll_golden() {
        let cg = table();
        let cases: [(u32, bool, Option<usize>, u8, [u8; 10], i32); 7] = [
            (0x3039, true, None, 105, [20, 22, 26, 28, 32, 30, 28, 45, 37, 45], -1177495883),
            (1, true, None, 77, [4, 6, 15, 22, 32, 28, 32, 36, 57, 51], 1844513277),
            (0xDEADBEEF, true, None, 101, [20, 23, 22, 24, 34, 38, 27, 39, 52, 31], 1469973003),
            (0x777, false, None, 198, [0; 10], 156510633),
            (2, true, Some(2), 55, [16, 49, 47, 37, 4, 45, 37, 12, 24, 16], -1783247801),
            (5, true, None, 100, [20, 22, 25, 23, 31, 26, 43, 41, 42, 42], 1856059841),
            (6, true, None, 83, [19, 46, 8, 42, 44, 27, 22, 49, 24, 24], -288537166),
        ];
        for (seed, with_skills, forced, intel, skills, after) in cases {
            let mut rng = GameRng::new(seed);
            let r = roll(&cg, forced, with_skills, &mut rng);
            assert_eq!(r.intelligence, intel, "seed {seed:#x}");
            assert_eq!(r.skills, with_skills.then_some(skills), "seed {seed:#x}");
            assert_eq!(rng.seed as i32, after, "seed {seed:#x}");
        }
    }

    #[test]
    fn skill_summaries() {
        let a = Abilities { intelligence: 200, skills: Some([10, 20, 30, 40, 50, 60, 53, 52, 0, 63]) };
        assert_eq!(a.intelligence_skill(), 50);
        assert_eq!(a.average(), (50 + 378) / 11);
        assert_eq!(a.highest(), 63);
        assert_eq!(a.strong_skills(), 3);
        let b = Abilities { intelligence: 255, skills: None };
        assert_eq!((b.average(), b.highest(), b.strong_skills()), (63, 63, 0));
    }

    #[test]
    fn wages_and_loyalty() {
        // gap ≤ 0: +4
        let o = wage_week(WageState { paid: 100, demanded: 90, loyalty: 254 }, 80);
        assert_eq!(o.state, WageState { paid: 100, demanded: 100, loyalty: 255 });
        assert!(!o.hostility_up);
        // demand raised only when > old + 20
        assert_eq!(wage_week(WageState { paid: 100, demanded: 100, loyalty: 50 }, 120).state.demanded, 100);
        let o = wage_week(WageState { paid: 100, demanded: 100, loyalty: 50 }, 121);
        assert_eq!((o.state.demanded, o.state.loyalty, o.hostility_up), (121, 46, true));
        // 50 of 200 = 25 % → −32; 0 → −64 (clamped)
        assert_eq!(wage_week(WageState { paid: 50, demanded: 200, loyalty: 100 }, 0).state.loyalty, 68);
        assert_eq!(wage_week(WageState { paid: 0, demanded: 200, loyalty: 40 }, 0).state.loyalty, 0);
        assert!(leaves_gang(15, false, false) && !leaves_gang(15, true, false) && leaves_gang(200, false, true));
    }

    #[test]
    fn recruiting() {
        let c = RecruitConstants { intelligence_add: 40, gang_size_add_average: 36, gang_size_add_highest: 45 };
        let hood = Abilities { intelligence: 100, skills: Some([30; 10]) };
        assert!(recruit_accepts(&c, 120, HoodClass::Hood, &hood, 100, 5));
        assert!(!recruit_accepts(&c, 120, HoodClass::Hood, &hood, 189, 5)); // 189 > 128 + 60
        assert!(!recruit_accepts(&c, 70, HoodClass::Hood, &hood, 0, 5)); // 30 > (70 + 40) / 4 = 27
        let star = Abilities { intelligence: 100, skills: Some([60; 10]) };
        assert!(!recruit_accepts(&c, 255, HoodClass::Hood, &star, 0, 5)); // 60 > 5 + 45
        assert!(recruit_accepts(&c, 255, HoodClass::Hood, &star, 0, 24)); // average (63 + 600) / 11 = 60 ≤ 24 + 36
    }

    #[test]
    fn takings() {
        assert_eq!(skim(200, 100, 10, 20, 1000), Some(((178u32 * 1000) >> 8) as i32));
        assert_eq!(skim(200, 100, 20, 20, 1000), None);
        let t = gangster_takings(200, 100, 20, 20, 1000, 77, false);
        assert_eq!((t.skimmed, t.to_gang), (77, 923));
        assert_eq!(gangster_takings(200, 100, 20, 20, 1000, 77, true).skimmed, 0);
        assert_eq!(gangster_takings(100, 100, 0, 20, 1000, 77, false).skimmed, 0);
    }

    #[test]
    fn paying_wages() {
        assert_eq!(pay_wages(1000, 1000).payment, WagePayment::Full);
        let h = pay_wages(1001, 500);
        assert_eq!((h.payment, h.amount), (WagePayment::Half, 500));
        assert_eq!(pay_wages(1003, 500).payment, WagePayment::None);
    }

    /// Golden values from `HoodBase_week` 0x460300 run in the emulator on fabricated hoods with the real vtables
    /// (EmuCall oracle; docs/systems/hoods.md "Verification").
    #[test]
    fn member_week_golden() {
        struct Case {
            class: HoodClass,
            intel: u8,
            skills: Option<[u8; 10]>,
            hos: u8,
            fear: u8,
            paid: i16,
            dem: i16,
            loy: u8,
            weeks: u8,
            susp: i16,
            arrested: bool,
            // expected: suspicion, demanded, loyalty, weeks, hostility, leaves
            want: (i16, i16, u8, u8, u8, bool),
        }
        let skills = |v: [u8; 10]| Some(v);
        let cases = [
            Case { class: HoodClass::Hood, intel: 200, skills: skills([10, 20, 30, 40, 50, 60, 53, 52, 0, 63]), hos: 150, fear: 40, paid: 100, dem: 90, loy: 254, weeks: 10, susp: 57, arrested: false, want: (52, 182, 246, 11, 154, false) },
            Case { class: HoodClass::Hood, intel: 0, skills: skills([0; 10]), hos: 10, fear: 250, paid: 0, dem: 0, loy: 100, weeks: 255, susp: -7, arrested: false, want: (0, 0, 104, 255, 10, false) },
            Case { class: HoodClass::Hood, intel: 255, skills: skills([63; 10]), hos: 200, fear: 0, paid: 0, dem: 0, loy: 40, weeks: 3, susp: 300, arrested: true, want: (270, 295, 0, 4, 204, false) },
            Case { class: HoodClass::Accountant, intel: 120, skills: None, hos: 90, fear: 80, paid: 150, dem: 140, loy: 100, weeks: 0, susp: 5, arrested: false, want: (5, 150, 104, 1, 90, false) },
            Case { class: HoodClass::Hood, intel: 99, skills: skills([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]), hos: 250, fear: 3, paid: 180, dem: 220, loy: 7, weeks: 0, susp: 0, arrested: false, want: (0, 220, 3, 1, 254, true) },
            Case { class: HoodClass::Gangster, intel: 60, skills: skills([53, 53, 53, 53, 53, 10, 10, 10, 10, 10]), hos: 0, fear: 0, paid: 100, dem: 150, loy: 200, weeks: 0, susp: 0, arrested: false, want: (0, 150, 192, 1, 4, false) },
        ];
        for (k, c) in cases.iter().enumerate() {
            let m = MemberState {
                wage_inputs: WageInputs {
                    class: c.class,
                    abilities: Abilities { intelligence: c.intel, skills: c.skills },
                    hostility: c.hos,
                    fear: c.fear,
                },
                wage: WageState { paid: c.paid, demanded: c.dem, loyalty: c.loy },
                suspicion: c.susp,
                weeks: c.weeks,
                arrested: c.arrested,
                leave_flag: false,
            };
            let r = member_week(&m);
            let got = (r.suspicion, r.wage.state.demanded, r.wage.state.loyalty, r.weeks, r.hostility, r.leaves);
            assert_eq!(got, c.want, "case {k}");
        }
    }

    /// Golden values from `Gang_pay_wages` 0x6D3D20(1) in the emulator: a gang whose only paid member is an
    /// accountant (wage = bill; loyalty 30, hostility 100 before): (bill, cash, expense before) →
    /// (cash, expense, `+0x51C`, loyalty, hostility).
    #[test]
    fn pay_wages_golden() {
        for (bill, cash, d, want) in [
            (1000, 1000, 7, (0, 1007, 2, 30, 100)),
            (1001, 500, 7, (0, 507, 1, 14, 108)),
            (1003, 500, 7, (500, 7, 0, 0, 132)),
            (333, 50, 0, (50, 0, 0, 0, 132)),
        ] {
            let p = pay_wages(bill, cash);
            let code = match p.payment {
                WagePayment::Full => 2,
                WagePayment::Half => 1,
                WagePayment::None => 0,
            };
            let loyalty = (30 + p.loyalty_delta).clamp(0, 255);
            let hostility = (100 + p.hostility_delta).clamp(0, 255);
            assert_eq!((cash - p.amount, d + p.amount, code, loyalty, hostility), want);
        }
    }

    /// Golden values from `Gangster_week` 0x4C3AA0 (business branch) in the emulator: (hostility, fear, paid,
    /// demanded, takings, old skim, building kind) → (skim `+0x13C`, gang `+0x4F0`, `+0x4F4`, cash) starting
    /// from 1000 / 2000 / 5000. Case 2 shows the stale skim (G8).
    #[test]
    fn gangster_takings_golden() {
        for (hos, fear, paid, dem, take, old, kind, want) in [
            (200u8, 100u8, 10i16, 20i16, 1000, 77, 2, (695, 1000, 2305, 5305)),
            (200, 100, 20, 20, 1000, 77, 3, (77, 1923, 2000, 5923)),
            (100, 100, 0, 20, 1000, 77, 9, (0, 2000, 2000, 6000)),
            (255, 0, 0, 5, -400, 3, 2, (0, 1000, 1600, 4600)),
        ] {
            let t = gangster_takings(hos, fear, paid, dem, take, old, false);
            assert_eq!(t.takings, take);
            let (legal, illegal) = if kind == 2 { (1000, 2000 + t.to_gang) } else { (1000 + t.to_gang, 2000) };
            assert_eq!((t.skimmed, legal, illegal, 5000 + t.to_gang), want);
        }
    }
}
