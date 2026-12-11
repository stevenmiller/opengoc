// SPDX-License-Identifier: GPL-3.0-or-later
//! `Building_remove_destroyed` 0x557AF0 (`this` = block, arg = anchor tile; helper run12 "build" kinds 3 / 9,
//! run13 "remove" kinds 2 / 6 / 7) and the weekly caller `Block_tiles_week` 0x557A40: a closed / destroyed
//! building is replaced by plain kind-1 `TileBuilding` tiles. Any other kind (1, 4, 5, 8, 10) is the switch's
//! default case: nothing happens ([`Removed::Unchanged`]).
//!
//! Per kind (decompile `re/notes/decomp/Building_remove_destroyed.c`):
//! 1. `gang` = the gang of the anchor's controller (vt `+0xA8`) when that is a gangster (class 0x1C); only then is
//!    the building unlinked from the gang's list: kind 2 `+0x1FC`, kinds 3 / 9 `+0x1DC` and `+0x21C`, kind 6
//!    `+0x23C`, kind 7 `+0x25C` (inline unlink, then vt `+0xF0` = 0x6ED390 / 0x6277B0 / 0x52C960 / 0x55EDF0, the
//!    same unlink again).
//! 2. Economics record `i32 +0x64` ("NP"): < 0x60 -> 0x20, else -0x40. Kind 2: illegal record of type `+0x54`
//!    (game `+0xA2C + 0x84 t`, field `+0x6C`); kind 3: business type `+0x44`; kind 6: group slot 3 (game
//!    `+0x9C8`); kind 7: group slot 5 (`+0x9D0`) + charity type (`+0x44`, 0x404237); kind 9: group slot 7.
//! 3. Marked tiles: kinds 2 / 7 only the anchor; kinds 3 / 9 the anchor and every kind-3 / 9 tile whose anchor
//!    (vt `+0x11C`) is it; kind 6 the anchor and **every** other kind-6 tile of the block (each also unlinked from
//!    the gang's `+0x23C` with 0x52DD10, `ecx` = gang `+0x23C`).
//! 4. `owner` = the controller read again after step 2: a gangster -> his gang, a gang (0x1E) -> itself, else none.
//!    `0x668350`(x, y) per marked tile (pointer-slot order, before step 5): the newspaper's text record of the
//!    building (game list `+0x25EC`, [`crate::news::add_text_record`]; run 34 H).
//! 5. Each marked tile in pointer-slot order (`(x % 5) * 5 + y % 5`), the anchor last, becomes a new
//!    `TileBuilding` (0x523FD0, vt `+4` = 0x524660: `Tile_plain_look` 0x61F760 = **3 game draws**, kind 1, closed
//!    bit) that copies the old tile (0x527A40), then vt `+0x8C(0x100)` (`BuildingTile_set_flags` 0x5275B0: `+0x38` bits
//!    3..13 = 0x100, the file's `bits_38_b`; the shut-down flag 0x80 of that field goes),
//!    vt `+0xD8(1)` (closed bit), controller = `owner` (vt `+0xAC`), parts only: `+0x35` = the anchor's `+0x35`;
//!    vt `+0xBC(4)`: `+0x34` = 4.

use crate::world::{Class, ObjId, World};
use formats::save::city::{Building, TileBody};

/// A gang owner-list (`+0x21C`) entry whose tile [`remove_destroyed`] freed while the list still held it (run 47 K).
/// The original keeps the freed pointer: it stays in the count and the order (a gang split's share, 0x6D1410), never
/// equals a live tile (a later building at the same place is added again, removed by itself, not "the player's" in
/// the building window), a walk that calls its virtuals (the split's `+0xB4`) reads freed memory (undefined; the port
/// skips it), and a save writes the freed block's bytes `+4` / `+5` (heap links; the port writes 255, 255 (0xFFFF in memory and in the Fan V2 layout), off the
/// map), which the loader's kind filter drops (`World::gang_tile_lists_load`). Bug GX12 (docs/BUGS.md).
pub const FREED_TILE: [u16; 2] = [0xFFFF, 0xFFFF];

/// GX12 (docs/BUGS.md): the freed tile leaves the owner list instead (default off; set once at start-up).
static FIX_GX12: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX12 fix used by [`remove_destroyed`].
pub fn set_fix_gx12(on: bool) {
    FIX_GX12.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Result of [`remove_destroyed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removed {
    /// The building was replaced; the number of new kind-1 tiles.
    Done(usize),
    /// Kind 0 / 1 / 4 / 5 / 8 / 10 / > 10: the switch's default case, nothing changes (as the original).
    Unchanged,
}

fn building_of(b: &TileBody) -> Option<Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(*building)
        }
        _ => None,
    }
}

fn ctrl(w: &World, bi: usize, k: usize) -> Option<ObjId> {
    w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj())
}

fn np(v: &mut u32) {
    let s = *v as i32;
    *v = (if s < 0x60 { 0x20 } else { s - 0x40 }) as u32;
}

/// `Building_remove_destroyed` creates a fresh kind-1 tile: neither its WORKS switch nor the damage-look bit is inherited.
fn removed_building(mut b: Building, anchor_b: Building, is_part: bool) -> Building {
    b.bits_28 |= 0x10; // vt +0xD8(1)
    if is_part {
        b.b_35 = anchor_b.b_35; // vt +0xC4
    }
    b.bits_38_b = 0x100; // vt +0x8C(0x100)
    // TileBuilding_copy_from copies +0x38 bits 0..13 only; bit 14 stays at the fresh constructor's zero.
    b.bits_38_c = 0;
    b.bits_40_lo &= !0x40;
    b
}

/// 0x557AF0 on tile `k` (file order `(y % 5) * 5 + x % 5`) of block `bi`, normally a building's anchor. A linked
/// kind-3 / 9 part (reached only after a GX5 build, [`is_anchor`]) answers vt `+0x20` / `+0xA8` with its anchor's
/// (`+0x6C`, the block's slot (`a`, `b`)), and the building is its anchor `A` (vt `+0x11C`). Kinds 3 / 9 mark the
/// pointer slot of **A's own bytes** `(+4 % 5) * 5 + +5 % 5` and every kind-3 / 9 tile of the block whose `+0x11C`
/// is A (its parts, not A itself); the new kind-1 tiles go into the marked slots except A's, then one more into
/// the slot of A's bytes. Normally that is A's own slot (A last); after a GX5 build it is the slot of (click x % 5,
/// click y % 5): that slot is replaced twice and **A stays** (run 35 I emulator `gx5_rm`, docs/BUGS.md GX5).
pub fn remove_destroyed(w: &mut World, bi: usize, k: usize) -> Removed {
    let k = match &w.game.city.blocks[bi].tiles[k] {
        t if matches!(t.kind, 3 | 9) && t.a != -1 => match crate::tick::building_attack::part_anchor(w, bi, k) {
            Some((_, ak)) => ak,
            None => return Removed::Unchanged,
        },
        _ => k,
    };
    let t = &w.game.city.blocks[bi].tiles[k];
    let kind = t.kind;
    if !matches!(kind, 2 | 3 | 6 | 7 | 9) {
        return Removed::Unchanged;
    }
    let Some(anchor_b) = building_of(&t.body) else { return Removed::Unchanged };
    // record index / illegal type from the body
    let sub = match &t.body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } => usize::from(k3.b_44),
        TileBody::Kind2 { k2, .. } => usize::from(k2.b_54),
        TileBody::Kind7 { v_44, .. } => v_44[0] as usize,
        _ => 0,
    };
    // 1. / 4. controller: a gangster's gang (list unlink only then), a gang itself
    let c = ctrl(w, bi, k);
    let (owner, list_gang) = match c {
        Some(c) if w.obj(c).class == Class::T1C => {
            let g = crate::actions::gang_of(w, c);
            (g, g)
        }
        Some(c) if w.obj(c).class == Class::Gang => (Some(c), None),
        _ => (None, None),
    };
    // 3. marked tiles (kinds 3 / 9: the slot of A's own bytes, see above)
    let (ka, kb) = ((k % 5) as i32, (k / 5) as i32);
    let k_bytes = {
        let b = &w.game.city.blocks[bi].tiles[k].base;
        usize::from(b.b_5 % 5) * 5 + usize::from(b.b_4 % 5)
    };
    let mut marked: Vec<usize> = (0..25)
        .filter(|&j| {
            let p = &w.game.city.blocks[bi].tiles[j];
            (j == k && !matches!(kind, 3 | 9))
                || match kind {
                    3 | 9 => j == k_bytes || ((p.kind == 3 || p.kind == 9) && p.a == ka && p.b == kb && j != k),
                    6 => p.kind == 6,
                    _ => false,
                }
        })
        .collect();
    // 1. list unlink (kind 6: the other kind-6 tiles too, 0x52DD10; kinds 3 / 9: A and its parts): the lists hold
    // tiles, here their map positions (crate::tile_controller::list_pos)
    if let Some(g) = list_gang.and_then(|g| w.gangs.iter().position(|s| s.boss == g)) {
        let unlinked: Vec<usize> = match kind {
            3 | 9 => std::iter::once(k).chain((0..25).filter(|&j| is_part_of(w, bi, j, ka, kb))).collect(),
            _ => marked.clone(),
        };
        let xy: Vec<[u16; 2]> = unlinked.iter().map(|&j| crate::tile_controller::list_pos(w, bi, j)).collect();
        let tl = &mut w.gangs[g].tiles;
        let lists: Vec<&mut Vec<[u16; 2]>> = match kind {
            2 => vec![&mut tl.tiles_1fc],
            6 => vec![&mut tl.tiles_23c],
            7 => vec![&mut tl.tiles_25c],
            _ => vec![&mut tl.tiles_1dc, &mut tl.tiles_21c],
        };
        for l in lists {
            for p in &xy {
                if let Some(i) = l.iter().position(|q| q == p) {
                    l.remove(i);
                }
            }
        }
    }
    // 2. economics record +0x64
    let e = &mut w.game.economy;
    match kind {
        2 => {
            // game +0xA98 + 0x84 t = illegal record t, field +0x6C (an i32 write; the file keeps a u16)
            if let Some(r) = e.illegal.get_mut(sub) {
                let mut v = u32::from(r.u_6c);
                np(&mut v);
                r.u_6c = v as u16;
            }
        }
        _ => {
            let rec = match kind {
                3 => sub,
                6 => e.group_first[3] as usize,
                7 => e.group_first[5] as usize + sub,
                _ => e.group_first[7] as usize,
            };
            if let Some(r) = e.businesses.get_mut(rec) {
                np(&mut r.i_58[3]);
            }
        }
    }
    // The kind-3 / 9 case ends with vt +0xF0 of the argument tile (0x6277B0: the list unlink, then 0x527900 =
    // `Tile_set_controller(0)` of the anchor; a part forwards it). The unlink goes by the controller's class: a
    // gangster (0x1C) -> his gang's `+0x1DC` and `+0x21C` (step 1), a gang (0x1E) -> its `+0x1DC` and `+0x21C`, any
    // other controller -> the owner's (vt `+0xB0`) `+0x21C`, none -> nothing. `Tile_set_controller(0)` releases the
    // controller and calls `Tile_set_owner(0)`, which takes the tile out of the owner's `+0x21C` while it is still
    // kind 3 / 9 (no controller: 0x525710 returns at once, owner and list entry stay). The anchor is replaced right
    // after (the copy 0x527A40 takes controller / owner 0, then `owner` as controller); when the slot of A's bytes is
    // not A's own (GX5) A stays, without controller and owner, `+0x34` = 4, closed (run 35 I emulator gx5_rm1).
    // Run 46 K: done only for GX5 before, so a business run by a civilian manager (Actor) and owned by a gang stayed
    // in the gang's `+0x21C` as a kind-1 tile (sds.02 chain p8 -> p9 (83,97), p24 -> p25 (87,81)).
    if matches!(kind, 3 | 9) {
        if let Some(c) = c {
            let pos = crate::tile_controller::list_pos(w, bi, k);
            let gang = match w.obj(c).class {
                Class::T1C => None,
                Class::Gang => Some((c, true)),
                _ => w.tile_links.find(bi, k).and_then(|l| l.f_30.obj()).map(|o| (o, false)),
            };
            if let Some((g, both)) = gang.and_then(|(g, b)| w.gangs.iter().position(|s| s.boss == g).map(|i| (i, b))) {
                let tl = &mut w.gangs[g].tiles;
                let lists: Vec<&mut Vec<[u16; 2]>> = if both { vec![&mut tl.tiles_1dc, &mut tl.tiles_21c] } else { vec![&mut tl.tiles_21c] };
                for l in lists {
                    if let Some(i) = l.iter().position(|q| *q == pos) {
                        l.remove(i);
                    }
                }
            }
        }
        release(w, bi, k, c);
    } else if let Some(c) = c {
        // Kinds 2 / 6 / 7 end with vt +0xF0 too (0x6ED390 / 0x52C960 / 0x55EDF0, run 47 K): a gangster controller ->
        // his gang's `+0x1FC` / `+0x23C` / `+0x25C` (inline, again; step 1 did it), a gang (0x1E) -> its own list
        // (0x6E7DC0 / 0x52DD10 / 0x55FAC0, `ecx` = gang + list), any other controller -> no list; then 0x527900 =
        // vt `+0xAC(0)` (kind 2 0x6EC830 -> 0x525710, kinds 6 / 7 through the anchor). No controller: 0x525710 returns
        // at once. Kind 6: before the other kind-6 tiles' 0x52DD10 (gangster only). Before, the port left a gang-run
        // kind-2 / 6 / 7 building in the gang's list as a kind-1 tile with its old `+0x3C` / `+0x40` (the new tile's
        // vt `+0xAC`(gang) found the same controller and did nothing); a released gangster / civilian went in the new
        // tile's vt `+0xAC`, after the look draws.
        if w.obj(c).class == Class::Gang {
            let pos = crate::tile_controller::list_pos(w, bi, k);
            if let Some(g) = w.gangs.iter().position(|s| s.boss == c) {
                let tl = &mut w.gangs[g].tiles;
                let l = match kind {
                    2 => &mut tl.tiles_1fc,
                    6 => &mut tl.tiles_23c,
                    _ => &mut tl.tiles_25c,
                };
                if let Some(i) = l.iter().position(|q| *q == pos) {
                    l.remove(i);
                }
            }
        }
        release(w, bi, k, Some(c));
    }
    // 4. 0x668350(x, y) per marked tile in pointer-slot order (the anchor among them), before the tiles change: the
    // newspaper's text record of the building (run 34 H; it was taken as a map redraw before)
    let mut slots = marked.clone();
    slots.sort_by_key(|&j| (j % 5) * 5 + j / 5);
    for j in slots {
        let b = &w.game.city.blocks[bi].tiles[j].base;
        let (x, y) = (i32::from(b.b_4), i32::from(b.b_5));
        crate::news::add_text_record(w, x, y);
    }
    // 5. new kind-1 tiles in pointer-slot order (x-major), the anchor last (kinds 3 / 9: the slot of A's bytes last,
    // replaced a second time when it was marked as a part, GX5)
    marked.retain(|&j| j != k);
    marked.sort_by_key(|&j| (j % 5) * 5 + j / 5);
    marked.push(if matches!(kind, 3 | 9) { k_bytes } else { k });
    // Each replaced tile is freed (deleting destructor, no list work). An entry still in a gang's owner list `+0x21C`
    // (kinds 3 / 9 without controller: vt `+0xF0` 0x6277B0 unlinks nothing and 0x525710 returns at once, so the
    // owner keeps it; run 47 K) is a dangling pointer in the original: [`FREED_TILE`]. After a GX5 build A is not
    // among them (it stays, controller-less and owned: run 48 F emulator gx5_rm3, owner count `+0x228` 1002 kept, A's
    // pointer, `+0x28..+0x37` unchanged, and the next removal from A again replaces only the slot of its bytes with 3
    // draws, every week while its flag 0x80 stays); its parts are not in `+0x21C` (the saved list names A only;
    // owners are set on A).
    {
        let freed: Vec<[u16; 2]> = marked.iter().map(|&j| crate::tile_controller::list_pos(w, bi, j)).collect();
        let fix = FIX_GX12.load(std::sync::atomic::Ordering::Relaxed);
        for g in &mut w.gangs {
            let l = &mut g.tiles.tiles_21c;
            if fix {
                l.retain(|p| !freed.contains(p));
            } else {
                for p in l.iter_mut() {
                    if freed.contains(p) {
                        *p = FREED_TILE;
                    }
                }
            }
        }
    }
    let n = marked.len();
    let last = marked.len() - 1;
    for (i, j) in marked.into_iter().enumerate() {
        let assets = w.assets.clone();
        let tile = &mut w.game.city.blocks[bi].tiles[j];
        let old = building_of(&tile.body).unwrap_or(anchor_b);
        if let Some(a) = assets {
            let views = a.views();
            let looks = views.looks();
            let mut look = crate::new_business::Look::default();
            crate::new_business::look_generate(&looks, &mut look, 0xD, 0, 2, 2, &mut w.rng);
        }
        let b = removed_building(old, anchor_b, i != last);
        tile.kind = 1;
        tile.base.b_7 = 1; // Tile_set_kind(1) (0x527A40)
        // a / b: `Block_write` 0x54F460 writes -1 / -1 for every tile but kind 0 (-1 / `+0x2C` bit 4) and a linked
        // kind-3 / 9 part (its anchor's bytes % 5); a kind-1 tile has no such fields in memory (run 48 F)
        tile.a = -1;
        tile.b = -1;
        tile.body = TileBody::Kind1 { building: b };
        crate::tile_controller::set_controller(w, bi, j, owner);
        // vt +0xBC(4) comes after the controller +0xAC, which clears it (run14 emulator golden: `+0x34` = 4 on
        // every new tile, also with a gang controller).
        if let TileBody::Kind1 { building } = &mut w.game.city.blocks[bi].tiles[j].body {
            building.b_34 = 4;
        }
    }
    Removed::Done(n)
}

/// `Tile_set_controller(0)` 0x525710 of vt `+0xF0` on tile `k`, old controller `c`. A released hood (0x1C / 0x1F) goes
/// home with his vt `+4` (gang `+0x2D0`, `Civilian_set_pos` 0x5D1E50: street kind, sub-tile bytes, map tile lists):
/// 0x525710 calls it whenever the hood has a gang (decompile FUN_00525710, case 0x1C / 0x1F), so the live map is
/// passed ([`crate::tile_controller::set_controller_on`]; run 48 F, before only `+0x3E/+0x3F` and x / y were set).
fn release(w: &mut World, bi: usize, k: usize, c: Option<ObjId>) {
    let hood = c.is_some_and(|c| matches!(w.obj(c).class, Class::T1C | Class::T1F));
    if hood {
        let map = w.place_map_shared();
        crate::tile_controller::set_controller_on(w, Some(&map), bi, k, None);
    } else {
        crate::tile_controller::set_controller(w, bi, k, None);
    }
}

/// A kind-3 / 9 tile `j` of block `bi` that is a linked part of the anchor at in-block (`ka`, `kb`).
fn is_part_of(w: &World, bi: usize, j: usize, ka: i32, kb: i32) -> bool {
    let p = &w.game.city.blocks[bi].tiles[j];
    (p.kind == 3 || p.kind == 9) && p.a == ka && p.b == kb
}

/// `Tile_anchor` 0x5C4610 for `Block_tiles_week`: is tile `k` (file order) of block `bi` its own anchor. Kinds 3 / 9:
/// a linked part (`a != -1`, vt `+0x11C` set) is not. Kinds 6 / 7: the door search 0x5C4950 / 0x5C4700
/// ([`crate::path::kind67_anchor`], kind 7 with `Charity_type` = `+0x44`); kind 8: 0x5C4A60
/// ([`crate::path::kind8_anchor`] with `Kind8_subtype` = `+0x44`). Every other kind: the tile itself. `map` is the
/// live map ([`World::place_map`]). Without the door records (no assets loaded) a kind-6 / 7 tile is taken as its
// own anchor (a port-only case: the original always has the door records; the search would give no anchor at all).
///
/// The test is on the tile's own position bytes `+4` / `+5` (P): `Tile_anchor`(P) == P, where `Tile_anchor` looks at
/// the tile `Map_tile_at` gives at P ([`crate::path::tile_anchor`]). After a GX5 build (docs/BUGS.md) P of every
/// inner tile of the big building is (x0 + click x % 5, x0 + click y % 5), another tile: when that is no linked part
/// / door-search tile, **every** inner tile passes, the linked parts too (their slot `+0x18` is `Tile_week_generic`
/// 0x527640 on the part, [`crate::legal_week::week_tile`]); run 35 I emulator `gx5_bw` / `gx5_rm` / `build`.
pub fn is_anchor(w: &World, map: &crate::map::Map, bi: usize, k: usize) -> bool {
    let t = &w.game.city.blocks[bi].tiles[k];
    let (x, y) = (i32::from(t.base.b_4), i32::from(t.base.b_5));
    match map.tile(x, y).map(|m| m.kind) {
        Some(6 | 7) if map.doors.is_empty() => true,
        _ => crate::path::tile_anchor(map, x, y) == (x, y),
    }
}

/// The removal test of 0x557A40 for an anchor: kind 1..10 (vt `+0x20`) with flag bit 0x80 (vt `+0x88`); a linked
/// kind-3 / 9 part (GX5, [`is_anchor`]) forwards both to its anchor.
fn shut_down(w: &World, bi: usize, k: usize) -> bool {
    let k = match &w.game.city.blocks[bi].tiles[k] {
        t if matches!(t.kind, 3 | 9) && t.a != -1 => crate::tick::building_attack::part_anchor(w, bi, k).map_or(k, |a| a.1),
        _ => k,
    };
    let t = &w.game.city.blocks[bi].tiles[k];
    (1..=10).contains(&t.kind) && building_of(&t.body).is_some_and(|b| b.bits_38_b & 0x80 != 0)
}

/// File index of pointer slot `slot` (`(x % 5) * 5 + y % 5`; file order is `(y % 5) * 5 + x % 5`).
const fn slot_tile(slot: usize) -> usize {
    (slot % 5) * 5 + slot / 5
}

/// The removal part of `Block_tiles_week` 0x557A40 alone (no `+0x18`): every block (game order), each anchor
/// ([`is_anchor`]) in pointer-slot order that is shut down goes through [`remove_destroyed`]. Returns the number of
/// buildings removed. The week uses [`week_tiles`].
pub fn week(w: &mut World) -> usize {
    let mut map = w.place_map();
    let mut n = 0;
    for bi in 0..w.game.city.blocks.len() {
        for slot in 0..25 {
            let k = slot_tile(slot);
            if is_anchor(w, &map, bi, k) && shut_down(w, bi, k) {
                if let Removed::Done(_) = remove_destroyed(w, bi, k) {
                    n += 1;
                    map = w.place_map();
                }
            }
        }
    }
    n
}

/// Result of [`week_tiles`].
#[derive(Debug, Default)]
pub struct TilesWeek {
    /// The kind-1 / 3 / 5..10 `+0x18` results ([`crate::legal_week`]).
    pub legal: crate::legal_week::LegalWeek,
    /// Kind-2 / 4 `+0x44` bytes reset (0x6ED000 through 0x6EC950).
    pub suspicion_reset: usize,
    /// Buildings removed (0x557AF0).
    pub removed: usize,
    /// Kinds 0 / 12 / 13 (`+0x18` = 0x61FD20 on vtables 0x782040 / 0x780EB8 / 0x780890, run14 `VtSlot`): entities
    /// and bodies taken off by the people cleanup ([`crate::tile_sale::people_cleanup`]).
    pub base_cleanup: u32,
    /// Kinds 2 / 4 `+0x18` 0x6ED000 ([`crate::kind2_week`]).
    pub kind2: crate::kind2_week::Kind2Week,
}

/// `Block_tiles_week` 0x557A40 (`Week_end` step 15) over every block (game order), in the original's one loop: for
/// each tile in pointer-slot order that is its own anchor ([`is_anchor`], re-read after every removal), first the
/// tile's weekly virtual `+0x18` (kinds 2 / 4: [`crate::kind2_week::week_tile`]; kinds 1 / 3 / 5..10:
/// [`crate::legal_week::week_tile`]), then, for kind 1..10 with flag bit 0x80, [`remove_destroyed`]. The order matters:
/// a kind-6 removal turns **every** kind-6 tile of the block into a new kind-1 tile, so a later kind-6 building of
/// that block gets no kind-6 `+0x18` this week, and the new kind-1 tiles in later slots run the kind-1 `+0x18`
/// (0x527640) the same week. Kinds 0 / 12 / 13 `+0x18` is the tile base's people cleanup 0x61FD20 alone (run14).
pub fn week_tiles(w: &mut World, fix_k7_record: bool) -> TilesWeek {
    let mut out = TilesWeek::default();
    let mut map = w.place_map();
    for bi in 0..w.game.city.blocks.len() {
        week_tiles_block_in(w, bi, fix_k7_record, &mut out, &mut map);
    }
    out
}

/// One block of [`week_tiles`] (the body of 0x557A40, `ecx` = the block).
pub fn week_tiles_block(w: &mut World, bi: usize, fix_k7_record: bool) -> TilesWeek {
    let mut out = TilesWeek::default();
    let mut map = w.place_map();
    week_tiles_block_in(w, bi, fix_k7_record, &mut out, &mut map);
    out
}

fn week_tiles_block_in(w: &mut World, bi: usize, fix_k7_record: bool, out: &mut TilesWeek, map: &mut crate::map::Map) {
    for slot in 0..25 {
        let k = slot_tile(slot);
        if !is_anchor(w, map, bi, k) {
            continue;
        }
        match w.game.city.blocks[bi].tiles[k].kind {
            2 | 4 => {
                let r = out.kind2.suspicion_reset;
                crate::kind2_week::week_tile(w, bi, k, &mut out.legal, &mut out.kind2);
                out.suspicion_reset += (out.kind2.suspicion_reset - r) as usize;
            }
            0 | 12 | 13 => {
                let c = crate::tile_sale::people_cleanup_tile(w, bi, k);
                out.base_cleanup += c.removed + c.bodies;
            }
            _ => crate::legal_week::week_tile(w, bi, k, fix_k7_record, &mut out.legal),
        }
        if shut_down(w, bi, k) {
            if let Removed::Done(_) = remove_destroyed(w, bi, k) {
                out.removed += 1;
                // The new kind-1 tiles change what the later anchor searches read (`+0x18` keeps kind / `+0x44`).
                *map = w.place_map();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_does_not_inherit_the_damage_look_bit() {
        let old = Building {
            bits_28: 0, b_34: 0, b_35: 3, bits_40_hi: 0,
            bits_38_a: 2, bits_38_b: 0, bits_38_c: 1, b_3c: 0, bits_40_lo: 0,
        };
        for is_part in [false, true] {
            let result = removed_building(old, old, is_part);
            assert_eq!(result.bits_38_c, 0);
            assert_eq!(result.bits_38_a, 2);
            assert_eq!(result.b_35, 3);
        }
    }

    #[test]
    fn replacing_a_working_building_clears_only_the_works_switch() {
        let old = Building {
            bits_28: 0x01,
            b_34: 9,
            b_35: 3,
            bits_40_hi: 0x1234,
            bits_38_a: 2,
            bits_38_b: 0x080,
            bits_38_c: 0x4000,
            b_3c: 7,
            bits_40_lo: 0xC3,
        };
        let anchor = Building { b_35: 0x42, ..old };

        let result = removed_building(old, anchor, true);

        assert_eq!(result.bits_40_lo, 0x83);
        assert_eq!(result.bits_28, 0x11);
        assert_eq!(result.b_35, 0x42);
        assert_eq!(result.bits_38_b, 0x100);
        assert_eq!(result.bits_40_hi, old.bits_40_hi);
    }
}
