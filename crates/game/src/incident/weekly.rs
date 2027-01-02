// SPDX-License-Identifier: GPL-3.0-or-later
//! One entry per subject when a week closes, read from the same records as the organiser's pages. This runs before
//! the streets button clears them.
mod law;
mod receipts;
pub(super) use receipts::receipts;

use super::{counted, intel, live, Category, Entry, Level, Place};
use crate::{names, organiser::reports, setup::money};
use formats::save::{city::TileBody, report::EntryData};
use sim::{business_sheet::{self, Relation, Status}, crime_events::flag84, hoods, world::{ObjId, Ref, World}};
use std::collections::{BTreeMap, HashSet};

pub(super) fn report(w: &World, me: usize) -> Vec<Entry> {
    if me >= w.gang_count() || !sim::week::gang_alive(w, me) { return vec![]; }
    let mut out = law::report(w, me);
    out.extend(stances(w, me));
    out.extend([departures(w, me), payday(w, me), raises(w, me)].into_iter().flatten());
    out.extend(jobs(w, me));
    out.extend([businesses(w, me), books(w, me), restless(w, me)].into_iter().flatten());
    out
}

/// For a game saved without a book. The figures of the last week stay on file until the streets button is pressed.
pub(super) fn recover(w: &World, me: usize) -> Vec<Entry> {
    if w.week() == 0 || w.game.city.g_16dc != w.game.city.g_944 { return vec![]; }
    let mut out = report(w, me);
    for entry in out.iter_mut().filter(|e| e.category == Category::Money) {
        let note = "This save has the gang totals but no record of individual shop payments.";
        entry.add(note, note);
    }
    if !out.is_empty() { out.extend(losses(w, me)); }
    out
}

fn stances(w: &World, me: usize) -> impl Iterator<Item = Entry> + '_ {
    (0..w.gang_count()).filter(move |&slot| slot != me && sim::week::gang_alive(w, slot)).filter_map(move |slot| {
        let g = sim::week::gang_data(w, slot);
        let (old, new) = (g.last_stance[me], g.stance[me]);
        let level = if new == intel::WAR { Level::Urgent } else { Level::Important };
        let mut entry = Entry::new(level, Category::Intel, format!("{} - {}", intel::rival_name(w, slot), intel::stance(new)))
            .line(format!("Their stance towards us changed from {} to {}.", intel::stance(old), intel::stance(new)));
        entry.rival = w.obj(w.gangs[slot].boss).data.game_id();
        (old != new).then_some(entry)
    })
}

/// The same words again and again become one line with a count.
fn tally(lines: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for line in lines {
        match out.iter_mut().find(|o| o.0 == line) { Some(o) => o.1 += 1, None => out.push((line, 1)) }
    }
    out.into_iter().map(|(line, n)| if n == 1 { line } else { format!("{line} ({n})") }).collect()
}

/// A title for a list of people.
fn people(names: &[String], one: &str, many: &str) -> String {
    if let [name] = names { format!("{one} - {name}") } else { format!("{} {many}", names.len()) }
}

/// The same list as Deaths and Desertion. It also names new hands in some versions, so ask for a living person who
/// was ours and now has no gang.
fn departures(w: &World, me: usize) -> Option<Entry> {
    let mut seen = HashSet::new();
    let gone: Vec<_> = reports::deaths(w, me as u8).into_iter().map(|(_, id)| id).filter(|&id| {
        let o = w.obj(id);
        o.data.life_state() == Some(0) && !w.is_removed(id) && o.link("+0x74").and_then(Ref::obj).is_none()
            && o.link("+0x78").and_then(Ref::obj) == Some(w.gangs[me].boss) && seen.insert(id)
    }).filter_map(|id| names::person(w, id)).collect();
    let entry = Entry::new(Level::Important, Category::Crew, people(&gone, "Left us", "people left us"));
    (!gone.is_empty()).then(|| gone.iter().fold(entry, |e, who| e.line(format!("{who} has left our outfit."))))
}

fn payday(w: &World, me: usize) -> Option<Entry> {
    let title = match sim::week::gang_data(w, me).wage_mode.0 {
        Some(0) => "Payroll went unpaid",
        Some(1) => "Only half the wages paid",
        _ => return None,
    };
    Some(Entry::new(Level::Urgent, Category::Crew, title).line("There was too little cash on payday. Expect trouble with loyalty."))
}

/// Everybody on the payroll who is alive and still ours.
fn crew(w: &World, me: usize) -> Vec<(ObjId, String, hoods::WageState)> {
    let boss = w.gangs[me].boss;
    sim::tick::captive::gang_people(w, boss).into_iter().filter(|&p| {
        let o = w.obj(p);
        !w.is_removed(p) && o.data.life_state() == Some(0) && o.link("+0x74").and_then(Ref::obj) == Some(boss)
    }).filter_map(|p| Some((p, names::person(w, p)?, hoods::wage_state(w, p)?))).collect()
}

/// A gap this small does not cost us any loyalty.
const PATIENCE: i32 = 20;

fn raises(w: &World, me: usize) -> Option<Entry> {
    let mut want: Vec<_> = crew(w, me).into_iter().filter_map(|(_, name, wage)| {
        let (paid, asks) = (i32::from(wage.paid), i32::from(wage.demanded));
        (asks - paid > PATIENCE).then_some((asks - paid, name, paid, asks))
    }).collect();
    want.sort_by_key(|p| std::cmp::Reverse(p.0));
    let who: Vec<_> = want.iter().map(|p| p.1.clone()).collect();
    let entry = Entry::new(Level::Important, Category::Crew, people(&who, "Wants a raise", "people want a raise"));
    (!want.is_empty()).then(|| want.iter().fold(entry, |e, (_, name, paid, asks)| {
        e.line(format!("{name}\t{} a week, wants {}", money(*paid), money(*asks)))
    }))
}

/// For the cheat. Who is about to walk out at the present rates.
fn restless(w: &World, me: usize) -> Option<Entry> {
    let mut risk: Vec<_> = crew(w, me).into_iter().filter_map(|(id, name, wage)| {
        let flags = w.obj(id).data.hood_base()?.flags;
        let demanded = i32::from(wage.demanded);
        let next = if demanded - i32::from(wage.paid) > PATIENCE { hoods::wage_week(wage, demanded).state.loyalty } else { wage.loyalty };
        hoods::leaves_gang(next, flags & flag84::ARRESTED != 0, flags & 0x10_0000 != 0).then_some((wage.loyalty, next, name))
    }).collect();
    risk.sort();
    let title = format!("May walk out - {}", counted(risk.len(), "person", "people"));
    let entry = Entry::new(Level::Important, Category::Crew, title).secret();
    (!risk.is_empty()).then(|| risk.iter().fold(entry, |e, (now, next, name)| e.line(format!("{name}\tLoyalty {now}, next week {next}"))))
}

/// The week's money, and how much can be spent before the next payday. The takings come in before the wages go out,
/// so cash in hand alone says little. Whether to buy, build or bribe again is the player's choice, so last week's
/// spending is only a yardstick.
fn books(w: &World, me: usize) -> Option<Entry> {
    let g = sim::week::gang_data(w, me);
    let v = |n: u32| i64::from(n as i32);
    let chosen = v(g.f_500) + v(g.f_504) + v(g.f_508);
    let spent = [("Wages", v(g.wages)), ("Bribes", v(g.f_500)), ("Purchases", v(g.f_508)), ("Other costs", v(g.f_504)), ("Tax", v(g.tax_paid))];
    let earned = [("Legal earnings", v(g.legal_income)), ("Illegal earnings", v(g.illegal_income)), ("Other earnings", v(g.other_income))];
    // An empty sheet means that the books have been cleared for the new week.
    if spent.iter().chain(&earned).all(|r| r.1 == 0) { return None; }
    let takings = earned.iter().map(|r| r.1).sum::<i64>();
    let profit = takings - spent.iter().map(|r| r.1).sum::<i64>();
    let (cash, payroll) = (v(g.cash), i64::from(hoods::wage_bill(w, w.gangs[me].boss)));
    let sum = |n: i64| money(n.clamp(i32::MIN.into(), i32::MAX.into()) as i32);
    let spare = cash + takings - payroll;
    let (level, title) = match () {
        _ if spare < 0 => (Level::Important, format!("Next payroll {} short", sum(-spare))),
        _ if spare < chosen => (Level::Important, format!("Only {} to spend before payday", sum(spare))),
        _ if profit < 0 => (Level::Routine, format!("Books - lost {}", sum(-profit))),
        _ => (Level::Routine, format!("Books - made {}", sum(profit))),
    };
    let rows = earned.into_iter().chain(spent.map(|(name, n)| (name, -n))).filter(|r| r.1 != 0);
    let mut entry = Entry::new(level, Category::Money, title);
    if spare < 0 {
        entry = entry.line("Cash in hand and takings like this week's will not cover the wages.");
    } else if spare < chosen {
        entry = entry.line(format!("Cash in hand and takings like this week's leave {} after the wages. We spent {} this week.", sum(spare), sum(chosen)));
    }
    let entry = rows.fold(entry, |e, (name, n)| e.line(format!("{name}\t{}", sum(n))));
    Some([("Profit", profit), ("Cash in hand", cash), ("Next payroll", payroll)].into_iter()
        .fold(entry, |e, (name, n)| e.line(format!("{name}\t{}", sum(n)))))
}

/// Our own businesses that cannot trade or lose money.
fn businesses(w: &World, me: usize) -> Option<Entry> {
    if w.game.city.blocks_w == 0 { return None; }
    let rows = business_sheet::rows(w, me).into_iter()
        .filter(|r| r.relation != Relation::Protected && matches!(r.kind, 2 | 3 | 9) && !r.hq());
    let trouble: Vec<_> = rows.filter_map(|r| {
        let dry = r.kind == 2 && r.sub == 12 && {
            let (b, k) = sim::building_window::tile_index(w, r.x, r.y)?;
            matches!(&w.game.city.blocks[b].tiles[k].body, TileBody::Kind2 { k2, .. } if k2.w_62[3] == 0)
        };
        // A still only feeds the bars, so it never shows a profit of its own.
        let earns = r.kind != 2 || !matches!(r.sub, 2 | 8);
        let what = match r.status {
            Status::Building(_, false) => "repairs on hold".into(),
            Status::Closed => "closed".into(),
            Status::ShutDown => "shut down".into(),
            Status::Bankrupt(n) => format!("bankrupt, {}", counted(n.into(), "week", "weeks")),
            Status::Trading if r.manager.is_none() => "no manager".into(),
            Status::Trading if dry => "no liquor".into(),
            Status::Trading if earns && r.profit() < 0 => format!("lost {}", money(r.profit().saturating_neg())),
            _ => return None,
        };
        let pos = (i32::from(r.x), i32::from(r.y));
        Some((pos, format!("{}\t{what}", sim::news::tile_name(w, pos.0, pos.1))))
    }).collect();
    let title = if let [(_, line)] = &trouble[..] { line.replace('\t', " - ") } else { format!("{} businesses in trouble", trouble.len()) };
    let entry = Entry::new(Level::Important, Category::Business, title);
    (!trouble.is_empty()).then(|| trouble.into_iter().fold(entry, |e, (pos, line)| e.line(line).at([pos])))
}

/// Last Week's Orders. The shops that refused us, then whatever else was not done.
fn jobs(w: &World, me: usize) -> Vec<Entry> {
    /// The gravest first. A shop is only listed once.
    const REFUSALS: [&str; 4] = ["Would not pay", "Behind with the payments", "Stood up to us", "Refused our terms"];
    let mut refused: BTreeMap<Place, usize> = BTreeMap::new();
    let mut refuse = |pos, reason: usize| {
        let gravest = refused.entry(pos).or_insert(reason);
        *gravest = reason.min(*gravest);
    };
    let mut undone = Vec::new();
    for e in w.game.report.entries.iter().filter(|e| e.kind == 0) {
        let EntryData::WithList { object, v4, items, .. } = &e.data else { continue };
        let reason = match object.b_c { 7 => Some(0), 0x13 => Some(2), 0x12 => Some(3), _ => None };
        let mut told = false;
        if let Some(reason) = reason {
            for i in items {
                // The list also holds the shops that nobody got round to. Those carry a mark on the keeper.
                let keeper = w.lookup(u32::from_le_bytes([i[0], i[1], i[2], i[3]]));
                let pos = (i32::from(i16::from_le_bytes([i[4], i[6]])), i32::from(i16::from_le_bytes([i[5], i[7]])));
                if keeper.is_none_or(|p| reports::bit_28_7(w, p)) || !live::on_map(w, pos) { continue; }
                refuse(pos, reason);
                told = true;
            }
        }
        let why = match v4 {
            1 => continue,
            2 => "not done in time",
            4 => "lost people",
            7 => "in custody",
            8 => "called off",
            _ if told => continue,
            5 | 0xB => "refused",
            _ => "failed",
        };
        let leader = w.lookup(e.v0).and_then(|p| names::person(w, p)).unwrap_or_else(|| "The crew".into());
        let job = reports::class_name(reports::card_class(object.b_c));
        let pos = Some((i32::from(object.rec_10.a as i16), i32::from(object.rec_10.b as i16))).filter(|&p| live::on_map(w, p));
        // A round of shops or a search for recruits has no single address.
        let site = pos.filter(|_| reason.is_none() && object.b_c != 0xF).and_then(|p| live::building(w, p));
        let job = site.map_or_else(|| job.to_string(), |site| format!("{job} ({site})"));
        undone.push((format!("{job} - {leader}\t{why}"), pos));
    }
    let owed = if w.game.city.blocks_w == 0 { vec![] } else { business_sheet::rows(w, me) };
    for r in owed.iter().filter(|r| r.relation == Relation::Protected && r.owed > 0) {
        refuse((r.x.into(), r.y.into()), 1);
    }
    let mut refused: Vec<_> = refused.into_iter().map(|(pos, reason)| (reason, sim::news::tile_name(w, pos.0, pos.1), pos)).collect();
    refused.sort();
    let title = match &refused[..] {
        [(reason, name, _)] => format!("{name} - {}", REFUSALS[*reason].to_lowercase()),
        _ => format!("{} shops refused us", refused.len()),
    };
    let mut shops = Entry::new(Level::Important, Category::Business, title).at(refused.iter().map(|r| r.2));
    for part in refused.chunk_by(|a, b| a.0 == b.0) {
        shops = shops.line(format!("{} - {}.", REFUSALS[part[0].0], tally(part.iter().map(|r| r.1.clone())).join(", ")));
    }
    let title = if let [(line, _)] = &undone[..] { line.replace('\t', ", ") } else { format!("{} jobs not done", undone.len()) };
    let mut rest = Entry::new(Level::Important, Category::Crew, title).at(undone.iter().filter_map(|u| u.1));
    for line in tally(undone.iter().map(|u| u.0.clone())) { rest = rest.line(line); }
    [(shops, refused.is_empty()), (rest, undone.is_empty())].into_iter().filter(|e| !e.1).map(|e| e.0).collect()
}

/// Last week's dead and arrested, for a game without a book. State 3 can also be a replacement after a promotion, so
/// ask for the obituary as well.
fn losses(w: &World, me: usize) -> Option<Entry> {
    let mut entry = Entry::new(Level::Urgent, Category::Crew, "");
    let mut seen = HashSet::new();
    let (mut dead, mut arrested) = (0, 0);
    for (k, id) in reports::deaths(w, me as u8) {
        let row = &w.game.report.entries[k];
        let obituary = || w.game.report.entries.iter().any(|r| row.v0 != 0 && r.kind == 6 && r.v0 == row.v0);
        let died = match w.obj(id).data.life_state() { Some(2) => true, Some(3) => obituary(), _ => false };
        let EntryData::Plain { d, e } = &row.data else { continue };
        let Some(who) = names::person(w, id).filter(|_| died && seen.insert(id)) else { continue };
        entry = entry.line(format!("{who}\tdied")).at(Some((i32::from(*d), i32::from(*e))).filter(|&p| live::on_map(w, p)));
        dead += 1;
    }
    // A kind-9 entry reports the arrest, even if the weekly custody check released the person.
    for row in &w.game.report.entries {
        let EntryData::Kind9 { v } = &row.data else { continue };
        let Some(p) = w.lookup_live(*v).filter(|&p| w.obj(p).data.hood_base().is_some_and(|h| (h.flags & flag84::GANG_MASK) as usize == me)) else { continue };
        let Some(who) = names::person(w, p).filter(|_| seen.insert(p)) else { continue };
        entry = entry.line(format!("{who}\tarrested"));
        arrested += 1;
    }
    let mut counts = Vec::new();
    if dead > 0 { counts.push(format!("{dead} dead")); }
    if arrested > 0 { counts.push(counted(arrested, "arrest", "arrests")); }
    entry.title = format!("Last week - {}", counts.join(", "));
    (dead + arrested > 0).then_some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::save::report::{Entry as Item, Rec6, ReportObject};

    fn world() -> Option<World> {
        let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a scenario"); return None };
        let scene = formats::save::parse(&g.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        Some(World::from_save(scene, formats::tables::Tables::load(&g).unwrap()))
    }

    #[test]
    fn repeated_words_become_a_count() {
        let words = |s: &str| tally(s.split(' ').map(String::from)).join(", ");
        assert_eq!(words("Cafe Bar Cafe Cafe"), "Cafe (3), Bar");
        assert_eq!(tally([]), [""; 0]);
    }

    #[test]
    fn the_books_say_what_is_left_to_spend_before_payday() {
        let Some(mut w) = world() else { return };
        let bill = hoods::wage_bill(&w, w.gangs[0].boss);
        assert!(bill > 0);
        let mut check = |cash: i32, takings: i32, wages: i32, bought: i32| {
            let g = sim::week::gang_data_mut(&mut w, 0);
            for v in [&mut g.legal_income, &mut g.other_income, &mut g.f_500, &mut g.f_504, &mut g.tax_paid] { *v = 0; }
            (g.cash, g.illegal_income, g.wages, g.f_508) = (cash as u32, takings as u32, wages as u32, bought as u32);
            books(&w, 0)
        };
        assert!(check(bill, 0, 0, 0).is_none(), "the books are clear for a new week");
        // Nothing in hand, but the takings will do.
        let row = check(0, bill, bill, 0).unwrap();
        assert!(row.level == Level::Routine && row.title.starts_with("Books - "));
        // Last week's wages say nothing about the next ones.
        assert_eq!(check(0, bill, 1, 0).unwrap().level, Level::Routine);
        let row = check(5, bill - 25, bill, 900).unwrap();
        assert_eq!((row.level, row.title), (Level::Important, format!("Next payroll {} short", money(20))));
        assert!(row.detail.contains("will not cover") && row.detail.contains(&format!("Wages\t{}", money(-bill))));
        // What was bought last week need not be bought again, but there is not enough to do so.
        let row = check(58, bill, bill, 900).unwrap();
        assert_eq!((row.level, row.title), (Level::Important, format!("Only {} to spend before payday", money(58))));
        assert!(row.detail.contains(&format!("leave {} after the wages. We spent {}", money(58), money(900))));
        assert_eq!(check(900, bill, bill, 900).unwrap().level, Level::Routine);
    }

    #[test]
    fn a_shop_is_listed_once_and_an_order_nobody_got_to_is_not_a_refusal() {
        let Some(mut w) = world() else { return };
        w.game.report.entries.clear();
        assert!(jobs(&w, 0).is_empty());
        let keepers: Vec<_> = w.objects.iter().filter_map(|o| o.data.actor().map(|a| a.game_id).filter(|&id| id != 0))
            .filter_map(|id| Some((id, reports::bit_28_7(&w, w.lookup(id)?)))).collect();
        let (free, busy) = (keepers.iter().find(|p| !p.1).unwrap().0, keepers.iter().find(|p| p.1).map(|p| p.0));
        let shop = |id: u32, x: i16| {
            let ([a, b, c, d], [lo, hi]) = (id.to_le_bytes(), x.to_le_bytes());
            [a, b, c, d, lo, 1, hi, 0]
        };
        let mut order = |b_c: u8, v4: u32, items: Vec<[u8; 8]>| {
            let bitmap = || formats::save::names_used::PairBitmap { firsts: 0, lasts: 0, bytes: vec![] };
            let spot = Rec6 { a: 2, b: 2, c: 0, d: 0 };
            let object = ReportObject {
                flags: [0; 2], w_0: 0, w_2: 0, global_79d59c: 0, w_4: 0, b_c, b_d: 0, v_1c: 0, b_20: 0, b_45: 0, b_44: 0, b_e: 0,
                bitmaps: [bitmap(), bitmap()], rec_10: spot, rec_46: spot,
            };
            w.game.report.entries.push(Item { kind: 0, v0: 0, data: EntryData::WithList { object, v4, items, d: 0, e: 0 } });
            jobs(&w, 0)
        };
        let rows = order(0x12, 5, vec![shop(free, 3), shop(free, 9999), shop(0, 4)]);
        assert!(matches!(&rows[..], [e] if e.title.ends_with(" - refused our terms") && e.places == [(3, 1)]));
        // The gravest refusal counts. An order that went well adds nothing of its own.
        let rows = order(7, 1, vec![shop(free, 3), shop(free, 4)]);
        assert!(matches!(&rows[..], [e] if e.title == "2 shops refused us" && e.places.len() == 2));
        assert!(rows[0].detail.starts_with("Would not pay - ") && !rows[0].detail.contains("terms"));
        if let Some(busy) = busy { assert_eq!(order(7, 1, vec![shop(busy, 6)]), rows); }
        let rows = order(0x15, 0, vec![]);
        assert!(rows[1].title.contains("failed") && rows[1].places == [(2, 2)]);
        order(0x15, 0, vec![]);
        let rows = order(0x15, 7, vec![]);
        assert_eq!(rows[1].title, "3 jobs not done");
        assert!(rows[1].detail.contains("failed (2)") && rows[1].detail.contains("in custody"));
    }

    #[test]
    fn a_change_of_heart_is_told_once_and_a_standing_matter_goes_down_to_the_record() {
        let Some(mut w) = world() else { return };
        w.game.report.entries.clear();
        let rival = sim::week::gang_data_mut(&mut w, 1);
        (rival.last_stance[0], rival.stance[0]) = (1, intel::WAR);
        let rows: Vec<_> = stances(&w, 0).filter(|e| e.rival == w.obj(w.gangs[1].boss).data.game_id()).collect();
        assert!(matches!(&rows[..], [e] if e.level == Level::Urgent && e.title.ends_with("War") && !e.hidden));
        sim::week::gang_data_mut(&mut w, 0).wage_mode.0 = Some(1);
        sim::week::gang_data_mut(&mut w, 0).base.suspicion = 30;
        let mut book = super::super::Journal::default();
        for week in 1..=2 { book.close_week(&w, 0, week); }
        let level = |week: u32, title: &str| book.entries.iter().find(|e| e.week == week && e.title.starts_with(title)).unwrap().level;
        assert_eq!([level(1, "Only half"), level(2, "Only half")], [Level::Urgent; 2]);
        assert_eq!([level(1, "FBI susp"), level(2, "FBI susp")], [Level::Important, Level::Routine]);
    }

    #[test]
    fn a_game_without_a_book_gets_its_last_week_back_but_not_after_the_streets_open() {
        let Some(mut w) = world() else { return };
        sim::week::gang_data_mut(&mut w, 0).wage_mode.0 = Some(0);
        w.game.city.g_944 = w.game.city.g_16dc;
        assert!(recover(&w, 0).is_empty(), "nothing has happened in a new city");
        w.game.city.g_2594 = 3;
        assert!(recover(&w, 0).iter().any(|e| e.title.contains("unpaid")));
        w.game.city.g_16dc += 1;
        assert!(recover(&w, 0).is_empty());
    }

    #[test]
    fn recovered_arrest_is_not_a_claim_of_current_custody() {
        let Some(mut w) = world() else { return };
        names::init(&formats::test_game_dir().unwrap());
        w.game.city.g_944 = w.game.city.g_16dc;
        w.game.city.g_2594 = 1;
        sim::week::gang_data_mut(&mut w, 0).wage_mode.0 = Some(0);
        sim::last_week_report::clear_entries(&mut w);
        let manager = w.gang(0).child_list("t1c")[0];
        let rival = w.gangs[1].boss;
        *sim::court_week::hood_flags_mut(&mut w.obj_mut(manager).data).unwrap() &= !flag84::ARRESTED;
        for p in [manager, rival] {
            let v = w.obj(p).game_id.unwrap();
            w.game.report.entries.push(Item { kind: 9, v0: 0, data: EntryData::Kind9 { v } });
        }
        let entries = recover(&w, 0);
        let row = entries.iter().find(|e| e.title.starts_with("Last week - ")).unwrap();
        assert_eq!(row.title, "Last week - 1 arrest");
        assert_eq!(row.detail, format!("{}\tarrested", names::person(&w, manager).unwrap()));
    }
}
