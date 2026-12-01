// SPDX-License-Identifier: GPL-3.0-or-later
//! Territory distance `BitGrid_distance` 0x413810 and its helpers (docs/systems/net_worth.md). Pure functions on
//! `BitGrid`s (block grids: bit `y * w + x`, mask `0x80 >> (i & 7)`). No random numbers.

use formats::save::objects::BitGrid;

/// The indexes of the set bits of a grid's bytes (bit `i` = byte `i >> 3`, mask `0x80 >> (i & 7)`), in increasing
/// order (run 82 s: eight bytes at a time, an empty word skipped at once; a Huge tile grid is 16 000 bytes, mostly
/// empty, and the gang AI's plan checks scan such grids tens of thousands of times per turn).
pub fn set_bits(data: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let words = data.chunks_exact(8);
    let tail = words.remainder();
    let tail_at = data.len() - tail.len();
    words
        .enumerate()
        .filter_map(|(k, c)| {
            let v = u64::from_be_bytes(c.try_into().unwrap());
            (v != 0).then_some((k * 64, v))
        })
        .chain(tail.iter().enumerate().filter(|(_, &b)| b != 0).map(move |(k, &b)| ((tail_at + k) * 8, u64::from(b) << 56)))
        .flat_map(|(base, mut v)| {
            std::iter::from_fn(move || {
                (v != 0).then(|| {
                    let lz = v.leading_zeros() as usize;
                    v &= !(1u64 << (63 - lz));
                    base + lz
                })
            })
        })
}

/// Bit (x, y) of a grid; outside the grid (or past its data) = clear.
pub fn bit(g: &BitGrid, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= g.w as i32 || y >= g.h as i32 {
        return false;
    }
    let i = (y * g.w as i32 + x) as usize;
    g.data.get(i >> 3).is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
}

fn set(g: &mut BitGrid, x: i32, y: i32) {
    let i = (y * g.w as i32 + x) as usize;
    if let Some(b) = g.data.get_mut(i >> 3) {
        *b |= 0x80 >> (i & 7);
    }
}

/// `BitGrid_overlaps` 0x412640(`a`, `b`): false when a dimension of either grid is 0. Same size (and `a` has
/// data): any common bit. Otherwise the larger grid (by width; `b` when the widths are equal) is walked and each
/// cell is mapped onto the other grid by `x * w_small / w_large`, `y * h_small / h_large`.
pub fn overlaps(a: &BitGrid, b: &BitGrid) -> bool {
    let (aw, ah, bw, bh) = (a.w as i32, a.h as i32, b.w as i32, b.h as i32);
    if aw == 0 || ah == 0 || bw == 0 || bh == 0 {
        return false;
    }
    if aw == bw && ah == bh && !a.data.is_empty() {
        return a.data.iter().enumerate().any(|(k, &x)| x & b.data.get(k).copied().unwrap_or(0) != 0);
    }
    // Run 82 s: only the set cells of the walked (larger) grid are mapped onto the other one (the answer is the same:
    // any cell of the walk that is set in both); the walk of every cell cost 0.5 ms per Huge tile grid, and the gang
    // AI's arming scores test each order area against every territory.
    let (big, small) = if bw < aw { (a, b) } else { (b, a) };
    let (gw, gh, sw, sh) = (big.w as usize, big.h as usize, small.w as i32, small.h as i32);
    set_bits(&big.data).any(|i| {
        let (x, y) = (i % gw, i / gw);
        y < gh && bit(small, x as i32 * sw / gw as i32, y as i32 * sh / gh as i32)
    })
}

/// [`overlaps`] as the original walks it (every cell of the larger grid); the tests' reference.
#[cfg(test)]
pub fn overlaps_full(a: &BitGrid, b: &BitGrid) -> bool {
    let (aw, ah, bw, bh) = (a.w as i32, a.h as i32, b.w as i32, b.h as i32);
    if aw == 0 || ah == 0 || bw == 0 || bh == 0 {
        return false;
    }
    if aw == bw && ah == bh && !a.data.is_empty() {
        return a.data.iter().enumerate().any(|(k, &x)| x & b.data.get(k).copied().unwrap_or(0) != 0);
    }
    if bw < aw {
        for x in 0..aw {
            let bx = x * bw / aw;
            for y in 0..ah {
                if bit(a, x, y) && bit(b, bx, y * bh / ah) {
                    return true;
                }
            }
        }
    } else {
        for x in 0..bw {
            let ax = x * aw / bw;
            for y in 0..bh {
                if bit(a, ax, y * ah / bh) && bit(b, x, y) {
                    return true;
                }
            }
        }
    }
    false
}

/// 0x413430: keeps only the border cells: a set cell whose whole 3 × 3 neighbourhood is set and inside the grid
/// (0x4124E0 builds that "interior" grid) is cleared (0x412480: `grid &= !interior`).
pub fn border(g: &BitGrid) -> BitGrid {
    let (w, h) = (g.w as i32, g.h as i32);
    let mut interior = BitGrid { w: g.w, h: g.h, data: vec![0; g.data.len()].into() };
    for x in 0..w {
        for y in 0..h {
            let all = (-1..=1).all(|dy| (-1..=1).all(|dx| bit(g, x + dx, y + dy)));
            if all {
                set(&mut interior, x, y);
            }
        }
    }
    let data = g.data.iter().zip(&interior.data).map(|(&a, &i)| a & !i).collect();
    BitGrid { w: g.w, h: g.h, data }
}

/// The ring walk 0x60AD60(cx, cy, w, h, callback): the centre, then for r = 1, 2, … (while the ring still touches
/// the `w × h` area) the cells of the square ring of radius r in the original's order; stops as soon as the
/// callback returns false. Cells outside the area are passed to the callback too.
pub fn ring_walk(cx: i32, cy: i32, w: i32, h: i32, mut cb: impl FnMut(i32, i32) -> bool) {
    if !cb(cx, cy) {
        return;
    }
    let mut r = 1;
    loop {
        if cx - r < 0 && cx + r >= w && cy + r >= h && cy - r < 0 {
            return;
        }
        // run 82 f: the ring's cells in the same order without collecting them in a list first
        for (x, y) in [(cx, cy + r), (cx, cy - r), (cx + r, cy), (cx - r, cy)] {
            if !cb(x, y) {
                return;
            }
        }
        for k in 1..r {
            for (x, y) in [
                (cx + k, cy + r),
                (cx + k, cy - r),
                (cx - k, cy + r),
                (cx - k, cy - r),
                (cx + r, cy + k),
                (cx + r, cy - k),
                (cx - r, cy + k),
                (cx - r, cy - k),
            ] {
                if !cb(x, y) {
                    return;
                }
            }
        }
        for (x, y) in [(cx + r, cy + r), (cx + r, cy - r), (cx - r, cy + r), (cx - r, cy - r)] {
            if !cb(x, y) {
                return;
            }
        }
        r += 1;
    }
}

/// Run 82 aj: [`ring_walk`] giving the callback only the cells inside the `w` × `h` map, in the same order (a
/// ring's pairs of cells along its sides are skipped once both its rows and both its columns have left the map).
pub fn ring_walk_in(cx: i32, cy: i32, w: i32, h: i32, mut cb: impl FnMut(i32, i32) -> bool) {
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h;
    if inside(cx, cy) && !cb(cx, cy) {
        return;
    }
    // the farthest side offset k (from the ring's middle) a row / column cell inside the map can have
    let (kx, ky) = ((w - 1 - cx).max(cx), (h - 1 - cy).max(cy));
    let mut r = 1;
    loop {
        if cx - r < 0 && cx + r >= w && cy + r >= h && cy - r < 0 {
            return;
        }
        for (x, y) in [(cx, cy + r), (cx, cy - r), (cx + r, cy), (cx - r, cy)] {
            if inside(x, y) && !cb(x, y) {
                return;
            }
        }
        let rows = (0..h).contains(&(cy + r)) || (0..h).contains(&(cy - r));
        let cols = (0..w).contains(&(cx + r)) || (0..w).contains(&(cx - r));
        let kmax = (if rows { kx } else { 0 }).max(if cols { ky } else { 0 });
        for k in 1..r.min(kmax.saturating_add(1)) {
            for (x, y) in [
                (cx + k, cy + r),
                (cx + k, cy - r),
                (cx - k, cy + r),
                (cx - k, cy - r),
                (cx + r, cy + k),
                (cx + r, cy - k),
                (cx - r, cy + k),
                (cx - r, cy - k),
            ] {
                if inside(x, y) && !cb(x, y) {
                    return;
                }
            }
        }
        for (x, y) in [(cx + r, cy + r), (cx + r, cy - r), (cx - r, cy + r), (cx - r, cy - r)] {
            if inside(x, y) && !cb(x, y) {
                return;
            }
        }
        r += 1;
    }
}

/// Run 82 t: the first set cell of `g` that [`ring_walk`]`(cx, cy, w, h)` visits (the callback "stop at a set cell"
/// of the gang plans' nearest-cell walks: `GangPlan_fill_order_area` 0x6756F0, `Order_time`'s block walk), or
/// `None` when the walk ends without one. The rings up to radius [`RING_DIRECT`] are walked as before; past them the
/// set cells are taken from the grid's words and the one with the smallest (ring, place in the ring's order) wins —
/// the cell the walk would reach first. On a sparse Huge tile grid the walk visited thousands of empty cells per
/// call. Test `ring_first_answers_as_the_walk`.
pub fn ring_first(g: &BitGrid, cx: i32, cy: i32, w: i32, h: i32) -> Option<(i32, i32)> {
    let direct = (2 * RING_DIRECT + 1) * (2 * RING_DIRECT + 1);
    let mut n = 0;
    let mut hit = None;
    let mut ended = true;
    ring_walk(cx, cy, w, h, |x, y| {
        if bit(g, x, y) {
            hit = Some((x, y));
            return false;
        }
        n += 1;
        if n >= direct {
            ended = false;
            return false;
        }
        true
    });
    if hit.is_some() || ended {
        return hit;
    }
    let stop = ring_stop(cx, cy, w, h);
    let (gw, gh) = (g.w as i32, g.h as i32);
    let cells = (gw as usize) * (gh as usize);
    let mut best: Option<((i32, i32), (i32, i32))> = None;
    for i in set_bits(&g.data) {
        if i >= cells {
            break;
        }
        let (x, y) = ((i % gw as usize) as i32, (i / gw as usize) as i32);
        let (dx, dy) = (x - cx, y - cy);
        let r = dx.abs().max(dy.abs());
        if r <= RING_DIRECT || r >= stop {
            continue;
        }
        let key = (r, ring_place(dx, dy, r));
        if best.is_none_or(|(k, _)| key < k) {
            best = Some((key, (x, y)));
        }
    }
    best.map(|(_, c)| c)
}

/// The first ring radius [`ring_walk`]`(cx, cy, w, h)` does not visit: it stops before the first ring that lies
/// wholly outside the `w × h` area (the centre is always visited).
pub fn ring_stop(cx: i32, cy: i32, w: i32, h: i32) -> i32 {
    (cx + 1).max(w - cx).max(cy + 1).max(h - cy).max(1)
}

/// The rings [`ring_first`] walks cell by cell.
pub const RING_DIRECT: i32 = 6;

/// The place of offset (`dx`, `dy`) in ring `r` (= max(|dx|, |dy|) ≥ 1) of [`ring_walk`]'s order.
pub fn ring_place(dx: i32, dy: i32, r: i32) -> i32 {
    if dx == 0 {
        return if dy > 0 { 0 } else { 1 };
    }
    if dy == 0 {
        return if dx > 0 { 2 } else { 3 };
    }
    if dx.abs() == r && dy.abs() == r {
        let j = match (dx > 0, dy > 0) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        };
        return 4 + (r - 1) * 8 + j;
    }
    let (k, j) = if dy.abs() == r {
        (
            dx.abs(),
            match (dx > 0, dy > 0) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            },
        )
    } else {
        (
            dy.abs(),
            match (dx > 0, dy > 0) {
                (true, true) => 4,
                (true, false) => 5,
                (false, true) => 6,
                (false, false) => 7,
            },
        )
    };
    4 + (k - 1) * 8 + j
}

/// `BitGrid_distance` 0x413810(`a` = this, `b`): 0 when the territories overlap (0x412640), else the distance
/// (Chebyshev, in blocks) between their border cells, −1 when either border is empty.
///
/// **Original (docs/BUGS.md GN1):** for every border cell p of `a` (x outer, y inner) the cells are walked in rings
/// around the **centre of `b`'s grid** (not around p), and the walk stops at the first cell farther than the best
/// distance so far in both coordinates (callback 0x4139A0). The best distance is kept across all cells of `a`, so
/// after the first hit most walks stop at once: the result is often larger than the true minimum. `fix_gn1`
/// returns the true minimum instead.
pub fn distance(a: &BitGrid, b: &BitGrid, fix_gn1: bool) -> i32 {
    if overlaps(a, b) {
        return 0;
    }
    let ba = border(a);
    let bb = border(b);
    let mut best = -1i32;
    if fix_gn1 {
        for px in 0..a.w as i32 {
            for py in 0..a.h as i32 {
                if !bit(&ba, px, py) {
                    continue;
                }
                for qx in 0..bb.w as i32 {
                    for qy in 0..bb.h as i32 {
                        if bit(&bb, qx, qy) {
                            let d = (qx - px).abs().max((qy - py).abs());
                            if best == -1 || d < best {
                                best = d;
                            }
                        }
                    }
                }
            }
        }
        return best;
    }
    let (w, h) = (bb.w as i32, bb.h as i32);
    for px in 0..a.w as i32 {
        for py in 0..a.h as i32 {
            if !bit(&ba, px, py) {
                continue;
            }
            ring_walk(w / 2, h / 2, w, h, |x, y| {
                let dx = (px - x).abs();
                let dy = (py - y).abs();
                if best != -1 && best < dx && best < dy {
                    return false;
                }
                if bit(&bb, x, y) {
                    let d = dx.max(dy);
                    if d < best || best == -1 {
                        best = d;
                    }
                }
                true
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run 82 aj: [`ring_walk_in`] visits the cells of [`ring_walk`] that are inside the map, in the same order, and
    /// stops where a callback stops it (centres inside, on the edges and outside; maps of several shapes).
    #[test]
    fn ring_walk_in_is_the_walk_inside_the_map() {
        let mut s = 0x1234_5679u32;
        let mut rnd = move |n: u32| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s % n
        };
        for case in 0..400 {
            let (w, h) = (1 + rnd(60) as i32, 1 + rnd(50) as i32);
            let (cx, cy) = (rnd(w as u32 + 30) as i32 - 15, rnd(h as u32 + 30) as i32 - 15);
            let limit = if case % 3 == 0 { usize::MAX } else { rnd(400) as usize };
            let mut want = Vec::new();
            ring_walk(cx, cy, w, h, |x, y| {
                if (0..w).contains(&x) && (0..h).contains(&y) {
                    if want.len() >= limit {
                        return false;
                    }
                    want.push((x, y));
                }
                true
            });
            let mut got = Vec::new();
            ring_walk_in(cx, cy, w, h, |x, y| {
                if got.len() >= limit {
                    return false;
                }
                got.push((x, y));
                true
            });
            assert_eq!(got, want, "case {case}: {w}x{h} centre ({cx}, {cy}) limit {limit}");
        }
    }

    /// Run 82 t: [`ring_first`] finds the cell [`ring_walk`] with a "stop at a set cell" callback stops at, on random
    /// grids of several densities, centres inside and outside the area, areas smaller and larger than the grid.
    #[test]
    fn ring_first_answers_as_the_walk() {
        let mut s = 0x9E37_79B9u32;
        let mut rnd = move |n: u32| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s % n
        };
        for case in 0..3000 {
            let (gw, gh) = (1 + rnd(90), 1 + rnd(70));
            let mut g = BitGrid { w: gw, h: gh, data: vec![0; ((gw * gh + 7) / 8) as usize].into() };
            let density = [0, 1, 3, 20, 200, 1000][case % 6];
            for _ in 0..density.min(gw * gh) {
                set(&mut g, rnd(gw) as i32, rnd(gh) as i32);
            }
            let (w, h) = match case % 3 {
                0 => (gw as i32, gh as i32),
                1 => (1 + rnd(gw) as i32, 1 + rnd(gh) as i32),
                _ => (gw as i32 + rnd(30) as i32, gh as i32 + rnd(30) as i32),
            };
            let (cx, cy) = (rnd(gw + 20) as i32 - 10, rnd(gh + 20) as i32 - 10);
            let mut want = None;
            ring_walk(cx, cy, w, h, |x, y| {
                if bit(&g, x, y) {
                    want = Some((x, y));
                    false
                } else {
                    true
                }
            });
            assert_eq!(ring_first(&g, cx, cy, w, h), want, "case {case}: grid {gw}x{gh}, area {w}x{h}, centre ({cx}, {cy})");
        }
    }

    /// A grid from rows of '#' / '.'.
    pub fn grid(rows: &[&str]) -> BitGrid {
        let h = rows.len() as u32;
        let w = rows[0].len() as u32;
        let mut g = BitGrid { w, h, data: vec![0; ((w * h + 7) / 8) as usize].into() };
        for (y, r) in rows.iter().enumerate() {
            for (x, c) in r.bytes().enumerate() {
                if c == b'#' {
                    set(&mut g, x as i32, y as i32);
                }
            }
        }
        g
    }

    /// Run 82 s: [`set_bits`] lists the bits a plain walk finds, and [`overlaps`] answers as the full walk, on random
    /// grids of the shipped and the Huge sizes (block and tile grids, both orders, odd sizes, short data).
    #[test]
    fn set_cell_walk_answers_as_the_full_walk() {
        let mut seed = 0x1234_5678u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 8
        };
        let sizes = [(40u32, 32u32), (200, 160), (80, 64), (400, 320), (13, 7), (7, 13), (3, 3)];
        for round in 0..600 {
            let mut mk = |rnd: &mut dyn FnMut() -> u32| {
                let (w, h) = sizes[rnd() as usize % sizes.len()];
                let n = ((w * h + 7) / 8) as usize;
                let n = if rnd() % 10 == 0 { n.saturating_sub(1 + rnd() as usize % 4) } else { n };
                let mut d = vec![0u8; n];
                let fill = rnd() % 4;
                for _ in 0..(rnd() % 6) * fill {
                    let i = rnd() as usize % (n * 8).max(1);
                    if let Some(b) = d.get_mut(i >> 3) {
                        *b |= 0x80 >> (i & 7);
                    }
                }
                BitGrid { w, h, data: d.into() }
            };
            let a = mk(&mut rnd);
            let b = mk(&mut rnd);
            let plain: Vec<usize> = (0..a.data.len() * 8).filter(|&i| a.data[i >> 3] & (0x80 >> (i & 7)) != 0).collect();
            assert_eq!(set_bits(&a.data).collect::<Vec<_>>(), plain, "round {round}");
            assert_eq!(overlaps(&a, &b), overlaps_full(&a, &b), "round {round}");
            assert_eq!(overlaps(&b, &a), overlaps_full(&b, &a), "round {round}");
        }
    }

    #[test]
    fn border_keeps_edges() {
        let g = grid(&["#####", "#####", "#####", "....."]);
        let b = border(&g);
        assert!(bit(&b, 0, 0) && bit(&b, 2, 0) && bit(&b, 1, 2));
        assert!(!bit(&b, 1, 1) && !bit(&b, 2, 1) && !bit(&b, 3, 1));
    }

    #[test]
    fn simple_cases() {
        let a = grid(&["#.......", "........", "........", "........"]);
        let b = grid(&["........", "........", "........", ".......#"]);
        assert_eq!(distance(&a, &b, true), 7);
        assert_eq!(distance(&a, &a, false), 0);
        let e = grid(&["........", "........", "........", "........"]);
        assert_eq!(distance(&a, &e, false), -1);
        assert_eq!(distance(&e, &a, false), -1);
    }
    /// Golden values: the original 0x413810 run in the emulator (EmuCall, `this` = grid a at 0x20000000, arg =
    /// grid b at 0x20010000, data at +0x100; docs/systems/net_worth.md).
    #[test]
    fn distance_golden() {
        let cases: [(&[&str], &[&str]); 7] = [
        // case 0
        (&[".###......", ".##.......", "###.......", "..........", "..........", "..........", "..........", ".........."], &["..........", "..........", "..........", "..........", "..........", "..........", "........#.", ".......#.."]),
        // case 1
        (&["..........", "..........", "..........", "..........", "#######...", "#######...", "#..##.....", "##..#....."], &["..........", "......#...", "......#.#.", "......###.", ".....#####", "......####", "..........", ".........."]),
        // case 2
        (&["..........", "....#.....", "....###...", "....#####.", "......###.", "...#####..", "...###....", ".####..##."], &["..........", "...#......", "........##", "..####.###", "..###..##.", "..........", "...###....", "...##....."]),
        // case 3
        (&[".......###", ".......###", ".......###", ".......###", "..........", "..........", "..........", ".........."], &["..........", "..........", "..........", "..........", "..........", "..........", "..........", ".........."]),
        // case 4
        (&["........................................", "........................................", "........................................", "...........#####........................", ".......##....###........................", "........###.............................", "....#...####............................", "....#...#####...........................", "....#..##.#.###.........................", "....#..####.###.........................", "....########............................", "....#####...............................", "...######...............................", "......#####.............................", "..........#.............................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................"], &["........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "...................................###..", ".........................#.#....##.#....", "............................##.######...", "............................#..#####....", "............................###....###..", "............................##.....###..", ".........................###.#####.#....", "..........................########......", "...........................##########...", "...........................#..######....", "..............................###.......", "..............................##........", "........................................", "........................................"]),
        // case 5
        (&["........................................", "...............................#........", "............................#..###......", "..............................######....", "..............................######....", "............................#.##.##..#..", "............................#....####...", "............................###.######..", "............................##########..", "...........................#...#...#....", "...........................##..##.......", "...........................##..###...#..", "...............................#.....##.", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................"], &["........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "....###.####....##......................", "....##.######...........................", "....####...######.......................", "....######.###..........................", "........#..###..........................", ".........##.#.##........................", ".........##.####........................", "........##....###.......................", "........#...#######.....................", "........###.....###.....................", ".....##.###.###.###.....................", ".....#####..###.###.....................", ".....#.#.##....####....................."]),
        // case 6
        (&["........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", ".....................##.................", "..............##.....##...##............", "..............#####....#######..........", "..............#........######...........", ".............###.........####...........", "...........######.......................", "............########....................", "..............######..##................", ".............########.####..............", ".................######....##...........", "...............###..###....##...........", "...............###.##...##..............", ".................###....#####...........", "............###....##....#..............", "...........###.....##...................", ".............##.....###.................", "...............#........................", "...........#..####.....#.#####..........", "...........##.......#..###..............", "...........##..........#................", "........................................", "........................................", "........................................", "........................................", "........................................"], &["........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "........................................", "..#####.................................", "..#####.................................", ".###....................................", ".#####.................................."]),
        ];
        let want = [5, 0, 0, -1, 11, 10, 13];
        for (k, ((a, b), w)) in cases.iter().zip(want).enumerate() {
            let (a, b) = (grid(a), grid(b));
            let d = distance(&a, &b, false);
            println!("case {k}: original {d}, true minimum {}", distance(&a, &b, true));
            assert_eq!(d, w, "case {k}");
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use formats::save::objects::BitGrid;

    /// The grid layout every plan, area and territory read depends on: bit (x, y) is cell `y · w + x`, byte
    /// `i >> 3`, mask `0x80 >> (i & 7)` (`BitGrid_get` 0x411D30 / `BitGrid_set` 0x411E80). `set_bits` (run 82 s, the
    /// fast walk of the plan code) must enumerate exactly the cells `bit` reports.
    #[test]
    fn every_layout_reader_agrees_on_the_bit_order() {
        let (w, h) = (13u32, 7u32);
        let mut g = BitGrid { w, h, data: vec![0u8; ((w * h + 7) / 8) as usize].into() };
        let cells = [(0, 0), (12, 0), (0, 6), (12, 6), (5, 3), (8, 0)];
        for &(x, y) in &cells {
            set(&mut g, x, y);
        }
        // the first cell is the most significant bit of byte 0; (8, 0) and (12, 0) are bits in byte 1
        assert_eq!(g.data[0] & 0x80, 0x80);
        assert_eq!(g.data[1] & 0x80, 0x80);
        // (5, 3) is cell 3 · 13 + 5 = 44: byte 5, bit 4
        assert_eq!(g.data[44 >> 3], 0x80 >> (44 & 7));
        let mut listed: Vec<(i32, i32)> = set_bits(&g.data).map(|i| ((i % w as usize) as i32, (i / w as usize) as i32)).collect();
        listed.sort();
        let mut want = cells.to_vec();
        want.sort();
        assert_eq!(listed, want);
        // and `bit` agrees with the bytes, inside and outside the grid
        for y in -1..=h as i32 {
            for x in -1..=w as i32 {
                assert_eq!(bit(&g, x, y), cells.contains(&(x, y)), "cell {x},{y}");
            }
        }
        // a grid with data shorter than w · h (a truncated file) reads clear, not a panic
        let short = BitGrid { w: 40, h: 40, data: vec![0xFFu8; 4].into() };
        assert!(bit(&short, 31, 0));
        assert!(!bit(&short, 32, 0));
        assert_eq!(set_bits(&short.data).count(), 32);
    }
}
