// SPDX-License-Identifier: GPL-3.0-or-later
//! `Patrol_start_pos` 0x74A770 / `Pos_near_business` 0x609550 for the new city's patrol allocation, with the tile
//! kind read through the tile's **virtual** `+0x20`: a linked part of a multi-tile building (class 0x6B7540,
//! vtable 0x781260; [`Map`] `Tile::anchor`) forwards every virtual to its anchor tile `+0x6C`, so a kind-3 part of
//! a kind-9 building answers 9 and is not a legal business.
//!
//! `crate::patrol::point::near_business` reads the raw kind byte instead (the part answers 3): on seed 1 the first
//! patrol (cell (0, 2), centre (7, 57)) then stops at the part (8, 57) after 3 tries (14 draws) where the
//! emulator searches 438 tries (1 737 draws, `re/original/nc10/seed1.draws` 1245698..1247434). `TODO`: the same
//! fix in `patrol::point` (not owned here).

use crate::behaviour::Pos;
use crate::map::Map;
use crate::path::street_door;
use crate::rng::GameRng;
use crate::territory::bit;
use formats::save::objects::BitGrid;

/// The tile's virtual `+0x20` kind: a linked part answers its anchor's kind. `None`: no tile (0x664D50 null).
pub fn virtual_kind(map: &Map, x: i32, y: i32) -> Option<u8> {
    let t = map.tile(x, y)?;
    match t.anchor {
        Some((ax, ay)) if (i32::from(ax), i32::from(ay)) != (x, y) => map.tile(ax.into(), ay.into()).map(|a| a.kind),
        _ => Some(t.kind),
    }
}

/// `Pos_near_business` 0x609550 with [`virtual_kind`] (otherwise as `patrol::point::near_business`). `None` after
/// `max_tries` (the original never gives up).
pub fn near_business(map: &Map, rng: &mut GameRng, x: i16, y: i16, max_tries: u32) -> Option<Pos> {
    let mut r = 1;
    for n in 0..max_tries {
        let dx = if rng.next() & 1 == 0 { -((rng.next() % r) as i16) } else { (rng.next() % r) as i16 };
        let dy = if rng.next() & 1 == 0 { -((rng.next() % r) as i16) } else { (rng.next() % r) as i16 };
        let (tx, ty) = (x.wrapping_add(dx), y.wrapping_add(dy));
        if virtual_kind(map, tx.into(), ty.into()) == Some(3) {
            let mut p = Pos { x: tx, y: ty, sx: 0x30, sy: 0x30 };
            if street_door(map, rng, &mut p) {
                return Some(Pos { x: tx, y: ty, sx: 0x30, sy: 0x30 });
            }
        }
        if n % 12 == 0 {
            r += 1;
        }
    }
    None
}

/// `Patrol_start_pos` 0x74A770: a random set block of the grid (`rand() % w`, `rand() % h`), then
/// [`near_business`] around its centre tile `(5·x + 2, 5·y + 2)`.
pub fn start_pos(map: &Map, rng: &mut GameRng, grid: &BitGrid, max_tries: u32) -> Option<Pos> {
    if grid.w == 0 || grid.h == 0 {
        return None;
    }
    for _ in 0..max_tries {
        let x = rng.next() % grid.w as i32;
        let y = rng.next() % grid.h as i32;
        if bit(grid, x, y) {
            return near_business(map, rng, (x * 5 + 2) as i16, (y * 5 + 2) as i16, max_tries.saturating_mul(12));
        }
    }
    None
}
