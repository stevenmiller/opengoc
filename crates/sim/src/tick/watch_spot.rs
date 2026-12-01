// SPDX-License-Identifier: GPL-3.0-or-later
//! The random watch spot `0x60B950(order area)` (called by `Gangster_watch_spot` 0x4E2130 when the target is far
//! or missing): from the current spot, ring by ring ([`crate::territory::ring_walk`], the map's width and height
//! in tiles), the first club tile (kind 3, business type 0x5B / 0x39) whose bit is not yet set in the order's area
//! grid (`+0x28`) becomes the spot and its bit is set. When there is none and the grid has any bit set, the grid is
//! cleared and the walk repeats once more (the count is read before each walk, so an empty grid ends the loop).
//! The callback 0x60BA00 re-allocates the grid as an empty 200 x 160 grid when its width differs.

use crate::behaviour::Pos;
use formats::save::objects::BitGrid;

/// `BitGrid_count` 0x4125C0: the set bits (over the stored bytes).
fn count(g: &BitGrid) -> u32 {
    g.data.iter().map(|b| b.count_ones()).sum()
}

fn get(g: &BitGrid, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= g.w as i32 || y >= g.h as i32 {
        return false;
    }
    let i = (y * g.w as i32 + x) as usize;
    g.data.get(i >> 3).is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
}

fn set(g: &mut BitGrid, x: i32, y: i32) {
    if x < 0 || y < 0 || x >= g.w as i32 || y >= g.h as i32 {
        return;
    }
    let i = (y * g.w as i32 + x) as usize;
    if let Some(b) = g.data.get_mut(i >> 3) {
        *b |= 0x80 >> (i & 7);
    }
}

/// `0x60B950`: updates `pos` (x, y only; the sub-tile position stays) and `area`. `map_w`, `map_h`: the map in tiles
/// (blocks × 5), `is_club(x, y)`: a kind-3 tile of business type 0x5B or 0x39.
pub fn far_spot(map_w: i32, map_h: i32, is_club: impl Fn(i32, i32) -> bool, area: &mut BitGrid, pos: &mut Pos) {
    loop {
        let n = count(area);
        let mut found = false;
        let (cx, cy) = (i32::from(pos.x), i32::from(pos.y));
        crate::territory::ring_walk(cx, cy, map_w, map_h, |x, y| {
            if area.w != crate::map_size::MapSize::FIXED.tiles_w() {
                *area = crate::map_size::MapSize::FIXED.tile_grid();
            }
            if get(area, x, y) || !is_club(x, y) {
                return true;
            }
            set(area, x, y);
            pos.x = x as i16;
            pos.y = y as i16;
            found = true;
            false
        });
        if found || n < 1 {
            return;
        }
        let bytes = (area.w as usize * area.h as usize) >> 3;
        for b in area.data.iter_mut().take(bytes) {
            *b = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> BitGrid {
        BitGrid { w: 200, h: 160, data: vec![0; 4000].into() }
    }

    #[test]
    fn nearest_unvisited_club_then_wraps() {
        let clubs = [(10, 10), (12, 10)];
        let is_club = |x: i32, y: i32| clubs.contains(&(x, y));
        let mut g = grid();
        let mut p = Pos { x: 11, y: 10, sx: 5, sy: 6 };
        // ring 1 order: below, above, right (12,10), left (10,10)
        far_spot(200, 160, is_club, &mut g, &mut p);
        assert_eq!((p.x, p.y, p.sx, p.sy), (12, 10, 5, 6));
        far_spot(200, 160, is_club, &mut g, &mut p);
        assert_eq!((p.x, p.y), (10, 10));
        // both visited: the grid is cleared and the walk repeats from (10, 10): the tile itself
        far_spot(200, 160, is_club, &mut g, &mut p);
        assert_eq!((p.x, p.y), (10, 10));
        assert_eq!(count(&g), 1);
    }

    #[test]
    fn no_club_leaves_the_spot() {
        let mut g = grid();
        let mut p = Pos { x: 5, y: 5, sx: 0, sy: 0 };
        far_spot(200, 160, |_, _| false, &mut g, &mut p);
        assert_eq!((p.x, p.y), (5, 5));
        set(&mut g, 1, 1);
        far_spot(200, 160, |_, _| false, &mut g, &mut p);
        assert_eq!((p.x, p.y), (5, 5));
        assert_eq!(count(&g), 0);
    }
}
