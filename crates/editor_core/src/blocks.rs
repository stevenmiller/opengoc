// SPDX-License-Identifier: GPL-3.0-or-later
//! Phase 3 (docs/map_editor.md §9, run 66 b): block edits. The first one, **Make park**: a building block whose
//! inner 3 × 3 tiles hold nothing but free lots / plain tiles becomes a park block (type 0), as `Block_build_small_lots`
//! 0x54C090 makes it in `Game_new_city` 0x654C50 for a type-0 block of land value ≥ 0x43: the pavement ring stays
//! (0x54AE60(0xF) and the avenue re-kinding of 0x5382B0 depend only on the neighbours, not on the block's own type),
//! the inner tiles become one of the eight park layouts (kind-10 tiles `T(n)` and park path street tiles 0x38..0x3F
//! with the class byte 0), copied tile for tile from a park block of the same city (the template): that is the
//! generator's own output for one layout and one set of look draws.
//!
//! Derived data rebuilt: the tiles' position bytes `b_4` / `b_5` (and the furniture objects' positions), the block
//! type `+0x64`, the chunk-12 building tile list (one entry per building-class tile in the block's slot order, a new
//! kind-10 tile gets an empty entry). Not touched, because the edit cannot change them: the ring street kinds and
//! class bytes, the junction tiles and the junction table (junctions sit on the ring corners only; their index is the
//! block-grid vertex, `junction_bits`), the river table and the tram avenues (river / avenue / railway blocks are
//! refused).

use formats::save::city::TileBody;

use crate::{refuse, City, Result, BLOCK};

/// Block types `Make park` takes: houses 1..=3, industry / no-record 0x0A..=0x0E, businesses 0x0F..=0x12 (all have
/// the full pavement ring), and a park itself (another layout).
fn park_target_type(t: u32) -> bool {
    matches!(t, 0..=3 | 0x0A..=0x12)
}

/// The inner 3 × 3 tiles of a block (index `5 · row + column` in `Block::tiles`).
pub(crate) fn inner() -> impl Iterator<Item = usize> {
    (1..4).flat_map(|r| (1..4).map(move |c| 5 * r + c))
}

fn ring() -> impl Iterator<Item = usize> {
    (0..25).filter(|k| !(1..4).contains(&(k / 5)) || !(1..4).contains(&(k % 5)))
}

fn is_street(b: &TileBody) -> bool {
    matches!(b, TileBody::Kind0 { .. } | TileBody::Kind0B { .. })
}

impl City {
    /// The block (column, row) of a tile.
    fn block_of(&self, at: (u32, u32)) -> Result<(u32, u32)> {
        let (w, h) = self.size_tiles();
        if at.0 >= w || at.1 >= h {
            return refuse(format!("({}, {}) is off the map", at.0, at.1));
        }
        Ok((at.0 / BLOCK, at.1 / BLOCK))
    }

    /// Park blocks that can serve as the template of [`City::make_park`]: type 0, every ring tile a street, the inner
    /// tiles only park path street tiles (no junction) and kind-10 tiles nobody controls. Block coordinates.
    pub fn park_templates(&self) -> Vec<(u32, u32)> {
        let (bw, bh) = self.size_blocks();
        (0..bh).flat_map(|y| (0..bw).map(move |x| (x, y))).filter(|&b| self.check_template(b).is_ok()).collect()
    }

    pub(crate) fn check_template(&self, b: (u32, u32)) -> Result<()> {
        let bi = (b.1 * self.size_blocks().0 + b.0) as usize;
        let blk = &self.save.game.city.blocks[bi];
        if blk.v_64 != 0 {
            return refuse(format!("block ({}, {}) is not a park (type {:#x})", b.0, b.1, blk.v_64));
        }
        if !ring().all(|k| is_street(&blk.tiles[k].body)) {
            return refuse(format!("park block ({}, {}) has no full street ring", b.0, b.1));
        }
        for k in inner() {
            let t = &blk.tiles[k];
            let ok = match &t.body {
                TileBody::Kind0 { .. } => true,
                TileBody::Kind10 { building } => building.b_3c == 0 && !self.tile_owned(bi, k),
                _ => false,
            };
            if !ok {
                return refuse(format!("park block ({}, {}): inner tile {k} is not a park tile", b.0, b.1));
            }
        }
        Ok(())
    }

    /// Why [`City::make_park`] would refuse the block of tile `at` (any tile of it) with the park block of tile
    /// `template`; `Ok` when it would do it. People and vehicles are not modelled here (`editor_core` reads only the
    /// map): the app checks that nobody stands in the block before it calls `make_park`.
    pub fn check_park(&self, at: (u32, u32), template: (u32, u32)) -> Result<()> {
        let b = self.block_of(at)?;
        let tb = self.block_of(template)?;
        if b == tb {
            return refuse("the template is the block itself");
        }
        self.check_template(tb)?;
        self.check_park_target(b)
    }

    /// The block rules of [`City::check_park`] (also the blocks [`City::merge_lot`] takes): a building or park block
    /// with a full street ring, no gang presence, inner tiles only free lots / plain / park tiles nobody runs, owns
    /// or lists, no HQ / hideaway / civic position.
    pub(crate) fn check_park_target(&self, b: (u32, u32)) -> Result<()> {
        let bw = self.size_blocks().0;
        let bi = (b.1 * bw + b.0) as usize;
        let blk = &self.save.game.city.blocks[bi];
        if !park_target_type(blk.v_64) {
            return refuse(format!(
                "block ({}, {}) has type {:#x}: only building blocks (houses, industry, businesses) and parks can become a park (river, avenue, railway, lot and civic blocks are refused)",
                b.0, b.1, blk.v_64
            ));
        }
        if !ring().all(|k| is_street(&blk.tiles[k].body)) {
            return refuse(format!("block ({}, {}) has no full street ring", b.0, b.1));
        }
        if blk.v_6a != formats::save::objects::GangBytes::ZERO {
            return refuse(format!("block ({}, {}): a gang holds tiles in it (block presence {:#010x})", b.0, b.1, blk.v_6a));
        }
        let hq: Vec<(i16, i16)> = self.hqs().into_iter().chain(self.hideaways()).flatten().collect();
        let civic: Vec<(u16, u16)> = self.save.game.city.recs_23f0.iter().map(|r| (r.a, r.b)).collect();
        for k in inner() {
            let t = &blk.tiles[k];
            let (x, y) = (b.0 * BLOCK + k as u32 % BLOCK, b.1 * BLOCK + k as u32 / BLOCK);
            let free = match &t.body {
                TileBody::Kind1 { building } | TileBody::Kind10 { building } => building.b_3c == 0,
                TileBody::Plain => true,
                TileBody::Kind0 { .. } => blk.v_64 == 0,
                _ => false,
            };
            if !free {
                return refuse(format!(
                    "({x}, {y}) is a kind-{} tile: only free lots, plain tiles and park tiles can go (clear a free one-tile business with L first; owned buildings and houses have people)",
                    t.kind
                ));
            }
            if !t.base.subs.is_empty() && !is_street(&t.body) {
                return refuse(format!("({x}, {y}) carries map objects"));
            }
            if self.tile_owned(bi, k) || self.in_gang_lists(x, y) {
                return refuse(format!("({x}, {y}) is run or owned by someone"));
            }
            if hq.contains(&(x as i16, y as i16)) {
                return refuse(format!("({x}, {y}) is a gang HQ or hideaway"));
            }
            if civic.contains(&(x as u16, y as u16)) {
                return refuse(format!("({x}, {y}) is a civic / city plan position"));
            }
        }
        Ok(())
    }

    /// **Make park**: the block of tile `at` becomes a park block (type 0) with the inner tiles of the park block of
    /// tile `template` (see the module docs). Refused (city unchanged) by [`City::check_park`]'s rules.
    pub fn make_park(&mut self, at: (u32, u32), template: (u32, u32)) -> Result<()> {
        self.check_park(at, template)?;
        let (b, tb) = (self.block_of(at)?, self.block_of(template)?);
        let bw = self.size_blocks().0;
        let (bi, ti) = ((b.1 * bw + b.0) as usize, (tb.1 * bw + tb.0) as usize);
        let before = self.count_buildings(bi);
        let src: Vec<_> = inner().map(|k| self.save.game.city.blocks[ti].tiles[k].clone()).collect();
        let blk = &mut self.save.game.city.blocks[bi];
        for (k, mut t) in inner().zip(src) {
            let (x, y) = (b.0 * BLOCK + k as u32 % BLOCK, b.1 * BLOCK + k as u32 / BLOCK);
            t.base.b_4 = x as u16;
            t.base.b_5 = y as u16;
            for s in &mut t.base.subs {
                s.pos.a = x as u16;
                s.pos.b = y as u16;
            }
            blk.tiles[k] = t;
        }
        blk.v_64 = 0;
        self.rebuild_tile_refs();
        self.update_count(bi, before);
        self.dirty = true;
        Ok(())
    }

    /// Chunk 12's building tile list after tiles changed class: one entry per building-class tile, blocks in order,
    /// each block in its pointer-slot order (`5 · (s % 5) + s / 5`, `formats::save::refs::map`); a tile that keeps
    /// its class keeps its entry, a new building tile gets an empty one (nobody runs or owns it).
    pub(crate) fn rebuild_tile_refs(&mut self) {
        let old = std::mem::take(&mut self.save.refs.tiles);
        let mut keep: std::collections::HashMap<(u32, u8), formats::save::refs::TileRefs> = old.into_iter().map(|r| ((r.block, r.tile), r)).collect();
        let mut out = Vec::new();
        for (bi, blk) in self.save.game.city.blocks.iter().enumerate() {
            for s in 0..25 {
                let k = 5 * (s % 5) + s / 5;
                if is_street(&blk.tiles[k].body) || matches!(blk.tiles[k].body, TileBody::Plain) {
                    continue;
                }
                let key = (bi as u32, k as u8);
                out.push(keep.remove(&key).unwrap_or(formats::save::refs::TileRefs { block: key.0, tile: key.1, f_2c: None, f_30: None }));
            }
        }
        self.save.refs.tiles = out;
    }

    /// `validate()` checks of the derived map data (run 66 b): every tile's position bytes `b_4` / `b_5` are its map
    /// position; every junction tile's `+0x30` is the original's `junction_bits` of its place (vertex index and
    /// corner, from the tram avenues); street kinds 0..=0x13 have the class byte 3 (`Tile_set_street_kind`
    /// 0x711AE0); a park block (type 0) holds no buildings but kind 10; chunk 12 has one entry per building tile.
    pub(crate) fn validate_map(&self, issue: &mut dyn FnMut(String)) {
        let c = &self.save.game.city;
        let bw = c.blocks_w as usize;
        // run 82 j: with a Fan large city's avenues past the original's four
        let (cols, rows) = self.tram_cols_rows();
        let large = self.large_stride();
        let mut buildings = 0;
        for (bi, b) in c.blocks.iter().enumerate() {
            if b.tiles.len() != 25 {
                continue;
            }
            for (k, t) in b.tiles.iter().enumerate() {
                let (x, y) = ((bi % bw) * 5 + k % 5, (bi / bw) * 5 + k / 5);
                if usize::from(t.base.b_4) != x || usize::from(t.base.b_5) != y {
                    issue(format!("tile ({x}, {y}): position bytes ({}, {})", t.base.b_4, t.base.b_5));
                }
                match &t.body {
                    TileBody::Kind0 { b_29, b_28, .. } | TileBody::Kind0B { b_29, b_28, .. } if *b_29 <= 0x13 && *b_28 != 3 => {
                        issue(format!("tile ({x}, {y}): street kind {b_29:#x} with class byte {b_28:#x} (0x711AE0 gives 3)"));
                    }
                    _ => {}
                }
                if let TileBody::Kind0B { bits_30, .. } = &t.body {
                    // saved packed: the vertex index in bits 0-10, the corner bits 2-4 in bits 11-13
                    let want = junction_word(x as i32, y as i32, &cols, &rows, large);
                    if *bits_30 != want {
                        issue(format!("tile ({x}, {y}): junction bits {bits_30:#x}, its place gives {want:#x}"));
                    }
                }
                if !is_street(&t.body) && !matches!(t.body, TileBody::Plain) {
                    buildings += 1;
                    if b.v_64 == 0 && !matches!(t.body, TileBody::Kind10 { .. }) {
                        issue(format!("tile ({x}, {y}): a kind-{} tile in a park block", t.kind));
                    }
                }
            }
        }
        if buildings != self.save.refs.tiles.len() {
            issue(format!("chunk 12 lists {} building tiles, the map has {buildings}", self.save.refs.tiles.len()));
        }
    }
}

/// 0x673970(x, y): a junction tile's `+0x30` (bits 5–15 the block-grid vertex `cy · 0x29 + cx`, bits 2–4 the corner;
/// the same as `sim::new_city::world_map::junction_bits`, which `editor_core` cannot depend on).
pub fn junction_bits(x: i32, y: i32, cols: &[i32], rows: &[i32]) -> u32 {
    junction_bits_sized(x, y, cols, rows, 0x29, 0x7FF)
}

/// Run 82 j (Fan large city step 7): a junction tile's `+0x30` word in memory (`TileBody::Kind0B::bits_30`) for its
/// place. `large`: the vertex stride of a Fan large city (`blocks_w + 1`, [`City::large_stride`]): the word of
/// [`junction_bits_sized`] with the 14-bit index (as `sim::new_city::save_city`, `& 0x7FFFF`); `None` (every city up
/// to 40 x 32): the original's saved u16 read back (`junction_word_from_v1`), as before.
///
/// [`City::large_stride`]: crate::City::large_stride
pub fn junction_word(x: i32, y: i32, cols: &[i32], rows: &[i32], large: Option<i32>) -> u32 {
    match large {
        Some(stride) => junction_bits_sized(x, y, cols, rows, stride, 0x3FFF) & 0x7FFFF,
        None => {
            let v = junction_bits(x, y, cols, rows);
            formats::save::city::junction_word_from_v1(((v >> 5) | ((v & 0x1F) << 9)) as u16)
        }
    }
}

/// [`junction_bits`] with the vertex stride and index mask of the city (run 81 g, Fan large city step 3; as
/// `sim::map_size::MapSize::junction_stride` / `junction_index_mask`: 0x29 / 0x7FF for every city up to 40 × 32,
/// `blocks_w + 1` / 0x3FFF for a larger one).
pub fn junction_bits_sized(x: i32, y: i32, cols: &[i32], rows: &[i32], stride: i32, mask: u32) -> u32 {
    let (mut cx, rx, mut cy, ry) = (x / 5, x % 5, y / 5, y % 5);
    let col = cols.contains(&cx);
    let row = rows.contains(&cy);
    let bits = if col {
        if row {
            if ry == 0 {
                [0, 0, 0, 0x10, 4][rx as usize]
            } else if rx == 4 {
                [4, 4, 4, 0x10, 8][ry as usize]
            } else if ry == 4 {
                [0xC, 0x10, 8, 8, 8][rx as usize]
            } else if rx == 0 {
                [0, 0x10, 0xC, 0xC, 0xC][ry as usize]
            } else {
                0x10
            }
        } else if ry == 0 {
            [0xC, 0x10, 8, 8, 8][rx as usize]
        } else {
            cy += 1;
            [0, 0, 0, 0x10, 4][rx as usize]
        }
    } else {
        if rx != 0 {
            cx += 1;
        }
        if !row {
            if ry != 0 {
                cy += 1;
            }
            match (rx == 0, ry == 0) {
                (true, true) => 8,
                (true, false) => 4,
                (false, true) => 0xC,
                (false, false) => 0,
            }
        } else if rx == 0 {
            [4, 4, 4, 0x10, 8][ry as usize]
        } else {
            [0, 0x10, 0xC, 0xC, 0xC][ry as usize]
        }
    };
    ((((cy * stride + cx) as u32) & mask) << 5) | bits
}
