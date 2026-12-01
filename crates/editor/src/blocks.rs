// SPDX-License-Identifier: GPL-3.0-or-later
//! Phase 3 block edits (docs/map_editor.md §9, run 66 b): **Make park** (`--park X,Y:TX,TY`, window key **K**: the
//! block of the picked tile becomes a park with the layout of the park block of the template tile).
//!
//! `editor_core::City::make_park` checks and does the map part (formats only). People and vehicles are not in its
//! model: before the edit the file is loaded into a `sim::World` (`World::from_save`, read only, as `crate::hq`
//! does) and the edit is refused when anyone stands on an inner tile of the block (the tiles' entity lists, which the
//! loader builds from every object's position, `Entity_load` 0x7126D0; retired people do not count, run 70 b: [`standing`]). The street ring is not changed by the edit
//! (only the inner 3 x 3 tiles are, `editor_core::City::make_park`), so people and vehicles on it stay (run 67 c;
//! before, anyone on the ring refused the edit too).

use formats::GameDir;
use sim::world::World;

/// The people and vehicles on tile (x, y) that are on the map: retired people (life state 3, game list `+0x24`:
/// `Entity` vtable `+8` took them off the map, the loader puts them on the tile of their position again) never
/// move, so a new layout under them changes nothing for them (run 69 h for the lot edits, run 70 b for Make park).
pub fn standing(w: &World, x: u32, y: u32) -> usize {
    w.tile_people.at(x as i16, y as i16).iter().filter(|&&o| w.obj(o).data.life_state() != Some(3)).count()
}

/// Refused when a person or vehicle stands on an inner tile (the 3 x 3 the park replaces) of the block of tile `at`
/// (retired people do not count: [`standing`]).
pub fn check_nobody(g: &GameDir, core: &editor_core::City, at: (u32, u32)) -> Result<(), String> {
    let tables = formats::tables::Tables::load(g).map_err(|e| format!("the game's tables: {e}"))?;
    let w = World::from_save(core.raw().clone(), tables);
    let (x0, y0) = (at.0 - at.0 % 5, at.1 - at.1 % 5);
    for y in y0 + 1..y0 + 4 {
        for x in x0 + 1..x0 + 4 {
            let n = standing(&w, x, y);
            if n > 0 {
                return Err(format!("({x}, {y}): {n} people or vehicles stand there; the park cannot be laid under them"));
            }
        }
    }
    Ok(())
}

/// `--park X,Y:TX,TY` / key K: the checks of both crates, then `make_park`.
pub fn make_park(city: &mut crate::source::City, g: &GameDir, at: (u32, u32), template: (u32, u32)) -> Result<String, String> {
    let core = city.core.as_ref().ok_or("a generated city has no file model yet: open a saved game, scenario or tutorial to edit it")?;
    core.check_park(at, template).map_err(|e| e.to_string())?;
    check_nobody(g, core, at)?;
    city.apply(g, |c| c.make_park(at, template))?;
    Ok(format!("made block ({}, {}) a park (layout of block ({}, {}))", at.0 / 5, at.1 / 5, template.0 / 5, template.1 / 5))
}

/// Refused when a person or vehicle stands on one of `tiles` (World tile lists, as [`check_nobody`]).
pub fn check_nobody_on(g: &GameDir, core: &editor_core::City, tiles: &[(u32, u32)], what: &str) -> Result<(), String> {
    let tables = formats::tables::Tables::load(g).map_err(|e| format!("the game's tables: {e}"))?;
    let w = World::from_save(core.raw().clone(), tables);
    for &(x, y) in tiles {
        let n = w.tile_people.at(x as i16, y as i16).len();
        if n > 0 {
            return Err(format!("({x}, {y}): {n} people or vehicles stand there; {what}"));
        }
    }
    Ok(())
}

/// The city Split works on for the lot group of `at`: `core` itself, or (run 69 h) with the churches of the step-8
/// two-block lots in the group removed first (`crate::remove::remove_churches_file`: the original's removal of the
/// church's door tile, its priest retires), with that file's bytes and the removed churches.
fn split_city<'a>(g: &GameDir, core: &'a editor_core::City, at: (u32, u32)) -> Result<(std::borrow::Cow<'a, editor_core::City>, Option<(Vec<u8>, Vec<(u32, u32)>)>), String> {
    let (w, h) = core.size_tiles();
    let group = if at.0 < w && at.1 < h { core.lot_group_split((at.0 / 5, at.1 / 5)).ok() } else { None };
    let Some(group) = group else { return Ok((std::borrow::Cow::Borrowed(core), None)) };
    match crate::remove::remove_churches_file(g, core, &group)? {
        None => Ok((std::borrow::Cow::Borrowed(core), None)),
        Some((bytes, at)) => {
            let mut c = core.clone();
            c.replace_file(&bytes).map_err(|e| e.to_string())?;
            Ok((std::borrow::Cow::Owned(c), Some((bytes, at))))
        }
    }
}

/// The park block nearest to the block of `at` that [`editor_core::City::split_lot`] takes as its template (key U).
pub fn split_template(g: &GameDir, core: &editor_core::City, at: (u32, u32)) -> Option<(u32, u32)> {
    let me = (at.0 / 5, at.1 / 5);
    let d = |b: &(u32, u32)| b.0.abs_diff(me.0) + b.1.abs_diff(me.1);
    let (c, _) = split_city(g, core, at).ok()?;
    let mut t = c.park_templates();
    t.sort_by_key(d);
    t.into_iter().map(|b| (b.0 * 5 + 2, b.1 * 5 + 2)).find(|&t| c.check_split_lot(at, t).is_ok())
}

/// Why Split of the lot group of `at` with the park block of `template` is refused (the checks of
/// [`split_lot`] but the people), `None` when it is not.
pub fn split_refusal(g: &GameDir, core: &editor_core::City, at: (u32, u32), template: (u32, u32)) -> Option<String> {
    match split_city(g, core, at) {
        Err(e) => Some(e),
        Ok((c, _)) => c.check_split_lot(at, template).err().map(|e| e.to_string()),
    }
}

/// `--split-lot X,Y:TX,TY` / key U (run 67 j, docs/map_editor.md §13): the lot group of the tile becomes park blocks
/// with all tiles of the park block of the template tile; refused when anyone stands on a tile the edit changes (the
/// whole group and the neighbour tiles that become junction tiles: the street layout changes under them). Run 69 h:
/// a step-8 church in the group is removed first (one undo step with the split; its priest retires) and its record
/// `+0x2486 + 6k` becomes unset (docs/map_editor.md §18).
pub fn split_lot(city: &mut crate::source::City, g: &GameDir, at: (u32, u32), template: (u32, u32)) -> Result<String, String> {
    let core = city.core.as_ref().ok_or("a generated city has no file model yet: open a saved game, scenario or tutorial to edit it")?;
    let (c, removed) = split_city(g, core, at)?;
    let plan = c.check_split_lot(at, template).map_err(|e| e.to_string())?;
    check_refs(g, &c, &plan.changed, &[], "split")?;
    let church = removed.as_ref().map_or(String::new(), |(_, at)| format!("; the step-8 church at {at:?} removed first (its priest retired)"));
    let bytes = removed.map(|r| r.0);
    city.apply(g, |c| {
        if let Some(b) = &bytes {
            c.replace_file(b)?;
        }
        c.split_lot(at, template).map(|_| ())
    })?;
    Ok(format!(
        "split the lot group of block ({}, {}) into {} park block(s) (layout of block ({}, {})); {} new junction(s){church}",
        at.0 / 5,
        at.1 / 5,
        plan.blocks.len(),
        template.0 / 5,
        template.1 / 5,
        plan.new_slots.len()
    ))
}

/// Refused when anyone stands on a tile whose street layout the merge changes (`LotMerge::changed`: street kind,
/// class byte, tile class, junction state; people on a pavement tile that keeps its kind stay), or a vehicle names one: its tile slots (`+0x84`, the
/// path ahead), its way-point queue (`+0x114`), its drive plan's target (`+0x13C` kind 2) on one of the tiles, or its
/// junction index `+0x128` / queued bit (`+0x140` bit 6) on a junction the merge removes (the queue head / tail of
/// chunk 12 is checked by `editor_core`). The tiles' street layout and the junctions change under them.
pub fn check_merge_refs(g: &GameDir, core: &editor_core::City, plan: &editor_core::LotMerge) -> Result<(), String> {
    check_refs(g, core, &plan.changed, &plan.removed_slots, "merge")
}

/// [`check_merge_refs`] for any lot edit (run 68 c: Split too, whose changed tiles include the avenue edge tiles
/// beside the group, where trams, cars and people pass): nobody on a `changed` tile, no vehicle whose tile slots, way
/// points or drive plan name one, none queued at a junction in `removed`.
pub fn check_refs(g: &GameDir, core: &editor_core::City, changed: &[(u32, u32)], removed: &[usize], what: &str) -> Result<(), String> {
    let tables = formats::tables::Tables::load(g).map_err(|e| format!("the game's tables: {e}"))?;
    let w = World::from_save(core.raw().clone(), tables);
    // run 69 h: retired people (life state 3, game list +0x24: Entity vt +8 took them off the map; the loader puts
    // them on the tile of their position again) do not move, so the new streets do not change anything for them
    // (the priest of a step-8 church removed by Split stands on its door tile)
    for &(x, y) in changed {
        let n = standing(&w, x, y);
        if n > 0 {
            return Err(format!("({x}, {y}): {n} people or vehicles stand there; the {what} cannot be done under them (the street layout there changes)"));
        }
    }
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && changed.contains(&(x as u32, y as u32));
    for o in w.objects.iter() {
        let Some(v) = o.data.vehicle() else { continue };
        let id = o.game_id.map_or(String::from("a vehicle"), |i| format!("vehicle {i:#x}"));
        if removed.iter().any(|&s| v.f_128 == s as u32) {
            return Err(format!("{id} is queued at junction slot {} (+0x128), which the {what} removes", v.f_128));
        }
        if let Some(t) = v.tiles.0.iter().find(|t| !t.x.is_none() && on(i32::from(t.x), i32::from(t.y))) {
            return Err(format!("{id} has ({}, {}) in its tile slots (the path ahead): the street layout there changes", t.x.0, t.y.0));
        }
        if let Some(p) = v.waypoints.iter().find(|p| on(i32::from(p.head.pos.x), i32::from(p.head.pos.y))) {
            return Err(format!("{id} drives to ({}, {}) (way-point queue): the street layout there changes", p.head.pos.x, p.head.pos.y));
        }
        if let Some((p, _)) = v.drive_plan.as_ref().and_then(|d| d.data.as_ref()).filter(|(p, _)| on(i32::from(p.x), i32::from(p.y))) {
            return Err(format!("{id} follows its drive plan to ({}, {}): the street layout there changes", p.x, p.y));
        }
    }
    Ok(())
}

/// The lot group nearest to the rectangle `a`..`b` that [`editor_core::City::merge_lot`] takes as its template
/// (key Shift+U): a tile of it; in `other` (the city as opened) when given.
pub fn merge_template(core: &editor_core::City, other: Option<&editor_core::City>, a: (u32, u32), b: (u32, u32)) -> Option<(u32, u32)> {
    let me = (a.0.min(b.0) / 5, a.1.min(b.1) / 5);
    let src = other.unwrap_or(core);
    let (bw, bh) = src.size_blocks();
    let mut lots: Vec<(u32, u32)> = (0..bh).flat_map(|y| (0..bw).map(move |x| (x, y))).filter(|&(x, y)| editor_core::is_lot_type(src.raw().game.city.blocks[(y * bw + x) as usize].v_64)).collect();
    lots.sort_by_key(|b| b.0.abs_diff(me.0) + b.1.abs_diff(me.1));
    lots.into_iter().map(|b| (b.0 * 5 + 2, b.1 * 5 + 2)).find(|&t| core.check_merge_lot(a, b, other, t).is_ok())
}

/// `--merge-lot X,Y:X2,Y2:TX,TY` (with `--lot-template <file>` before it: the template group is in that file) / key
/// Shift+U (run 68 b, docs/map_editor.md §14): the blocks of the rectangle become one lot group with all tiles of the
/// template lot group of the same shape; refused when anyone or any vehicle is on or names a changed tile or a
/// removed junction ([`check_merge_refs`]).
pub fn merge_lot(city: &mut crate::source::City, g: &GameDir, a: (u32, u32), b: (u32, u32), template: (u32, u32), from: &crate::edit::LotFrom) -> Result<String, String> {
    use crate::edit::LotFrom;
    let other = match from {
        LotFrom::File(p) => Some(editor_core::City::load(p).map_err(|e| format!("{}: {e}", p.display()))?),
        LotFrom::Opened => Some(city.opened().ok_or("no edit to go back to: the city as opened is this city")?.clone()),
        LotFrom::This => None,
    };
    let core = city.core.as_ref().ok_or("a generated city has no file model yet: open a saved game, scenario or tutorial to edit it")?;
    let plan = core.check_merge_lot(a, b, other.as_ref(), template).map_err(|e| e.to_string())?;
    check_merge_refs(g, core, &plan)?;
    city.apply(g, |c| c.merge_lot(a, b, other.as_ref(), template).map(|_| ()))?;
    let (f, l) = (plan.blocks[0], plan.blocks[plan.blocks.len() - 1]);
    Ok(format!(
        "merged blocks ({}, {})..({}, {}) into one lot group (tiles of the lot group of block ({}, {}){}); {} junction(s) removed, {} new",
        f.0,
        f.1,
        l.0,
        l.1,
        template.0 / 5,
        template.1 / 5,
        match from {
            LotFrom::File(p) => format!(" in {}", p.display()),
            LotFrom::Opened => " in the city as opened".to_string(),
            LotFrom::This => String::new(),
        },
        plan.removed_slots.len(),
        plan.new_slots.len()
    ))
}

/// Why key Shift+U found no template: the blocks' own refusal checked with each lot group of the city (the shape or
/// template refusals only when no group gets further), else that the city has no lot group.
pub fn merge_template_refusal(core: &editor_core::City, a: (u32, u32), b: (u32, u32)) -> String {
    let (bw, bh) = core.size_blocks();
    let mut first = None;
    for (x, y) in (0..bh).flat_map(|y| (0..bw).map(move |x| (x, y))) {
        if !editor_core::is_lot_type(core.raw().game.city.blocks[(y * bw + x) as usize].v_64) {
            continue;
        }
        if let Err(e) = core.check_merge_lot(a, b, None, (x * 5 + 2, y * 5 + 2)) {
            let e = e.to_string();
            if !e.contains("template") {
                return e;
            }
            first.get_or_insert(e);
        }
    }
    first.unwrap_or_else(|| "the city has no lot group to copy".to_string())
}
