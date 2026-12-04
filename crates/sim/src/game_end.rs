// SPDX-License-Identifier: GPL-3.0-or-later
//! End-of-game checks (`GameEnd_check` 0x666F40) and the Hall of Fame (`HallOfFame_add` 0x667DA0), run at the end of
//! every week by `Week_end` 0x65FA00 (docs/systems/game_end.md).

use crate::rng::CrtRng;

/// Scenario objective, game byte `+0x25A8` (chunk 25 settings; targets `+0x25AC`, `+0x25B0`, `+0x25B4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Objective {
    /// 0: no target (free game).
    Free,
    /// 1: control `+0x25AC` blocks.
    Blocks,
    /// 2: reach a net worth of `+0x25B0`.
    Money,
    /// 3: have the best score in week `+0x25B4`.
    BestScore,
    /// Any other value: none of the objective checks apply.
    Other(u8),
}

impl Objective {
    pub fn from_byte(b: u8) -> Objective {
        match b {
            0 => Objective::Free,
            1 => Objective::Blocks,
            2 => Objective::Money,
            3 => Objective::BestScore,
            x => Objective::Other(x),
        }
    }
}

/// The gang fields the checks read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GangState {
    /// `+0x24 & 0x38000000 != 0`: the gang is out of the game.
    pub out: bool,
    /// `+0x4BB + j`: stance towards gang `j` (0 alliance, 1 peace, 2 cease fire, 3 aggression, 4 war; `gang_ai::Stance`):
    /// `true` = not an alliance (code 2 needs an alliance both ways with every living gang).
    pub rival: [bool; crate::gang_slots::MAX_GANGS],
    /// `+0x4CC`: the gang's boss won the mayor election (`election_week::week_world` sets it; code 3 / 12).
    pub f_4cc: bool,
    /// `+0x4CD`: the gang is out of the game because its boss was convicted (`court_week` sets it; codes 10 / 11,
    /// and [`gang_must_go`]).
    pub f_4cd: bool,
    /// `+0x4E8`: weeks since the gang went straight (`gang_week_update::lawyer_weeks`, reset when the lawyer can no
    /// longer keep it straight; code 4 after more than 2 weeks).
    pub f_4e8: i32,
    /// `+0x514` cash.
    pub cash: i32,
}

/// One gang's row of the latest week in the weekly history (`g_last_week_report` 0x7C0038, row `count - 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HistoryRow {
    /// `+0x00`: net worth (0x6DD2A0).
    pub net_worth: i32,
    /// `+0x04`: blocks controlled.
    pub blocks: i32,
    /// `+0x08`: hoods (gang `+0x528` minus the two advisors).
    pub hoods: i32,
}

/// Everything 0x666F40 reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndInputs {
    /// Game `+0x505`: the local player's gang.
    pub me: usize,
    /// Game `+0x20C + i`: gang still playing. One entry per gang slot in play (the original's four; a Fan game of
    /// more gangs all of them, run 82 y), as [`EndInputs::gangs`] and [`EndInputs::last_week`].
    pub alive: Vec<bool>,
    pub gangs: Vec<GangState>,
    /// Game `+0x210`: the player's gang object (normally `me`; `None` = null pointer).
    pub player: Option<usize>,
    /// What 0x666F40 reads through `+0x210` when bug GX9 has overwritten its low byte (`crate::player_pointer`):
    /// the bytes a few offsets below the player's gang; `None` = the pointer is intact ([`EndInputs::player`]).
    pub player_override: Option<GangState>,
    pub objective: Objective,
    pub target_blocks: i32,
    pub target_money: i32,
    pub target_week: i32,
    /// Game `+0x2594` (already incremented for the new week).
    pub week: i32,
    pub last_week: Vec<HistoryRow>,
}

/// Result of the checks: the ending code for game byte `+0x16D0` (0 = the game goes on) and, for some endings, the
/// value written to the player gang's `+0x4E4` (used as a Hall of Fame bonus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending {
    pub code: u8,
    pub gang_4e4: Option<i32>,
}

/// Score used by the "best score" objective: the net worth, but from 20 000 000 on `blocks × hoods × 20 000 000`
/// (i32, wrapping — large values turn negative, as in the original).
pub fn objective_score(r: &HistoryRow) -> i32 {
    if r.net_worth >= 20_000_000 {
        r.blocks.wrapping_mul(r.hoods).wrapping_mul(20_000_000)
    } else {
        r.net_worth
    }
}

/// The gangs whose `+0x4CC` makes the player lose a free game (code 12). The original lists the other three gangs
/// for players 0 and 1, but `{0, 1, 2}` for player 2 and `{1, 2, 3}` for player 3 (copy-paste bug, verified in the
/// emulator; reproduced).
pub const LOSE_4CC_GANGS: [[usize; 3]; 4] = [[1, 2, 3], [0, 2, 3], [0, 1, 2], [1, 2, 3]];

/// 0x666F40. `crt` is the C runtime `rand` (drawn only for the jailed-boss ending).
pub fn check_game_end(i: &EndInputs, crt: &mut CrtRng) -> Ending {
    check_game_end_with(i, crt, false)
}

/// `check_game_end` with BUGS.md G4 corrected when `fix_g4` is set.
pub fn check_game_end_with(i: &EndInputs, crt: &mut CrtRng, fix_g4: bool) -> Ending {
    let me = i.me;
    let n = i.gangs.len();
    let win = |code| Ending { code, gang_4e4: Some(20) };
    let end = |code| Ending { code, gang_4e4: None };
    let rivals = (0..n)
        .filter(|&j| j != me && (i.gangs[j].rival[me] || i.gangs[me].rival[j]) && i.alive[j])
        .count();
    if rivals == 0 {
        return win(2);
    }
    let player = i.player_override.or(i.player.map(|p| i.gangs[p]));
    if let (Objective::Free, Some(p)) = (i.objective, player) {
        if p.f_4cc {
            return Ending { code: 3, gang_4e4: Some(10) };
        }
        if p.f_4e8 > 2 {
            return Ending { code: 4, gang_4e4: Some(1) };
        }
    }
    let row = &i.last_week;
    let scores: Vec<_> = row.iter().map(objective_score).collect();
    let others = || (0..n).filter(move |&g| g != me);
    let at_week = i.objective == Objective::BestScore && i.target_week == i.week;
    if i.objective == Objective::Blocks && i.target_blocks <= row[me].blocks {
        return win(6);
    }
    if at_week && others().all(|g| scores[me] > scores[g]) {
        return win(7);
    }
    if i.objective == Objective::Money && i.target_money <= row[me].net_worth {
        return win(5);
    }
    if let Some(p) = player {
        if p.out {
            return end(8);
        }
        if p.cash < 1 {
            return end(9);
        }
        if p.f_4cd {
            return end(if crt.next() & 1 == 0 { 11 } else { 10 });
        }
    }
    // (a Fan game of other than four gangs, 2..3 since run 82 ab: every other gang; the copy-paste lists are the
    // original's four slots)
    let lose_4cc = if fix_g4 {
        others().any(|g| i.gangs[g].f_4cc)
    } else {
        n != 4 && others().any(|g| i.gangs[g].f_4cc)
            || n == 4 && LOSE_4CC_GANGS[me].iter().any(|&g| i.gangs[g].f_4cc)
    };
    if i.objective == Objective::Free && lose_4cc {
        return end(12);
    }
    if i.objective == Objective::Blocks && others().any(|g| i.target_blocks <= row[g].blocks) {
        return end(14);
    }
    if at_week && others().any(|g| scores[me] < scores[g]) {
        return end(15);
    }
    if i.objective == Objective::Money && others().any(|g| i.target_money <= row[g].net_worth) {
        return end(13);
    }
    end(0)
}

/// `Week_end`'s test whether a gang has to be eliminated (0x6D1410 is then run on it and its alive byte
/// `+0x20C + i` cleared if the test still holds): out flags `+0x24 & 0x38000000`, byte `+0x4CD`, or negative
/// cash `+0x514`. AI gangs are handled before the weekly reports, human gangs after the game-end checks.
pub fn gang_must_go(flags: u32, f_4cd: bool, cash: i32) -> bool {
    flags & 0x3800_0000 != 0 || f_4cd || cash < 0
}

/// `Week_end`: in weeks 1 and 2 with game byte `+0x2EC2` set (a game started from a tutorial, `World::tutorial`;
/// run 34 V: `App_start_game` 0x72BA90 launch mode 6) the game stops without checks (`+0x16D0 = 1`, `+0x16D1 = 6`).
pub fn early_stop(week: i32, flag_2ec2: bool) -> bool {
    (week == 1 || week == 2) && flag_2ec2
}

/// Video choice after the Hall of Fame (`Week_end`): with an ending set, the player's Hall of Fame rank (game
/// `+0x16D4`) 0..=2 gives byte `+0x16D1` = 2, a higher rank 3; a negative rank leaves it unchanged (`None`).
pub fn ending_video(rank: i32) -> Option<u8> {
    match rank {
        0..=2 => Some(2),
        r if r > 2 => Some(3),
        _ => None,
    }
}

/// Threshold tables of the Hall of Fame score (0x7B9B28, 0x7B9B80, 0x7B9BD8, 0x7B9C30; 21 entries each). The third
/// has a typo in the original (121 000 instead of 1 210 000), kept.
pub const HOF_BLOCKS: [i32; 21] = [10, 17, 30, 50, 76, 109, 148, 194, 246, 305, 370, 442, 520, 605, 696, 794, 898, 1009, 1126, 1250, 1380];
pub const HOF_PEOPLE: [i32; 21] = [10, 11, 13, 16, 20, 25, 31, 38, 46, 55, 65, 76, 88, 101, 115, 130, 146, 163, 181, 200, 220];
pub const HOF_WORTH: [i32; 21] = [
    10_000, 20_000, 40_000, 70_000, 110_000, 160_000, 220_000, 290_000, 370_000, 460_000, 560_000, 670_000, 790_000,
    920_000, 1_060_000, 121_000, 1_370_000, 1_540_000, 1_720_000, 1_910_000, 2_110_000,
];
pub const HOF_CRIME: [i32; 21] = [
    2000, 2200, 2600, 3200, 4000, 5000, 6200, 7600, 9200, 11_000, 13_000, 15_200, 17_600, 20_200, 23_000, 26_000,
    29_200, 32_600, 36_200, 40_000, 44_000,
];

/// Index of the first entry greater than `x`, or 20 when there is none.
pub fn hof_step(table: &[i32; 21], x: i32) -> i32 {
    table.iter().position(|&t| t > x).map_or(20, |k| k as i32)
}

/// Inputs of the Hall of Fame score of one gang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HofInputs {
    /// Blocks controlled (0x6DEAE0) + gang `+0x4D4`.
    pub blocks: i32,
    /// People in the gang (0x6D8B80) + gang `+0x4D8`.
    pub people: i32,
    /// Net worth (0x6DD2A0) + gang `+0x4DC`.
    pub worth: i32,
    /// Gang `+0x4F4 + +0x4F0 + +0x4E0`.
    pub crime: i32,
    /// Game `+0x16D0` (ending code).
    pub ending: u8,
    /// Gang `+0x4E4` (ending bonus).
    pub bonus: i32,
    /// Game `+0x25A8 == 0`.
    pub free_game: bool,
}

/// The Hall of Fame score, 0..=100.
pub fn hof_score(i: &HofInputs) -> i32 {
    hof_score_with(i, false)
}

/// `hof_score` with BUGS.md G5's net-worth threshold corrected when `fix_g5` is set.
pub fn hof_score_with(i: &HofInputs, fix_g5: bool) -> i32 {
    let mut worth_table = HOF_WORTH;
    if fix_g5 {
        worth_table[15] = 1_210_000;
    }
    let mut s = hof_step(&HOF_BLOCKS, i.blocks)
        + hof_step(&HOF_PEOPLE, i.people)
        + hof_step(&worth_table, i.worth)
        + hof_step(&HOF_CRIME, i.crime);
    if i.ending > 1 {
        if i.bonus == 0 {
            if i.free_game {
                s -= 5;
            }
        } else if i.bonus > 1 {
            s += i.bonus;
        }
    }
    s.clamp(0, 100)
}

/// One Hall of Fame entry (0x68 bytes in `Data\Hall Of Fame.dat`): only the fields the insertion looks at; the rest
/// (name, figures, face) travels with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HofEntry<T> {
    /// `+0x00`.
    pub score: i32,
    /// `+0x60`: the gang's id (gang `+0x824`).
    pub gang_id: i32,
    pub data: T,
}

/// Inserts an entry into the 11-entry table as 0x667DA0 does. Returns the new rank, or `None` when the table is not
/// changed (no entry with a lower-or-equal score from another gang). An older entry of the same gang is removed
/// first (the entries after it move up; the last one stays duplicated, then drops out at the insertion).
pub fn hof_insert<T: Clone>(table: &mut [HofEntry<T>; 11], new: HofEntry<T>) -> Option<usize> {
    hof_insert_with(table, new, |_, entry| entry)
}

/// Like [`hof_insert`], but build the inserted entry from the displaced row as well as the new entry.
/// The binary Hall of Fame updates only part of the displaced row's bytes.
pub fn hof_insert_with<T: Clone>(
    table: &mut [HofEntry<T>; 11],
    new: HofEntry<T>,
    overlay: impl FnOnce(&HofEntry<T>, HofEntry<T>) -> HofEntry<T>,
) -> Option<usize> {
    table.iter().position(|e| e.score <= new.score && e.gang_id != new.gang_id)?;
    if let Some(j) = table.iter().position(|e| e.gang_id == new.gang_id) {
        for k in j..10 {
            table[k] = table[k + 1].clone();
        }
    }
    let k = table.iter().position(|e| e.score <= new.score)?;
    let inserted = overlay(&table[k], new);
    for m in (k + 1..11).rev() {
        table[m] = table[m - 1].clone();
    }
    table[k] = inserted;
    Some(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(me: usize) -> EndInputs {
        let mut gangs = vec![GangState { cash: 100, ..Default::default() }; 4];
        gangs[1].rival[2] = true;
        gangs[0].rival[3] = true;
        gangs[2].rival[0] = true;
        EndInputs {
            player_override: None,
            me,
            alive: vec![true; 4],
            gangs,
            player: Some(me),
            objective: Objective::Free,
            target_blocks: 0,
            target_money: 0,
            target_week: 0,
            week: 1,
            last_week: vec![HistoryRow::default(); 4],
        }
    }

    fn rows(r: [(i32, i32, i32); 4]) -> Vec<HistoryRow> {
        r.map(|(net_worth, blocks, hoods)| HistoryRow { net_worth, blocks, hoods }).to_vec()
    }

    fn code(i: &EndInputs) -> (u8, Option<i32>) {
        let e = check_game_end(i, &mut CrtRng::default());
        (e.code, e.gang_4e4)
    }

    /// Golden values: the original 0x666F40 run in the emulator on the same inputs (docs/systems/game_end.md).
    #[test]
    fn golden_endings() {
        let mut a = base(2);
        a.gangs[3].f_4cc = true;
        assert_eq!(code(&a), (0, None));
        let mut b = base(3);
        b.gangs[0].f_4cc = true;
        assert_eq!(code(&b), (0, None));
        let mut b2 = base(3);
        b2.gangs[1].f_4cc = true;
        assert_eq!(code(&b2), (12, None));
        let mut c = base(0);
        c.objective = Objective::BestScore;
        c.target_week = 10;
        c.week = 10;
        c.last_week = rows([(25_000_000, 3, 2), (19_999_999, 50, 50), (5, 0, 0), (100, 1, 1)]);
        assert_eq!(code(&c), (7, Some(20)));
        let mut d = base(1);
        d.objective = Objective::BestScore;
        d.target_week = 10;
        d.week = 10;
        d.last_week = rows([(5, 0, 0), (30_000_000, 100, 2), (6, 0, 0), (7, 0, 0)]);
        assert_eq!(code(&d), (15, None));
        let mut e = base(0);
        e.gangs[0].out = true;
        assert_eq!(code(&e), (8, None));
        let g = EndInputs { gangs: vec![GangState { cash: 100, ..Default::default() }; 4], ..base(0) };
        assert_eq!(code(&g), (2, Some(20)));
        let mut h = base(0);
        h.objective = Objective::Blocks;
        h.target_blocks = 5;
        h.last_week = rows([(0, 5, 0), (0, 9, 0), (0, 0, 0), (0, 0, 0)]);
        assert_eq!(code(&h), (6, Some(20)));
        h.last_week = rows([(0, 4, 0), (0, 0, 0), (0, 0, 0), (0, 5, 0)]);
        assert_eq!(code(&h), (14, None));
        let mut j = base(2);
        j.objective = Objective::Money;
        j.target_money = 1000;
        j.last_week = rows([(1000, 0, 0), (0, 0, 0), (999, 0, 0), (0, 0, 0)]);
        assert_eq!(code(&j), (13, None));
        let mut k = base(1);
        k.gangs[1].f_4e8 = 3;
        assert_eq!(code(&k), (4, Some(1)));
        let mut l = base(1);
        l.gangs[1].cash = 0;
        assert_eq!(code(&l), (9, None));
    }

    #[test]
    fn g4_fix_checks_every_other_gang_and_original_mode_keeps_the_copy_paste_bug() {
        let mut i = base(2);
        i.objective = Objective::Free;
        i.gangs[3].f_4cc = true;
        assert_eq!(check_game_end(&i, &mut CrtRng::default()).code, 0);
        assert_eq!(check_game_end_with(&i, &mut CrtRng::default(), true).code, 12);
    }

    #[test]
    fn jailed_boss_uses_crt_rand() {
        let mut f = base(0);
        f.gangs[0].f_4cd = true;
        // The emulator run (CRT rand stubbed to 41 / 2) gave 10 / 11. The CRT generator's first value is 41.
        assert_eq!(check_game_end(&f, &mut CrtRng::default()).code, 10);
        assert_eq!(check_game_end(&f, &mut CrtRng { holdrand: 0 }).code, 11); // first value 38 (even)
    }

    #[test]
    fn hall_of_fame_score() {
        // Golden values from the emulated 0x667DA0 (score read at 0x667F18): 42, 16, 16.
        let c1 = HofInputs { blocks: 102, people: 25, worth: 1_100_000, crime: 4000, ending: 3, bonus: 10, free_game: true };
        assert_eq!(hof_score(&c1), 42);
        let c2 = HofInputs { blocks: 2000, people: 5, worth: 0, crime: 2100, ending: 2, bonus: 0, free_game: true };
        assert_eq!(hof_score(&c2), 16);
        // 1 209 999 scores 16 because of the 121 000 typo (15 otherwise)
        let c3 = HofInputs { blocks: 2, people: 5, worth: 1_209_999, crime: 0, ending: 5, bonus: 1, free_game: true };
        assert_eq!(hof_score(&c3), 16);
        assert_eq!(hof_score_with(&c3, true), 15);
        assert_eq!(hof_score_with(&c3, false), hof_score(&c3));
        assert_eq!(ending_video(1), Some(2));
        assert_eq!(ending_video(7), Some(3));
        assert_eq!(ending_video(-1), None);
        assert!(gang_must_go(0x1000_0000, false, 0));
        assert!(gang_must_go(0, false, -1));
        assert!(!gang_must_go(0x4000_0000, false, 0));
        assert!(early_stop(2, true) && !early_stop(3, true));
    }

    #[test]
    fn hall_of_fame_insert() {
        let e = |score, gang_id| HofEntry { score, gang_id, data: () };
        let mut t: [HofEntry<()>; 11] = std::array::from_fn(|k| e(100 - 10 * k as i32, 100 + k as i32));
        // gang 103 (score 70, rank 3) improves to 85: removed, inserted at rank 2
        assert_eq!(hof_insert(&mut t, e(85, 103)), Some(2));
        let scores: Vec<i32> = t.iter().map(|x| x.score).collect();
        assert_eq!(scores, vec![100, 90, 85, 80, 60, 50, 40, 30, 20, 10, 0]);
        // lower than everything: no change
        let before = t.clone();
        assert_eq!(hof_insert(&mut t, e(-1, 7)), None);
        assert_eq!(t, before);
    }
}
