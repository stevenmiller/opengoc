// SPDX-License-Identifier: GPL-3.0-or-later
//! The tile changes of `Block_week` 0x5511A0 (helper run20h, docs/systems/lot_build.md): `Lot_build` 0x54FA60 (a new
//! building on an empty lot) and `Tile_clear_building` 0x550A70 (a building back to empty lots). Both take
//! (row, col) of the block's pointer array: slot `row * 5 + col` with row = `x % 5`, col = `y % 5` (the tile's map
//! bytes `+4` / `+5`); the save keeps the tiles in file order `(y % 5) * 5 + x % 5` ([`tile_of`]).
//!
//! `Lot_build` by record size (`+0x40`, decompile `re/notes/decomp/Lot_build.c`):
//! - **1**: not at the centre; old lot deleted, a kind-3 business (`TileKind3_ctor` + `Business_setup`(t, 2, 2),
//!   [`World::build_lot`]) or for record `first[5]` a kind-7 tile (0x55E740 + 0x55E8B0(0),
//!   [`building_construct::lot_charity`], run 22; `Lot_pick_business` never returns `first[5]` in the shipped game,
//!   see docs/systems/lot_build.md); block-type re-roll; the controller's position.
//! - **3**: the three lots of [`lot_build::size3_shape`] deleted, `Block_build_shop3` 0x552910(corner, dir, t)
//!   ([`building_construct::lot_shop3`]), re-roll, the controllers of the three slots moved to them.
//! - **8 / 9**: the inner lots and linked parts deleted (the centre kept), block type 0x3A, then by record:
//!   `< first[1]`: the last inner anchor deleted, 0x1F / 0x43 / 0x44 builders ([`building_construct::lot_big8`],
//!   parts only on the emptied slots: other businesses stay); `< first[2]`: centre deleted,
//!   0x552170 ([`building_construct::lot_group1`]); `first[3]`: nine new kind-6 tiles; `first[7]` (residential
//!   blocks 1 / 2 / 3 / 0x27, run 21): `Block_set_type` 0x545A40(old type) with land value 0x3C, i.e. the houses
//!   of 0x54C090 ([`building_construct::lot_houses`]) plus the 0x27 railway column (`set_type_houses`); then
//!   [`lot_build::block_type_after_big`]; the anchors' controllers moved + 0x559080.
//! Last every tile of the block gets its map position bytes again.
//!
//! `Tile_clear_building` (decompile `re/notes/decomp/Tile_clear_building.c`), no random draws: kinds 3 / 5 / 9 go
//! to their anchor (vt `+0x11C`), record supply `+0x64` (kind 3 / 5: the anchor's type, kind 9: `first[7]`) −0x40
//! when > 0x3F, then every linked part of that anchor (kind 3 / 9 only, as the case) and the anchor itself become
//! fresh kind-1 tiles (vt `+0x104` 0x628440 on the old tile: controller / owner none; `TileBuilding_ctor`
//! 0x523FD0, vt `+0xD8(1)`, the old tile's base copied (0x527A20: position, look, `+0x20` / `+0x24`), look `+0x12`
//! = 1 (0x7265D0, state 0), countdown `+0x34` = the countdown of the tile asked for). Kinds 6 / 7 / 8 only set
//! look `+0x12` and lower the record supply; kind 1 / 2 / others: nothing.

use crate::building_construct;
use crate::lot_build::{self, EconGroups, LotTile};
use crate::world::World;
use formats::save::city::{Building, Kind3, Tile, TileBody};

/// File index of pointer slot `slot` (and back: the map is its own inverse).
pub const fn tile_of(slot: usize) -> usize {
    (slot % 5) * 5 + slot / 5
}

/// What [`lot_build`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LotResult {
    /// New tiles were put up (`size` = the record's size byte).
    Built { size: u8 },
    /// The original builds nothing here (centre for size 1, no free line for size 3, a size without a case).
    Nothing,
    /// Not ported (nothing changed; the RNG goes out of step with the original from here on).
    NotImplemented(&'static str),
}

pub(crate) fn building_of(b: &TileBody) -> Option<&Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

/// The business type byte `+0x44` of a kind-3 / 5 / 9 body (vt `+0x12C`).
fn k3_of(b: &TileBody) -> Option<&Kind3> {
    match b {
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => Some(k3),
        _ => None,
    }
}

/// The 25 tiles of block `bi` in slot order as `lot_build::LotTile`s.
pub fn lot_tiles(w: &World, bi: usize) -> [LotTile; 25] {
    lot_tiles_from(&w.game.city.blocks[bi].tiles)
}

fn lot_tiles_from(tiles: &[Tile]) -> [LotTile; 25] {
    std::array::from_fn(|s| {
        let physical = &tiles[tile_of(s)];
        // The linked-part virtuals read the anchor, not the part's unused fields.
        let t = if matches!(physical.kind, 3 | 9) && (0..5).contains(&physical.a) && (0..5).contains(&physical.b) {
            tiles.get((physical.b * 5 + physical.a) as usize).unwrap_or(physical)
        } else {
            physical
        };
        LotTile {
            kind: t.kind as i8,
            countdown: building_of(&t.body).map_or(0, |b| b.b_34),
            business: k3_of(&t.body).map_or(0, |k| k.b_44),
        }
    })
}

#[cfg(test)]
#[test]
fn linked_lot_snapshots_use_anchor_virtual_fields() {
    use formats::save::city::TileBase;
    for kind in [3, 9] {
        let mut building = fresh_building();
        building.b_34 = 4;
        let k3 = Kind3 {
            b_44: 1, w_4e: 0, w_54: 0, b_50: 0, b_51: 0, w_56: 0, b_52: 0,
            w_58: [0; 4], b_4c: 0, v_48: 0, w_64: [0; 3], v_60: 0,
        };
        let base = TileBase {
            b_7: kind, b_4: 0, b_5: 0, b_6: 0, sub_count: 0, subs: vec![], b_8: 0,
            path_words: vec![], path_bytes: vec![], path_c: 0, path_e: 0, path_10: 0, path_12: 0,
        };
        let body = if kind == 3 { TileBody::Kind3 { building, k3 } } else { TileBody::Kind9 { building, k3, v_6c: 0 } };
        let anchor = Tile { kind, a: -1, b: -1, base, body };
        let mut tiles = vec![anchor.clone(); 25];
        let mut part = anchor.clone();
        part.a = 1;
        part.b = 1;
        match &mut part.body {
            TileBody::Kind3 { building, k3 } | TileBody::Kind9 { building, k3, .. } => {
                building.b_34 = 0;
                k3.b_44 = 2;
            }
            _ => unreachable!(),
        }
        tiles[7] = part;
        let snapshot = lot_tiles_from(&tiles);
        let p = snapshot[tile_of(7)];
        assert_eq!((p.kind, p.countdown, p.business), (kind as i8, 4, 1));
        assert_eq!(snapshot[tile_of(6)].business, 1);
        if kind == 3 {
            let groups = EconGroups { first: [0; 8], count0: 3, count1: 0 };
            let mut records = [lot_build::LotRecord { demand: 0, supply: 0, size: 1, lv_min: 0, lv_max: 255 }; 3];
            records[2].demand = 64;
            assert_eq!(lot_build::pick_business(&snapshot, 0xF, 0, 1, &groups, &records, &mut crate::rng::GameRng::new(0)), Some(2));
        }
    }
}

/// The economics group globals of 0x54F6B0.
pub fn econ_groups(w: &World) -> EconGroups {
    let e = &w.game.economy;
    EconGroups { first: e.group_first.map(|v| v as i32), count0: e.group_counts[0] as i32, count1: e.group_counts[1] as i32 }
}

/// Whether slot `s` holds a linked part (kinds 3 / 9 with an anchor, vt `+0x11C` != 0).
fn linked(w: &World, bi: usize, s: usize) -> bool {
    let t = &w.game.city.blocks[bi].tiles[tile_of(s)];
    (t.kind == 3 || t.kind == 9) && t.a != -1
}

/// The controller (vt `+0xA8`) of slot `s`; a linked part answers its anchor's.
fn controller(w: &World, bi: usize, s: usize) -> Option<crate::world::ObjId> {
    let t = &w.game.city.blocks[bi].tiles[tile_of(s)];
    let k = if (t.kind == 3 || t.kind == 9) && t.a >= 0 && t.b >= 0 { (t.b * 5 + t.a) as usize } else { tile_of(s) };
    w.tile_links
        .find(bi, k)
        .and_then(|l| l.f_2c.obj())
        .filter(|&o| o.index() < w.objects.len() && !w.is_removed(o))
}

/// An old tile deleted by `Lot_build` (destructor): its controller and owner links go.
fn delete(w: &mut World, bi: usize, s: usize) {
    let k = tile_of(s);
    // Replacing a vacant lot (0x54FA60) discards its links without
    // subtracting the old claims from the block's presence counts.
    if w.game.city.blocks[bi].tiles[k].kind == 1 {
        forget_links(w, bi, s);
        return;
    }
    crate::tile_controller::set_controller(w, bi, k, None);
    crate::tile_controller::set_owner(w, bi, k, None);
}

/// A tile pointer overwritten without its destructor (the original leaks the old object): the slot's links in
/// the World (`tile_links`, kept per slot) are dropped without any side effect.
fn forget_links(w: &mut World, bi: usize, s: usize) {
    let k = tile_of(s) as u8;
    for l in w.tile_links.iter_mut().filter(|l| l.block as usize == bi && l.tile == k) {
        l.f_2c = crate::world::Ref::Null;
        l.f_30 = crate::world::Ref::Null;
    }
}

#[cfg(test)]
#[test]
fn rebuilding_a_claimed_vacant_lot_keeps_block_presence() {
    let Some(dir) = formats::test_game_dir() else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let tables = formats::tables::Tables::load(&dir).unwrap();
    let mut w = World::from_save(save, tables);
    let (bi, k) = w.game.city.blocks.iter().enumerate().find_map(|(bi, block)| {
        block.tiles.iter().position(|tile| tile.kind == 1).map(|k| (bi, k))
    }).expect("vacant lot");
    let boss = w.gangs[0].boss;
    crate::tile_controller::set_controller(&mut w, bi, k, Some(boss));
    let presence = w.game.city.blocks[bi].v_6a;
    assert!(presence[0] >= 2);
    delete(&mut w, bi, tile_of(k));
    let link = w.tile_links.find(bi, k).unwrap();
    assert!(link.f_2c.obj().is_none() && link.f_30.obj().is_none());
    assert_eq!(w.game.city.blocks[bi].v_6a, presence);
}

/// The controller of slot `s` moved to the slot's map position (`Pos`, vt `+4`, `+0x3E` / `+0x3F`).
fn move_controller(w: &mut World, bi: usize, s: usize, dock: bool) {
    if let Some(o) = controller(w, bi, s) {
        let bw = w.game.city.blocks_w as usize;
        let (x, y) = (((bi % bw) * 5 + s / 5) as i16, ((bi / bw) * 5 + s % 5) as i16);
        building_construct::controller_move(w, o, x, y);
        if dock {
            building_construct::dock_group(w, bi, x, y);
        }
    }
}

/// `Lot_build` 0x54FA60 at (row, col) of block `bi` with record `t` (see the module doc).
pub fn lot_build(w: &mut World, bi: usize, row: usize, col: usize, t: u8) -> LotResult {
    let slot = row * 5 + col;
    let kind = w.game.city.blocks[bi].tiles[tile_of(slot)].kind;
    if !(1..=10).contains(&kind) {
        return LotResult::Nothing;
    }
    let g = econ_groups(w);
    let Some(size) = w.game.economy.businesses.get(usize::from(t)).map(|r| r.b_3c[4]) else {
        return LotResult::NotImplemented("record out of range");
    };
    let ti = i32::from(t);
    match size {
        1 => {
            if slot == 12 {
                return LotResult::Nothing;
            }
            if ti == g.first[5] {
                // old lot deleted, a fresh kind-7 tile (0x55E740 + 0x55E8B0(0)), the block-type re-roll, the
                // controller (the new owner Actor) moved to the lot's position
                if w.assets.is_none() || w.person_kit().is_none() {
                    return LotResult::NotImplemented("no data-file tables");
                }
                delete(w, bi, slot);
                building_construct::lot_charity(w, bi, tile_of(slot));
                let b = &mut w.game.city.blocks[bi];
                b.v_64 = lot_build::reroll_small(b.v_64 as i32, &mut w.rng) as u32;
                move_controller(w, bi, slot, false);
            } else {
                match w.build_lot(bi, tile_of(slot), slot, t) {
                    crate::world::LotBuild::Business { .. } => {}
                    crate::world::LotBuild::Nothing => return LotResult::Nothing,
                    crate::world::LotBuild::NotImplemented(r) => return LotResult::NotImplemented(r),
                }
            }
        }
        3 => {
            let tiles = lot_tiles(w, bi);
            let Some((marked, corner, dir)) = lot_build::size3_shape(&tiles, row as i32, col as i32) else {
                return LotResult::Nothing;
            };
            if w.assets.is_none() || w.person_kit().is_none() {
                return LotResult::NotImplemented("no data-file tables");
            }
            // the three lots are deleted (their controller / owner links cleared) before the builder; a record
            // without a part table then reports NotImplemented with only those links changed
            for &s in &marked {
                delete(w, bi, s);
            }
            if building_construct::lot_shop3(w, bi, corner, dir, t).is_none() {
                return LotResult::NotImplemented("size-3 record without a 0x552910 part table");
            }
            let b = &mut w.game.city.blocks[bi];
            b.v_64 = lot_build::reroll_small(b.v_64 as i32, &mut w.rng) as u32;
            // the controller loop: columns y outer, x inner, marked slots only
            let mut order = marked.to_vec();
            order.sort_by_key(|&s| (s % 5, s / 5));
            for s in order {
                move_controller(w, bi, s, false);
            }
        }
        8 | 9 => {
            // checks before any change
            let old_type = w.game.city.blocks[bi].v_64;
            if ti == g.first[7] && !matches!(old_type, 0..=3 | 0x27) {
                // Block_set_type(old type) over 0x3A for another type (not returned by Lot_pick_business for record
                // first[7]): not ported
                return LotResult::NotImplemented("Block_set_type 0x545A40 (record first[7]) for a non-residential type");
            }
            if ti != g.first[7] && ti < g.first[1] && !matches!(t, 0x1F | 0x43 | 0x44) {
                // Not reachable with the shipped economics (its only size-8 / 9 records below first[1] = 117 are
                // 0x1F, 0x43, 0x44; run 47 V2); the original would only make the block 0x3A, deleted lots left empty.
                return LotResult::NotImplemented("size-8 record without a builder");
            }
            if !(ti < g.first[2] || ti == g.first[3] || ti == g.first[7]) {
                // no branch: the inner tiles are deleted and the type is 0x3A. Not reachable (run 51 d): with the
                // shipped economics (first = [0, 117, 150, 152, 151, 153, 156, 170]) this needs a size-8 / 9 record
                // >= 150 other than 152 / 170 (151, 154..169), and `Lot_pick_business` 0x54F6B0 returns only
                // first[7], first[3] or a record of groups 0 / 1 (docs/systems/lot_build.md)
                return LotResult::NotImplemented("size-8/9 record outside the builders' ranges");
            }
            if w.assets.is_none() || w.person_kit().is_none() {
                return LotResult::NotImplemented("no data-file tables");
            }
            // inner tiles except the centre (y outer, x inner): lots and linked parts deleted, the last anchor kept
            let mut anchor = None;
            let mut empty = [false; 25];
            for y in 1..4 {
                for x in 1..4 {
                    if (x, y) == (2, 2) {
                        continue;
                    }
                    let s = x * 5 + y;
                    let k = w.game.city.blocks[bi].tiles[tile_of(s)].kind;
                    match k {
                        1 => {
                            delete(w, bi, s);
                            empty[s] = true;
                        }
                        3 | 9 if linked(w, bi, s) => {
                            delete(w, bi, s);
                            empty[s] = true;
                        }
                        3 | 9 => anchor = Some(s),
                        _ => {}
                    }
                }
            }
            w.game.city.blocks[bi].v_64 = 0x3A;
            if ti == g.first[7] {
                // land value 0x3C for the call (houses), then back; the last unlinked anchor is kept
                let lv = w.game.city.blocks[bi].b_68;
                w.game.city.blocks[bi].b_68 = 0x3C;
                let r = set_type_houses(w, bi, old_type, &empty);
                w.game.city.blocks[bi].b_68 = lv;
                if !r {
                    return LotResult::NotImplemented("Block_set_type 0x545A40: empty centre (not reached)");
                }
            } else if ti < g.first[1] {
                if let Some(s) = anchor {
                    // Measured (Scenario multiplayer start, a size-8 record over an owned business): the original
                    // keeps the old anchor's owner alive and in the gang's tile list while the builder's new part
                    // takes the slot, i.e. the pointer is overwritten without the destructor (a leak), as in the
                    // branch below; `delete` here retired the owner.
                    forget_links(w, bi, s);
                    empty[s] = true;
                }
                // 0x5534A0 / 0x5532D0 / 0x553670 fill only the NULL slots; other tiles stay
                building_construct::lot_big8(w, bi, t, &empty);
            } else {
                delete(w, bi, 12);
                if ti < g.first[2] {
                    if let Some(s) = anchor {
                        delete(w, bi, s);
                    }
                }
                // 0x552170 / the kind-6 loop overwrite all nine inner pointers: tiles not deleted leak (only
                // their World links go)
                for y in 1..4 {
                    for x in 1..4 {
                        forget_links(w, bi, x * 5 + y);
                    }
                }
                if ti < g.first[2] {
                    building_construct::lot_group1(w, bi, t);
                } else {
                    kind6_block(w, bi);
                }
            }
            let b = &mut w.game.city.blocks[bi];
            b.v_64 = match lot_build::block_type_after_big(ti, &g, &mut w.rng) {
                0x3A => b.v_64,
                v => v as u32,
            };
            for y in 1..4 {
                for x in 1..4 {
                    let s = x * 5 + y;
                    let t = &w.game.city.blocks[bi].tiles[tile_of(s)];
                    if (t.kind == 3 || t.kind == 9) && t.a == -1 {
                        move_controller(w, bi, s, true);
                    }
                }
            }
        }
        _ => {}
    }
    // every tile's map position bytes
    let bw = w.game.city.blocks_w as usize;
    let (x0, y0) = ((bi % bw) * 5, (bi / bw) * 5);
    for s in 0..25 {
        let b = &mut w.game.city.blocks[bi].tiles[tile_of(s)].base;
        b.b_4 = (x0 + s / 5) as u16;
        b.b_5 = (y0 + s % 5) as u16;
    }
    if matches!(size, 1 | 3 | 8 | 9) {
        LotResult::Built { size }
    } else {
        LotResult::Nothing
    }
}

/// `Block_set_type` 0x545A40(`old`) as `Lot_build` calls it for record `first[7]` (block type 0x3A, land value 0x3C,
/// helper run21c; decompile `re/notes/decomp/FUN_00545a40.c`, 0x54C090 `FUN_0054c090.c`): types 0..3 → type =
/// `old`, then `Block_build_small_lots` 0x54C090, whose houses branch ([`building_construct::lot_houses`]) sets the
/// type by `rand() % 3`; 0x27 (over 0x3A: not 0x14 / 0x22 / 0x26) → the land value clamp (> 0x42 → 0x41, not
/// reached at 0x3C), 0x54C090, then the elevated railway's middle column (x = 2): byte `+6` of (2, 0) = 1, look
/// (0xC, 0, 2, 2) on (2, 1) (a fresh look, no copy), `+6` of (2, 2) = 1 and of (2, 1) = 0, look (0xC, 0, 2, 2) on
/// (2, 3), type 0x27, `+6` of (2, 3) = 0 and of (2, 4) = 1. False = not ported (an empty centre, never after
/// `Lot_build`'s deletion loop, which keeps it).
fn set_type_houses(w: &mut World, bi: usize, old: u32, empty: &[bool; 25]) -> bool {
    match old {
        0..=3 => {
            w.game.city.blocks[bi].v_64 = old;
            match building_construct::lot_houses(w, bi, empty) {
                Some(ty) => {
                    w.game.city.blocks[bi].v_64 = ty;
                    true
                }
                None => false,
            }
        }
        0x27 => {
            if w.game.city.blocks[bi].b_68 > 0x42 {
                w.game.city.blocks[bi].b_68 = 0x41;
            }
            let Some(ty) = building_construct::lot_houses(w, bi, empty) else { return false };
            w.game.city.blocks[bi].v_64 = ty;
            let assets = w.assets.clone();
            let look_c = |w: &mut World, s: usize| {
                let mut look = crate::new_business::Look::default();
                if let Some(a) = &assets {
                    let views = a.views();
                    crate::new_business::look_generate(&views.looks(), &mut look, 0xC, 0, 2, 2, &mut w.rng);
                }
                let b = &mut w.game.city.blocks[bi].tiles[tile_of(s)].base;
                if !look.pieces.is_empty() {
                    b.path_words = look.pieces.clone();
                    b.path_bytes = look.offsets.clone();
                    b.path_c = look.record as u16;
                    b.path_e = look.colour0;
                    b.path_10 = look.colour1;
                }
            };
            let set6 = |w: &mut World, s: usize, v: u8| w.game.city.blocks[bi].tiles[tile_of(s)].base.b_6 = v;
            set6(w, 10, 1);
            look_c(w, 11);
            set6(w, 12, 1);
            set6(w, 11, 0);
            look_c(w, 13);
            w.game.city.blocks[bi].v_64 = 0x27;
            set6(w, 13, 0);
            set6(w, 14, 1);
            true
        }
        _ => false,
    }
}

/// `Lot_build` for record `first[3]`: nine `TileKind6_ctor` 0x52C210 tiles on the inner slots (y outer, x inner),
/// each started by vt `+4` = `TileKind6_construction_start` 0x52C820 (`Look_generate`(6, 0, 2, 2), `+0x6C` = 0,
/// record `first[3]` supply += 0x40, `+0x40` bits 2..5 = the land band of the block at the new tile's still unset
/// position — not saved), then the record's supply −= 0x200; block type 10.
fn kind6_block(w: &mut World, bi: usize) {
    let rec = w.game.economy.group_first[3] as usize;
    let assets = w.assets.clone();
    for y in 1..4 {
        for x in 1..4 {
            let k = tile_of(x * 5 + y);
            let mut look = crate::new_business::Look::default();
            if let Some(a) = &assets {
                let views = a.views();
                let looks = views.looks();
                crate::new_business::look_generate(&looks, &mut look, 6, 0, 2, 2, &mut w.rng);
            }
            if let Some(r) = w.game.economy.businesses.get_mut(rec) {
                r.i_58[3] = r.i_58[3].wrapping_add(0x40);
            }
            let t = &mut w.game.city.blocks[bi].tiles[k];
            t.kind = 6;
            t.a = -1;
            t.b = -1;
            t.base.b_7 = 6;
            t.base.b_8 = 0; // fresh: Tile_ctor 0x61ED70 zeroes the hot-spot flag +8
            t.base.sub_count = 0; // fresh: Tile_ctor 0x61ED70 zeroes the sub list +0x20 / +0x24
            t.base.b_8 = 0; // and the hot-spot flag +8
            t.base.subs.clear();
            if !look.pieces.is_empty() {
                t.base.path_words = look.pieces.clone();
                t.base.path_bytes = look.offsets.clone();
                t.base.path_c = look.record as u16;
                t.base.path_e = look.colour0;
                t.base.path_10 = look.colour1;
            }
            t.base.path_12 = 0;
            t.body = TileBody::Kind6 { building: fresh_building(), w_64: [0; 3], v_6c: 0, items: Vec::new() };
        }
    }
    if let Some(r) = w.game.economy.businesses.get_mut(rec) {
        r.i_58[3] = r.i_58[3].wrapping_sub(0x200);
    }
    w.game.city.blocks[bi].v_64 = 10;
}

/// `TileBuilding_ctor` 0x523FD0's fields: everything 0, `+0x38` = 0x800 (flag word 0x100).
fn fresh_building() -> Building {
    Building { bits_28: 0, b_34: 0, b_35: 0, bits_40_hi: 0, bits_38_a: 0, bits_38_b: 0x100, bits_38_c: 0, b_3c: 0, bits_40_lo: 0 }
}

/// Record supply `+0x64` −0x40 when it is above 0x3F (0x550A70).
fn supply_down(w: &mut World, rec: usize) {
    if let Some(r) = w.game.economy.businesses.get_mut(rec) {
        if (r.i_58[3] as i32) > 0x3F {
            r.i_58[3] = r.i_58[3].wrapping_sub(0x40);
        }
    }
}

/// One tile of 0x550A70 back to a fresh kind-1 tile with countdown `c` (vt `+0x104` on the old tile, then
/// `TileBuilding_ctor`, vt `+0xD8(1)`, base copy, look `+0x12` = 1, vt `+0xBC(c)`).
fn to_lot(w: &mut World, bi: usize, k: usize, c: u8) {
    crate::tile_controller::set_controller(w, bi, k, None);
    crate::tile_controller::set_owner(w, bi, k, None);
    let t = &mut w.game.city.blocks[bi].tiles[k];
    let mut b = fresh_building();
    b.bits_28 |= 0x10;
    b.b_34 = c;
    t.kind = 1;
    t.base.b_7 = 1;
    t.base.path_12 = 1;
    // a / b are no object fields: `Block_write` 0x54F460 writes -1 / -1 for every tile but kind 0 and a linked
    // kind-3 / 9 part (run 50 d decompile), so a kind-1 tile saves as -1 / -1
    t.a = -1;
    t.b = -1;
    t.body = TileBody::Kind1 { building: b };
}

/// `Tile_clear_building` 0x550A70 at (row, col) of block `bi` (see the module doc). Returns the number of tiles
/// that became kind 1.
pub fn tile_clear_building(w: &mut World, bi: usize, row: usize, col: usize) -> usize {
    let k0 = tile_of(row * 5 + col);
    let t = &w.game.city.blocks[bi].tiles[k0];
    let kind = t.kind;
    let c = building_of(&t.body).map_or(0, |b| b.b_34);
    let e = &w.game.economy;
    match kind {
        3 | 5 | 9 => {
            // the anchor (vt +0x11C), found by its pointer in the block
            let ak = if t.a >= 0 && t.b >= 0 && kind != 5 { (t.b * 5 + t.a) as usize } else { k0 };
            let rec = if kind == 9 {
                e.group_first[7] as usize
            } else {
                k3_of(&w.game.city.blocks[bi].tiles[ak].body).map_or(usize::MAX, |k| usize::from(k.b_44))
            };
            supply_down(w, rec);
            let (ax, ay) = ((ak % 5) as i32, (ak / 5) as i32);
            let part_kind = if kind == 9 { 9 } else { 3 };
            // parts: the loop runs y outer, x inner (slot order x * 5 + y)
            let parts: Vec<usize> = (0..25)
                .filter(|&f| {
                    let p = &w.game.city.blocks[bi].tiles[f];
                    f != ak && p.kind == part_kind && p.a == ax && p.b == ay
                })
                .collect();
            let n = parts.len() + 1;
            for f in parts {
                to_lot(w, bi, f, c);
            }
            to_lot(w, bi, ak, c);
            n
        }
        6 | 7 | 8 => {
            let rec = match kind {
                6 => e.group_first[3] as usize,
                7 => {
                    let sub = match &t.body {
                        TileBody::Kind7 { v_44, .. } => v_44[0] as usize,
                        _ => 0,
                    };
                    e.group_first[5] as usize + sub
                }
                _ => {
                    let sub = match &t.body {
                        TileBody::Kind8 { b_44, .. } => usize::from(*b_44),
                        _ => 0,
                    };
                    e.group_first[6] as usize + sub
                }
            };
            // kind 6 / 8 (and kind 7 with a charity type != 0): every tile of that kind in the block; kind 7 type 0:
            // the tile itself. Look +0x12 = state 3 ? one bit per piece : 1.
            let all = !(kind == 7 && rec == e.group_first[5] as usize);
            for f in 0..25 {
                if f != k0 && !(all && w.game.city.blocks[bi].tiles[f].kind == kind) {
                    continue;
                }
                let t = &mut w.game.city.blocks[bi].tiles[f];
                let state = building_of(&t.body).map_or(0, |b| b.bits_38_a & 7);
                let n = t.base.path_words.len() as u32;
                t.base.path_12 = if state == 3 { ((1u32 << n.min(8)) - 1) as u8 } else { 1 };
            }
            supply_down(w, rec);
            0
        }
        _ => 0,
    }
}
