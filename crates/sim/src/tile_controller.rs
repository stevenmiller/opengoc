// SPDX-License-Identifier: GPL-3.0-or-later
//! `Tile_set_controller` 0x525710 (tile virtual `+0xAC` via 0x626F90) and the owner setter 0x526570 (virtual
//! `+0xB4`): who runs a building tile (`+0x2C`) and which gang owns it (`+0x30`). Organiser action kind 0x29
//! (0x686960, building window zone 0x199) gives the business to the player's gang (game `+0x210`):
//! [`give_business`]. Docs: docs/systems/building_window.md "Tile_set_controller".
//!
//! Tile virtuals used (same slots in all 10 tile vtables): `+0x94(g)` / `+0x98(g)` set / clear bit g of `+0x28`;
//! `+0x9C` 0x527910 clears bits 0..3 of `+0x28`; `+0xA4(i, v)` nibble i of `+0x40` bits 8..23; `+0xBC(v)` `+0x34`;
//! `+0xD8(v)` bit 4 of `+0x28`; `+0x60(g)` 0x61FCA0 = kind (`+7`) in 1..10 and the owner (`+0xB0`) has gang index
//! `+0xF8` = g. Block presence byte `+0x6A + g` (block `v_6a`), territory grid gang `+0x54C` (`grid_b`, 0x411E80 set /
//! 0x411EC0 clear at the block cell). Gang tile lists by kind: 2 `+0x1FC`, 3/9 `+0x1DC`, 6 `+0x23C`, 7 `+0x25C`
//! (append unique 0x434C60 / inline / 0x435260 / 0x435560); owner list `+0x21C` (kinds 3/9, 0x434F60).

use crate::world::{Class, ObjData, ObjId, Ref, TileLink, World};
use formats::save::city::{Building, TileBody};

fn building_mut(b: &mut TileBody) -> Option<&mut Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

fn link_mut(w: &mut World, bi: usize, k: usize) -> &mut TileLink {
    // run 82 p: through the index (the first entry of the tile, as the linear search found), kept across the writes
    if w.tile_links.find(bi, k).is_none() {
        w.tile_links.push_link(TileLink { block: bi as u32, tile: k as u8, f_2c: Ref::Null, f_30: Ref::Null });
    }
    w.tile_links.find_mut(bi, k).expect("the entry was just found or added")
}

fn bits28(w: &mut World, bi: usize, k: usize, f: impl FnOnce(&mut Building)) {
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        f(b);
    }
}

/// Block presence byte `+0x6A + g` += delta (char arithmetic); returns the new value.
fn presence_add(w: &mut World, x: u16, y: u16, g: u8, delta: i8) -> u8 {
    let bi = usize::from(y / 5) * w.game.city.blocks_w as usize + usize::from(x / 5);
    let wide = crate::gang_bits::is_wide(w, usize::from(g));
    let Some(b) = w.game.city.blocks.get_mut(bi) else { return 0 };
    if wide {
        // run 82 z: gangs 4..7 of a game of more gangs have their own presence bytes
        let v = &mut b.v_6a[usize::from(g)];
        *v = v.wrapping_add(delta as u8);
        return *v;
    }
    if g > 3 {
        // The original indexes `+0x6A + g` past the four bytes: the breakaway "slot 4" gang (bug GX9) counts in
        // `+0x6E` (run 44 E, emulator succ case: block 1062 `+0x6E` = 2 after its office's linked tile got it as
        // controller and owner), slot 5 would hit `+0x6F`. g > 4 is unreachable: `Gang_succession` 0x6D1410
        // gives the first free of slots 0..3 plus one (docs/BUGS.md GX9), so 4 is the highest gang index (run 50 d2).
        let v = match g {
            4 => &mut b.b_6e,
            5 => &mut b.b_6f,
            _ => return 1,
        };
        *v = v.wrapping_add(delta as u8);
        return *v;
    }
    let v = &mut b.v_6a[usize::from(g)];
    *v = v.wrapping_add(delta as u8);
    *v
}

fn gang_data(w: &mut World, g: ObjId) -> Option<&mut formats::save::objects::person::Gang> {
    match &mut w.obj_mut(g).data {
        ObjData::Gang(d) => Some(d),
        _ => None,
    }
}

fn grid(w: &mut World, g: ObjId, x: u16, y: u16, set: bool) {
    if let Some(d) = gang_data(w, g) {
        let (bx, by) = (i32::from(x / 5), i32::from(y / 5));
        if set {
            crate::plans::gset(&mut d.grid_b, bx, by);
        } else {
            crate::plans::gclear(&mut d.grid_b, bx, by);
        }
    }
}

/// The entry of save tile (bi, k) in a gang tile list (`+0x1DC`, `+0x1FC`, `+0x21C`, `+0x23C`, `+0x25C`). The
/// original's lists hold tile pointers; the Rust lists hold the tile's **map position** (the block slot), which
/// names the same tile through `Map_tile_at` 0x664D50 (as the pointer does) also after a GX5 build (docs/BUGS.md),
/// when the tile's own bytes `+4` / `+5` name another tile. The save writes each entry's own bytes (as the
/// original's writer), and a loaded entry is a position for `Map_tile_at` (as the original's loader), so after a
/// reload both point at the tile at the written bytes. Run 35 I (`World::tile_lists_out`).
pub fn list_pos(w: &World, bi: usize, k: usize) -> [u16; 2] {
    let (x, y) = crate::tick::building_attack::map_pos(w, bi, k);
    [w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))]
}

/// The gang's tile list for a tile of `kind` (controller lists), or the owner list `+0x21C` with `owner`.
fn gang_list(w: &mut World, g: ObjId, kind: u8, owner: bool) -> Option<&mut Vec<[u16; 2]>> {
    let t = w.gang_tile_lists_mut(g)?;
    Some(match (kind, owner) {
        (3 | 9, true) => &mut t.tiles_21c,
        (_, true) => return None,
        (2, _) => &mut t.tiles_1fc,
        (3 | 9, _) => &mut t.tiles_1dc,
        (6, _) => &mut t.tiles_23c,
        (7, _) => &mut t.tiles_25c,
        _ => return None,
    })
}

fn list_remove(w: &mut World, g: ObjId, kind: u8, owner: bool, xy: [u16; 2]) {
    if let Some(l) = gang_list(w, g, kind, owner) {
        if let Some(i) = l.iter().position(|&p| p == xy) {
            l.remove(i);
        }
    }
}

/// Append unique at the tail (0x434C60; 0x435260 / 0x435560 / 0x434F60 decompile to the same body, run 48 F).
fn list_add(w: &mut World, g: ObjId, kind: u8, owner: bool, xy: [u16; 2]) {
    if let Some(l) = gang_list(w, g, kind, owner) {
        if !l.contains(&xy) {
            l.push(xy);
        }
    }
}

fn gang_index(w: &World, g: ObjId) -> u8 {
    crate::actions::gang_index(w, g)
}

/// Gang index `+0x84 & 0x1F` of a hood (0x1C / 0x1F).
fn hood_gang_index(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.hood_base().map_or(0x1F, |h| (h.flags & 0x1F) as u8)
}

fn tile_kind_xy(w: &World, bi: usize, k: usize) -> (u8, u16, u16) {
    let t = &w.game.city.blocks[bi].tiles[k];
    (t.base.b_7, t.base.b_4, t.base.b_5)
}

/// `Tile_set_owner` 0x526570 (virtual `+0xB4`): owner `+0x30` = `gang`.
pub fn set_owner(w: &mut World, bi: usize, k: usize, gang: Option<ObjId>) {
    let (kind, x, y) = tile_kind_xy(w, bi, k);
    // Observe before the reset so refreshing an existing owner's bit is not a discovery.
    if let Some(new) = gang {
        crate::incidents::discover(w, bi, k, gang_index(w, new), None, crate::incidents::DiscoveryMethod::Control);
    }
    if let Some(old) = link_mut(w, bi, k).f_30.obj() {
        let g = gang_index(w, old);
        bits28(w, bi, k, |b| b.bits_28 &= !(1u8.checked_shl(u32::from(g)).unwrap_or(0) & 0x0F));
        crate::gang_bits::tile_forget(w, bi, k, usize::from(g));
        if presence_add(w, x, y, g, -1) == 0 {
            // 0x411EC0 with `ecx` = old owner `+0x30` + 0x54C (disassembly 0x52660A, run 48 F).
            grid(w, old, x, y, false);
        }
        list_remove(w, old, kind, true, list_pos(w, bi, k));
    }
    bits28(w, bi, k, |b| b.bits_28 &= 0xF0);
    crate::gang_bits::tile_forget_all(w, bi, k);
    link_mut(w, bi, k).f_30 = gang.map_or(Ref::Null, Ref::To);
    if let Some(new) = gang {
        let g = gang_index(w, new);
        bits28(w, bi, k, |b| {
            if g < 4 {
                b.bits_40_hi &= !(0xF << (4 * g));
                b.bits_28 |= 1 << g;
            }
        });
        // run 82 z: gangs 4..7 of a game of more gangs (crate::gang_bits)
        if crate::buildings::building(&w.game.city.blocks[bi].tiles[k].body).is_some() {
            crate::gang_bits::set_tile_nibble(w, bi, k, usize::from(g), 0);
            crate::gang_bits::tile_mark(w, bi, k, usize::from(g));
        }
        presence_add(w, x, y, g, 1);
        // `BitGrid_set` 0x411E80 with `ecx` = new owner `+0x30` + 0x54C (disassembly 0x526817, run 48 F).
        grid(w, new, x, y, true);
        list_add(w, new, kind, true, list_pos(w, bi, k));
    }
}

/// The tile part of `Gang_end` 0x6E01B0 on the ended gang `g` (run 40 B; decompile of 0x6E01B0), before its hoods
/// are released: each of its property lists `+0x1DC` (kinds 3 / 9), `+0x23C` (6), `+0x25C` (7), `+0x1FC` (2), in
/// that order and list order: a tile whose controller (virtual `+0xA8`, `+0x2C`) is the gang object gets none
/// (`+0xAC(0)`, [`set_controller`]: the presence byte, the grid bit and the owner go with it); then the list is
/// freed. The kind 6 / 7 / 8 virtuals `+0xA8` / `+0xAC` work on the anchor tile (0x52D030 / 0x55ED70 / 0x6FDAD0);
/// the list entries are taken as the tiles themselves, which is the same: run 49 d5 probe, all 904 `+0x23C` /
/// `+0x25C` entries of 487 saves are their own anchor (`path::tile_anchor`).
pub fn gang_end_lists(w: &mut World, g: ObjId) {
    let Some(t) = w.gang_tile_lists(g).cloned() else { return };
    gang_end_tiles(w, g, &t);
    let Some(t) = w.gang_tile_lists_mut(g) else { return };
    for l in [&mut t.tiles_1dc, &mut t.tiles_23c, &mut t.tiles_25c, &mut t.tiles_1fc] {
        l.clear();
    }
}

/// The tile loop of [`gang_end_lists`] on the given lists (`g`'s own, also when no slot holds it any more).
pub fn gang_end_tiles(w: &mut World, g: ObjId, t: &crate::world::GangTiles) {
    let lists = [t.tiles_1dc.clone(), t.tiles_23c.clone(), t.tiles_25c.clone(), t.tiles_1fc.clone()];
    for l in lists {
        for xy in l {
            let Some((bi, k)) = crate::tick::building_attack::save_tile(w, (xy[0] as i16), (xy[1] as i16)) else { continue };
            if link_mut(w, bi, k).f_2c.obj() == Some(g) {
                set_controller(w, bi, k, None);
            }
        }
    }
}

/// The map scan at the end of `Gang_end` 0x6E01B0 (after the hoods and the recruits): every tile of kind 1..10
/// (virtual `+0x20`), x outer, y inner: owned by gang index `gi` (virtual `+0x60`) -> owner none (`+0xB4(0, 0)`,
/// [`set_owner`]: presence byte `+0x6A + gi` and grid bit go down with it); then bit `gi` of `+0x28` cleared
/// (`+0x98(gi)`). Run 40 B: sadasd.01 week 64, gang 2 ends; without this its block presence stayed and
/// `Police_allocate_patrols` 0x577450 ran a pass for gang 2 that the original does not.
pub fn gang_end_scan(w: &mut World, gi: u8) {
    let (bw, bh) = (w.game.city.blocks_w as i16, w.game.city.blocks_h as i16);
    for x in 0..bw * 5 {
        for y in 0..bh * 5 {
            let Some((bi, k)) = crate::tick::building_attack::save_tile(w, x, y) else { continue };
            let t = &w.game.city.blocks[bi].tiles[k];
            let k = gang_end_scan_target(t.kind, t.a, t.b, k);
            let (kind, ..) = tile_kind_xy(w, bi, k);
            if !(1..=10).contains(&kind) {
                continue;
            }
            if owned_by(w, bi, k, gi) {
                set_owner(w, bi, k, None);
            }
            bits28(w, bi, k, |b| b.bits_28 &= !(1u8.checked_shl(u32::from(gi)).unwrap_or(0) & 0x0F));
            crate::gang_bits::tile_forget(w, bi, k, usize::from(gi));
        }
    }
}

// Virtuals of linked parts act on their anchor at the part's physical visit time.
fn gang_end_scan_target(kind: u8, a: i32, b: i32, k: usize) -> usize {
    if matches!(kind, 3 | 9) && (0..5).contains(&a) && (0..5).contains(&b) {
        (b * 5 + a) as usize
    } else {
        k
    }
}

/// Virtual `+0x60` 0x61FCA0: kind 1..10 and the owner's gang index is `g`.
fn owned_by(w: &World, bi: usize, k: usize, g: u8) -> bool {
    let (kind, ..) = tile_kind_xy(w, bi, k);
    if !(1..=10).contains(&kind) {
        return false;
    }
    let owner = w.tile_links.find(bi, k).and_then(|l| l.f_30.obj());
    owner.is_some_and(|o| gang_index(w, o) == g)
}

/// Both the outgoing and incoming manager get a new home and a call to Civilian_set_pos (0x5D1E50).
fn place_manager(w: &mut World, map: Option<&crate::map::Map>, id: ObjId, to: crate::behaviour::Pos) {
    if let Some(c) = crate::tick::people::civ_mut(&mut w.obj_mut(id).data) {
        (c.base.base.f_3e, c.base.base.f_3f) = (crate::map_size::coord_of(to.x), crate::map_size::coord_of(to.y));
    }
    if let Some(map) = map {
        crate::lt_week_start::person_set_pos(w, map, id, to);
    } else {
        let map = w.place_map_shared();
        crate::lt_week_start::person_set_pos(w, &map, id, to);
    }
}

/// `Tile_set_controller` 0x525710: controller `+0x2C` of tile `k` of block `bi` = `new`. Returns false when
/// nothing changed (same controller).
pub fn set_controller(w: &mut World, bi: usize, k: usize, new: Option<ObjId>) -> bool {
    set_controller_on(w, None, bi, k, new)
}

/// [`set_controller`] with the map: a released old hood controller (0x1C / 0x1F) goes home with his virtual `+4`
/// (`Civilian_set_pos` 0x5D1E50, [`crate::lt_week_start::person_set_pos`]: street kind `+0x6C`, the sub-tile bytes and
/// the tile lists) to his gang's `+0x2D0`. When no map is supplied, the world's placement map is used.
pub fn set_controller_on(w: &mut World, map: Option<&crate::map::Map>, bi: usize, k: usize, new: Option<ObjId>) -> bool {
    let old = link_mut(w, bi, k).f_2c.obj();
    if old == new {
        return false;
    }
    let (kind, x, y) = tile_kind_xy(w, bi, k);
    link_mut(w, bi, k).f_2c = new.map_or(Ref::Null, Ref::To);
    bits28(w, bi, k, |b| {
        b.bits_40_hi = 0; // +0xA4(i, 0), i = 0..3
        b.b_3c = 0;
    });
    crate::gang_bits::tile_nibbles_clear(w, bi, k);
    crate::gang_bits::tile_attack_clear(w, bi, k);
    // Release the old controller; `old_gang` = the gang whose tile list it leaves.
    let mut old_gang = None;
    if let Some(o) = old {
        match w.obj(o).class {
            // Virtual +8 (not the deleting destructor): type 0x0F vtable 0x780118 slot +8 = Actor 0x5A3830, type 0x18
            // vtable 0x77E5B8 slot +8 = Civilian 0x5DC040, both ending in Entity 0x7127B0: retired (life state 3,
            // game list +0x24, not freed; run 15, was `remove_object`). The tile no longer names him here, so the
            // Actor part's own Tile_set_controller(0) does nothing.
            Class::Actor | Class::T18 => crate::actions::retire(w, o),
            Class::T1C | Class::T1F => {
                let g = hood_gang_index(w, o);
                bits28(w, bi, k, |b| b.bits_28 &= !(1u8.checked_shl(u32::from(g)).unwrap_or(0) & 0x0F));
                crate::gang_bits::tile_forget(w, bi, k, usize::from(g));
                let gang = crate::actions::gang_of(w, o);
                if presence_add(w, x, y, g, -1) == 0 {
                    if let Some(gg) = gang {
                        grid(w, gg, x, y, false);
                    }
                }
                // `+0x150 &= ~1` (0x525710: `piVar10[0x54]`), then `+0x3E/+0x3F` = the low bytes of gang `+0x2D0` /
                // `+0x2D2` and virtual +4 (gang + 0x2D0)
                match &mut w.obj_mut(o).data {
                    ObjData::T1C(t) => t.b_0 &= !1,
                    ObjData::T1F(t) => t.base.b_0 &= !1,
                    _ => {}
                }
                if let Some(gg) = gang {
                    let hq = gang_data(w, gg).map(|d| d.pos_2d0.clone());
                    if let Some(hq) = hq {
                        let to = crate::behaviour::Pos { x: hq.x, y: hq.y, sx: hq.f_4 as i8, sy: hq.f_5 as i8 };
                        place_manager(w, map, o, to);
                    }
                }
                old_gang = gang;
            }
            Class::Gang => {
                let g = gang_index(w, o);
                bits28(w, bi, k, |b| b.bits_28 &= !(1u8.checked_shl(u32::from(g)).unwrap_or(0) & 0x0F));
                crate::gang_bits::tile_forget(w, bi, k, usize::from(g));
                if presence_add(w, x, y, g, -1) == 0 {
                    grid(w, o, x, y, false);
                }
                old_gang = Some(o);
            }
            _ => {}
        }
    }
    if let Some(gg) = old_gang {
        list_remove(w, gg, kind, false, list_pos(w, bi, k));
    }
    bits28(w, bi, k, |b| b.bits_28 &= 0xF0); // +0x9C 0x527910
    crate::gang_bits::tile_forget_all(w, bi, k);
    let Some(n) = new else {
        bits28(w, bi, k, |b| {
            b.bits_28 |= 0x10; // +0xD8(1)
            b.b_34 = 4; // +0xBC(4)
        });
        set_owner(w, bi, k, None);
        return true;
    };
    let mut new_gang = None;
    match w.obj(n).class {
        Class::Actor => {
            // A shopkeeper has no civilian street type. Keep the existing sub-tile position.
            if let ObjData::Actor(a) = &mut w.obj_mut(n).data {
                a.f_3e = crate::map_size::coord_of(x);
                a.f_3f = crate::map_size::coord_of(y);
                (a.base.pos.x, a.base.pos.y) = (x as i16, y as i16);
            }
            set_owner(w, bi, k, None);
        }
        Class::T18 | Class::T20 | Class::T21 | Class::T22 => {
            set_owner(w, bi, k, None);
            bits28(w, bi, k, |b| b.bits_28 |= 0x0F);
            crate::gang_bits::tile_know_all(w, bi, k);
        }
        c @ (Class::T1C | Class::T1F | Class::Gang) => {
            let (g, gang) = if c == Class::Gang { (gang_index(w, n), Some(n)) } else { (hood_gang_index(w, n), crate::actions::gang_of(w, n)) };
            let bit = 1u8.checked_shl(u32::from(g)).unwrap_or(0) & 0x0F;
            bits28(w, bi, k, |b| b.bits_28 |= bit);
            if crate::buildings::building(&w.game.city.blocks[bi].tiles[k].body).is_some() {
                crate::gang_bits::tile_mark(w, bi, k, usize::from(g));
            }
            // The block's centre tile (x − x % 5 + 2, y − y % 5 + 2) when it is a building (kind 1..10): x / y are the
            // tile's own `+4` / `+5`, the centre is `Map_tile_at` 0x664D50 of that (0x525710; run 34 AC: it searched
            // the tile's own block for those position bytes, which differs after a GX5 build).
            let centre = crate::tick::building_attack::save_tile(w, (x - x % 5 + 2) as i16, (y - y % 5 + 2) as i16);
            if let Some((cbi, ck)) = centre {
                if (1..=10).contains(&w.game.city.blocks[cbi].tiles[ck].base.b_7) {
                    // vt +0x94 (`Tile_set_gang_bit` 0x5256E0): a linked kind-3 / 9 part sets its anchor's (0x6B7840)
                    let (cbi, ck) = crate::tile_sale::virtual_tile(w, cbi, ck);
                    let manager = (c != Class::Gang).then_some(n);
                    crate::incidents::discover(w, cbi, ck, g, manager, crate::incidents::DiscoveryMethod::Control);
                    bits28(w, cbi, ck, |b| b.bits_28 |= bit);
                    if crate::buildings::building(&w.game.city.blocks[cbi].tiles[ck].body).is_some() {
                        crate::gang_bits::tile_mark(w, cbi, ck, usize::from(g));
                    }
                }
            }
            presence_add(w, x, y, g, 1);
            if let Some(gg) = gang {
                grid(w, gg, x, y, true);
            }
            // 0x1E always sets the grid bit (no gang check needed: the gang is `n`).
            if !owned_by(w, bi, k, g) {
                set_owner(w, bi, k, gang);
            }
            if c != Class::Gang {
                // `+0x150 |= 1` (0x5260AD: he runs the business), then `+0x3E/+0x3F` = the tile and virtual +4
                match &mut w.obj_mut(n).data {
                    ObjData::T1C(t) => t.b_0 |= 1,
                    ObjData::T1F(t) => t.base.b_0 |= 1,
                    _ => {}
                }
                // 0x5260CB uses a fresh position at the tile centre. Moving through the same setter as
                // a returning manager refreshes the street type and membership of the tile's list.
                place_manager(w, map, n, crate::behaviour::Pos { x: x as i16, y: y as i16, sx: 0x30, sy: 0x30 });
            }
            new_gang = gang;
        }
        _ => {}
    }
    bits28(w, bi, k, |b| {
        // +0xD8(0) = 0x5274F0: a kind-1 tile keeps the closed bit (it always writes 1 there)
        if kind != 1 {
            b.bits_28 &= !0x10;
        }
        b.b_34 = 0; // +0xBC(0)
    });
    if let Some(gg) = new_gang {
        list_add(w, gg, kind, false, list_pos(w, bi, k));
    }
    true
}

/// Action kind 0x29 (0x686960): the business at map tile (x, y) goes to `gang` (the player's gang object). 0x686960
/// calls slot `+0xAC` of `Map_tile_at(x, y)`: a linked kind-3 / 9 part forwards it to its anchor (0x6B7890, `[ECX +
/// 0x6C]`), kinds 6 / 7 / 8 through `Tile_anchor` (0x52CFA0 / 0x55ECE0 / 0x6FDA40), as
/// [`crate::tick::building_attack::controller_slot_tile`] (run 72 m: the port set the clicked part's own controller,
/// which the window does not read).
pub fn give_business(w: &mut World, x: i16, y: i16, gang: ObjId) -> bool {
    match crate::building_window::tile_index(w, x, y) {
        Some((bi, k)) => {
            let map = w.place_map_shared();
            let (bi, k) = crate::tick::building_attack::controller_slot_tile(w, &map, bi, k);
            set_controller(w, bi, k, Some(gang))
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn returning_controller_without_map_relinks_to_hq() {
        let game = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&game).unwrap();
        let save = formats::save::parse(&std::fs::read(game.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = crate::world::World::from_save(save, tables).after_game_load();
        let id = w.objects.iter().enumerate().find(|(_, o)| o.data.civilian().is_some() && o.data.life_state() == Some(0))
            .map(|(i, _)| crate::world::ObjId(i as u32)).unwrap();
        w.unlink_from_map(id);
        let hq = formats::save::objects::Pos { x: 2, y: 2, f_4: 17, f_5: 19 };
        let to = crate::behaviour::Pos { x: hq.x, y: hq.y, sx: hq.f_4 as i8, sy: hq.f_5 as i8 };
        super::place_manager(&mut w, None, id, to);
        assert_eq!(w.tile_people.tile_of(id), Some((2, 2)));
        assert!(!w.tile_people.is_off_map(id));
        assert_eq!(w.obj(id).data.entity().unwrap().pos, hq);
    }

    #[test]
    fn gang_end_scan_forwards_parts_before_later_anchors() {
        for kind in [3, 9] {
            let mut tiles = [(0u8, -1, -1); 25];
            tiles[7] = (kind, 3, 1);
            tiles[8] = (kind, -1, -1);
            tiles[12] = (1, -1, -1);
            let mut owners = [None; 25];
            owners[8] = Some(0);
            owners[12] = Some(1);
            // Two gang objects can share one slot's presence byte during succession.
            let mut presence = 2;
            let mut territory = [true; 2];
            let mut cleared = Vec::new();
            for x in 0..5 {
                for y in 0..5 {
                    let k = y * 5 + x;
                    let (kind, a, b) = tiles[k];
                    let target = super::gang_end_scan_target(kind, a, b, k);
                    if let Some(owner) = owners[target].take() {
                        cleared.push(target);
                        presence -= 1;
                        if presence == 0 { territory[owner] = false; }
                    }
                }
            }
            assert_eq!(cleared, [8, 12]);
            assert_eq!(territory, [true, false]);
            assert_eq!(presence, 0);
        }
    }

    #[test]
    fn known_bits() {
        assert_eq!(1u8.checked_shl(3).unwrap_or(0) & 0x0F, 8);
        assert_eq!(1u8.checked_shl(15).unwrap_or(0) & 0x0F, 0);
    }
}

#[cfg(test)]
mod manager_tests {
    use super::*;

    /// A gangster or lieutenant who takes over a business stands in the middle of its tile afterwards (0x525710).
    #[test]
    fn a_new_manager_stands_in_the_middle_of_the_tile() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = crate::world::World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let lt = (0..w.gangs.len()).find_map(|g| w.obj(w.gangs[g].boss).child_list("t1f_a").first().copied()).unwrap();
        let (bi, k) = (0..w.game.city.blocks.len())
            .flat_map(|bi| (0..25).map(move |k| (bi, k)))
            .find(|&(bi, k)| w.game.city.blocks[bi].tiles[k].base.b_7 == 2)
            .unwrap();
        // Start in the street. Setting just the coordinates would leave a road type on the new manager.
        let map = w.place_map_shared();
        let road = w.game.city.blocks.iter().flat_map(|block| &block.tiles).find(|t| t.kind == 0).unwrap();
        let from = crate::behaviour::Pos { x: road.base.b_4 as i16, y: road.base.b_5 as i16, sx: 0x11, sy: 0x49 };
        crate::lt_week_start::person_set_pos(&mut w, &map, lt, from);
        assert_ne!(w.obj(lt).data.civilian().unwrap().street_kind, 0x29);
        assert_eq!(w.tile_people.tile_of(lt), Some((from.x, from.y)));
        assert!(set_controller_on(&mut w, None, bi, k, Some(lt)));
        let p = w.obj(lt).data.entity().unwrap().pos.clone();
        let t = &w.game.city.blocks[bi].tiles[k].base;
        assert_eq!((p.x, p.y, p.f_4, p.f_5), (t.b_4 as i16, t.b_5 as i16, 0x30, 0x30));
        assert_eq!(w.obj(lt).data.civilian().unwrap().street_kind, 0x29);
        assert_eq!(w.tile_people.tile_of(lt), Some((p.x, p.y)));
    }
}
