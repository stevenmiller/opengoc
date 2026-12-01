// SPDX-License-Identifier: GPL-3.0-or-later
//! The election items and the world-state headlines of `News_build` 0x596662 (docs/systems/newspaper.md).
//!
//! - kinds 0x14 / 0x13 of the report: bankruptcy 0x59D0B0 ("BROKE!") and succession 0x59CE50 ("LOCAL WARLORD
//!   DEAD!", the heir seizes the empire). Their entries hold object pointers that the save loader does not keep
//!   (`EntryData::Empty`), so [`super::build`] cannot call them on a loaded save; the week code passes the objects.
//! - the world-state headlines 0x59BAF0 (Lucky), 0x59BE10 (influence), 0x59C1B0 (money), 0x59C6B0 (weekly
//!   income), 0x59CB10 (hoods): each only when no headline is set yet. The four milestone generators OR the
//!   newly reached milestone bits into gang `+0x4EC` (here: [`Newspaper::milestones`], see [`apply_milestones`]);
//!   the gang with the largest new bit value gets the headline, the highest new milestone is printed.
//! - the election items of kinds 15..18 (0x59AD30, 0x59AFD0, 0x59B270, 0x59B510), the election call 0x59B7B0, the
//!   F.B.I. crackdown 0x59B9C0 and the mayor-slams-the-mob front page 0x599520.
//!
//! All texts are the install's strings, read at run time ([`formats::tables::exe_news`]: one address per string, a
//! plain fallback for a missing exe), not copies kept in this source.

use super::{exe, latin1, upper, Ctx, Newspaper, Portrait};
use crate::world::{ObjData, ObjId, World};
use formats::save::report::EntryData;
use formats::tables::exe_news::News;

/// The name as the generators print it (`"%s %s"` / "%s `%s' %s", see [`Ctx::person_name`]), upper-cased by the
/// inline loop of the headline code.
fn upper_name(ctx: &Ctx, id: ObjId) -> String {
    let mut b: Vec<u8> = ctx.person_name(id).chars().map(|c| c as u8).collect();
    upper(&mut b);
    latin1(&b)
}

/// `Game_gang_by_index` 0x666AC0 for a gang that is still in the game (`+0x24 & 0x38000000 != 0x10000000`).
fn living_gang(w: &World, g: usize) -> Option<ObjId> {
    let boss = w.gangs.get(g)?.boss;
    (w.obj(boss).data.life_state() != Some(2)).then_some(boss)
}

fn gang_4ec(w: &World, boss: ObjId) -> u32 {
    match &w.obj(boss).data {
        ObjData::Gang(d) => d.f_4ec,
        _ => 0,
    }
}

/// The newest row of the weekly history (`g_last_week_report` 0x7C0038, row `+0x320` − 1 of the 0x60-byte rows
/// at `+0x20`): the i32 at `+off` of gang `g`'s 0x18-byte part (`+0` money, `+4` blocks, `+8` hoods).
/// With `+0x320` = 0 the original would read before the rows; unreachable: every starting world has a count of at
/// least 1 (save probe run 50 d2: the 10 + 10 scenarios, 4 tutorials, the shipped saves and every `re/extract/state`
/// save, the emulated new-city week 0 `r34y_nc3_*_w0` included), and `History_week` only adds rows. `None` here.
fn history(w: &World, g: usize, off: usize) -> Option<i32> {
    let r = &w.game.report;
    let n = r.v_320 as usize;
    if n == 0 || n > 8 {
        return None;
    }
    let at = (n - 1) * crate::weekly_report::history_stride(w.gang_bytes()) + g * 0x18 + off;
    r.block_20.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The common part of the four milestone generators: `levels` = (value must be greater than, bit, printed value).
/// For each living gang the bits it reaches minus those already in `+0x4EC` are recorded; returns the gang
/// with the largest (unsigned) new bit value — the first one on ties — and the printed value of its highest bit.
fn milestone(w: &World, n: &mut Newspaper, values: [Option<i32>; 4], levels: &[(i32, u32, i32)]) -> Option<(ObjId, i32)> {
    let mut best: Option<(usize, u32)> = None;
    for (g, v) in values.iter().enumerate() {
        let Some(boss) = living_gang(w, g) else { continue };
        let Some(v) = *v else { continue };
        let reached = levels.iter().filter(|l| v > l.0).fold(0, |a, l| a | l.1);
        let new = reached & !(gang_4ec(w, boss) | n.milestones[g]);
        n.milestones[g] |= new;
        if new > best.map_or(0, |b| b.1) {
            best = Some((g, new));
        }
    }
    let (g, bits) = best?;
    let shown = levels.iter().filter(|l| bits & l.1 != 0).last()?.2;
    Some((w.gangs[g].boss, shown))
}

/// 0x59BAF0: a gang whose list `+0x27C` holds the hitman Lucky (face `+0x3C` = `+0x3D` = 0 and name group
/// `(+0x28 >> 1) & 0xF` = 14). Portrait: Lucky himself (`Portrait_get` 0x40783D gets the list element kept at
/// `[esp+0x14]` by the search, disassembly 0x59BB3F / 0x59BDD7, run 50 d2); the name is the gang boss's.
pub fn lucky(ctx: &Ctx, n: &mut Newspaper) {
    let w = ctx.w;
    for g in 0..4 {
        let Some(slot) = w.gangs.get(g) else { continue };
        let boss = slot.boss;
        let found = w.obj(boss).child_list("any").iter().copied().find(|&m| {
            w.obj(m).data.actor().is_some_and(|a| a.face == 0 && a.face_part == 0 && crate::new_game::sex_and_group(w.layout, a).is_some_and(|(_, g)| g == 14))
        });
        if let Some(lucky) = found {
            if n.headline.is_some() {
                return;
            }
            n.set_headline(exe().news(News::LuckyHead).into(), Some(exe().fmt(News::LuckySub, &[&upper_name(ctx, boss)])), Some(Portrait::Person(lucky)));
            return;
        }
    }
}

/// 0x59BE10: the share of the city's blocks (history `+4` × 100 / report `+0x324`, at least 1).
pub fn influence(ctx: &Ctx, n: &mut Newspaper) {
    if n.headline.is_some() {
        return;
    }
    let w = ctx.w;
    let total = if w.game.report.v_324 == 0 { 1 } else { w.game.report.v_324 as i32 };
    let values = std::array::from_fn(|g| history(w, g, 4).map(|v| v.wrapping_mul(100) / total));
    let Some((boss, p)) = milestone(w, n, values, &[(9, 1, 10), (24, 2, 25), (49, 4, 50), (74, 8, 75)]) else { return };
    n.set_headline(exe().news(News::InfluenceHead).into(), Some(exe().fmt(News::InfluenceSub, &[&upper_name(ctx, boss), &p.to_string()])), Some(Portrait::Person(boss)));
}

/// 0x59C1B0: the gang's money (history `+0`). Portrait: the gang boss (`Game_gang_by_index` kept at `[esp+0x14]`,
/// disassembly 0x59C2DA / 0x59C67C, run 50 d2).
pub fn money(ctx: &Ctx, n: &mut Newspaper) {
    if n.headline.is_some() {
        return;
    }
    let w = ctx.w;
    let values = std::array::from_fn(|g| history(w, g, 0));
    let levels = [
        (99_999, 0x10, 100_000),
        (249_999, 0x20, 250_000),
        (499_999, 0x40, 500_000),
        (999_999, 0x80, 1_000_000),
        (2_499_999, 0x100, 2_500_000),
        (4_999_999, 0x200, 5_000_000),
        (9_999_999, 0x400, 10_000_000),
    ];
    let Some((boss, v)) = milestone(w, n, values, &levels) else { return };
    let (name, m) = (upper_name(ctx, boss), crate::building_window::text::money(v));
    let (head, sub) = if v <= 500_000 {
        (News::MoneyLowHead, exe().fmt(News::MoneyLowSub, &[&name, &m]))
    } else if v < 2_500_000 {
        (News::MoneyMidHead, exe().fmt(News::MoneyMidSub, &[&name, &m]))
    } else {
        (News::MoneyHighHead, exe().fmt(News::MoneyHighSub, &[&name, &m]))
    };
    n.set_headline(exe().news(head).into(), Some(sub), Some(Portrait::Person(boss)));
}

/// 0x59C6B0: this week's income, gang `+0x4F0` + `+0x4F4` (legal + illegal).
pub fn income(ctx: &Ctx, n: &mut Newspaper) {
    if n.headline.is_some() {
        return;
    }
    let w = ctx.w;
    let values = std::array::from_fn(|g| {
        Some(w.gangs.get(g).map_or(0, |s| match &w.obj(s.boss).data {
            ObjData::Gang(d) => d.legal_income.wrapping_add(d.illegal_income) as i32,
            _ => 0,
        }))
    });
    let levels = [
        (9_999, 0x800, 10_000),
        (24_999, 0x1000, 25_000),
        (49_999, 0x2000, 50_000),
        (99_999, 0x4000, 100_000),
        (249_999, 0x8000, 250_000),
        (499_999, 0x10000, 500_000),
        (999_999, 0x20000, 1_000_000),
    ];
    let Some((boss, v)) = milestone(w, n, values, &levels) else { return };
    let sub = exe().fmt(News::IncomeSub, &[&upper_name(ctx, boss), &crate::building_window::text::money(v)]);
    n.set_headline(exe().news(News::IncomeHead).into(), Some(sub), Some(Portrait::Person(boss)));
}

/// 0x59CB10: the gang's hoods (history `+8`).
pub fn army(ctx: &Ctx, n: &mut Newspaper) {
    if n.headline.is_some() {
        return;
    }
    let w = ctx.w;
    let values = std::array::from_fn(|g| history(w, g, 8));
    let Some((boss, k)) = milestone(w, n, values, &[(49, 0x40000, 50), (74, 0x80000, 75), (99, 0x100000, 100)]) else { return };
    n.set_headline(exe().news(News::ArmyHead).into(), Some(exe().fmt(News::ArmySub, &[&upper_name(ctx, boss), &k.to_string()])), Some(Portrait::Person(boss)));
}

/// 0x59BAF0..0x59CB10 in News_build's order.
pub fn world_state(ctx: &Ctx, n: &mut Newspaper) {
    lucky(ctx, n);
    influence(ctx, n);
    money(ctx, n);
    income(ctx, n);
    army(ctx, n);
}

/// The original writes the milestone bits into gang `+0x4EC` while it builds the paper (once per week end).
pub fn apply_milestones(w: &mut World, n: &Newspaper) {
    for g in 0..4 {
        let Some(s) = w.gangs.get(g) else { continue };
        let boss = s.boss;
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            d.f_4ec |= n.milestones[g];
        }
    }
}

/// 0x59D0B0 (report kind 0x14): a gang declared bankrupt.
pub fn bankrupt(ctx: &Ctx, n: &mut Newspaper, gang: ObjId) {
    if n.headline.is_none() {
        n.set_headline(exe().news(News::BankruptHead).into(), Some(exe().fmt(News::BankruptSub, &[&upper_name(ctx, gang)])), Some(Portrait::Person(gang)));
    }
}

/// 0x59CE50 (report kind 0x13): the portrait of `dead`, the name of `heir`.
pub fn succession(ctx: &Ctx, n: &mut Newspaper, dead: ObjId, heir: ObjId) {
    if n.headline.is_none() {
        n.set_headline(exe().news(News::SuccessionHead).into(), Some(exe().fmt(News::SuccessionSub, &[&upper_name(ctx, heir)])), Some(Portrait::Person(dead)));
    }
}

/// 0x599780, the first generator of `News_build`: the mayoral election (game `+0x2554`, docs/systems/election.md).
/// - Week (`+0x2555`) 1..5 and more than one candidate (`+0x08`, 0x4BC160): the candidates of slots 1..count
///   (0x4BC170: 1 / 2 the civilians, 3..6 the gangs) with their shares (0x4BC1C0: `+0x20 + 4 s`) sorted by share,
///   highest first (a selection sort that swaps on a strictly higher share): Political News "<first> level with
///   <second>" when their shares are equal, else "<first> <difference> points ahead of <second> in recent poll". No
///   headline.
/// - Week 6: 0x4BCC50 takes the first slot with the strictly highest share; slot 1 (0x4BCCF0 returns 1) is "The mayor
///   %s has been re-elected!" / MAYOR RE-ELECTED! / "%s ENTERS OFFICE FOR FURTHER TERM!", any other slot "The new
///   mayor, %s, was sworn in to office this week, ..." / NEW MAYOR IN OFFICE! / "%s ELECTED IN SENSATIONAL VICTORY!",
///   always with the name of the mayor (game `+0x2A4`, civilian part `+0x48`; upper-cased in the sub-headline) and his
///   portrait; the headline only when none is set yet (it is the first generator, so it always gets it).
///   0x4BCC50 first recomputes the shares (`Two_candidate_shares` / `Gang_election_shares`) from the candidates as
///   `Election_week` left them and writes them into the election ([`crate::election_week::leader_world`]; the
///   organiser's run stores them, [`crate::news::news_build`]). Emulator-checked (run 34 N).
/// - Other weeks: nothing.
pub fn election_news(ctx: &Ctx, n: &mut Newspaper) {
    let w = ctx.w;
    let race = crate::election_week::load(w);
    let count = usize::from(race.count);
    match race.week {
        1..=5 if count > 1 => {
            let mut c: Vec<(Option<ObjId>, i32)> = (1..=count).map(|s| (race.candidate(s), race.shares.get(s - 1).copied().unwrap_or(0))).collect();
            for i in 0..count {
                for j in i + 1..count {
                    if c[i].1 < c[j].1 {
                        c.swap(i, j);
                    }
                }
            }
            let name = |o: Option<ObjId>| o.map_or_else(|| "?".to_string(), |o| ctx.person_name(o));
            let (first, second) = (name(c[0].0), name(c[1].0));
            n.add(3, if c[0].1 == c[1].1 { exe().fmt(News::PollLevel, &[&first, &second]) } else { exe().fmt(News::PollAhead, &[&first, &(c[0].1 - c[1].1).to_string(), &second]) });
        }
        6 => {
            let (_, slot) = crate::election_week::leader_world(w);
            let mayor = w.lists.t20;
            let name = mayor.map_or_else(|| "?".to_string(), |m| ctx.person_name(m));
            let up = mayor.map_or_else(|| "?".to_string(), |m| upper_name(ctx, m));
            let (item, head, sub) = if slot == 1 {
                (exe().fmt(News::ReelectedItem, &[&name]), News::ReelectedHead, exe().fmt(News::ReelectedSub, &[&up]))
            } else {
                (exe().fmt(News::NewMayorItem, &[&name]), News::NewMayorHead, exe().fmt(News::NewMayorSub, &[&up]))
            };
            n.add(3, item);
            if n.headline.is_none() {
                n.set_headline(exe().news(head).into(), Some(sub), mayor.map(Portrait::Person));
            }
        }
        _ => {}
    }
}

/// The election items of report kinds 15..18 (entry byte `+8` = gang index; game `+0x1FC + 4 g`): one Political
/// News item and, if none is set yet, the headline with the candidate's portrait.
pub fn election_item(ctx: &Ctx, n: &mut Newspaper, kind: u32, gang: u8) {
    let Some(boss) = ctx.w.gangs.get(usize::from(gang)).map(|s| s.boss) else { return };
    let name = ctx.person_name(boss);
    let (item, head, sub) = match kind {
        15 => (News::RaceEntersItem, News::RaceEntersHead, News::RaceEntersSub),
        16 => (News::RaceStraightItem, News::RaceStraightHead, News::RaceStraightSub),
        17 => (News::RaceOutItem, News::RaceOutHead, News::RaceOutSub),
        18 => (News::RaceBackItem, News::RaceBackHead, News::RaceBackSub),
        _ => return,
    };
    n.add(3, exe().fmt(item, &[&name]));
    if n.headline.is_none() {
        n.set_headline(exe().news(head).into(), Some(exe().fmt(sub, &[&upper_name(ctx, boss)])), Some(Portrait::Person(boss)));
    }
}

/// Kinds 15, 16, 17, 18 of the report, each kind's entries in order.
pub fn elections(ctx: &Ctx, n: &mut Newspaper) {
    for kind in 15..=18 {
        for e in &ctx.w.game.report.entries {
            if let (true, EntryData::Byte { b }) = (e.kind == kind, &e.data) {
                election_item(ctx, n, kind, *b);
            }
        }
    }
}

/// 0x59B7B0: game `+0x2558` set (an election was called): the mayor (game `+0x2A4`) missing or dead
/// (`+0x24 & 0x38000000 = 0x10000000`) or the end of his term. No portrait.
pub fn election_called(ctx: &Ctx, n: &mut Newspaper) {
    let w = ctx.w;
    if !w.game.chunk23.g_2558() {
        return;
    }
    let dead = w.lists.t20.map_or(true, |m| w.obj(m).data.life_state() == Some(2));
    let (item, head, sub) = if dead {
        (News::CalledDeadItem, News::CalledDeadHead, News::CalledDeadSub)
    } else {
        (News::CalledTermItem, News::CalledTermHead, News::CalledTermSub)
    };
    n.add(3, exe().news(item).into());
    if n.headline.is_none() {
        n.set_headline(exe().news(head).into(), Some(exe().news(sub).into()), None);
    }
}

/// 0x59B9C0: more than 100 entries in the four lawyers' (gang `+0x48C`) bribe lists `+0xCC` (count `+0xD8`).
pub fn fbi_crackdown(ctx: &Ctx, n: &mut Newspaper) {
    let w = ctx.w;
    let mut sum = 0usize;
    for s in w.gangs.iter().take(4) {
        for &l in w.obj(s.boss).child_list("t1b") {
            if let ObjData::T1B(p) = &w.obj(l).data {
                sum += p.pairs.len();
            }
        }
    }
    if sum > 100 {
        n.add(2, exe().news(News::CrackdownItem).into());
        if n.headline.is_none() {
            n.set_headline(exe().news(News::CrackdownHead).into(), Some(exe().news(News::CrackdownSub).into()), None);
        }
    }
}

/// News_build's count before 0x599520: this week's police crime events (game `+0x29C` list `+0xF8`, age bits
/// `+0x14 & 0x60`) that are bombings (0x19) and killings (0x1A).
pub fn police_counts(w: &World) -> (u32, u32) {
    let (mut bombs, mut kills) = (0, 0);
    if let Some(police) = w.lists.t21 {
        for &ev in w.obj(police).child_list("events") {
            if let ObjData::CrimeEvent(e) = &w.obj(ev).data {
                if e.bits_14b & 3 != 0 {
                    match e.crime_type {
                        0x19 => bombs += 1,
                        0x1A => kills += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    (bombs, kills)
}

/// 0x599520 (more than 8 bombings or more than 8 killings): the gang the mayor is most hostile to
/// (`Actor_hostility` 0x5A2AB0, strictly greater than the three others), if alive, gets a Political News item;
/// the headline is set if none yet (no portrait). Fan, more than four gangs (run 82 am): over every gang's byte (a
/// game of up to four gangs compares the original's four).
pub fn mayor_slams(ctx: &Ctx, n: &mut Newspaper) {
    let w = ctx.w;
    let Some(mayor) = w.lists.t20 else { return };
    let b = w.obj(mayor).data.actor().map_or([0; crate::gang_slots::MAX_GANGS], |a| a.hostility.bytes());
    let k = if w.gang_bytes() > crate::gang_slots::ORIGINAL_GANGS { w.gang_bytes() } else { crate::gang_slots::ORIGINAL_GANGS };
    let top = (0..k).find(|&g| (0..k).all(|o| o == g || b[o] < b[g]));
    if let Some(boss) = top.and_then(|g| w.gangs.get(g)).map(|s| s.boss) {
        if w.obj(boss).data.life_state() != Some(2) {
            n.add(3, exe().fmt(News::MayorTarget, &[&ctx.person_name(boss)]));
        }
    }
    if n.headline.is_none() {
        n.set_headline(exe().news(News::MayorSlamsHead).into(), Some(exe().news(News::MayorSlamsSub).into()), None);
    }
}
