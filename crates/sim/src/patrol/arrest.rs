// SPDX-License-Identifier: GPL-3.0-or-later
//! Arrests on the street (docs/systems/patrols.md, "Stopping a hood"): whether a detective goes for a hood
//! he (or one of his squad) noticed (`Detective_stop` 0x7496F0, virtual `+0x100` of type 0x12) and how the hood
//! answers (virtual `+0x104`: `Gangster_answer_arrest` 0x4D9FB0 for gangsters / lieutenants, `Hood_arrest`
//! 0x6F8F90 for plain hoods).

/// The inputs of [`stops`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopInput {
    /// `Pos_distance` 0x60ACF0 from the detective to the hood (sub-units, 96 per tile).
    pub distance: i32,
    /// The detective already escorts a prisoner (`+0xBC`).
    pub has_prisoner: bool,
    /// Type of the detective's current order (`+0x54` → `+0x10`), `None` without an order.
    pub order_type: Option<u8>,
    /// The hood: type byte `+0x0A`, `+0x84` flags, suspicion `+0x7C` (i16).
    pub hood_type: u8,
    pub flags_84: u32,
    pub suspicion: i16,
    /// The detective's `+0x90` bit for the hood's gang (`Police_on_payroll` 0x51B2C0, gangs 0–3).
    pub on_payroll: bool,
    /// The detective's `Actor_hostility` / `Actor_fear` (0x5A2AB0 / 0x5A42B0) towards the hood's gang.
    pub hostility: u8,
    pub fear: u8,
}

/// What [`stops`] decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// Returns 0, nothing happens.
    Ignore,
    /// The whistle (sound 10 at the detective) but no arrest: the person is not a hood (types 0x1A..0x1F) or
    /// already arrested. Returns 0.
    WhistleOnly,
    /// Whistle, an arrest marker (game list `+0x2A8`, 0x5212C0, at the hood) and the hood's virtual `+0x104`
    /// ([`gangster_answer`] / [`hood_arrest`]).
    Arrest,
}

/// `Detective_stop` 0x7496F0. More than 0xC0 sub-units (2 tiles) away, or busy (a prisoner, or an order other
/// than patrol 0xE) → ignored. A gang hood (gang ≠ 0xF) not yet arrested is let go unless
/// `hostility + suspicion ≥ fear` (`fear + 64` when the detective is on that gang's payroll); a hood without
/// gang or an arrested one is not tested here (an arrested one then only gets the whistle).
pub fn stops(i: &StopInput) -> Stop {
    if i.distance > 0xC0 || i.has_prisoner || i.order_type.is_some_and(|t| t != 0x0E) {
        return Stop::Ignore;
    }
    let hood = (0x1A..0x20).contains(&i.hood_type);
    let arrested = i.flags_84 & 0x80 != 0;
    if hood && !arrested && i.flags_84 & 0x1F != 0xF {
        let lhs = i32::from(i.hostility) + i32::from(i.suspicion);
        let rhs = i32::from(i.fear) + if i.on_payroll { 0x40 } else { 0 };
        if lhs < rhs {
            return Stop::Ignore;
        }
    }
    if !hood || arrested {
        return Stop::WhistleOnly;
    }
    Stop::Arrest
}

/// After the hood's answer (0x7496F0, by the type of the object his id `+0x40` now names — an arrest can
/// replace a plain hood by a gangster or lieutenant): dead → nothing (returns 0). Resisted (virtual `+0x104`
/// returned 0): the detective's squad is sent after him (an order of type 0x1A, "kill", on him, given through
/// 0x74A4C0). Arrested: the detective's current order is put back in his queue (0x568F20), he gets an escort
/// order (type 0x20, `Escort_prisoner` 0x746950) and `+0xBC` = the prisoner (for a type 0x1D the hood's
/// `+0xBC`); an accountant / lawyer (0x1A / 0x1B) also loses his order and goals and stands (stop goal of 10000
/// ticks). Returns 1 for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterStop {
    Nothing,
    Chase,
    Escort,
}

pub fn after_stop(alive: bool, arrested: bool) -> AfterStop {
    match (alive, arrested) {
        (false, _) => AfterStop::Nothing,
        (true, false) => AfterStop::Chase,
        (true, true) => AfterStop::Escort,
    }
}

/// The inputs of [`gangster_answer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerInput {
    /// Squad size of the arrester: detective 0x12 `+0xA4`, FBI leader 0x14 `+0xA0`, gangster / lieutenant `+0x120`
    /// (another type: the call returns 0 at once, see [`gangster_answer`]).
    pub their_count: i32,
    /// The gangster's own hoods (`+0x120`, count of `+0x114`).
    pub own_count: i32,
    /// His current goal is a shoot goal (kind 3): he is in a fight already.
    pub shooting: bool,
    /// His byte `+0x80`: intelligence (decided run 48 b: the save's hood field `+0x80`, docs/BUGS.md G1).
    pub stat_80: u8,
    /// He stands on a block-centre tile (kind 2) whose illegal type byte `+0x54` is 10: a gang HQ (decided run 48 b,
    /// [`super::answer::on_type10`]).
    pub on_type10_business: bool,
    /// His virtual `+0x148`: armed (decided run 48 b: the same slot as `tick::messages::armed` / gang_fight); 0 → he
    /// gives up (value 0xA1).
    pub can_resist: bool,
}

/// The gangster's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// `v < 0x14`: virtual `+0x14C` on the arrester (he attacks); a sound for the local player's gang. Returns 0.
    Fight,
    /// `0x14 ≤ v ≤ 0x80`: his orders are dropped and he runs home (order type 0xD with the run flag to the gang's
    /// `+0x2D6` position = the hideaway, decided run 48 b: `Gang_move_hideaway` 0x6DBC40 writes it). Returns 0.
    Flee,
    /// `v > 0x80`: he and all his hoods are arrested (`+0x84 |= 0x80`, weapons taken, 0x6F8D70), his car is given
    /// up, the player is told (0x480E30 / 0x4808C0), they walk with the arrester (stop goals of 12000 ticks
    /// following him). Returns 1.
    Surrender,
}

/// `Gangster_answer_arrest` 0x4D9FB0, the value `v`:
/// - in a fight: 0; otherwise a base by the odds — `+64` when `own + 1 < their − 1`, `0` when `own + 1 ≤ their + 3`,
///   else `−64` — plus `(rand() & 0x1F) + stat_80 − 16` (one draw);
/// - `+100000` on a type-10 business (`25000` added to an `int *` in the decompiled code);
/// - `0xA1` when he cannot resist ([`AnswerInput::can_resist`]).
pub fn answer_value(rng: &mut crate::rng::GameRng, i: &AnswerInput) -> i32 {
    let mut v = if i.shooting {
        0
    } else {
        let base = if i.own_count + 1 < i.their_count - 1 {
            0x40
        } else if i.own_count + 1 <= i.their_count + 3 {
            0
        } else {
            -0x40
        };
        base + (rng.next() & 0x1F) + i32::from(i.stat_80) - 0x10
    };
    if i.on_type10_business {
        v += 100_000;
    }
    if !i.can_resist {
        v = 0xA1;
    }
    v
}

pub fn answer(v: i32) -> Answer {
    if v < 0x14 {
        Answer::Fight
    } else if v <= 0x80 {
        Answer::Flee
    } else {
        Answer::Surrender
    }
}

/// `Hood_arrest` 0x6F8F90 (virtual `+0x104` of the plain hood 0x1D, and the base every hood class reaches):
/// what happens to the hood who is arrested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoodArrest {
    /// A plain hood of a gangster (`+0xBC`): the gangster answers instead (his virtual `+0x104`).
    ByHisGangster,
    /// A plain hood of a lieutenant (`+0xC0`), without gangster: he becomes a gangster (new 0x1C, `Hood1C_ctor`,
    /// copied by 0x4D9C20, out of the lieutenant's squad `+0x1A0`, the old object deleted) who answers.
    PromotedToGangster,
    /// A gang's plain hood without either: he becomes a lieutenant (new 0x1F, `Hood1F_ctor`, 0x499F80) who
    /// answers.
    PromotedToLieutenant,
    /// A plain hood of no gang: nothing (returns 0).
    Nothing,
    /// Any other class reaching the base: `+0x84 |= 0x80`, his weapon leaves the stocks (0x6F8D70); a lieutenant's
    /// own hood with `+0xB8` bit 0 sets the lieutenant's `+0x17A` = 1 (reschedule). Returns 1.
    Arrested,
}

pub fn hood_arrest(is_plain: bool, has_gangster: bool, has_lieutenant: bool, has_gang: bool) -> HoodArrest {
    if !is_plain {
        HoodArrest::Arrested
    } else if has_gangster {
        HoodArrest::ByHisGangster
    } else if has_lieutenant {
        HoodArrest::PromotedToGangster
    } else if has_gang {
        HoodArrest::PromotedToLieutenant
    } else {
        HoodArrest::Nothing
    }
}

/// `Detective_bribe` 0x74A090 (virtual `+0x104` of the detective, from the bribe order of a hood): refused
/// when `hostility − fear` towards the hood's gang (gang bits `+0x84` without 0xE0) exceeds the hood's byte
/// `+0x80` (then the detective's hostility towards that gang += 0x10, virtual `+0x6C`). Accepted: the event he
/// investigates (`+0xC0`) is dropped when `CrimeEvent_has_gang` 0x724D50 (a perpetrator with `+0x84 & 0x1F` = the
/// hood's gang; `gang_ai_handlers2::event_has_gang`) accepts it (the investigator-was-bribed message), and he and every
/// member of his squad stand still for 12000 ticks (a stop goal; with the second argument set, at the end of a
/// path towards the place `Pos_spiral_spot` 0x60BAB0 picks (two draws, a pavement spot) and back). Both helpers
/// identified (run 49 b, names.csv); this function is the accept test only.

pub fn bribe_accepted(hostility: u8, fear: u8, stat_80: u8) -> bool {
    i32::from(hostility) - i32::from(fear) <= i32::from(stat_80)
}
