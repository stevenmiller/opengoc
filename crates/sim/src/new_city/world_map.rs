// SPDX-License-Identifier: GPL-3.0-or-later
//! The [`Map`] of a new city built from the Rust generator's own output ([`CityPlan`] + [`StreetTiles`]), the
//! first piece of a `World` made by `Game_new_city` (run 10). What the generator models so far:
//!
//! | map field | source | status |
//! |---|---|---|
//! | blocks: `+0x64` type, `+0x68` density | `CityPlan::blocks` | exact (test `new_city_world_map`) |
//! | river table `+0x1398`, `+0x2DC` | `CityPlan::river`, `rail_col` | exact |
//! | street tiles: kind 0, `+0x29` street kind | `StreetTiles::street_kinds` | see the test's match count |
//! | street tiles: `+0x28` class byte (0x711AE0 table), junction flag `+0x2C & 0x10` and `+0x30` (0x5382B0 / 0x673970) | [`street_class`], [`junctions`] | see the test |
//! | building tiles: kind 1–12, `+0x18` look record, `+0x28`, `+0x38`, `+0x3C`, `+0x40`, `+0x44`, `+0x56/58`, anchor | [`super::BuildTile`] | exact on seed 1 (all 7592 tiles; test `world_map_seed1`) |
//! | quarter table `+0x1220`, doors `+0x7BC` | not generated (`locations.dat` → [`Map::set_doors`]) | quarters: `Game_ctor`'s table = the scenario's (test `quarter_table_is_game_ctors`) |
//!
//! Street tiles' `+0x18` (look record): `StreetTiles::street_looks`, exact on seed 1. Junction objects: [`junction_object`];
//! quarters: `Game_ctor`'s table (above); doors: `locations.dat`. The builders seed 1 never runs were decided by code
//! reads in run 47 V3 (`new_city.rs`; the one left there is the businesses' stale flag byte). The steps after `Economy_new` are still checked on the emulator's map
//! ([`super::emu_map`]).

use crate::map::{Band, Block, Map, Tile};

use super::{CityPlan, StreetTiles};

/// The map as far as the generator models it (tiles no builder made are `Tile::default()` with kind 13 = plain).
pub fn map_from_plan(p: &CityPlan, t: &StreetTiles) -> Map {
    map_and_junctions(p, t).0
}

/// [`map_from_plan`] and the junction table (game `+0x6F78`, [`JUNCTION_SLOTS`] entries) that 0x5382B0 / 0x673970
/// make on it ([`junction_object`]).
pub fn map_and_junctions(p: &CityPlan, t: &StreetTiles) -> (Map, Vec<Option<formats::save::city::Slot>>) {
    let (bw, bh) = (p.w, p.h);
    let blocks = p.blocks.iter().map(|b| Block { kind: b.kind, density: b.f68 }).collect();
    // `+6` = 0xFF (the tile constructors; every tile of the emulator's new city, seed 1)
    let mut tiles = vec![Tile { kind: crate::map::kind::PLAIN_13, b6: 0xFF, ..Tile::default() }; (bw * bh * 25) as usize];
    let b28 = t.street_b28();
    let l18 = t.street_looks();
    for (bi, slots) in t.street_kinds().iter().enumerate() {
        let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
        for (i, k) in slots.iter().enumerate() {
            // slot = tx·5 + ty (Block tile pointers +0x00 + 4·(tx·5 + ty))
            let (x, y) = (bx * 5 + i as i32 / 5, by * 5 + i as i32 % 5);
            let tile = &mut tiles[(y * bw * 5 + x) as usize];
            if let Some(k) = k {
                tile.kind = crate::map::kind::STREET;
                tile.street_kind = *k;
                tile.flags28 = b28[bi][i].unwrap_or_else(|| street_class(*k));
                tile.building_type = l18[bi][i].unwrap_or(0) as u16;
            }
        }
    }
    for (bi, slots) in t.building_tiles().iter().enumerate() {
        let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
        for (i, b) in slots.iter().enumerate() {
            let Some(b) = b else { continue };
            let (x, y) = (bx * 5 + i as i32 / 5, by * 5 + i as i32 % 5);
            let tile = &mut tiles[(y * bw * 5 + x) as usize];
            tile.kind = b.kind;
            tile.street_kind = 0;
            tile.building_type = b.look as u16;
            tile.flags28 = b.b28;
            tile.bits38 = b.x38;
            tile.b3c = b.x3c;
            tile.bits40 = b.x40;
            tile.main = b.main;
            tile.sub44 = b.sub44;
            tile.anchor = b.anchor.map(|a| ((bx * 5) as u16 + u16::from(a / 5), (by * 5) as u16 + u16::from(a % 5)));
        }
    }
    for (bi, slots) in t.tile_b6().iter().enumerate() {
        let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
        for (i, v) in slots.iter().enumerate() {
            if let Some(v) = v {
                tiles[((by * 5 + i as i32 % 5) * bw * 5 + bx * 5 + i as i32 / 5) as usize].b6 = *v;
            }
        }
    }
    let table = junctions(&mut tiles, bw, bh, &p.tram_cols, &p.tram_rows);
    let bands = p.river.iter().map(|r| Band { value: r.value(), step: r.step }).collect();
    (Map { blocks_w: bw, blocks_h: bh, blocks, tiles, quarters: Vec::new(), bands, g_2dc: p.rail_col, doors: Vec::new(), moved_xy: Default::default(), sync: Default::default(), kinds: Default::default() }, table)
}

/// `Tile_set_street_kind` 0x711AE0: the class byte `+0x28` of a street tile from its (remapped) street kind `+0x29`
/// (bit 0 pavement, bit 1 road; 0x21..0x24 are stored as 1, 2, 3, 0 before this switch).
pub fn street_class(k: u8) -> u8 {
    match k {
        0..=0x13 => 3,
        0x14 | 0x29 => 1,
        0x25 | 0x26 => 10,
        0x28 => 0xF,
        0x36 => 2,
        0x37 => 4,
        0x54 => 0x10,
        _ => 0,
    }
}

/// The `TileKind0B` (junction tile class 0x6737A0) replacement of 0x5382B0 (after the re-kinding, before 0x548E50;
/// no draws): tiles scanned rows outer; a street tile without the junction flag whose kind is 4–7 / 0xC–0xF turns
/// itself and its crossing into junction tiles: neither its block column nor row a tram avenue → the 2 × 2 at the
/// block corner (1 wide on the map edge); tram column only → the 5-tile row strip across the avenue (and the row
/// below, unless on the map edge); tram row only → the 5-tile column strip (and the column east); both → the 5 × 5
/// from the tile. Each new tile copies `+0x28` / `+0x29` / `+0x2C` (0x673F10), gets the junction flag `0x10` and
/// `+0x30` from [`junction_bits`] (0x673970). 0x5382B0 first empties the junction table (game `+0x6F78`, 0x549
/// entries); 0x673970 makes the junction object of a tile's index when there is none yet ([`junction_object`]), so
/// the first tile of each junction in this order decides it. Returns the table (run 34 Y2: the new city kept the
/// scenario's table, whose entries are elsewhere; a vehicle at a junction missing there never queued).
fn junctions(tiles: &mut [Tile], bw: i32, bh: i32, cols: &[i32], rows: &[i32]) -> Vec<Option<formats::save::city::Slot>> {
    let (w, h) = (bw * 5, bh * 5);
    let size = crate::map_size::MapSize::new(bw as u32, bh as u32);
    let mut table = vec![None; size.junction_slots()];
    let mut make = |tiles: &mut [Tile], x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w || y >= h {
            // not reachable (run 48 E): the tram columns are drawn in 4..=w-2 and the rows in 3..=h-4 (`layout`),
            // so the 5 x 5 / strip cases end inside the map; the 2 x 2 case reaches x - 1 or x + 1 only for
            // 0 < x < w - 1 (same for y). The original has no such test.
            return;
        }
        let t = &mut tiles[(y * w + x) as usize];
        // The original replaces any tile class here: the new TileKind0B 0x673F10 copies from the old tile only
        // `+4..+8` and the `+0xC` part (0x61FF60), `+0x24`, `+0x28` / `+0x29` and `+0x2C` bits (0xF, 0x20, 0x40,
        // 0x80, 0xF00..0xF00000), `+0x20` = 0 (0x6201E0); the port keeps the whole tile, which differs only for a
        // non-street tile. Not reached (run 49 E): no crossing tile was of another kind on seeds 1..24 (EMULATOR
        // settings), s2 / opp2 and the 12 emulator goldens (`run33_newcity::emulator_seed_goldens`, TILES equal).
        t.kind = crate::map::kind::STREET;
        t.flags2c |= crate::map::flag2c::JUNCTION;
        t.bits30 = junction_bits_in(size, x, y, cols, rows);
        if let Some(e @ None) = table.get_mut(((t.bits30 >> 5) & size.junction_index_mask()) as usize) {
            *e = Some(junction_object(x, y, t.bits30, cols.contains(&(x / 5)), rows.contains(&(y / 5)), w, h));
        }
    };
    for y in 0..h {
        for x in 0..w {
            let t = tiles[(y * w + x) as usize];
            if t.kind != crate::map::kind::STREET
                || t.flags2c & crate::map::flag2c::JUNCTION != 0
                || !matches!(t.street_kind, 4..=7 | 0xC..=0xF)
            {
                continue;
            }
            let (rx, ry) = (x % 5, y % 5);
            let col = cols.contains(&(x / 5));
            let row = rows.contains(&(y / 5));
            match (col, row) {
                (false, false) => {
                    let (nx, dx) = if x == 0 || x == w - 1 { (1, 0) } else if rx == 4 { (2, 0) } else { (2, -1) };
                    let (ny, dy) = if y == 0 || y == h - 1 { (1, 0) } else if ry == 4 { (2, 0) } else { (2, -1) };
                    for j in 0..ny {
                        for i in 0..nx {
                            make(tiles, x + dx + i, y + dy + j);
                        }
                    }
                }
                (true, false) => {
                    let x0 = x - rx;
                    let ys: &[i32] = if y == 0 || y == h - 1 { &[0] } else { &[0, 1] };
                    for &j in ys {
                        for i in 0..5 {
                            make(tiles, x0 + i, y + j);
                        }
                    }
                }
                (false, true) => {
                    let y0 = y - ry;
                    let xs: &[i32] = if x == 0 || x == w - 1 { &[0] } else { &[0, 1] };
                    for &i in xs {
                        for j in 0..5 {
                            make(tiles, x + i, y0 + j);
                        }
                    }
                }
                (true, true) => {
                    for j in 0..5 {
                        for i in 0..5 {
                            make(tiles, x + i, y + j);
                        }
                    }
                }
            }
        }
    }
    table
}

/// Entries of the junction table of the original's city (game `+0x6F78`; 0x5382B0 clears 0x549 dwords); any size:
/// [`crate::map_size::MapSize::junction_slots`].
pub const JUNCTION_SLOTS: usize = crate::map_size::MapSize::ORIGINAL.junction_slots();

/// The junction object 0x673970 makes for the tile (x, y) whose `+0x30` is `bits` ([`junction_bits`]): `Junction_ctor`
/// 0x47C390 (all fields 0, the go masks' low halves 0), then `Junction_set_kind` 0x47C7C0(x, y, kind): `+0` kind,
/// `+1` / `+2` the tile, `+4` the kind's lane bits. The kind by the tile's place (`col` / `row`: its block column /
/// row is a tram avenue; c = bits 2–4 of `bits`, `w` / `h` the map size in tiles):
/// - avenue crossing: 0;
/// - tram column only: c 0 → 1 (3 on the last row), c 3 → 2;
/// - tram row only: c 0 → 4 (6 on the last column), c 1 → 5;
/// - neither: c 0 → 7 (0xB last row, 9 last column, 0xE both), c 1 → 8 (0xF last row), c 2 → 0xC, c 3 → 0xA
///   (0xD last column).
///
/// Other corners skip 0x47C7C0: the object stays as constructed (kind 0, tile (0, 0), `+4` = 0).
pub fn junction_object(x: i32, y: i32, bits: u32, col: bool, row: bool, w: i32, h: i32) -> formats::save::city::Slot {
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
    // `+4` after 0x47C7C0 on a fresh object, by kind
    const LANES: [u8; 16] = [0x2D, 0x15, 0xD, 0xD, 0x2A, 0x29, 0x29, 0x12, 0x11, 0x11, 0xA, 0xA, 9, 9, 9, 9];
    let ((kind, x, y), v) = kind.map_or(((0, 0, 0), 0), |k| ((k, x as u16, y as u16), LANES[usize::from(k)]));
    // the saved byte of `+4` (0x47C720): bits 0–2 → 5–7, bits 3–5 → 2–4, bit 6 → 1, bit 7 → 0
    let packed_4 = (v & 7) << 5 | ((v >> 3) & 7) << 2 | ((v >> 6) & 1) << 1 | (v >> 7) & 1;
    formats::save::city::Slot { kind, x, y, packed_4, pairs: [[0; 2]; 4] }
}

/// 0x673970(x, y): a junction tile's `+0x30`: bits 5–15 the junction index `cy · 0x29 + cx` (the vertex of the
/// block grid it belongs to; 0x29 fixed) and bits 2–4 its place in the crossing (0 / 4 / 8 / 0xC = the four
/// corners, 0x10 = inside an avenue crossing).
pub fn junction_bits(x: i32, y: i32, cols: &[i32], rows: &[i32]) -> u32 {
    junction_bits_in(crate::map_size::MapSize::FIXED, x, y, cols, rows)
}

/// [`junction_bits`] for a city of `size` (run 81 g): stride [`MapSize::junction_stride`] and mask
/// [`MapSize::junction_index_mask`] (0x29 and 0x7FF for every city that is not large).
///
/// [`MapSize::junction_stride`]: crate::map_size::MapSize::junction_stride
/// [`MapSize::junction_index_mask`]: crate::map_size::MapSize::junction_index_mask
pub fn junction_bits_in(size: crate::map_size::MapSize, x: i32, y: i32, cols: &[i32], rows: &[i32]) -> u32 {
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
    ((((cy * size.junction_stride() + cx) as u32) & size.junction_index_mask()) << 5) | bits
}
