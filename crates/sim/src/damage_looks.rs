// SPDX-License-Identifier: GPL-3.0-or-later
//! Damaged-building looks (run 34 X): `Block_refresh_damage_looks` 0x5560B0, `Tile_damage_look` 0x528170 and
//! `Tile_add_rubble` 0x529140. They change the saved tiles (the street view draws from them) and draw game random
//! numbers, so they are part of the simulation.
//!
//! Callers: `MapMarker_tick` 0x51D1A0 for a script step with its flag set, once per side that runs the step, on the
//! block of the marker's tile `+0xC` ([`crate::map_markers::tick`]); `Projectile_tick` 0x721DD0 after a code-3 hit on
//! a building tile (kinds 1..11, projectile flag `+0x2C`), on the block of the impact tile
//! ([`crate::tick::projectile::world_step`]).
//!
//! - 0x5560B0 (this = block): the inner 3 × 3 tiles (block pointer slots 6..8, 11..13, 16..18: in-block x 1..3
//!   outer, y 1..3 inner) whose kind (slot `+0x20`) is 1..10 get 0x528170.
//! - 0x528170 (this = tile) by the tile's state (slot `+0xC8`: `+0x38 & 7`, a linked part's is its anchor's):
//!   - 1 (damaged) / 2 (burning): `+0x38 |= 0x4000` (bit 14, read by `TileBuilding_bit14` 0x529110; the street view
//!     then draws the building with its state grid and, burning, the marker's fire behind it). This is the only
//!     writer that sets the bit; the repairs 0x52D330 / 0x55F270 (`crate::legal_week`) clear it with the state.
//!   - 3 (destroyed): 0x529140, then the rubble look: for the neighbours north (x, y − 1), east (x + 1, y), west
//!     (x − 1, y), south (x, y + 1) — each present, kind > 0 and (kind > 10 or not destroyed) — mask bits 8 / 4 /
//!     2 / 1 for each of its levels (path count); then the tile's own path (slot `+0x1C`, tile `+0xC`, n levels):
//!     the top word = the first entry of table A (n = 1) or table B, `+0xE` = the first word of game `+0x818`,
//!     `+0x10` = 0xFFFF; levels 0..n − 2 from a random row of a table (row `rand() % count`, column = the level's
//!     mask): level 0 table A, the others table B, except — when bit 0 of the top level's row offset byte is set —
//!     level n − 2 from table C. One game draw per level below the top.
//!   - 0 and 4..7: nothing.
//! - 0x529140 (this = tile): for the neighbours west, north, east, south that are street tiles (kind 0) a new plain
//!   entity (0x18 bytes, type 3, look `+0xC` 0x1F: the rubble pile) facing `+0xE` 0 / 1 / 2 / 3 (`+0x10` 2 / 3 / 0 /
//!   1) at sub-tile (0x5F, 0x30) / (0x30, 0x5F) / (0, 0x30) / (0x30, 0) of that street tile, put on the tile's entity
//!   list by `Entity_set_pos` (head insertion). It is in no game list, so it lives as street furniture: the street
//!   tile's saved sub-objects ([`formats::save::city::TileSub`], written head first by `Tile_write` 0x61F690), here
//!   inserted at index 0. Every call adds new piles (a bombed building's two sides each run the flagged step).
//!
//! Tables (`locations.dat`, loaded by 0x727660 at game `+0x7B8`): A = game `+0x7F4` count / `+0x7F8` rows, B =
//! `+0x7FC` / `+0x800`, C = `+0x804` / `+0x808` (rows of 16 location words, `LocationsDat::blocks`), `+0x818` = the
//! first list of `LocationsDat::lists`. Emulator-checked: crates/sim/tests/run34_chunk19.rs.

use crate::tick::building_attack::{save_tile, tile_class, TileClass};
use crate::world::World;
use formats::save::city::{Building, TileBody, TileSub};

/// The rubble tables of `locations.dat` (see the module notes).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct DamageLooks {
    /// Tables A, B, C (game `+0x7F8`, `+0x800`, `+0x808`): rows of 16 location words, column = neighbour mask.
    pub tables: [Vec<[u16; 16]>; 3],
    /// The first word of game `+0x818` (the destroyed tile's path `+0xE`).
    pub path_e: u16,
}

impl DamageLooks {
    pub fn from_locations(loc: &formats::locations::LocationsDat) -> DamageLooks {
        let row = |b: &[u8; 32]| std::array::from_fn(|i| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]));
        DamageLooks {
            tables: std::array::from_fn(|t| loc.blocks[t].iter().map(row).collect()),
            path_e: loc.lists[0].first().copied().unwrap_or(0),
        }
    }
}

fn building(b: &TileBody) -> Option<&Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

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

fn tile_at(w: &World, x: i32, y: i32) -> Option<(usize, usize)> {
    let (x, y) = (i16::try_from(x).ok()?, i16::try_from(y).ok()?);
    save_tile(w, x, y)
}

/// Slot `+0xC8` of save tile (bi, k): `+0x38 & 7` (a linked part forwards to its anchor, 0x6B7940).
pub fn tile_state(w: &World, bi: usize, k: usize) -> u8 {
    let (fb, fk) = match tile_class(w, bi, k) {
        TileClass::Part { anchor, .. } => anchor,
        _ => (bi, k),
    };
    building(&w.game.city.blocks[fb].tiles[fk].body).map_or(0, |b| b.bits_38_a & 7)
}

/// `Block_refresh_damage_looks` 0x5560B0 on block (bx, by).
pub fn refresh_block(w: &mut World, bx: i32, by: i32) {
    for tx in 1..=3 {
        for ty in 1..=3 {
            let Some((bi, k)) = tile_at(w, bx * 5 + tx, by * 5 + ty) else { continue };
            if (1..=10).contains(&w.game.city.blocks[bi].tiles[k].kind) {
                tile_damage_look(w, bi, k);
            }
        }
    }
}

/// [`refresh_block`] on the block of tile (x, y).
pub fn refresh_block_of(w: &mut World, x: i16, y: i16) {
    if x >= 0 && y >= 0 {
        refresh_block(w, i32::from(x) / 5, i32::from(y) / 5);
    }
}

/// `Tile_damage_look` 0x528170 on save tile (bi, k).
pub fn tile_damage_look(w: &mut World, bi: usize, k: usize) {
    match tile_state(w, bi, k) {
        1 | 2 => {
            if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
                b.bits_38_c |= 1;
            }
        }
        3 => destroyed_look(w, bi, k),
        _ => {}
    }
}

/// Mask bytes: the original's stack array holds 10 (more levels would write past it; not reached: building tiles
/// have 1..5 look levels in the 4 shipped and 485 emulator saves, run 49 d4 probe).
const MASK_LEVELS: usize = 10;

fn destroyed_look(w: &mut World, bi: usize, k: usize) {
    let (x, y) = {
        let b = &w.game.city.blocks[bi].tiles[k].base;
        (i32::from(b.b_4), i32::from(b.b_5))
    };
    add_rubble(w, x, y);
    let mut mask = [0u8; MASK_LEVELS];
    for (dx, dy, bit) in [(0, -1, 8u8), (1, 0, 4), (-1, 0, 2), (0, 1, 1)] {
        let Some((nb, nk)) = tile_at(w, x + dx, y + dy) else { continue };
        let kind = w.game.city.blocks[nb].tiles[nk].kind as i8;
        if kind > 0 && (kind > 10 || tile_state(w, nb, nk) != 3) {
            let levels = w.game.city.blocks[nb].tiles[nk].base.path_words.len().min(MASK_LEVELS);
            for m in &mut mask[..levels] {
                *m |= bit;
            }
        }
    }
    let looks: std::sync::Arc<DamageLooks> = w.assets.as_ref().map(|a| a.damage_looks.clone()).unwrap_or_default();
    let first = |t: usize| looks.tables[t].first().map_or(0, |r| r[0]);
    let n = w.game.city.blocks[bi].tiles[k].base.path_words.len();
    {
        let p = &mut w.game.city.blocks[bi].tiles[k].base;
        // n == 0 would write before the array in the original; never seen (no building tile without a look level
        // in 489 saves, run 49 d4): skipped here
        if n == 1 {
            p.path_words[0] = first(0);
        } else if n > 1 {
            p.path_words[n - 1] = first(1);
        }
        p.path_e = looks.path_e;
        p.path_10 = 0xFFFF;
    }
    let flagged_top = n >= 1 && w.game.city.blocks[bi].tiles[k].base.path_bytes.get(n - 1).is_some_and(|b| b & 1 != 0);
    for i in 0..n.saturating_sub(1) {
        let t = if i == 0 {
            0
        } else if flagged_top && n - i == 2 {
            2
        } else {
            1
        };
        let r = w.rng.next();
        let rows = &looks.tables[t];
        if rows.is_empty() {
            // the original divides by the row count 0 here (no `locations.dat` loaded: not a real game)
            continue;
        }
        let row = (r % rows.len() as i32) as usize;
        let col = usize::from(mask.get(i).copied().unwrap_or(0) & 0xF);
        w.game.city.blocks[bi].tiles[k].base.path_words[i] = rows[row][col];
    }
}

/// `Tile_add_rubble` 0x529140 for the destroyed tile (x, y): a rubble pile on each street neighbour.
pub fn add_rubble(w: &mut World, x: i32, y: i32) {
    for (dx, dy, face, face2, sx, sy) in [(-1, 0, 0u8, 2u8, 0x5Fu8, 0x30u8), (0, -1, 1, 3, 0x30, 0x5F), (1, 0, 2, 0, 0, 0x30), (0, 1, 3, 1, 0x30, 0)] {
        let (nx, ny) = (x + dx, y + dy);
        let Some((nb, nk)) = tile_at(w, nx, ny) else { continue };
        let t = &mut w.game.city.blocks[nb].tiles[nk];
        if t.kind != 0 {
            continue;
        }
        t.base.subs.insert(
            0,
            TileSub {
                b_e: face,
                b_10: face2,
                b_f: 0,
                w_c: 0x1F,
                b_11: 0,
                kind: 3,
                pos: formats::save::report::Rec6 { a: nx as u16, b: ny as u16, c: sx, d: sy },
            },
        );
        t.base.sub_count = t.base.subs.len() as u32;
        // at the head of the tile's list (`Entity_set_pos` -> tile vt `+0x30` = `Tile_add_entity` 0x61EEA0): in front
        // of the people already there until a save / load (street view order, run 50 f6)
        w.tile_people.add_sub(nx as i16, ny as i16);
    }
}
