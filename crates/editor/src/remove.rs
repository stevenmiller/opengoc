// SPDX-License-Identifier: GPL-3.0-or-later
//! **Remove building** (docs/map_editor.md §11, run 67 a): `--remove X,Y` / key **X** turns a building into lots;
//! `--clear-block X,Y` / **Shift+X** does it to every building of a block (then **K** / `--park` can make it a park).
//!
//! The removal is the original's own `Building_remove_destroyed` 0x557AF0, what the week turn (`Block_tiles_week`
//! 0x557A40, step 15) does to a building whose flag 0x80 is set (bombed / shut down): every tile of the building
//! becomes a new kind-1 `TileBuilding` copied from the old tile (look kept), closed, `+0x34` = 4, flag word 0x100; the
//! gang lists lose it (`+0x1FC` / `+0x1DC` / `+0x21C`), the economics record's supply `+0x64` drops (0x20 / −0x40),
//! the controller is released (`Tile_set_controller(0)`: a civilian owner retires, a gangster goes home to his HQ;
//! owner, gang bits, block presence `+0x6A`, territory grid `+0x54C` follow) and the new lots get the controlling
//! gang (a gangster's gang or the gang object; none for a civilian) as controller, as after a bombing; the newspaper
//! gets the building's text record (game list `+0x25EC`, pruned at the week end unless a crime event names it).
//!
//! It runs as the sim's port (`sim::building_remove::remove_destroyed`, called, not changed) on a `World::from_save`
//! of the file, put together chunk by chunk as Move HQ (`crate::hq::edit_world`). The original refreshes the gang
//! statistics counts (chunk 1, `Business_tally_week`) and the territory planes (chunk 3) elsewhere; they get the same
//! treatment as the owner edit (`crate::owner::Derived`). `editor_core::City::remove_site` says which buildings may
//! go.
//!
//! **People in the building** (run 67 c): stay where they stand, as in the original. 0x557AF0 replaces each tile
//! object by a new `TileBuilding` that copies the old one (`TileBuilding_copy` 0x527A40 -> `Tile_base_copy`
//! 0x61FF10, which takes the entity list `+0x20`, the people standing there, and the body list `+0x24`), then
//! deletes the old tile (kinds 2 / 3 / 9 and linked parts all end in `TileBuilding_dtor` 0x5240F0 -> `Tile_dtor`
//! 0x61EDF0 / 0x620C50, which only empties the body list `+0x24` into game list `+0x24`, the dead, and never
//! touches `+0x20`). Nobody's position, home `+0x3E/+0x3F`, route or state changes; the residents of a house keep
//! it as their home (now a lot), customers / police / hoods stand on the lot. A save holds no tile lists (the
//! loader puts everyone on the tile of his position, `Entity_load` 0x7126D0), so the file is the original's.
//! Only the gangster who runs the building moves (his release sends him home, `Tile_set_controller(0)`).
//!
//! **Sell the gang's lots** (`--sell-lots X,Y`, Shift+K; run 67 c): the lots 0x557AF0 leaves run by a gang (the
//! gang object as controller) are sold as the week end sells a lot the gang put up for sale (flag 0x200,
//! `City_property_flags_week` 0x6654C0 step 13 -> `Gang_sell_property` 0x6D8E60, `sim::tile_sale`, called, not
//! changed): kind 1 only with the gang object itself as controller; vt `+0xE8` 0x527890 drops the controller
//! (`Tile_set_controller(0)`: presence `+0x6A`, territory, gang bits follow) and the gang's cash `+0x514` and other
//! income `+0x4F8` rise by the land price (0x527530). Then Make park (K) takes the block.
//!
//! **Kinds 6 / 7** (run 67 e; stores / docks and charities): 0x557AF0 cases 6 / 7 (decompile checked): the tile the
//! week passes is the anchor `Tile_anchor` 0x5C4610 finds (door search 0x5C4950 / 0x5C4700 over the look records'
//! door bytes, `sim::path::tile_anchor` on a map with the doors of `locations.dat`); kind 6 marks the anchor and
//! **every** other kind-6 tile of the block, kind 7 only the anchor. The old tiles' destructors (kind 6 vtable
//! 0x77F8B0 slot 0 = 0x52DC70: the item list `+0x44` freed, then `TileBuilding_dtor` 0x5240F0; kind 7 0x77FAC8 slot 0
//! = 0x55FA30: 0x5240F0) leave the people standing there, as for kinds 2 / 3 / 9. The other tiles of a kind-7 building
//! stay kind 7; when one of them has a door it is the next anchor (another removal takes it), else it has no anchor
//! at all (`Tile_anchor` gives (bx + 5, by + 5)) and the original never removes it: such an edit is refused.
//!
//! **The step-8 churches** (run 69 h; the church of a two-block lot, block type 0x44..0x46 of game `+0x2486 + 6k`,
//! tiles (1, 2), (2, 2), (3, 2), only (3, 2) with a door): the original's removal of that church (0x557AF0 case 7
//! after a bombing) takes the door tile, `Tile_set_controller(0)` retires its priest (type 0x18, vtable slot `+8`:
//! life state 3, off the map, game list `+0x24`), and the two door-less tiles stay kind-7 church parts with no
//! anchor. Run 69 h let Remove / Clear block leave them; run 79 i refuses that again, as for any other kind-6 / 7
//! building: the emulated original **stops** on such a city (case `church_remove`, `Week 25.011` `--remove 8,32
//! --clear-block 177,37`, tick 19 764 of its first week): person 0x1B8A's (class 0x12) `Person11_tick` 0x516D27 alarm
//! `Person_alarm_area` 0x5DD630 (radius 1, flags 1, code 9) reaches the door-less part (176, 37); its slot `+0xA8`
//! `TileKind7_controller` 0x55ED70 asks `Tile_anchor` 0x5C4610, which finds no door and gives (bx + 5, by + 5) =
//! (180, 40), a street tile, whose `+0xA8` is no controller method: the call lands at PC = 4 ("Instruction decode
//! failed", stack 0x5DD685 / 0x516D3C). The port answers no controller there and plays on, so the 2000-tick and
//! week-end goldens of that case were draw-exact while the original could not have finished the week. Split
//! (`crate::blocks::split_lot`) still removes such a church first ([`remove_churches_file`]) and then lays the parks
//! over all its tiles (case `church_split`, a whole week draw-exact).
//!
//! **Fronts** (run 67 e): 0x557AF0 never reads an illegal business's front `+0x56`, and the week's 0x6EC950 takes a
//! front that is no kind-3 / 9 building as "no cover" (suspicion `+0x44` from the type's base x 4, the same as a
//! front off the map), so the original carries on when a front is bombed away. Clear block removes the block
//! centre's illegal business first when its front is in the block (a removal the original makes on its own; then the
//! front is an ordinary building), then the rest in the week's order. Remove (X) on a front alone stays refused.

use editor_core::{RemoveSite, SiteContext};
use formats::GameDir;
use sim::building_remove::{remove_destroyed, Removed, FREED_TILE};
use sim::world::{Class, World};

fn tile_at(w: &World, (x, y): (u32, u32)) -> (usize, usize) {
    let bw = w.game.city.blocks_w as usize;
    (((y / 5) as usize) * bw + (x / 5) as usize, ((y % 5) * 5 + x % 5) as usize)
}

/// The door bytes of the look records (`locations.dat` record `+0x0A..+0x0D`), for the kind-6 / 7 anchors.
fn doors(g: &GameDir) -> Result<Vec<[i8; 4]>, String> {
    static DOORS: std::sync::OnceLock<Result<Vec<[i8; 4]>, String>> = std::sync::OnceLock::new();
    DOORS
        .get_or_init(|| {
            let p = "Graphics/Map Graphics/locations.dat";
            let b = g.read(p).map_err(|e| format!("{p}: {e}"))?;
            let loc = formats::locations::parse_locations(&b).map_err(|e| format!("{p}: {e}"))?;
            Ok(loc.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect())
        })
        .clone()
}

/// `Tile_anchor` 0x5C4610 of a kind-6 / 7 tile on `map` (with doors); `None` off the map.
fn anchor67(map: &sim::map::Map, (x, y): (u32, u32)) -> Option<(u32, u32)> {
    let (ax, ay) = sim::path::tile_anchor(map, x as i32, y as i32);
    (ax >= 0 && ay >= 0).then_some((ax as u32, ay as u32))
}

fn file_map(core: &editor_core::City, doors: &[[i8; 4]]) -> sim::map::Map {
    let mut m = sim::map::Map::from_game(&core.raw().game);
    m.doors = doors.to_vec();
    m
}

fn world_map(w: &World, doors: &[[i8; 4]]) -> sim::map::Map {
    let mut m = w.place_map();
    m.doors = doors.to_vec();
    m
}

/// The kind-6 / 7 tiles of the block of `at` that have no anchor in their building (`Tile_anchor` gives no kind-6 / 7
/// tile of the block: the original never removes them). The door-less parts of a step-8 church count too (run 79 i,
/// module docs: the emulated original stops on them).
fn stranded(w: &World, map: &sim::map::Map, at: (u32, u32)) -> Vec<(u32, u32)> {
    let (x0, y0) = (at.0 - at.0 % 5, at.1 - at.1 % 5);
    (0..25u32)
        .map(|k| (x0 + k % 5, y0 + k / 5))
        .filter(|&p| {
            let (bi, k) = tile_at(w, p);
            let kind = w.game.city.blocks[bi].tiles[k].kind;
            matches!(kind, 6 | 7)
                && !anchor67(map, p).is_some_and(|a| {
                    a.0 / 5 == p.0 / 5 && a.1 / 5 == p.1 / 5 && {
                        let (ab, ak) = tile_at(w, a);
                        w.game.city.blocks[ab].tiles[ak].kind == kind
                    }
                })
        })
        .collect()
}

/// The file bytes of `core` with the building at `at` removed, the changed chunk ids and the site.
pub fn remove_file(g: &GameDir, core: &editor_core::City, at: (u32, u32)) -> Result<(Vec<u8>, Vec<u8>, RemoveSite), String> {
    let kind67 = core.tile(at.0, at.1).is_some_and(|t| matches!(t.kind, 6 | 7));
    let doors = if kind67 { doors(g)? } else { Vec::new() };
    let cx = SiteContext { anchor67: if kind67 { anchor67(&file_map(core, &doors), at) } else { None }, centre_goes: false };
    let site = core.remove_site_with(at, cx).map_err(|e| e.to_string())?;
    let s = site.clone();
    let (bytes, changed) = crate::hq::edit_world(g, core, "the removal", move |w| {
        let before = if kind67 { stranded(w, &world_map(w, &doors), s.at) } else { Vec::new() };
        remove_all(w, std::slice::from_ref(&s))?;
        if kind67 {
            let left: Vec<_> = stranded(w, &world_map(w, &doors), s.at).into_iter().filter(|p| !before.contains(p)).collect();
            if !left.is_empty() {
                return Err(format!(
                    "removing the kind-{} building at {:?} leaves its tiles {left:?} without a door tile: the original's removal takes only the anchor and never takes them; not done",
                    s.kind, s.at
                ));
            }
        }
        Ok(())
    })?;
    Ok((bytes, changed, site))
}

/// The step-8 churches of `blocks` that still stand (a kind-7 church tile that is its own door-search anchor), as
/// removal sites; the file bytes with them removed (as [`remove_file`] would, one removal each: the priest retires),
/// `None` when no church stands there (run 69 h, module docs).
pub fn remove_churches_file(g: &GameDir, core: &editor_core::City, blocks: &[(u32, u32)]) -> Result<Option<(Vec<u8>, Vec<(u32, u32)>)>, String> {
    let bw = core.size_blocks().0;
    let churches: Vec<(u32, u32)> = blocks.iter().copied().filter(|b| editor_core::is_church_type(core.raw().game.city.blocks[(b.1 * bw + b.0) as usize].v_64)).collect();
    if churches.is_empty() {
        return Ok(None);
    }
    let doors = doors(g)?;
    let map = file_map(core, &doors);
    let mut sites = Vec::new();
    for b in churches {
        for k in editor_core::CHURCH_TILES {
            let p = (b.0 * 5 + k as u32 % 5, b.1 * 5 + k as u32 / 5);
            if core.tile(p.0, p.1).is_some_and(|t| t.kind == 7) && anchor67(&map, p) == Some(p) {
                let s = core.remove_site_with(p, SiteContext { anchor67: Some(p), centre_goes: false }).map_err(|e| format!("the church of the step-8 lot block ({}, {}): {e}", b.0, b.1))?;
                sites.push(s);
            }
        }
    }
    if sites.is_empty() {
        return Ok(None);
    }
    let at: Vec<(u32, u32)> = sites.iter().map(|s| s.at).collect();
    let (bytes, _) = crate::hq::edit_world(g, core, "the church removal", |w| remove_all(w, &sites))?;
    Ok(Some((bytes, at)))
}

/// The file bytes of `core` with every building of the block of `at` removed (refused when one of them cannot go),
/// the changed chunk ids and the removed buildings' anchors.
pub fn clear_block_file(g: &GameDir, core: &editor_core::City, at: (u32, u32)) -> Result<(Vec<u8>, Vec<u8>, Vec<(u32, u32)>), String> {
    let (x0, y0) = (at.0 - at.0 % 5, at.1 - at.1 % 5);
    let kind67 = (0..25u32).any(|k| core.tile(x0 + k % 5, y0 + k / 5).is_some_and(|t| matches!(t.kind, 6 | 7)));
    let doors = if kind67 { doors(g)? } else { Vec::new() };
    let map = kind67.then(|| file_map(core, &doors));
    let a67 = |p: (u32, u32)| map.as_ref().and_then(|m| anchor67(m, p));
    let (anchors, why) = core.block_buildings_with(at, &a67);
    if let Some(why) = why {
        return Err(format!("block ({}, {}): {why}", at.0 / 5, at.1 / 5));
    }
    if anchors.is_empty() {
        return Err(format!("block ({}, {}) has no building to remove", at.0 / 5, at.1 / 5));
    }
    let centre = (x0 + 2, y0 + 2);
    // the centre's illegal business goes first when its front is a building of the block (module docs)
    let centre_first = anchors.iter().any(|&a| core.front_of(a) == Some(centre));
    let cx = |a: (u32, u32)| SiteContext { anchor67: a67(a), centre_goes: centre_first };
    let mut sites: Vec<RemoveSite> = anchors.iter().map(|&a| core.remove_site_with(a, cx(a)).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    // the week's order: pointer slots (x-major) of the block
    sites.sort_by_key(|s| (!(centre_first && s.at == centre), s.at.0 % 5, s.at.1 % 5));
    let mut gone: Vec<(u32, u32)> = sites.iter().map(|s| s.at).collect();
    let (bytes, changed) = crate::hq::edit_world(g, core, "the block clearing", |w| {
        remove_all(w, &sites)?;
        // kind 7: the building's next door tile is its new anchor; each is removed in turn (one removal each, the
        // week's order); tiles without a door anywhere stay kind 7 in the original: refused
        while kind67 {
            let m = world_map(w, &doors);
            let next: Vec<(u32, u32)> = (0..25u32)
                .map(|k| (x0 + k % 5, y0 + k / 5))
                .filter(|&p| {
                    let (bi, k) = tile_at(w, p);
                    matches!(w.game.city.blocks[bi].tiles[k].kind, 6 | 7) && anchor67(&m, p) == Some(p)
                })
                .collect();
            let Some(&p) = next.iter().min_by_key(|p| (p.0 % 5, p.1 % 5)) else { break };
            // the tile itself is unchanged since the file: its checks are the file's
            let s = core.remove_site_with(p, SiteContext { anchor67: Some(p), centre_goes: true }).map_err(|e| e.to_string())?;
            remove_all(w, std::slice::from_ref(&s))?;
            gone.push(p);
        }
        let left = if kind67 { stranded(w, &world_map(w, &doors), at) } else { Vec::new() };
        if !left.is_empty() {
            return Err(format!(
                "block ({}, {}): the kind-6 / 7 tiles {left:?} have no door tile left: the original's removal never takes them; not done",
                at.0 / 5,
                at.1 / 5
            ));
        }
        Ok(())
    })?;
    Ok((bytes, changed, gone))
}

/// The removals on the World, in order (see the module docs), with the tally counts and territory planes kept.
pub fn remove_all(w: &mut World, sites: &[RemoveSite]) -> Result<(), String> {
    let mut touched: Vec<usize> = Vec::new();
    for s in sites {
        let t = tile_at(w, s.at);
        let (c, o) = w.tile_links.find(t.0, t.1).map_or((sim::world::Ref::Null, sim::world::Ref::Null), |l| (l.f_2c, l.f_30));
        touched.extend([crate::owner::gang_slot(w, c), crate::owner::gang_slot(w, o)].into_iter().flatten());
    }
    touched.sort_unstable();
    touched.dedup();
    let freed = |w: &World| w.gangs.iter().map(|g| g.tiles.tiles_21c.iter().filter(|p| **p == FREED_TILE).count()).sum::<usize>();
    let freed0 = freed(w);
    let derived = crate::owner::Derived::before(w);
    for s in sites {
        let (bi, k) = tile_at(w, s.at);
        match remove_destroyed(w, bi, k) {
            Removed::Done(n) if n == s.tiles.len() => {}
            r => return Err(format!("the building at {:?}: the removal gave {r:?} for {} tiles", s.at, s.tiles.len())),
        }
    }
    if freed(w) != freed0 {
        return Err("the removal left a freed tile in a gang's owner list (bug GX12); not done".into());
    }
    derived.after(w, &touched);
    Ok(())
}

/// The file bytes of `core` with every kind-1 lot of the block of `at` that a gang object runs sold to the city as
/// the week end sells it (module docs), the changed chunk ids and the sold lots with their prices.
pub fn sell_lots_file(g: &GameDir, core: &editor_core::City, at: (u32, u32)) -> Result<(Vec<u8>, Vec<u8>, Vec<((u32, u32), i32)>), String> {
    let (w0, h0) = core.size_tiles();
    if at.0 >= w0 || at.1 >= h0 {
        return Err(format!("{at:?} is off the map"));
    }
    let mut sold = Vec::new();
    let (bytes, changed) = crate::hq::edit_world(g, core, "the lot sale", |w| {
        sold = sell_lots(w, at)?;
        Ok(())
    })?;
    Ok((bytes, changed, sold))
}

/// The lots of the block of `at` run by a gang object, in the week end's order (y outer, x inner), as
/// `(tile, gang object)`; and the lots a gang's man runs (not sold by `Gang_sell_property`).
fn gang_lots(w: &World, at: (u32, u32)) -> (Vec<((u32, u32), sim::world::ObjId)>, Vec<(u32, u32)>) {
    let (x0, y0) = (at.0 - at.0 % 5, at.1 - at.1 % 5);
    let (mut lots, mut men) = (Vec::new(), Vec::new());
    for y in y0..y0 + 5 {
        for x in x0..x0 + 5 {
            let (bi, k) = tile_at(w, (x, y));
            let t = &w.game.city.blocks[bi].tiles[k];
            if t.kind != 1 || t.base.b_7 != 1 {
                continue;
            }
            match w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj()) {
                Some(c) if w.obj(c).class == Class::Gang => lots.push(((x, y), c)),
                Some(c) if crate::owner::gang_slot(w, sim::world::Ref::To(c)).is_some() => men.push((x, y)),
                _ => {}
            }
        }
    }
    (lots, men)
}

/// The lot sale on the World (module docs); refused when the block has no lot a gang object runs.
pub fn sell_lots(w: &mut World, at: (u32, u32)) -> Result<Vec<((u32, u32), i32)>, String> {
    let (lots, men) = gang_lots(w, at);
    if lots.is_empty() {
        let more = if men.is_empty() { String::new() } else { format!(" (lots run by a gang's man, which the gang's sale does not take: {men:?})") };
        return Err(format!("block ({}, {}) has no lot run by a gang{more}", at.0 / 5, at.1 / 5));
    }
    let mut touched: Vec<usize> = lots.iter().filter_map(|&(_, c)| crate::owner::gang_slot(w, sim::world::Ref::To(c))).collect();
    touched.sort_unstable();
    touched.dedup();
    let derived = crate::owner::Derived::before(w);
    let mut out = Vec::new();
    for (p, gang) in lots {
        let (bi, k) = tile_at(w, p);
        match sim::tile_sale::gang_sell_property(w, gang, bi, k) {
            sim::tile_sale::Sale::Sold(v) => out.push((p, v)),
            sim::tile_sale::Sale::NotSold => return Err(format!("{p:?}: the gang's sale does not take this lot")),
        }
    }
    derived.after(w, &touched);
    Ok(out)
}

/// `--remove X,Y` / `--clear-block X,Y` / `--sell-lots X,Y`.
pub fn parse(opt: &str, s: &str) -> Result<(u32, u32), String> {
    let bad = || format!("{opt} {s:?}: expected X,Y");
    let (x, y) = s.split_once(',').ok_or_else(bad)?;
    Ok((x.trim().parse().map_err(|_| bad())?, y.trim().parse().map_err(|_| bad())?))
}

/// `--clear-survey`: every building block of the city (block type of houses, industry or businesses with buildings
/// in it) tried with Clear block, then Sell the gang's lots (when the block has any), then Make park with the nearest
/// park block's layout; a count per outcome (docs/map_editor.md §11).
pub fn survey(g: &GameDir, core: &editor_core::City) -> String {
    use std::collections::BTreeMap;
    let (bw, bh) = core.size_blocks();
    let parks = core.park_templates();
    let tables = match formats::tables::Tables::load(g) {
        Ok(t) => t,
        Err(e) => return format!("the game's tables: {e}"),
    };
    let mut why: BTreeMap<String, usize> = BTreeMap::new();
    // the reason without numbers and positions, so equal reasons count together
    let norm = |e: &str| -> String {
        let e = e.strip_prefix("edit refused: ").unwrap_or(e);
        let mut out = String::new();
        let mut depth = 0;
        for ch in e.chars() {
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ if depth > 0 => {}
                c if c.is_ascii_digit() => {
                    if !out.ends_with('#') {
                        out.push('#')
                    }
                }
                c => out.push(c),
            }
        }
        out.chars().take(90).collect()
    };
    let mut examples: Vec<(u32, u32)> = Vec::new();
    let (mut blocks, mut cleared, mut sold, mut parked, mut parked_inner) = (0, 0, 0, 0, 0);
    let mut people_left = 0usize;
    for by in 0..bh {
        for bx in 0..bw {
            let at = (bx * 5 + 2, by * 5 + 2);
            let (anchors, map_why) = core.block_buildings(at);
            if anchors.is_empty() && map_why.is_none() {
                continue;
            }
            blocks += 1;
            let (bytes, _, _) = match clear_block_file(g, core, at) {
                Ok(r) => r,
                Err(e) => {
                    *why.entry(format!("clear: {}", norm(&e))).or_default() += 1;
                    continue;
                }
            };
            cleared += 1;
            let mut c = match editor_core::City::from_bytes(&bytes) {
                Ok(c) => c,
                Err(e) => return format!("block ({bx}, {by}): the cleared file does not load: {e}"),
            };
            let mut was_sold = false;
            match sell_lots_file(g, &c, at) {
                Ok((b, _, _)) => {
                    sold += 1;
                    was_sold = true;
                    c = match editor_core::City::from_bytes(&b) {
                        Ok(c) => c,
                        Err(e) => return format!("block ({bx}, {by}): the sold file does not load: {e}"),
                    };
                }
                Err(e) if e.contains("no lot run by a gang") && !e.contains("gang's man") => {}
                Err(e) => *why.entry(format!("sell: {}", norm(&e))).or_default() += 1,
            }
            let me = (bx, by);
            let d = |b: &(u32, u32)| b.0.abs_diff(me.0) + b.1.abs_diff(me.1);
            let Some(t) = parks.iter().copied().filter(|b| *b != me).min_by_key(d) else { continue };
            if let Err(e) = c.check_park(at, (t.0 * 5 + 2, t.1 * 5 + 2)) {
                *why.entry(format!("park: {}", norm(&e.to_string()))).or_default() += 1;
                continue;
            }
            let w = World::from_save(c.raw().clone(), tables.clone());
            let on = |inner: bool| {
                (0..25u32)
                    .filter(|k| !inner || (1..4).contains(&(k % 5)) && (1..4).contains(&(k / 5)))
                    .map(|k| crate::blocks::standing(&w, bx * 5 + k % 5, by * 5 + k / 5))
                    .sum::<usize>()
            };
            let (all, inner) = (on(false), on(true));
            people_left += inner;
            if inner == 0 {
                parked_inner += 1;
                if was_sold && examples.len() < 8 {
                    examples.push(me);
                }
            } else {
                *why.entry("park: people stand on an inner tile".into()).or_default() += 1;
            }
            if all == 0 {
                parked += 1;
            }
        }
    }
    let mut s = format!(
        "{blocks} building blocks: {cleared} cleared, {sold} of them with gang lots sold, {parked_inner} become parks (nobody on the inner 3 x 3), {parked} with nobody on the whole block\n"
    );
    s += &format!("people standing on the inner tiles of cleared blocks that pass the park's map checks: {people_left}\n");
    s += &format!("blocks with gang lots sold that become parks (first 8): {examples:?}
");
    for (k, n) in why {
        s += &format!("{n:5}  {k}\n");
    }
    s
}
