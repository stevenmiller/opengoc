// SPDX-License-Identifier: GPL-3.0-or-later
//! The gangsters' fight decisions (helper "officers3", session 4): what a gangster / lieutenant does when an
//! officer or another gang's man attacks him, is seen or spotted (`Gangster_on_message` 0x4C9A60 codes 0, 3, 4,
//! 9, 0xC, 0x14, 0x15). docs/systems/tick.md "Gang fight decisions".
//!
//! - against officers: `Gangster_fight_officers` 0x4CA5E0 ([`officers_choice`]);
//! - against a gang: `Gangster_fight_gang` 0x4CA710 ([`gang_choice`]) picks one of five actions, each a score
//!   test ([`odds_base`], [`action`]): 0x4CA9D0 [`Action::Answer`], 0x4CABD0 [`Action::Raid`], 0x4CACE0
//!   [`Action::Feud`], 0x4CAE40 [`Action::Hunt`], 0x4CAF80 [`Action::Pursue`].
//!
//! Verified against the emulator (`tools/gangfightcase.py choice score`, test `gang_fight_golden`).

/// Global 0x79D538 (32 bytes): by order type, how hard an order is to drop for a fight (0, 1 or 2; read by
/// 0x4CA710 with the other gangster's order type, or 0, and by the week start 0x48FF82 for the plan class), and the
/// 32 bytes after it (0x79D558, a separate read-only table: only reads at 0x57A1EE / 0x6F02AE, no writer), which the
/// readers of 0x79D538 index for order types 32..63 (no bounds test: 0x4CA731 `MOV AL,[EAX+0x79D538]` with the
/// zero-extended type byte; 0x4910E1 .. 0x491404 likewise). The 64 bytes are exe data: they are read from the
/// install at run time (`ExeTexts::order_fight`, 0 without an install), not kept in this source.
///
/// For any order type: types 32..63 read the second table's bytes as the original does (the first two of them are
/// neither "< 2" nor "== 2" in 0x4CA710). Order types stop at 60 (crime.txt has 61 records), so 64.. never occur
/// (0 here).
pub fn order_fight(order_type: u8) -> u8 {
    formats::tables::exe::ExeTexts::install().order_fight.get(usize::from(order_type)).copied().unwrap_or(0)
}

/// The five actions of 0x4CA710 (and the fight through slot `+0x14C` on `Hood_find_enemy(0)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Same gang (a friend hit him) and he is not chasing: slot `+0x14C(Hood_find_enemy(0))`.
    FightNearest,
    Act(Action),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// 0x4CA9D0 `Gangster_answer_gang`: the player's log 0x480700, then by the code (see [`answer`]).
    Answer,
    /// 0x4CABD0 `Gangster_raid_gang`: an order of type 0x1D on him (score with his hood count).
    Raid,
    /// 0x4CACE0 `Gangster_feud_gang`: only at war (gang byte `+0x4BB + his gang` > 1); chase order, score > 2.
    Feud,
    /// 0x4CAE40 `Gangster_hunt_gang`: chase order, score > 3.
    Hunt,
    /// 0x4CAF80 `Gangster_pursue_gang`: chase order, score > 5.
    Pursue,
}

/// What the gangster himself is doing for 0x4CA710 (`cVar6`): 0 chasing (order type 0x1A or head goal kind 3),
/// 1 fleeing (kind 5), 3 tailing (kind 6; `tail_him` when its target `+8` is the other), 2 anything else (no
/// order, no goals, other kinds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MyState {
    pub mode: u8,
    pub tail_him: bool,
}

pub fn my_state(order_type: Option<u8>, head: Option<(u8, bool)>) -> MyState {
    let mut s = MyState { mode: 2, tail_him: false };
    match order_type {
        None => {}
        Some(0x1A) => s.mode = 0,
        Some(_) => {
            if let Some((kind, him)) = head {
                s.mode = match kind {
                    3 => 0,
                    5 => 1,
                    6 => {
                        s.tail_him = him;
                        3
                    }
                    _ => 2,
                };
            }
        }
    }
    s
}

/// `Gangster_fight_gang` 0x4CA710 (`this` = me, the other `him`, `table_type` = an order type for
/// [`ORDER_FIGHT_TABLE`] (also: nonzero → he counts as "attacking", `local_1` = 3), the code is passed on).
/// `his_head`: the kind of his order's head goal. `other_officers`: `Other_officers_near` 0x4C6A10 at my position.
/// `his_shooting`: his virtual `+0xB4`.
pub fn gang_choice(my_gang: u8, his_gang: u8, his_shooting: i32, other_officers: bool, me: MyState, his_head: Option<u8>, table_type: u8) -> Option<Choice> {
    let t = order_fight(table_type);
    let mut his = if table_type != 0 { 3 } else { 2 };
    match his_head {
        Some(3) => his = 0,
        Some(5) => his = 1,
        _ => {}
    }
    let free = !other_officers || (his_shooting != 0xF && i32::from(my_gang & 0x1F) == his_shooting);
    if !free {
        return None;
    }
    if (my_gang ^ his_gang) & 0x1F == 0 {
        return (me.mode != 0).then_some(Choice::FightNearest);
    }
    let a = |x: Action| Some(Choice::Act(x));
    match (me.mode, his) {
        (0, 0) => a(Action::Answer),
        (0, 1) => a(Action::Raid),
        (2, 0) => a(Action::Answer),
        (2, 2) => a(Action::Feud),
        (2, 3) if t < 2 => a(Action::Hunt),
        (2, 3) if t == 2 => a(Action::Answer),
        (3, 3) if me.tail_him && t < 2 => a(Action::Pursue),
        (3, 3) if me.tail_him && t == 2 => a(Action::Answer),
        (3, 0) if !me.tail_him => a(Action::Answer),
        _ => None,
    }
}

/// The common start of the five actions (`b` in the doc): no order 0; order type 0 or 0xE 2, else 1; order flag
/// 2 (`+0x0C`) −1; my attitude to his gang (`Actor_attitude` 0x5A4400) > 0x80 +1; my intelligence `+0x80` > 0x20
/// −1; then above 3 → 3, all as a byte (so −1 becomes 3).
pub fn odds_base(order: Option<(u8, bool)>, attitude: u8, intelligence: u8) -> u8 {
    let mut b: u8 = 0;
    if let Some((typ, flag2)) = order {
        b = if typ == 0 || typ == 0xE { 2 } else { 1 };
        if flag2 {
            b = b.wrapping_sub(1);
        }
    }
    if attitude > 0x80 {
        b = b.wrapping_add(1);
    }
    if intelligence > 0x20 {
        b = b.wrapping_sub(1);
    }
    b.min(3)
}

/// The inputs of an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Odds {
    pub base: u8,
    /// `Gang_strength_near` 0x4C6600 of my gang / of his gang at my position.
    pub mine: u8,
    pub his: u8,
    /// His hood count `+0x120` (0x4CABD0 only).
    pub his_hoods: u8,
    /// The gang byte `+0x4BB + his gang` (0x4CACE0 only).
    pub war: u8,
    /// Slot `+0x148` (armed).
    pub armed: bool,
}

/// What an action does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// Slot `+0x14C(him)`: attack him now.
    Fight,
    /// `Gangster_flee_group` 0x4CB790(him).
    Flee,
    /// A new order through `Gangster_take_order` 0x4C8A70: type 0x1A (flags 2, his position, target him).
    Chase,
    /// A new order of type 0x1D (target him, no position).
    Raid,
}

/// The score test of an action for the message `code`.
pub fn action(a: Action, o: Odds, code: u8) -> Outcome {
    let s = o.base.wrapping_sub(o.his).wrapping_add(o.mine).wrapping_add(1);
    match a {
        Action::Answer => match code {
            0 if s >= 4 && o.armed => Outcome::Fight,
            3 | 4 if s < 3 || !o.armed => Outcome::Flee,
            3 | 4 => Outcome::Fight,
            9 if o.armed => Outcome::Chase,
            _ => Outcome::Nothing,
        },
        Action::Raid => {
            let s = o.base.wrapping_sub(o.his_hoods.wrapping_add(1)).wrapping_add(1).wrapping_add(o.mine);
            if s > 2 {
                Outcome::Raid
            } else {
                Outcome::Nothing
            }
        }
        Action::Feud if o.war > 1 && s > 2 && o.armed => Outcome::Chase,
        Action::Hunt if s > 3 && o.armed => Outcome::Chase,
        Action::Pursue if s > 5 && o.armed => Outcome::Chase,
        _ => Outcome::Nothing,
    }
}

/// `Gangster_fight_officers` 0x4CA5E0: only when he sees the officer (`Pos_line_of_sight`); armed and
/// `Officers_near` 0x4C6E00 < `Gang_strength_near(my gang)` / 4 × 5 → a chase order on him unless already
/// chasing (order type 0x1A); otherwise `Gangster_flee_group`.
pub fn officers_choice(sees: bool, armed: bool, mine: i32, officers: i32, chasing: bool) -> Outcome {
    if !sees {
        return Outcome::Nothing;
    }
    if armed && officers < mine / 4 * 5 {
        return if chasing { Outcome::Nothing } else { Outcome::Chase };
    }
    Outcome::Flee
}

/// The spotting roll of codes 9 and 0x14: `rand() & 0x3F` (the game rand 0x712500, never negative) + my intelligence
/// `+0x80` > his stealth `+0xB0`.
pub fn spots(draw: i32, intelligence: u8, his_stealth: u8) -> bool {
    (draw & 0x3F) + i32::from(intelligence) > i32::from(his_stealth)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_types_past_the_table_read_the_next_bytes() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        assert_eq!(order_fight(0x1F), 2);
        assert_eq!((order_fight(0x20), order_fight(0x21), order_fight(0x22), order_fight(0x23)), (30, 10, 30, 0));
        assert_eq!(order_fight(0x3F), 12);
        assert_eq!(order_fight(0x40), 0);
        // 0x20 as the spotted man's order type: t = 30 is neither < 2 nor == 2, so no hunt / answer
        let me = MyState { mode: 2, tail_him: false };
        assert_eq!(gang_choice(0, 1, 0xF, false, me, None, 0x20), None);
    }

    #[test]
    fn base_wraps_to_three() {
        assert_eq!(odds_base(None, 0x80, 0x21), 3);
        assert_eq!(odds_base(Some((0, false)), 0x81, 0), 3);
        assert_eq!(odds_base(Some((5, true)), 0x80, 0), 0);
    }
}
