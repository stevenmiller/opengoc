// SPDX-License-Identifier: GPL-3.0-or-later
//! The city blocks' trouble counters (block `+0x76`, i16) and the weekly heat map (block `+0x74`, u8)
//! (docs/systems/trouble.md, run 22).
//!
//! Life cycle in the original:
//! - `Block_ctor` 0x545890 zeroes both; the save does not hold them (the block reader 0x54EE90 / `Tile_read`
//!   0x61F530 read the tile flag `+8` directly, without the setter), so both are 0 after a load.
//! - `Tile_set_hot_spot` 0x61F7F0 (tile vtable slot `+0x2C`; building tiles forward it to their anchor, 0x6B79E0):
//!   tile `+8` = flag; the tile's block (tile `+4 / 5`, `+5 / 5`, `Map_width_blocks`) `+0x76` += 1 (i16, wrapping)
//!   when the flag is non-zero, = 0 when it is zero. Callers: a body laid on a tile (`| 2`: `Hood_tick`,
//!   `Civilian_behave`, `Person11_tick`, `Person13_tick`), `Building_attacked` 0x524820 (`| 1` / `| 4`), and
//!   0x602E80 (from `Organiser_close` 0x5FDDB0: every tile of the map set to 0, so every block's `+0x76` = 0).
//! - `Week_end` 0x65FA00 (after `Week_fix_references`): `+0x74` = `+0x76 × 255 / max` (`weekly_report::normalise_blocks`).
//! - Readers: `Police_trouble_near` 0x666EA0 (`+0x76` != 0 within ±4 blocks; business patrols), `Police_allocate_patrols`
//!   0x577450 (`+0x74` in the cell score), the City Plan crime-hot-spots overlay (0x4EE5B0 / 0x757B18:
//!   `+0x74 >> 5` where `+0x76` != 0).

use crate::world::World;

/// One block's counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct BlockTrouble {
    /// `+0x74`: the heat map of the last `Week_end` (0..255).
    pub heat: u8,
    /// `+0x76`: hot-spot sets since the block was last cleared.
    pub count: i16,
}

/// The grid `Police_trouble_near` assumes (hard-coded 0x28 columns, 0x500 entries).
const NEAR_W: i32 = crate::map_size::MapSize::FIXED.blocks_w as i32;
const NEAR_H: i32 = crate::map_size::MapSize::FIXED.blocks_h as i32;

impl World {
    /// Block `bi`'s counters (zero when out of range).
    pub fn block_trouble(&self, bi: usize) -> BlockTrouble {
        self.block_trouble.get(bi).copied().unwrap_or_default()
    }

    fn block_trouble_mut(&mut self, bi: usize) -> Option<&mut BlockTrouble> {
        let n = self.game.city.blocks.len();
        if self.block_trouble.len() < n {
            self.block_trouble.resize(n, BlockTrouble::default());
        }
        self.block_trouble.get_mut(bi)
    }

    /// `Tile_set_hot_spot` 0x61F7F0 on tile `k` of block `bi`: tile `+8` = `flag`; the block of the tile's own
    /// coordinates (`+4`, `+5`) counts up (flag != 0) or is cleared (flag == 0).
    pub fn set_hot_spot(&mut self, bi: usize, k: usize, flag: u8) {
        let bw = self.game.city.blocks_w as usize;
        let Some(t) = self.game.city.blocks.get_mut(bi).and_then(|b| b.tiles.get_mut(k)) else { return };
        t.base.b_8 = flag;
        let own = usize::from(t.base.b_5 / 5) * bw + usize::from(t.base.b_4 / 5);
        if let Some(c) = self.block_trouble_mut(own) {
            c.count = if flag != 0 { c.count.wrapping_add(1) } else { 0 };
        }
    }

    /// The callers' `tile->vt[+0x2C](tile->vt[+0x28]() | bits)` on map tile (x, y) (nothing off the map): the flag
    /// byte `+8` of this tile with `bits` added goes to [`World::set_hot_spot`] on this tile, or, for a linked part
    /// of a kind-3 / 9 business (vtable 0x781260), on its anchor: the part's `+0x28` is `Tile_get_flag8` 0x61F7E0 on
    /// its own byte, its `+0x2C` is 0x6B79E0, which forwards to the anchor's (`+0x6C`) `+0x2C` (emulator golden
    /// `fwd_*`, `tools/troublecase.py`). Used by bodies (`| 2`, [`World::lay_body`]) and the raid (`| 0x50`).
    pub fn or_hot_spot(&mut self, x: i16, y: i16, bits: u8) {
        use crate::tick::building_attack::{save_tile, tile_class, TileClass};
        let Some((bi, k)) = save_tile(self, x, y) else { return };
        let flag = self.game.city.blocks[bi].tiles[k].base.b_8 | bits;
        let (fb, fk) = match tile_class(self, bi, k) {
            TileClass::Part { anchor, .. } => anchor,
            _ => (bi, k),
        };
        self.set_hot_spot(fb, fk, flag);
    }

    /// 0x602E80 (called first by `Organiser_close` 0x5FDDB0, when the planning screen is left and the week's
    /// action starts): every tile's hot-spot flag `+8` = 0, so every block's `+0x76` = 0 (`+0x74` is kept).
    /// The window closes and the report clean-up 0x437D70 it also does are not part of this.
    pub fn clear_hot_spots(&mut self) {
        for b in &mut self.game.city.blocks {
            for t in &mut b.tiles {
                t.base.b_8 = 0;
            }
        }
        let n = self.game.city.blocks.len();
        self.block_trouble.resize(n, BlockTrouble::default());
        for c in &mut self.block_trouble {
            c.count = 0;
        }
    }

    /// `Week_end` 0x65FA00, the heat map: every block's `+0x74` = `+0x76 × 255 / max` (0 when the maximum is 0).
    pub fn week_heat_map(&mut self) {
        let n = self.game.city.blocks.len();
        self.block_trouble.resize(n, BlockTrouble::default());
        let counts: Vec<i16> = self.block_trouble.iter().map(|c| c.count).collect();
        for (c, h) in self.block_trouble.iter_mut().zip(crate::weekly_report::normalise_blocks(&counts)) {
            c.heat = h;
        }
    }

    /// `Police_trouble_near` 0x666EA0(x, y): a block within ±4 blocks of tile (x, y)'s block has a non-zero `+0x76`.
    /// The original indexes the block table as 40 × 32 whatever the map size (row · 40 + column); entries past the
    /// end of the table read as 0 here (the original reads past its table only on maps smaller than 40 × 32; run 49
    /// d5: all 487 probed saves, shipped and emulator-made, are 40 × 32, so not reached).
    /// Run 82 f: a Fan large city uses its own size (`World::rule_size`; 40 would read the wrong blocks there).
    pub fn trouble_near(&self, x: i32, y: i32) -> bool {
        let rule = self.rule_size();
        let (near_w, near_h) = if rule == crate::map_size::MapSize::FIXED { (NEAR_W, NEAR_H) } else { (rule.blocks_w as i32, rule.blocks_h as i32) };
        crate::patrol::business::trouble_near_in(
            (near_w, near_h),
            |bx, by| {
                debug_assert!((0..near_w).contains(&bx) && (0..near_h).contains(&by));
                self.block_trouble((by * near_w + bx) as usize).count
            },
            x,
            y,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patrol::business::trouble_near;

    /// `Tile_set_hot_spot` 0x61F7F0 in the emulator (`tools/troublecase.py`, cases set_*): flag, `+0x76` before,
    /// `+0x76` after, tile `+8` after.
    const SET: &[(&str, u8, u16, u16, u8)] = &[
        ("set_inc", 0x1, 0x5, 0x0006, 0x01),
        ("set_clear", 0x0, 0x5, 0x0000, 0x00),
        ("set_wrap", 0x80, 0x7fff, 0x8000, 0x80),
        ("set_first", 0x4, 0x0, 0x0001, 0x04),
        ("set_clear_neg", 0x0, 0xfff0, 0x0000, 0x00),
    ];

    #[test]
    fn set_hot_spot_golden() {
        for &(name, flag, before, after, b8) in SET {
            let c = BlockTrouble { heat: 0, count: before as i16 };
            let n = if flag != 0 { c.count.wrapping_add(1) } else { 0 };
            assert_eq!(n as u16, after, "{name}");
            assert_eq!(flag, b8, "{name}");
        }
    }

    /// `Police_trouble_near` 0x666EA0 in the emulator (`tools/troublecase.py`, cases near_*): tile (x, y), the one
    /// block with a non-zero `+0x76` (value), the return value.
    const NEAR: &[(&str, (i32, i32), Option<(i32, i32)>, u16, u8)] = &[
        ("near_none", (50, 50), None, 0x0, 0),
        ("near_corner", (50, 50), Some((14, 14)), 0x1, 1),
        ("near_out_x", (50, 50), Some((15, 10)), 0x1, 0),
        ("near_out_y", (50, 50), Some((10, 5)), 0x3, 0),
        ("near_negative", (50, 50), Some((10, 10)), 0xffff, 1),
        ("near_edge_00", (2, 2), Some((0, 0)), 0x2, 1),
        ("near_edge_max", (199, 159), Some((39, 31)), 0x1, 1),
        ("near_neg_coord", (-3, -3), Some((4, 4)), 0x1, 1),
        ("near_neg_coord_out", (-3, -3), Some((5, 0)), 0x1, 0),
        ("near_low_rows", (50, 170), Some((10, 31)), 0x1, 1),
    ];

    /// The building part's slot `+0x2C` 0x6B79E0 in the emulator (`tools/troublecase.py`, cases fwd_*): flag,
    /// anchor block `+0x76` before, part block `+0x76` before, then anchor `+8`, anchor block `+0x76`, part `+8`
    /// (0x33 before), part block `+0x76` after: everything lands on the anchor and its block.
    const FWD: &[(&str, u8, u16, u16, u8, u16, u8, u16)] = &[
        ("fwd_body", 0x33, 0x4, 0x9, 0x33, 0x0005, 0x33, 0x0009),
        ("fwd_raid", 0x50, 0x0, 0x0, 0x50, 0x0001, 0x33, 0x0000),
        ("fwd_clear", 0x0, 0x7, 0x9, 0x00, 0x0000, 0x33, 0x0009),
    ];

    #[test]
    fn forward_golden() {
        for &(name, flag, before, part_before, a8, a76, p8, p76) in FWD {
            // [`World::or_hot_spot`] sends the flag to the anchor's setter only; the part is untouched
            let anchor = BlockTrouble { heat: 0, count: before as i16 };
            let n = if flag != 0 { anchor.count.wrapping_add(1) } else { 0 };
            assert_eq!((flag, n as u16), (a8, a76), "{name}");
            assert_eq!((0x33, part_before), (p8, p76), "{name}");
        }
    }

    #[test]
    fn trouble_near_golden() {
        for &(name, (x, y), hot, v, want) in NEAR {
            let got = trouble_near(|bx, by| if Some((bx, by)) == hot { v as i16 } else { 0 }, x, y);
            assert_eq!(got, want != 0, "{name}");
        }
    }
}
