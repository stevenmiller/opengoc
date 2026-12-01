// SPDX-License-Identifier: GPL-3.0-or-later
//! Where patrols go: the patrol order's next point (`Patrol_pick_point` 0x748830), the place a new patrol starts
//! (`Patrol_start_pos` 0x74A770 with `Pos_near_business` 0x609550) and the detective's choice between walking and
//! driving (`Detective_go` 0x744A70). docs/systems/patrols.md.

use crate::behaviour::Pos;
use crate::map::Map;
use crate::path::{on_network, pavement_sub, street_door};
use crate::rng::{GameRng, Rem15};
use crate::territory::bit;
use formats::save::objects::BitGrid;

/// Tile kind 3: a legal business (map.md; the map module has no constant for it).
const LEGAL_BUSINESS: u8 = 3;

/// `Patrol_pick_point` 0x748830 (`this` = the patrol detective; the grid is his order's bit grid `+0x28`, one
/// bit per block). Draws a block `x = rand() % blocks_w`, `y = rand() % blocks_h` (the **map** size, game
/// `+0x2C8` / `+0x2CC`, not the grid's) until its bit is set; then tries tiles `5·block + (rand() % 5, rand() % 5)`
/// until one is a street of the people network ([`on_network`], 0x609060) and moves the sub-tile position into a
/// pavement quarter ([`pavement_sub`], 0x607E80; it starts at (0x30, 0x30)). 2 draws per block try, 2 per tile
/// try, 0 or 2 for the sub-tile position.
///
/// The original loops for ever when no set block exists or a chosen block has no network tile; here `None` after
/// `max_tries` tries of either loop.
pub fn pick_point(map: &Map, rng: &mut GameRng, grid: &BitGrid, max_tries: u32) -> Option<Pos> {
    let mut tries = 0;
    // run 64 b: `rand()` is 0..=32767, so with positive map sizes the unsigned remainder is the same number (and
    // cheaper than the signed one); this loop draws until it hits a set block of a sparse grid
    let (bw, bh) = (map.blocks_w, map.blocks_h);
    let unsigned = bw > 0 && bh > 0;
    // run 82 u: the block tries in batches (the same draws, tries and stop; test `block_batches_as_the_loop`)
    if unsigned && bw < 32768 && bh < 32768 {
        return match block_tries_fast(rng, grid, bw as u32, bh as u32, max_tries.max(1)) {
            Some((bx, by, t)) => tile_tries(map, rng, bx, by, t, max_tries),
            None => None,
        };
    }
    loop {
        let (bx, by) = if unsigned {
            let a = rng.next() as u32 % bw as u32;
            (a as i32, (rng.next() as u32 % bh as u32) as i32)
        } else {
            let a = rng.next() % bw;
            (a, rng.next() % bh)
        };
        tries += 1;
        if bit(grid, bx, by) {
            let (x0, y0) = ((bx * 5) as i16, (by * 5) as i16);
            loop {
                let dx = (rng.next() % 5) as i16;
                let dy = (rng.next() % 5) as i16;
                if on_network(map, x0 + dx, y0 + dy) {
                    let mut p = Pos { x: x0 + dx, y: y0 + dy, sx: 0x30, sy: 0x30 };
                    pavement_sub(map, rng, &mut p);
                    return Some(p);
                }
                tries += 1;
                if tries >= max_tries {
                    return None;
                }
            }
        }
        if tries >= max_tries {
            return None;
        }
    }
}

/// [`pick_point`]'s block loop: the first try (2 draws: `x % w`, `y % h`) whose block is set in `grid`, as (x, y,
/// tries so far), within `max_tries` tries; `rng` left after its draws (after every try's draws when none is found).
/// Four tries at a time from one seed (`GameRng::jump`): the chain of draws is one multiply per four tries.
fn block_tries(rng: &mut GameRng, grid: &BitGrid, mw: Rem15, mh: Rem15, max_tries: u32) -> Option<(i32, i32, u32)> {
    const J: [(u32, u32); 8] = [GameRng::jump(1), GameRng::jump(2), GameRng::jump(3), GameRng::jump(4), GameRng::jump(5), GameRng::jump(6), GameRng::jump(7), GameRng::jump(8)];
    let mut tries = 0u32;
    let at = |s: u32, j: usize| J[j].0.wrapping_mul(s).wrapping_add(J[j].1);
    let block = |sa: u32, sb: u32| (mw.rem(GameRng::value_of(sa)) as i32, mh.rem(GameRng::value_of(sb)) as i32);
    while tries + 4 <= max_tries {
        let s = rng.seed;
        for t in 0..4 {
            let (sa, sb) = (at(s, 2 * t), at(s, 2 * t + 1));
            let (bx, by) = block(sa, sb);
            if bit(grid, bx, by) {
                rng.seed = sb;
                return Some((bx, by, tries + t as u32 + 1));
            }
        }
        rng.seed = at(s, 7);
        tries += 4;
    }
    while tries < max_tries {
        let a = rng.next() as u32;
        let b = rng.next() as u32;
        tries += 1;
        let (bx, by) = (mw.rem(a) as i32, mh.rem(b) as i32);
        if bit(grid, bx, by) {
            return Some((bx, by, tries));
        }
    }
    None
}

/// Run 82 an: the tries [`block_tries`] makes before [`block_tries_fast`] looks at the grid's columns.
const PLAIN_TRIES: u32 = 16;

/// Run 82 an: [`block_tries`] with the same draws, tries, stop and generator state, faster on a sparse grid (a
/// patrol's few blocks of a Huge map: thousands of tries per `Patrol_pick_point`). After [`PLAIN_TRIES`] plain tries:
/// the columns of the map that have a set block ([`column_mask`]); a try whose first value `v` gives a column
/// `v % w` without one fails without its second value being looked at (`v % w` from a table per map width,
/// `MOD_TABLE`). A grid with no set block a try can reach ends at once: every try fails, and the generator moves
/// on by the 2 draws of each try in one jump ([`GameRng::jump_by`]; an F.B.I. leader's empty patrol grid, 100 000
/// tries per call). Maps wider than 256 blocks take [`block_tries`]. `GX_PICK_VERIFY=1` checks every answer against
/// [`block_tries`].
fn block_tries_fast(rng: &mut GameRng, grid: &BitGrid, bw: u32, bh: u32, max_tries: u32) -> Option<(i32, i32, u32)> {
    let (mw, mh) = (Rem15::new(bw), Rem15::new(bh));
    let check = pick_verify().then(|| {
        let mut r = *rng;
        (block_tries(&mut r, grid, mw, mh, max_tries), r.seed)
    });
    let got = match block_tries(rng, grid, mw, mh, max_tries.min(PLAIN_TRIES)) {
        Some(hit) => Some(hit),
        None if max_tries > PLAIN_TRIES && bw <= 256 => {
            let rest = max_tries - PLAIN_TRIES;
            let cols = column_mask(grid, bw.min(grid.w), bh.min(grid.h));
            if cols == [0; 4] {
                let (a, c) = GameRng::jump_by(2 * u64::from(rest));
                rng.seed = a.wrapping_mul(rng.seed).wrapping_add(c);
                None
            } else {
                MOD_TABLE
                    .with(|t| {
                        let mut t = t.borrow_mut();
                        if t.0 != bw {
                            *t = (bw, (0..32768u32).map(|v| (v % bw) as u8).collect());
                        }
                        block_tries_cols(rng, grid, &cols, &t.1, mh, rest)
                    })
                    .map(|(x, y, n)| (x, y, n + PLAIN_TRIES))
            }
        }
        None if max_tries > PLAIN_TRIES => block_tries(rng, grid, mw, mh, max_tries - PLAIN_TRIES).map(|(x, y, n)| (x, y, n + PLAIN_TRIES)),
        None => None,
    };
    if let Some(want) = check {
        assert_eq!((got, rng.seed), want, "GX_PICK_VERIFY: grid {}x{}, map {bw}x{bh}, max {max_tries}", grid.w, grid.h);
    }
    got
}

fn pick_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_PICK_VERIFY").is_ok_and(|v| v == "1"))
}

thread_local! {
    /// Run 82 an: `v % w` for every draw value `v` (0..32768) of map width `w` (the last width asked for).
    static MOD_TABLE: std::cell::RefCell<(u32, Vec<u8>)> = const { std::cell::RefCell::new((0, Vec::new())) };
}

/// Run 82 an: bit `x` (0..256) set when `grid` has a set bit in column `x < cols` and a row `< rows` (as [`bit`]
/// reads it: bit `i = y·w + x`, byte `i >> 3`, mask `0x80 >> (i & 7)`; bytes past the data are clear). Walks the
/// bytes of rows `0..rows` and looks only at the set bits.
fn column_mask(grid: &BitGrid, cols: u32, rows: u32) -> [u64; 4] {
    let mut m = [0u64; 4];
    let w = grid.w as usize;
    let end_bit = rows as usize * w;
    let d: &[u8] = &grid.data;
    for (bi, &b) in d.iter().enumerate().take(end_bit.div_ceil(8)) {
        let mut bits = b;
        while bits != 0 {
            let k = bits.leading_zeros() as usize;
            bits &= !(0x80u8 >> k);
            let i = bi * 8 + k;
            if i < end_bit {
                let x = i % w;
                if x < cols as usize {
                    m[x >> 6] |= 1 << (x & 63);
                }
            }
        }
    }
    m
}

/// [`block_tries`] with the column mask `cols` of `grid` and the `v % w` table `modw` ([`block_tries_fast`]).
fn block_tries_cols(rng: &mut GameRng, grid: &BitGrid, cols: &[u64; 4], modw: &[u8], mh: Rem15, max_tries: u32) -> Option<(i32, i32, u32)> {
    // the first draw of try t + k from the seed before try t: jump(2k + 1); the next four tries: jump(8)
    const J: [(u32, u32); 5] = [GameRng::jump(1), GameRng::jump(3), GameRng::jump(5), GameRng::jump(7), GameRng::jump(8)];
    const ONE: (u32, u32) = GameRng::jump(1);
    let at = |s: u32, j: (u32, u32)| j.0.wrapping_mul(s).wrapping_add(j.1);
    let modw: &[u8; 32768] = modw.try_into().expect("32768 values");
    let col = |v: u32| u32::from(modw[(v & 0x7FFF) as usize]);
    let pass = |x: u32| cols[(x >> 6) as usize & 3] & (1 << (x & 63)) != 0;
    let mut tries = 0u32;
    let mut s = rng.seed;
    while tries + 4 <= max_tries {
        let xs = [
            col(GameRng::value_of(at(s, J[0]))),
            col(GameRng::value_of(at(s, J[1]))),
            col(GameRng::value_of(at(s, J[2]))),
            col(GameRng::value_of(at(s, J[3]))),
        ];
        if pass(xs[0]) | pass(xs[1]) | pass(xs[2]) | pass(xs[3]) {
            for (k, &x) in xs.iter().enumerate() {
                if pass(x) {
                    let sb = at(at(s, J[k]), ONE);
                    let (bx, by) = (x as i32, mh.rem(GameRng::value_of(sb)) as i32);
                    if bit(grid, bx, by) {
                        rng.seed = sb;
                        return Some((bx, by, tries + k as u32 + 1));
                    }
                }
            }
        }
        s = at(s, J[4]);
        tries += 4;
    }
    rng.seed = s;
    while tries < max_tries {
        let a = rng.next() as u32;
        let b = rng.next() as u32;
        tries += 1;
        let (bx, by) = (col(a) as i32, mh.rem(b) as i32);
        if bit(grid, bx, by) {
            return Some((bx, by, tries));
        }
    }
    None
}

/// [`pick_point`]'s tile loop in block (bx, by) after `tries` tries.
fn tile_tries(map: &Map, rng: &mut GameRng, bx: i32, by: i32, mut tries: u32, max_tries: u32) -> Option<Pos> {
    let (x0, y0) = ((bx * 5) as i16, (by * 5) as i16);
    loop {
        let dx = (rng.next() % 5) as i16;
        let dy = (rng.next() % 5) as i16;
        if on_network(map, x0 + dx, y0 + dy) {
            let mut p = Pos { x: x0 + dx, y: y0 + dy, sx: 0x30, sy: 0x30 };
            pavement_sub(map, rng, &mut p);
            return Some(p);
        }
        tries += 1;
        if tries >= max_tries {
            return None;
        }
    }
}

/// `Patrol_start_pos` 0x74A770 (`this` = the new patrol detective, argument = the patrol grid): a random set block
/// of the grid (`rand() % grid w`, `rand() % grid h` until set — here the grid's own size), then
/// [`near_business`] around its centre tile `(5·x + 2, 5·y + 2)`; the detective is placed there (virtual `+4`).
/// `None` when no set block was found in `max_tries` or the search gave up.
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

/// The tile's virtual `+0x20` kind (what 0x609550 reads): a linked part of a multi-tile building (vtable 0x781260,
/// `Tile::anchor`) answers its anchor's kind, so a kind-3 part of a kind-9 building is not a legal business.
fn virtual_kind(map: &Map, x: i32, y: i32) -> Option<u8> {
    let t = map.tile(x, y)?;
    match t.anchor {
        Some((ax, ay)) if (i32::from(ax), i32::from(ay)) != (x, y) => map.tile(ax.into(), ay.into()).map(|a| a.kind),
        _ => Some(t.kind),
    }
}

/// `Pos_near_business` 0x609550(x, y) (`this` = the result): random tiles around (x, y) — per try a sign
/// (`rand() & 1`, 0 = negative) and an offset `rand() % r` for x, then the same for y (4 draws); the radius `r`
/// starts at 1 (offset 0) and grows by one after tries 0, 12, 24, … — until the tile is a **legal business**
/// (kind 3) with a street door ([`street_door`], 0x6071E0, which moves the position onto the street next to its
/// door). The result's sub-tile bytes are (0x30, 0x30) — the door search's sub-tile position is not kept.
/// The original never gives up; here `None` after `max_tries`.
pub fn near_business(map: &Map, rng: &mut GameRng, x: i16, y: i16, max_tries: u32) -> Option<Pos> {
    let mut r = 1;
    for n in 0..max_tries {
        let dx = if rng.next() & 1 == 0 { -((rng.next() % r) as i16) } else { (rng.next() % r) as i16 };
        let dy = if rng.next() & 1 == 0 { -((rng.next() % r) as i16) } else { (rng.next() % r) as i16 };
        let (tx, ty) = (x.wrapping_add(dx), y.wrapping_add(dy));
        if virtual_kind(map, tx.into(), ty.into()) == Some(LEGAL_BUSINESS) {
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

/// `Detective_go` 0x744A70: how a detective (or FBI leader) sets off to his order's target `to` (order `+0x14`).
/// Without a car he walks. With one he **drives** (virtual `+0xE8`) when the target is more than 0x708 sub-units
/// (18¾ tiles) away from his car on either axis — unless the target is a building within 0x708 of himself on both
/// axes — or when the target is on the other side of the river (`Pos_sides_differ` 0x606670). Walking: the order
/// is planned as a plain path (type 0 for the call to `Order_plan` 0x568870), then his squad follows (virtual
/// `+0xC8`) and the head goal starts (virtual `+0x80`).
pub fn drives(map: &Map, me: Pos, car: Option<Pos>, to: Pos) -> bool {
    let Some(car) = car else { return false };
    let far = |a: Pos| dx_sub(a, to).abs() > 0x708 || dy_sub(a, to).abs() > 0x708;
    let building = map.tile(to.x.into(), to.y.into()).is_some_and(|t| (1..=11).contains(&t.kind));
    if !(building && !far(me)) && far(car) {
        return true;
    }
    let (a, b) = (map.side(me.x, me.y), map.side(to.x, to.y));
    a != 0 && b != 0 && a != b
}

/// `Pos_dx_sub` 0x60AC90: `(to.x − from.x)·96 + to.sx − from.sx`.
pub fn dx_sub(from: Pos, to: Pos) -> i32 {
    (i32::from(to.x) - i32::from(from.x)) * 96 + i32::from(to.sx) - i32::from(from.sx)
}

/// `Pos_dy_sub` 0x60ACC0.
pub fn dy_sub(from: Pos, to: Pos) -> i32 {
    (i32::from(to.y) - i32::from(from.y)) * 96 + i32::from(to.sy) - i32::from(from.sy)
}

/// `Pos_distance` 0x60ACF0: `(int) sqrt(dx² + dy²)` in sub-units (x87 `fsqrt`, `__ftol` truncates; the p-code
/// emulator rounds instead — patrolcase.py keeps its cases away from .5).
pub fn distance(from: Pos, to: Pos) -> i32 {
    let (dx, dy) = (dx_sub(from, to), dy_sub(from, to));
    f64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))).sqrt() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block loop as `pick_point` wrote it before run 82 u.
    fn block_ref(rng: &mut GameRng, grid: &BitGrid, bw: i32, bh: i32, max_tries: u32) -> Option<(i32, i32, u32)> {
        let mut tries = 0;
        loop {
            let a = rng.next() as u32 % bw as u32;
            let (bx, by) = (a as i32, (rng.next() as u32 % bh as u32) as i32);
            tries += 1;
            if bit(grid, bx, by) {
                return Some((bx, by, tries));
            }
            if tries >= max_tries {
                return None;
            }
        }
    }

    /// Run 82 an: `column_mask` marks the columns that have a set `bit` in the columns and rows asked for.
    #[test]
    fn column_mask_is_the_bits() {
        let mut g = GameRng::new(11);
        for _ in 0..3000 {
            let (gw, gh) = (1 + g.next() as u32 % 300, 1 + g.next() as u32 % 40);
            let mut data = vec![0u8; ((gw * gh) as usize).div_ceil(8) - (g.next() % 2) as usize * usize::from(gw * gh > 8)];
            for _ in 0..g.next() % 4 {
                let i = (g.next() as u32 * 7 % (gw * gh)) as usize;
                if let Some(b) = data.get_mut(i >> 3) {
                    *b |= 0x80 >> (i & 7);
                }
            }
            let grid = BitGrid { w: gw, h: gh, data: data.into() };
            let (cols, rows) = ((g.next() as u32 % (gw + 1)).min(256), g.next() as u32 % (gh + 1));
            let m = column_mask(&grid, cols, rows);
            for x in 0..256u32 {
                let want = x < cols && (0..rows as i32).any(|y| bit(&grid, x as i32, y));
                assert_eq!(m[(x >> 6) as usize] & (1 << (x & 63)) != 0, want, "grid {gw}x{gh}, {cols} x {rows}, column {x}");
            }
        }
    }

    #[test]
    fn block_batches_as_the_loop() {
        let mut g = GameRng::new(7);
        for case in 0..4000u32 {
            let (bw, bh) = (1 + g.next() % [200, 300][case as usize % 2], 1 + g.next() % 200);
            let (gw, gh) = (1 + g.next() as u32 % 220, 1 + g.next() as u32 % 220);
            let mut data = vec![0u8; ((gw * gh) as usize).div_ceil(8)];
            let sets = g.next() % 6;
            for _ in 0..sets {
                let i = (g.next() as u32 * 32768 + g.next() as u32) % (gw * gh);
                data[(i >> 3) as usize] |= 0x80 >> (i & 7);
            }
            let grid = BitGrid { w: gw, h: gh, data: data.into() };
            let max = [1u32, 2, 3, 4, 5, 7, 9, 100, 1000, 17, 18, 19, 20, 21, 5000][case as usize % 15];
            let seed = g.next() as u32 * 65536 + g.next() as u32;
            let (mut a, mut b) = (GameRng::new(seed), GameRng::new(seed));
            let want = block_ref(&mut a, &grid, bw, bh, max);
            let got = block_tries(&mut b, &grid, Rem15::new(bw as u32), Rem15::new(bh as u32), max);
            assert_eq!((got, b.seed), (want, a.seed), "case {case}: map {bw}x{bh}, grid {gw}x{gh}, max {max}");
            // run 82 an: the search that skips the tries of a grid no try can hit
            {
                let mut c = GameRng::new(seed);
                let fast = block_tries_fast(&mut c, &grid, bw as u32, bh as u32, max);
                assert_eq!((fast, c.seed), (want, a.seed), "fast, case {case}: map {bw}x{bh}, grid {gw}x{gh}, max {max}");
            }
        }
    }
}
