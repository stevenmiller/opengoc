// SPDX-License-Identifier: GPL-3.0-or-later
//! The runtime overlays of the City Plan (0x4EE5B0 view flags): Security 0x80 / Hostility 0x200 / Crime Hot Spots
//! 0x400 (block values from `sim::plan_overlay`, colour index into the 8-entry table of `plan::OVERLAY_COLOURS`),
//! Lieutenant's Area 8 (palette 0xFF), Controlled Businesses 0x20 and Building Types 0x100 (palette 8), Recent
//! Events 0x40 (dot sprites) and the exact Territory edges (0x800, edge bytes `G+0x988..` from 0x5C3C80).
//!
//! The panel state the original keeps in the plan window (the selected lieutenant `+0x1A4`, the business-type list
//! 0x5445F0 and the mode buttons 0x544620) is a process-wide setting here: [`set_filter`], [`set_mode`],
//! [`set_lieutenant`] (keys `,` `.` `;` `'` and `--biz-type` / `--biz-mode` / `--lieutenant`). While the map legend
//! (legend.rs, run 32 H) is open, its selected row and mode set the filter and mode every frame.

use crate::plan::Overlay;
use sim::plan_overlay::BlockOverlay;
use sim::world::{Class, ObjData, ObjId, World};
use std::cell::Cell;

// Per thread (run 35 L): the game sets and reads them on its main thread; unit tests running in parallel (the
// legend's, the lieutenant map's) no longer see each other's choices.
thread_local! {
    static FILTER: Cell<i32> = const { Cell::new(-1) };
    static MODE: Cell<i32> = const { Cell::new(0) };
    static LIEUT: Cell<usize> = const { Cell::new(0) };
}

/// The lieutenant picked for Lieutenant's Area, as last set (rival_view.rs puts it back).
pub fn lieut() -> usize {
    LIEUT.with(Cell::get)
}

/// The business-type index the Controlled Businesses / Building Types overlays look for (-1 = all / none).
pub fn filter() -> i32 {
    FILTER.with(Cell::get)
}

pub fn set_filter(v: i32) {
    FILTER.with(|c| c.set(v));
}

/// Controlled Businesses mode (0x544620): 0 all, 1 controlled only, 2 owned only.
pub fn mode() -> u8 {
    MODE.with(Cell::get).clamp(0, 2) as u8
}

pub fn set_mode(v: u8) {
    MODE.with(|c| c.set(i32::from(v % 3)));
}

pub fn set_lieutenant(i: usize) {
    LIEUT.with(|c| c.set(i));
}

/// Number of business types (`G+0x998`), for stepping the filter.
fn type_count(w: &World) -> i32 {
    w.game.economy.total as i32 + 16
}

/// Step the filter: -1 (all) -> 0 -> 1 ... -> last -> -1.
#[allow(dead_code)] // no key since run 35 E (`,` `.` are the speed keys; the legend sets the filter)
pub fn step_filter(w: &World, d: i32) {
    let n = type_count(w) + 1;
    set_filter((filter() + 1 + d).rem_euclid(n) - 1);
}

/// The entries of the plan window's lieutenant drop-down (window type 3, 0x7006F0): the gang object's list
/// `+0xFC` (`t1f_a`) in list order, "%s '%s'" per entry; the overlay reads entry `+0x11C[selection +0x148]`
/// (0x700B30) into the view's `+0x1A4` and tests its grid `+0x164` (0x4EE5B0 with 0x411D30).
/// `LieutenantList_fill` 0x7006F0 lists every entry of `+0xFC` with no life-state test: a lieutenant who died in
/// the street (`Lieutenant_die` 0x496FF0: life state 2, still on `+0xFC`) stays listed until the lieutenant week
/// 0x48E140 takes him off; the organiser's Kill (0x6D8360, vt `+8`) detaches at once. Dead entries also count in
/// [`paint_area`]'s "other lieutenants" grid (run 49 f7).
pub fn lieutenants(w: &World, slot: usize) -> Vec<ObjId> {
    let Some(g) = w.gangs.get(slot).map(|g| g.boss) else { return Vec::new() };
    w.obj(g).child_list("t1f_a").iter().copied().filter(|&id| w.obj(id).class == Class::T1F && !w.removed.contains(&id)).collect()
}

/// The selected lieutenant of the drop-down (view `+0x1A4`), if any.
pub fn selected_lieutenant(w: &World) -> Option<ObjId> {
    let ls = lieutenants(w, usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1)));
    ls.get(lieut() % ls.len().max(1)).copied()
}

/// Painting the Lieutenant's Area (`0x4ED4F0`, on the release of the City Plan's drag rectangle while view flag 8
/// is on): the blocks `bx0..=bx1` x `by0..=by1` (clamped to the map, rectangle `+0x178..+0x184` >> 5) are
/// **toggled** in the selected lieutenant's grid `+0x164` (`BitGrid_toggle` 0x412180, an XOR) when no other
/// lieutenant of the gang list `+0xFC` has them (their grids OR-ed into a temporary grid, `0x4122E0`) and the
/// player's gang is present in the block (block `+0x6A + G+0x505` != 0). So dragging over painted blocks clears
/// them again; the weekly `sim::week::trim_lieutenant_areas` (0x6D1335) drops blocks the gang has left. Returns
/// the number of blocks toggled.
pub fn paint_area(w: &mut World, lt: ObjId, bx0: i32, by0: i32, bx1: i32, by1: i32) -> usize {
    let slot = usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1));
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let others: Vec<ObjId> = lieutenants(w, slot).into_iter().filter(|&l| l != lt).collect();
    let taken = |w: &World, x: i32, y: i32| {
        others.iter().any(|&l| match &w.obj(l).data {
            ObjData::T1F(p) => sim::territory::bit(&p.grid, x, y),
            _ => false,
        })
    };
    let (x0, x1) = (bx0.min(bw - 1).max(0), bx1.min(bw - 1).max(0));
    let (y0, y1) = (by0.min(bh - 1).max(0), by1.min(bh - 1).max(0));
    let mut cells = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let present = w.game.city.blocks.get((y * bw + x) as usize).is_some_and(|b| b.v_6a[slot & 3] != 0);
            if present && !taken(w, x, y) {
                cells.push((x, y));
            }
        }
    }
    let ObjData::T1F(p) = &mut w.obj_mut(lt).data else { return 0 };
    let g = &mut p.grid;
    let mut n = 0;
    for (x, y) in cells {
        if x < g.w as i32 && y < g.h as i32 {
            let i = (y * g.w as i32 + x) as usize;
            if let Some(b) = g.data.get_mut(i >> 3) {
                *b ^= 0x80 >> (i & 7);
                n += 1;
            }
        }
    }
    n
}

/// Step the selected lieutenant.
pub fn step_lieutenant(w: &World, d: i32) {
    let n = lieutenants(w, usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1))).len().max(1) as i32;
    set_lieutenant((lieut() as i32 + d).rem_euclid(n) as usize);
}

fn is_blocky(overlay: Overlay) -> bool {
    matches!(overlay, Overlay::Security | Overlay::Hostility | Overlay::Crime | Overlay::ControlledBusinesses | Overlay::BuildingTypes)
}

/// The overlays of a view's flags as block colours, in the order the draws test them (`CityPlanView_draw` 0x4EE5B0
/// per block, `RooftopView_draw` 0x756FE0 per tile): Lieutenant's Area (palette 0xFF) first, then the layers 4 /
/// 2 / 0x1000 (the callers'), then Controlled Businesses, Building Types (palette 8), Land Value, Security,
/// Hostility, Crime Hot Spots (the 8-colour table) and last layer 1. The first that applies colours the block /
/// tile; the exclusions of [`crate::plan::Overlays::set`] leave at most one of the last four and one of the first
/// two on, so the chain only decides between groups (e.g. a controlled business over its block's land value).
pub struct Chain {
    lt: Option<Vec<Option<u8>>>,
    /// (overlay, colour of every block) in chain order.
    rest: Vec<(Overlay, Vec<Option<u8>>)>,
}

impl Chain {
    /// The colours for `flags` (the blocks' values computed once).
    pub fn new(w: &World, flags: crate::plan::Overlays, table: &[u8; 8]) -> Chain {
        let lt = if flags.has(Overlay::LieutenantArea) { block_colours(w, Overlay::LieutenantArea, table) } else { None };
        const ORDER: [Overlay; 6] = [Overlay::ControlledBusinesses, Overlay::BuildingTypes, Overlay::LandValue, Overlay::Security, Overlay::Hostility, Overlay::Crime];
        let on: Vec<Overlay> = ORDER.into_iter().filter(|&o| flags.has(o)).collect();
        let slot = usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1));
        let blocks = on.iter().any(|&o| is_blocky(o)).then(|| sim::plan_overlay::blocks(w, slot));
        let (f, m) = (filter(), mode());
        let rest = on
            .into_iter()
            .map(|o| {
                let v: Vec<Option<u8>> = match (o, &blocks) {
                    (Overlay::LandValue, _) => w.game.city.blocks.iter().map(|b| Some(table[usize::from(b.b_68 >> 5)])).collect(),
                    (_, Some(bs)) => bs.iter().map(|b| block_colour(o, b, table, f, m)).collect(),
                    _ => Vec::new(),
                };
                (o, v)
            })
            .collect();
        Chain { lt, rest }
    }

    /// The overlay is one of the chain's.
    pub fn has(&self, o: Overlay) -> bool {
        self.rest.iter().any(|(x, _)| *x == o)
    }

    /// Lieutenant's Area's colour of block `bi` (the selected lieutenant's grid).
    pub fn lt(&self, bi: usize) -> Option<u8> {
        self.lt.as_ref().and_then(|v| v.get(bi).copied().flatten())
    }

    /// The first colour of Controlled Businesses .. Crime Hot Spots for block `bi` among the overlays `ok` admits
    /// (the draws' kind / block-type tests).
    pub fn rest(&self, bi: usize, ok: impl Fn(Overlay) -> bool) -> Option<u8> {
        self.rest.iter().filter(|(o, _)| ok(*o)).find_map(|(_, v)| v.get(bi).copied().flatten())
    }
}

/// One block's colour of a value overlay (Security, Hostility, Crime, Controlled Businesses, Building Types).
fn block_colour(overlay: Overlay, b: &BlockOverlay, table: &[u8; 8], f: i32, m: u8) -> Option<u8> {
    match overlay {
        Overlay::Security => (b.security != 0xFF).then(|| table[usize::from(b.security >> 1) & 7]),
        Overlay::Hostility => b.known.then(|| table[usize::from(b.hostility >> 5)]),
        Overlay::Crime => (b.hot != 0).then(|| table[usize::from(b.crime >> 5)]),
        Overlay::ControlledBusinesses => sim::plan_overlay::controlled_hit(&b.tiles, m, f).then_some(8),
        Overlay::BuildingTypes => sim::plan_overlay::building_types_hit(&b.tiles, f).then_some(8),
        _ => None,
    }
}

/// Palette colour of every block's overlay tile (None = the block keeps its map tile), for the overlays that
/// replace tiles by `EcoOverlay.tyl` over a colour. `None` for the others (Land Value and Territory are drawn by
/// `plan.rs`, Recent Events by [`events`]).
pub fn block_colours(w: &World, overlay: Overlay, table: &[u8; 8]) -> Option<Vec<Option<u8>>> {
    let slot = usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1));
    if overlay == Overlay::LieutenantArea {
        let ls = lieutenants(w, slot);
        let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
        let grid = ls.get(lieut() % ls.len().max(1)).and_then(|&l| match &w.obj(l).data {
            ObjData::T1F(p) => Some(&p.grid),
            _ => None,
        });
        // 0x4EE5B0: a block whose bit (0x411D30) is set gets palette 0xFF
        return Some((0..bw * bh).map(|i| grid.filter(|g| sim::territory::bit(g, i % bw, i / bw)).map(|_| 0xFF)).collect());
    }
    if !is_blocky(overlay) {
        return None;
    }
    let (f, m) = (filter(), mode());
    Some(sim::plan_overlay::blocks(w, slot).iter().map(|b: &BlockOverlay| block_colour(overlay, b, table, f, m)).collect())
}

/// Territory edge bytes per gang plane (`G+0x988 + 4g`): north 1, south 2, west 4, east 8, corners NW 0x10, SW 0x20,
/// NE 0x40, SE 0x80. Computed from the world like 0x5C3C80 does (exact against the saved maps).
/// (Fan, run 82 aa: one plane per gang column, `World::gang_bytes`: the original's four in a game of up to four
/// gangs; a plane the simulation does not compute is empty.)
pub fn edge_planes(w: &World) -> Vec<Vec<u8>> {
    let v = sim::plan_overlay::blocks(w, usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1)));
    (0..w.gang_bytes()).map(|g| v.iter().map(|b| b.edges.get(g).copied().unwrap_or(0)).collect()).collect()
}

/// The gang colours of the four planes (`G+0x214 + g` through the table 0xBC 0x08 0x7B 0xD1). Run 49 f5: game
/// `+0x214..+0x217` is saved (chunk 6, `World::values::g_214`) and written for single player too by 0x46B7C0 before
/// the new city (`sim::new_city::build::gang_colours`), so the port reads the saved byte (as `message_log`).
pub fn plane_colour(w: &World, g: usize, table: &[u8; 4]) -> u8 {
    table[usize::from(w.values.g_214[g & 3] & 3)]
}

/// The RGB of plane `g` ([`plane_colour`] through `rgb`); in a Fan game of more than four gangs the gang's own
/// colour slot, 4..7 remapped from the red entry (run 82 aa, crate::gang_colour).
pub fn plane_rgb(w: &World, g: usize, table: &[u8; 4], rgb: &[u32; 256]) -> u32 {
    if w.gang_bytes() == sim::gang_slots::ORIGINAL_GANGS {
        return rgb[usize::from(plane_colour(w, g, table))];
    }
    crate::gang_colour::ink_rgb(rgb, table, crate::gang_colour::slot(w, g))
}

/// The segments (x, y, w, h in block pixels, 32 x 32) of one plane's edge byte.
pub fn edge_rects(bits: u8) -> Vec<(u8, (i32, i32, i32, i32))> {
    const W: i32 = 2;
    const B: i32 = 32;
    [
        (0x01u8, (0, 0, B, W)),
        (0x02, (0, B - W, B, W)),
        (0x04, (0, 0, W, B)),
        (0x08, (B - W, 0, W, B)),
        (0x10, (0, 0, W, W)),
        (0x20, (0, B - W, W, W)),
        (0x40, (B - W, 0, W, W)),
        (0x80, (B - W, B - W, W, W)),
    ]
    .into_iter()
    .filter(|(m, _)| bits & m != 0)
    .collect()
}

/// Recent Events: the sprite index of a block (the last event tile wins, as every tile draws at the same spot):
/// tile `+8` bit 1 -> 7, bit 0 -> 6, bit 2 -> 5, bit 6 -> 4 (`Headquarters.spr`, `Sprite_draw` 0x6A0820). The tiles
/// in the block's pointer-slot order, column by column (`CityPlanView_draw` 0x4EE5B0 at 0x4EFB84 walks the 25
/// pointers; run 34 AA: it was row by row, so another tile could win).
pub fn events(b: &formats::save::city::Block) -> Option<usize> {
    let mut out = None;
    for t in (0..25).filter_map(|slot| b.tiles.get(sim::block_lots::tile_of(slot))) {
        let v = t.base.b_8;
        let s = if v & 2 != 0 {
            7
        } else if v & 1 != 0 {
            6
        } else if v & 4 != 0 {
            5
        } else if v & 0x40 != 0 {
            4
        } else {
            continue;
        };
        out = Some(s);
    }
    out
}

/// The Territory overlay's gang phase (view `+0x198`, 0..3, +1 every 500 ms).
pub fn phase() -> usize {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    // (% 8: the Fan planes of gangs 4..7 take their turn too, run 82 aa; with four planes the same order)
    (START.get_or_init(std::time::Instant::now).elapsed().as_millis() / 500 % 8) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drop-down list (gang `+0xFC`) holds the same lieutenants as the owner-chain search, and the first
    /// one's grid marks blocks on a shipped save (skips without an install).
    #[test]
    fn lieutenant_list_and_grid() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let w = &s.world;
        let slot = usize::from(w.values.g_505).min(w.gangs.len() - 1);
        let ls = lieutenants(w, slot);
        let mut chain: Vec<ObjId> = (0..w.objects.len() as u32)
            .map(ObjId)
            .filter(|&id| w.obj(id).class == Class::T1F && !w.removed.contains(&id) && !matches!(w.obj(id).data.life_state(), Some(2 | 3)) && crate::plan::gang_of(w, id) == Some(slot))
            .collect();
        let mut sorted = ls.clone();
        sorted.sort();
        chain.sort();
        println!("slot {slot}: list {ls:?}, owner chain {chain:?}");
        assert!(!ls.is_empty());
        let t = [0u8; 8];
        let marked: Vec<usize> = (0..ls.len())
            .map(|i| {
                set_lieutenant(i);
                block_colours(w, Overlay::LieutenantArea, &t).unwrap().iter().filter(|c| c.is_some()).count()
            })
            .collect();
        set_lieutenant(0);
        println!("blocks per lieutenant: {marked:?}");
        // Grids of every lieutenant of every gang (the AI ones too).
        let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
        let all: Vec<(usize, usize)> = (0..w.gangs.len())
            .flat_map(|g| lieutenants(w, g).into_iter().map(move |l| (g, l)))
            .map(|(g, l)| match &w.obj(l).data {
                ObjData::T1F(p) => (g, (0..bw * bh).filter(|&i| sim::territory::bit(&p.grid, i % bw, i / bw)).count()),
                _ => (g, 0),
            })
            .collect();
        println!("(gang, blocks) of all lieutenants: {all:?}");
        // 0x4ED4F0 on the whole map: the first lieutenant gets every block the gang is present in; a second one
        // then gets none of them.
        let mut w2 = s.world.clone();
        let present = w2.game.city.blocks.iter().filter(|b| b.v_6a[slot] != 0).count();
        let n = paint_area(&mut w2, ls[0], -5, -5, 999, 999);
        println!("painted {n} of {present} blocks with the gang present");
        assert_eq!(n, present);
        set_lieutenant(0);
        assert_eq!(block_colours(&w2, Overlay::LieutenantArea, &t).unwrap().iter().filter(|c| c.is_some()).count(), present);
        if ls.len() > 1 {
            assert_eq!(paint_area(&mut w2, ls[1], 0, 0, 999, 999), 0);
        }
        // The weekly trim keeps every painted block (all have the gang present).
        assert_eq!(sim::week::trim_lieutenant_areas(&mut w2, slot), 0);
        // A second drag over the same blocks toggles them off again (0x412180 is an XOR).
        assert_eq!(paint_area(&mut w2, ls[0], 0, 0, 999, 999), present);
        assert_eq!(block_colours(&w2, Overlay::LieutenantArea, &t).unwrap().iter().filter(|c| c.is_some()).count(), 0);
        // A painted block the gang is not present in (set by hand) is dropped by the weekly trim.
        let k = w2.game.city.blocks.iter().position(|b| b.v_6a[slot] == 0).unwrap();
        if let ObjData::T1F(p) = &mut w2.obj_mut(ls[0]).data {
            p.grid.data[k >> 3] |= 0x80 >> (k & 7);
        }
        assert_eq!(sim::week::trim_lieutenant_areas(&mut w2, slot), 1);
        // Every shipped save: set bits in the lieutenants' grids.
        if let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Ok(s) = crate::session::Session::load(&g, &name) else { continue };
                let n: u32 = s.world.objects.iter().map(|o| match &o.data {
                    ObjData::T1F(p) => p.grid.data.iter().map(|b| b.count_ones()).sum(),
                    _ => 0,
                }).sum();
                println!("{name}: grid bits {n}");
            }
        }
        assert_eq!(sorted, chain);
    }

    #[test]
    fn edge_segments() {
        assert_eq!(edge_rects(0).len(), 0);
        assert_eq!(edge_rects(0xFF).len(), 8);
        assert_eq!(edge_rects(1), vec![(1, (0, 0, 32, 2))]);
    }

    /// Recent Events: the block's tiles in pointer-slot order (column by column), the last event tile wins: with
    /// (1, 0) bit 1 (frame 7) and (0, 1) bit 0 (frame 6), (1, 0) is drawn last (row by row it would be (0, 1)).
    #[test]
    fn events_slot_order() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        if !g.has_executable() {
            return;
        }
        let Some(s) = crate::testdata::session(&g, "Week 25.011") else { return; };
        let mut b = s.world.game.city.blocks[0].clone();
        for t in &mut b.tiles {
            t.base.b_8 = 0;
        }
        // file index = (y % 5) * 5 + x % 5
        b.tiles[1].base.b_8 = 2;
        b.tiles[5].base.b_8 = 1;
        assert_eq!(events(&b), Some(7));
        b.tiles[1].base.b_8 = 0;
        assert_eq!(events(&b), Some(6));
    }
}
