// SPDX-License-Identifier: GPL-3.0-or-later
//! `editor <city> --health-survey [--lot-template <file>]` (editor health check, docs/map_editor.md section 21): finds,
//! for every edit of the editor, one place in the city where the edit is done (not refused), by trying candidate
//! places through the edit path of the window and the command line (`edit::Edit::run`) and undoing each success.
//! Prints one line per edit, tab separated:
//!
//! - `ok\t<edit>\t<arg>\t<arg>...`: the command-line arguments that do it (one or more edits, in order);
//! - `none\t<edit>\t<why>`: no place found; the refusal of the last candidate tried (or why there was none).
//!
//! The candidates come from `editor_core`'s map checks (cheap); each edit kind tries at most a few of them through
//! the whole edit path (people, vehicles, the World edits), so a city whose first candidates are all refused may
//! report `none` although some place would do. Nothing is written. `tests/health.rs` runs the survey on a saved game,
//! two scenarios, a tutorial and a generated city of the install and checks every edit it finds.

use crate::edit::{Edit, LotFrom};
use crate::source::City;
use editor_core::Axis;
use formats::GameDir;
use std::path::{Path, PathBuf};

/// World-based tries (each loads the game's World) per edit kind.
const WORLD_TRIES: usize = 12;
/// Map-only tries per edit kind.
const MAP_TRIES: usize = 400;

/// One survey line.
enum Line {
    Ok(&'static str, Vec<String>),
    None(&'static str, String),
}

fn xy((x, y): (u32, u32)) -> String {
    format!("{x},{y}")
}

/// Runs `edits` in order; undoes every one that was done. `Ok` when all were done.
fn trial(city: &mut City, g: &GameDir, edits: &[Edit]) -> Result<(), String> {
    let mut done = 0;
    let mut res = Ok(());
    for e in edits {
        match e.run(city, g) {
            Ok(_) => done += 1,
            Err(err) => {
                res = Err(err);
                break;
            }
        }
    }
    for _ in 0..done {
        city.undo(g)?;
    }
    res
}

/// Block type classes next to a block (its four edge neighbours): tram avenue / crossing / bridge, river, railway.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beside {
    pub avenue: bool,
    pub river: bool,
    pub rail: bool,
}

pub fn beside(core: &editor_core::City, blocks: &[(u32, u32)]) -> Beside {
    let (bw, bh) = core.size_blocks();
    let mut b = Beside::default();
    for &(x, y) in blocks {
        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= bw as i32 || ny >= bh as i32 || blocks.contains(&(nx as u32, ny as u32)) {
                continue;
            }
            let t = core.block(nx as u32, ny as u32).map_or(0, |i| i.block_type);
            b.avenue |= matches!(t, 0x22..=0x25 | 0x29);
            b.river |= matches!(t, 0x13..=0x18 | 0x28);
            b.rail |= matches!(t, 0x26..=0x29);
        }
    }
    b
}

/// The first of `cands` (each a list of edits and its command-line arguments) that the edit path does; at most
/// `tries` are run. Adds the survey line.
fn find(out: &mut Vec<Line>, city: &mut City, g: &GameDir, kind: &'static str, cands: &mut dyn Iterator<Item = (Vec<Edit>, Vec<String>)>, tries: usize) -> Option<Vec<String>> {
    let mut last = String::from("no candidate place in this city");
    for (edits, args) in cands.take(tries) {
        match trial(city, g, &edits) {
            Ok(()) => {
                out.push(Line::Ok(kind, args.clone()));
                return Some(args);
            }
            Err(e) => last = e,
        }
    }
    out.push(Line::None(kind, last));
    None
}

/// The survey (module docs). `template`: an extra file whose lot groups Merge may copy (`--lot-template`).
pub fn survey(g: &GameDir, city: &mut City, template: Option<&Path>) -> String {
    let mut out = Vec::new();
    let Some(core) = city.core.clone() else { return "none\tall\tno file model".into() };
    let opened: Option<PathBuf> = Some(city.session.source.clone()).filter(|p| p.is_file());
    let (w, h) = core.size_tiles();
    let tiles: Vec<(u32, u32)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect();
    let info = |at: (u32, u32)| core.tile(at.0, at.1).unwrap();
    let one_tile: Vec<(u32, u32)> = tiles.iter().copied().filter(|&t| info(t).kind == 3 && info(t).anchor.is_none() && core.building_group(t).map_or(false, |g| g.len() == 1)).collect();
    let multi: Vec<(u32, u32)> = tiles.iter().copied().filter(|&t| matches!(info(t).kind, 3 | 9) && info(t).anchor.is_none() && core.building_group(t).map_or(false, |g| g.len() > 1)).collect();

    // street rename
    find(&mut out, city, g, "rename", &mut std::iter::once((vec![Edit::Rename { axis: Axis::Horizontal, index: 3, name: "HEALTH CHECK".into() }], vec!["--rename".into(), "h:3:HEALTH CHECK".into()])), 1);
    // one-tile look swap
    let mut c = one_tile.iter().enumerate().flat_map(|(i, &a)| one_tile[i + 1..].iter().map(move |&b| (a, b))).map(|(a, b)| (vec![Edit::Swap { a, b }], vec!["--swap".into(), format!("{}:{}", xy(a), xy(b))]));
    find(&mut out, city, g, "swap", &mut c, MAP_TRIES);
    // multi-tile look swap
    let mut c = multi.iter().enumerate().flat_map(|(i, &a)| multi[i + 1..].iter().map(move |&b| (a, b))).map(|(a, b)| (vec![Edit::SwapMulti { a, b }], vec!["--multi".into(), format!("{}:{}", xy(a), xy(b))]));
    find(&mut out, city, g, "multi", &mut c, MAP_TRIES);
    // clear a one-tile business to a lot, then build one like another on it
    let mut c = one_tile.iter().map(|&a| (vec![Edit::Lot { at: a }], vec!["--lot".into(), xy(a)]));
    if let Some(args) = find(&mut out, city, g, "lot", &mut c, MAP_TRIES) {
        let lot = crate::edit::Edit::parse_lot(&args[1]).ok().and_then(|e| if let Edit::Lot { at } = e { Some(at) } else { None }).unwrap();
        let mut c = one_tile.iter().filter(|&&t| t != lot).map(|&t| (vec![Edit::Lot { at: lot }, Edit::Build { lot, template: t }], vec!["--lot".into(), xy(lot), "--build".into(), format!("{}:{}", xy(lot), xy(t))]));
        find(&mut out, city, g, "build", &mut c, MAP_TRIES);
    } else {
        out.push(Line::None("build", "no lot made".into()));
    }
    // Move HQ: each gang's HQ targets
    let gangs = core.gang_count();
    // New HQ (gang object / a new lieutenant): anchors whose map site passes
    let sites: Vec<(usize, (u32, u32))> = (0..gangs).flat_map(|gi| tiles.iter().copied().filter(|&t| matches!(info(t).kind, 3 | 9) && info(t).anchor.is_none()).map(move |t| (gi, t))).filter(|&(gi, t)| core.new_hq_site(gi, t).is_ok()).take(4 * WORLD_TRIES).collect();
    // Move HQ: each gang's HQ targets; a city without any (the scenarios and tutorials give each gang one HQ
    // building) moves the HQ back to the old one after a New HQ
    let direct: Vec<(Vec<Edit>, Vec<String>)> = (0..gangs).flat_map(|gi| core.hq_targets(gi).into_iter().map(move |t| (gi, t))).map(|(gi, t)| (vec![Edit::MoveHq { gang: gi, to: t }], vec!["--move-hq".into(), format!("{gi}:{}", xy(t))])).collect();
    let back = sites.iter().filter_map(|&(gi, t)| {
        let old = core.hqs().get(gi).copied().flatten()?;
        let old = (old.0 as u32, old.1 as u32);
        Some((vec![Edit::NewHq { gang: gi, at: t, lieutenant: false }, Edit::MoveHq { gang: gi, to: old }], vec!["--new-hq".into(), format!("{gi}:{}", xy(t)), "--move-hq".into(), format!("{gi}:{}", xy(old))]))
    });
    let mut c = direct.into_iter().chain(back);
    find(&mut out, city, g, "move-hq", &mut c, WORLD_TRIES);
    let mut c = sites.iter().map(|&(gi, t)| (vec![Edit::NewHq { gang: gi, at: t, lieutenant: false }], vec!["--new-hq".into(), format!("{gi}:{}", xy(t))]));
    find(&mut out, city, g, "new-hq", &mut c, WORLD_TRIES);
    let mut c = sites.iter().map(|&(gi, t)| (vec![Edit::NewHq { gang: gi, at: t, lieutenant: true }], vec!["--new-hq".into(), format!("{gi}:{}:lt", xy(t))]));
    find(&mut out, city, g, "new-hq-lt", &mut c, WORLD_TRIES);
    // owner / controller: buildings whose map site passes, the window's next owner
    let owner_sites: Vec<(u32, u32)> = tiles.iter().copied().filter(|&t| matches!(info(t).kind, 2 | 3 | 9) && info(t).anchor.is_none() && core.owner_site(t).is_ok()).collect();
    for (kind, run) in [("owner", false), ("controller", true)] {
        let mut c = owner_sites.iter().map(|&t| (t, crate::owner::next_owner(&core, t, run))).map(|(t, to)| {
            let who = to.map_or("-".to_string(), |g| g.to_string());
            (vec![Edit::Owner { at: t, to, run }], vec![format!("--{kind}"), format!("{who}:{}", xy(t))])
        });
        find(&mut out, city, g, kind, &mut c, WORLD_TRIES);
    }
    // building state: close, open again, put up for sale, take off sale
    let states: Vec<(u32, u32)> = tiles.iter().copied().filter(|&t| core.building_state(t).is_some_and(|s| s.at == t && s.owner.is_some() && s.state == 0)).collect();
    let mut c = states.iter().map(|&t| (vec![Edit::Open { at: t, open: false }], vec!["--close".into(), xy(t)]));
    if let Some(a) = find(&mut out, city, g, "close", &mut c, MAP_TRIES) {
        let at = a[1].clone();
        let t = parse_xy(&at);
        find(&mut out, city, g, "open", &mut std::iter::once((vec![Edit::Open { at: t, open: false }, Edit::Open { at: t, open: true }], vec!["--close".into(), at.clone(), "--open".into(), at.clone()])), 1);
    } else {
        out.push(Line::None("open", "nothing closed".into()));
    }
    let mut c = states.iter().map(|&t| (vec![Edit::Sale { at: t, sale: true }], vec!["--sell".into(), xy(t)]));
    if let Some(a) = find(&mut out, city, g, "sell", &mut c, MAP_TRIES) {
        let at = a[1].clone();
        let t = parse_xy(&at);
        find(&mut out, city, g, "unsell", &mut std::iter::once((vec![Edit::Sale { at: t, sale: true }, Edit::Sale { at: t, sale: false }], vec!["--sell".into(), at.clone(), "--unsell".into(), at.clone()])), 1);
    } else {
        out.push(Line::None("unsell", "nothing for sale".into()));
    }
    // remove a building
    let removable: Vec<(u32, u32)> = tiles.iter().copied().filter(|&t| info(t).anchor.is_none() && matches!(info(t).kind, 2 | 3 | 9) && core.remove_site(t).is_ok()).take(4 * WORLD_TRIES).collect();
    let mut c = removable.iter().map(|&t| (vec![Edit::Remove { at: t }], vec!["--remove".into(), xy(t)]));
    find(&mut out, city, g, "remove", &mut c, WORLD_TRIES);
    // clear a block; sell the gang's lots of a cleared block; a park on a cleared block
    let (bw, bh) = core.size_blocks();
    let blocks: Vec<(u32, u32)> = (0..bh).flat_map(|y| (0..bw).map(move |x| (x * 5 + 2, y * 5 + 2))).collect();
    let clearable: Vec<(u32, u32)> = blocks.iter().copied().filter(|&t| matches!(core.block_buildings(t), (a, None) if !a.is_empty())).collect();
    let mut c = clearable.iter().map(|&t| (vec![Edit::ClearBlock { at: t }], vec!["--clear-block".into(), xy(t)]));
    find(&mut out, city, g, "clear-block", &mut c, WORLD_TRIES);
    // the removal gives a gang-run building's lots to the gang: blocks with a building a gang object runs first
    let gang_run = |t: &(u32, u32)| core.block_buildings(*t).0.iter().any(|&a| core.gang_of_ref(core.tile_refs(a).0).is_some());
    let mut c = clearable.iter().filter(|t| gang_run(t)).chain(clearable.iter().filter(|t| !gang_run(t))).map(|&t| (vec![Edit::ClearBlock { at: t }, Edit::SellLots { at: t }], vec!["--clear-block".into(), xy(t), "--sell-lots".into(), xy(t)]));
    find(&mut out, city, g, "sell-lots", &mut c, WORLD_TRIES);
    let parks = core.park_templates();
    let nearest_park = |t: (u32, u32)| {
        let me = (t.0 / 5, t.1 / 5);
        parks.iter().copied().filter(|&p| p != me).min_by_key(|p| p.0.abs_diff(me.0) + p.1.abs_diff(me.1)).map(|p| (p.0 * 5 + 2, p.1 * 5 + 2))
    };
    let mut c = clearable.iter().filter_map(|&t| nearest_park(t).map(|p| (t, p))).flat_map(|(t, p)| {
        [
            (vec![Edit::ClearBlock { at: t }, Edit::Park { at: t, template: p }], vec!["--clear-block".into(), xy(t), "--park".into(), format!("{}:{}", xy(t), xy(p))]),
            (vec![Edit::ClearBlock { at: t }, Edit::SellLots { at: t }, Edit::Park { at: t, template: p }], vec!["--clear-block".into(), xy(t), "--sell-lots".into(), xy(t), "--park".into(), format!("{}:{}", xy(t), xy(p))]),
        ]
    });
    find(&mut out, city, g, "park-cleared", &mut c, 2 * WORLD_TRIES);
    // a park laid again with another park's layout
    let mut c = parks.iter().map(|&p| (p.0 * 5 + 2, p.1 * 5 + 2)).filter_map(|t| nearest_park(t).map(|p| (t, p))).filter(|&(t, p)| core.check_park(t, p).is_ok()).map(|(t, p)| (vec![Edit::Park { at: t, template: p }], vec!["--park".into(), format!("{}:{}", xy(t), xy(p))]));
    find(&mut out, city, g, "park-relayout", &mut c, WORLD_TRIES);
    // Split a lot group (any; beside an avenue / the river / the railway), then Merge it back from the opened file
    let mut groups: Vec<Vec<(u32, u32)>> = Vec::new();
    for by in 0..bh {
        for bx in 0..bw {
            if let Ok(gr) = core.lot_group_split((bx, by)) {
                if !groups.iter().any(|x| x.contains(&(bx, by))) && gr.contains(&(bx, by)) {
                    groups.push(gr);
                }
            }
        }
    }
    let split_of = |gr: &Vec<(u32, u32)>| {
        let at = (gr[0].0 * 5 + 2, gr[0].1 * 5 + 2);
        crate::blocks::split_template(g, &core, at).map(|t| (at, t, gr.clone()))
    };
    for (kind, want) in [("split", None), ("split-avenue", Some(0)), ("split-river", Some(1)), ("split-rail", Some(2))] {
        let pick = |gr: &&Vec<(u32, u32)>| {
            let b = beside(&core, gr);
            match want {
                None => true,
                Some(0) => b.avenue,
                Some(1) => b.river,
                _ => b.rail,
            }
        };
        let mut c = groups.iter().filter(pick).filter_map(split_of).map(|(at, t, _)| (vec![Edit::SplitLot { at, template: t }], vec!["--split-lot".into(), format!("{}:{}", xy(at), xy(t))]));
        let found = find(&mut out, city, g, kind, &mut c, WORLD_TRIES);
        if kind == "split" {
            // the split group merged back with the opened file's lot group as template (= the opened file's bytes)
            match (found, &opened) {
                (Some(args), Some(file)) => {
                    let (at, t) = two(&args[1]);
                    let gr = core.lot_group_split((at.0 / 5, at.1 / 5)).unwrap_or_default();
                    let (x0, y0) = (gr.iter().map(|b| b.0).min().unwrap_or(0), gr.iter().map(|b| b.1).min().unwrap_or(0));
                    let (x1, y1) = (gr.iter().map(|b| b.0).max().unwrap_or(0), gr.iter().map(|b| b.1).max().unwrap_or(0));
                    let (a, b) = ((x0 * 5 + 2, y0 * 5 + 2), (x1 * 5 + 2, y1 * 5 + 2));
                    let edits = vec![Edit::SplitLot { at, template: t }, Edit::MergeLot { a, b, template: at, from: LotFrom::File(file.clone()) }];
                    let args = vec!["--split-lot".into(), args[1].clone(), "--lot-template".into(), file.to_string_lossy().into_owned(), "--merge-lot".into(), format!("{}:{}:{}", xy(a), xy(b), xy(at))];
                    find(&mut out, city, g, "merge-back", &mut std::iter::once((edits, args)), 1);
                }
                (None, _) => out.push(Line::None("merge-back", "nothing split".into())),
                (_, None) => out.push(Line::None("merge-back", "the city has no file to take the template from".into())),
            }
        }
    }
    // Merge park blocks into a lot group copied from this city's or the template file's groups, by neighbours
    let other = template.and_then(|p| editor_core::City::load(p).ok());
    let mut shapes: Vec<(Option<usize>, (u32, u32), (u32, u32))> = Vec::new(); // (file, tile of the group, size)
    for (fi, src) in [Some(&core), other.as_ref()].into_iter().enumerate() {
        let Some(src) = src else { continue };
        let (sw, sh) = src.size_blocks();
        let mut seen: Vec<(u32, u32)> = Vec::new();
        for by in 0..sh {
            for bx in 0..sw {
                if seen.contains(&(bx, by)) {
                    continue;
                }
                let Ok(gr) = src.lot_group((bx, by)) else { continue };
                seen.extend(gr.iter().copied());
                let size = (gr.iter().map(|b| b.0).max().unwrap() - gr.iter().map(|b| b.0).min().unwrap() + 1, gr.iter().map(|b| b.1).max().unwrap() - gr.iter().map(|b| b.1).min().unwrap() + 1);
                if size.0 * size.1 == gr.len() as u32 {
                    shapes.push(((fi == 1).then_some(1), (bx * 5 + 2, by * 5 + 2), size));
                }
            }
        }
    }
    let free = |b: (u32, u32)| core.block(b.0, b.1).is_some_and(|i| i.block_type == 0) && core.raw().game.city.blocks[(b.1 * bw + b.0) as usize].v_6a.0.iter().all(|&p| p == 0);
    let mut merges: Vec<(Beside, (u32, u32), (u32, u32), (u32, u32), Option<usize>)> = Vec::new();
    for &(fi, t, (sw, sh)) in &shapes {
        for by in 0..bh.saturating_sub(sh - 1) {
            for bx in 0..bw.saturating_sub(sw - 1) {
                let rect: Vec<(u32, u32)> = (by..by + sh).flat_map(|y| (bx..bx + sw).map(move |x| (x, y))).collect();
                if !rect.iter().all(|&b| free(b)) {
                    continue;
                }
                let (a, b) = ((bx * 5 + 2, by * 5 + 2), ((bx + sw - 1) * 5 + 2, (by + sh - 1) * 5 + 2));
                if core.check_merge_lot(a, b, if fi.is_some() { other.as_ref() } else { None }, t).is_ok() {
                    merges.push((beside(&core, &rect), a, b, t, fi));
                }
            }
        }
    }
    for (kind, want) in [("merge", None), ("merge-avenue", Some(0)), ("merge-river", Some(1)), ("merge-rail", Some(2))] {
        let mut c = merges
            .iter()
            .filter(|m| match want {
                None => true,
                Some(0) => m.0.avenue,
                Some(1) => m.0.river,
                _ => m.0.rail,
            })
            .map(|&(_, a, b, t, fi)| {
                let from = if fi.is_some() { LotFrom::File(template.unwrap().to_path_buf()) } else { LotFrom::This };
                let mut args: Vec<String> = Vec::new();
                if fi.is_some() {
                    args.extend(["--lot-template".to_string(), template.unwrap().to_string_lossy().into_owned()]);
                }
                args.extend(["--merge-lot".to_string(), format!("{}:{}:{}", xy(a), xy(b), xy(t))]);
                (vec![Edit::MergeLot { a, b, template: t, from }], args)
            });
        find(&mut out, city, g, kind, &mut c, WORLD_TRIES);
    }

    out.iter()
        .map(|l| match l {
            Line::Ok(k, a) => format!("ok\t{k}\t{}", a.join("\t")),
            Line::None(k, why) => format!("none\t{k}\t{}", why.replace(['\t', '\n'], " ")),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_xy(s: &str) -> (u32, u32) {
    let (x, y) = s.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

fn two(s: &str) -> ((u32, u32), (u32, u32)) {
    let (a, b) = s.split_once(':').unwrap();
    (parse_xy(a), parse_xy(b))
}
