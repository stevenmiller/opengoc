// SPDX-License-Identifier: GPL-3.0-or-later
//! Computer gangs: the weekly AI turn (docs/systems/gang_ai.md).
//!
//! Only the parts whose arithmetic is fully decoded are here: the personality table and its draw at gang
//! creation, the power assessment (0x6D5D70), the diplomacy step (0x6DD950), the four-week hostility memory
//! (end of 0x6D6070), the hiring and lieutenant counts (0x6D7080), the choice of hoods for a job (0x6D55E0,
//! 0x6D5BA0, 0x6F9F60) and the trimming of recruit orders by the Opponents setting (0x6D4690). The goal-tree
//! handlers' decisions are in [`crate::gang_ai_goals`]. Original bugs GA1–GA3 have `_with(.., fix)` variants.

use crate::rng::GameRng;

/// Game `+0x25BD`: the "Opponents" choice of the new-game screen (setup `+0xA8D`, printed by 0x6498B0 as
/// "Opponents=Passive/Normal/Aggressive/Random"). The FBI step (police_fbi.md) calls it "difficulty".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opponents {
    Passive = 0,
    Normal = 1,
    Aggressive = 2,
    Random = 3,
}

impl Opponents {
    pub fn from_byte(b: u8) -> Opponents {
        match b {
            0 => Opponents::Passive,
            1 => Opponents::Normal,
            2 => Opponents::Aggressive,
            _ => Opponents::Random,
        }
    }
}

/// A gang's AI personality: the seven bytes at gang `+0x4B4..+0x4BA`, copied from [`PERSONALITIES`] by the gang
/// constructor 0x6CAB20. Names are ours, from how the bytes are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Personality {
    /// `+0x4B4` (0, 5, 10): power shares are rounded down to a multiple of it; a positive diplomacy change loses
    /// twice this value.
    pub caution: u8,
    /// `+0x4B5` (0..12): hiring keeps going while the gang is smaller than `30 + drive / 2` or its wage expense is
    /// below `cash / (22 - drive)`.
    pub recruit_drive: u8,
    /// `+0x4B6` (0..3, written only by `Gang_ctor` 0x6CAB20 from the row): the row of two goal-tree child tables, Dump
    /// Assets 0x691DD0 (0x7BAF28, `gang_ai_goals::DUMP_ASSETS_CHILDREN`) and Gain Money 0x695CE0 (6 per row; run 47 V2).
    pub f_4b6: u8,
    /// `+0x4B7` (0, 63, 127, 191): written only by `Gang_ctor` (0x6CB28E); no game rule reads it, only the savers /
    /// loaders (0x6BC400, 0x6CE920, `Gang_load`, `Gang_load_scen`) touch it (run 48 C, FieldUses).
    pub f_4b7: u8,
    /// `+0x4B8` (50..255): aggression; diplomacy adds `(aggression - 128) / 8` to the weekly hostility change.
    pub aggression: u8,
    /// `+0x4B9` (0..255): randomness of the weekly hostility change (`rand() % (v >> 3) - (v >> 4)`).
    pub volatility: u8,
    /// `+0x4BA` (0, 1, 2): the Opponents class of the table row (rows 0–7 = 0, 8–15 = 1, 16–23 = 2); scales how fast
    /// the gang's hostility follows events (0 slow to anger / quick to calm, 2 the reverse).
    pub temper: u8,
}

impl Personality {
    pub const fn from_bytes(b: [u8; 7]) -> Personality {
        Personality {
            caution: b[0],
            recruit_drive: b[1],
            f_4b6: b[2],
            f_4b7: b[3],
            aggression: b[4],
            volatility: b[5],
            temper: b[6],
        }
    }
}

/// The 24 personalities: 7 bytes each at game `+0x1628`, written by the game constructor 0x650EE0
/// (0x651F0C..0x652360). Rows 0–7 are used with Opponents = Passive, 8–15 Normal, 16–23 Aggressive.
pub const PERSONALITIES: [[u8; 7]; 24] = [
    [10, 2, 0, 191, 63, 63, 0],
    [10, 4, 2, 191, 126, 127, 0],
    [10, 0, 1, 127, 80, 63, 0],
    [10, 12, 3, 191, 50, 127, 0],
    [5, 2, 1, 63, 80, 191, 0],
    [5, 4, 3, 63, 126, 127, 0],
    [5, 0, 0, 63, 126, 63, 0],
    [0, 12, 1, 63, 100, 255, 0],
    [10, 0, 2, 191, 63, 127, 1],
    [10, 12, 1, 191, 192, 63, 1],
    [5, 4, 0, 191, 126, 191, 1],
    [5, 8, 2, 63, 191, 63, 1],
    [5, 0, 3, 127, 126, 63, 1],
    [5, 4, 2, 63, 63, 191, 1],
    [0, 0, 0, 127, 192, 127, 1],
    [0, 8, 3, 63, 191, 127, 1],
    [5, 2, 1, 127, 126, 127, 2],
    [5, 0, 1, 63, 192, 127, 2],
    [0, 4, 1, 63, 192, 191, 2],
    [0, 8, 1, 0, 255, 0, 2],
    [0, 12, 1, 127, 192, 127, 2],
    [0, 8, 1, 63, 192, 63, 2],
    [0, 4, 1, 0, 255, 191, 2],
    [0, 0, 1, 63, 192, 127, 2],
];

/// The personality row a new gang gets (gang constructor 0x6CAB20): one `rand()`; `rand() % 8` (+8, +16) for
/// Passive (Normal, Aggressive), `rand() % 24` for Random. Every gang draws, the player's too.
pub fn pick_personality(opponents: Opponents, rng: &mut GameRng) -> usize {
    (match opponents {
        Opponents::Passive => rng.below(8),
        Opponents::Normal => rng.below(8) + 8,
        Opponents::Aggressive => rng.below(8) + 16,
        Opponents::Random => rng.below(24),
    }) as usize
}

/// Stance of one gang towards another (gang `+0x4BB + g`; names from 0x6CAA90, used in the AI log).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    Alliance = 0,
    Peace = 1,
    CeaseFire = 2,
    Aggression = 3,
    War = 4,
}

/// Lowest hostility a gang can have towards another: the gang's hostility setter (vtable `+0x68` = 0x6DF6C0)
/// raises lower values to it.
pub const MIN_GANG_HOSTILITY: u8 = 106;

/// The gang's hostility setter 0x6DF6C0.
pub fn set_gang_hostility(v: i32) -> u8 {
    v.clamp(i32::from(MIN_GANG_HOSTILITY), 255) as u8
}

/// `Actor_hostility_add` 0x5A2B10 (delta passed as `i16`, result clamped to 0..255) followed by the usual
/// "if below 106, set 106" of the gang code.
pub fn add_gang_hostility(h: u8, delta: i32) -> u8 {
    let v = (i32::from(h) + i32::from(delta as i16)).clamp(0, 255);
    set_gang_hostility(v)
}

/// The fields of a computer gang the AI steps read and write. The per-gang arrays are
/// [`MAX_GANGS`](crate::gang_slots::MAX_GANGS) wide (run 82 y); [`AiGang::gangs`] entries are in play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiGang {
    /// `+0xF8`.
    pub index: usize,
    /// The per-gang entries in play (`World::gang_bytes`: 4 in any game of up to four gangs).
    pub gangs: usize,
    /// `+0x18 + g`: this gang's hostility towards gang g.
    pub hostility: [u8; MAX_GANGS],
    /// `+0x81E + g`: the hostility at the end of the last diplomacy step.
    pub last_hostility: [u8; MAX_GANGS],
    /// `+0x4BB + g`: stance towards gang g ([`Stance`]); the own entry is never set by the AI.
    pub stance: [u8; MAX_GANGS],
    /// `+0x4C3 + g`: last week's stances.
    pub prev_stance: [u8; MAX_GANGS],
    /// `+0x4C7 + g`: 2, 7, 12, 17, 22 for stance 0..4. Read only by the debug status text 0x61D410 ("In %s status
    /// with gang two (%i)") and the savers / loaders: no play effect (run 48 C).
    pub stance_weight: [u8; MAX_GANGS],
    /// `+0x594 + 4 g`: the "Power" of gang g as this gang sees it (AI log).
    pub power: [i32; MAX_GANGS],
    pub personality: Personality,
}

impl Default for AiGang {
    fn default() -> Self {
        AiGang {
            index: 0,
            gangs: crate::gang_slots::ORIGINAL_GANGS,
            hostility: [0; MAX_GANGS],
            last_hostility: [0; MAX_GANGS],
            stance: [0; MAX_GANGS],
            prev_stance: [0; MAX_GANGS],
            stance_weight: [0; MAX_GANGS],
            power: [0; MAX_GANGS],
            personality: Personality::default(),
        }
    }
}

use crate::gang_slots::MAX_GANGS;

fn stance_of(v: i32) -> u8 {
    // 0x6DDA68 / 0x6DDB21: thresholds 123 and 156 both give Peace; Alliance is never chosen here.
    if v < 0x7B || v < 0x9C {
        1
    } else if v < 0xBD {
        2
    } else if v < 0xDE {
        3
    } else {
        4
    }
}

/// Weekly hostility change by (new stance towards g, g's stance towards us), 0x6DDB82..0x6DDC9F.
const STANCE_DELTA: [[i32; 5]; 5] = [
    [0, 16, 32, 64, 96],
    [-8, 0, 16, 32, 64],
    [-16, -8, 0, 16, 32],
    [-32, -16, -8, 0, 8],
    [-64, -32, -16, -8, 0],
];

/// The AI diplomacy step `Gang_ai_diplomacy` 0x6DD950. `stances[k]` is gang k's `+0x4BB` array (the own row is not
/// read). Draws one `rand()` per other gang when the personality's volatility is non-zero.
///
/// Quirk (BUGS.md GA1): the blend for a gang whose hostility did not rise uses gang g's stance towards **itself**
/// (`stances[g][g]`, an entry nothing sets) where g's stance towards us was probably meant.
pub fn diplomacy_week(me: &mut AiGang, stances: &[[u8; MAX_GANGS]], rng: &mut GameRng) {
    diplomacy_week_with(me, stances, rng, false);
}

/// [`diplomacy_week`] with the option to fix GA1: `fix_ga1` blends with gang g's stance towards us
/// (`stances[g][me]`), the entry the next line of the original uses.
pub fn diplomacy_week_with(me: &mut AiGang, stances: &[[u8; MAX_GANGS]], rng: &mut GameRng, fix_ga1: bool) {
    let p = me.personality;
    me.prev_stance = me.stance;
    let mut delta: i32 = 0;
    for g in 0..me.gangs {
        if g != me.index {
            let last = i32::from(me.last_hostility[g]);
            let h = i32::from(me.hostility[g]);
            let mut d = h - last;
            let blended = if h > last {
                match p.temper {
                    0 => d /= 2,
                    2 => d = d * 3 / 2,
                    _ => {}
                }
                (last + d).min(255)
            } else {
                match p.temper {
                    0 => d = d * 3 / 2,
                    2 => d /= 2,
                    _ => {}
                }
                (last + d).max(0)
            };
            me.hostility[g] = set_gang_hostility(blended);
            let h2 = i32::from(me.hostility[g]);
            if h2 > last {
                me.stance[g] = stance_of(h2);
                delta = 0;
            } else {
                let their = if fix_ga1 { stances[g][me.index] } else { stances[g][g] };
                let add = match their {
                    0 => 0x6A,
                    1 => 0x8B,
                    2 => 0xAC,
                    3 => 0xCD,
                    4 => 0xEE,
                    _ => 0,
                };
                let s = stance_of((h2 + add) / 2);
                me.stance[g] = s;
                // A stance of theirs above 4 would keep the previous delta (never seen).
                if let Some(&dd) = STANCE_DELTA[s as usize].get(stances[g][me.index] as usize) {
                    delta = dd;
                }
            }
            delta += (i32::from(p.aggression) - 128) / 8;
            if delta > 0 {
                delta -= 2 * i32::from(p.caution);
            }
            if p.volatility != 0 {
                // the original divides by `volatility >> 3`: a volatility of 1..7 would crash (not in the table)
                let r = rng.next();
                delta = delta - i32::from(p.volatility >> 4) + r % i32::from(p.volatility >> 3);
            }
            me.hostility[g] = add_gang_hostility(me.hostility[g], delta);
        }
        me.last_hostility[g] = me.hostility[g];
    }
    for g in 0..me.gangs {
        if let Some(&w) = [2u8, 7, 12, 17, 22].get(me.stance[g] as usize) {
            me.stance_weight[g] = w;
        }
    }
}

/// What the power assessment knows about one gang slot (`Game_gang_by_index` 0x666AC0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GangView {
    /// The slot holds a gang whose `+0x24 & 0x38000000` is clear.
    pub alive: bool,
    /// Its power share in % (game `+0x2598 + 4 g`, `PowerShare_week`).
    pub share: i32,
    /// `BitGrid_distance` 0x413810(own territory grid, its territory grid): 0 when they overlap, else the ring
    /// walk distance in blocks of [`crate::territory`] (bug GN1, emulator goldens there); −1 = an empty border.
    pub distance: i32,
    /// `Gang_net_worth` 0x6DD2A0.
    pub net_worth: i32,
    /// Blocks in its territory grid `+0x54C` (`BitGrid_count`).
    pub blocks: i32,
    /// `+0x4CB`: running for mayor.
    pub mayor_campaign: bool,
}

/// The game's victory settings read by the power assessment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VictoryGoal {
    /// Game `+0x25A8`: 1 territory, 2 money, 3 time limit (setup `+0xA78`).
    pub mode: u8,
    /// `+0x25AC`: blocks to hold.
    pub blocks: i32,
    /// `+0x25B0`: net worth to reach.
    pub money: i32,
    /// `+0x25B4`: last week.
    pub weeks: i32,
    /// `+0x2594`: the current week.
    pub week: i32,
}

/// `Gang_ai_power` 0x6D5D70: fills `me.power` for every live gang, finds the gang closest to winning and, if it is
/// another gang, adds 200 to the hostility towards it. Returns that gang. No random numbers.
pub fn power_assessment(me: &mut AiGang, views: &[GangView], goal: &VictoryGoal) -> Option<usize> {
    let own = views[me.index];
    let mut leader = None;
    let (mut max_worth, mut max_blocks) = (-1, -1);
    for (g, v) in views.iter().enumerate() {
        if !v.alive {
            continue;
        }
        let mut p = v.share;
        let c = i32::from(me.personality.caution);
        if c != 0 {
            p -= p % c;
        }
        if v.distance != 0 {
            p = p.wrapping_mul(10) / v.distance;
        }
        p = match me.stance[g] {
            1 => p.wrapping_mul(4) / 10,
            2 => p.wrapping_mul(7) / 10,
            3 => p,
            4 => p.wrapping_mul(14) / 10,
            _ => 0,
        };
        me.power[g] = p;
        max_worth = max_worth.max(v.net_worth);
        max_blocks = max_blocks.max(v.blocks);
        // (the original also tracks the largest Gang_size and a "close to winning" flag per gang; both unused)
        match goal.mode {
            1 if own.blocks < v.blocks && goal.blocks.wrapping_mul(60) / 100 < v.blocks && v.blocks == max_blocks => {
                leader = Some(g)
            }
            2 if own.net_worth < v.net_worth
                && goal.money.wrapping_mul(60) / 100 < v.net_worth
                && v.net_worth == max_worth =>
            {
                leader = Some(g)
            }
            _ => {}
        }
        if own.net_worth < v.net_worth && v.net_worth > 200_000 && v.net_worth == max_worth {
            leader = Some(g);
        }
    }
    if let Some(l) = leader {
        if l != me.index {
            me.hostility[l] = add_gang_hostility(me.hostility[l], 200);
        }
    }
    leader
}

/// The four-week grudge memory (end of `Gang_ai_turn` 0x6D6070, same code in the player's 0x6D6860): every row
/// of gang `+0x52C` (4 × 4 bytes, row k = k weeks ago) is added to the hostility towards each gang (unsigned bytes,
/// then the 106 floor); then the rows move down one week (memcpy of 12 bytes to `+0x530`) and row 0 is cleared.
/// Row 0 has no live writer: its only writer is 0x462530 (row 0 byte g += 16, capped 255, unless the person is
/// dead), a person virtual (thunk 0x408DC3, slot `+0x124` of 0x77EF60 and six other person vtables) that nothing
/// calls (the only `CALL [reg + 0x124]` sites are tile calls); so the rows only hold what a save brought and decay
/// to zero in four weeks, as here (run 48 C).
pub fn apply_hostility_memory(hostility: &mut [u8], rows: &mut [[u8; 4]; 4]) {
    for row in rows.iter() {
        for g in 0..4 {
            hostility[g] = add_gang_hostility(hostility[g], i32::from(row[g]));
        }
    }
    rows.copy_within(0..3, 1);
    rows[0] = [0; 4];
}

/// Recruitment candidates (gang list `+0x27C`) an AI gang keeps this week and whether it hires at all
/// (`Gang_ai_hire` 0x6D7080). `free_hoods` = gang `+0x148` (count of `+0x13C`). The candidates beyond the kept
/// number are released from the end of the list (at least one is kept).
pub fn candidates_kept(count: i32, opponents: Opponents, free_hoods: i32) -> (i32, bool) {
    let (limit, keep) = match opponents {
        Opponents::Passive => (59, count / 2),
        _ => (79, count * 3 / 4),
    };
    let kept = if keep < count && count >= 2 { keep.max(1) } else { count };
    (kept, free_hoods <= limit)
}

/// The money and size test of `Gang_ai_hire` for one candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HireTest {
    /// Gang `+0x528`, raised by one for each hire this turn.
    pub gang_size: i32,
    /// `Gang_wage_bill` 0x6D3B20 now.
    pub wage_bill: i32,
    /// The candidate's wage demand (0x4607B0, `hoods::wage_demand`).
    pub demand: i32,
    /// Gang `+0x4F0 + +0x4F4` (last week's legal + illegal income).
    pub income: i32,
    /// Gang `+0x4FC` (last week's wage expense).
    pub wage_expense: i32,
    /// Gang `+0x514`.
    pub cash: i32,
}

/// Whether the gang wants another member (0x6D74C0): small, or the wages fit the income, or the wage expense is
/// small compared to the cash.
pub fn wants_member(t: &HireTest, drive: u8) -> bool {
    let size_limit = i32::from(drive >> 1) + 30;
    let div = 22 - i32::from(drive);
    t.gang_size < size_limit || t.wage_bill + t.demand < t.income || t.wage_expense < t.cash / div
}

/// Skill slots (bits over hood `+0xAC + i`) an order type needs (0x6F9F60; the job builder 0x6D5BA0 uses the
/// same masks except for type 1, see [`job_manpower`]). `None`: no particular skill.
pub fn order_skill_mask(order_type: u8) -> Option<u16> {
    match order_type {
        1 => Some(0x100),
        2 | 6 | 9 => Some(0x208),
        14 | 23 => Some(0x91),
        28 => Some(0x01),
        18 | 19 => Some(0x40),
        20 | 26 => Some(0xD0),
        24 => Some(0x152),
        25 => Some(0x20),
        _ => None,
    }
}

/// 0x6F9F60: whether a candidate suits one of the order types that failed in the last planning (gang `+0x828`,
/// bit t = type t failed): intelligence ≥ 32 and, for some failed type, all its skills ≥ 20 (a failed type without
/// a skill mask accepts anyone).
pub fn suits_failed_orders(intelligence: u8, skills: &[u8; 10], failed: u32) -> bool {
    if intelligence < 0x20 {
        return false;
    }
    let mut any = false;
    for t in 0..32u8 {
        if failed & (1 << t) == 0 {
            continue;
        }
        match order_skill_mask(t) {
            None => any = true,
            Some(mask) => {
                if (0..10).all(|i| mask & (1 << i) == 0 || skills[i] >= 0x14) {
                    return true;
                }
            }
        }
    }
    any
}

/// A plain hood as the AI's choosers see him.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HoodView {
    /// `+0x80`.
    pub intelligence: u8,
    /// `+0xAC..+0xB5`.
    pub skills: [u8; 10],
    /// `+0x84 & 0x40000` (not available this week).
    pub busy: bool,
}

/// `Gang_ai_best_hood` 0x6D55E0: the free hood (gang list `+0x13C`, in list order) with the highest
/// `(intelligence + Σ skills in mask) / (1 + bits in mask)`; the first one wins ties. Mask 0 = the most
/// intelligent (used to pick new lieutenants).
pub fn best_hood(mask: u16, hoods: &[HoodView]) -> Option<usize> {
    let mut best = None;
    let mut best_score = -1;
    for (i, h) in hoods.iter().enumerate() {
        if h.busy {
            continue;
        }
        let mut n = 1;
        let mut sum = i32::from(h.intelligence);
        for k in 0..10 {
            if mask & (1 << k) != 0 {
                n += 1;
                sum += i32::from(h.skills[k]);
            }
        }
        if best_score < sum / n {
            best_score = sum / n;
            best = Some(i);
        }
    }
    best
}

/// Lieutenants an AI gang wants (0x6D7740): 30 % of its free hoods, at least 1, at most 3.
pub fn lieutenants_wanted(free_hoods: i32) -> i32 {
    (free_hoods * 30 / 100).clamp(1, 3)
}

/// `Gang_ai_job_manpower` 0x6D5BA0 over the plans of one job (order type, manpower byte `+0x15`): the job's
/// manpower (`+0x28`, capped at 10 by the caller) and skill mask (`+0x2C`). Collect protection, set up / own
/// business, buy premises, explore, recruit, extort, intimidate, guard, patrol and ambush add up; the other types
/// need the largest single manpower. Type 1 sets mask bit 0x80 here (0x6F9F60 uses 0x100 for it).
/// `start` = the job's `+0x28` before (0 for a new job).
pub fn job_manpower(start: i16, plans: &[(u8, u8)]) -> (i16, u16) {
    job_manpower_with(start, plans, false)
}

/// [`job_manpower`] with the option to fix GA2: `fix_ga2` gives guard-business jobs the hiring test's mask 0x100
/// (skill slot 8) instead of 0x80. Which of the two the designers meant cannot be read from the exe (the two
/// functions disagree; decided run 51 d): V1 keeps the original's 0x80, the switch gives 0x100 (docs/BUGS.md GA2).
pub fn job_manpower_with(start: i16, plans: &[(u8, u8)], fix_ga2: bool) -> (i16, u16) {
    let mut sum = start;
    let mut mask = 0u16;
    for &(t, m) in plans {
        let m = i16::from(m);
        match t {
            1 => {
                mask |= if fix_ga2 { 0x100 } else { 0x80 };
                sum = sum.wrapping_add(m);
            }
            2 | 6 | 9 => {
                sum = sum.wrapping_add(m);
                mask |= 0x208;
            }
            7 | 12 | 15 => {
                sum = sum.wrapping_add(m);
                if sum < m {
                    sum = m;
                }
            }
            14 | 23 => {
                sum = sum.wrapping_add(m);
                mask |= 0x91;
                if sum < m {
                    sum = m;
                }
            }
            28 => {
                mask |= 0x01;
                if sum < m {
                    sum = m;
                }
            }
            18 | 19 => {
                mask |= 0x40;
                sum = sum.wrapping_add(m);
            }
            20 | 26 => {
                mask |= 0xD0;
                if sum < m {
                    sum = m;
                }
            }
            24 => {
                mask |= 0x152;
                if sum < m {
                    sum = m;
                }
            }
            25 => {
                mask |= 0x20;
                if sum < m {
                    sum = m;
                }
            }
            _ => {
                if sum < m {
                    sum = m;
                }
            }
        }
    }
    (sum, mask)
}

/// Recruit orders kept by `Gang_ai_plan` 0x6D4690 when it asks the goal tree for more men: Passive half,
/// Normal and Random three quarters, Aggressive all (at least 1). The others are dropped from the end.
pub fn recruit_orders_kept(n: i32, opponents: Opponents) -> i32 {
    match opponents {
        Opponents::Passive => (n / 2).max(1),
        Opponents::Normal | Opponents::Random => (n * 3 / 4).max(1),
        Opponents::Aggressive => n,
    }
}

/// Whether `Gang_ai_plan` may ask for more men at all: Passive gangs stop at 60 free hoods, the others at 80.
pub fn may_recruit_more(free_hoods: i32, opponents: Opponents) -> bool {
    match opponents {
        Opponents::Passive => free_hoods <= 59,
        _ => free_hoods <= 79,
    }
}

/// Goal-tree node types (`GangTreeNode` `+0x04`; names from 0x678900). Only the ones the decoded handlers use.
pub mod node {
    pub const GAIN_MONEY: u32 = 1;
    pub const EXPAND_TERRITORY: u32 = 14;
    pub const MAKE_ME_STRONG: u32 = 22;
    pub const MAKE_THEM_WEAK: u32 = 23;
    pub const CONSOLIDATE_TERRITORY: u32 = 24;
    pub const BECOME_SOLE_GANG_LEADER: u32 = 25;
    pub const RECRUIT: u32 = 30;
    pub const OFFICIALS: u32 = 31;
    pub const ASSETS: u32 = 41;
    pub const BUY_WEAPONS: u32 = 45;
    pub const BUY_VEHICLES: u32 = 46;
    pub const WIN_GAME: u32 = 49;
    pub const ELECTIONS: u32 = 50;
}

/// Children of the root goal "Win Game" (handler 0x6AF720, table 0x7BBBE8), created when missing.
pub const WIN_GAME_CHILDREN: [u32; 2] = [node::ELECTIONS, node::BECOME_SOLE_GANG_LEADER];

/// Children of the sole-leader goal (0x6AF840, table 0x7BBBF0) while another gang is alive.
pub const SOLE_LEADER_CHILDREN: [u32; 2] = [node::MAKE_ME_STRONG, node::MAKE_THEM_WEAK];

/// The sole-leader handler 0x6AF840 (re-run every turn): with `k = caution / 5 + 1`, for every live
/// gang u (game alive bytes `+0x20C + u`) with power share `O` (own share `S`): if `S > 2kO` (we are much bigger)
/// the hostility towards u rises by `(temper*4+4)*5` when `S > 3kO`, else `(temper*5+5)*2`; if `S < O/k`,
/// `S < O/(2k)` (u is much bigger) the same with `O/(3k)`. Returns true when the own gang is the only one alive
/// (node done, result 2); otherwise the caller creates the missing [`SOLE_LEADER_CHILDREN`]. No random numbers.
pub fn sole_leader_pressure(me: usize, shares: &[i32], alive: &[bool], p: &Personality, hostility: &mut [u8]) -> bool {
    let s = shares[me];
    let k = i32::from(p.caution / 5) + 1;
    let big = (i32::from(p.temper) * 4 + 4) * 5;
    let small = (i32::from(p.temper) * 5 + 5) * 2;
    let mut sole = true;
    for u in 0..shares.len().min(alive.len()) {
        if !alive[u] {
            continue;
        }
        if u != me {
            sole = false;
        }
        let o = shares[u];
        let ko = k.wrapping_mul(o);
        if ko < s {
            if 2 * ko < s {
                let d = if 3 * ko < s { big } else { small };
                hostility[u] = add_gang_hostility(hostility[u], d);
            }
        } else if o / k > s && o / (2 * k) > s {
            let d = if o / (3 * k) > s { big } else { small };
            hostility[u] = add_gang_hostility(hostility[u], d);
        }
    }
    sole
}

/// The children the strengthen goal (0x4B0990, table 0x79C260) wants this turn, in order: Expand Territory only
/// when some gang (any existing slot) holds more than 120 % of our blocks (its node gets `+0x08 = 10`), Recruit
/// only when the other gangs are bigger than us by more than 4 members in total; Consolidate Territory,
/// Officials, Assets, Buy weapons, Buy Vehicles always. `gangs` = (Gang_size, territory blocks) of every
/// existing gang slot, own included.
pub fn make_me_strong_children(own_size: i32, own_blocks: i32, gangs: &[(i32, i32)]) -> Vec<u32> {
    let mut deficit = 0;
    let mut expand = false;
    for &(size, blocks) in gangs {
        if own_size < size {
            deficit += size - own_size;
        }
        if own_blocks * 120 / 100 < blocks {
            expand = true;
        }
    }
    let mut v = Vec::new();
    for t in [
        node::EXPAND_TERRITORY,
        node::CONSOLIDATE_TERRITORY,
        node::RECRUIT,
        node::OFFICIALS,
        node::ASSETS,
        node::BUY_WEAPONS,
        node::BUY_VEHICLES,
    ] {
        if (t == node::EXPAND_TERRITORY && !expand) || (t == node::RECRUIT && deficit <= 4) {
            continue;
        }
        v.push(t);
    }
    v
}

/// The children the attack goal (26) and the weaken-them handler (0x73A130, re-run every turn) create, in order: repeatedly the
/// live gang (alive bytes) without an Attack Enemy child yet whose stance is Cease Fire, Aggression or War and whose
/// power `+0x594` is highest (first one on ties); child `+0x08` = target gang, `+0x40` = 0, 4, 8 … (its rank).
/// Code-read. Quirk GA3: the own gang is not excluded — it becomes a target when its own stance entry is 2..4
/// (several scenarios start AI gangs with own stance 2). `has_child[u]`: an Attack Enemy child for u exists.
pub fn make_them_weak_targets(
    stance: &[u8],
    power: &[i32],
    alive: &[bool],
    has_child: &[bool],
) -> Vec<(usize, i32)> {
    make_them_weak_targets_with(usize::MAX, stance, power, alive, has_child, false)
}

/// [`make_them_weak_targets`] with the option to fix GA3: `fix_ga3` never targets the own gang `me`. (Unfixed, an
/// Attack Enemy node against the own gang makes Attack People / the attack nodes act on ourselves; Attack People
/// itself refuses its own gang.)
pub fn make_them_weak_targets_with(
    me: usize,
    stance: &[u8],
    power: &[i32],
    alive: &[bool],
    has_child: &[bool],
    fix_ga3: bool,
) -> Vec<(usize, i32)> {
    let mut done = has_child.to_vec();
    if fix_ga3 && me < done.len() {
        done[me] = true;
    }
    let mut out = Vec::new();
    loop {
        let mut best: Option<usize> = None;
        for u in 0..done.len() {
            if done[u] || !alive[u] || stance[u] <= 1 {
                continue;
            }
            if best.map_or(true, |b| power[u] > power[b]) {
                best = Some(u);
            }
        }
        let Some(b) = best else { break };
        done[b] = true;
        out.push((b, 4 * out.len() as i32));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personality_rows_by_class() {
        for (i, row) in PERSONALITIES.iter().enumerate() {
            assert_eq!(row[6] as usize, i / 8, "row {i}");
            // volatility >> 3 is a divisor
            assert!(row[5] == 0 || row[5] >> 3 != 0);
        }
        let mut rng = GameRng::new(1);
        let r = pick_personality(Opponents::Aggressive, &mut rng);
        assert_eq!(r, (GameRng::new(1).next() % 8 + 16) as usize);
    }

    #[test]
    fn hostility_helpers() {
        assert_eq!(add_gang_hostility(110, -50), 106);
        assert_eq!(add_gang_hostility(250, 200), 255);
        assert_eq!(set_gang_hostility(90), 106);
        let mut h = [110, 120, 130, 250];
        let mut rows = [[1, 2, 3, 4], [10, 0, 0, 0], [0, 0, 0, 5], [0, 0, 0, 0]];
        apply_hostility_memory(&mut h, &mut rows);
        assert_eq!(h, [121, 122, 133, 255]);
        assert_eq!(rows, [[0; 4], [1, 2, 3, 4], [10, 0, 0, 0], [0, 0, 0, 5]]);
    }

    #[test]
    fn hiring_counts() {
        assert_eq!(candidates_kept(5, Opponents::Passive, 10), (2, true));
        assert_eq!(candidates_kept(1, Opponents::Passive, 60), (1, false));
        assert_eq!(candidates_kept(7, Opponents::Aggressive, 79), (5, true));
        assert_eq!(candidates_kept(0, Opponents::Normal, 0), (0, true));
        assert_eq!(lieutenants_wanted(0), 1);
        assert_eq!(lieutenants_wanted(7), 2);
        assert_eq!(lieutenants_wanted(50), 3);
        assert_eq!(recruit_orders_kept(1, Opponents::Passive), 1);
        assert_eq!(recruit_orders_kept(5, Opponents::Random), 3);
        let t = HireTest { gang_size: 40, wage_bill: 900, demand: 150, income: 1000, wage_expense: 900, cash: 20000 };
        assert!(wants_member(&t, 0)); // wage expense 900 < 20000 / 22 = 909
        assert!(!wants_member(&HireTest { cash: 19000, ..t }, 0));
        assert!(wants_member(&HireTest { cash: 19000, ..t }, 12)); // size 40 < 30 + 6? no; 900 < 19000 / 10
        assert!(wants_member(&HireTest { cash: 0, gang_size: 35, ..t }, 12));
    }

    fn w8<T: Copy + Default>(v: [T; 4]) -> [T; MAX_GANGS] {
        std::array::from_fn(|g| if g < 4 { v[g] } else { T::default() })
    }

    /// Four-gang rows of `+0x4BB` as the wide rows `diplomacy_week` takes.
    fn rows8(v: &[[u8; 4]; 4]) -> Vec<[u8; MAX_GANGS]> {
        v.iter().map(|&r| w8(r)).collect()
    }

    fn gang(index: usize, host: [u8; 4], last: [u8; 4], stance: [u8; 4], pers: [u8; 7]) -> AiGang {
        AiGang {
            index,
            hostility: w8(host),
            last_hostility: w8(last),
            stance: w8(stance),
            personality: Personality::from_bytes(pers),
            ..AiGang::default()
        }
    }

    /// Golden values: the original 0x6D5D70 run in the emulator (EmuCall oracle) on four fabricated gangs (real
    /// `Gang_net_worth`, `BitGrid_count`, `Gang_size` on empty lists; the territory distance 0x413810 stubbed to
    /// 3, 0 and −1).
    #[test]
    fn power_golden() {
        let view = |share, distance, net_worth, blocks| GangView {
            alive: true,
            share,
            distance,
            net_worth,
            blocks,
            mayor_campaign: false,
        };
        // case A: money goal 300000, caution 10, distance 3
        let mut g = gang(1, [120, 0, 130, 140], [0; 4], [3, 0, 4, 2], PERSONALITIES[9]);
        let views = [view(33, 3, 250_000, 1), view(21, 3, 100_000, 2), view(37, 3, 400_000, 3), view(9, 3, 50_000, 0)];
        let goal = VictoryGoal { mode: 2, blocks: 0, money: 300_000, weeks: 0, week: 10 };
        assert_eq!(power_assessment(&mut g, &views, &goal), Some(2));
        assert_eq!(g.power[..4], [100, 0, 140, 0]);
        assert_eq!(g.hostility[..4], [120, 0, 255, 140]);
        // case B: territory goal 20 blocks, gang 3 out of the game
        let mut g = gang(1, [250, 0, 110, 140], [0; 4], [4, 0, 1, 3], PERSONALITIES[14]);
        let mut views = [view(40, 0, 1000, 13), view(10, 0, 2000, 5), view(45, 0, 3000, 15), view(5, 0, 900_000, 0)];
        views[3].alive = false;
        let goal = VictoryGoal { mode: 1, blocks: 20, money: 0, weeks: 0, week: 10 };
        assert_eq!(power_assessment(&mut g, &views, &goal), Some(2));
        assert_eq!(g.power[..4], [56, 0, 18, 0]);
        assert_eq!(g.hostility[..4], [250, 0, 255, 140]);
        // case C: time limit, no path between territories (distance -1), richest gang leads
        let mut g = gang(2, [250, 120, 0, 107], [0; 4], [2, 1, 3, 4], PERSONALITIES[5]);
        let mut views = [view(27, -1, 300_000, 1), view(13, -1, 10_000, 2), view(36, -1, 20_000, 3), view(24, -1, 250_000, 0)];
        views[0].mayor_campaign = true;
        let goal = VictoryGoal { mode: 3, blocks: 0, money: 0, weeks: 30, week: 27 };
        assert_eq!(power_assessment(&mut g, &views, &goal), Some(0));
        assert_eq!(g.power[..4], [-175, -40, -350, -280]);
        assert_eq!(g.hostility[..4], [255, 120, 0, 107]);
    }

    /// Golden values: the original 0x6AF840 run in the emulator (EmuCall oracle; fabricated node, gang and game,
    /// the child lookup 0x677970 stubbed to "already there").
    #[test]
    fn sole_leader_golden() {
        let mut h = [120, 0, 110, 130];
        let p = Personality::from_bytes([10, 4, 0, 191, 126, 191, 1]);
        assert!(!sole_leader_pressure(1, &[5, 40, 2, 53], &[true; 4], &p, &mut h));
        assert_eq!(h, [140, 0, 150, 130]);
        let mut h = [200, 106, 0, 106];
        let p = Personality::from_bytes([0, 4, 1, 63, 192, 191, 2]);
        assert!(!sole_leader_pressure(2, &[50, 12, 5, 33], &[true, true, true, false], &p, &mut h));
        assert_eq!(h, [255, 136, 0, 106]);
        let mut h = [200, 106, 150, 0];
        let p = Personality::from_bytes([5, 4, 1, 63, 192, 191, 0]);
        assert!(sole_leader_pressure(3, &[50, 12, 5, 33], &[false, false, false, true], &p, &mut h));
        assert_eq!(h, [200, 106, 150, 0]);
        assert_eq!(make_me_strong_children(10, 10, &[(10, 10), (12, 12), (13, 3)]), vec![24, 30, 31, 41, 45, 46]);
        assert_eq!(make_me_strong_children(10, 10, &[(10, 10), (11, 13)]), vec![14, 24, 31, 41, 45, 46]);
        let t = make_them_weak_targets(&[3, 1, 4, 2], &[50, 99, 20, 50], &[true, true, true, true], &[false; 4]);
        assert_eq!(t, vec![(0, 0), (3, 4), (2, 8)]);
        let t = make_them_weak_targets(&[3, 1, 4, 2], &[50, 99, 20, 50], &[true, true, false, true], &[true, false, false, false]);
        assert_eq!(t, vec![(3, 0)]);
    }

    #[test]
    fn fix_options_ga1_ga3() {
        let t = make_them_weak_targets_with(0, &[3, 1, 4, 2], &[50, 99, 20, 50], &[true; 4], &[false; 4], true);
        assert_eq!(t, vec![(3, 0), (2, 4)]);
        assert_eq!(job_manpower_with(0, &[(1, 2)], true), (2, 0x100));
        assert_eq!(job_manpower_with(0, &[(1, 2)], false), job_manpower(0, &[(1, 2)]));
    }

    /// Golden values: the original 0x6DD950 run in the emulator (EmuCall oracle) on four fabricated gangs with the
    /// real gang vtable 0x781428 (docs/systems/gang_ai.md, "Verification").
    #[test]
    fn diplomacy_golden() {
        struct Case {
            me: AiGang,
            stances: [[u8; 4]; 4],
            seed: u32,
            host: [u8; 4],
            stance: [u8; 4],
            prev: [u8; 4],
            weight: [u8; 4],
            seed_after: u32,
        }
        let cases = [
            Case {
                me: gang(1, [150, 0, 130, 200], [120, 0, 140, 200], [2, 0, 2, 2], PERSONALITIES[9]),
                stances: [[0, 3, 0, 0], [0; 4], [0, 4, 3, 0], [0, 1, 0, 0]],
                seed: 12345,
                host: [138, 0, 152, 185],
                stance: [1, 0, 2, 1],
                prev: [2, 0, 2, 2],
                weight: [7, 2, 12, 7],
                seed_after: 3837989202,
            },
            Case {
                me: gang(1, [100, 0, 250, 120], [180, 0, 100, 240], [1, 0, 4, 3], PERSONALITIES[6]),
                stances: [[0, 2, 0, 0], [0; 4], [0; 4], [0, 4, 0, 0]],
                seed: 7,
                host: [114, 0, 178, 161],
                stance: [1, 0, 2, 1],
                prev: [1, 0, 4, 3],
                weight: [7, 2, 12, 7],
                seed_after: 3144650392,
            },
            Case {
                me: gang(2, [180, 220, 0, 110], [180, 200, 0, 160], [1, 1, 0, 3], PERSONALITIES[19]),
                stances: [[2, 1, 0, 4], [0, 4, 3, 0], [0; 4], [0, 0, 2, 1]],
                seed: 99,
                host: [179, 245, 0, 166],
                stance: [2, 4, 0, 1],
                prev: [1, 1, 0, 3],
                weight: [12, 22, 2, 7],
                seed_after: 99,
            },
            Case {
                me: gang(3, [200, 107, 140, 0], [200, 107, 141, 0], [4, 1, 2, 0], [0, 12, 1, 127, 192, 127, 2]),
                stances: [[0, 0, 0, 2], [0, 1, 0, 4], [0; 4], [0; 4]],
                seed: 424242,
                host: [230, 175, 142, 0],
                stance: [1, 1, 1, 0],
                prev: [4, 1, 2, 0],
                weight: [7, 7, 7, 2],
                seed_after: 405547791,
            },
        ];
        for (i, c) in cases.iter().enumerate() {
            let mut g = c.me;
            let mut rng = GameRng::new(c.seed);
            diplomacy_week(&mut g, &rows8(&c.stances), &mut rng);
            assert_eq!(g.hostility[..4], c.host, "case {i}");
            assert_eq!(g.last_hostility[..4], c.host, "case {i}");
            assert_eq!(g.stance[..4], c.stance, "case {i}");
            assert_eq!(g.prev_stance[..4], c.prev, "case {i}");
            assert_eq!(g.stance_weight[..4], c.weight, "case {i}");
            assert_eq!(rng.seed, c.seed_after, "case {i}");
        }
        // GA1 fixed = the original fed with "their stance towards themselves" replaced by their stance towards us
        for c in &cases {
            let (mut a, mut b) = (c.me, c.me);
            let mut s2 = c.stances;
            for (g, row) in s2.iter_mut().enumerate() {
                row[g] = c.stances[g][c.me.index];
            }
            let (mut r1, mut r2) = (GameRng::new(c.seed), GameRng::new(c.seed));
            diplomacy_week_with(&mut a, &rows8(&c.stances), &mut r1, true);
            diplomacy_week(&mut b, &rows8(&s2), &mut r2);
            assert_eq!((a.hostility, a.stance, r1.seed), (b.hostility, b.stance, r2.seed));
        }
    }

    /// Golden values: 0x6D55E0 (masks 0x91 and 0), 0x6F9F60 (failed kill / kill + type 3) and 0x6D5BA0 (two jobs)
    /// run in the emulator on fabricated hoods, lists and plans give the same results (job 2 confirms the 0x80 mask
    /// of type 1, BUGS.md GA2); the CRT memcpy 0x76AF10 used by the hostility memory copies overlapping rows like
    /// memmove.
    #[test]
    fn choosers() {
        let hoods = [
            HoodView { intelligence: 100, skills: [0; 10], busy: false },
            HoodView { intelligence: 120, skills: [0; 10], busy: true },
            HoodView { intelligence: 40, skills: [90, 0, 0, 0, 90, 0, 0, 90, 0, 0], busy: false },
        ];
        assert_eq!(best_hood(0, &hoods), Some(0));
        assert_eq!(best_hood(0x91, &hoods), Some(2));
        assert!(suits_failed_orders(40, &[20; 10], 1 << 26));
        assert!(!suits_failed_orders(40, &[19; 10], 1 << 26));
        assert!(suits_failed_orders(40, &[0; 10], 1 << 3));
        assert!(!suits_failed_orders(31, &[99; 10], 1 << 3));
        assert_eq!(job_manpower(0, &[(7, 3), (7, 2), (26, 4)]), (5, 0xD0));
        assert_eq!(job_manpower(0, &[(26, 4), (14, 2)]), (6, 0xD1));
        assert_eq!(job_manpower(0, &[(26, 4), (14, 2), (7, 3)]), (9, 0xD1));
        assert_eq!(job_manpower(0, &[(1, 2), (3, 5)]), (5, 0x80));
    }
}
