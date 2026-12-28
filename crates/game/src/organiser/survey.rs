// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in accountant block reports. Presentation and the set-up picker belong here;
//! travel, the cost of the visit and the economic calculation belong to sim.
use super::{
    accountant::{self, AccBtn},
    bizcard, targets, Btn, Organiser, Page,
};
use crate::{
    gfx::{Art, Frame},
    session::Session,
};
use sim::{
    block_survey::{self as survey, Report, Visit},
    world::{ObjId, World},
};
use std::fmt::Write;

mod ui;
pub(super) use ui::Pick;
#[cfg(test)]
mod screens;
#[cfg(test)]
mod tests;

fn site(k: usize) -> &'static str {
    match k {
        6 => "NW",
        7 => "N",
        8 => "NE",
        11 => "W",
        12 => "Centre",
        13 => "E",
        16 => "SW",
        17 => "S",
        18 => "SE",
        _ => "-",
    }
}

fn block_xy(w: &World, block: u32) -> (i32, i32) {
    let width = (w.game.city.blocks_w as u32).max(1);
    ((block % width) as i32, (block / width) as i32)
}

fn money(v: i16) -> String {
    sim::building_window::text::money(i32::from(v))
}
fn range([a, b]: [i16; 2]) -> String {
    format!("{} to {}", money(a), money(b))
}

/// The legal groups whose accounting is covered by LegalBusiness_week. Other set-up
/// categories (e.g. charity and industry) do not follow these settlement rules.
fn comparisons(w: &World, visit: Visit, land: u8, out: &mut String) {
    let Some(skills) = visit.skills else {
        out.push_str("No available hood for a comparison.\n");
        return;
    };
    let me = w.values.g_505 as usize;
    let (bx, by) = block_xy(w, visit.block);
    let lots = targets::TargetLists::build(w, me).lots;
    let mut candidates = Vec::new();
    for entry in bizcard::entries(w, lots.max_size().0, false)
        .into_iter()
        .flatten()
    {
        if entry.group != 3 || !matches!(entry.size, 1 | 3 | 8 | 9) {
            continue;
        }
        let Some(grid) = lots.of_size(entry.size) else {
            continue;
        };
        let Some(k) = (0..25).find(|&k| {
            let (x, y) = (bx * 5 + k % 5, by * 5 + k / 5);
            sim::plans::gbit(grid, x, y)
                && sim::gang_bits::knows_at(w, x, y, me)
                && (entry.size != 3 || (x % 5 == 2 || y % 5 == 2))
        }) else {
            continue;
        };
        let Ok(ty) = u8::try_from(entry.ty) else {
            continue;
        };
        let Some(e) = survey::estimate(w, ty, land, skills) else {
            continue;
        };
        let net = e.income.map(|n| n.wrapping_sub(e.costs));
        let location = if entry.size >= 8 {
            "Ring"
        } else {
            site(k as usize)
        };
        candidates.push((
            std::cmp::Reverse(net[0]),
            ty,
            k,
            format!(
                "{}\t{}\t{}\t{}\t{}",
                entry.name,
                location,
                range(e.income),
                money(e.costs),
                range(net)
            ),
        ));
    }
    if candidates.is_empty() {
        out.push_str("No eligible vacant site with a weekly estimate.\n");
        return;
    }
    candidates.sort_by_key(|r| (r.0, r.1, r.2));
    out.push_str("Type\tSite\tIncome\tCosts\tNet\n");
    for (_, _, _, row) in candidates.iter().take(3) {
        writeln!(out, "{row}").unwrap();
    }
    writeln!(
        out,
        "Business {} / Organisation {}. New shop efficiency 80-120%, no stock bonus.",
        skills[0], skills[1]
    )
    .unwrap();
    out.push_str("Ranked by low-end net after opening, before wages, tax and set-up costs.\n");
}

/// Read-only week-end snapshot, before any week-end turnover. Text is saved,
/// not regenerated on opening or after changing the city's economy.
fn snapshot(w: &World, visit: Visit) -> Option<Report> {
    use formats::save::city::TileBody;
    let bi = visit.block as usize;
    let block = w.game.city.blocks.get(bi)?;
    let me = w.values.g_505 as usize;
    let band = (block.b_68 >> 4) + 1;
    let mut text = format!("Land value: {band}/16");
    if let Some(old) = w.surveys.reports.iter().find(|r| r.block == visit.block) {
        write!(text, "   (week {}: {}/16)", old.week + 1, old.band).unwrap();
    }
    text.push_str("\nKnown attacks here, this week and last: ");
    let mut incidents = [0; 3];
    for i in &w.surveys.incidents {
        if i.block == visit.block && w.week().saturating_sub(i.week) <= 1 {
            if let Some(slot) = [21, 27, 28].iter().position(|&t| t == i.order) {
                incidents[slot] += 1;
            }
        }
    }
    if incidents == [0; 3] {
        text.push_str("none known\n");
    } else {
        writeln!(
            text,
            "{} raids, {} smash-ups, {} fires",
            incidents[0], incidents[1], incidents[2]
        )
        .unwrap();
    }
    text.push_str("#Known businesses on this block\n");
    let mut shops = Vec::new();
    for (k, t) in block.tiles.iter().enumerate() {
        let (TileBody::Kind3 { building, k3 } | TileBody::Kind9 { building, k3, .. }) = &t.body
        else {
            continue;
        };
        if t.a != -1
            || k3.b_44 == 0x96
            || building.bits_28 & 0x10 != 0
            || !sim::gang_bits::knows(w, bi, k, building.bits_28, me)
        {
            continue;
        }
        let (ctrl, gang, _, _) = sim::week::tile_controller(w, bi, k);
        let name = bizcard::type_name(w, k3.b_44.into(), 3);
        let owner = match gang {
            Some(g) if g == me => "Ours".into(),
            Some(g) if g < w.gang_count() => crate::info::gang_name(w, g),
            _ if matches!(ctrl, sim::business_week::Controller::Other) => w
                .tile_links
                .find(bi, k)
                .and_then(|l| l.f_2c.obj())
                .and_then(|id| crate::names::person(w, id))
                .unwrap_or_else(|| "Independent".into()),
            _ => "Unknown".into(),
        };
        let market = survey::market(w, k3.b_44).map_or_else(|| "-".into(), |v| format!("{v}%"));
        let books = if gang == Some(me) && building.b_34 == 0 {
            format!(
                "{} / {}",
                money(k3.w_58[2] as i16),
                money(k3.w_58[3] as i16)
            )
        } else {
            "-".into()
        };
        shops.push((
            k3.b_44,
            format!(
                "{name} ({})\t{owner}\t{market}\t{}%\t{books}",
                site(k),
                k3.b_4c
            ),
        ));
    }
    if shops.is_empty() {
        text.push_str("No known legal shops.\n");
    } else {
        shops.sort_by_key(|t| t.0);
        text.push_str("Here\tType / site\tRun by\tMarket\tEfficiency\tIncome / costs\n");
        for (ty, row) in &shops {
            let count = shops.iter().filter(|(kind, _)| kind == ty).count();
            writeln!(text, "{count}\t{row}").unwrap();
        }
        text.push_str(
            "Here: known shops of this type. Market: city demand vs supply. Books: ours only.\n",
        );
    }
    text.push_str("#Weekly estimates for our vacant sites\n");
    comparisons(w, visit, block.b_68, &mut text);
    Some(Report {
        week: w.week(),
        block: visit.block,
        band,
        text,
    })
}

pub(crate) fn finish_survey(w: &mut World, visit: Visit) {
    if let Some(report) = snapshot(w, visit) {
        w.surveys.reports.retain(|r| r.block != visit.block);
        w.surveys.reports.insert(0, report);
    }
}
