// SPDX-License-Identifier: GPL-3.0-or-later
//! The courts, the police files and the FBI. A place on the Most Wanted list is not an arrest order, and a file is
//! not a charge, so each line keeps to its own record.
use super::{counted, live, money, names, tally, Category, Entry, Level, Place};
use crate::organiser::{accountant, legal};
use formats::save::objects::person::CrimeEvent;
use sim::{court_week, crime_events::flag84, trial, world::{ObjData, ObjId, Ref, World}};

/// The longest list worth reading in one go.
const FILES: usize = 10;

pub(super) fn report(w: &World, me: usize) -> Vec<Entry> {
    let mut out = verdicts(w, me);
    out.extend([files(w, me), suspicion(w, me), sealed(w, me)].into_iter().flatten());
    out
}

fn verdicts(w: &World, me: usize) -> Vec<Entry> {
    // A closed case stays on file for another week with a zero countdown.
    let closed = court_week::court_cases(w).into_iter().map(|(case, _)| case).filter(|c| c.state == 3 && c.weeks == 1);
    closed.filter_map(|case| {
        let (level, title, line) = match case.verdict {
            trial::CONVICTED => (Level::Urgent, "Convicted", "was found guilty"),
            trial::ACQUITTED => (Level::Important, "Acquitted", "was cleared"),
            trial::NO_VERDICT => (Level::Important, "Case closed", "faces no verdict"),
            _ => return None,
        };
        let event = court_week::find_event(w, case.police, case.event)?;
        let ours = |&p: &ObjId| w.obj(p).data.hood_base().is_some_and(|h| (h.flags & flag84::GANG_MASK) as usize == me);
        let crew: Vec<_> = court_week::linked(w, event, "+0x10").into_iter().filter(ours).filter_map(|p| names::person(w, p)).collect();
        let first = crew.first()?;
        let title = if crew.len() == 1 { format!("{title} - {first}") } else { format!("{title} - {}", counted(crew.len(), "person", "people")) };
        let court = if case.police { "Police case." } else { "Federal case." };
        Some(crew.iter().fold(Entry::new(level, Category::Law, title), |e, who| e.line(format!("{who} {line}."))).line(court))
    }).collect()
}

/// The lawyer's list of proceedings, in one place.
fn files(w: &World, me: usize) -> Option<Entry> {
    let cases = court_week::court_cases(w);
    let mut list = legal::legal_list(w, me);
    // Trials first and dropped cases last. The verdicts have a line of their own.
    list.retain(|n| n.case.is_none_or(|k| cases[k].0.state != 3));
    list.sort_by_key(|n| match n.status { 3 => 0, 2 => 2, _ => 1 });
    let open = list.iter().filter(|n| n.status != 2).count();
    let (level, title) = match open {
        0 => (Level::Routine, "Cases dropped".into()),
        n => (Level::Important, format!("Law - {}", counted(n, "open file", "open files"))),
    };
    let entry = Entry::new(level, Category::Law, title).at(list.iter().filter_map(|n| legal::node_marks(w, me, n).first().copied()));
    let mut lines = tally(list.iter().map(|n| {
        let text = match n.case {
            Some(k) => {
                let who: Vec<_> = court_week::linked(w, n.event, "+0x10").into_iter().filter_map(|p| names::person(w, p)).collect();
                let stage = legal::case_status(cases[k].0.state, cases[k].0.verdict);
                format!("{} on trial for {}. {stage}", who.join(", "), legal::crime_name(w, me, n.event))
            }
            None => legal::card_text(w, me, n).0,
        };
        text.trim_end_matches('.').into()
    }));
    if lines.len() > FILES {
        lines.truncate(FILES);
        lines.push("The rest are on the lawyer's page".into());
    }
    (!list.is_empty()).then(|| lines.iter().fold(entry, |e, line| e.line(format!("{line}."))))
}

/// `History_week` keeps up to eight weeks. Only trust the column before last when the last one is this week's.
fn last_suspicion(w: &World, me: usize, current: i16) -> Option<i16> {
    let r = &w.game.report;
    if !(2..=8).contains(&r.v_320) || sim::week::saved_history_row(w, me)?.suspicion != i32::from(current) {
        return None;
    }
    let offset = (r.v_320 as usize - 2) * sim::weekly_report::history_stride(w.gang_bytes()) + me * 0x18 + 0x14;
    i16::try_from(i32::from_le_bytes(r.block_20.get(offset..offset + 4)?.try_into().ok()?)).ok()
}

fn suspicion(w: &World, me: usize) -> Option<Entry> {
    let base = &sim::week::gang_data(w, me).base;
    let now = base.suspicion as i16;
    let last = last_suspicion(w, me, now);
    let rise = sim::gang_ai_officials::fbi_suspicion(w, me).unwrap_or(0);
    let rank = sim::week_people::most_wanted(w).iter().position(|&p| p == w.gangs[me].boss);
    let wanted = base.flags & flag84::WANTED != 0;
    if now == 0 && last.unwrap_or(0) == 0 && rank.is_none() && !wanted { return None; }
    let high = now > sim::police::PROSECUTION_THRESHOLD;
    let level = match () {
        _ if wanted || high => Level::Urgent,
        _ if rank.is_some() || now > last.unwrap_or(0) => Level::Important,
        _ => Level::Routine,
    };
    let change = last.filter(|&v| v != now).map_or_else(|| now.to_string(), |v| format!("{v} to {now}"));
    let mut entry = Entry::new(level, Category::Law, if wanted { "Wanted for arrest".into() } else { format!("FBI suspicion {change}") });
    if wanted { entry = entry.line("There is an order out for your arrest."); }
    if high { entry = entry.line("Suspicion is high enough for the FBI to bring a case."); }
    entry = entry.line(format!("Suspicion\t{change}"));
    if rise > 0 {
        entry = entry.line(format!("Added by this week's books\t{rise}"));
        let risky = accountant::risky_money(w, me);
        if risky > 0 { entry = entry.line(format!("Illegal money the shops cannot explain\t{}", money(risky))); }
    }
    if let Some(n) = rank { entry = entry.line(format!("Place on the Most Wanted list\t{}", n + 1)); }
    Some(entry)
}

/// For the cheat. What the police and the FBI hold against us, and any raid they have ordered.
fn sealed(w: &World, me: usize) -> Option<Entry> {
    let mut entry = Entry::new(Level::Important, Category::Law, "Sealed files").secret();
    let slot = w.lists.t22.and_then(|f| {
        let ObjData::T22(fbi) = &w.obj(f).data else { return None };
        fbi.f_170.get(8 * me..8 * me + 8)
    });
    // The slot can hold a crime that carries no sentence. Then there is no case.
    if let Some(&[kind, _, _, _, a, b, c, d]) = slot.filter(|s| s[0] != 0) {
        if w.tables.crimes.get(usize::from(kind)).is_some_and(|c| c.sentence != 0) {
            let case = match kind { 0x12 => "An extortion case", 0x25 => "A tax case", _ => "A federal case" };
            entry.level = Level::Urgent;
            entry = entry.line(format!("{case} is with the FBI\tEvidence {}", i32::from_le_bytes([a, b, c, d])));
        }
    }
    for owner in [w.lists.t21, w.lists.t22].into_iter().flatten() {
        for &id in w.obj(owner).child_list("events") {
            let ObjData::CrimeEvent(e) = &w.obj(id).data else { continue };
            if w.is_removed(id) || matches!(e.bits_14a & 31, 3 | 5..=7) || !sim::gang_ai_handlers2::event_has_gang(w, id, me) { continue; }
            let crime = legal::crime_name(w, me, id);
            entry = entry.line(format!("File {} for {}\tEvidence {}", e.event_id, crime.trim_end_matches('.'), e.evidence as i32));
            let seen: Vec<_> = court_week::linked(w, id, "+0x1C").into_iter().filter_map(|p| names::person(w, p)).collect();
            if !seen.is_empty() { entry = entry.line(format!("Witnesses - {}.", seen.join(", "))); }
            if let Some((agent, place)) = (e.owner != 0).then(|| ordered_raid(w, id, e)).flatten() {
                entry.level = Level::Urgent;
                entry = entry.line(format!("{agent} has orders to raid the {}.", sim::news::tile_name(w, place.0, place.1))).at([place]);
            }
        }
    }
    (!entry.detail.is_empty()).then_some(entry)
}

/// A solved file is not yet a raid. The agent must hold this file and a raid order for its address.
fn ordered_raid(w: &World, event: ObjId, e: &CrimeEvent) -> Option<(String, Place)> {
    use sim::patrol::orders::order::RAID;
    let place = (i32::from(e.pos.x), i32::from(e.pos.y));
    w.obj(w.lists.t22?).child_list("type14").iter().find_map(|&p| {
        let o = w.obj(p);
        let ObjData::T14(l) = &o.data else { return None };
        let holds = o.link("+0xBC").and_then(Ref::obj) == Some(event);
        let sent = l.base.routes.iter().chain(l.base.base.base.route.iter()).any(|r| {
            r.head.f_10 == RAID && sim::tick::people::order_flags(&r.head) & 1 == 0
                && (i32::from(r.head.pos_14.x), i32::from(r.head.pos_14.y)) == place
        });
        (holds && sent && live::on_map(w, place)).then(|| (names::person(w, p).unwrap_or_else(|| "An agent".into()), place))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_name_our_defendants_and_never_promise_release() {
        use formats::save::misc::Chunk16Entry;
        let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a scenario"); return };
        let scene = formats::save::parse(&g.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(scene, formats::tables::Tables::load(&g).unwrap());
        let (fbi, player) = (w.lists.t22.unwrap(), w.gangs[0].boss);
        let ev = sim::police_week::raid_event(&mut w, fbi, player, 0x12, 0);
        let event = w.obj(ev).data.game_id().unwrap();
        let mut ruling = |verdict, weeks, me| {
            w.game.chunk16 = vec![Chunk16Entry { b: [3, weeks, 0, verdict], v4: event, b8: 0 }];
            verdicts(&w, me)
        };
        assert!(ruling(trial::ACQUITTED, 1, 1).is_empty());
        let row = ruling(trial::ACQUITTED, 1, 0).remove(0);
        assert!(row.title.starts_with("Acquitted") && row.detail.contains("Federal") && !row.detail.contains("release"));
        assert_eq!(ruling(trial::CONVICTED, 1, 0)[0].level, Level::Urgent);
        assert!(ruling(trial::NO_VERDICT, 1, 0)[0].detail.contains("no verdict"));
        assert!(ruling(trial::CONVICTED, 0, 0).is_empty());
    }

    #[test]
    fn a_ranking_is_not_a_warrant_and_a_pending_case_stays_sealed() {
        let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a scenario"); return };
        let scene = formats::save::parse(&g.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(scene, formats::tables::Tables::load(&g).unwrap());
        let mut check = |score: i16, wanted: bool| {
            let base = &mut sim::week::gang_data_mut(&mut w, 0).base;
            base.suspicion = score as _;
            base.flags = base.flags & !flag84::WANTED | if wanted { flag84::WANTED } else { 0 };
            sim::week_people::most_wanted_week(&mut w);
            suspicion(&w, 0).unwrap()
        };
        let limit = sim::police::PROSECUTION_THRESHOLD;
        let ranked = check(limit, false);
        assert_eq!(ranked.level, Level::Important);
        assert!(ranked.detail.contains("Wanted list") && !ranked.detail.contains("arrest"));
        assert!(check(limit + 1, false).detail.contains("bring a case"));
        let row = check(limit, true);
        assert!(row.level == Level::Urgent && row.title.contains("arrest"));
        let fbi = w.lists.t22.unwrap();
        let ObjData::T22(f) = &mut w.obj_mut(fbi).data else { unreachable!() };
        f.f_170[0] = 0x12;
        let row = sealed(&w, 0).unwrap();
        assert!(row.hidden && row.detail.contains("An extortion case"));
        assert!(!suspicion(&w, 0).unwrap().detail.contains("pending"));
    }
}
