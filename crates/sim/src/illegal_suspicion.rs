// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly suspicion level of an illegal business (kind-2 / kind-4 map tile, byte `+0x44`).
//!
//! Read from the disassembly / decompilation of `Kind2_suspicion_reset` 0x6EC950 (called at the end of the
//! kind-2 tile's virtual slot `+0x18`, 0x6ED000, which `Block_clear_destroyed` 0x557A40 calls for every anchor tile
//! in `Week_end` step 15) and the kind-2 loop of `Gang_week_update` 0x6CFB30 (step 18). Spec:
//! docs/systems/save_pairs.md "Kind-2 byte +0x44".
//!
//! Every week end first **resets** `+0x44` from the tables: the suspicion of the illegal business's crime
//! (`crime.txt` column "suspicion", record [`crime_index`]) scaled by how well the legal "front" hides it (the
//! building at the business's position `+0x56`/`+0x58`):
//!
//! | front (map tile at `+0x56`, its anchor) | `+0x44` |
//! |---|---|
//! | none, or a kind other than 3 / 9 | 4 × suspicion |
//! | kind 3 (legal business), state != 0 | 4 × suspicion |
//! | kind 3, state 0, `Business Suspicion.txt`[business][illegal type] = 0 / 1 / 2 | 4× / 2× / 1× suspicion |
//! | kind 3, state 0, table value > 2 | unchanged |
//! | kind 9, state != 0 | 4 × suspicion |
//! | kind 9, state 0, illegal type 0, 3, 4, 5, 7 or 9 | 2 × suspicion |
//! | kind 9, state 0, other types | 4 × suspicion |
//!
//! (byte arithmetic, wrapping). Then `Gang_week_update` adds `(gang +0x830 - 1000) / 1000` (C division) to the
//! byte of every tile in the gang's list `+0x1FC` (`gang_week::kind2_byte_delta`): −1 when the accountant's
//! unlaundered money `+0x830` is 0, 0 for 1..1999, +1 for 2000..2999 and so on.
//!
//! Verified on every saved game: each kind-2 tile's saved byte equals the reset value plus its gang's delta.

use crate::world::World;
use formats::save::city::{Kind2, TileBody};
use formats::tables::Tables;

/// The `crime.txt` record of an illegal business type (byte `+0x54`; the switch in 0x6EC950). Types 10, 13 and
/// > 14 (15 = none) use record 0x2C.
pub fn crime_index(illegal_type: u8) -> usize {
    match illegal_type {
        0 => 0x2D,
        1 => 0x2E,
        2 => 0x2F,
        3 => 0x30,
        4 => 0x32,
        5 => 0x33,
        6 => 0x34,
        7 => 0x35,
        8 => 0x31,
        9 => 0x36,
        0x0B => 0x38,
        0x0C => 0x39,
        0x0E => 0x37,
        _ => 0x2C,
    }
}

/// The building an illegal business hides in (the tile at its `+0x56`/`+0x58`, after `Tile_anchor` 0x5C4610).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// No tile there (off the map).
    None,
    /// A tile of another kind (its kind byte).
    Other(u8),
    /// Kind 3 (legal business): state (bits 0–2 of `+0x38`, virtual `+0xC8`) and business type (`+0x44`,
    /// virtual `+0x12C`).
    Legal { state: u8, business: u8 },
    /// Kind 9: state.
    Kind9 { state: u8 },
}

/// `0x6EC950`: the reset value of `+0x44`, or `None` when the original leaves the byte unchanged (a kind-3 front
/// whose `Business Suspicion.txt` value is above 2).
pub fn reset_value(tables: &Tables, illegal_type: u8, front: Front) -> Option<u8> {
    let s = tables.crimes.get(crime_index(illegal_type)).map_or(0, |c| c.suspicion);
    let x4 = s.wrapping_mul(4);
    match front {
        Front::None | Front::Other(_) => Some(x4),
        Front::Legal { state, business } => {
            if state != 0 {
                return Some(x4);
            }
            // game +0x25F8 + 15 × business + type; rows past the table would read other game memory: not reachable,
            // a front is a legal kind-3 business, whose types are groups 0 / 1 (< `group_first[2]` = 150, run 49 d).
            let v = tables.business_suspicion.rows.get(usize::from(business)).and_then(|r| r.get(usize::from(illegal_type))).copied();
            match v {
                Some(0) => Some(x4),
                Some(1) => Some(s.wrapping_mul(2)),
                Some(2) => Some(s),
                _ => None,
            }
        }
        Front::Kind9 { state } => {
            if state == 0 && matches!(illegal_type, 0 | 3 | 4 | 5 | 7 | 9) {
                Some(s.wrapping_mul(2))
            } else {
                Some(x4)
            }
        }
    }
}

/// `Tile_anchor` 0x5C4610 of the front position `+0x56` / `+0x58`, which 0x6EC950 writes back there before it looks
/// at the tile: a linked part of a kind-3 / 9 building (tile `a != -1`, vt `+0x11C` = its anchor `+0x6C`) gives its
/// anchor's own position bytes `+4` / `+5` (run 34 AC; after a GX5 build those are the bugged bytes, so the front
/// moves to whatever tile is there). Kinds 6 / 7 / 8: the door searches 0x5C4950 / 0x5C4700 / 0x5C4A60 on the place
/// map (`gang_ai_handlers7::world_anchor`, run 51 d; was the tile itself). Not met in the saves: the front of all
/// 4396 kind-2 tiles of 506 saves (install, scenarios, re/extract/state) is a kind-9 tile. Off the map unchanged
/// (the original would call through NULL).
pub fn front_anchor(w: &World, k2: &Kind2) -> (u16, u16) {
    front_anchor_xy(w, k2.rec_56.a, k2.rec_56.b)
}

/// [`front_anchor`] of a front position (x, y).
pub fn front_anchor_xy(w: &World, x: u16, y: u16) -> (u16, u16) {
    let Some((bi, k)) = crate::tick::building_attack::save_tile(w, x as i16, y as i16) else { return (x, y) };
    let t = &w.game.city.blocks[bi].tiles[k];
    if (t.kind == 3 || t.kind == 9) && t.a != -1 {
        if let Some((ab, ak)) = crate::tick::building_attack::part_anchor(w, bi, k) {
            let b = &w.game.city.blocks[ab].tiles[ak].base;
            return (u16::from(b.b_4), u16::from(b.b_5));
        }
    }
    if matches!(t.kind, 6..=8) {
        let k8 = crate::population_week::Kind8Anchors::new(w);
        let (ax, ay) = crate::gang_ai_handlers7::world_anchor(w, &k8, i32::from(x), i32::from(y));
        return (ax as u16, ay as u16);
    }
    (x, y)
}

/// 0x6EC950's first step on kind-2 / 4 tile `ti` of block `bi`: `+0x56` / `+0x58` = [`front_anchor`].
fn anchor_front(w: &mut World, bi: usize, ti: usize) {
    let a = match &w.game.city.blocks[bi].tiles[ti].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => front_anchor(w, k2),
        _ => return,
    };
    if let TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } = &mut w.game.city.blocks[bi].tiles[ti].body {
        (k2.rec_56.a, k2.rec_56.b) = a;
    }
}

/// The front of a kind-2 tile in the World's map: the tile at `+0x56` / `+0x58` (call [`front_anchor`] first, as
/// 0x6EC950 does).
pub fn front_of(w: &World, k2: &Kind2) -> Front {
    front_of_xy(w, k2.rec_56.a, k2.rec_56.b)
}

/// [`front_of`] for a front position (x, y).
pub fn front_of_xy(w: &World, x: u16, y: u16) -> Front {
    let city = &w.game.city;
    let (x, y) = (usize::from(x), usize::from(y));
    let bw = city.blocks_w as usize;
    if x >= bw * 5 || y >= city.blocks_h as usize * 5 {
        return Front::None;
    }
    // `Map_tile_at` 0x664D50 (0x6EC950; run 34 AC: by the block's pointers, not the tiles' position bytes)
    let Some(t) = city.blocks.get((y / 5) * bw + x / 5).and_then(|b| b.tiles.get((y % 5) * 5 + x % 5)) else {
        return Front::None;
    };
    match (&t.body, t.kind) {
        (TileBody::Kind3 { building, k3 }, 3) => Front::Legal { state: building.bits_38_a, business: k3.b_44 },
        (TileBody::Kind3 { building, .. } | TileBody::Kind9 { building, .. }, 9) => Front::Kind9 { state: building.bits_38_a },
        _ => Front::Other(t.kind),
    }
}

/// Resets `+0x44` of every kind-2 / kind-4 tile of the map (the part of `Week_end` step 15 that 0x6ED000 does
/// through 0x6EC950). A controlled tile (controller `+0x2C` set) whose flag word has bit 0x200 (for sale) is
/// skipped: 0x6ED000 sells it (`Gang_sell_property`) and returns before the reset. A simplified stand-alone helper
/// (no caller in the week): the week runs the whole 0x6ED000 in [`crate::kind2_week::week_tile`] (dead controller
/// dropped, the sale only for a gang / type-0x1C controller, stat transfers, costs) and then [`reset_tile_now`].
/// Returns the number of bytes set.
pub fn reset_all(w: &mut World) -> usize {
    let controlled: std::collections::HashSet<(u32, u8)> =
        w.tile_links.iter().filter(|l| l.f_2c.obj().is_some()).map(|l| (l.block, l.tile)).collect();
    let mut todo = Vec::new();
    for (bi, b) in w.game.city.blocks.iter().enumerate() {
        for (ti, t) in b.tiles.iter().enumerate() {
            if let TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } = &t.body {
                if building.bits_38_b & 0x200 != 0 && controlled.contains(&(bi as u32, ti as u8)) {
                    continue;
                }
                todo.push((bi, ti));
            }
        }
    }
    todo.into_iter().filter(|&(bi, ti)| reset_tile_now(w, bi, ti)).count()
}

/// [`reset_all`] for the one tile `ti` of block `bi` (the per-tile `+0x18` 0x6ED000 that `Block_tiles_week`
/// 0x557A40 interleaves with the removal). Returns whether the byte was set.
pub fn reset_tile(w: &mut World, bi: usize, ti: usize) -> bool {
    let controlled = w.tile_links.iter().any(|l| l.f_2c.obj().is_some() && l.block as usize == bi && usize::from(l.tile) == ti);
    match &w.game.city.blocks[bi].tiles[ti].body {
        TileBody::Kind2 { building, .. } | TileBody::Kind4 { building, .. } => {
            if building.bits_38_b & 0x200 != 0 && controlled {
                return false;
            }
        }
        _ => return false,
    }
    reset_tile_now(w, bi, ti)
}

/// 0x6EC950 itself on kind-2 / 4 tile `ti` of block `bi`, with no sale test (the caller, `sim::kind2_week`, has
/// already returned for a tile it sold). Returns whether the byte was set.
pub fn reset_tile_now(w: &mut World, bi: usize, ti: usize) -> bool {
    anchor_front(w, bi, ti);
    let v = match &w.game.city.blocks[bi].tiles[ti].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => reset_value(&w.tables, k2.b_54, front_of(w, k2)),
        _ => return false,
    };
    let Some(v) = v else { return false };
    if let TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } = &mut w.game.city.blocks[bi].tiles[ti].body {
        k2.b_44 = v;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crime_records() {
        assert_eq!(crime_index(10), 0x2C);
        assert_eq!(crime_index(13), 0x2C);
        assert_eq!(crime_index(15), 0x2C);
        assert_eq!(crime_index(8), 0x31);
        assert_eq!(crime_index(0x0E), 0x37);
    }
}
