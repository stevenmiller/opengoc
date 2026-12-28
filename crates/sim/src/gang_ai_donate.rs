// SPDX-License-Identifier: GPL-3.0-or-later
//! Goal-tree handler **Donate** (37, `GangGoal_donate` 0x4B35F0) and its place search 0x4B3360 (run 38 C).
//!
//! Original callers: Elections (50) and PoliceChief (38), not Court Cases. See docs/systems/gang_ai.md
//! for the two constructor sites and why a refused bribe does not itself trigger a donation.
//!
//! **Place search** 0x4B3360 (`this` = the node; the gang = node `+0x10`): one `Pos` local made once (`Pos_ctor`
//! 0x606340: x = y = −1, sub-tile 0x30 / 0x30) and reused. Blocks row by row (`by` 0..h, `bx` 0..w); in each the
//! inner 3 × 3 tile pointers of the block's 5 × 5 array (`+0x18`, row `r` 1..3, column `c` 1..3, pointer
//! `r × 5 + c`). A tile whose kind (vt `+0x20`; a linked part answers its anchor's) is 7 (a charity) gets
//! `Building_street_door` 0x6071E0 on the `Pos` set to that tile's place (`bx × 5 + c`, `by × 5 + r`; emulator: the
//! transposed reading of the loop counters gives other draws). When a
//! door is found: over the 11 × 11 blocks around (`bx + dx`, `by + dy`, dx / dy −5..5, inside the map) count the
//! blocks, sum their land value (`+0x68`) and count those in the gang's territory (`+0x54C`, `BitGrid_get`). The
//! tile is taken when the territory count > 0, the mean land value < 192 and (nothing taken yet or the count is
//! lower than the taken one's); the last one taken wins. Returns the tile (its own x / y bytes `+4` / `+5`).
//!
//! **Donate** 0x4B35F0: no place → 0. Amount = `Place_donation` 0x55EC80 (the place block's land value `>> 4` ×
//! 1250 + 2500, [`crate::gang_ai_goals::donation_amount`]). Amount < allowance `+0x518`: allowance −= amount, a donate
//! order (type 8, `GangPlan_new_order` 0x6751F0) with place `+0x18` / `+0x1A` = the tile's x / y and money `+0x24` =
//! amount goes on the planning list (append unique), `+0x44` = 1, result 2. Else a Gain Money (1) child with `+0x08` =
//! amount: kept on 1 (`+0x44` = 1, result 1), deleted on 2 (`+0x44` = 0, result 1), deleted on 0 / other (result 0).

use crate::behaviour::Pos;
use crate::world::World;

/// Order type 8 (donate).
pub const DONATE_ORDER: u8 = 8;
/// Tile kind of a charity (vt `+0x20`).
pub const CHARITY_KIND: u8 = 7;

/// The place search 0x4B3360 for gang `gi`: the chosen tile's (x, y) (its own bytes `+4` / `+5`), or `None`.
/// Draws through `Building_street_door` for every charity tile met.
pub fn donate_place(w: &mut World, gi: usize) -> Option<(u16, u16)> {
    let map = w.place_map_shared();
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let grid = crate::week::territory_grid(crate::week::gang_data(w, gi)).clone();
    let land: Vec<u8> = w.game.city.blocks.iter().map(|b| b.b_68).collect();
    let in_grid = |x: i32, y: i32| {
        let i = (y * grid.w as i32 + x) as usize;
        grid.data.get(i >> 3).is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
    };
    let mut pos = crate::path::NONE;
    let mut best: Option<(u16, u16)> = None;
    let mut best_count = 0;
    for by in 0..bh {
        for bx in 0..bw {
            let bi = (by * bw + bx) as usize;
            for r in 1..4 {
                for c in 1..4 {
                    let Some(t) = w.game.city.blocks.get(bi).and_then(|b| b.tiles.get(r * 5 + c)) else { continue };
                    let (tx, ty) = (t.base.b_4, t.base.b_5);
                    // vt +0x20: a linked kind-3 / 9 part answers its anchor's kind
                    let kind = match map.tile(i32::from(tx), i32::from(ty)) {
                        Some(m) => match m.anchor {
                            Some((ax, ay)) => map.tile(i32::from(ax), i32::from(ay)).map_or(m.kind, |a| a.kind),
                            None => m.kind,
                        },
                        None => t.kind as u8,
                    };
                    // Optional extra destinations only; keep the same door, territory and budget checks.
                    if kind != CHARITY_KIND && !matches!(&t.body, formats::save::city::TileBody::Kind8 { b_44, .. }
                        if w.city_rules.accepts_civic_donation(kind, *b_44)) {
                        continue;
                    }
                    pos.x = (bx * 5 + c as i32) as i16;
                    pos.y = (by * 5 + r as i32) as i16;
                    if !crate::path::street_door(&map, &mut w.rng, &mut pos) {
                        continue;
                    }
                    let (mut count, mut sum, mut n) = (0, 0i32, 0i32);
                    for dx in -5..=5 {
                        for dy in -5..=5 {
                            let (x, y) = (bx + dx, by + dy);
                            if x < 0 || x >= bw || y < 0 || y >= bh {
                                continue;
                            }
                            n += 1;
                            sum += i32::from(land[(y * bw + x) as usize]);
                            if in_grid(x, y) {
                                count += 1;
                            }
                        }
                    }
                    if count > 0 && sum / n < 0xC0 && (best.is_none() || count < best_count) {
                        best = Some((tx, ty));
                        best_count = count;
                    }
                }
            }
        }
    }
    best
}

/// `Place_donation` 0x55EC80 for the tile at (x, y): its block's land value nibble × 1250 + 2500.
pub fn place_donation(w: &World, x: u16, y: u16) -> i32 {
    let bw = w.game.city.blocks_w as usize;
    let b = usize::from(y / 5) * bw + usize::from(x / 5);
    crate::gang_ai_goals::donation_amount(w.game.city.blocks.get(b).map_or(0, |b| b.b_68))
}

/// The donate order's place for the planning list (x / y; sub-tile as a fresh order).
pub fn order_pos(x: u16, y: u16) -> Pos {
    Pos { x: x as i16, y: y as i16, ..crate::path::NONE }
}
