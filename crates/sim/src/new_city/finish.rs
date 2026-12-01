// SPDX-License-Identifier: GPL-3.0-or-later
//! The tile finishing pass at the end of `Economy_new`: **0x5382B0** (docs/systems/new_city.md, run 9).
//!
//! 1. Re-kinding (`rekind`): along the tram avenue columns (blocks 0x23 / 0x24 / bridge 0x25) and rows (0x22 / 0x24 /
//!    0x29) the street tiles of the neighbour blocks that face the avenue get new kinds, and so do the avenue's own
//!    edge tiles (kind setter 0x711AE0 = 3 look draws each).
//! 2. Pavement corners (kinds 4–7 / 0xC–0xF without flag `+0x2C & 0x10`) are replaced by `TileKind0B` objects
//!    (2 × 2 at crossings of four blocks, rows / columns along the avenues; `0x673F10` copies the tile, no draws, the
//!    street kind stays) — not modelled here (no draws, no kind change).
//! 3. **0x548E50** per block (rows outer, `+0x70/+0x71` = position first): street furniture (`TileSub` objects:
//!    lamps, hydrants, kerb pieces; 0x7113E0 = one draw), the block's random extras and one lane look
//!    ([`block_extras`]).
//!
//! Only the draws and the street kinds are modelled: the `TileSub` objects (sprite category `+0xC`, frame `+0xE`,
//! offsets `+8/+9`) are `TODO` for the world model; their frame values use the sprite table game `+0x940`.

use crate::rng::GameRng;

use super::RiverColumn;

/// One tile slot as 0x548E50 reads it: `None` = no street tile (another tile class: its `+0x29` reads 0, and its
/// kind virtual `+0x20` is not 0), `Some(k)` = a street tile (`TileKind0` / `TileKind0B`) of street kind `+0x29`.
pub type Slot = Option<u8>;

/// The river flags of 0x548E50 for block (x, y) from the river table game `+0x1398` (`[6, 7, 8, 9]` =
/// west column's span covers y, east column's span covers y, river row of this column just below, just above).
fn river_flags(river: &[RiverColumn], w: i32, x: i32, y: i32) -> [bool; 4] {
    let at = |c: i32| river.get(c as usize).copied().unwrap_or_default();
    let (mut b6, mut b7, mut b8, mut b9) = (false, false, false, false);
    let rc = at(x);
    let row = i32::from(rc.row);
    if (row - y).abs() == 1 {
        if row < y {
            b8 = true;
        } else {
            b9 = true;
        }
    } else {
        let r2 = row + i32::from(rc.step);
        if (r2 - y).abs() == 1 {
            if y <= r2 {
                b9 = true;
            } else {
                b8 = true;
            }
        }
    }
    let span = |c: RiverColumn| {
        let a = i32::from(c.row);
        let b = a + i32::from(c.step);
        (a.min(b), a.max(b))
    };
    if x < w - 1 {
        let (lo, hi) = span(at(x + 1));
        b7 = lo <= y && y <= hi;
    }
    if x != 0 {
        let (lo, hi) = span(at(x - 1));
        b6 = lo <= y && y <= hi;
    }
    [b6, b7, b8, b9]
}

/// One street-furniture object (`TileSub`, ctor 0x712580, 0x18 bytes) a builder puts on a street tile (tile virtual
/// `+0x30`, appended to the tile's list `+0x20`). Run 32 I.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Furn {
    /// `+0x0A` class byte: 1 kerb piece, 2 `0x7113E0` (lamp / hydrant), 3 the others.
    pub kind: u8,
    /// `+0x0C` sprite type (the sprite table game `+0x940`).
    pub cat: u16,
    /// The value `+0x0E` is taken from: `+0x0E = dir % n` and `+0x10 = (+0x0E + n / 2) % n`, n = the direction
    /// count of animation 0 of `cat` (`**(table + cat·0x10 + 4)`; [`Furn::dirs`]).
    pub dir: u32,
    /// `+8` / `+9`: the sub-tile position.
    pub sx: u8,
    pub sy: u8,
}

impl Furn {
    /// `dir` flag: `+0x0E` / `+0x10` are the fixed bytes 0..7 / 8..15 of `dir` (no `% n`).
    pub const FIXED: u32 = 0x8000_0000;

    /// The `dir` value of fixed `+0x0E` / `+0x10` bytes (the lot decorations 0x5487C0, the fences of 0x5394A0).
    pub fn fixed(e: u8, d2: u8) -> u32 {
        Self::FIXED | u32::from(e) | u32::from(d2) << 8
    }

    /// `+0x0E` and `+0x10` for a direction count `n` (0 = no sprite table: the emulator's skipped `% 0` gives 0).
    pub fn dirs(&self, n: u8) -> (u8, u8) {
        if self.dir & Self::FIXED != 0 {
            return (self.dir as u8, (self.dir >> 8) as u8);
        }
        if n == 0 {
            return (0, 0);
        }
        let d = (self.dir % u32::from(n)) as u8;
        (d, ((u32::from(d) + u32::from(n >> 1)) % u32::from(n)) as u8)
    }
}

/// 0x548E50 on one block, draws only ([`block_extras_with`] without the furniture).
#[allow(clippy::too_many_arguments)]
pub fn block_extras(
    rng: &mut GameRng,
    ty: u32,
    value: u8,
    x: i32,
    y: i32,
    tiles: &[Slot; 25],
    river: &[RiverColumn],
    w: i32,
    look: &mut dyn FnMut(&mut GameRng, i32),
) -> Option<(usize, i32)> {
    block_extras_with(rng, ty, value, x, y, tiles, river, w, look, &mut |_, _| {})
}

/// 0x548E50 on one block: `ty` = `+0x64`, `value` = `+0x68`, (x, y) its position, `tiles` its 25 slots (`tx·5 + ty`),
/// `look(rng, k)` = `Look_generate(look, 0, k, 2, 2, 0)` (the lane look at the end), `furn(slot, f)` = each street
/// furniture object in creation order (run 32 I, decompile `re/notes/decomp/FUN_00548e50.c`). Every branch below
/// names the decompile's flag.
#[allow(clippy::too_many_arguments)]
pub fn block_extras_with(
    rng: &mut GameRng,
    ty: u32,
    value: u8,
    x: i32,
    y: i32,
    tiles: &[Slot; 25],
    river: &[RiverColumn],
    w: i32,
    look: &mut dyn FnMut(&mut GameRng, i32),
    furn: &mut dyn FnMut(usize, Furn),
) -> Option<(usize, i32)> {
    let v = i32::from(value);
    let side = rng.next() & 1; // local_1c: kerb sprite 4 / 0x1E of the bVar14 pieces
    let kerb: u16 = if side == 0 { 4 } else { 0x1E };
    // bVar13 (types 4, 6–0xE) only picks the TileSub sprite 0x1A / 0x1B: no draw depends on it
    let b13 = matches!(ty, 4 | 6..=0xE);
    let river_block = matches!(ty, 0x13..=0x18); // bVar4
    let lot = matches!(ty, 0x19..=0x21 | 0x26 | 0x3E..=0x43 | 0x25); // bVar5
    let avenue = matches!(ty, 0x22..=0x25); // bVar15
    let [b6, b7, b8, b9] = if river_block { [false; 4] } else { river_flags(river, w, x, y) };
    let kind_at = |tx: usize, ty: usize| tiles[tx * 5 + ty].unwrap_or(0);
    let mut placed_b11 = false; // bVar12
    // the pavement extras' first spot (local_40 / local_34 high bytes): two draws, each `(r & 3) + 6` (low) or
    // `0x5A − (r & 3)` (high); `l13` the second spot's axis, `l19` / `l1a` its x / y direction
    let spot = |r: i32, low: bool| -> u8 { if low { (r & 3) as u8 + 6 } else { 0x5A - (r & 3) as u8 } };
    let two = |rng: &mut GameRng, low_a: bool, low_b: bool, l13: u8, l19: i8, l1a: i8| -> Pave {
        let a = spot(rng.next(), low_a);
        let b = spot(rng.next(), low_b);
        Pave { a, b, l13, l19, l1a }
    };
    // the inner switch of kinds 8–0xB at the middle position: which piece (`Mid`)
    let middle = |rng: &mut GameRng| -> Mid {
        let r = rng.next();
        if r % 5 < v / 0x33 {
            match rng.next() & 3 {
                0 | 1 => Mid::B16,
                2 => Mid::B11,
                _ => Mid::B14,
            }
        } else {
            match rng.next() & 7 {
                0 => Mid::None,
                1 => Mid::B16,
                2..=4 => Mid::B11,
                _ => Mid::B14,
            }
        }
    };
    if !lot {
        for row in 0..5usize {
            for col in 0..5usize {
                let Some(k) = tiles[col * 5 + row] else { continue };
                let slot = col * 5 + row;
                let mut b3: Option<Pave> = None; // the pavement extras
                let mut b10: Option<(u16, u32)> = None; // 0x7113E0, then sprite local_1e / direction local_14
                let mut b11: Option<(u8, u8, u32)> = None; // cat 3 at (cStack_45, local_18), direction local_17
                let mut b14: Option<(u8, u8, u32)> = None; // kerb at (local_12, local_11), direction local_1b
                let mut b16: Option<(u8, u8, u32)> = None; // cat 0x25 at (local_16, local_15), direction 3 − local_44
                match k {
                    0 | 1 => {
                        let lo = k == 0;
                        if row == 1 {
                            b3 = Some(two(rng, lo, true, 2, if lo { 1 } else { -1 }, 1)).filter(|_| !river_block);
                        } else if row == 3 {
                            b3 = Some(two(rng, lo, false, 0, if lo { 1 } else { -1 }, -1)).filter(|_| !river_block);
                        } else if row == 2 && river_block {
                            b10 = Some((0x1C, if lo { 2 } else { 0 }));
                        }
                    }
                    2 | 3 => {
                        let lo = k == 2;
                        if col == 1 {
                            b3 = Some(two(rng, true, lo, 1, 1, if lo { 1 } else { -1 })).filter(|_| !river_block);
                        } else if col == 3 {
                            b3 = Some(two(rng, false, lo, 3, -1, if lo { 1 } else { -1 })).filter(|_| !river_block);
                        } else if col == 2 && river_block {
                            b10 = Some((0x1C, if lo { 3 } else { 1 }));
                        }
                    }
                    4..=7 | 0xC..=0xF => {
                        let sprite = if value < 0x33 {
                            0x1D
                        } else if value < 0x66 {
                            if rng.next() & 1 != 0 { 0x1D } else { 0 }
                        } else if value < 0x99 {
                            0
                        } else if value < 0xCC {
                            if rng.next() & 1 == 0 { 0x1C } else { 0 }
                        } else {
                            0x1C
                        };
                        let d = if sprite == 0x1C {
                            rng.next() as u32 // frame % sprite frames
                        } else {
                            match k & 7 {
                                4 => 3,
                                5 => 0,
                                6 => 1,
                                _ => 2,
                            }
                        };
                        b10 = Some((sprite, d));
                    }
                    8..=0xB => {
                        // 8 / 9 along the rows (position = row), 10 / 0xB along the columns (position = col)
                        let pos = if k <= 9 { row } else { col };
                        // the kerb piece (bVar14: position, direction), the middle pieces bVar11 / bVar16 and the
                        // lamp direction (local_14) of this kind
                        let (kerb_at, kerb_dir, b11v, b16v, lamp): ((u8, u8), u32, (u8, u8, u32), (u8, u8, u32), u32) = match k {
                            8 => ((0x18, 0x30), 2, (0x18, 0x30, 3), (0x18, 0x30, 0), 1),
                            9 => ((0x48, 0x30), 0, (0x48, 0x30, 1), (0x48, 0x30, 2), 1),
                            0xA => ((0x30, 0x18), 1, (0x30, 0x18, 2), (0x30, 0x18, 3), 0),
                            _ => ((0x30, 0x48), 3, (0x30, 0x48, 0), (0x30, 0x48, 1), 0),
                        };
                        let kerb_here = Some((kerb_at.0, kerb_at.1, kerb_dir));
                        match pos {
                            0 | 4 => b14 = kerb_here.filter(|_| avenue),
                            1 | 3 => b14 = kerb_here,
                            _ => {
                                // both ends of the line hold the matching corner kinds: a random piece in the middle
                                let (ends, flag) = match k {
                                    8 => (kind_at(col, 0) == 0xC && kind_at(col, 4) == 0xF, b6),
                                    9 => (kind_at(col, 0) == 0xD && kind_at(col, 4) == 0xE, b7),
                                    0xA => (kind_at(0, row) == 0xE && kind_at(4, row) == 0xF, b8),
                                    _ => (kind_at(0, row) == 0xD && kind_at(4, row) == 0xC, b9),
                                };
                                if ends {
                                    match middle(rng) {
                                        Mid::B11 => b11 = Some(b11v),
                                        Mid::B14 => b14 = kerb_here,
                                        Mid::B16 => b16 = Some(b16v),
                                        Mid::None => {}
                                    }
                                } else if flag {
                                    b10 = Some((0x1C, lamp));
                                } else {
                                    b14 = kerb_here;
                                }
                            }
                        }
                    }
                    0x14 => {
                        // river bank tiles on the block edge: the pavement extras on positions 1 / 3, the river
                        // block's piece 0x25 on position 2
                        if col == 0 || col == 4 {
                            let lo = col == 4;
                            if row == 1 {
                                b3 = Some(two(rng, lo, true, 2, if lo { 1 } else { -1 }, 1)).filter(|_| !river_block);
                            } else if row == 3 {
                                b3 = Some(two(rng, lo, false, 0, if lo { 1 } else { -1 }, -1)).filter(|_| !river_block);
                            } else if row == 2 && river_block {
                                b16 = Some(if lo { (0x0C, 0x30, 2) } else { (0x54, 0x30, 0) });
                            }
                        } else if row == 0 || row == 4 {
                            let lo = row == 4;
                            if col == 1 {
                                b3 = Some(two(rng, true, lo, 1, 1, if lo { 1 } else { -1 })).filter(|_| !river_block);
                            } else if col == 3 {
                                b3 = Some(two(rng, false, lo, 3, -1, if lo { 1 } else { -1 })).filter(|_| !river_block);
                            } else if col == 2 && river_block {
                                b16 = Some(if lo { (0x30, 0x0C, 1) } else { (0x30, 0x54, 3) });
                            }
                        }
                    }
                    _ => {}
                }
                if let Some((cat, d)) = b10 {
                    // 0x7113E0: a type-2 piece placed by the tile's street kind (its own direction draw is
                    // overwritten by local_14 with sprite local_1e)
                    rng.next();
                    let (sx, sy) = match k {
                        0 | 8 => (0x24, 0x30),
                        1 | 9 => (0x3C, 0x30),
                        2 | 10 => (0x30, 0x24),
                        3 | 0xB => (0x30, 0x3C),
                        4 | 0xC => (0x24, 0x3C),
                        5 | 0xD => (0x3C, 0x3C),
                        6 | 0xE => (0x3C, 0x24),
                        7 | 0xF => (0x24, 0x24),
                        _ => (0x30, 0x30),
                    };
                    furn(slot, Furn { kind: 2, cat, dir: d, sx, sy });
                }
                if let Some((sx, sy, d)) = b11 {
                    if !placed_b11 {
                        placed_b11 = true;
                        furn(slot, Furn { kind: 3, cat: 3, dir: d, sx, sy });
                    }
                }
                if let Some(p) = b3 {
                    let r = rng.next();
                    if v / 0x33 < r % 5 {
                        let mut n = rng.next() % 3;
                        if n != 0 {
                            let mut xs = [p.a, p.a, 0];
                            let mut ys = [p.b, p.b, 0];
                            let off = rng.next() % 3 + 10;
                            if p.l13 & 1 == 0 {
                                ys[1] = (i32::from(p.b) + off * i32::from(p.l1a)) as u8;
                            } else {
                                xs[1] = (i32::from(p.a) + off * i32::from(p.l19)) as u8;
                            }
                            let mut m = 2;
                            while n != 0 {
                                let i = (rng.next() % m) as usize;
                                let cat = if rng.next() & 1 == 0 && b13 { 0x1B } else { 0x1A };
                                let d = rng.next() as u32;
                                furn(slot, Furn { kind: 3, cat, dir: d, sx: xs[i], sy: ys[i] });
                                m -= 1;
                                for j in i..m as usize {
                                    xs[j] = xs[j + 1];
                                    ys[j] = ys[j + 1];
                                }
                                n -= 1;
                            }
                        }
                    }
                }
                if let Some((sx, sy, d)) = b14 {
                    furn(slot, Furn { kind: 1, cat: kerb, dir: d, sx, sy });
                }
                if let Some((sx, sy, d)) = b16 {
                    furn(slot, Furn { kind: 3, cat: 0x25, dir: d, sx, sy });
                }
            }
        }
    }
    if !placed_b11 && !river_block && !lot && !avenue && rng.next() & 3 != 0 {
        // one TileSub on a random edge street tile (not 0x14): no further draws
        for _ in 0..1000 {
            let (tx, ty);
            if rng.next() & 1 == 0 {
                let a = rng.next();
                let b = loop {
                    let b = rng.next();
                    if b & 3 != 0 {
                        break b;
                    }
                };
                tx = (b & 3) as usize;
                ty = ((a & 1) * 4) as usize;
            } else {
                let a = rng.next();
                let b = loop {
                    let b = rng.next();
                    if b & 3 != 0 {
                        break b;
                    }
                };
                tx = ((a & 1) * 4) as usize;
                ty = (b & 3) as usize;
            }
            if let Some(k) = tiles[tx * 5 + ty].filter(|&k| k != 0x14) {
                // a cat-3 piece facing the street by the tile's kind
                let at = match k {
                    0 | 8 => Some((0x24, 0x30, 3)),
                    1 | 9 => Some((0x3C, 0x30, 1)),
                    2 | 10 => Some((0x30, 0x24, 2)),
                    3 | 0xB => Some((0x30, 0x3C, 0)),
                    _ => None,
                };
                if let Some((sx, sy, d)) = at {
                    furn(tx * 5 + ty, Furn { kind: 3, cat: 3, dir: d, sx, sy });
                }
                break;
            }
        }
    }
    let lanes = tiles.iter().filter(|s| **s == Some(0x36)).count();
    if lanes != 0 && rng.next() & 1 != 0 && ty != 0x25 {
        let tile = loop {
            let a = rng.next() % 5;
            let b = rng.next() % 5;
            let t = tiles[(a * 5 + b) as usize];
            if t != Some(0x36) {
                if t.is_none() {
                    break None;
                }
                continue;
            }
            break Some((a * 5 + b) as usize);
        };
        if let Some(slot) = tile {
            let r = rng.next() % (5 - v / 0x34);
            let even = |rng: &mut GameRng| rng.next() & 1 == 0;
            let idx = match r {
                0 => 0x30 + i32::from(even(rng)),
                1 => {
                    if even(rng) {
                        0x32
                    } else {
                        0x30 + i32::from(even(rng))
                    }
                }
                2 => {
                    if even(rng) {
                        0x32
                    } else {
                        0x33 + i32::from(even(rng))
                    }
                }
                3 => {
                    if rng.next() & 3 == 0 {
                        0x32
                    } else {
                        0x33 + i32::from(even(rng))
                    }
                }
                _ => 0x33 + i32::from(even(rng)),
            };
            look(rng, idx);
            // the lane tile's look: its +0x18 becomes record idx (category 0)
            return Some((slot, idx));
        }
    }
    None
}

/// The pavement extras' spots of one tile (0x548E50 `local_40`, `local_34`, `local_13`, `local_19`, `local_1a`).
#[derive(Clone, Copy)]
struct Pave {
    a: u8,
    b: u8,
    l13: u8,
    l19: i8,
    l1a: i8,
}

/// The middle piece of a kind-8..0xB line (0x548E50: bVar11 / bVar14 / bVar16 or nothing).
enum Mid {
    None,
    B11,
    B14,
    B16,
}

/// The block grid as 0x5382B0 reads it: per block (rows outer) its type `+0x64`, value `+0x68` and 25 slots.
pub struct Grid<'a> {
    pub w: i32,
    pub h: i32,
    pub types: &'a [u32],
    pub values: &'a [u8],
    pub tiles: &'a mut [[Slot; 25]],
}

/// The first half of 0x5382B0: re-kinding along the tram avenues (`cols` = game `+0x320 + 0x44·i`, `rows` =
/// `+0x430 + 0x44·i`). Every `Tile_set_street_kind` 0x711AE0(k) is `kind(rng, k)` (its look draws) and sets the
/// slot's kind. Per avenue column c, for every row: a column block (0x23 / 0x24) gives the facing street tiles of
/// the west / east neighbour (slots 20–24 / 0–4) kinds 0x14 / 0xB / 0xA and its own edge tiles 8 / 0xC / 0xF (west)
/// or 9 / 0xD / 0xE (east) by the neighbour tile's kind; on the map edge its own edge gets 0xC 8 8 8 0xF /
/// 0xD 9 9 9 0xE. A bridge (0x25): own edge 8 8 8 / 9 9 9 (rows 1–3), the corners by the neighbour's river type
/// (0x14 / 0x28, 0x17, 0x18 west; 0x14 / 0x28, 0x15, 0x16 east). Then per avenue row r, for every column: a row
/// block (0x22 / 0x24 / 0x29) does the same with the north / south neighbours (their rows 4 / 0; kinds 0x14 / 9 / 8
/// north, 0x14 / 8 / 9 south; own 10 / 0xE / 0xF north, 0xB / 0xC / 0xD south; a neighbour tile already 0x14 only
/// re-kinds the own tile).
pub fn rekind(rng: &mut GameRng, g: &mut Grid, cols: &[i32], rows: &[i32], kind: &mut dyn FnMut(&mut GameRng, i32)) {
    rekind_at(rng, g, cols, rows, kind, &mut |_, _| {})
}

/// [`rekind`], calling `at(block, slot)` after each 0x711AE0 (run 32 I: which tile each look is for).
pub fn rekind_at(
    rng: &mut GameRng,
    g: &mut Grid,
    cols: &[i32],
    rows: &[i32],
    kind: &mut dyn FnMut(&mut GameRng, i32),
    at: &mut dyn FnMut(usize, usize),
) {
    let (w, h) = (g.w, g.h);
    let mut set = |rng: &mut GameRng, tiles: &mut [[Slot; 25]], b: usize, s: usize, k: u8| {
        kind(rng, i32::from(k));
        at(b, s);
        // Tile_set_street_kind on a tile that is no street tile writes +0x29 too; such a tile keeps reading as "no
        // street" here. No end-state effect (run 48 E): on the emulator end maps nc15 seed 1, nc33c S2 / S6,
        // nc3 seed 6 no tile of kind != 0 has +0x29 != 0 (every value set here is nonzero)
        if tiles[b][s].is_some() {
            tiles[b][s] = Some(k);
        }
    };
    for &c in cols {
        for y in 0..h {
            let b = (y * w + c) as usize;
            match g.types[b] {
                0x23 | 0x24 => {
                    if c != 0 {
                        for i in 0..5 {
                            let (n, o) = match g.tiles[b - 1][20 + i] {
                                Some(0 | 8) => (0x14, 8),
                                Some(4 | 0xC) => (0xB, 0xC),
                                Some(7 | 0xF) => (0xA, 0xF),
                                _ => continue,
                            };
                            set(rng, g.tiles, b - 1, 20 + i, n);
                            set(rng, g.tiles, b, i, o);
                        }
                    } else {
                        for (s, k) in [(0, 0xC), (1, 8), (2, 8), (3, 8), (4, 0xF)] {
                            set(rng, g.tiles, b, s, k);
                        }
                    }
                    if c < w - 1 {
                        for i in 0..5 {
                            let (n, o) = match g.tiles[b + 1][i] {
                                Some(1 | 9) => (0x14, 9),
                                Some(5 | 0xD) => (0xB, 0xD),
                                Some(6 | 0xE) => (0xA, 0xE),
                                _ => continue,
                            };
                            set(rng, g.tiles, b + 1, i, n);
                            set(rng, g.tiles, b, 20 + i, o);
                        }
                    } else {
                        for (s, k) in [(20, 0xD), (21, 9), (22, 9), (23, 9), (24, 0xE)] {
                            set(rng, g.tiles, b, s, k);
                        }
                    }
                }
                0x25 => {
                    if c != 0 {
                        for s in 1..4 {
                            set(rng, g.tiles, b, s, 8);
                        }
                        match g.types[b - 1] {
                            0x14 | 0x28 => {
                                set(rng, g.tiles, b, 0, 0xC);
                                set(rng, g.tiles, b, 4, 0xF);
                            }
                            0x17 => {
                                set(rng, g.tiles, b - 1, 20, 0x14);
                                set(rng, g.tiles, b, 0, 8);
                                set(rng, g.tiles, b - 1, 24, 0xA);
                                set(rng, g.tiles, b, 4, 0xF);
                            }
                            0x18 => {
                                set(rng, g.tiles, b - 1, 20, 0xB);
                                set(rng, g.tiles, b, 0, 0xC);
                                set(rng, g.tiles, b - 1, 24, 0x14);
                                set(rng, g.tiles, b, 4, 8);
                            }
                            _ => {}
                        }
                    } else {
                        for (s, k) in [(0, 0xC), (1, 8), (2, 8), (3, 8), (4, 0xF)] {
                            set(rng, g.tiles, b, s, k);
                        }
                    }
                    if c < w - 1 {
                        for s in 21..24 {
                            set(rng, g.tiles, b, s, 9);
                        }
                        match g.types[b + 1] {
                            0x14 | 0x28 => {
                                set(rng, g.tiles, b, 20, 0xD);
                                set(rng, g.tiles, b, 24, 0xE);
                            }
                            0x15 => {
                                set(rng, g.tiles, b + 1, 0, 0xB);
                                set(rng, g.tiles, b, 20, 0xD);
                                set(rng, g.tiles, b + 1, 4, 0x14);
                                set(rng, g.tiles, b, 24, 9);
                            }
                            0x16 => {
                                set(rng, g.tiles, b + 1, 0, 0x14);
                                set(rng, g.tiles, b, 20, 9);
                                set(rng, g.tiles, b + 1, 4, 0xA);
                                set(rng, g.tiles, b, 24, 0xE);
                            }
                            _ => {}
                        }
                    } else {
                        for (s, k) in [(20, 0xD), (21, 9), (22, 9), (23, 9), (24, 0xE)] {
                            set(rng, g.tiles, b, s, k);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for &r in rows {
        for x in 0..w {
            let b = (r * w + x) as usize;
            if !matches!(g.types[b], 0x22 | 0x24 | 0x29) {
                continue;
            }
            if r != 0 {
                let nb = b - w as usize;
                for i in 0..5 {
                    let (n, o) = match g.tiles[nb][i * 5 + 4] {
                        Some(2 | 0xA) => (Some(0x14), 0xA),
                        Some(0x14) => (None, 0xA),
                        Some(6 | 0xE) => (Some(9), 0xE),
                        Some(7 | 0xF) => (Some(8), 0xF),
                        _ => continue,
                    };
                    if let Some(n) = n {
                        set(rng, g.tiles, nb, i * 5 + 4, n);
                    }
                    set(rng, g.tiles, b, i * 5, o);
                }
            } else {
                for (s, k) in [(0, 0xE), (5, 0xA), (10, 0xA), (15, 0xA), (20, 0xF)] {
                    set(rng, g.tiles, b, s, k);
                }
            }
            if r < h - 1 {
                let sb = b + w as usize;
                for i in 0..5 {
                    let (n, o) = match g.tiles[sb][i * 5] {
                        Some(3 | 0xB) => (Some(0x14), 0xB),
                        Some(0x14) => (None, 0xB),
                        Some(4 | 0xC) => (Some(8), 0xC),
                        Some(5 | 0xD) => (Some(9), 0xD),
                        _ => continue,
                    };
                    if let Some(n) = n {
                        set(rng, g.tiles, sb, i * 5, n);
                    }
                    set(rng, g.tiles, b, i * 5 + 4, o);
                }
            } else {
                for (s, k) in [(4, 0xD), (9, 0xB), (14, 0xB), (19, 0xB), (24, 0xC)] {
                    set(rng, g.tiles, b, s, k);
                }
            }
        }
    }
}

/// The whole of 0x5382B0 on the grid: [`rekind`], (the `TileKind0B` replacement: no draws, kinds kept), then
/// [`block_extras`] per block, rows outer.
pub fn finish(
    rng: &mut GameRng,
    g: &mut Grid,
    cols: &[i32],
    rows: &[i32],
    river: &[RiverColumn],
    kind: &mut dyn FnMut(&mut GameRng, i32),
) -> Vec<(usize, usize, i32)> {
    finish_with(rng, g, cols, rows, river, kind, &mut |_, _, _| {}, &mut |_, _| {})
}

/// [`finish`] with the street furniture of each block: `furn(block, slot, f)` ([`block_extras_with`]), and
/// `rekinded(block, slot)` after each re-kinding's `kind` call ([`rekind_at`]).
#[allow(clippy::too_many_arguments)]
pub fn finish_with(
    rng: &mut GameRng,
    g: &mut Grid,
    cols: &[i32],
    rows: &[i32],
    river: &[RiverColumn],
    kind: &mut dyn FnMut(&mut GameRng, i32),
    furn: &mut dyn FnMut(usize, usize, Furn),
    rekinded: &mut dyn FnMut(usize, usize),
) -> Vec<(usize, usize, i32)> {
    rekind_at(rng, g, cols, rows, kind, rekinded);
    let mut lanes = Vec::new();
    for y in 0..g.h {
        for x in 0..g.w {
            let b = (y * g.w + x) as usize;
            let tiles = g.tiles[b];
            if let Some((slot, idx)) = block_extras_with(rng, g.types[b], g.values[b], x, y, &tiles, river, g.w, kind, &mut |i, f| furn(b, i, f)) {
                lanes.push((b, slot, idx));
            }
        }
    }
    lanes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn river_flags_rows() {
        let mut r = vec![RiverColumn::default(); 3];
        r[1] = RiverColumn { diagonal: false, row: 10, step: 0 };
        assert_eq!(river_flags(&r, 3, 1, 11), [false, false, true, false]);
        assert_eq!(river_flags(&r, 3, 1, 9), [false, false, false, true]);
    }
}
