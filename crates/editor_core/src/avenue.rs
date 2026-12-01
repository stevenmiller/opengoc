// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 68 c (docs/map_editor.md §15): what `Game_new_city`'s finishing pass 0x5382B0 does around a block that the
//! lot edits change, so that Split / Merge work next to the tram avenues, the river and the railway.
//!
//! 1. **Re-kinding** (`sim::new_city::finish::rekind`): per tram avenue column (game `+0x320 + 0x44·i`, rows
//!    outer) a column block 0x23 / 0x24 re-kinds the facing column of its west / east neighbour and its own edge tile
//!    by the neighbour tile's kind; then per tram avenue row a row block 0x22 / 0x24 / 0x29 does the same with its north
//!    / south neighbours. Every kind change is one `Tile_set_street_kind` 0x711AE0 (3 look draws). [`City::rekind_near`]
//!    redoes exactly the pairs (avenue block, edited block) in the generator's order on the edited blocks' kinds
//!    before re-kinding and the avenue edge's kinds as `Block_set_type` 0x545A40 lays them ([`avenue_edge_kind`]).
//! 2. **Junction tiles** (`sim::new_city::world_map::junctions`): the whole-map scan, rows outer, of street tiles of
//!    kind 4..=7 / 0xC..=0xF without the junction flag: the 2 x 2 at a block corner (1 wide on the map edge) away from
//!    the avenues, the 5-tile strip across a tram column / row (two of them away from the map edge), the 5 x 5 in a
//!    crossing. [`City::junction_pass`] runs it on any kinds; `validate()` checks every tile of the map against it.
//!
//! The looks of a re-kinded tile (the 3 draws) and the street furniture of 0x548E50 (which reads the block's own
//! kinds, type, land value and river flags) are taken from template tiles / blocks of the generator's own output: see
//! `crate::lots`.

use std::collections::HashMap;

use crate::blocks::junction_bits;
use crate::{City, BLOCK};

/// The kind `Block_set_type` 0x545A40 lays on the edge tile `k` (`5 · row + column`) of an avenue block before the
/// re-kinding: column avenue 0x23 (requested 0x23: per row 1, 0x36, 0x26, 0x36, 0, then the corners 5 / 4 / 6 / 7),
/// row avenue 0x22 and the railway crossing 0x29 over it (per column 3 / 0x36 / 0x25 / 0x36 / 2, the same corners).
/// The crossing 0x24: the corners, then per edge 0x36 / the centre line (0x25 on the west / east column, 0x26 on
/// the north / south row) / 0x36 (run 70 b). `None` for other types and for the inner tiles of 0x24.
pub fn avenue_edge_kind(ty: u32, k: usize) -> Option<u8> {
    let (c, r) = (k % 5, k / 5);
    let corner = match (c, r) {
        (0, 0) => Some(5),
        (4, 0) => Some(4),
        (0, 4) => Some(6),
        (4, 4) => Some(7),
        _ => None,
    };
    match ty {
        0x23 => corner.or(match c {
            0 => Some(1),
            4 => Some(0),
            _ => None,
        }),
        // 0x29 (railway over a row avenue): `Block_set_type` 0x22, then 0x27 over it only sets the middle column's
        // tile byte `+6` and puts 0x7112C0's two rail pieces on (2, 0) / (2, 3): the street kinds stay 0x22's (run 69 g)
        0x22 | 0x29 => corner.or(match r {
            0 => Some(3),
            4 => Some(2),
            _ => None,
        }),
        // the crossing (run 70 b): 0x22 over 0x23 (the generator lays the columns first) or 0x23 over 0x22. The second
        // call (`sim::new_city` tile layer, "Avenue crossing") sets the middle row 0x25 / column 0x26, the lanes 0x36
        // and the centre 0x27 over the first's tiles, so every edge is corner, 0x36, centre line, 0x36, corner in
        // either order (0x23's west / east column 1 / 0 and 0x22's north / south row 3 / 2 are all overwritten)
        0x24 if c == 0 || c == 4 || r == 0 || r == 4 => corner.or(Some(match (c, r) {
            (0 | 4, 2) => 0x25,
            (2, 0 | 4) => 0x26,
            _ => 0x36,
        })),
        _ => None,
    }
}

/// The result of [`City::junction_pass`]: per tile (`y · w + x`) whether it is a junction tile, and the tiles in the
/// order the pass made them (the first tile of each junction index makes its object).
pub struct JunctionPass {
    pub on: Vec<bool>,
    pub order: Vec<(u32, u32)>,
}

impl City {
    pub(crate) fn tram_cols_rows(&self) -> (Vec<i32>, Vec<i32>) {
        let c = &self.save.game.city;
        // run 82 j: a Fan large city's avenues past the original's four (`avenues_more`, empty on every other city)
        let all = || c.per_player.iter().chain(c.avenues_more.iter());
        (all().map(|p| p[0] as i32).collect(), all().map(|p| p[1] as i32).collect())
    }

    pub(crate) fn block_type(&self, b: (u32, u32)) -> u32 {
        self.save.game.city.blocks[(b.1 * self.size_blocks().0 + b.0) as usize].v_64
    }

    /// 0x5382B0's `TileKind0B` replacement on the street kinds `kind(x, y)` (`None` = not a street tile), starting
    /// with no junction tile (`sim::new_city::world_map::junctions`, same scan and cases). Tiles of another class the
    /// pass reaches are marked too (the original replaces them with a junction tile).
    pub fn junction_pass(&self, kind: &dyn Fn(u32, u32) -> Option<u8>) -> JunctionPass {
        let (w, h) = self.size_tiles();
        let (w, h) = (w as i32, h as i32);
        let (cols, rows) = self.tram_cols_rows();
        let mut on = vec![false; (w * h) as usize];
        let mut order = Vec::new();
        let mut make = |on: &mut Vec<bool>, x: i32, y: i32| {
            if x < 0 || y < 0 || x >= w || y >= h {
                return;
            }
            let i = (y * w + x) as usize;
            if !on[i] {
                on[i] = true;
                order.push((x as u32, y as u32));
            }
        };
        for y in 0..h {
            for x in 0..w {
                if on[(y * w + x) as usize] || !matches!(kind(x as u32, y as u32), Some(4..=7 | 0xC..=0xF)) {
                    continue;
                }
                let (rx, ry) = (x % 5, y % 5);
                match (cols.contains(&(x / 5)), rows.contains(&(y / 5))) {
                    (false, false) => {
                        let (nx, dx) = if x == 0 || x == w - 1 { (1, 0) } else if rx == 4 { (2, 0) } else { (2, -1) };
                        let (ny, dy) = if y == 0 || y == h - 1 { (1, 0) } else if ry == 4 { (2, 0) } else { (2, -1) };
                        for j in 0..ny {
                            for i in 0..nx {
                                make(&mut on, x + dx + i, y + dy + j);
                            }
                        }
                    }
                    (true, false) => {
                        let ys: &[i32] = if y == 0 || y == h - 1 { &[0] } else { &[0, 1] };
                        for &j in ys {
                            for i in 0..5 {
                                make(&mut on, x - rx + i, y + j);
                            }
                        }
                    }
                    (false, true) => {
                        let xs: &[i32] = if x == 0 || x == w - 1 { &[0] } else { &[0, 1] };
                        for &i in xs {
                            for j in 0..5 {
                                make(&mut on, x + i, y - ry + j);
                            }
                        }
                    }
                    (true, true) => {
                        for j in 0..5 {
                            for i in 0..5 {
                                make(&mut on, x + i, y + j);
                            }
                        }
                    }
                }
            }
        }
        JunctionPass { on, order }
    }

    /// The junction index (table slot) of a junction tile at (x, y): bits 5..15 of [`junction_bits`].
    pub(crate) fn junction_index(&self, x: u32, y: u32) -> usize {
        let (cols, rows) = self.tram_cols_rows();
        // run 82 j: a Fan large city's index is 14 bits with its own stride
        match self.large_stride() {
            Some(stride) => ((crate::blocks::junction_bits_sized(x as i32, y as i32, &cols, &rows, stride, 0x3FFF) >> 5) & 0x3FFF) as usize,
            None => ((junction_bits(x as i32, y as i32, &cols, &rows) >> 5) & 0x7FF) as usize,
        }
    }

    /// The re-kinding of 0x5382B0 with the blocks `edited` changed, on `pre` (tile -> street kind before the
    /// re-kinding, filled for every tile of the edited blocks). Returns the kinds after it for the tiles of the
    /// edited blocks and for every avenue tile whose kind depends on them.
    ///
    /// Run 70 b: the generator's whole pass (`sim::new_city::finish::rekind`: tram columns first, rows outer, then
    /// tram rows) is replayed over the map on a lattice: the edited tiles start as `pre`, the edge tiles of the avenue
    /// blocks 0x22 / 0x23 / 0x24 / 0x29 as `Block_set_type` 0x545A40 lays them ([`avenue_edge_kind`]), every other
    /// tile as "unknown" (a tile of a block the edit leaves alone: its kind before 0x5382B0 is not in the file, and
    /// nothing of the edit reaches it). An op reads one tile (the neighbour's) and writes it and the avenue's own
    /// tile; a tile "depends on the edit" when the op that last wrote it (or left it, not matching) read such a tile.
    /// So a corner tile of an avenue block that two passes touch gets the last pass's kind: a column avenue north /
    /// south of a crossing (the crossing's row pass re-kinds its corner after its own column pass, and the crossing's
    /// corner with it), a row avenue east / west of a crossing (the crossing's column pass re-kinds its corner before
    /// its own row pass). `Err` when a tile that depends on the edit ends unknown, or when a tile of the blocks around
    /// the edited ones that does not depend on it ends other than the file holds (the decode does not fit this map).
    pub(crate) fn rekind_near(&self, edited: &[(u32, u32)], pre: &HashMap<(u32, u32), Option<u8>>) -> std::result::Result<HashMap<(u32, u32), Option<u8>>, String> {
        #[derive(Clone, Copy, PartialEq)]
        enum V {
            Known(Option<u8>),
            Unknown,
        }
        type Case = fn(u8) -> Option<(Option<u8>, u8)>;
        let (bw, bh) = self.size_blocks();
        let (w, h) = self.size_tiles();
        let (cols, rows) = self.tram_cols_rows();
        let idx = |x: u32, y: u32| (y * w + x) as usize;
        let mut val = vec![V::Unknown; (w * h) as usize];
        let mut dirty = vec![false; (w * h) as usize];
        for by in 0..bh {
            for bx in 0..bw {
                let ty = self.block_type((bx, by));
                for k in 0..25usize {
                    let (x, y) = (bx * BLOCK + (k % 5) as u32, by * BLOCK + (k / 5) as u32);
                    if let Some(v) = avenue_edge_kind(ty, k) {
                        // a tile that is no street tile keeps reading as none
                        val[idx(x, y)] = V::Known(crate::lots::street_kind(self.tile_ref(x, y)).map(|_| v));
                    }
                }
            }
        }
        for (&(x, y), &v) in pre {
            val[idx(x, y)] = V::Known(v);
            dirty[idx(x, y)] = true;
        }
        // one op: `n` the neighbour tile read, `o` the avenue's own tile; `case` maps the neighbour's kind to
        // (neighbour's new kind, own new kind)
        let op = |val: &mut Vec<V>, dirty: &mut Vec<bool>, n: (u32, u32), o: (u32, u32), case: Case| {
            let (ni, oi) = (idx(n.0, n.1), idx(o.0, o.1));
            let d = dirty[ni];
            match val[ni] {
                V::Unknown => {
                    val[oi] = V::Unknown;
                    dirty[oi] |= d;
                }
                V::Known(k) => {
                    let Some((nn, on)) = k.and_then(case) else {
                        // not matching: the own tile keeps its kind, which then depends on the read tile too
                        dirty[oi] |= d;
                        return;
                    };
                    if let Some(nn) = nn {
                        val[ni] = V::Known(Some(nn));
                    }
                    // Tile_set_street_kind on a tile that is no street tile leaves it reading as none
                    if val[oi] != V::Known(None) {
                        val[oi] = V::Known(Some(on));
                    }
                    dirty[oi] = d;
                }
            }
        };
        // a fixed kind (map edge, bridge): no read
        let fix = |val: &mut Vec<V>, dirty: &mut Vec<bool>, t: (u32, u32), k: u8| {
            let i = idx(t.0, t.1);
            if val[i] != V::Known(None) {
                val[i] = V::Known(Some(k));
            }
            dirty[i] = false;
        };
        let tile = |b: (u32, u32), c: u32, r: u32| (b.0 * BLOCK + c, b.1 * BLOCK + r);
        const WEST: Case = |k| match k {
            0 | 8 => Some((Some(0x14), 8)),
            4 | 0xC => Some((Some(0xB), 0xC)),
            7 | 0xF => Some((Some(0xA), 0xF)),
            _ => None,
        };
        const EAST: Case = |k| match k {
            1 | 9 => Some((Some(0x14), 9)),
            5 | 0xD => Some((Some(0xB), 0xD)),
            6 | 0xE => Some((Some(0xA), 0xE)),
            _ => None,
        };
        const NORTH: Case = |k| match k {
            2 | 0xA => Some((Some(0x14), 0xA)),
            0x14 => Some((None, 0xA)),
            6 | 0xE => Some((Some(9), 0xE)),
            7 | 0xF => Some((Some(8), 0xF)),
            _ => None,
        };
        const SOUTH: Case = |k| match k {
            3 | 0xB => Some((Some(0x14), 0xB)),
            0x14 => Some((None, 0xB)),
            4 | 0xC => Some((Some(8), 0xC)),
            5 | 0xD => Some((Some(9), 0xD)),
            _ => None,
        };
        for &c in &cols {
            if c < 0 || c as u32 >= bw {
                continue;
            }
            let c = c as u32;
            for y in 0..bh {
                let ab = (c, y);
                match self.block_type(ab) {
                    0x23 | 0x24 => {
                        for i in 0..5 {
                            if c != 0 {
                                op(&mut val, &mut dirty, tile((c - 1, y), 4, i), tile(ab, 0, i), WEST);
                            } else {
                                fix(&mut val, &mut dirty, tile(ab, 0, i), [0xC, 8, 8, 8, 0xF][i as usize]);
                            }
                        }
                        for i in 0..5 {
                            if c + 1 < bw {
                                op(&mut val, &mut dirty, tile((c + 1, y), 0, i), tile(ab, 4, i), EAST);
                            } else {
                                fix(&mut val, &mut dirty, tile(ab, 4, i), [0xD, 9, 9, 9, 0xE][i as usize]);
                            }
                        }
                    }
                    0x25 => {
                        if c != 0 {
                            for i in 1..4 {
                                fix(&mut val, &mut dirty, tile(ab, 0, i), 8);
                            }
                            let wb = (c - 1, y);
                            let set: &[((u32, u32), u32, u32, u8)] = match self.block_type(wb) {
                                0x14 | 0x28 => &[(ab, 0, 0, 0xC), (ab, 0, 4, 0xF)],
                                0x17 => &[(wb, 4, 0, 0x14), (ab, 0, 0, 8), (wb, 4, 4, 0xA), (ab, 0, 4, 0xF)],
                                0x18 => &[(wb, 4, 0, 0xB), (ab, 0, 0, 0xC), (wb, 4, 4, 0x14), (ab, 0, 4, 8)],
                                _ => &[],
                            };
                            for &(b, tc, tr, k) in set {
                                fix(&mut val, &mut dirty, tile(b, tc, tr), k);
                            }
                        } else {
                            for i in 0..5 {
                                fix(&mut val, &mut dirty, tile(ab, 0, i), [0xC, 8, 8, 8, 0xF][i as usize]);
                            }
                        }
                        if c + 1 < bw {
                            for i in 1..4 {
                                fix(&mut val, &mut dirty, tile(ab, 4, i), 9);
                            }
                            let eb = (c + 1, y);
                            let set: &[((u32, u32), u32, u32, u8)] = match self.block_type(eb) {
                                0x14 | 0x28 => &[(ab, 4, 0, 0xD), (ab, 4, 4, 0xE)],
                                0x15 => &[(eb, 0, 0, 0xB), (ab, 4, 0, 0xD), (eb, 0, 4, 0x14), (ab, 4, 4, 9)],
                                0x16 => &[(eb, 0, 0, 0x14), (ab, 4, 0, 9), (eb, 0, 4, 0xA), (ab, 4, 4, 0xE)],
                                _ => &[],
                            };
                            for &(b, tc, tr, k) in set {
                                fix(&mut val, &mut dirty, tile(b, tc, tr), k);
                            }
                        } else {
                            for i in 0..5 {
                                fix(&mut val, &mut dirty, tile(ab, 4, i), [0xD, 9, 9, 9, 0xE][i as usize]);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        for &r in &rows {
            if r < 0 || r as u32 >= bh {
                continue;
            }
            let r = r as u32;
            for x in 0..bw {
                let ab = (x, r);
                if !matches!(self.block_type(ab), 0x22 | 0x24 | 0x29) {
                    continue;
                }
                for i in 0..5 {
                    if r != 0 {
                        op(&mut val, &mut dirty, tile((x, r - 1), i, 4), tile(ab, i, 0), NORTH);
                    } else {
                        fix(&mut val, &mut dirty, tile(ab, i, 0), [0xE, 0xA, 0xA, 0xA, 0xF][i as usize]);
                    }
                }
                for i in 0..5 {
                    if r + 1 < bh {
                        op(&mut val, &mut dirty, tile((x, r + 1), i, 0), tile(ab, i, 4), SOUTH);
                    } else {
                        fix(&mut val, &mut dirty, tile(ab, i, 4), [0xD, 0xB, 0xB, 0xB, 0xC][i as usize]);
                    }
                }
            }
        }
        // the result: the edited tiles and every tile that depends on them; the tiles of the blocks around the edited
        // ones that do not depend on them must end as the file holds them
        let mut out = HashMap::new();
        for y in 0..h {
            for x in 0..w {
                let i = idx(x, y);
                let b = (x / BLOCK, y / BLOCK);
                match (val[i], dirty[i]) {
                    (V::Known(k), true) => {
                        out.insert((x, y), k);
                    }
                    (V::Unknown, true) => {
                        return Err(format!("({x}, {y}): its kind after the re-kinding depends on the edit through a tile whose kind before it is not known"));
                    }
                    (V::Known(k), false)
                        if !edited.contains(&b)
                            && edited.iter().any(|e| e.0.abs_diff(b.0) <= 1 && e.1.abs_diff(b.1) <= 1)
                            && k != crate::lots::street_kind(self.tile_ref(x, y)) =>
                    {
                        return Err(format!(
                            "({x}, {y}) in block ({}, {}) of type {:#x}: 0x5382B0's re-kinding gives {k:x?}, the map holds {:x?} (the avenues here are not laid as the generator lays them)",
                            b.0,
                            b.1,
                            self.block_type(b),
                            crate::lots::street_kind(self.tile_ref(x, y))
                        ));
                    }
                    _ => {}
                }
            }
        }
        Ok(out)
    }

    /// 0x548E50's river flags of block (x, y) (`sim::new_city::finish::river_flags`): west column's span covers y,
    /// east column's span covers y, this column's river row just below / above.
    pub(crate) fn river_flags(&self, x: u32, y: u32) -> [bool; 4] {
        let river = self.river();
        let w = self.size_blocks().0 as i32;
        let (x, y) = (x as i32, y as i32);
        let at = |c: i32| river.get(c as usize).copied();
        let (mut b8, mut b9) = (false, false);
        if let Some(rc) = at(x) {
            let row = i32::from(rc.row);
            if (row - y).abs() == 1 {
                if row < y {
                    b8 = true;
                } else {
                    b9 = true;
                }
            } else {
                let r2 = row + i32::from(rc.step);
                if (r2 - y).abs() == 1 {
                    if y <= r2 {
                        b9 = true;
                    } else {
                        b8 = true;
                    }
                }
            }
        }
        let span = |c: i32| {
            at(c).map_or(false, |rc| {
                let a = i32::from(rc.row);
                let b = a + i32::from(rc.step);
                a.min(b) <= y && y <= a.max(b)
            })
        };
        let b7 = x < w - 1 && span(x + 1);
        let b6 = x != 0 && span(x - 1);
        [b6, b7, b8, b9]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lots::street_kind;

    /// The re-kinding decode against the generator's output and the hand-made scenarios: in every shipped file
    /// (saves, scenarios, tutorials), every park block facing a tram avenue holds exactly what
    /// [`City::rekind_near`] makes from the plain ring 0x54AE60(0xF), and so do the avenue tiles that depend on it;
    /// `rekind_near` itself checks that every other tile of the blocks around it ends as the file holds it (run 70 b:
    /// with the crossing 0x24's edge kinds and the corner tiles two passes touch, e.g. Scene1's park (32, 3) beside
    /// the avenue block (31, 3) north of the crossing (31, 4), whose corner (159, 19) the crossing's row pass makes 9).
    #[test]
    fn rekind_near_matches_the_shipped_parks() {
        let Some(game) = formats::test_game_dir() else {
            return eprintln!("skip: no explicitly selected install or executable");
        };
        let g = game.root;
        let mut files: Vec<String> = ["Saved Games/Week 25.011", "Saved Games/sds.02", "Saved Games/Week 26.012", "Saved Games/sadasd.01"].iter().map(|s| s.to_string()).collect();
        files.extend((1..=10).map(|i| format!("Scenarios/Scene{i}.dat")));
        files.extend((1..=4).map(|i| format!("Tutorials/Tutorial{i}.dat")));
        let (mut n, mut by_crossing) = (0, 0);
        for f in files {
            let Ok(c) = City::load(&g.join(&f)) else {
                eprintln!("skipped: the install has no {f}");
                continue;
            };
            let (bw, bh) = c.size_blocks();
            for by in 0..bh {
                for bx in 0..bw {
                    if c.block_type((bx, by)) != 0 || !c.faces_avenue((bx, by)) {
                        continue;
                    }
                    let mut pre = HashMap::new();
                    for k in 0..25usize {
                        let p = (bx * BLOCK + (k % 5) as u32, by * BLOCK + (k / 5) as u32);
                        pre.insert(p, crate::ring_kind(k).or_else(|| street_kind(c.tile_ref(p.0, p.1))));
                    }
                    let post = c.rekind_near(&[(bx, by)], &pre).unwrap_or_else(|e| panic!("{f}: park ({bx}, {by}): {e}"));
                    for (p, k) in &post {
                        assert_eq!(*k, street_kind(c.tile_ref(p.0, p.1)), "{f}: park ({bx}, {by}) tile {p:?}");
                    }
                    // a crossing diagonal to the park: its passes re-kind the corner of the avenue block between them
                    let near = |dx: i32, dy: i32| {
                        let (x, y) = (bx as i32 + dx, by as i32 + dy);
                        x >= 0 && y >= 0 && (x as u32) < bw && (y as u32) < bh && c.block_type((x as u32, y as u32)) == 0x24
                    };
                    if [(-1, -1), (1, -1), (-1, 1), (1, 1)].iter().any(|&(dx, dy)| near(dx, dy)) {
                        by_crossing += 1;
                    }
                    n += 1;
                }
            }
        }
        assert!(n > 1000 && by_crossing > 50, "{n} parks beside avenues, {by_crossing} diagonal to a crossing");
        eprintln!("{n} parks beside avenues, {by_crossing} diagonal to a crossing");
    }

    /// The crossing's edge kinds before the re-kinding (corners 5 / 4 / 6 / 7; per edge 0x36, centre line, 0x36).
    #[test]
    fn crossing_edge_kinds() {
        let k = |c: usize, r: usize| avenue_edge_kind(0x24, r * 5 + c);
        assert_eq!((0..5).map(|r| k(0, r)).collect::<Vec<_>>(), [Some(5), Some(0x36), Some(0x25), Some(0x36), Some(6)]);
        assert_eq!((0..5).map(|r| k(4, r)).collect::<Vec<_>>(), [Some(4), Some(0x36), Some(0x25), Some(0x36), Some(7)]);
        assert_eq!((0..5).map(|c| k(c, 0)).collect::<Vec<_>>(), [Some(5), Some(0x36), Some(0x26), Some(0x36), Some(4)]);
        assert_eq!((0..5).map(|c| k(c, 4)).collect::<Vec<_>>(), [Some(6), Some(0x36), Some(0x26), Some(0x36), Some(7)]);
        assert_eq!(k(2, 2), None);
    }
}
