// SPDX-License-Identifier: GPL-3.0-or-later
//! City Plan overlays that use runtime block bytes (docs/systems/frontend.md): **Security** (block `+0x73`,
//! 0x555F30) and **Hostility** (`+0x72`, 0x555C10), refreshed by the plan view's draw code (0x4EE5B0) and derived
//! here from the world on demand, and **Crime hot spots** (`+0x76` / `+0x74`: `Tile_set_hot_spot` 0x61F7F0 and
//! `Week_end` 0x65FA00), read from the World's trouble counters (`trouble.rs`).
//!
//! A block's tile pointers are a plain 5 x 5 table at block `+0` (slot `col + 5*row`); the two functions look at
//! the 3 x 3 interior (slots 6..8, 11..13, 16..18; `+0x18` is slot 6).
//!
//! Verified in the emulator (EmuCall on fabricated blocks with the real vtables): 0x555C10 with five tiles of
//! kind 1 -> 187; 0x555F30 -> 1 (tests below). The people standing on a tile (tile `+0x20` list) are taken from the
//! objects' positions.
//!
//! Anchors ([`blocks`], run 50 d5, vtables 0x780AC0 / 0x781260 / 0x77F8B0 / 0x77FAC8 / 0x781A10 read with VtDump,
//! disassembly 0x61FB40 / 0x61FBB0 / 0x61FBE0 / 0x61FCA0 / 0x52D030 / 0x6FDAD0): a linked kind-3 / 9 part (class
//! 0x781260) forwards vt `+0x58` / `+0x5C` / `+0x60` / `+0x64` / `+0x90` / `+0xA8` / `+0xB0` / `+0x12C` / `+0xE4` to
//! its anchor `+0x6C`, so it shows the anchor's controller, owner, known bits, type and guards. Kinds 6 / 7 / 8
//! forward only the controller (vt `+0xA8` = 0x52D030 / 0x55ED70 / 0x6FDAD0: `Tile_anchor` of the tile's own bytes
//! `+4` / `+5`; the bytes themselves → `Tile_controller`, else vt `+0xA8` of the tile there) and kind 8 the guard
//! count ([`guard_tile`]); the owner (`+0xB0` `Tile_owner`), known bits (`+0x90`) and type are their own. The
//! controller tests `+0x58` / `+0x5C` go through vt `+0xA8`, the owner tests `+0x60` / `+0x64` through vt `+0xB0`.

use crate::world::{Class, ObjData, ObjId, Ref, World};

/// What one interior tile of a block contributes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TileIn {
    /// Tile kind `+7` (0 = none / street).
    pub kind: u8,
    /// Linked part of a multi-tile building (virtual `+0x11C` != 0).
    pub linked: bool,
    /// `+0x28` low nibble: bit g = "known to gang g" (virtual `+0x90`, 0x5256A0).
    /// Run 82 z: bits 4..7 = gangs 4..7 of a game of more gangs (`crate::gang_bits`; the record's bits 4..7 are not
    /// gang bits and are masked off).
    pub flags: u8,
    /// A controller (`+0x2C`, virtual `+0xA8`) exists.
    pub has_controller: bool,
    /// Attitude of the controller towards the selected gang (0x5A4400): `(hostility - fear + 256) >> 1`.
    pub attitude: u8,
    /// Virtual `+0x5C` / `+0x64`: the controller belongs to the selected gang / the selected gang owns the tile.
    pub ours: bool,
    /// Virtual `+0xE4` (0x524720): people of the tile's side standing on it, at most 15.
    pub guards: u8,
    /// Gang index of the controller (virtual `+0x58(g)`), 0xF = none.
    pub ctrl_gang: u8,
    /// Gang index of the owner (virtual `+0x60(g)`), 0xF = none.
    pub own_gang: u8,
    /// Virtual `+0x5C`: the controller belongs to the selected gang.
    pub ctrl_ours: bool,
    /// Virtual `+0x64`: the selected gang owns the tile.
    pub own_ours: bool,
    /// Business type index of the tile (Controlled Businesses; -1 = none), see [`type_index`].
    pub idx: i32,
    /// The same for the Building Types overlay (a kind-2 tile not known to the gang counts as the group base).
    pub idx_ty: i32,
}

fn flag(t: &TileIn, g: u8) -> bool {
    // 0x5256A0: `(+0x28 & (1 << g)) & 0xFFFFFF0F`: only bits 0..3 (bits 4..7 here: gangs 4..7, run 82 z)
    g < 8 && t.flags & (1 << g) != 0
}

/// `0x555C10`: block hostility `+0x72` = the controllers' attitude averaged (rounded up) over the interior tiles
/// that have a controller and are known to gang `g`; 0 without any.
pub fn hostility(tiles: &[TileIn; 9], g: u8) -> u8 {
    let (mut sum, mut n) = (0i32, 0i32);
    for t in tiles {
        let counts = match t.kind {
            1 | 2 | 4..=9 => true,
            3 => !t.linked,
            _ => false,
        };
        if counts && t.has_controller && flag(t, g) {
            n += 1;
            sum += i32::from(t.attitude);
        }
    }
    if n != 0 {
        sum = (sum - 1 + n) / n;
    }
    sum as u8
}

/// The tile whose `Tile_guard_count` 0x524720 answers vt `+0xE4` of the tile at (x, y): a kind-8 tile (0x6FDB50)
/// takes `Tile_anchor` 0x5C4610 of its own position bytes `+4` / `+5` (P): P itself → the tile at (x, y), else vt
/// `+0xE4` of the tile at that anchor (again by this rule); every other kind answers itself (a linked kind-3 / 9
/// part: its anchor, 0x6B7790). Emulator golden: tests/run35_roof_security.rs (run 35 N6).
pub fn guard_tile(map: &crate::map::Map, x: i32, y: i32) -> (i32, i32) {
    let (mut x, mut y) = (x, y);
    for _ in 0..8 {
        let Some(t) = map.tile(x, y) else { break };
        if t.kind != 8 {
            break;
        }
        let p = map.own_xy(x, y).unwrap_or((x, y));
        let a = crate::path::tile_anchor(map, p.0, p.1);
        if a == p {
            break;
        }
        (x, y) = a;
    }
    (x, y)
}

/// `0x555F30`: block security `+0x73` = the people count (virtual `+0xE4`) averaged (rounded up) over the interior
/// tiles that are controlled or owned by the selected gang; 0xFF (not drawn) without any.
pub fn security(tiles: &[TileIn; 9]) -> u8 {
    let (mut sum, mut n) = (0i32, 0i32);
    for t in tiles {
        let counts = match t.kind {
            1 | 2 | 4..=8 => true,
            3 | 9 => !t.linked,
            _ => false,
        };
        if counts && t.ours {
            n += 1;
            sum += i32::from(t.guards);
        }
    }
    if n == 0 {
        0xFF
    } else {
        ((sum - 1 + n) / n) as u8
    }
}

/// `0x558C70`: some interior tile of kind 1..10 is known to gang `g` (the Hostility overlay's filter; `g` = game
/// `+0x505`).
pub fn any_known(tiles: &[TileIn; 9], g: u8) -> bool {
    tiles.iter().any(|t| (1..11).contains(&t.kind) && flag(t, g))
}

/// Business type index of a building tile as 0x4EE5B0 computes it (group base of the economy `G+0x9BC + 4k` plus
/// the tile's own type byte; kind 2 adds the total `G+0x998`; kinds 4 and 5 and unknown kinds: -1).
/// `known`: the kind-2 tile is known to the selected gang (only the Building Types overlay asks).
/// Kinds 7 / 8 use the tile's own bytes (0x55EBD0, 0x6FD860), kind 3 its virtual `+0x12C` (a linked part's
/// 0x6B7600 forwards to the anchor: [`blocks`] passes the anchor's byte).
pub fn type_index(eco: &formats::save::economy::Economy, kind: u8, ty: i32, known: bool, building_types: bool) -> i32 {
    let gf = |k: usize| eco.group_first[k] as i32;
    match kind {
        1 => gf(2),
        2 if building_types && !known => gf(2),
        2 => ty + eco.total as i32,
        3 => gf(0) + ty,
        6 => gf(3),
        7 => ty + gf(5),
        8 => gf(6) + ty,
        9 => gf(7),
        10 => gf(4),
        _ => -1,
    }
}

/// Controlled Businesses (flag 0x20): `mode` is 0x544620 (0 all, 1 controlled only, 2 owned only), `filter` the
/// panel's type (0x5445F0, -1 = all).
pub fn controlled_hit(tiles: &[TileIn; 9], mode: u8, filter: i32) -> bool {
    tiles.iter().any(|t| {
        if !(1..11).contains(&t.kind) {
            return false;
        }
        let idx = if (mode == 0 || mode == 1) && t.ctrl_ours {
            t.idx
        } else if (mode == 0 || mode == 2) && t.own_ours && !t.ctrl_ours {
            t.idx
        } else {
            return false;
        };
        idx != -1 && (idx == filter || filter == -1)
    })
}

/// Building Types (flag 0x100): some tile has exactly the selected type index (`filter` -1 = the panel has none: it
/// then matches the kinds whose index is -1, as the original's comparison does).
pub fn building_types_hit(tiles: &[TileIn; 9], filter: i32) -> bool {
    tiles.iter().any(|t| (1..11).contains(&t.kind) && t.idx_ty == filter)
}

/// `0x556020(sel, g)`: an interior tile is controlled (`+0x58`) or owned (`+0x60`) by gang `g` and known to `sel`.
pub fn claims(tiles: &[TileIn; 9], sel: u8, g: u8) -> bool {
    tiles.iter().any(|t| t.kind != 0 && (t.ctrl_gang == g || t.own_gang == g) && flag(t, sel))
}

/// One block's edge byte of the Territory overlay (`0x5C3C80`, plane = gang `g`): 1 north, 2 south, 4 west, 8 east
/// segment, 0x10 / 0x20 / 0x40 / 0x80 the NW / SW / NE / SE corner pixels. `pres(dx, dy)` = presence byte
/// `+0x6A + g` != 0 of the block at that offset (false outside the map), `claim(dx, dy)` = [`claims`] of it.
/// The block of each claim call (`0x556020`, thiscall: `ECX` = the block) read from the disassembly
/// 0x5C3D69..0x5C4042 (run 50 d2): own block, west, east, north, south; each corner tests the vertical neighbour,
/// the horizontal one, then the diagonal, as here (also checked against the saved maps in `plan_overlay_saves`).
pub fn edge_byte(pres: &dyn Fn(i32, i32) -> bool, claim: &dyn Fn(i32, i32) -> bool) -> u8 {
    if !pres(0, 0) || !claim(0, 0) {
        return 0;
    }
    let mut b = 0xFu8;
    if pres(-1, 0) && claim(-1, 0) {
        b &= 0xB;
    }
    if pres(1, 0) && claim(1, 0) {
        b &= 0x7;
    }
    if pres(0, -1) && claim(0, -1) {
        b &= 0xE;
    }
    if pres(0, 1) && claim(0, 1) {
        b &= 0xD;
    }
    // (corner bit, vertical neighbour dy, horizontal neighbour dx)
    for (bit, dy, dx) in [(0x10u8, -1, -1), (0x20, 1, -1), (0x40, -1, 1), (0x80, 1, 1)] {
        if pres(0, dy) && pres(dx, 0) && !pres(dx, dy) && claim(0, dy) && claim(dx, 0) && !claim(dx, dy) {
            b |= bit;
        }
    }
    b
}

/// The values the overlays read for one block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlockOverlay {
    /// `+0x72`
    pub hostility: u8,
    /// `+0x73` (0xFF = nothing)
    pub security: u8,
    /// `+0x74`: the heat map of the last `Week_end` (`+0x76 * 255 / max over all blocks`).
    pub crime: u8,
    /// `+0x76`: hot-spot sets since the block was last cleared (as u16; the overlay tests != 0).
    pub hot: u16,
    /// `0x558C70`
    pub known: bool,
    /// The interior tiles (Controlled Businesses / Building Types / territory edges).
    pub tiles: [TileIn; 9],
    /// Edge byte of each gang plane (`G+0x988 + 4g`, 0x5C3C80), see [`edge_byte`].
    pub edges: [u8; crate::gang_slots::MAX_GANGS],
}

fn gang_index(w: &World, id: ObjId) -> Option<u8> {
    match &w.obj(id).data {
        ObjData::Gang(g) => Some(g.gang_index),
        _ => None,
    }
}

/// The gang index of a gang member (`+0x84 & 0x1F`; 0xF = none) via its gang reference `+0x74`.
fn member_gang(w: &World, id: ObjId) -> u8 {
    if let Some(g) = gang_index(w, id) {
        return g;
    }
    w.obj(id).link("+0x74").and_then(Ref::obj).and_then(|g| gang_index(w, g)).unwrap_or(0xF)
}

/// The `+0x84` gang bits (bits 0..4) of a hood / gang member, as 0x524720 compares them.
fn gang_bits(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.hood_base().map_or_else(|| member_gang(w, id), |h| (h.flags & 0x1F) as u8)
}

fn is_member(c: Class) -> bool {
    matches!(c, Class::T1C | Class::Hood | Class::Gang | Class::T1F)
}

fn building_bits28(b: &formats::save::city::TileBody) -> Option<u8> {
    use formats::save::city::TileBody::*;
    Some(match b {
        Kind1 { building }
        | Kind2 { building, .. }
        | Kind3 { building, .. }
        | Kind4 { building, .. }
        | Kind5 { building, .. }
        | Kind6 { building, .. }
        | Kind7 { building, .. }
        | Kind8 { building, .. }
        | Kind9 { building, .. }
        | Kind10 { building } => building.bits_28,
        _ => return None,
    })
}

/// The save tile whose `+0x2C` answers vt `+0xA8` (the controller) of save tile (bi, k): a linked kind-3 / 9 part
/// its anchor `+0x6C` ([`crate::tick::building_attack::part_anchor`]); kinds 6 / 7 / 8 (0x52D030 / 0x55ED70 /
/// 0x6FDAD0) `Tile_anchor` 0x5C4610 of the tile's own bytes `+4` / `+5`: the bytes themselves → this tile, else vt
/// `+0xA8` of the tile at the anchor (again by this rule); any other tile itself.
pub fn controller_tile(w: &World, map: &crate::map::Map, bi: usize, k: usize) -> (usize, usize) {
    let (mut bi, mut k) = (bi, k);
    for _ in 0..8 {
        let t = &w.game.city.blocks[bi].tiles[k];
        match t.kind {
            3 | 9 if t.a != -1 => return crate::tick::building_attack::part_anchor(w, bi, k).unwrap_or((bi, k)),
            6..=8 => {
                let p = (i32::from(t.base.b_4), i32::from(t.base.b_5));
                let a = crate::path::tile_anchor(map, p.0, p.1);
                if a == p {
                    return (bi, k);
                }
                match crate::tick::building_attack::save_tile(w, a.0 as i16, a.1 as i16) {
                    Some(n) => (bi, k) = n,
                    None => return (bi, k),
                }
            }
            _ => return (bi, k),
        }
    }
    (bi, k)
}

/// Every block's overlay values for the player's gang `sel` (slot), each interior tile read through its anchors
/// (module docs).
pub fn blocks(w: &World, sel: usize) -> Vec<BlockOverlay> {
    use std::collections::HashMap;
    let city = &w.game.city;
    let sel_boss = w.gangs.get(sel).map(|s| s.boss);
    let sel_idx = sel_boss.and_then(|b| gang_index(w, b)).unwrap_or(0);
    let local = if w.shared { sel as u8 } else { w.values.g_505 };
    // the people a tile's guard count looks at (class, gang)
    let mut at: HashMap<ObjId, (Class, u8)> = HashMap::new();
    for (i, o) in w.objects.iter().enumerate() {
        let id = ObjId(i as u32);
        let relevant = matches!(o.class, Class::T11 | Class::T12 | Class::T13 | Class::T14) || is_member(o.class);
        if !relevant || w.removed.contains(&id) || matches!(o.data.life_state(), Some(2 | 3)) {
            continue;
        }
        at.insert(id, (o.class, if is_member(o.class) { gang_bits(w, id) } else { 0xF }));
    }
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    let link = |bi: usize, k: usize| links.get(&(bi as u32, k as u8)).copied().unwrap_or((Ref::Null, Ref::Null));
    let map = w.place_map_shared();
    // The side of a tile as `Tile_guard_count` 0x524720 sees it: the owner gang (vt `+0xB0`), else the controller's
    // `+0x84` gang bits (vt `+0xA8`; a free hood's are its own group, run 35 N6), else 0xF.
    let side_of = |bi: usize, k: usize| -> u8 {
        let own = link(bi, k).1;
        if let Some(g) = own.obj().and_then(|o| gang_index(w, o)) {
            return g;
        }
        let (cb, ck) = controller_tile(w, &map, bi, k);
        match link(cb, ck).0.obj() {
            Some(c) if is_member(w.obj(c).class) => gang_bits(w, c),
            _ => 0xF,
        }
    };
    let mut out = Vec::with_capacity(city.blocks.len());
    for (bi, b) in city.blocks.iter().enumerate() {
        let mut tiles = [TileIn::default(); 9];
        let trouble = w.block_trouble(bi);
        for (k, t) in b.tiles.iter().enumerate() {
            // the interior slot by the block's tile order (the original walks the block's pointers; run 34 AC: not the
            // tiles' position bytes, which bug GX5 sets alike on a big building's inner tiles)
            let (col, row) = (k % 5, k / 5);
            let bwid = city.blocks_w as usize;
            let (tx, ty) = (((bi % bwid) * 5 + col) as i16, ((bi / bwid) * 5 + row) as i16);
            if !(1..4).contains(&col) || !(1..4).contains(&row) || !(1..11).contains(&t.kind) {
                continue;
            }
            let linked = (t.kind == 3 || t.kind == 9) && t.a != -1;
            // a linked part answers with its anchor's bytes (owner, known bits, type, guards); the controller by
            // [`controller_tile`]
            let (sb, sk) = if linked { crate::tick::building_attack::part_anchor(w, bi, k).unwrap_or((bi, k)) } else { (bi, k) };
            let st = &city.blocks[sb].tiles[sk];
            let (cb, ck) = controller_tile(w, &map, bi, k);
            let (ctl, own) = (link(cb, ck).0, link(sb, sk).1);
            let mut ti = TileIn { kind: t.kind, linked, flags: building_bits28(&st.body).map_or(0, |b| b & 0x0F | w.wide_bits.tile_known.get(&crate::gang_bits::tile_key(sb, sk)).copied().unwrap_or(0) << 4), ..TileIn::default() };
            ti.ctrl_gang = 0xF;
            ti.own_gang = 0xF;
            if let Some(c) = ctl.obj() {
                ti.has_controller = true;
                let co = w.obj(c);
                if let Some(a) = co.data.actor() {
                    let g = usize::from(sel_idx.min(3));
                    let h = i32::from(a.hostility[g]);
                    let f = i32::from(a.fear[g]);
                    ti.attitude = ((h - f + 0x100) >> 1) as u8;
                }
                if is_member(co.class) {
                    ti.ctrl_gang = member_gang(w, c);
                    let g = if co.class == Class::Gang { Some(c) } else { co.link("+0x74").and_then(Ref::obj) };
                    ti.ours = g.is_some() && g == sel_boss;
                    ti.ctrl_ours = ti.ours;
                }
            }
            if let Some(o) = own.obj() {
                if Some(o) == sel_boss {
                    ti.ours = true;
                    ti.own_ours = true;
                }
                if let Some(g) = gang_index(w, o) {
                    ti.own_gang = g;
                }
            }
            // 0x524720 walks the tile's object list (`Tile_first_object`, tile `+0x20`): people inside a building
            // are not on it (run 35 N6, emulator golden tests/run35_roof_security.rs). Vt `+0xE4`: a linked part
            // counts at its anchor (0x6B7790), kind 8 at [`guard_tile`] (0x6FDB50), each with that tile's side.
            let (gx, gy) = if linked {
                ((bi % bwid * 5 + sk % 5) as i32, (bi / bwid * 5 + sk / 5) as i32)
            } else {
                guard_tile(&map, i32::from(tx), i32::from(ty))
            };
            let side = match crate::tick::building_attack::save_tile(w, gx as i16, gy as i16) {
                Some((gb, gk)) => side_of(gb, gk),
                None => side_of(sb, sk),
            };
            let n = w
                .tile_people
                .at(gx as i16, gy as i16)
                .iter()
                .filter_map(|o| at.get(o))
                .filter(|&&(c, g)| if is_member(c) { g == side } else { side == 0xF })
                .count();
            ti.guards = n.min(15) as u8;
            let ty = match &st.body {
                formats::save::city::TileBody::Kind2 { k2, .. } => i32::from(k2.b_54),
                formats::save::city::TileBody::Kind3 { k3, .. } => i32::from(k3.b_44),
                formats::save::city::TileBody::Kind7 { v_44, .. } => v_44[0] as i32,
                formats::save::city::TileBody::Kind8 { b_44, .. } => i32::from(*b_44),
                _ => 0,
            };
            let known = local < 4 && ti.flags & (1 << local) != 0;
            ti.idx = type_index(&w.game.economy, t.kind, ty, known, false);
            ti.idx_ty = type_index(&w.game.economy, t.kind, ty, known, true);
            tiles[(row - 1) * 3 + (col - 1)] = ti;
        }
        out.push(BlockOverlay { hostility: hostility(&tiles, local), security: security(&tiles), crime: trouble.heat, hot: trouble.count as u16, known: any_known(&tiles, local), tiles, edges: [0; crate::gang_slots::MAX_GANGS] });
    }
    let (bw, bh) = (city.blocks_w as i32, city.blocks_h as i32);
    let pres = |x: i32, y: i32, g: usize| {
        (0..bw).contains(&x) && (0..bh).contains(&y) && city.blocks[(y * bw + x) as usize].v_6a.bytes().get(g).is_some_and(|&v| v != 0)
    };
    let claim: Vec<[bool; crate::gang_slots::MAX_GANGS]> = out.iter().map(|b| std::array::from_fn(|g| claims(&b.tiles, local, g as u8))).collect();
    for y in 0..bh {
        for x in 0..bw {
            // run 82 z: every gang slot in play (the original's four in a game of up to four gangs)
            for g in 0..w.gang_bytes() {
                let e = edge_byte(&|dx, dy| pres(x + dx, y + dy, g), &|dx, dy| {
                    let (nx, ny) = (x + dx, y + dy);
                    (0..bw).contains(&nx) && (0..bh).contains(&ny) && claim[(ny * bw + nx) as usize][g]
                });
                out[(y * bw + x) as usize].edges[g] = e;
            }
        }
    }
    out
}

/// The local gang's rival-claims grid (gang `+0x53C`, 40 × 32 blocks) as `Plan_territory_edges` 0x5C3C80 builds it:
/// bit (x, y) set when for some gang g != `sel` (game `+0x505`) the block's presence byte `+0x6A + g` is non-zero and
/// [`claims`]`(block, sel, g)` (an interior tile controlled or owned by g and known to `sel`). The same test opens
/// the block's edge byte for plane g ([`edge_byte`]), so the grid is the union of the rival planes' non-zero blocks.
/// One bool per block (row-major, `blocks_w` wide).
pub fn rival_claims(w: &World, out: &[BlockOverlay]) -> Vec<bool> {
    claims_for(w, out, w.values.g_505)
}

fn claims_for(w: &World, out: &[BlockOverlay], sel: u8) -> Vec<bool> {
    w.game
        .city
        .blocks
        .iter()
        .zip(out)
        .map(|(b, o)| (0..4u8).any(|g| g != sel && b.v_6a[usize::from(g)] != 0 && claims(&o.tiles, sel, g)))
        .collect()
}

/// `Plan_territory_edges` 0x5C3C80 (thiscall on the game; only caller `Organiser_open_headers` 0x5FD8A0, so it runs
/// each time the organiser opens: at a game's start or load and at every week's end): rewrites the four edge planes
/// `G+0x988 + 4g` (save chunk 3, [`BlockOverlay::edges`]) and the local gang's (game `+0x210`) rival-claims grid
/// `+0x53C` ([`rival_claims`]: cleared first by `BitGrid_clear`, then a bit per block). No game random numbers.
///
/// After bug GX9 has shifted game `+0x210` (run 51 o, disassembly 0x5C3CB0..0x5C3CC7: `ECX = [game+0x210] + 0x53C`
/// for `BitGrid_clear` 0x411F40, the same `this` for `BitGrid_set` 0x411E80) the grid header `{data, w, h}` is read
/// from the bytes below the real one ([`gx9_stray_grid`]): the real `+0x53C` grid is not touched, the edge planes
/// (game fields) are written as usual.
pub fn territory_edges(w: &mut World) {
    if w.shared {
        // The claim grids belong to individual gangs. Only the first human writes the legacy shared planes.
        let mut first = true;
        for g in 0..w.gang_bytes() {
            if w.human_actor(g as u8) {
                edges_for(w, g, first);
                first = false;
            }
        }
    } else {
        edges_for(w, usize::from(w.values.g_505), true);
    }
}

fn edges_for(w: &mut World, sel: usize, planes: bool) {
    let v = blocks(w, sel.min(w.gangs.len().saturating_sub(1)));
    let rivals = claims_for(w, &v, sel as u8);
    let n = w.game.city.blocks.len();
    let gangs = if planes { w.gang_bytes() } else { 0 };
    for (g, plane) in w.game.block_maps.maps.iter_mut().enumerate().take(gangs) {
        plane.clear();
        plane.extend(v.iter().map(|b| b.edges[g]));
        plane.resize(n, 0);
    }
    if crate::player_pointer::shift(w).is_some_and(|s| s != 0) {
        return;
    }
    let bw = w.game.city.blocks_w as i32;
    let Some(boss) = w.gangs.get(sel).map(|g| g.boss) else { return };
    if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
        d.grid_a.data.iter_mut().for_each(|b| *b = 0);
        for (i, _) in rivals.iter().enumerate().filter(|(_, &r)| r) {
            crate::plans::gset(&mut d.grid_a, i as i32 % bw, i as i32 / bw);
        }
    }
}

/// The rival-claims grid `Plan_territory_edges` 0x5C3C80 works on after bug GX9 has shifted game `+0x210` by
/// [`crate::player_pointer::shift`] (`None` while the pointer is intact): the `BitGrid` header `data` / `w` / `h`
/// (`+0`, `+4`, `+8`) at the shifted `+0x53C`, i.e. in the emulator's layout (shift 0x2F) the real gang's bytes
/// `+0x50D..+0x518` (tax bytes 1-3, tax paid, cash, allowance byte 0: [`crate::player_pointer::read_u32`]), and
/// whether the original writes through `data`: `BitGrid_clear` 0x411F40 zeroes `(w * h) >> 3` bytes (signed product,
/// arithmetic shift; a negative count runs on as unsigned), `BitGrid_set` 0x411E80 sets a bit for a rival block
/// `(x, y)` with `0 <= x < w` and `0 <= y < h` (signed). `data` is not a buffer of the game, so a write is an access
/// violation or a stray write somewhere in memory (not modelled); without a write the call changes nothing.
pub fn gx9_stray_grid(w: &World) -> Option<(u32, u32, u32, bool)> {
    let s = crate::player_pointer::shift(w).filter(|&s| s != 0)?;
    let sel = usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1));
    let boss = w.gangs.get(sel)?.boss;
    let ObjData::Gang(d) = &w.obj(boss).data else { return None };
    let rd = |off| crate::player_pointer::read_u32(d, s, off);
    let (data, gw, gh) = (rd(0x53C), rd(0x540), rd(0x544));
    let count = (gw as i32).wrapping_mul(gh as i32) >> 3;
    let v = blocks(w, sel);
    let bw = (w.game.city.blocks_w as i32).max(1);
    let set = rival_claims(w, &v).iter().enumerate().any(|(i, &r)| {
        let (x, y) = (i as i32 % bw, i as i32 / bw);
        r && x < gw as i32 && y < gh as i32
    });
    Some((data, gw, gh, count != 0 || set))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(kind: u8, flags: u8, ctl: Option<u8>) -> TileIn {
        TileIn { kind, flags, has_controller: ctl.is_some(), attitude: ctl.unwrap_or(0), ..TileIn::default() }
    }

    /// Emulator oracle (EmuCall 555c10, fabricated block; hostility/fear (200,50), (100,150), (255,0) give
    /// attitudes 203, 103, 255; a tile known only to gang 1 and a tile without controller are ignored): +0x72 = 187.
    #[test]
    fn hostility_golden() {
        let mut v = [TileIn::default(); 9];
        v[0] = t(1, 1, Some(203));
        v[1] = t(1, 1, Some(103));
        v[2] = t(1, 1, Some(255));
        v[3] = t(1, 2, Some(255));
        v[4] = t(1, 1, None);
        assert_eq!(hostility(&v, 0), 187);
        assert_eq!(hostility(&[TileIn::default(); 9], 0), 0);
    }

    /// Emulator oracle (EmuCall 555f30): own tiles with 2, 1, 0 own people and one with a rival's man -> +0x73 = 1
    /// ((3 - 1 + 4) / 4); no own tile -> 0xFF (code reading).
    #[test]
    fn security_golden() {
        let mut v = [TileIn::default(); 9];
        for (i, g) in [2u8, 1, 0, 0].into_iter().enumerate() {
            v[i] = TileIn { kind: 1, ours: true, guards: g, ..TileIn::default() };
        }
        assert_eq!(security(&v), 1);
        assert_eq!(security(&[TileIn::default(); 9]), 0xFF);
    }
}
