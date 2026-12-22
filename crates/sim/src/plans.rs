// SPDX-License-Identifier: GPL-3.0-or-later
//! Lieutenants' orders ("plans", the organiser's job cards; docs/systems/orders.md "Giving orders").
//!
//! The player gives a lieutenant an order with a job card: the card builds an order head (`0x5B8B..`, page
//! `+0x3AD4`), `Lieutenant_add_plan` 0x48F860 appends a 0x74-byte plan object to the lieutenant's list `+0x200`
//! and `Lieutenant_check_plans` 0x4917D0 tests whether all his plans still fit into the week; a plan that does not
//! fit is removed again (`0x48FAE0`) and the lieutenant says why (0x5BBEE0). This module is the game-state part:
//!
//! - [`order_time`] 0x5679E0 (ticks an order takes from a start position), [`end_pos`] 0x5674D0 (where it ends),
//! - [`rand_sort`] 0x4A1FB0 / 0x4A3BF0 (the list quicksort with random pivots the check uses four times),
//! - [`route_start`] 0x499820 (the start position: the HQ or the office with the shortest round),
//! - [`expand`] 0x493D40 / 0x494270 (block orders split into one plan per man's share of the area),
//! - [`schedule`] 0x493230 (packing the plans into the hourly table of the squad),
//! - [`check`] 0x4917D0 itself, on plain data ([`Lt`], [`Plan`]),
//!
//! and in [`world`] the World side (adding / removing plans of a lieutenant, the bomb stock, re-checking).
//!
//! Random numbers: the sorts draw pivots, and every end position of an area order or of an order without a place
//! goes through `Pos_spiral_to_street` 0x608B00 (0 or 2 draws).

use crate::behaviour::Pos;
use crate::map::Map;
use crate::rng::GameRng;
use formats::save::objects::BitGrid;

pub mod world;

/// Order flag bits (`+0x0C`), as the job card sets them (0x5B8B.. from the page bytes `+0x2DB5..+0x2DB8`).
pub mod flag {
    /// "Priority" (page `+0x2DB5`): scheduled first.
    pub const PRIORITY: u16 = 1 << 1;
    /// Private approach (page `+0x2DB6`, record `+0x28`, help 314): go inside for Smash up, Torch or Bomb
    /// (`Org_jobcard_open` 0x5B1D70, classes 0x12 / 0x14 / 0x15; run 50 c3 decompile).
    pub const PRIVATE: u16 = 1 << 2;
    /// Walking pace of goto-like travel: 24 instead of 48 ticks per tile (cleared by every job card).
    pub const PACE: u16 = 1 << 4;
    /// Report the result in the weekly report (set by 0x48F860).
    pub const REPORT: u16 = 1 << 5;
    /// "Wait" (page `+0x2DB8`): the hoods wait for the player's go-ahead.
    pub const WAIT: u16 = 1 << 8;
    /// Weekly repeat (page `+0x2DB7`, record `+0x44`, help 320): enabled only on Collect protection / Guard
    /// business / Patrol cards (0x5B1D70 classes 4, 8, 9; run 50 c3 decompile). A plan with this bit stays in `+0x200`
    /// at the week start (0x48FF60).
    pub const REPEAT: u16 = 1 << 9;
}

/// Week length in order-time units (game `+0x86E8`).
pub const WEEK: i32 = 12000;
/// Schedule hours per week (global 0x7C4750).
pub const HOURS: usize = 24;
/// Order-time units per schedule hour (global 0x7C4754).
pub const HOUR_UNIT: i32 = 500;
/// Block grid of the area orders (40 × 32 blocks) and tile grid (200 × 160 tiles).
pub const BLOCKS: (u32, u32) = crate::map_size::MapSize::FIXED.blocks();
pub const TILES: (u32, u32) = crate::map_size::MapSize::FIXED.tiles();

// ---------------------------------------------------------------------------------------------------------------
// Bit grids (game class 0x411C90: data, w, h, bytes; bit (x, y) = data[(y·w + x) >> 3] & 0x80 >> (i & 7))

pub fn grid(w: u32, h: u32) -> BitGrid {
    BitGrid { w, h, data: vec![0; (w * h / 8) as usize].into() }
}

/// `BitGrid_alloc` 0x4124E0 on a new (empty) grid: `w × h` bits, all clear, in `((w·h − 1) >> 3) + 1` bytes; with
/// `w` or `h` ≤ 0 the grid stays empty (0, 0, no data). (Re-allocating an existing grid of the same size only clears
/// it; not needed here.)
pub fn galloc(w: i32, h: i32) -> BitGrid {
    if w < 1 || h < 1 {
        return BitGrid { w: 0, h: 0, data: vec![].into() };
    }
    BitGrid { w: w as u32, h: h as u32, data: vec![0; (((w * h - 1) >> 3) + 1) as usize].into() }
}

/// `BitGrid_get` 0x411D30 (outside = clear).
pub fn gbit(g: &BitGrid, x: i32, y: i32) -> bool {
    crate::territory::bit(g, x, y)
}

/// `BitGrid_set` 0x411E80 (bounds-checked).
pub fn gset(g: &mut BitGrid, x: i32, y: i32) {
    if x >= 0 && y >= 0 && x < g.w as i32 && y < g.h as i32 {
        let i = (y * g.w as i32 + x) as usize;
        if let Some(b) = g.data.get_mut(i >> 3) {
            *b |= 0x80 >> (i & 7);
        }
    }
}

/// `BitGrid_clear_bit` 0x411EC0 (bounds-checked).
pub fn gclear(g: &mut BitGrid, x: i32, y: i32) {
    if x >= 0 && y >= 0 && x < g.w as i32 && y < g.h as i32 {
        let i = (y * g.w as i32 + x) as usize;
        if let Some(b) = g.data.get_mut(i >> 3) {
            *b &= !(0x80 >> (i & 7));
        }
    }
}

/// `BitGrid_count` 0x4125C0: set bits of all data bytes.
pub fn gcount(g: &BitGrid) -> i32 {
    g.data.iter().map(|b| b.count_ones() as i32).sum()
}

/// 0x411FF0: the mean cell of the set bits (x = Σx / n, y = Σy / n, unsigned division), `None` when empty.
pub fn gcentre(g: &BitGrid) -> Option<(i32, i32)> {
    let (mut sx, mut sy, mut n) = (0u32, 0u32, 0u32);
    // run 82 f: an empty byte adds nothing (the same sums; a Huge tile grid is 16 000 bytes, mostly empty); run 82 s:
    // the set bits found eight bytes at a time (`territory::set_bits`)
    for i in crate::territory::set_bits(&g.data) {
        let i = i as u32;
        sy += i / g.w;
        sx += i % g.w;
        n += 1;
    }
    (n > 0).then(|| ((sx / n) as i32, (sy / n) as i32))
}

/// `BitGrid_scale_from` 0x412BE0 (`this` = `dst`): `dst` cleared, then per axis — shrinking: every `src` cell
/// sets `dst` cell `x · dst.w / src.w`; growing: every `dst` cell takes `src` cell `x · src.w / dst.w` (a 40 × 32
/// block grid into 200 × 160 tiles sets all 25 tiles of each block). Quirk: when the height shrinks the original's
/// row loop runs to `src.w` instead of `src.h`, so the rows of a source taller than wide past `src.w` are never
/// read (no effect on the game's 200 × 160 / 40 × 32 grids).
pub fn gscale(dst: &mut BitGrid, src: &BitGrid) {
    dst.data.iter_mut().for_each(|b| *b = 0);
    let (dw, dh, sw, sh) = (dst.w as i32, dst.h as i32, src.w as i32, src.h as i32);
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return;
    }
    let xs: Vec<(i32, i32)> =
        if dw < sw { (0..sw).map(|x| (x, x * dw / sw)).collect() } else { (0..dw).map(|x| (x * sw / dw, x)).collect() };
    let ys: Vec<(i32, i32)> = if dh < sh {
        (0..sw.min(sh)).map(|y| (y, y * dh / sh)).collect()
    } else {
        (0..dh).map(|y| (y * sh / dh, y)).collect()
    };
    // Run 82 f: the same cells, from the set cells of `src` instead of every (x, y) pair of the two lists: the
    // destination cells of each source column / row (the pairs above grouped by source; both lists are sorted by
    // source), then every set source cell sets all its pairs. A Huge city's 400 × 320 tile grid has 128 000 pairs.
    let group = |pairs: &[(i32, i32)], n: i32| -> Vec<(usize, usize)> {
        let mut out = vec![(0usize, 0usize); n.max(0) as usize];
        let mut k = 0;
        while k < pairs.len() {
            let s = pairs[k].0;
            let mut e = k;
            while e < pairs.len() && pairs[e].0 == s {
                e += 1;
            }
            if let Some(o) = out.get_mut(s as usize) {
                *o = (k, e);
            }
            k = e;
        }
        out
    };
    let (gx, gy) = (group(&xs, sw), group(&ys, sh));
    // run 82 aj: `gset` on the data borrowed once (each `gset` went through the shared bytes' `make_mut`)
    let (bw, bh) = (dst.w as i32, dst.h as i32);
    let data: &mut Vec<u8> = &mut dst.data;
    let mut set = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < bw && y < bh {
            let i = (y * bw + x) as usize;
            if let Some(b) = data.get_mut(i >> 3) {
                *b |= 0x80 >> (i & 7);
            }
        }
    };
    // run 82 s: the set cells found eight bytes at a time (`territory::set_bits`)
    for i in crate::territory::set_bits(&src.data) {
        let i = i as i64;
        let (sx, sy) = ((i % i64::from(sw)) as i32, (i / i64::from(sw)) as i32);
        if sy >= sh {
            continue;
        }
        let ((x0, x1), (y0, y1)) = (gx[sx as usize], gy[sy as usize]);
        for &(_, dx) in &xs[x0..x1] {
            for &(_, dy) in &ys[y0..y1] {
                set(dx, dy);
            }
        }
    }
}

/// `BitGrid_and` 0x412320: `g &= m` (only when both have the same size and data).
pub fn gand(g: &mut BitGrid, m: &BitGrid) {
    if g.w == m.w && g.h == m.h && !g.data.is_empty() {
        for (a, b) in g.data.iter_mut().zip(&m.data) {
            *a &= *b;
        }
    }
}

/// `BitGrid_bounds` 0x4131B0: (left, top, right, bottom) of the set cells. Quirk of the original: the right
/// (bottom) edge is searched only from column (row) `w − 1` down to 1, so when only column (row) 0 has cells it
/// stays at `w − 1` (`h − 1`); an empty grid gives (0, 0, w − 1, h − 1).
pub fn gbounds(g: &BitGrid) -> (i32, i32, i32, i32) {
    let (w, h) = (g.w as i32, g.h as i32);
    let (mut l, mut t, mut r, mut b) = (0, 0, w - 1, h - 1);
    if let Some(x) = (0..w).find(|&x| (0..h).any(|y| gbit(g, x, y))) {
        l = x;
    }
    if let Some(x) = (1..w).rev().find(|&x| (0..h).any(|y| gbit(g, x, y))) {
        r = x;
    }
    if let Some(y) = (0..h).find(|&y| (0..w).any(|x| gbit(g, x, y))) {
        t = y;
    }
    if let Some(y) = (1..h).rev().find(|&y| (0..w).any(|x| gbit(g, x, y))) {
        b = y;
    }
    (l, t, r, b)
}

/// `BitGrid_keep_near` 0x413A50: keeps `n` cells (`n` < 1: clears the grid). Each removal takes the edge of the
/// bounding box ([`gbounds`], kept up to date per edge) farthest from (`cx`, `cy`) — top, bottom, left, right; the
/// first of equal distances — and clears the first set cell on it (left to right / top to bottom); that edge then
/// moves inwards past empty lines. An edge line without cells moves inwards and the edge is chosen again.
pub fn gkeep_near(g: &mut BitGrid, n: i32, cx: i32, cy: i32) {
    if n < 1 {
        g.data.iter_mut().for_each(|b| *b = 0);
        return;
    }
    let mut left = gcount(g) - n;
    let (mut l, mut t, mut r, mut b) = gbounds(g);
    let lim = (g.w + g.h) as i32 * 2;
    while left > 0 {
        let mut guard = 0;
        loop {
            let d = [(t - cy).abs(), (b - cy).abs(), (l - cx).abs(), (r - cx).abs()];
            let mut side = 0;
            let mut best = 0;
            for (k, &v) in d.iter().enumerate() {
                if best < v {
                    side = k;
                    best = v;
                }
            }
            let row = |g: &BitGrid, y: i32, l: i32, r: i32| (l..=r).find(|&x| gbit(g, x, y));
            let col = |g: &BitGrid, x: i32, t: i32, b: i32| (t..=b).find(|&y| gbit(g, x, y));
            let hit = match side {
                0 => row(g, t, l, r).map(|x| (x, t)),
                1 => row(g, b, l, r).map(|x| (x, b)),
                2 => col(g, l, t, b).map(|y| (l, y)),
                _ => col(g, r, t, b).map(|y| (r, y)),
            };
            guard += 1;
            match hit {
                Some((x, y)) => {
                    gclear(g, x, y);
                    let mut k = 0;
                    match side {
                        0 => {
                            while row(g, t, l, r).is_none() && k < lim {
                                t += 1;
                                k += 1;
                            }
                        }
                        1 => {
                            while row(g, b, l, r).is_none() && k < lim {
                                b -= 1;
                                k += 1;
                            }
                        }
                        2 => {
                            while col(g, l, t, b).is_none() && k < lim {
                                l += 1;
                                k += 1;
                            }
                        }
                        _ => {
                            while col(g, r, t, b).is_none() && k < lim {
                                r -= 1;
                                k += 1;
                            }
                        }
                    }
                    break;
                }
                None => {
                    match side {
                        0 => t += 1,
                        1 => b -= 1,
                        2 => l += 1,
                        _ => r -= 1,
                    }
                    if guard > lim {
                        // the original loops for ever here; unreachable (run 49 d7): `left > 0` means more than
                        // n ≥ 1 cells are set, all inside the edges, so an edge line with a cell is always found
                        return;
                    }
                }
            }
        }
        left -= 1;
    }
}

/// `Lieutenant_shrink_area` 0x492E80 (`this` = the lieutenant, the order head whose area `+0x28` is shrunk): for an
/// area order (7, 12, 15, 18, 19; any other type → −1) a binary search for the largest number of blocks around the
/// lieutenant's block (`at` = his `+0x250` / 5 when called) with which the plan check passes. `area` is the order's
/// area and is left at the last area tried; `check` puts it into the order and runs [`check`] (≥ 0 = passes).
/// - Tile areas (200 × 160): the blocks are its block grid ([`gscale`]); a candidate keeps `m` blocks
///   ([`gkeep_near`]) and becomes a tile area again: all tiles of the kept blocks ([`gscale`]) and'ed with the
///   original tiles.
/// - Block areas: the candidate is the area itself with `m` blocks kept.
///
/// Search: lo = 0, hi = cells, m = hi / 2; while m ∉ {hi, lo}: m = 0 → stop; try m (from the full set again after
/// a pass, from the last candidate after a failure); a failure sets hi = m, a pass lo = m; m = (lo + hi) / 2. Then
/// m = 0 → try 1 block of the full set; else from m down to 1 (each from the last candidate) until one passes.
/// Returns −10 when the last try passed, else −2.
///
/// `size`: the city's rule size ([`crate::world::World::rule_size`]: 40 × 32 except for a Fan large city); a grid
/// as wide as its tile rows is a tile area.
pub fn shrink_area(size: crate::map_size::MapSize, kind: u8, area: &mut BitGrid, at: Pos, check: &mut dyn FnMut(&BitGrid) -> i32) -> i32 {
    if !matches!(kind, 7 | 0xC | 0xF | 0x12 | 0x13) {
        return -1;
    }
    let (cx, cy) = (i32::from(at.x / 5), i32::from(at.y / 5));
    let tiles = area.w == size.tiles_w();
    let orig = area.clone();
    // the block set the search shrinks (`full`) and the working copy (`cur`)
    let full = if tiles {
        let mut b = size.block_grid();
        gscale(&mut b, area);
        b
    } else {
        area.clone()
    };
    let mut cur = full.clone();
    let candidate = |blocks: &BitGrid| -> BitGrid {
        if tiles {
            let mut a = grid(orig.w, orig.h);
            gscale(&mut a, blocks);
            gand(&mut a, &orig);
            a
        } else {
            blocks.clone()
        }
    };
    let (mut lo, mut hi) = (0, gcount(&full));
    let mut m = hi >> 1;
    let mut keep_cur = true;
    let mut r;
    if m != hi {
        while m != lo && m != 0 {
            if !keep_cur {
                cur = full.clone();
            }
            gkeep_near(&mut cur, m, cx, cy);
            *area = candidate(&cur);
            r = check(area);
            if r < 0 {
                keep_cur = true;
                hi = m;
            } else {
                keep_cur = false;
                lo = m;
            }
            m = (lo + hi) >> 1;
            if m == hi {
                break;
            }
        }
    }
    if m == 0 {
        let mut one = full.clone();
        gkeep_near(&mut one, 1, cx, cy);
        *area = candidate(&one);
        r = check(area);
    } else {
        r = -1;
        while m > 0 {
            if r >= 0 {
                return -10;
            }
            gkeep_near(&mut cur, m, cx, cy);
            m -= 1;
            *area = candidate(&cur);
            r = check(area);
        }
    }
    if r < 0 {
        -2
    } else {
        -10
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Plans

/// One plan (the 0x74-byte object of a lieutenant's list `+0x200`, vtable 0x77EA04): the order head (offsets of
/// the object) and the plan fields the check uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// `+0x68`: plan id (global counter 0x79BE28).
    pub id: i32,
    /// `+0x10`: order type (`crime.txt` record).
    pub kind: u8,
    /// `+0x11`: manpower.
    pub men: u8,
    /// `+0x0C`: flag word ([`flag`]).
    pub flags: u16,
    /// `+0x14`: the place.
    pub pos: Pos,
    /// `+0x1C`: the target object's position (`+4`, `+6`, `+8`), `None` without a target.
    pub target: Option<Pos>,
    /// `+0x20`: money (buy premises, donate, set up business, bribe).
    pub money: i32,
    /// `+0x28`: the area (block grid 40 × 32, or tile grid 200 × 160 for recruit / intimidate / extort).
    pub area: BitGrid,
    /// `+0x58`: the preferred person (his game id `+0x40`) and whether he is the lieutenant or in his squad
    /// (`Lieutenant_has_member` 0x48FD00).
    pub person: Option<(u32, bool)>,
    /// `+0x5C` hours needed, `+0x60`, `+0x64` distance from the schedule start (written by [`schedule`]).
    pub f5c: i32,
    pub f60: i32,
    pub f64: i32,
    /// `+0x6C`: index of the lieutenant's car given to the person group (`+0x220` list), `None` = 0.
    pub vehicle: Option<usize>,
    /// `+0x70`: delete the original when it is expanded (1 on the week copies of 0x48FF60, 0 on the copies of
    /// [`expand`] and from 0x48F860).
    pub f70: bool,
    /// Model only: the arena index of the plan an [`expand`] copy was made from (`None` for the lieutenant's own).
    pub src: Option<usize>,
    /// An [`expand`] copy's head `+6`: the second of its two order serials (0x493D40 writes it after `Order_copy`
    /// took the source's `+4` / `+6`); 0 for the lieutenant's own plans.
    pub serial6: i16,
}

impl Plan {
    pub fn new(kind: u8, pos: Pos) -> Plan {
        Plan {
            id: 0,
            kind,
            men: 0,
            flags: 0,
            pos,
            target: None,
            money: 0,
            area: BitGrid { w: 0, h: 0, data: vec![].into() },
            person: None,
            f5c: 0,
            f60: 0,
            f64: 0,
            vehicle: None,
            f70: false,
            src: None,
            serial6: 0,
        }
    }
}

/// What the check needs to know besides the plans.
pub struct Env<'a> {
    pub map: &'a Map,
    pub rng: &'a mut GameRng,
    /// `crime.txt` order times (record `+0x00`) by type.
    pub order_times: &'a [i32],
    /// 0x568080: buildings of a block (explore); by block index `bx + by · 40`.
    pub block_buildings: &'a dyn Fn(i32, i32) -> i32,
    /// Global 0x79BE28: the next plan id.
    pub next_plan_id: &'a mut i32,
    /// Global 0x79D59C: the next order serial (`+4`/`+6` of an order head).
    pub next_order_id: &'a mut i16,
}

impl Env<'_> {
    fn crime_time(&self, kind: u8) -> i32 {
        self.order_times.get(usize::from(kind)).copied().unwrap_or(0)
    }
}

/// Travel ticks between two tile positions (0x5679E0's straight parts): by car 16 per tile, else 48 per tile
/// (24 with [`flag::PACE`]); x and y apart (Manhattan).
pub fn travel(from: Pos, to: Pos, flags: u16, car: bool) -> i32 {
    let (dx, dy) = (i32::from(to.x) - i32::from(from.x), i32::from(to.y) - i32::from(from.y));
    let k = if car {
        16
    } else if flags & flag::PACE != 0 {
        24
    } else {
        48
    };
    (dy * k).abs() + (dx * k).abs()
}

/// The ring walk over the 40 × 32 block grid of 0x5679E0 with callback 0x567930: from block `cur` the nearest
/// set cell of `g` (ring order of 0x60AD60) is cleared and walked to; returns the time of the walk
/// (|Δx|·480/k + |Δy|·480/k, k = 2 on foot, 4 by car).
/// Run 82 f: the ring's area is the rule size's blocks `blocks` (40 × 32 unless a Fan large city).
/// Returns the time and whether a cell was found (and cleared).
fn walk_next_found(g: &mut BitGrid, cur: &mut (i32, i32), car: bool, blocks: (u32, u32)) -> (i32, bool) {
    let k = if car { 4 } else { 2 };
    let mut t = 0;
    let mut found = false;
    let (cx, cy) = *cur;
    // run 82 t: the walk's first set cell by `ring_first` (same cell, without visiting the empty ones one by one)
    if let Some((x, y)) = crate::territory::ring_first(g, cx, cy, blocks.0 as i32, blocks.1 as i32) {
        gclear(g, x, y);
        found = true;
        t += (x - cur.0).abs() * 0x1E0 / k;
        let oy = cur.1;
        *cur = (x, y);
        t += (y - oy).abs() * 0x1E0 / k;
    }
    (t, found)
}

/// Tiles of the 200 × 160 area set within block (bx, by).
fn tiles_in_block(area: &BitGrid, bx: i32, by: i32) -> i32 {
    let mut n = 0;
    for dx in 0..5 {
        for dy in 0..5 {
            if gbit(area, bx * 5 + dx, by * 5 + dy) {
                n += 1;
            }
        }
    }
    n
}

/// `Order_time` 0x5679E0 (`this` = the order head, `from`, `car` = lieutenant `+0x278`): the ticks the order needs
/// from `from`:
/// - goto (0): the whole week ([`WEEK`]) when the place is within reach, else −1;
/// - collect protection (7): per block of the area, nearest first (ring walk from the start block): the walk +
///   crime time + 400; explore (12): the walk + (crime time + 200) × buildings of the block + 200;
/// - recruit (15) / intimidate (19) without a target, extort (18): per block of the tile area: the walk +
///   (crime time + 240 / 240 / 260) × tiles set in the block + 200;
/// - recruit / intimidate with a target: crime time + travel to the target;
/// - bribe (17): the place becomes the target's position, then crime time + travel;
/// - donate, set up meeting, raid, bomb, smash up, torch, export (8, 10, 21, 25, 27, 28, 31): crime time + travel;
/// - everything else (and types > 31): the crime time.
pub fn order_time(p: &mut Plan, from: Pos, car: bool, env: &Env) -> i32 {
    let crime = env.crime_time(p.kind);
    let start = (i32::from(from.x / 5), i32::from(from.y / 5));
    // run 82 aj: the area walks of collect (7) and recruit / intimidate without a target / extort (15, 19, 18) read
    // only the area, the start block, the car, the crime time and the rule size (explore 12 also counts the map's
    // buildings): their answers are kept per area allocation ([`AreaTimes`]; the plan checks time the same areas
    // again and again)
    let keyed = match p.kind {
        7 => true,
        0xF | 0x13 => p.target.is_none(),
        0x12 => true,
        _ => false,
    };
    if !keyed {
        return order_time_walk(p, from, car, env, crime, start);
    }
    let key = AreaKey { w: p.area.w, h: p.area.h, kind: p.kind, start, car, crime, blocks: env.map.rule_size().blocks() };
    if let Some(v) = AREA_TIMES.with(|c| c.borrow().get(&p.area.data, &key)) {
        if area_times_verify() {
            assert_eq!(v, order_time_walk(&mut p.clone(), from, car, env, crime, start), "GX_AREA_VERIFY: kept order time differs");
        }
        return v;
    }
    let v = order_time_walk(p, from, car, env, crime, start);
    AREA_TIMES.with(|c| c.borrow_mut().put(&p.area.data, key, v));
    v
}

/// What an area walk of [`order_time`] reads besides the area's bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AreaKey {
    w: u32,
    h: u32,
    kind: u8,
    start: (i32, i32),
    car: bool,
    crime: i32,
    blocks: (u32, u32),
}

/// Run 82 aj: kept area walk times. Each entry holds a clone of the area's bytes, so that allocation is never written
/// again (a write through another clone copies first) nor freed: the same allocation is the same bits.
#[derive(Default)]
struct AreaTimes(Vec<(formats::save::objects::GridBytes, AreaKey, i32)>);

const AREA_TIMES_MAX: usize = 256;

impl AreaTimes {
    fn get(&self, area: &formats::save::objects::GridBytes, key: &AreaKey) -> Option<i32> {
        self.0.iter().rev().find(|(a, k, _)| formats::save::objects::GridBytes::same(a, area) && k == key).map(|e| e.2)
    }
    fn put(&mut self, area: &formats::save::objects::GridBytes, key: AreaKey, v: i32) {
        if self.0.len() >= AREA_TIMES_MAX {
            self.0.drain(..AREA_TIMES_MAX / 2);
        }
        self.0.push((area.clone(), key, v));
    }
}

thread_local! {
    static AREA_TIMES: std::cell::RefCell<AreaTimes> = std::cell::RefCell::new(AreaTimes::default());
}

/// `GX_AREA_VERIFY=1`: every kept area time used is checked against a new walk.
fn area_times_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_AREA_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

/// [`order_time`] computed.
fn order_time_walk(p: &mut Plan, from: Pos, car: bool, env: &Env, crime: i32, start: (i32, i32)) -> i32 {
    match p.kind {
        0 => {
            if WEEK < travel(from, p.pos, p.flags, car) {
                -1
            } else {
                WEEK
            }
        }
        7 | 0xC => {
            let mut g = p.area.clone();
            let mut cur = start;
            let mut t = 0;
            // run 82 f: the count kept instead of counted again per block (each found cell is one bit less; when
            // nothing is found the grid is counted again, as before)
            let mut n = gcount(&g);
            while n > 0 {
                let (dt, found) = walk_next_found(&mut g, &mut cur, car, env.map.rule_size().blocks());
                t += dt;
                n = if found { n - 1 } else { gcount(&g) };
                if p.kind == 7 {
                    t += crime + 400;
                } else {
                    t += (crime + 200) * (env.block_buildings)(cur.0, cur.1) + 200;
                }
            }
            t
        }
        0xF | 0x13 | 0x12 => {
            if p.kind != 0x12 {
                if let Some(tp) = p.target {
                    return crime + travel(from, tp, p.flags, car);
                }
            }
            let add = if p.kind == 0x12 { 0x104 } else { 0xF0 };
            let blocks = env.map.rule_size().blocks();
            let mut g = grid(blocks.0, blocks.1);
            gscale(&mut g, &p.area);
            let mut cur = start;
            let mut t = 0;
            let mut n = gcount(&g);
            while n > 0 {
                let (dt, found) = walk_next_found(&mut g, &mut cur, car, blocks);
                t += dt;
                n = if found { n - 1 } else { gcount(&g) };
                t += (crime + add) * tiles_in_block(&p.area, cur.0, cur.1) + 200;
            }
            t
        }
        0x11 => {
            if let Some(tp) = p.target {
                p.pos = tp;
            }
            crime + travel(from, p.pos, p.flags, car)
        }
        8 | 10 | 0x15 | 0x19 | 0x1B | 0x1C | 0x1F => crime + travel(from, p.pos, p.flags, car),
        _ => crime,
    }
}

/// `Order_end_pos` 0x5674D0: where the order ends — its place (types 0, 1, 2, 6, 8, 9, 13, 16, 17, 21, 25, 27, 28,
/// 31), the target's position (20, 24, 26; 15 / 19 with a target), else the street tile nearest to the mean cell
/// of the area (block grid for 7, 12, 14, 23: the block's middle tile; tile grid for 15, 19, 18) or, for every
/// other type, to (−1, −1) (`Pos_spiral_to_street` 0x608B00; sub-tile position 0x30, 0x30).
pub fn end_pos(p: &Plan, map: &Map, rng: &mut GameRng) -> Pos {
    end_pos_with(p, map, rng, gcentre)
}

/// Run 82 s: the mean cells of the plans' areas ([`gcentre`]) by plan index, for [`route_start`] and [`schedule`],
/// which ask for the end positions of the same plans again and again (O(n²) per round; the areas do not change
/// there) and so scanned the same 16 KB tile grids of a Huge city thousands of times per check.
#[derive(Default)]
struct Centres(Vec<Option<Option<(i32, i32)>>>);

impl Centres {
    /// [`end_pos`] of plan `pi` of `a` with its area's mean cell from here (made at the first ask).
    fn end_pos(&mut self, a: &Arena, pi: usize, map: &Map, rng: &mut GameRng) -> Pos {
        let p = &a.plans[pi];
        if self.0.len() <= pi {
            self.0.resize(pi + 1, None);
        }
        let slot = &mut self.0[pi];
        end_pos_with(p, map, rng, |g| *slot.get_or_insert_with(|| gcentre(g)))
    }
}

/// [`end_pos`] with the mean cell of the area given by `centre` (called at most once).
fn end_pos_with(p: &Plan, map: &Map, rng: &mut GameRng, centre: impl FnOnce(&BitGrid) -> Option<(i32, i32)>) -> Pos {
    let mut q = crate::path::NONE;
    match p.kind {
        0 | 1 | 2 | 6 | 8 | 9 | 0xD | 0x10 | 0x11 | 0x15 | 0x19 | 0x1B | 0x1C | 0x1F => return p.pos,
        0x14 | 0x18 | 0x1A => return p.target.unwrap_or(p.pos),
        7 | 0xC | 0xE | 0x17 => {
            if let Some((x, y)) = centre(&p.area) {
                q = Pos { x: x as i16, y: y as i16, sx: 0, sy: 0 };
            }
            q.x = q.x.wrapping_mul(5).wrapping_add(2);
            q.y = q.y.wrapping_mul(5).wrapping_add(2);
        }
        0xF | 0x13 | 0x12 => {
            if p.kind != 0x12 {
                if let Some(tp) = p.target {
                    return tp;
                }
            }
            if let Some((x, y)) = centre(&p.area) {
                q = Pos { x: x as i16, y: y as i16, sx: 0, sy: 0 };
            }
        }
        _ => {}
    }
    crate::path::spiral_to_street(map, rng, &mut q);
    q.sx = 0x30;
    q.sy = 0x30;
    q
}

/// `Pos_distance` 0x60ACF0 in sub-units.
pub fn distance(from: Pos, to: Pos) -> i32 {
    crate::patrol::point::distance(from, to)
}

// ---------------------------------------------------------------------------------------------------------------
// The list quicksort with random pivots (0x4A1FB0 / 0x4A3BF0)

/// `cmp(pivot, node)` as the comparators return it: > 0 puts the node before the pivot's group, < 0 after it.
/// Lists are kept head first; "prepend" is the original's way of building the partitions.
pub fn rand_sort<T: Copy>(list: &mut Vec<T>, rng: &mut GameRng, cmp: &mut dyn FnMut(T, T) -> i32) {
    let n = list.len();
    if n < 2 {
        return;
    }
    let r = (rng.next() % n as i32) as usize;
    let pivot = list[r];
    let (mut g, mut e, mut l) = (Vec::new(), Vec::new(), Vec::new());
    for &node in list.iter() {
        let c = cmp(pivot, node);
        if c < 0 {
            l.insert(0, node);
        } else if c > 0 {
            g.insert(0, node);
        } else {
            e.insert(0, node);
        }
    }
    if g.len() > 1 {
        let r2 = (rng.next() % g.len() as i32) as usize;
        let p2 = g.remove(r2);
        let (mut g2, mut e2, mut l2) = (Vec::new(), Vec::new(), Vec::new());
        for &node in &g {
            let c = cmp(p2, node);
            if c < 0 {
                l2.insert(0, node);
            } else if c > 0 {
                g2.insert(0, node);
            } else {
                e2.insert(0, node);
            }
        }
        if l2.len() > g2.len() {
            g2.insert(0, p2);
        } else {
            l2.insert(0, p2);
        }
        if g2.len() > 1 {
            sort_sub(&mut g2, rng, cmp);
        }
        if l2.len() > 1 {
            sort_sub(&mut l2, rng, cmp);
        }
        g = g2;
        g.extend(e2);
        g.extend(l2);
    }
    if l.len() > 1 {
        sort_sub(&mut l, rng, cmp);
    }
    list.clear();
    list.extend(g);
    list.extend(e);
    list.extend(l);
}

/// 0x4A3BF0: the recursive part (the pivot is taken out first and joins the smaller side).
fn sort_sub<T: Copy>(list: &mut Vec<T>, rng: &mut GameRng, cmp: &mut dyn FnMut(T, T) -> i32) {
    let n = list.len();
    let r = (rng.next() % n as i32) as usize;
    let pivot = list.remove(r);
    let (mut g, mut e, mut l) = (Vec::new(), Vec::new(), Vec::new());
    for &node in list.iter() {
        let c = cmp(pivot, node);
        if c < 0 {
            l.insert(0, node);
        } else if c > 0 {
            g.insert(0, node);
        } else {
            e.insert(0, node);
        }
    }
    if g.len() < l.len() {
        g.insert(0, pivot);
    } else {
        l.insert(0, pivot);
    }
    if g.len() > 1 {
        sort_sub(&mut g, rng, cmp);
    }
    if l.len() > 1 {
        sort_sub(&mut l, rng, cmp);
    }
    list.clear();
    list.extend(g);
    list.extend(e);
    list.extend(l);
}

/// Comparator 0x493D10: by plan id, larger first.
fn cmp_id(a: &Plan, b: &Plan) -> i32 {
    if a.id < b.id {
        1
    } else if a.id == b.id {
        0
    } else {
        -1
    }
}

/// Comparator 0x4939D0: by the preferred person's game id, larger first (0 when either has none).
fn cmp_person(a: &Plan, b: &Plan) -> i32 {
    match (a.person, b.person) {
        (Some((x, _)), Some((y, _))) => {
            let (x, y) = (x as i32, y as i32);
            if x < y {
                -1
            } else {
                i32::from(y < x)
            }
        }
        _ => 0,
    }
}

/// Comparator 0x493A30 (`k` = lieutenant `+0x24C`, the slots left from the current one): plans that fit into `k`
/// slots first, then more men first, then more hours (`+0x5C`) first, then the shorter distance (`+0x64`) first.
fn cmp_fit(k: i32, p: &Plan, q: &Plan) -> i32 {
    let (pm, qm) = (i32::from(p.men), i32::from(q.men));
    if pm <= k && k < qm {
        return -1;
    }
    if k < pm && qm <= k {
        return 1;
    }
    if qm < pm {
        return -1;
    }
    if pm < qm {
        return 1;
    }
    if q.f5c < p.f5c {
        return -1;
    }
    if q.f5c > p.f5c {
        return 1;
    }
    if p.f64 <= q.f64 {
        i32::from(q.f64 <= p.f64) - 1
    } else {
        1
    }
}

// ---------------------------------------------------------------------------------------------------------------
// the lieutenant's record

/// One element of the schedule `+0x248` (0x18 bytes): the plan (index into the check's arena) per hour, and the
/// position `+0xE` the slot's men start from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub hours: [Option<usize>; HOURS],
    pub pos: Pos,
}

/// The lieutenant as the check sees him.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lt {
    /// The gang's headquarters `+0x2D0`.
    pub hq: Pos,
    /// The gang's offices: tiles of list `+0x1FC` with business type `+0x54` = 10 (x, y).
    pub offices: Vec<(u16, u16)>,
    /// `+0x184..+0x198`: his weapon stock (the last = bombs).
    pub weapons: [i32; 6],
    /// `+0x1AC`: his squad (`+0x1A0` hoods).
    pub squad: i32,
    /// `+0x22C`: his cars (`+0x220`).
    pub cars: i32,
    /// The gang's cash `+0x514`.
    pub cash: i32,
    /// Money of the plans of types 6, 8, 9, 17 of the gang's other lieutenants (`+0xFC`).
    pub others_money: i32,
    /// `GangIsAi` 0x46C4B0 of his gang.
    pub ai: bool,
    // results
    /// `+0x19C`: bombs used by his plans.
    pub bombs_used: i32,
    /// `+0x27C`: money of his plans.
    pub money: i32,
    /// `+0x278`: the schedule may use a car.
    pub car_flag: bool,
    /// `+0x174`: the share of the week his plans take (`week × used hours / ((squad + 1) × 24)`).
    pub f174: i32,
    /// `+0x240` / `+0x248`: the schedule (empty after a successful check; a failed check leaves its table).
    pub slots: Vec<Slot>,
    /// `+0x250` (not saved): the position the times are measured from.
    pub at: Pos,
}

/// Plans of the check: the lieutenant's (first, in list order) and the temporary copies of [`expand`].
pub struct Arena {
    pub plans: Vec<Plan>,
    /// Number of the lieutenant's own plans (indices `0..own`).
    pub own: usize,
}

static FIX_GO1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Compare distinct destinations when estimating which office to start from.
pub fn set_fix_go1(on: bool) {
    FIX_GO1.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn next_route_index(left: &[usize], at: Pos, nearest: bool, mut end: impl FnMut(usize) -> Pos) -> usize {
    let mut best = 0;
    for candidate in 1..left.len() {
        // 0x499D30 reads the first plan twice. Both calls matter for area
        // orders, whose endpoint search can advance the random state.
        let current = end(left[best]);
        let other = end(left[if nearest { candidate } else { best }]);
        if nearest && other.x != -1 && (current.x == -1 || distance(at, other) < distance(at, current)) {
            best = candidate;
        }
    }
    best
}

#[test]
fn route_comparison_can_choose_a_nearer_plan_and_keeps_ties_in_order() {
    let pos = |x| Pos { x, y: 1, sx: 48, sy: 48 };
    let stops = [pos(9), pos(2), pos(2)];
    let mut visited = Vec::new();
    let first = next_route_index(&[0, 1, 2], pos(1), false, |i| {
        visited.push(i);
        stops[i]
    });
    assert_eq!(first, 0);
    assert_eq!(visited, [0, 0, 0, 0]);
    assert_eq!(next_route_index(&[0, 1, 2], pos(1), true, |i| stops[i]), 1);
    assert_eq!(next_route_index(&[0, 1, 2], pos(8), true, |i| stops[i]), 0);
}

/// `Lieutenant_route_start` 0x499820: the start of the round through `list` — the headquarters, or a gang
/// office when the round from it is strictly shorter. The round visits the plans in list order (the
/// nearest-first comparator 0x499D30 measures the same plan twice and never prefers another one), adding the
/// distance from the current position to each end position ([`end_pos`]: drawn twice per comparison, twice per
/// step). Leaves [`Lt::at`] at the start found.
pub fn route_start(lt: &mut Lt, list: &[usize], a: &Arena, env: &mut Env) -> Pos {
    // Without an alternative office the starting point is fixed. Preserve
    // the original endpoint draws in that case, even with GO1 selected.
    let nearest = FIX_GO1.load(std::sync::atomic::Ordering::Relaxed)
        && lt.offices.iter().any(|&(x, y)| (x as i16, y as i16) != (lt.hq.x, lt.hq.y));
    let mut centres = Centres::default();
    let mut round = |lt: &mut Lt, env: &mut Env| -> i32 {
        let mut total = 0;
        let mut left: Vec<usize> = list.to_vec();
        while !left.is_empty() {
            let index = next_route_index(&left, lt.at, nearest, |plan| centres.end_pos(a, plan, env.map, env.rng));
            let first = left.remove(index);
            let e = centres.end_pos(a, first, env.map, env.rng);
            if e.x != -1 {
                total += distance(lt.at, e);
            }
            lt.at = centres.end_pos(a, first, env.map, env.rng);
        }
        total
    };
    lt.at = lt.hq;
    let mut best = lt.at;
    let mut total = round(lt, env);
    for &(x, y) in &lt.offices.clone() {
        lt.at = Pos { x: (x as i16), y: (y as i16), sx: 0x30, sy: 0x30 };
        let t = round(lt, env);
        if total > t {
            total = t;
            best = Pos { x: (x as i16), y: (y as i16), sx: 0x30, sy: 0x30 };
        }
    }
    lt.at = best;
    best
}

/// `Lieutenant_expand_plans` 0x493D40: every area order — collect protection (7), explore (12), extort (18), and
/// recruit / intimidate (15 / 19) without a target — whose area is not empty and whose manpower is not 1 is taken
/// out of the list and replaced by copies, each with the part of the area one round can cover within the week
/// ([`split_area`] 0x494270); the manpower is shared out (`men / n`, the first `men % n` copies one more). The
/// copies of all orders are appended at the end, after the walk. Each copy takes two order serials (constructor
/// and `+6`, [`Plan::serial6`]) and a new plan id (the counters advance; the check's copies are deleted after it,
/// the week start's are kept).
pub fn expand(lt: &mut Lt, list: &mut Vec<usize>, a: &mut Arena, env: &mut Env) {
    let mut i = 0;
    let mut pending = Vec::new();
    while i < list.len() {
        let pi = list[i];
        let p = &a.plans[pi];
        let area_kind = matches!(p.kind, 7 | 0xC | 0x12) || (matches!(p.kind, 0xF | 0x13) && p.target.is_none());
        if area_kind && gcount(&p.area) > 0 && p.men != 1 {
            let mut src = p.area.clone();
            list.remove(i);
            let orig = a.plans[pi].clone();
            let mut copies = Vec::new();
            while gcount(&src) > 0 {
                let mut c = orig.clone();
                c.src = Some(pi);
                c.f70 = false;
                c.area.data.iter_mut().for_each(|b| *b = 0);
                c.men = 0;
                // the copy's constructor takes one serial (`OrderHead_ctor` 0x566900), `Order_copy` gives it the
                // source's `+4` / `+6`, then `+6` = the next serial (run 34 U2: emulator "plansx", Week 25.011)
                c.serial6 = env.next_order_id.wrapping_add(1);
                *env.next_order_id = env.next_order_id.wrapping_add(2);
                c.id = *env.next_plan_id;
                *env.next_plan_id += 1;
                a.plans.push(c);
                let ci = a.plans.len() - 1;
                split_area(lt, &mut src, ci, a, env);
                copies.push(ci);
            }
            let n = copies.len() as i32;
            let m = i32::from(orig.men);
            let mut rest = m % n;
            for &c in &copies {
                a.plans[c].men = (m / n) as u8;
                if rest > 0 {
                    rest -= 1;
                    a.plans[c].men += 1;
                }
            }
            pending.extend(copies);
        } else {
            i += 1;
        }
    }
    list.extend(pending);
}

/// 0x494270(`src`, copy): from the lieutenant's position the nearest cells of `src` (ring walk with callback
/// 0x494390, centred on [`Lt::at`] taken as grid coordinates) move into the copy's area while its time
/// ([`order_time`] from [`Lt::at`]) stays within the week; the cell that does not fit goes back, unless it is the
/// copy's only cell (then it is dropped).
fn split_area(lt: &Lt, src: &mut BitGrid, ci: usize, a: &mut Arena, env: &Env) {
    let (w, h) = (src.w as i32, src.h as i32);
    let mut cur = (i32::from(lt.at.x), i32::from(lt.at.y));
    // run 82 t: the count kept (each cell cleared from `src` is one less), the nearest cell by `ring_first`
    let mut n = gcount(src);
    while n > 0 {
        let (cx, cy) = cur;
        if let Some(c) = crate::territory::ring_first(src, cx, cy, w, h) {
            cur = c;
        }
        let (x, y) = cur;
        gset(&mut a.plans[ci].area, x, y);
        let t = order_time(&mut a.plans[ci], lt.at, lt.car_flag, env);
        if (WEEK as u32) < t as u32 {
            if gcount(&a.plans[ci].area) > 1 {
                gclear(&mut a.plans[ci].area, x, y);
                gset(src, x, y);
            } else {
                gclear(src, x, y);
            }
            return;
        }
        if gbit(src, x, y) {
            n -= 1;
        }
        gclear(src, x, y);
    }
}

/// 0x493730: some hour / slot still has an empty entry from which `p` would fit (`men` slots, `+0x5C` hours).
fn fits(lt: &Lt, p: &Plan) -> bool {
    let n = lt.slots.len();
    for hour in 0..HOURS {
        for s in 0..n {
            if lt.slots[s].hours[hour].is_none() {
                let mut ok = true;
                for c in 0..usize::from(p.men) {
                    if !ok {
                        break;
                    }
                    if s + c < n {
                        for t in 0..p.f5c.max(0) as usize {
                            if !ok {
                                break;
                            }
                            if HOURS <= hour + t {
                                ok = false;
                            }
                        }
                    } else {
                        ok = false;
                    }
                }
                if ok {
                    return true;
                }
            }
        }
    }
    false
}

/// 0x499B80: the start of `p` in the schedule — of the first `men` slots the one farthest from the plan's end
/// position (the lieutenant's position when the end position is (−1, …) or the schedule has no more slots than
/// `men`).
fn far_slot(lt: &Lt, p: &Plan, e: Pos) -> Pos {
    if e.x == -1 || lt.slots.len() as i32 <= i32::from(p.men) {
        return lt.at;
    }
    let (mut best, mut k) = (-1, 0);
    for s in 0..usize::from(p.men) {
        let d = distance(lt.slots[s].pos, e);
        if d > best {
            best = d;
            k = s;
        }
    }
    lt.slots[k].pos
}

/// `Lieutenant_schedule` 0x493230: packs `list` into the schedule ([`Lt::slots`], one slot per man, 24 hours):
/// the list is sorted by id; for each hour, each slot whose entry is free: the slots' start positions are set
/// (hour 0: the lieutenant's position; later: the end position of the plan the slot `slot + j` had the hour before
/// — written to slot `j`, as the original does), every plan's hours (`+0x5C` = time / 500 + 1) and distance
/// (`+0x64`) are measured, the list is sorted by [`cmp_fit`], and the first plan that fits from here and leaves
/// room for all the others ([`fits`]) is entered for its men and hours and leaves the list. Returns 0 (all
/// placed), −1 (a plan runs past the last hour, or nothing could be placed at a free entry) or −2 (plans left).
pub fn schedule(lt: &mut Lt, list: &mut Vec<usize>, a: &mut Arena, env: &mut Env) -> i32 {
    {
        let plans = &a.plans;
        rand_sort(list, env.rng, &mut |x, y| cmp_id(&plans[x], &plans[y]));
    }
    let n = lt.slots.len();
    let mut remaining = list.len();
    // run 82 s: the areas' mean cells, made once per plan (no plan's area changes here)
    let mut centres = Centres::default();
    for hour in 0..HOURS {
        if remaining < 1 {
            break;
        }
        let mut slot = 0;
        while slot < n {
            if remaining < 1 {
                break;
            }
            if lt.slots[slot].hours[hour].is_none() {
                let k = n - slot;
                for j in 0..k {
                    if hour == 0 {
                        lt.slots[j].pos = lt.at;
                    } else {
                        let mut pos = Pos { x: -1, ..lt.slots[j].pos };
                        let mut m = hour as i32;
                        loop {
                            if m <= 0 {
                                break;
                            }
                            if let Some(e) = lt.slots[slot + j].hours[hour - 1] {
                                pos = centres.end_pos(a, e, env.map, env.rng);
                            }
                            m -= 1;
                            if pos.x != -1 {
                                break;
                            }
                        }
                        if m == 0 {
                            pos = lt.at;
                        }
                        lt.slots[j].pos = pos;
                    }
                }
                for &pi in list.iter() {
                    let fe = centres.end_pos(a, pi, env.map, env.rng);
                    lt.at = far_slot(lt, &a.plans[pi], fe);
                    let e = centres.end_pos(a, pi, env.map, env.rng);
                    let d = if e.x == -1 { 0 } else { distance(lt.at, e) };
                    let car = lt.car_flag;
                    let p = &mut a.plans[pi];
                    p.f64 = d;
                    p.f60 = (d / 5) * 0x1E0;
                    let at = lt.at;
                    let t = order_time(p, at, car, env);
                    a.plans[pi].f5c = t / HOUR_UNIT + 1;
                }
                {
                    let plans = &a.plans;
                    rand_sort(list, env.rng, &mut |x, y| cmp_fit(k as i32, &plans[x], &plans[y]));
                }
                let (mut placed, mut big) = (false, false);
                let mut idx = 0;
                while idx < list.len() && !placed {
                    let pi = list[idx];
                    let men = usize::from(a.plans[pi].men);
                    let hrs = a.plans[pi].f5c.max(0) as usize;
                    if n < slot + men {
                        if slot > 0 {
                            big = true;
                        }
                    } else {
                        for c in 0..men {
                            for t in 0..hrs {
                                if HOURS <= hour + t {
                                    return -1;
                                }
                                lt.slots[slot + c].hours[hour + t] = Some(pi);
                            }
                        }
                        let ok = list.iter().filter(|&&q| q != pi).all(|&q| fits(lt, &a.plans[q]));
                        if !ok {
                            for c in 0..men {
                                for t in 0..hrs {
                                    if hour + t < HOURS && lt.slots[slot + c].hours[hour + t] == Some(pi) {
                                        lt.slots[slot + c].hours[hour + t] = None;
                                    }
                                }
                            }
                        } else {
                            list.remove(idx);
                            remaining = list.len();
                            slot += men;
                            slot = slot.saturating_sub(1);
                            placed = true;
                        }
                    }
                    idx += 1;
                }
                if !placed && !big {
                    return -1;
                }
            }
            slot += 1;
        }
    }
    if list.is_empty() {
        0
    } else {
        -2
    }
}

/// Why a check failed (the lieutenant's answer, 0x5BBEE0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckError {
    /// −1: not enough time.
    Time,
    /// −2: not enough men.
    Men,
    /// −4: a preferred person is not in the squad.
    Person,
    /// −6: no bomb left.
    Bombs,
    /// −7: the gang cannot pay.
    Money,
    /// −12: not enough weapons for an ambush / kill (human gang only).
    Weapons,
    /// Any other negative value.
    Other(i32),
}

impl CheckError {
    /// The check's return code (the inverse of [`CheckError::from_code`]).
    pub fn code(&self) -> i32 {
        match self {
            CheckError::Time => -1,
            CheckError::Men => -2,
            CheckError::Person => -4,
            CheckError::Bombs => -6,
            CheckError::Money => -7,
            CheckError::Weapons => -12,
            CheckError::Other(c) => *c,
        }
    }

    pub fn from_code(c: i32) -> CheckError {
        match c {
            -1 => CheckError::Time,
            -2 => CheckError::Men,
            -4 => CheckError::Person,
            -6 => CheckError::Bombs,
            -7 => CheckError::Money,
            -12 => CheckError::Weapons,
            c => CheckError::Other(c),
        }
    }
}

/// `Lieutenant_check_plans` 0x4917D0 on plain data: `a.plans[..a.own]` are the lieutenant's plans in list order.
/// Returns the share of the week used ([`Lt::f174`], ≥ 0) or a negative code ([`CheckError`]). Side effects as in
/// the original: [`Lt::bombs_used`], [`Lt::money`], [`Lt::car_flag`], [`Lt::slots`], plan `+0x5C/+0x60/+0x64/+0x6C`
/// (and a bribe's place), the plan-id / order-serial counters (copies), random draws.
pub fn check(lt: &mut Lt, a: &mut Arena, env: &mut Env) -> i32 {
    check_layout(lt, a, env, &mut Layout::default())
}

/// What the check made of the plans, which `0x48FF60` then turns into orders ([`crate::order_run`]): indices into
/// [`Arena::plans`]. Filled up to the point where the check returned.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    /// Plans that take the whole week (`order_time == WEEK`): their own squad of `men` people each.
    pub full: Vec<usize>,
    /// One list per preferred person (his plans in [`cmp_person`] order).
    /// Keep each group’s own route start (group +0x50) for dispatch.
    pub groups: Vec<(Vec<usize>, Pos)>,
    /// The four lists scheduled into the slots: (priority), (priority + wait), (none), (wait).
    pub lists: [Vec<usize>; 4],
    /// The schedule as the last [`schedule`] call left it (the check clears [`Lt::slots`] on success).
    pub slots: Vec<Slot>,
    /// The plan list after the sort by id (0x493D10) and the area expansion ([`expand`]: expanded plans out, their
    /// copies appended). 0x48FF60 sorts and expands its week copies `+0x258` in place, so this is the order it
    /// leaves them in (run 34 J; the check 0x4917D0 sorts a copy of `+0x200`, which keeps its order).
    pub order: Vec<usize>,
    /// The route start ([`route_start`], [`Lt::at`] before the expansion): 0x48FF60 keeps it (`iStack_6c`), puts
    /// the people and cars there and writes it back to `+0x250` at its end (run 34 J; [`Lt::at`] itself ends where
    /// the person groups and the schedule left it).
    pub start: Option<Pos>,
}

/// [`check`] that also reports the [`Layout`].
pub fn check_layout(lt: &mut Lt, a: &mut Arena, env: &mut Env, lay: &mut Layout) -> i32 {
    check_core(lt, a, env, lay, &mut |_, _| {}, false)
}

/// The week start's own walk of the copies (0x48FF60 l. 445-1060, 0x4907CE), which differs from the check
/// 0x4917D0 it resembles (run 34 J, decompile): no money (−7), weapons (−12) or time (−1) tests, the person groups'
/// times are not summed and `+0x250` stays at the route start for the schedule, a list the schedule 0x493230
/// cannot place is dropped (the plans placed so far keep their hours) instead of failing, and `+0x27C` / `+0x174`
/// are not written. It fails (the original returns 0) only on a plan without men, a bomb short, a preferred person
/// outside the squad or too few men for the groups and whole-week plans. `export` is called for each export plan
/// (type 0x1F) the walk reaches, after the plan's manpower / bomb checks and before its order time
/// (`goods_delivery::export_plan`, with the walk's random numbers). Returns 0 or the failure code.
pub fn check_layout_with(
    lt: &mut Lt,
    a: &mut Arena,
    env: &mut Env,
    lay: &mut Layout,
    export: &mut dyn FnMut(&Plan, &mut GameRng),
) -> i32 {
    check_core(lt, a, env, lay, export, true)
}

fn check_core(
    lt: &mut Lt,
    a: &mut Arena,
    env: &mut Env,
    lay: &mut Layout,
    export: &mut dyn FnMut(&Plan, &mut GameRng),
    week: bool,
) -> i32 {
    a.plans.truncate(a.own); // the copies of an earlier check (the original deletes them at its end)
    let men_w: i32 = lt.weapons[..5].iter().sum();
    lt.bombs_used = 0;
    if !week {
        lt.money = 0;
    }
    let mut money = lt.others_money;
    let mut xl: Vec<usize> = (0..a.own).collect();
    {
        let plans = &a.plans;
        rand_sort(&mut xl, env.rng, &mut |x, y| cmp_id(&plans[x], &plans[y]));
    }
    lt.car_flag = lt.cars > 0;
    route_start(lt, &xl, a, env);
    let saved = lt.at;
    expand(lt, &mut xl, a, env);
    lay.order = xl.clone();
    lay.start = Some(saved);
    let mut cars_left = lt.cars;
    let mut next_car = 0usize;
    let (mut full_men, mut person_list) = (0i32, Vec::new());
    let mut lists: [Vec<usize>; 4] = Default::default(); // (prio), (prio + wait), (none), (wait)
    for &pi in &xl {
        let p = &a.plans[pi];
        if p.men == 0 {
            return -2;
        }
        match p.kind {
            6 | 8 | 9 | 0x11 if !week => {
                money += p.money;
                lt.money += p.money;
                if lt.cash < money {
                    return -7;
                }
            }
            0x17 | 0x1A if !week => {
                if !lt.ai && men_w < i32::from(p.men) {
                    return -12;
                }
            }
            0x19 => {
                lt.bombs_used += 1;
                if lt.weapons[5] < lt.bombs_used {
                    lt.bombs_used -= 1;
                    return -6;
                }
            }
            _ => {}
        }
        if a.plans[pi].kind == 0x1F {
            export(&a.plans[pi], env.rng);
        }
        a.plans[pi].vehicle = None;
        if a.plans[pi].kind == 5 {
            continue;
        }
        if a.plans[pi].person.is_some() {
            person_list.push(pi);
            continue;
        }
        let (at, car) = (lt.at, lt.car_flag);
        let t = order_time(&mut a.plans[pi], at, car, env);
        if !week && t < 0 {
            return t;
        }
        if !week && (WEEK as u32) < t as u32 {
            return -1;
        }
        if t == WEEK {
            full_men += i32::from(a.plans[pi].men);
            lay.full.push(pi);
            continue;
        }
        let f = a.plans[pi].flags;
        let k = match (f & flag::PRIORITY != 0, f & flag::WAIT != 0) {
            (true, false) => 0,
            (true, true) => 1,
            (false, false) => 2,
            (false, true) => 3,
        };
        lists[k].push(pi);
    }
    {
        let plans = &a.plans;
        rand_sort(&mut person_list, env.rng, &mut |x, y| cmp_person(&plans[x], &plans[y]));
    }
    // Person groups (0x58-byte objects): one per preferred person, with a car while cars last.
    struct Group {
        list: Vec<usize>,
        start: Pos,
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut person_men = 0;
    let mut cur: Option<u32> = None;
    let mut max_men = 0i32;
    let mut car: Option<usize> = None;
    for &pi in &person_list {
        let (pid, in_squad) = a.plans[pi].person.expect("person plan");
        if cur != Some(pid) {
            if let Some(g) = groups.last_mut() {
                route_start(lt, &g.list.clone(), a, env);
                g.start = lt.at;
                lt.at = saved;
                person_men += max_men;
            }
            groups.push(Group { list: vec![], start: lt.at });
            cur = Some(pid);
            if !in_squad {
                return -4;
            }
            max_men = 0;
            car = if cars_left > 0 {
                cars_left -= 1;
                next_car += 1;
                Some(next_car - 1)
            } else {
                None
            };
        }
        a.plans[pi].vehicle = car;
        let g = groups.last_mut().expect("group");
        if !g.list.contains(&pi) {
            g.list.push(pi);
        }
        max_men = max_men.max(i32::from(a.plans[pi].men));
    }
    if let Some(g) = groups.last_mut() {
        route_start(lt, &g.list.clone(), a, env);
        g.start = lt.at;
        lt.at = saved;
    }
    person_men += max_men;
    for g in groups.iter().filter(|_| !week) {
        lt.at = g.start;
        let mut total: u32 = 0;
        for &pi in &g.list {
            let (at, car) = (lt.at, lt.car_flag);
            total = total.wrapping_add(order_time(&mut a.plans[pi], at, car, env) as u32);
            if (WEEK as u32) < total {
                return -1;
            }
        }
    }
    lay.groups = groups.into_iter().map(|g| (g.list, g.start)).collect();
    let n = lt.squad - full_men - person_men + 1;
    if n < 0 {
        return -2;
    }
    lt.slots = vec![Slot { hours: [None; HOURS], pos: crate::path::NONE }; n as usize];
    lt.car_flag = cars_left > 0;
    for list in &mut lists {
        let r = schedule(lt, list, a, env);
        if r < 0 {
            if !week {
                return r;
            }
            crate::draw_probe::note(|| format!("path dropped list r={r} n={}", list.len()));
            list.clear();
        }
    }
    if week {
        lay.lists = lists;
        lay.slots = std::mem::take(&mut lt.slots);
        return 0;
    }
    let used: i32 = lt.slots.iter().map(|s| s.hours.iter().filter(|h| h.is_some()).count() as i32).sum::<i32>()
        + (person_men + full_men) * HOURS as i32;
    lt.f174 = ((WEEK as u32).wrapping_mul(used as u32) / ((lt.squad + 1) as u32 * HOURS as u32)) as i32;
    lay.lists = lists;
    lay.slots = std::mem::take(&mut lt.slots);
    lt.f174
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run 82 s: [`gcentre`] and [`gscale`] (set cells found by words) give what the plain walks of every byte and
    /// every (x, y) pair give, on random block / tile grids of the shipped and Huge sizes, both scale directions.
    #[test]
    fn word_scans_match_the_plain_walks() {
        let mut seed = 0x9e37_79b9u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 8
        };
        let sizes = [(40u32, 32u32), (200, 160), (80, 64), (400, 320), (13, 7)];
        for round in 0..300 {
            let (w, h) = sizes[rnd() as usize % sizes.len()];
            let mut g = grid(w, h);
            for _ in 0..rnd() % 40 {
                gset(&mut g, (rnd() % w) as i32, (rnd() % h) as i32);
            }
            let (mut sx, mut sy, mut n) = (0u32, 0u32, 0u32);
            for i in 0..(g.data.len() * 8) as u32 {
                if g.data[(i >> 3) as usize] & (0x80 >> (i & 7)) != 0 {
                    sy += i / g.w;
                    sx += i % g.w;
                    n += 1;
                }
            }
            assert_eq!(gcentre(&g), (n > 0).then(|| ((sx / n) as i32, (sy / n) as i32)), "round {round}");
            let (dw, dh) = sizes[rnd() as usize % sizes.len()];
            let mut d = grid(dw, dh);
            gscale(&mut d, &g);
            // the original's pairs (`BitGrid_scale_from` 0x412BE0), every pair tested
            let mut want = grid(dw, dh);
            let (dw, dh, sw, sh) = (dw as i32, dh as i32, w as i32, h as i32);
            let xs: Vec<(i32, i32)> = if dw < sw { (0..sw).map(|x| (x, x * dw / sw)).collect() } else { (0..dw).map(|x| (x * sw / dw, x)).collect() };
            let ys: Vec<(i32, i32)> = if dh < sh { (0..sw.min(sh)).map(|y| (y, y * dh / sh)).collect() } else { (0..dh).map(|y| (y * sh / dh, y)).collect() };
            for &(x, ox) in &xs {
                for &(y, oy) in &ys {
                    if gbit(&g, x, y) {
                        gset(&mut want, ox, oy);
                    }
                }
            }
            assert!(d.data == want.data, "round {round}");
        }
    }

    #[test]
    fn rand_sort_orders_by_id_descending() {
        let ids = [5, 1, 9, 3, 7, 2, 8];
        let mut list: Vec<usize> = (0..ids.len()).collect();
        let mut rng = GameRng::new(1234);
        rand_sort(&mut list, &mut rng, &mut |a, b| {
            let (x, y) = (ids[a], ids[b]);
            if x < y {
                1
            } else if x == y {
                0
            } else {
                -1
            }
        });
        let got: Vec<i32> = list.iter().map(|&i| ids[i]).collect();
        assert_eq!(got, vec![9, 8, 7, 5, 3, 2, 1]);
    }

    /// Emulated 0x4A1FB0 / 0x4A3BF0, comparator 0x493AE0, six plans tied on all fields.
    #[test]
    fn rand_sort_tied_plan_criteria_match_original() {
        let mut list = vec![0usize, 1, 2, 3, 4, 5];
        let mut rng = GameRng::new(0x12345678);
        rand_sort(&mut list, &mut rng, &mut |_, _| 0);
        assert_eq!(list, vec![5, 4, 3, 2, 1, 0]);
        assert_eq!(rng.seed, 0xB3E97B5B);
    }

    #[test]
    fn travel_and_grid_centre() {
        let a = Pos { x: 10, y: 10, sx: 0x30, sy: 0x30 };
        let b = Pos { x: 13, y: 8, sx: 0x30, sy: 0x30 };
        assert_eq!(travel(a, b, 0, false), 5 * 48);
        assert_eq!(travel(a, b, flag::PACE, false), 5 * 24);
        assert_eq!(travel(a, b, 0, true), 5 * 16);
        let mut g = grid(40, 32);
        gset(&mut g, 3, 4);
        gset(&mut g, 5, 8);
        assert_eq!(gcentre(&g), Some((4, 6)));
        assert_eq!(gcount(&g), 2);
    }

    /// Owner report 2026-11-10 P6 (run 58 e): the extort time of 0x5679E0 case 0x12 counts every tile of the plan's
    /// area (`Lieutenant_add_plan` 0x48F860 keeps one anchor tile per business, 0x49C890), (crime time 166 + 0x104)
    /// per tile + 200 per block + the block walk (480 / 2 per block on foot, / 4 by car); one man's plan must fit
    /// in the week (12000), more men split the area (0x493D40). The gangster's act itself (0x4D0B10) takes only
    /// the order timer (166) after the walk, so the work ends well before the planned time: the original's
    /// behaviour.
    #[test]
    fn extort_time_counts_tiles() {
        let map = Map {
            blocks_w: 40,
            blocks_h: 32,
            blocks: vec![],
            tiles: vec![],
            quarters: vec![],
            bands: vec![],
            g_2dc: 0,
            doors: vec![],
            sync: Default::default(),
            kinds: Default::default(),
            moved_xy: Default::default(),
        };
        let mut rng = GameRng::new(1);
        let mut times = vec![0; 0x20];
        times[0x12] = 166;
        let bb = |_: i32, _: i32| 0;
        let (mut np, mut no) = (1, 1i16);
        let env = Env { map: &map, rng: &mut rng, order_times: &times, block_buildings: &bb, next_plan_id: &mut np, next_order_id: &mut no };
        let at = Pos { x: 12, y: 12, sx: 0x30, sy: 0x30 };
        let mut p = Plan::new(0x12, at);
        p.area = grid(TILES.0, TILES.1);
        // a two-tile business in block (2, 2)
        gset(&mut p.area, 11, 11);
        gset(&mut p.area, 12, 11);
        assert_eq!(order_time(&mut p, at, false, &env), 2 * (166 + 0x104) + 200);
        // one more tile two blocks east: the walk 2 * 480 / 2 on foot, / 4 by car
        gset(&mut p.area, 21, 11);
        assert_eq!(order_time(&mut p, at, false, &env), 3 * (166 + 0x104) + 2 * 200 + 480);
        assert_eq!(order_time(&mut p, at, true, &env), 3 * (166 + 0x104) + 2 * 200 + 240);
    }
}
