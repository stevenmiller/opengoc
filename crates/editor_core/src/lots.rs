// SPDX-License-Identifier: GPL-3.0-or-later
//! Phase 3 (docs/map_editor.md §13, run 67 j): **Split a lot group into parks**. A lot group (blocks of types
//! 0x19..=0x21 / 0x3E..=0x43 with no street on the edges between them: `Economy_new_big_lots` 0x5394A0 / `pick_lot`
//! 0x539F60 in `Game_new_city` 0x654C50) becomes one park block per block, as `Block_build_small_lots` 0x54C090
//! builds a type-0 block: the pavement ring `Block_lay_pavement_ring` 0x54AE60(0xF) (corners 5 / 4 / 6 / 7, rows 3 /
//! 2, columns 1 / 0) and one of the eight park layouts. Every tile of each block is copied from a park block of the
//! same city (the template: its ring and inner tiles, look draws and street furniture of 0x548E50, which depend only on
//! the block's own tiles, type, value and the river table), with its own position bytes.
//!
//! The road network changes, so the junctions follow the generator's rule (0x5382B0 after the re-kinding,
//! `sim::new_city::world_map::junctions`): a street tile of kind 4..=7 / 0xC..=0xF makes the 2 x 2 tiles at its block
//! corner (1 wide on the map edge) junction tiles (`TileKind0B`, flag `+0x2C` 0x10, `+0x30` = [`junction_bits`]), and
//! the first of them in the scan makes the vertex's junction object (`Junction_ctor` 0x47C390 + `Junction_set_kind`
//! 0x47C7C0: [`junction_object`]). The new park rings put corner kinds on every vertex around the group, so the
//! vertices inside the group (no junction before) get their four junction tiles and a new table entry; tiles of the
//! neighbours at such a vertex become junction tiles too (the original replaces any tile class there; refused unless
//! it is a street tile). Beside the tram avenues the re-kinding of 0x5382B0 is redone (run 68 c, `crate::avenue`);
//! beside the river (0x13..=0x18) and the railway (0x26..=0x28) nothing but the junction tiles changes (run 69 g:
//! their `Block_set_type` 0x545A40 builders read no neighbour, 0x5382B0 re-kinds no tile of a block beside them, and
//! 0x548E50 reads the river flags only on re-kinded ring tiles, [`middle_flags`]). Refused: groups holding a block of
//! another type, but for the church of the step-8 two-block lots (run 69 h, [`is_church_type`]): the church block
//! (type 0x44..=0x46, game `+0x2486 + 6k`, record [`City::church_record`]) is split with its group once the app has
//! removed the church's door tile with the original's `Building_remove_destroyed` 0x557AF0 (its priest, type 0x18
//! and the tile's controller, retires: `Tile_set_controller(0)`); the two door-less church tiles left go with the
//! park, and the record becomes unset (-1, -1) as for a quadrant without a lot (`+0x2486` is read only by
//! `Game_new_city` step 17 and the save / load code: Ghidra field scan, run 69 h).
//!
//! Run 68 b, the reverse (docs/map_editor.md §14): [`City::merge_lot`] makes a rectangle of park / cleared blocks one
//! lot group, every block taking the 25 tiles and the block type of the same place of a template lot group of that
//! shape (the masks of `big_lots` 0x5394A0 depend only on the shape; the decorations, fence pieces and looks are
//! the template's draws); the vertices inside lose their junction tiles and objects (refused while a queue holds one).

use std::collections::HashMap;

use formats::save::city::{Slot, Tile, TileBody};

use crate::avenue::JunctionPass;
use crate::blocks::junction_bits;
use crate::{refuse, City, Result, BLOCK};

/// Lot block types (0x5394A0 `lot_type` / 0x539F60: 0x19..=0x21, 0x3E..=0x43).
pub fn is_lot_type(t: u32) -> bool {
    matches!(t, 0x19..=0x21 | 0x3E..=0x43)
}

/// The church block types of the step-8 two-block lots (`Economy_new` 0x5330C0 step 8: `Block_set_type` 0x44 /
/// 0x45 / 0x46 on the block of game `+0x2486 + 6k`, over its lot tiles; tiles (1, 2), (2, 2), (3, 2) are the church,
/// kind 7 with `+0x44` = 1, its door tile (3, 2) run by the priest of `Game_new_city` step 17).
pub fn is_church_type(t: u32) -> bool {
    matches!(t, 0x44..=0x46)
}

/// The church tiles of a step-8 church block ((1, 2), (2, 2), (3, 2), `5 * row + column`).
pub const CHURCH_TILES: [usize; 3] = [11, 12, 13];

/// The index of the first step-8 lot record (game `+0x2486` = `recs_23f0[25]`, four records, one per quadrant).
pub const CHURCH_RECORD: usize = 25;

/// The street kind `Block_lay_pavement_ring` 0x54AE60(0xF) gives tile `k` (`5 · row + column`), `None` inside.
pub fn ring_kind(k: usize) -> Option<u8> {
    let (c, r) = (k % 5, k / 5);
    Some(match (c, r) {
        (0, 0) => 5,
        (4, 0) => 4,
        (0, 4) => 6,
        (4, 4) => 7,
        (_, 0) => 3,
        (_, 4) => 2,
        (0, _) => 1,
        (4, _) => 0,
        _ => return None,
    })
}

pub(crate) fn street_kind(t: &Tile) -> Option<u8> {
    match &t.body {
        TileBody::Kind0 { b_29, .. } | TileBody::Kind0B { b_29, .. } => Some(*b_29),
        _ => None,
    }
}

fn is_junction(t: &Tile) -> bool {
    matches!(t.body, TileBody::Kind0B { .. })
}

/// The junction tile at (x, y) (`on`) or a plain street tile: class `TileKind0B` (`b` = 1, `+0x2C` 0x10, `+0x30` the
/// packed [`junction_bits`]) or `Kind0` (`b` = 0, flag cleared). Other tile classes are left alone.
/// `large`: [`City::large_stride`](crate::City::large_stride) (run 82 j: a Fan large city's wide word).
pub(crate) fn set_junction(t: &mut Tile, x: u32, y: u32, on: bool, cols: &[i32], rows: &[i32], large: Option<i32>) {
    let (b_29, b_28, mut bits_2c) = match &t.body {
        TileBody::Kind0 { b_29, b_28, bits_2c } | TileBody::Kind0B { b_29, b_28, bits_2c, .. } => (*b_29, *b_28, *bits_2c),
        _ => return,
    };
    if on {
        bits_2c[0] |= 0x10;
        t.b = 1;
        t.body = TileBody::Kind0B { b_29, b_28, bits_2c, bits_30: crate::blocks::junction_word(x as i32, y as i32, cols, rows, large) };
    } else {
        bits_2c[0] &= !0x10;
        t.b = 0;
        t.body = TileBody::Kind0 { b_29, b_28, bits_2c };
    }
}

/// The junction object 0x673970 makes for the tile (x, y) (`sim::new_city::world_map::junction_object`, which
/// `editor_core` cannot depend on): `Junction_ctor` 0x47C390 then `Junction_set_kind` 0x47C7C0 by the tile's corner
/// `c` (bits 2..4 of [`junction_bits`]), its block column / row being a tram avenue (`col` / `row`) and the map edge
/// (`w` × `h` tiles); the go-mask pairs are 0 as the generator leaves them.
pub fn junction_object(x: i32, y: i32, bits: u32, col: bool, row: bool, w: i32, h: i32) -> Slot {
    let c = (bits >> 2) & 7;
    let (lx, ly) = (x < w - 1, y < h - 1);
    let kind: Option<u8> = match (col, row) {
        (true, true) => Some(0),
        (true, false) => match c {
            0 => Some(if ly { 1 } else { 3 }),
            3 => Some(2),
            _ => None,
        },
        (false, true) => match c {
            0 => Some(if lx { 4 } else { 6 }),
            1 => Some(5),
            _ => None,
        },
        (false, false) => match c {
            0 => Some(match (lx, ly) {
                (true, true) => 7,
                (true, false) => 0xB,
                (false, true) => 9,
                (false, false) => 0xE,
            }),
            1 => Some(if ly { 8 } else { 0xF }),
            2 => Some(0xC),
            3 => Some(if lx { 0xA } else { 0xD }),
            _ => None,
        },
    };
    const LANES: [u8; 16] = [0x2D, 0x15, 0xD, 0xD, 0x2A, 0x29, 0x29, 0x12, 0x11, 0x11, 0xA, 0xA, 9, 9, 9, 9];
    let ((kind, x, y), v) = kind.map_or(((0, 0, 0), 0), |k| ((k, x as u16, y as u16), LANES[usize::from(k)]));
    let packed_4 = (v & 7) << 5 | ((v >> 3) & 7) << 2 | ((v >> 6) & 1) << 1 | (v >> 7) & 1;
    Slot { kind, x, y, packed_4, pairs: [[0; 2]; 4] }
}

/// The river flags of 0x548E50 (`[b6, b7, b8, b9]`, [`City::river_flags`]) that the street furniture of a block with
/// these ring kinds reads (`(k, kind)`, `k = 5 · row + column`): the middle tile of a line of kind 8 / 9 (row 2: b6 /
/// b7) or 0xA / 0xB (column 2: b8 / b9) puts a lamp there by the flag when the line's ends are not the matching
/// corners (`sim::new_city::finish::block_extras_with`). The plain ring has none of these kinds.
pub(crate) fn middle_flags(ring: &[(usize, Option<u8>)]) -> Vec<usize> {
    let mut v: Vec<usize> = ring
        .iter()
        .filter_map(|&(k, kind)| match kind? {
            8 if k / 5 == 2 => Some(0),
            9 if k / 5 == 2 => Some(1),
            0xA if k % 5 == 2 => Some(2),
            0xB if k % 5 == 2 => Some(3),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// What [`City::split_lot`] changes (from [`City::check_split_lot`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotSplit {
    /// The blocks of the lot group (block coordinates), rows outer.
    pub blocks: Vec<(u32, u32)>,
    /// The park block each of them copies (the given template, or for a block facing a tram avenue the nearest park
    /// with its re-kinded ring).
    pub templates: Vec<(u32, u32)>,
    /// Avenue blocks whose edge kinds change (run 68 c) and the template avenue block each copies.
    pub avenue: Vec<((u32, u32), (u32, u32))>,
    /// Every tile the edit changes: all tiles of the group and of the changed avenue blocks, then neighbour tiles
    /// that become junction tiles.
    pub tiles: Vec<(u32, u32)>,
    /// The tiles whose street layout changes (street kind, class byte, tile class or junction state): the app
    /// refuses the edit when anyone stands there or a vehicle names one.
    pub changed: Vec<(u32, u32)>,
    /// Neighbour tiles (outside the group) that become junction tiles.
    pub new_junction_tiles: Vec<(u32, u32)>,
    /// Junction table slots made (vertex index `cy · 41 + cx`).
    pub new_slots: Vec<usize>,
}

/// What [`City::merge_lot`] changes (from [`City::check_merge_lot`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotMerge {
    /// The blocks that become the lot group (block coordinates), rows outer.
    pub blocks: Vec<(u32, u32)>,
    /// The template lot group's blocks, in the same order (block `blocks[i]` takes the tiles of `template[i]`).
    pub template: Vec<(u32, u32)>,
    /// Avenue blocks whose edge kinds change (run 68 c) and the template avenue block each copies (in the template
    /// city when its layout fits, else in this city).
    pub avenue: Vec<((u32, u32), (u32, u32))>,
    /// Every tile the edit changes: all tiles of the blocks, then neighbour tiles whose junction class changes.
    pub tiles: Vec<(u32, u32)>,
    /// The tiles whose street layout changes (street kind `+0x29`, class byte `+0x28`, tile class or junction state;
    /// not the look or furniture): the app refuses the edit when anyone stands there or a vehicle names one.
    pub changed: Vec<(u32, u32)>,
    /// Neighbour tiles (outside the blocks) that become junction tiles / stop being junction tiles.
    pub junction_on: Vec<(u32, u32)>,
    pub junction_off: Vec<(u32, u32)>,
    /// Junction table slots made / removed (vertex index `cy · 41 + cx`).
    pub new_slots: Vec<usize>,
    pub removed_slots: Vec<usize>,
}

/// What a Split / Merge writes (run 68 c, from `City::rebuild`).
struct Rebuild {
    /// Each replaced block: its 25 tiles (position bytes and junction class set) and its type; the edited blocks,
    /// then the avenue blocks.
    blocks: Vec<((u32, u32), Vec<Tile>, u32)>,
    /// (avenue block, its template block, index of the source city).
    avenue: Vec<((u32, u32), (u32, u32), usize)>,
    tiles: Vec<(u32, u32)>,
    changed: Vec<(u32, u32)>,
    junction_on: Vec<(u32, u32)>,
    junction_off: Vec<(u32, u32)>,
    /// New table slots and the tile (first in the scan) that makes each object.
    new_slots: Vec<(usize, (u32, u32))>,
    removed_slots: Vec<usize>,
}

impl City {
    pub(crate) fn tile_ref(&self, x: u32, y: u32) -> &Tile {
        let bw = self.size_blocks().0;
        &self.save.game.city.blocks[((y / BLOCK) * bw + x / BLOCK) as usize].tiles[((y % BLOCK) * BLOCK + x % BLOCK) as usize]
    }


    /// The edge `d` (0 north, 1 west, 2 south, 3 east) of block `b` has a street: the middle tile of that edge holds a
    /// ring / re-kinded street kind (0..=0x14). Lot blocks without that edge hold a fence (0x38..) or the fill 0x29.
    fn edge_street(&self, b: (u32, u32), d: usize) -> bool {
        let k = [2, 10, 22, 14][d];
        let bw = self.size_blocks().0;
        let t = &self.save.game.city.blocks[(b.1 * bw + b.0) as usize].tiles[k];
        matches!(street_kind(t), Some(0..=0x14))
    }

    /// The lot group of block `b`: the lot blocks reached over edges without a street. Refused when an edge without
    /// a street leads off the map or to a block of another type (a building on the lot: the church of a step-8
    /// two-block lot, `+0x2486`, which only [`City::lot_group_split`] takes).
    pub fn lot_group(&self, b: (u32, u32)) -> Result<Vec<(u32, u32)>> {
        self.lot_group_in(b, false)
    }

    /// [`City::lot_group`] that also takes the church block of a step-8 two-block lot ([`is_church_type`]; `b` may
    /// be the church block itself): the group Split makes parks of (run 69 h).
    pub fn lot_group_split(&self, b: (u32, u32)) -> Result<Vec<(u32, u32)>> {
        self.lot_group_in(b, true)
    }

    /// The tile positions among the city plan records `recs_23f0` (`sim::new_city::template::civic_records`): the six
    /// civic buildings (0..=5), the station and the docks tile (35, 36). The other records hold block positions
    /// (centre, landmarks, the type-4 / 7 / 0x39 blocks, the step-8 lots, the docks block), which Split / Merge do
    /// not compare with tiles (run 69 h: block (1, 5)'s tile (5, 28) is no civic position because a record holds the
    /// block (5, 28)). The block records are read by `Economy_new` / `Game_new_city` and the save / load code only.
    pub(crate) fn civic_tiles(&self) -> Vec<(u16, u16)> {
        let r = &self.save.game.city.recs_23f0;
        r.iter().enumerate().filter(|(i, _)| *i <= 5 || *i >= 35).map(|(_, r)| (r.a, r.b)).collect()
    }

    /// The record `recs_23f0[25 + k]` (game `+0x2486 + 6k`) naming block `b` as the church block of a step-8 lot.
    pub fn church_record(&self, b: (u32, u32)) -> Option<usize> {
        let r = &self.save.game.city.recs_23f0;
        (CHURCH_RECORD..CHURCH_RECORD + 4).find(|&i| r.get(i).is_some_and(|r| (u32::from(r.a), u32::from(r.b)) == b))
    }

    fn lot_group_in(&self, b: (u32, u32), churches: bool) -> Result<Vec<(u32, u32)>> {
        let (bw, bh) = self.size_blocks();
        let ty = |b: (u32, u32)| self.save.game.city.blocks[(b.1 * bw + b.0) as usize].v_64;
        let member = |t: u32| is_lot_type(t) || (churches && is_church_type(t));
        if !member(ty(b)) {
            if is_church_type(ty(b)) {
                return refuse(format!(
                    "block ({}, {}) (type {:#x}) holds the church of a step-8 two-block lot (its priest, game +0x2486): it is no template lot group (a new church would need a new priest, Person18_ctor)",
                    b.0,
                    b.1,
                    ty(b)
                ));
            }
            return refuse(format!("block ({}, {}) has type {:#x}: not a lot block (0x19..0x21, 0x3E..0x43)", b.0, b.1, ty(b)));
        }
        let mut group = vec![b];
        let mut i = 0;
        while i < group.len() {
            let c = group[i];
            i += 1;
            for d in 0..4 {
                if self.edge_street(c, d) {
                    continue;
                }
                let n = match d {
                    0 if c.1 > 0 => (c.0, c.1 - 1),
                    1 if c.0 > 0 => (c.0 - 1, c.1),
                    2 if c.1 + 1 < bh => (c.0, c.1 + 1),
                    3 if c.0 + 1 < bw => (c.0 + 1, c.1),
                    _ => return refuse(format!("lot block ({}, {}) has no street on the map edge", c.0, c.1)),
                };
                if !member(ty(n)) {
                    if is_church_type(ty(n)) {
                        return refuse(format!(
                            "the lot group of block ({}, {}) holds block ({}, {}) (type {:#x}), the church of a step-8 two-block lot (its priest, game +0x2486): no template (a new church would need a new priest, Person18_ctor); Split takes such a group",
                            b.0, b.1, n.0, n.1, ty(n)
                        ));
                    }
                    return refuse(format!(
                        "the lot group of block ({}, {}) holds block ({}, {}) of type {:#x} (a building on the lot): only plain lot groups can be split",
                        b.0, b.1, n.0, n.1, ty(n)
                    ));
                }
                if !group.contains(&n) {
                    group.push(n);
                }
            }
        }
        group.sort_by_key(|&(x, y)| (y, x));
        Ok(group)
    }

    /// A park block whose 25 tiles are exactly the generator's park block: type 0, the ring of 0x54AE60(0xF) with its
    /// own kinds (no re-kinding), the inner tiles park paths / free kind-10 tiles.
    fn check_split_template(&self, tb: (u32, u32)) -> Result<()> {
        self.check_template(tb)?;
        let bw = self.size_blocks().0;
        let blk = &self.save.game.city.blocks[(tb.1 * bw + tb.0) as usize];
        for (k, t) in blk.tiles.iter().enumerate() {
            if let Some(want) = ring_kind(k) {
                if street_kind(t) != Some(want) {
                    return refuse(format!("park block ({}, {}): ring tile {k} has street kind {:?}, the plain ring {want:#x} (re-kinded beside an avenue / bridge)", tb.0, tb.1, street_kind(t)));
                }
            }
        }
        Ok(())
    }

    /// The block `b` faces a tram avenue block that re-kinds its streets (0x5382B0): a column block 0x23 / 0x24 in a
    /// tram column to the west / east, a row block 0x22 / 0x24 / 0x29 in a tram row to the north / south.
    pub(crate) fn faces_avenue(&self, b: (u32, u32)) -> bool {
        let (bw, bh) = self.size_blocks();
        let (cols, rows) = self.tram_cols_rows();
        let col = |x: u32, y: u32| cols.contains(&(x as i32)) && matches!(self.block_type((x, y)), 0x23 | 0x24);
        let row = |x: u32, y: u32| rows.contains(&(y as i32)) && matches!(self.block_type((x, y)), 0x22 | 0x24 | 0x29);
        (b.0 > 0 && col(b.0 - 1, b.1)) || (b.0 + 1 < bw && col(b.0 + 1, b.1)) || (b.1 > 0 && row(b.0, b.1 - 1)) || (b.1 + 1 < bh && row(b.0, b.1 + 1))
    }

    /// A street tile of kind `k` of this city to take a re-kinded tile's look from (0x711AE0's three draws make the
    /// look of the kind, whatever the tile's place): the first one in a lot block, else in any block.
    fn look_donor(&self, k: u8) -> Option<&Tile> {
        let blocks = &self.save.game.city.blocks;
        let find = |lot: bool| blocks.iter().filter(|b| is_lot_type(b.v_64) == lot).flat_map(|b| b.tiles.iter()).find(|t| street_kind(t) == Some(k));
        find(true).or_else(|| find(false))
    }

    /// The common part of Split and Merge: `blocks` (block, its 25 new tiles, its new type) replace the blocks; the
    /// avenue edge tiles in `post` (kinds after the re-kinding, [`City::rekind_near`]) that change take their whole
    /// avenue block from a template avenue block of `sources` (same type, the same 25 street kinds after the edit, the
    /// same class bytes elsewhere, the same river flags and land value band: 0x548E50's furniture of that block is then
    /// the generator's); junction tiles from the whole-map scan of 0x5382B0 on the new kinds; table slots made / removed.
    fn rebuild(&self, mut blocks: Vec<((u32, u32), Vec<Tile>, u32)>, post: &HashMap<(u32, u32), Option<u8>>, sources: &[&City]) -> Result<Rebuild> {
        let (bw, _) = self.size_blocks();
        let (w, h) = self.size_tiles();
        let (cols, rows) = self.tram_cols_rows();
        let large = self.large_stride();
        let edited: Vec<(u32, u32)> = blocks.iter().map(|b| b.0).collect();
        // the avenue blocks whose edge kinds change
        let mut avenue_blocks: Vec<(u32, u32)> = post.keys().map(|&(x, y)| (x / BLOCK, y / BLOCK)).filter(|b| !edited.contains(b)).collect();
        avenue_blocks.sort_by_key(|&(x, y)| (y, x));
        avenue_blocks.dedup();
        let class = |t: &Tile| match &t.body {
            TileBody::Kind0 { b_28, .. } | TileBody::Kind0B { b_28, .. } => Some(*b_28),
            _ => None,
        };
        let mut avenue = Vec::new();
        for ab in avenue_blocks {
            let blk = &self.save.game.city.blocks[(ab.1 * bw + ab.0) as usize];
            let pos = |k: usize| (ab.0 * BLOCK + (k % 5) as u32, ab.1 * BLOCK + (k / 5) as u32);
            let want: Vec<Option<u8>> = (0..25).map(|k| post.get(&pos(k)).copied().unwrap_or_else(|| street_kind(&blk.tiles[k]))).collect();
            if (0..25).all(|k| want[k] == street_kind(&blk.tiles[k])) {
                continue;
            }
            let (flags, band) = (self.river_flags(ab.0, ab.1), blk.b_68 / 0x33);
            let mut found = None;
            'src: for (si, src) in sources.iter().enumerate() {
                let (sw, sh) = src.size_blocks();
                let mut cand: Vec<(u32, u32)> = (0..sh).flat_map(|y| (0..sw).map(move |x| (x, y))).collect();
                cand.sort_by_key(|b| b.0.abs_diff(ab.0) + b.1.abs_diff(ab.1));
                for cb in cand {
                    let sb = &src.save.game.city.blocks[(cb.1 * sw + cb.0) as usize];
                    if sb.v_64 != blk.v_64 || sb.b_68 / 0x33 != band || src.river_flags(cb.0, cb.1) != flags {
                        continue;
                    }
                    let ok = (0..25).all(|k| street_kind(&sb.tiles[k]) == want[k] && (post.contains_key(&pos(k)) || class(&sb.tiles[k]) == class(&blk.tiles[k])));
                    if ok {
                        found = Some((si, cb, sb.tiles.clone()));
                        break 'src;
                    }
                }
            }
            let Some((si, cb, tiles)) = found else {
                return refuse(format!(
                    "avenue block ({}, {}) (type {:#x}) gets the edge kinds {:x?}: no avenue block of the template city has them (its furniture and looks are taken from one)",
                    ab.0, ab.1, blk.v_64, want
                ));
            };
            blocks.push((ab, tiles, blk.v_64));
            avenue.push((ab, cb, si));
        }
        for (b, tiles, _) in &mut blocks {
            for (k, t) in tiles.iter_mut().enumerate() {
                let (x, y) = (b.0 * BLOCK + k as u32 % BLOCK, b.1 * BLOCK + k as u32 / BLOCK);
                t.base.b_4 = x as u16;
                t.base.b_5 = y as u16;
                for s in &mut t.base.subs {
                    s.pos.a = x as u16;
                    s.pos.b = y as u16;
                }
            }
        }
        let before = self.junction_pass(&|x, y| street_kind(self.tile_ref(x, y)));
        for y in 0..h {
            for x in 0..w {
                if before.on[(y * w + x) as usize] != is_junction(self.tile_ref(x, y)) {
                    return refuse(format!("tile ({x}, {y}): this map's junction tiles are not the ones 0x5382B0's scan makes (`validate`)"));
                }
            }
        }
        let after = {
            let new_of = |x: u32, y: u32| -> Option<&Tile> { blocks.iter().find(|b| b.0 == (x / BLOCK, y / BLOCK)).map(|b| &b.1[((y % BLOCK) * BLOCK + x % BLOCK) as usize]) };
            self.junction_pass(&|x, y| street_kind(new_of(x, y).unwrap_or_else(|| self.tile_ref(x, y))))
        };
        let (mut junction_on, mut junction_off, mut changed, mut tiles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let layout = |t: &Tile| match &t.body {
            TileBody::Kind0 { b_29, b_28, .. } | TileBody::Kind0B { b_29, b_28, .. } => (t.kind, Some((*b_29, *b_28))),
            _ => (t.kind, None),
        };
        for (b, ts, _) in &mut blocks {
            for (k, t) in ts.iter_mut().enumerate() {
                let (x, y) = (b.0 * BLOCK + k as u32 % BLOCK, b.1 * BLOCK + k as u32 / BLOCK);
                let on = after.on[(y * w + x) as usize];
                if on && street_kind(t).is_none() {
                    return refuse(format!("({x}, {y}) would be a junction tile but is a kind-{} tile", t.kind));
                }
                set_junction(t, x, y, on, &cols, &rows, large);
                let old = self.tile_ref(x, y);
                if layout(old) != layout(t) || is_junction(old) != on {
                    changed.push((x, y));
                }
                tiles.push((x, y));
            }
        }
        let replaced: Vec<(u32, u32)> = blocks.iter().map(|b| b.0).collect();
        for y in 0..h {
            for x in 0..w {
                let on = after.on[(y * w + x) as usize];
                if replaced.contains(&(x / BLOCK, y / BLOCK)) || on == before.on[(y * w + x) as usize] {
                    continue;
                }
                if street_kind(self.tile_ref(x, y)).is_none() {
                    return refuse(format!("({x}, {y}) would {} a junction tile but is a kind-{} tile", if on { "become" } else { "stop being" }, self.tile_ref(x, y).kind));
                }
                if on {
                    junction_on.push((x, y))
                } else {
                    junction_off.push((x, y))
                }
                changed.push((x, y));
                tiles.push((x, y));
            }
        }
        let idx_of = |pass: &JunctionPass| -> std::collections::BTreeSet<usize> { pass.order.iter().map(|&(x, y)| self.junction_index(x, y)).collect() };
        let (bi, ai) = (idx_of(&before), idx_of(&after));
        let c = &self.save.game.city;
        let mut new_slots: Vec<(usize, (u32, u32))> = Vec::new();
        for &(x, y) in &after.order {
            let i = self.junction_index(x, y);
            if c.slots.get(i).is_some_and(|s| s.is_none()) && !new_slots.iter().any(|&(s, _)| s == i) {
                new_slots.push((i, (x, y)));
            }
        }
        new_slots.sort();
        let mut removed_slots = Vec::new();
        for &i in bi.difference(&ai) {
            if c.slots.get(i).is_some_and(|s| s.is_some()) {
                if let Some(r) = self.save.refs.slots.iter().find(|r| usize::from(r.0) == i && (r.1.is_some() || r.2.is_some())) {
                    return refuse(format!(
                        "the junction at vertex ({}, {}) (table slot {i}) has vehicles queued (head {:?}, tail {:?}): it cannot be removed under them",
                        i % 41,
                        i / 41,
                        r.1,
                        r.2
                    ));
                }
                removed_slots.push(i);
            }
        }
        Ok(Rebuild { blocks, avenue, tiles, changed, junction_on, junction_off, new_slots, removed_slots })
    }

    fn apply_rebuild(&mut self, r: &Rebuild) {
        let bw = self.size_blocks().0;
        let (w, h) = self.size_tiles();
        let (cols, rows) = self.tram_cols_rows();
        let large = self.large_stride();
        for (b, tiles, ty) in &r.blocks {
            let bi = (b.1 * bw + b.0) as usize;
            let before = self.count_buildings(bi);
            let blk = &mut self.save.game.city.blocks[bi];
            blk.tiles = tiles.clone();
            blk.v_64 = *ty;
            self.update_count(bi, before);
        }
        for (list, on) in [(&r.junction_on, true), (&r.junction_off, false)] {
            for &(x, y) in list {
                let t = &mut self.save.game.city.blocks[((y / BLOCK) * bw + x / BLOCK) as usize].tiles[((y % BLOCK) * BLOCK + x % BLOCK) as usize];
                set_junction(t, x, y, on, &cols, &rows, large);
            }
        }
        for &(slot, (x, y)) in &r.new_slots {
            let v = junction_bits(x as i32, y as i32, &cols, &rows);
            self.save.game.city.slots[slot] =
                Some(junction_object(x as i32, y as i32, v, cols.contains(&((x / BLOCK) as i32)), rows.contains(&((y / BLOCK) as i32)), w as i32, h as i32));
            // chunk 12 holds the two references (`+0x18`, `+0x1C`) of every present slot, in slot order: a new
            // junction has none (`Junction_ctor` 0x47C390 zeroes them)
            let refs = &mut self.save.refs.slots;
            let i = refs.partition_point(|e| usize::from(e.0) < slot);
            refs.insert(i, (slot as u16, None, None));
        }
        for &slot in &r.removed_slots {
            // the object goes and with it its chunk-12 entry (its queue is empty: checked)
            self.save.game.city.slots[slot] = None;
            self.save.refs.slots.retain(|e| usize::from(e.0) != slot);
        }
        self.rebuild_tile_refs();
        self.dirty = true;
    }

    /// Why [`City::split_lot`] would refuse the lot group of tile `at` with the park block of tile `template`; on
    /// success what it would change. People and vehicles are not modelled here: the app refuses the edit when anyone
    /// stands on one of [`LotSplit::changed`] or a vehicle names one.
    pub fn check_split_lot(&self, at: (u32, u32), template: (u32, u32)) -> Result<LotSplit> {
        self.plan_split(at, template).map(|(p, _)| p)
    }

    fn plan_split(&self, at: (u32, u32), template: (u32, u32)) -> Result<(LotSplit, Rebuild)> {
        let (w, h) = self.size_tiles();
        if at.0 >= w || at.1 >= h || template.0 >= w || template.1 >= h {
            return refuse("tile off the map");
        }
        let bw = self.size_blocks().0;
        let b = (at.0 / BLOCK, at.1 / BLOCK);
        let tb = (template.0 / BLOCK, template.1 / BLOCK);
        let group = self.lot_group_split(b)?;
        self.check_split_template(tb)?;
        let c = &self.save.game.city;
        let hq: Vec<(i16, i16)> = self.hqs().into_iter().chain(self.hideaways()).flatten().collect();
        let civic = self.civic_tiles();
        let (cols, rows) = self.tram_cols_rows();
        for &g in &group {
            let blk = &c.blocks[(g.1 * bw + g.0) as usize];
            if blk.v_6a != formats::save::objects::GangBytes::ZERO {
                return refuse(format!("lot block ({}, {}): a gang holds tiles in it (block presence {:#010x})", g.0, g.1, blk.v_6a));
            }
            if cols.contains(&(g.0 as i32)) || rows.contains(&(g.1 as i32)) {
                return refuse(format!("lot block ({}, {}) lies in a tram avenue column / row", g.0, g.1));
            }
            let church = is_church_type(blk.v_64);
            for k in 0..25u32 {
                let (x, y) = (g.0 * BLOCK + k % BLOCK, g.1 * BLOCK + k / BLOCK);
                let t = self.tile_ref(x, y);
                if church && CHURCH_TILES.contains(&(k as usize)) {
                    self.check_church_tile(g, k as usize)?;
                } else if street_kind(t).is_none() {
                    return refuse(format!("({x}, {y}) in the lot group is a kind-{} tile, not a lot street tile", t.kind));
                }
                if hq.contains(&(x as i16, y as i16)) || civic.contains(&(x as u16, y as u16)) {
                    return refuse(format!("({x}, {y}) is a gang HQ / hideaway or a civic / city plan position"));
                }
                if self.in_gang_lists(x, y) {
                    return refuse(format!("({x}, {y}) is in a gang's building list"));
                }
            }
        }
        // the parks' kinds before 0x5382B0: the plain ring 0x54AE60(0xF) and the template's inner tiles
        let tblk = &c.blocks[(tb.1 * bw + tb.0) as usize];
        let mut pre = HashMap::new();
        for &g in &group {
            for k in 0..25usize {
                let p = (g.0 * BLOCK + (k % 5) as u32, g.1 * BLOCK + (k / 5) as u32);
                pre.insert(p, ring_kind(k).or_else(|| street_kind(&tblk.tiles[k])));
            }
        }
        let post = match self.rekind_near(&group, &pre) {
            Ok(p) => p,
            Err(e) => return refuse(e),
        };
        // per block the template park: the given one when its ring is the block's ring after the re-kinding, else
        // the nearest park block of the city with that re-kinded ring (0x548E50's furniture follows the ring kinds)
        let mut parks = self.park_templates();
        let mut blocks = Vec::new();
        let mut templates = Vec::new();
        for &g in &group {
            let want: Vec<(usize, Option<u8>)> =
                (0..25).filter(|&k| ring_kind(k).is_some()).map(|k| (k, post[&(g.0 * BLOCK + (k % 5) as u32, g.1 * BLOCK + (k / 5) as u32)])).collect();
            // 0x548E50 reads the river flags only for the middle tile of a kind 8..=0xB line (re-kinded beside an
            // avenue): there the template must have the block's flags too (run 69 g)
            let flags = self.river_flags(g.0, g.1);
            let need = middle_flags(&want);
            let fits = |p: (u32, u32)| {
                want.iter().all(|&(k, v)| street_kind(&c.blocks[(p.1 * bw + p.0) as usize].tiles[k]) == v) && {
                    let f = self.river_flags(p.0, p.1);
                    need.iter().all(|&i| f[i] == flags[i])
                }
            };
            let t = if fits(tb) {
                tb
            } else {
                parks.sort_by_key(|p| p.0.abs_diff(g.0) + p.1.abs_diff(g.1));
                match parks.iter().copied().find(|&p| fits(p)) {
                    Some(p) => p,
                    None => {
                        return refuse(format!(
                            "lot block ({}, {}) faces a tram avenue: its park ring is re-kinded to {:x?}, and no park block of the city has that ring to copy",
                            g.0,
                            g.1,
                            want.iter().map(|w| w.1.unwrap_or(0)).collect::<Vec<_>>()
                        ))
                    }
                }
            };
            templates.push(t);
            blocks.push((g, c.blocks[(t.1 * bw + t.0) as usize].tiles.clone(), 0));
        }
        let r = self.rebuild(blocks, &post, &[self])?;
        let mut new_junction_tiles = r.junction_on.clone();
        new_junction_tiles.sort_by_key(|&(x, y)| (y, x));
        let plan = LotSplit {
            blocks: group,
            templates,
            avenue: r.avenue.iter().map(|a| (a.0, a.1)).collect(),
            tiles: r.tiles.clone(),
            changed: r.changed.clone(),
            new_junction_tiles,
            new_slots: r.new_slots.iter().map(|s| s.0).collect(),
        };
        Ok((plan, r))
    }

    /// **Split a lot group into parks**: every block of the lot group of tile `at` becomes a park block with all 25
    /// tiles of the park block of tile `template` (see the module docs; a block facing a tram avenue takes the nearest
    /// park with its re-kinded ring); the avenue blocks beside it, junction tiles and the junction table follow the
    /// generator (0x5382B0). Refused (city unchanged) by [`City::check_split_lot`]'s rules.
    pub fn split_lot(&mut self, at: (u32, u32), template: (u32, u32)) -> Result<LotSplit> {
        let (plan, r) = self.plan_split(at, template)?;
        let records: Vec<usize> = plan.blocks.iter().filter_map(|&g| self.church_record(g)).collect();
        self.apply_rebuild(&r);
        // run 69 h: the step-8 record of a church block made a park is unset, as `Pos_ctor` leaves the record of a
        // quadrant without a lot (nothing in play reads `+0x2486`: only `Game_new_city` step 17 and save / load)
        for i in records {
            let r = &mut self.save.game.city.recs_23f0[i];
            (r.a, r.b) = (0xFFFF, 0xFFFF);
        }
        Ok(plan)
    }

    /// A church tile `k` ([`CHURCH_TILES`]) of the step-8 church block `g` that Split may replace: a kind-1 lot (the
    /// door tile after `Building_remove_destroyed` 0x557AF0) or a door-less kind-7 church part (left by that
    /// removal: `Tile_anchor` finds no door for it and the original never removes it), with no controller and no
    /// owner. The church itself (its door tile, run by the priest) is removed by the app first.
    fn check_church_tile(&self, g: (u32, u32), k: usize) -> Result<()> {
        let bw = self.size_blocks().0;
        let bi = g.1 * bw + g.0;
        let (x, y) = (g.0 * BLOCK + k as u32 % BLOCK, g.1 * BLOCK + k as u32 / BLOCK);
        let t = &self.save.game.city.blocks[bi as usize].tiles[k];
        let refs = self.save.refs.tiles.iter().find(|r| r.block == bi && usize::from(r.tile) == k);
        let held = refs.is_some_and(|r| r.f_2c.is_some() || r.f_30.is_some());
        match &t.body {
            TileBody::Kind1 { building } if building.b_3c == 0 && !held => Ok(()),
            _ if t.kind == 7 && !held => Ok(()),
            _ if t.kind == 7 => refuse(format!(
                "({x}, {y}) is the church of the step-8 lot block ({}, {}), run by its priest: remove it first (Building_remove_destroyed; the priest retires)",
                g.0, g.1
            )),
            _ => refuse(format!("({x}, {y}) of the church block ({}, {}) is a kind-{} tile in use (controller / owner / for sale)", g.0, g.1, t.kind)),
        }
    }

    /// Why [`City::merge_lot`] would refuse to make the blocks of the rectangle with corner tiles `a` and `b` one lot
    /// group with the tiles of the lot group of tile `tat` in `template` (another file of the same or another city,
    /// `None` = this city); on success what it would change. People and vehicles are not modelled here: the app
    /// refuses the edit when anyone stands on one of [`LotMerge::changed`] or a vehicle's tile slots, way points or
    /// junction queue name them.
    pub fn check_merge_lot(&self, a: (u32, u32), b: (u32, u32), template: Option<&City>, tat: (u32, u32)) -> Result<LotMerge> {
        self.plan_merge(a, b, template, tat).map(|(p, _)| p)
    }

    fn plan_merge(&self, a: (u32, u32), b: (u32, u32), template: Option<&City>, tat: (u32, u32)) -> Result<(LotMerge, Rebuild)> {
        let tc = template.unwrap_or(self);
        let (w, h) = self.size_tiles();
        if a.0 >= w || a.1 >= h || b.0 >= w || b.1 >= h {
            return refuse("tile off the map");
        }
        let (tw, th) = tc.size_tiles();
        if tat.0 >= tw || tat.1 >= th {
            return refuse("template tile off the map");
        }
        let (bx0, bx1) = (a.0.min(b.0) / BLOCK, a.0.max(b.0) / BLOCK);
        let (by0, by1) = (a.1.min(b.1) / BLOCK, a.1.max(b.1) / BLOCK);
        let blocks: Vec<(u32, u32)> = (by0..=by1).flat_map(|y| (bx0..=bx1).map(move |x| (x, y))).collect();
        if blocks.len() < 2 {
            return refuse("pick two corner tiles at least two blocks apart: one block alone is no lot group");
        }
        let tgroup = match tc.lot_group((tat.0 / BLOCK, tat.1 / BLOCK)) {
            Ok(g) => g,
            Err(crate::Error::Edit(m)) => return refuse(format!("template: {m}")),
            Err(e) => return Err(e),
        };
        let (tx0, ty0) = (tgroup.iter().map(|g| g.0).min().unwrap(), tgroup.iter().map(|g| g.1).min().unwrap());
        let rel: Vec<(u32, u32)> = tgroup.iter().map(|g| (g.0 - tx0, g.1 - ty0)).collect();
        let want: Vec<(u32, u32)> = blocks.iter().map(|g| (g.0 - bx0, g.1 - by0)).collect();
        if rel != want {
            let tw = rel.iter().map(|r| r.0).max().unwrap() + 1;
            let th = rel.iter().map(|r| r.1).max().unwrap() + 1;
            return refuse(format!(
                "the template lot group ({} block(s) in {tw} x {th}) has not the shape of the picked blocks ({} x {}): the fences and corner pieces follow the group's shape",
                rel.len(),
                bx1 - bx0 + 1,
                by1 - by0 + 1
            ));
        }
        // a template beside an avenue holds re-kinded streets: taken only at the same place of the same map (the
        // round trip), where they are what the generator makes there
        let (bw, bh) = self.size_blocks();
        let same_place = tgroup == blocks
            && tc.size_blocks() == self.size_blocks()
            && tc.tram_cols_rows() == self.tram_cols_rows()
            && blocks.iter().all(|&g| {
                (-1i32..=1).all(|dy| {
                    (-1i32..=1).all(|dx| {
                        let (nx, ny) = (g.0 as i32 + dx, g.1 as i32 + dy);
                        nx < 0
                            || ny < 0
                            || nx >= bw as i32
                            || ny >= bh as i32
                            || blocks.contains(&(nx as u32, ny as u32))
                            || tc.block_type((nx as u32, ny as u32)) == self.block_type((nx as u32, ny as u32))
                    })
                })
            });
        if !same_place {
            if let Some(tg) = tgroup.iter().find(|&&g| tc.faces_avenue(g)) {
                return refuse(format!(
                    "template lot block ({}, {}) faces a tram avenue: its streets are re-kinded there (such a template is taken only for the same blocks of the same map)",
                    tg.0, tg.1
                ));
            }
        }
        let c = &self.save.game.city;
        let (cols, rows) = self.tram_cols_rows();
        let hq: Vec<(i16, i16)> = self.hqs().into_iter().chain(self.hideaways()).flatten().collect();
        let civic = self.civic_tiles();
        for &g in &blocks {
            let t = c.blocks[(g.1 * bw + g.0) as usize].v_64;
            if is_lot_type(t) {
                return refuse(format!("block ({}, {}) is a lot block already (type {t:#x})", g.0, g.1));
            }
            self.check_park_target(g)?;
            if cols.contains(&(g.0 as i32)) || rows.contains(&(g.1 as i32)) {
                return refuse(format!("block ({}, {}) lies in a tram avenue column / row", g.0, g.1));
            }
            for k in 0..25u32 {
                let (x, y) = (g.0 * BLOCK + k % BLOCK, g.1 * BLOCK + k / BLOCK);
                if hq.contains(&(x as i16, y as i16)) || civic.contains(&(x as u16, y as u16)) || self.in_gang_lists(x, y) {
                    return refuse(format!("({x}, {y}) is a gang HQ / hideaway, a civic / city plan position or in a gang's building list"));
                }
            }
        }
        let tbw = tc.size_blocks().0;
        let src: Vec<(u32, Vec<Tile>)> = tgroup
            .iter()
            .map(|tg| {
                let blk = &tc.save.game.city.blocks[(tg.1 * tbw + tg.0) as usize];
                (blk.v_64, blk.tiles.clone())
            })
            .collect();
        // the lot's kinds before 0x5382B0 = the plain template's; then the re-kinding beside the avenues
        let mut pre = HashMap::new();
        for (&g, (_, ts)) in blocks.iter().zip(&src) {
            for (k, t) in ts.iter().enumerate() {
                pre.insert((g.0 * BLOCK + (k % 5) as u32, g.1 * BLOCK + (k / 5) as u32), street_kind(t));
            }
        }
        let mut post = match self.rekind_near(&blocks, &pre) {
            Ok(p) => p,
            Err(e) => return refuse(e),
        };
        if same_place {
            // the template's own (re-kinded) tiles and the avenue edges as the template city holds them
            for (p, v) in post.iter_mut() {
                *v = street_kind(tc.tile_ref(p.0, p.1));
            }
        }
        let mut new_blocks = Vec::new();
        for (&g, (ty, mut ts)) in blocks.iter().zip(src) {
            for (k, t) in ts.iter_mut().enumerate() {
                let p = (g.0 * BLOCK + (k % 5) as u32, g.1 * BLOCK + (k / 5) as u32);
                let Some(k2) = post[&p] else { continue };
                if Some(k2) == street_kind(t) {
                    continue;
                }
                // re-kinded here: 0x711AE0's kind, class byte and look (from a tile of that kind; lot blocks get no
                // 0x548E50 furniture, so the template's decorations stay)
                let Some(d) = tc.look_donor(k2).or_else(|| self.look_donor(k2)) else {
                    return refuse(format!("({}, {}) is re-kinded to {k2:#x} beside the avenue: no street tile of that kind to take its look from", p.0, p.1));
                };
                let d28 = match &d.body {
                    TileBody::Kind0 { b_28, .. } | TileBody::Kind0B { b_28, .. } => *b_28,
                    _ => continue,
                };
                if let TileBody::Kind0 { b_29, b_28, .. } | TileBody::Kind0B { b_29, b_28, .. } = &mut t.body {
                    *b_29 = k2;
                    *b_28 = d28;
                }
                t.base.path_words = d.base.path_words.clone();
                t.base.path_bytes = d.base.path_bytes.clone();
                t.base.path_c = d.base.path_c;
                t.base.path_e = d.base.path_e;
                t.base.path_10 = d.base.path_10;
                t.base.path_12 = d.base.path_12;
            }
            new_blocks.push((g, ts, ty));
        }
        let sources: Vec<&City> = if template.is_some() { vec![tc, self] } else { vec![self] };
        let r = self.rebuild(new_blocks, &post, &sources)?;
        let mut junction_on = r.junction_on.clone();
        let mut junction_off = r.junction_off.clone();
        junction_on.sort_by_key(|&(x, y)| (y, x));
        junction_off.sort_by_key(|&(x, y)| (y, x));
        let plan = LotMerge {
            blocks,
            template: tgroup,
            avenue: r.avenue.iter().map(|a| (a.0, a.1)).collect(),
            tiles: r.tiles.clone(),
            changed: r.changed.clone(),
            junction_on,
            junction_off,
            new_slots: r.new_slots.iter().map(|s| s.0).collect(),
            removed_slots: r.removed_slots.clone(),
        };
        Ok((plan, r))
    }

    /// **Merge blocks into a lot group**: the blocks of the rectangle with corner tiles `a` and `b` (park blocks or
    /// cleared building blocks) become one lot group, each block taking all 25 tiles and the block type of the block
    /// at the same place of the template lot group (tile `tat` of `template`, `None` = this city): the generator's
    /// fences, corner pieces, fill, decorations and furniture for that shape (see [`City::check_merge_lot`]); beside a
    /// tram avenue the facing tiles are re-kinded as 0x5382B0 does (look from a tile of that kind) and the avenue
    /// block takes a template avenue block with its new edge kinds. Junction tiles and the table follow the
    /// generator's scan; chunk 12's building tile list and junction slot list are rebuilt.
    pub fn merge_lot(&mut self, a: (u32, u32), b: (u32, u32), template: Option<&City>, tat: (u32, u32)) -> Result<LotMerge> {
        let (plan, r) = self.plan_merge(a, b, template, tat)?;
        self.apply_rebuild(&r);
        Ok(plan)
    }

    /// `validate()` (run 67 j, whole map since run 68 c): every tile's junction state is what 0x5382B0's scan makes on
    /// the map's street kinds ([`City::junction_pass`]: the 2 x 2 at block corners, the strips across the tram
    /// avenues, the 5 x 5 in the crossings), and every junction index with junction tiles has its table entry.
    pub(crate) fn validate_junctions(&self, issue: &mut dyn FnMut(String)) {
        let (bw, bh) = self.size_blocks();
        if self.save.game.city.blocks.len() != (bw * bh) as usize || self.save.game.city.blocks.iter().any(|b| b.tiles.len() != 25) {
            return;
        }
        let (w, h) = self.size_tiles();
        let pass = self.junction_pass(&|x, y| street_kind(self.tile_ref(x, y)));
        let mut n = 0;
        let mut need = std::collections::BTreeSet::new();
        for y in 0..h {
            for x in 0..w {
                let on = pass.on[(y * w + x) as usize];
                if on {
                    need.insert(self.junction_index(x, y));
                }
                if is_junction(self.tile_ref(x, y)) != on {
                    n += 1;
                    if n <= 5 {
                        issue(format!("tile ({x}, {y}) {} a junction tile (the junction scan of 0x5382B0)", if on { "is not" } else { "is" }));
                    }
                }
            }
        }
        if n > 5 {
            issue(format!("{} more tiles differ from the junction scan of 0x5382B0", n - 5));
        }
        for slot in need {
            if self.save.game.city.slots.get(slot).is_some_and(|s| s.is_none()) {
                issue(format!("junction index {slot} (vertex ({}, {})) has junction tiles but no junction table entry", slot % 41, slot / 41));
            }
        }
    }
}
