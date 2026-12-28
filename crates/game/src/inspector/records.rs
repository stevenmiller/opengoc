// SPDX-License-Identifier: GPL-3.0-or-later
//! Report serials, not the "ended" bit, identify the results the game kept.
use crate::{names, organiser::reports, rival_view};
use formats::save::report::EntryData;
use sim::world::{ObjData, ObjId, World};
use std::collections::{BTreeMap, HashSet};

pub(super) fn name(w: &World, id: ObjId) -> String {
    names::person(w, id).unwrap_or_else(|| format!("Person {}", w.obj(id).data.game_id().unwrap_or(id.0)))
}

fn kind(k: u8) -> String {
    let class = reports::card_class(k);
    if class == 0 { format!("Order type {k}") } else { reports::class_name(class).into() }
}

pub(super) fn orders(w: &World, running: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut reported = HashSet::new();
    let mut entries = vec![Vec::new(); w.gang_count() + 1];
    // 0x437DC0 stores both human and computer results. Keep unidentified people separate.
    for (k, e) in w.game.report.entries.iter().enumerate() {
        if !matches!(e.kind, 0 | 7) { continue; }
        let EntryData::WithList { object, .. } = &e.data else { continue };
        let (actor, _) = reports::entry_view(w, k);
        let slot = if e.kind == 0 {
            usize::from(w.values.g_505)
        } else {
            actor.and_then(|p| w.obj(p).data.hood_base()).map(|h| (h.flags & 31) as usize)
                .filter(|&g| g < w.gang_count() && g != usize::from(w.values.g_505)).unwrap_or(w.gang_count())
        };
        entries[slot].push((k, actor));
        reported.insert((slot, object.w_0));
    }
    for (g, results) in entries.into_iter().enumerate() {
        let mut lines = vec![];
        for (k, actor) in results {
            let e = &w.game.report.entries[k];
            let EntryData::WithList { object, v4, items, .. } = &e.data else { continue };
            let who = actor.map_or_else(|| format!("Person {}", e.v0), |p| name(w, p));
            let label = format!("#{}   {}    /    {who}", object.w_0, kind(object.b_c));
            if *v4 == 1 {
                lines.push(format!("{label}    /    Succeeded"));
                continue;
            }
            // A non-success can also be a partial result. Use the report's own reason for every item.
            let mut reasons = BTreeMap::new();
            for i in 0..items.len().max(1) {
                let detail = reports::last_week_list(w, k, i).map(|(_, text)| text)
                    .unwrap_or_else(|| reports::phrase(w, *v4, actor, None));
                let reason = if detail.is_empty() { format!("No detail saved (code {v4})") } else { detail };
                *reasons.entry(reason).or_insert(0usize) += 1;
            }
            for (reason, count) in reasons {
                let prefix = if *v4 == 0 { "Failed. " } else { "" };
                let repeated = if count > 1 { format!(" ({count} items)") } else { String::new() };
                lines.push(format!("{label}    /    {prefix}{reason}{repeated}"));
            }
        }
        if running && g < w.gang_count() && sim::week::gang_alive(w, g) {
            for lt in rival_view::gang_plans(w, g).lts {
                for o in lt.orders {
                    let id = o.plan.head.f_04 as u16;
                    if !reported.contains(&(g, id)) {
                        let label = if o.state == rival_view::State::Ended { "Ended / No result recorded" } else { o.state.text() };
                        lines.push(format!("#{id}   {}    /    {}    /    {label}", kind(o.plan.head.f_10), name(w, lt.lt)));
                    }
                }
            }
        }
        if !lines.is_empty() {
            let heading = match w.gangs.get(g) {
                Some(gang) if g == usize::from(w.values.g_505) => format!("Your orders    /    {}", name(w, gang.boss)),
                Some(gang) => format!("Rival orders    /    {}", name(w, gang.boss)),
                None => "Rival orders    /    Gang not recorded".into(),
            };
            out.push(format!("+{heading}"));
            out.extend(lines);
        }
    }
    if out.is_empty() { out.push("No order reports available.".into()); }
    out
}

pub(super) fn law(w: &World) -> Vec<String> {
    use sim::court_week::{court_cases, linked};
    use sim::crime_events::{flag84, state};
    let cases = court_cases(w);
    let mut out = Vec::new();
    for (force, owner, police) in [("Police", w.lists.t21, true), ("FBI", w.lists.t22, false)] {
        let mut lines = vec![];
        let mut seen = HashSet::new();
        if let Some(owner) = owner {
            for &id in w.obj(owner).child_list("events") {
                if w.is_removed(id) { continue; }
                let ObjData::CrimeEvent(e) = &w.obj(id).data else { continue };
                let stage = match e.bits_14a {
                    state::PENDING => "Reported",
                    state::INVESTIGATING => "Inquiry in progress",
                    state::SOLVED => "Solved",
                    state::IN_COURT => "In court",
                    _ => continue,
                };
                seen.insert(e.event_id);
                let mut crime = crate::organiser::legal::crime_name(w, usize::from(w.values.g_505), id);
                if crime.is_empty() { crime = format!("Crime {}", e.crime_type); }
                lines.push(format!("+{force}    /    #{}    /    {stage}    /    {crime} at {},{}", e.event_id, e.pos.x, e.pos.y));
                for (case, _) in cases.iter().filter(|(c, _)| c.police == police && c.event == e.event_id && c.state != 3) {
                    let phase = match case.state { 0 => "waiting", 1 => "trial", 2 => "cooperating", _ => "unknown" };
                    lines.push(format!("Court    /    {phase}    /    {} weeks left in this stage", case.weeks));
                }
                if let Some(p) = w.obj(id).link("+0x2C").and_then(|r| r.obj()).filter(|&p| !w.is_removed(p)) {
                    lines.push(format!("Investigator    /    {}", name(w, p)));
                }
                for (field, role) in [("+0x10", "Suspect"), ("+0x1C", "Witness")] {
                    let mut people = vec![];
                    for p in linked(w, id, field).into_iter().filter(|&p| !w.is_removed(p)) {
                        let mut label = name(w, p);
                        if field == "+0x10" {
                            let flags = w.obj(p).data.hood_base().map_or(0, |h| u32::from(h.flags));
                            if flags & flag84::ARRESTED != 0 { label.push_str(" (arrested)"); }
                            else if flags & flag84::WANTED != 0 { label.push_str(" (wanted)"); }
                        }
                        people.push(label);
                    }
                    let list = if people.is_empty() { "None listed".into() } else { people.join(", ") };
                    lines.push(format!("{role}    /    {list}"));
                }
            }
        }
        for (c, _) in cases.iter().filter(|(c, _)| c.police == police && c.state != 3 && !seen.contains(&c.event)) {
            lines.push(format!("+{force}    /    Court #{}    /    No active event details", c.event));
        }
        if lines.is_empty() { lines.push(format!("+{force}    /    No open cases")); }
        out.extend(lines);
    }
    out
}
