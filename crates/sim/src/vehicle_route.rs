// SPDX-License-Identifier: GPL-3.0-or-later
//! The road router of vehicles: `Vehicle_route` 0x5F2F60 and its helpers (docs/systems/vehicle_router.md).
//!
//! A route is a list of **way-points** appended to the vehicle's way-point queue (`+0x114`): straight runs
//! (kind 0, "drive along x / y in direction `dx` / `dy` until `pos`") and, between two runs that turn, a kind-1
//! "turn" way-point (`+8` = 0 / 1, the maneuver of VehicleScript.vs). Two searches make the runs:
//! - `route_main` 0x5F4E70: away from the river, a greedy forward walk ("drive towards the destination, turn
//!   where a probe says the road leads there");
//! - `route_slow` 0x5F6880: near the river (and across it, via the bridge point of `route_bridge` 0x5F26D0), a
//!   breadth-first search over the lanes of a box around both ends.
//!
//! Then `route_lanes` 0x5F3560 sets the sub-tile (lane) position of each run's end, `route_corners` 0x5F31E0
//! inserts the turn way-points. Every rule, limit and random draw is the original's (verified in the emulator on
//! the saved maps: `tools/routecase.py`, `crates/sim/tests/vehicle_route_saves.rs`).

use crate::behaviour::Pos;
use crate::map::{kind, Map};
use crate::path::Waypoint;
use crate::rng::GameRng;
use formats::save::game::GameState;

/// The map plus the game fields the router reads.
#[derive(Debug, Clone, Copy)]
pub struct RoadMap<'a> {
    pub map: &'a Map,
    /// Game `+0x320 + 0x44 i`: block columns of the four vertical tram avenues (chunk 2 `per_player[i][0]`); a Fan
    /// large city's further avenues (`City::avenues_more`, run 82 c) after them; unused entries [`NO_AVENUE`].
    pub avenue_cols: [i32; MAX_AVENUES],
    /// Game `+0x430 + 0x44 i`: block rows of the four horizontal tram avenues (`per_player[i][1]`), as the columns.
    pub avenue_rows: [i32; MAX_AVENUES],
    /// Game `+0x14D8`, `+0x14D9` (chunk 0): the first and last tile row of the river area (70 and 109 in the
    /// shipped maps). The router uses the breadth-first search for ends within 5 rows of it.
    /// Run 81 g: i32 (a Fan large city's river can lie past tile row 255; the save keeps the bytes).
    pub river_rows: (i32, i32),
}

/// Tram avenues (columns, and rows) the router keeps: the original's 4, a Fan large city's up to 8 (Huge: 6).
pub const MAX_AVENUES: usize = 8;
/// An unused avenue entry: a block far off the map (no tile column / row lies in it, no block equals it).
pub const NO_AVENUE: i32 = -0x10000;

/// The avenue table of [`RoadMap`] from the original four and a large city's further ones.
pub fn avenue_table(four: &[[u32; 2]; 4], more: &[[u32; 2]], k: usize) -> [i32; MAX_AVENUES] {
    std::array::from_fn(|i| match i {
        0..4 => four[i][k] as i32,
        _ => more.get(i - 4).map_or(NO_AVENUE, |p| p[k] as i32),
    })
}

/// Breadth-first node limit of `route_slow`: the node ring 0x7C5E58 holds 20 000 nodes; the read index wraps, the
/// write index does not (BUGS.md GR2: the original would overwrite its own counters).
pub const SLOW_NODES: usize = 20_000;
/// Step limit of `route_main` (one step = one tile looked at).
pub const MAIN_STEPS: i32 = 10_000;

impl<'a> RoadMap<'a> {
    pub fn new(map: &'a Map, g: &GameState) -> RoadMap<'a> {
        let t = &g.city.per_player;
        RoadMap {
            map,
            avenue_cols: avenue_table(t, &g.city.avenues_more, 0),
            avenue_rows: avenue_table(t, &g.city.avenues_more, 1),
            river_rows: (i32::from(g.chunk0.g_14d8), i32::from(g.chunk0.g_14d9)),
        }
    }

    /// Tile column `x` lies in a vertical tram avenue block column.
    pub fn in_avenue_col(&self, x: i32) -> bool {
        self.avenue_cols.iter().any(|&c| c * 5 <= x && x <= c * 5 + 4)
    }
    /// Tile row `y` lies in a horizontal tram avenue block row.
    pub fn in_avenue_row(&self, y: i32) -> bool {
        self.avenue_rows.iter().any(|&r| r * 5 <= y && y <= r * 5 + 4)
    }

    /// Run 82 t: [`RoadMap::street`]'s street kind only ([`Map::street_kind_of`], from the compact copy).
    #[inline]
    fn street_kind(&self, x: i32, y: i32) -> Option<u8> {
        self.map.street_kind_of(x, y)
    }

    fn street(&self, x: i32, y: i32) -> Option<&crate::map::Tile> {
        self.map.tile(x, y).filter(|t| t.kind == kind::STREET)
    }

    pub fn side(&self, p: Pos) -> i8 {
        self.map.side(p.x, p.y)
    }
}

fn sign(v: i32) -> i32 {
    v.signum()
}

/// `Vehicle_at_dest` 0x5F5BE0(cur, dest): `cur` is on the destination tile (then `cur` becomes `dest`, sub-tile
/// position included), or on the neighbouring tile of the same road — kerb kinds 0/8 ↔ 1/9 side by side along x,
/// 2/10 ↔ 3/11 along y — when neither tile lies in a tram avenue row or column.
pub fn at_dest(r: &RoadMap, cur: &mut Pos, dest: Pos) -> bool {
    let (cx, cy, dx, dy) = (i32::from(cur.x), i32::from(cur.y), i32::from(dest.x), i32::from(dest.y));
    let neighbour = if dx == cx {
        if dy == cy {
            *cur = dest;
            return true;
        }
        (cy - dy).abs() == 1
    } else {
        false
    };
    if !neighbour && (dy != cy || (cx - dx).abs() != 1) {
        return false;
    }
    if r.in_avenue_col(cx) || r.in_avenue_row(cy) || r.in_avenue_col(dx) || r.in_avenue_row(dy) {
        return false;
    }
    let (Some(a), Some(b)) = (r.street_kind(cx, cy), r.street_kind(dx, dy)) else {
        return false;
    };
    match a {
        0 | 8 => matches!(b, 1 | 9),
        1 | 9 => matches!(b, 0 | 8),
        2 | 10 => matches!(b, 3 | 11),
        3 | 11 => matches!(b, 2 | 10),
        _ => false,
    }
}

/// `Vehicle_blocked` 0x5F4CB0(p, run direction (`wdx`, `wdy`), probe direction (`pdx`, `pdy`)): no road here — no
/// street tile, no road bit (`+0x28` bit 1) — or one of the dead-end kinds 0x10–0x13 facing the run.
pub fn blocked(r: &RoadMap, p: Pos, wdx: i8, wdy: i8, pdx: i32, pdy: i32) -> bool {
    let Some(t) = r.street(p.x.into(), p.y.into()) else {
        return true;
    };
    if t.flags28 & 2 == 0 {
        return true;
    }
    let k = t.street_kind;
    let dead = if wdx == 0 {
        match (wdy < 1, pdx < 1) {
            (true, true) => 0x13,
            (true, false) => 0x12,
            (false, true) => 0x10,
            (false, false) => 0x11,
        }
    } else if wdx < 1 {
        if pdy < 1 { 0x13 } else { 0x10 }
    } else if pdy < 1 {
        0x12
    } else {
        0x11
    };
    k == dead
}

/// `Vehicle_near_river` 0x5F4DC0(p): the tile row lies within the river's block rows of its column (one tile wider
/// on a side where a horizontal tram avenue runs right next to the river).
pub fn near_river(r: &RoadMap, p: Pos) -> bool {
    let b = r.map.band(p.x);
    let v = ((b.value & 0xFE) >> 1) as i32;
    let w = i32::from(b.step) + v;
    let (lo, hi) = if w < v { (w, v) } else { (v, w) };
    let top = lo * 5 - r.avenue_rows.iter().any(|&a| a - lo == -1) as i32;
    let bot = if r.avenue_rows.iter().any(|&a| a - hi == 1) { hi * 5 + 5 } else { hi * 5 + 4 };
    let y = i32::from(p.y);
    top <= y && y <= bot
}

/// `Vehicle_probe` 0x5F46C0(start, dest, dx, dy, flag): does the road from `start` lead on in direction (`dx`,
/// `dy`) (exactly one of them non-zero)? Reads the street kinds of the lane: on the start tile a kerb kind facing
/// the direction lets the probe go on, a corner kind there gives 1 at once when met later; avenue lanes
/// (0x25 / 0x26 / 0x36 / 0x37) carry the probe along until the destination tile; with `flag` 0 the probe ignores
/// the road on the river (side 0). Result 0 / 1.
pub fn probe(r: &RoadMap, start: Pos, dest: Pos, dx: i32, dy: i32, flag: i32) -> i32 {
    // the port's 200 × 160 bound; a Fan large city's own size (`Map::rule_size`, run 81 c)
    let rsize = r.map.rule_size();
    if (dx != 0 && dy != 0) || dx == dy {
        return 0;
    }
    let (sx, sy, tx, ty) = (i32::from(start.x), i32::from(start.y), i32::from(dest.x), i32::from(dest.y));
    let (mut x, mut y) = (sx, sy);
    let mut result = 0;
    let mut first = true;
    loop {
        let mut go = false;
        let mut avenue = false;
        let Some(t) = r.street(x, y) else {
            return 0;
        };
        let at = x == tx && y == ty;
        let road = !(flag == 0 && r.map.side(x as i16, y as i16) == 0) && t.flags28 & 2 != 0;
        if road {
            // 0: nothing; 1: go on when first (else nothing); 2: go on when first, else result 1; 3: avenue lane
            let k = t.street_kind;
            let class = if dx == 0 {
                if dy < 1 {
                    match k {
                        1 | 5 | 6 | 9 | 0xD | 0xE => 2,
                        3 | 0xB | 0x11 => 1,
                        0x12 => 4,
                        0x25 | 0x36 => 3,
                        _ => 0,
                    }
                } else {
                    match k {
                        0 | 4 | 7 | 8 | 0xC | 0xF => 2,
                        2 | 0xA | 0x13 => 1,
                        0x10 => 4,
                        0x25 | 0x36 => 3,
                        _ => 0,
                    }
                }
            } else if dx < 1 {
                match k {
                    1 | 9 | 0x12 => 1,
                    2 | 6 | 7 | 0xA | 0xE | 0xF => 2,
                    0x13 => 5,
                    0x26 | 0x36 | 0x37 => 3,
                    _ => 0,
                }
            } else {
                match k {
                    0 | 8 | 0x10 => 1,
                    3 | 4 | 5 | 0xB | 0xC | 0xD => 2,
                    0x11 => 6,
                    0x26 | 0x36 | 0x37 => 3,
                    _ => 0,
                }
            };
            match class {
                1 => go = first,
                2 => {
                    if first {
                        go = true;
                    } else {
                        result = 1;
                    }
                }
                3 => {
                    avenue = true;
                    if !at {
                        go = true;
                    } else {
                        result = 1;
                    }
                }
                // inner corners: met later on the dest row (4) / column (5, 6) on the right side
                4 => {
                    if !first && ty == sy && sx < tx {
                        result = 1;
                    }
                }
                5 => {
                    if !first && sx == tx && sy < ty {
                        result = 1;
                    }
                }
                6 => {
                    if !first && sx == tx && ty < sy {
                        result = 1;
                    }
                }
                _ => {}
            }
        }
        x = i32::from((x + dx) as i16);
        y = i32::from((y + dy) as i16);
        if !rsize.contains_tile(x, y) {
            go = false;
        }
        first = false;
        if !go {
            if avenue && result != 0 {
                if dx == 0 {
                    let m = x % 5;
                    if dy < 1 {
                        if m < 2 {
                            result = 0;
                        }
                    } else if m > 2 {
                        return 0;
                    }
                } else {
                    let m = y % 5;
                    if dx < 1 {
                        if m > 2 {
                            return 0;
                        }
                    } else if m < 2 {
                        return 0;
                    }
                }
            }
            return result;
        }
    }
}

/// Appends `w` to the queue unless the tail is a way-point of the same tile and direction (the original then
/// returns `w` to the pool and goes on from the tail). Returns the index of the way-point the search goes on from.
fn push_dedupe(q: &mut Vec<Waypoint>, w: Waypoint) -> usize {
    if let Some(t) = q.last() {
        if t.pos.x == w.pos.x && t.pos.y == w.pos.y && t.dx == w.dx && t.dy == w.dy {
            return q.len() - 1;
        }
    }
    q.push(w);
    q.len() - 1
}

fn straight(pos: Pos, dx: i8, dy: i8) -> Waypoint {
    Waypoint { kind: 0, pos, b8: 0, b9: 0, dx, dy }
}

const OFF_MAP: Pos = Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 };

/// `Vehicle_route_main` 0x5F4E70(queue; from, to, kind, kdx, kdy): the forward search away from the river.
/// Appends straight way-points; the last one (reaching `to`, which becomes the reached position) gets `kind`.
/// Returns 1 when the destination was reached, 0 after 10 000 steps. No random numbers.
pub fn route_main(r: &RoadMap, q: &mut Vec<Waypoint>, from: Pos, to: &mut Pos, kind: u8, kdx: i8, kdy: i8) -> i32 {
    let free_side = r.side(*to) == 0 || r.side(from) == 0;
    let mut steps = 0;
    let mut run = 0;
    let mut reversals = 0;
    let mut w = straight(from, 0, 0);
    let mut sdx = sign(i32::from((to.x).wrapping_sub(from.x)));
    let sdy = sign(i32::from((to.y).wrapping_sub(from.y)));
    let (mut pdx, mut pdy): (i32, i32);
    let fx = i32::from(from.x);
    let on_avenue_col = |r: &RoadMap| near_river(r, from) && r.in_avenue_col(fx);
    let tail_kind = q.last().map(|t| t.kind);
    if kdx == 0 && kdy == 0 && tail_kind.map_or(true, |k| k != 0) {
        if on_avenue_col(r) && sdx != 0 {
            w.dx = 0;
            w.dy = if fx % 5 > 1 { -1 } else { 1 };
            pdx = 0;
            pdy = sdy;
        } else if sdx == 0 || on_avenue_col(r) {
            // (on the avenue column with sdx == 0 lands here too)
            if sdy == 0 {
                return 1;
            }
            if probe(r, from, *to, 0, sdy, 1) != 0 {
                w.dy = sdy as i8;
                pdy = 0;
                pdx = sdx;
            } else if probe(r, from, *to, 0, -sdy, 1) != 0 {
                w.dy = -sdy as i8;
                pdy = 0;
                pdx = sdx;
            } else {
                w.dx = if probe(r, from, *to, 1, 0, 1) != 0 { 1 } else { -1 };
                pdx = 0;
                pdy = i32::from(r.side(from));
            }
        } else if probe(r, from, *to, sdx, 0, 1) != 0 {
            w.dx = sdx as i8;
            pdx = 0;
            pdy = sdy;
        } else if sdy == 0 {
            if probe(r, from, *to, -sdx, 0, 1) != 0 {
                w.dx = -sdx as i8;
                pdx = 0;
                pdy = i32::from(r.side(from));
            } else {
                w.dy = if probe(r, from, *to, 0, 1, 1) != 0 { 1 } else { -1 };
                pdy = 0;
                pdx = sdx;
            }
        } else if probe(r, from, *to, 0, sdy, 1) != 0 {
            w.dy = sdy as i8;
            pdy = 0;
            pdx = sdx;
        } else if probe(r, from, *to, -sdx, 0, 1) != 0 {
            w.dx = -sdx as i8;
            pdx = 0;
            pdy = i32::from(r.side(from));
        } else {
            w.dy = -sdy as i8;
            pdy = 0;
            pdx = sdx;
        }
    } else {
        let (mut ddx, mut ddy) = (kdx, kdy);
        if kdx == 0 && kdy == 0 {
            let tail = *q.last().unwrap();
            if on_avenue_col(r) && sdx != 0 {
                ddx = 0;
                ddy = if fx % 5 > 1 { -1 } else { 1 };
            } else if sdx == 0 || on_avenue_col(r) {
                ddx = 0;
                ddy = sdy as i8;
            } else {
                ddx = tail.dx;
                ddy = tail.dy;
            }
        }
        if ddx == 0 {
            pdy = 0;
            w.dy = ddy;
            w.dx = 0;
            pdx = sdx;
        } else {
            w.dx = ddx;
            w.dy = 0;
            pdx = 0;
            pdy = sdy;
        }
    }

    let mut done = false;
    while !done {
        let mut prev2: Option<Pos> = None;
        let mut prev1: Option<Pos> = None;
        let mut cur = w.pos;
        let mut turn = false;
        let mut stop = false;
        let mut give_up = false;
        let mut retry = false;
        if from.x == cur.x && from.y == cur.y {
            run = if near_river(r, from) && r.in_avenue_col(fx) { 0 } else { 1 };
        }
        loop {
            if stop || done {
                break;
            }
            if steps > MAIN_STEPS {
                return 0;
            }
            steps += 1;
            if !at_dest(r, &mut cur, *to) {
                let (cx, cy) = (i32::from(cur.x), i32::from(cur.y));
                if cx >= 0 && cx < r.map.blocks_w * 5 && cy >= 0 && cy < r.map.blocks_h * 5 && (free_side || r.side(cur) != 0) {
                    if probe(r, cur, *to, pdx, pdy, 1) == 0 || run < 2 {
                        stop = blocked(r, cur, w.dx, w.dy, pdx, pdy);
                    } else if prev1.is_none_or(|p1| {
                        (w.dx == 0 || i32::from(w.dx) + i32::from(p1.x) != cx || to.x == cur.x)
                            && (w.dy == 0 || i32::from(w.dy) + i32::from(p1.y) != cy || to.y == cur.y)
                    }) {
                        prev2 = prev1;
                        prev1 = Some(cur);
                        let d = if w.dx != 0 {
                            i32::from(to.x.wrapping_sub(cur.x))
                        } else if w.dy != 0 {
                            i32::from(to.y.wrapping_sub(cur.y))
                        } else {
                            0
                        };
                        sdx = sign(i32::from(d as i16));
                        if sdx != i32::from(w.dx) + i32::from(w.dy) && sdx != 0 {
                            turn = true;
                        }
                    }
                } else {
                    stop = true;
                }
            } else {
                *to = cur;
                done = true;
            }
            cur.x = cur.x.wrapping_add(i16::from(w.dx));
            cur.y = cur.y.wrapping_add(i16::from(w.dy));
            run += 1;
            if turn {
                break;
            }
        }
        run = 0;
        if done {
            w.kind = kind;
            w.pos = *to;
            push_dedupe(q, w);
            break;
        }
        // the way-point the next run starts from: w itself, or the tail when w was a duplicate of it
        let base: Waypoint;
        if turn {
            w.pos = if sdx == 0 || prev2.is_none() { prev1.unwrap() } else { prev2.unwrap() };
            let i = push_dedupe(q, w);
            base = q[i];
        } else {
            // stopped (stop is set)
            if prev1.is_none() {
                if pdx == 0 && pdy == 0 {
                    if w.dx == 0 {
                        pdx = if w.dy < 1 { 1 } else { -1 };
                    } else {
                        pdy = i32::from(r.side(w.pos));
                    }
                } else if reversals < 2 {
                    pdx = -pdx;
                    reversals += 1;
                    pdy = -pdy;
                } else {
                    give_up = true;
                }
                retry = true;
                base = w;
            } else {
                w.pos = prev1.unwrap();
                let i = push_dedupe(q, w);
                base = q[i];
            }
        }
        if give_up {
            run = 1;
            continue;
        }
        if retry {
            continue;
        }
        let mut n = straight(base.pos, 0, 0);
        let sx = sign(i32::from(to.x.wrapping_sub(n.pos.x)));
        let sy = sign(i32::from(to.y.wrapping_sub(n.pos.y)));
        if base.dx == 0 {
            n.dy = 0;
            n.dx = pdx as i8;
            pdx = 0;
            pdy = sy;
        } else {
            n.dx = 0;
            n.dy = pdy as i8;
            pdy = 0;
            pdx = sx;
        }
        reversals = if pdx == 0 && pdy == 0 { 0 } else { 1 };
        w = n;
    }
    1
}

/// The visited grids of [`route_slow`] (4 flags per tile of the rule size): one per thread, reused (run 82 c,
/// docs/fan_large_city.md "Performance budget": the original's search allocates and clears a whole-map grid per call,
/// 128 KB at 40 × 32, 512 KB at Huge). Only the cells a search set are cleared afterwards (on drop, so also after an
/// early return); the search sees a clear grid each time, as before.
struct VisitGrid(GridCells);

/// The storage of a [`VisitGrid`] (no `Drop` of its own).
struct GridCells {
    cells: Vec<[bool; 4]>,
    touched: Vec<u32>,
}

thread_local! {
    static VISIT_GRID: std::cell::RefCell<Option<GridCells>> = const { std::cell::RefCell::new(None) };
}

impl VisitGrid {
    fn take(n: usize) -> VisitGrid {
        let mut g = VISIT_GRID.with(|v| v.borrow_mut().take()).unwrap_or(GridCells { cells: Vec::new(), touched: Vec::new() });
        if g.cells.len() != n {
            g.cells.clear();
            g.cells.resize(n, [false; 4]);
            g.touched.clear();
        }
        VisitGrid(g)
    }
}

impl std::ops::Index<usize> for VisitGrid {
    type Output = [bool; 4];
    fn index(&self, i: usize) -> &[bool; 4] {
        &self.0.cells[i]
    }
}

impl std::ops::IndexMut<usize> for VisitGrid {
    fn index_mut(&mut self, i: usize) -> &mut [bool; 4] {
        self.0.touched.push(i as u32);
        &mut self.0.cells[i]
    }
}

impl Drop for VisitGrid {
    fn drop(&mut self) {
        let mut g = std::mem::replace(&mut self.0, GridCells { cells: Vec::new(), touched: Vec::new() });
        for &i in &g.touched {
            g.cells[i as usize] = [false; 4];
        }
        g.touched.clear();
        // (at thread exit the slot may be gone: then the grid is simply freed)
        let _ = VISIT_GRID.try_with(|v| *v.borrow_mut() = Some(g));
    }
}

/// `Vehicle_route_slow` 0x5F6880(queue; from, to, &dx, &dy, wide): breadth-first search over the lanes of the box
/// `from`..`to` ± 25 tiles (stretched to the river area rows `river_rows` ± 5 on the sides where an end lies). A
/// node is a lane run: (tile, direction); runs turn only where the lane layout allows (block edges, avenue lanes);
/// each tile may be entered twice per axis. The path is inserted after the queue's old tail as straight
/// way-points; `dir` becomes the direction of the last run. When no path is found the search runs again with every
/// turn allowed on the first step (`wide`); `None` when that fails too (the original loops for ever, BUGS.md
/// GR1) or the node ring overflows (GR2). No random numbers.
pub fn route_slow(r: &RoadMap, q: &mut Vec<Waypoint>, from: Pos, to: Pos, dir: &mut (i8, i8), wide: bool) -> Option<()> {
    let rsize = r.map.rule_size();
    let mut wide = wide;
    // Fan large city (run 82 p): the ring grows with the map (× 4 on Huge). A long trip across a Huge city (the
    // police answering a crime far away, a trip to a bridge) needs more than 20 000 nodes; at the original's ring the
    // search gave up (GR2's `None`), the car kept its old plan and searched again at its next tick: 0.75 runaway
    // searches of 20 000 nodes per tick in a week-24 Huge game, 0.74 ms of its 2.5 ms per tick. 20 000 on every
    // city of the original size (Legacy unchanged).
    let cap = SLOW_NODES * (rsize.tile_count() / crate::map_size::MapSize::ORIGINAL.tile_count()).max(1);
    let (fx, fy, tx, ty) = (i32::from(from.x), i32::from(from.y), i32::from(to.x), i32::from(to.y));
    let mut tries = 0;
    loop {
        tries += 1;
        if tries > 2 {
            return None;
        }
        let x0 = fx.min(tx) - 25;
        let x1 = fx.max(tx) + 25;
        let mut y0 = fy.min(ty) - 25;
        let mut y1 = fy.max(ty) + 25;
        let (sf, st) = (r.side(from), r.side(to));
        if sf == 1 || st == 1 {
            let v = r.river_rows.1 + 5;
            if v > y1 {
                y1 = v;
            }
        }
        if sf == -1 || st == -1 {
            let v = r.river_rows.0 - 5;
            if y0 > v {
                y0 = v;
            }
        }
        // nodes: x, y, parent, dx, dy
        let mut nodes: Vec<(i16, i16, Option<usize>, i8, i8)> = Vec::with_capacity(4096);
        // grids: [vertical once, vertical twice, horizontal once, horizontal twice]
        let mut grid = VisitGrid::take(rsize.tile_count());
        let gi = |x: i32, y: i32| (y * rsize.tiles_w() as i32 + x) as usize;
        let mark = |grid: &mut VisitGrid, x: i32, y: i32, dx: i8, dy: i8| {
            if !rsize.contains_tile(x, y) {
                return;
            }
            let g = &mut grid[gi(x, y)];
            if dx == 0 {
                if dy != 0 {
                    if g[0] {
                        g[1] = true;
                    } else {
                        g[0] = true;
                    }
                }
            } else if g[2] {
                g[3] = true;
            } else {
                g[2] = true;
            }
        };
        let push = |nodes: &mut Vec<(i16, i16, Option<usize>, i8, i8)>, n| -> Option<()> {
            if nodes.len() >= cap {
                return None;
            }
            nodes.push(n);
            Some(())
        };
        // the search position keeps the sub-tile (0x30, 0x30) of Pos_ctor until the destination tile copies its own
        let sub = (0x30i8, 0x30i8);
        push(&mut nodes, (from.x, from.y, None, dir.0, dir.1))?;
        mark(&mut grid, fx, fy, dir.0, dir.1);
        let seed = if dir.0 == 0 {
            if dir.1 < 0 && from.sy == 0x48 {
                Some((1, 0))
            } else if dir.1 > 0 && from.sy == 0x18 {
                Some((-1, 0))
            } else {
                None
            }
        } else if dir.0 < 0 && from.sx == 0x48 {
            Some((0, -1))
        } else if dir.0 > 0 && from.sx == 0x18 {
            Some((0, 1))
        } else {
            None
        };
        if let Some((a, b)) = seed {
            push(&mut nodes, (from.x, from.y, Some(0), a, b))?;
            mark(&mut grid, fx, fy, a, b);
        }
        let mut head = 0usize;
        let mut first_node = true;
        let mut found: Option<(usize, Pos)> = None;
        while head < nodes.len() {
            let ni = head;
            head += 1;
            let (nx, ny, _, ndx, ndy) = nodes[ni];
            if ndx == 0 && ndy == 0 {
                // a node without direction never leaves its tile: the original loops for ever (BUGS.md GR3)
                return None;
            }
            let mut p = Pos { x: nx, y: ny, sx: sub.0, sy: sub.1 };
            let mut allow = first_node && wide;
            first_node = false;
            loop {
                p.x = p.x.wrapping_add(i16::from(ndx));
                p.y = p.y.wrapping_add(i16::from(ndy));
                let (x, y) = (i32::from(p.x), i32::from(p.y));
                if !rsize.contains_tile(x, y) {
                    break;
                }
                if x < x0 || x >= x1 || y < y0 || y >= y1 {
                    break;
                }
                if at_dest(r, &mut p, to) {
                    found = Some((ni, p));
                    break;
                }
                let g = grid[gi(x, y)];
                let visited = if ndx == 0 { ndy != 0 && g[0] && g[1] } else { g[3] && g[2] };
                if visited {
                    break;
                }
                mark(&mut grid, x, y, ndx, ndy);
                let blocked = match r.street_kind(x, y) {
                    None => true,
                    Some(k) => k == 0x14 || k == 0x29 || k > 0x37,
                };
                if blocked {
                    break;
                }
                let (bx, by) = (x % 5, y % 5);
                let add = |nodes: &mut Vec<_>, grid: &mut VisitGrid, a: i8, b: i8| -> Option<()> {
                    push(nodes, (p.x, p.y, Some(ni), a, b))?;
                    mark(grid, x, y, a, b);
                    Some(())
                };
                if ndx == 0 {
                    if r.in_avenue_row(y) {
                        if by < 2 {
                            if allow || ndy == 1 {
                                add(&mut nodes, &mut grid, -1, 0)?;
                            }
                        } else if by > 2 && (allow || ndy == -1) {
                            add(&mut nodes, &mut grid, 1, 0)?;
                        }
                    } else if by == 0 {
                        if allow || ndy == -1 {
                            add(&mut nodes, &mut grid, 1, 0)?;
                        }
                    } else if by == 4 && (allow || ndy == 1) {
                        add(&mut nodes, &mut grid, -1, 0)?;
                    }
                } else if r.in_avenue_col(x) {
                    if bx < 2 {
                        if allow || ndx == 1 {
                            add(&mut nodes, &mut grid, 0, 1)?;
                        }
                    } else if bx > 2 && (allow || ndx == -1) {
                        add(&mut nodes, &mut grid, 0, -1)?;
                    }
                } else if bx == 0 {
                    if allow || ndx == -1 {
                        add(&mut nodes, &mut grid, 0, -1)?;
                    }
                } else if bx == 4 && (allow || ndx == 1) {
                    add(&mut nodes, &mut grid, 0, 1)?;
                }
                allow = true;
            }
            if found.is_some() {
                break;
            }
        }
        let Some((mut ni, mut p)) = found else {
            wide = true;
            continue;
        };
        let at = q.len();
        let mut last: Option<(i8, i8)> = None;
        loop {
            let (nx, ny, parent, ndx, ndy) = nodes[ni];
            if last.is_none() {
                *dir = (ndx, ndy);
            }
            if last != Some((ndx, ndy)) {
                q.insert(at, straight(p, ndx, ndy));
                last = Some((ndx, ndy));
            }
            p.x = nx;
            p.y = ny;
            match parent {
                Some(pi) => ni = pi,
                None => break,
            }
        }
        return Some(());
    }
}

/// `Vehicle_route_bridge` 0x5F26D0(from, to): the point where the route crosses the river — on the vertical tram
/// avenue (the bridges carry them) nearest to `from`'s block column (searched west, then east; of the two the one
/// with the smaller |col − to col| + |col − from col|, ties to the west one), in the middle row of the river
/// block; x on the avenue's lane for the direction (`5c + 1` southwards, `5c + 3` northwards) unless an end
/// already stands on the right lane of that column. `None`: no avenue.
pub fn route_bridge(r: &RoadMap, from: Pos, to: Pos) -> Option<Pos> {
    let fc = i32::from(from.x / 5);
    let rem = i32::from(from.x % 5);
    let tc = i32::from(to.x / 5);
    let is_col = |c: i32| r.avenue_cols.contains(&c);
    let (mut a, mut b) = (-1, -1);
    if is_col(fc) {
        a = fc;
        b = fc;
    } else {
        for (dir, west) in [(-1, true), (1, false)] {
            let mut c = fc;
            loop {
                c = i32::from((c + dir) as i16);
                if is_col(c) {
                    if west {
                        a = c;
                    } else {
                        b = c;
                    }
                    break;
                }
                if !(c >= 0 && c < r.map.blocks_w) {
                    break;
                }
            }
        }
    }
    let k = if a < 0 {
        if b < 0 {
            return None;
        }
        b
    } else if b >= 0 && (b - tc).abs() + (b - fc).abs() < (a - tc).abs() + (a - fc).abs() {
        b
    } else {
        a
    };
    let mut out = OFF_MAP;
    out.sy = 0x30;
    out.y = (((r.map.bands[k as usize].value >> 1) & 0x7F) * 5 + 2) as i16;
    let (sf, st) = (r.side(from), r.side(to));
    if fc == k {
        out.x = from.x;
        if (sf < 0 && rem < 2) || (sf > 0 && rem > 2) {
            return Some(out);
        }
    }
    if tc == k {
        out.x = to.x;
        let tr = i32::from(to.x % 5);
        if (st < 0 && tr > 2) || (st > 0 && tr < 2) {
            return Some(out);
        }
    }
    let south = sf < 1 && (sf < 0 || st > 0 || (st >= 0 && rem >= 2 && (rem != 2 || from.sx > 0x2F)));
    out.x = (k * 5 + if south { 1 } else { 3 }) as i16;
    out.sx = 0x30;
    Some(out)
}

/// `Vehicle_route_lanes` 0x5F3560(from): from the first straight way-point on, the sub-tile (lane) position of
/// every way-point — kept across the run from the previous one, set on the turn axis by the street kind of the
/// corner tile (0x18 / 0x48), at random (`rand() & 1`: 0 → 0x48, 1 → 0x18) on the inner tiles of a tram avenue;
/// the last one ends at 0x18 / 0x48 by its direction. 0 when a corner tile is no street or of an unexpected kind
/// (the rest is then left as it is).
pub fn route_lanes(r: &RoadMap, rng: &mut GameRng, q: &mut [Waypoint], from: Pos) -> i32 {
    let Some(start) = q.iter().position(|w| w.kind == 0) else {
        return 1;
    };
    let (mut psx, mut psy) = (from.sx, from.sy);
    let coin = |rng: &mut GameRng| if rng.next() & 1 == 0 { 0x48i8 } else { 0x18 };
    for i in start..q.len() {
        let n = q.get(i + 1).copied();
        let p = &mut q[i];
        match n {
            None => {
                if p.dx == 0 {
                    p.pos.sx = psx;
                    p.pos.sy = if p.dy < 1 { 0x48 } else { 0x18 };
                } else {
                    p.pos.sy = psy;
                    p.pos.sx = if p.dx < 1 { 0x48 } else { 0x18 };
                }
            }
            Some(n) => {
                let (x, y) = (i32::from(p.pos.x), i32::from(p.pos.y));
                let Some(t) = r.street(x, y) else {
                    return 0;
                };
                let k = t.street_kind;
                // avenue lane (0x36): in an avenue column (row) by the tile's place in the block: `edge0` at 0,
                // `edge4` at 4 (None = unchanged), else at random; outside any: `outside`
                let avenue = |rng: &mut GameRng, inside: bool, m: i32, edge0: Option<i8>, edge4: Option<i8>, outside: i8, cur: i8| -> i8 {
                    if !inside {
                        return outside;
                    }
                    match m {
                        0 => edge0.unwrap_or(cur),
                        4 => edge4.unwrap_or(cur),
                        _ => coin(rng),
                    }
                };
                if p.dx != 0 && n.dy != 0 {
                    p.pos.sy = psy;
                    let inside = r.in_avenue_col(x);
                    let m = i32::from(p.pos.x % 5);
                    let cur = p.pos.sx;
                    p.pos.sx = if p.dx == -1 {
                        if n.dy == 1 {
                            match k {
                                0 | 2 | 7 | 8 | 0xA | 0xF | 0x13 => 0x48,
                                0x36 => avenue(rng, inside, m, Some(0x48), None, 0x48, cur),
                                _ => return 0,
                            }
                        } else {
                            match k {
                                6 | 0xE => 0x18,
                                0x36 => avenue(rng, inside, m, None, Some(0x18), 0x18, cur),
                                _ => return 0,
                            }
                        }
                    } else if n.dy == 1 {
                        match k {
                            4 | 0xC => 0x48,
                            0x36 => avenue(rng, inside, m, Some(0x48), None, 0x48, cur),
                            _ => return 0,
                        }
                    } else {
                        match k {
                            1 | 3 | 5 | 9 | 0xB | 0xD | 0x11 => 0x18,
                            0x36 => avenue(rng, inside, m, None, Some(0x18), 0x18, cur),
                            _ => return 0,
                        }
                    };
                } else if p.dy != 0 && n.dx != 0 {
                    p.pos.sx = psx;
                    let inside = r.in_avenue_row(y);
                    let m = i32::from(p.pos.y % 5);
                    let cur = p.pos.sy;
                    p.pos.sy = if p.dy == 1 {
                        if n.dx == -1 {
                            match k {
                                7 | 0xF => 0x48,
                                0x36 => avenue(rng, inside, m, Some(0x48), None, 0x48, cur),
                                _ => return 0,
                            }
                        } else {
                            match k {
                                0 | 3 | 4 | 8 | 0xB | 0xC | 0x10 => 0x18,
                                0x36 => avenue(rng, inside, m, None, Some(0x18), 0x18, cur),
                                _ => return 0,
                            }
                        }
                    } else if n.dx == -1 {
                        match k {
                            1 | 2 | 6 | 9 | 0xA | 0xE | 0x12 => 0x48,
                            0x36 => avenue(rng, inside, m, Some(0x48), None, 0x48, cur),
                            _ => return 0,
                        }
                    } else {
                        match k {
                            5 | 0xD => 0x18,
                            0x36 => avenue(rng, inside, m, None, Some(0x18), 0x18, cur),
                            _ => return 0,
                        }
                    };
                } else {
                    p.pos.sx = psx;
                    p.pos.sy = psy;
                }
            }
        }
        psx = q[i].pos.sx;
        psy = q[i].pos.sy;
    }
    1
}

/// `Pos_carry` 0x609A00 after moving the sub-tile position by `d` along one axis.
fn carry(tile: &mut i16, sub: &mut i8, d: i32) {
    let s = i32::from(*sub) + d;
    if !(0..=0x5F).contains(&s) {
        let t = (i32::from(*tile) + 200) * 0x60 + s;
        *tile = ((t / 0x60) as i16).wrapping_sub(200);
        *sub = (t % 0x60) as i8;
    } else {
        *sub = s as i8;
    }
}

/// `Vehicle_route_corners` 0x5F31E0: between two way-points that turn (from the first straight one on), insert a
/// kind-1 turn way-point (`+8` = 0 / 1 by the two directions, position "nowhere") and end the first run half a
/// tile (0x30) earlier. 0 when the queue holds fewer than 2 way-points or no straight one.
pub fn route_corners(q: &mut Vec<Waypoint>) -> i32 {
    if q.len() < 2 {
        return 0;
    }
    let Some(mut i) = q.iter().position(|w| w.kind == 0) else {
        return 0;
    };
    while i + 1 < q.len() {
        let (p, n) = (q[i], q[i + 1]);
        let turn = if p.dx != 0 && n.dy != 0 {
            let b8 = if (p.dx == -1) == (n.dy == -1) { 0 } else { 1 };
            let w = &mut q[i].pos;
            carry(&mut w.x, &mut w.sx, -i32::from(p.dx) * 0x30);
            Some(b8)
        } else if p.dy != 0 && n.dx != 0 {
            let b8 = if (p.dy == -1) == (n.dx == -1) { 1 } else { 0 };
            let w = &mut q[i].pos;
            carry(&mut w.y, &mut w.sy, -i32::from(p.dy) * 0x30);
            Some(b8)
        } else {
            None
        };
        if let Some(b8) = turn {
            q.insert(i + 1, Waypoint { kind: 1, pos: OFF_MAP, b8, b9: 0, dx: 0, dy: 0 });
            i += 2;
        } else {
            i += 1;
        }
    }
    1
}

/// `Vehicle_route` 0x5F2F60(queue; from, to, kind, kdx, kdy): plans the road route from `from` to `to` and
/// appends it to the way-point queue; (`kdx`, `kdy`) = the direction the vehicle is driving in (0, 0: none).
/// On the same side of the river: `route_slow` when either end lies within 5 rows of the river area, else
/// `route_main`; across the river: `route_slow` to the bridge point and from there. Then the lane and corner
/// passes; the last way-point gets the kerb lane of its tile and `to` becomes its position.
/// Returns 1 / 0 (0: no bridge, or a pass failed — also when the queue ends up with fewer than 2 way-points);
/// `None` where the original never returns (BUGS.md GR1 / GR2).
pub fn route(r: &RoadMap, rng: &mut GameRng, q: &mut Vec<Waypoint>, from: Pos, to: &mut Pos, kind: u8, kdx: i8, kdy: i8) -> Option<i32> {
    route_shaped(r, rng, q, from, to, kind, kdx, kdy).map(|(res, _)| res)
}

static FIX_GR4: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gr4(enabled: bool) {
    FIX_GR4.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

// A failed forward search only appends waypoints. Use the same failure
// path as an exhausted slow search, before any lane or corner processing.
fn finish_main(q: &mut Vec<Waypoint>, prefix: usize, result: i32, fixed: bool) -> Option<()> {
    if fixed && result == 0 {
        q.truncate(prefix);
        return None;
    }
    Some(())
}

#[test]
fn gr4_only_discards_the_unfinished_leg() {
    let start = straight(OFF_MAP, 1, 0);
    let turn = straight(OFF_MAP, 0, 1);
    for fixed in [false, true] {
        for result in [0, 1] {
            let mut q = vec![start, turn, start, turn];
            let rejected = fixed && result == 0;
            assert_eq!(finish_main(&mut q, 1, result, fixed).is_none(), rejected);
            assert_eq!(q.len(), if rejected { 1 } else { 4 });
            assert_eq!(q[0].dx, 1);
        }
    }
}

/// Which router made the straight way-points of a [`route`] (the order they took their way-point pool blocks in,
/// [`PoolLog::set_destination`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RouteShape {
    /// No route (from and to on the same tile, or not routed).
    #[default]
    None,
    /// `Vehicle_route_main` 0x5F4E70.
    Main,
    /// One `Vehicle_route_slow` 0x5F6880 run.
    Slow,
    /// Across the river: two `Vehicle_route_slow` runs, the first one appended `first` way-points.
    Bridge { first: usize },
}

/// [`route`] that also tells which router made the straight way-points.
pub fn route_shaped(r: &RoadMap, rng: &mut GameRng, q: &mut Vec<Waypoint>, from: Pos, to: &mut Pos, kind: u8, kdx: i8, kdy: i8) -> Option<(i32, RouteShape)> {
    let mut shape = RouteShape::None;
    if from == *to {
        return Some((1, shape));
    }
    let (sf, st) = (r.side(from), r.side(*to));
    let differ = sf != 0 && st != 0 && sf != st;
    let ok = if !differ {
        let lo = r.river_rows.0 - 5;
        let hi = r.river_rows.1 + 5;
        let near = |y: i16| lo < i32::from(y) && i32::from(y) < hi;
        if near(to.y) || near(from.y) {
            let mut d = (kdx, kdy);
            shape = RouteShape::Slow;
            route_slow(r, q, from, *to, &mut d, false)?;
        } else {
            shape = RouteShape::Main;
            let prefix = q.len();
            let result = route_main(r, q, from, to, kind, kdx, kdy);
            finish_main(q, prefix, result, FIX_GR4.load(std::sync::atomic::Ordering::Relaxed))?;
        }
        1
    } else if let Some(b) = route_bridge(r, from, *to) {
        let mut d = (kdx, kdy);
        let n0 = q.len();
        route_slow(r, q, from, b, &mut d, false)?;
        shape = RouteShape::Bridge { first: q.len() - n0 };
        route_slow(r, q, b, *to, &mut d, false)?;
        1
    } else {
        0
    };
    let lanes = route_lanes(r, rng, q, from);
    let corners = route_corners(q);
    let res = ok & lanes & corners;
    if let Some(t) = q.last_mut() {
        if let Some(tile) = r.street(t.pos.x.into(), t.pos.y.into()) {
            match tile.street_kind {
                0 | 8 => (t.pos.sx, t.pos.sy) = (0x48, 0x18),
                1 | 9 => (t.pos.sx, t.pos.sy) = (0x18, 0x48),
                2 | 0xA => (t.pos.sx, t.pos.sy) = (0x48, 0x48),
                3 | 0xB => (t.pos.sx, t.pos.sy) = (0x18, 0x18),
                0x36 => {}
                _ => {
                    if t.dx == 0 {
                        t.pos.sy = if t.dy < 1 { 0x48 } else { 0x18 };
                    } else {
                        t.pos.sx = if t.dx < 1 { 0x48 } else { 0x18 };
                    }
                }
            }
        }
        *to = t.pos;
    }
    Some((res, shape))
}

/// What `Vehicle_find_stop` reads of the vehicle.
#[derive(Debug, Clone, Copy)]
pub struct StopVehicle<'a> {
    /// `+4`.
    pub pos: Pos,
    /// `+0x4A` heading and the template's facing count (`+0x120` byte 0).
    pub heading: u8,
    pub dirs: u8,
    /// `+0x124`: the tile it stands on.
    pub tile: Option<&'a crate::map::Tile>,
    /// `+0x158`: bits 3–4 / 5–6 = signed lane offsets x / y added to the start of the walk.
    pub flags158: u32,
}

/// The result of [`find_stop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop {
    /// 1 = a stop spot was found.
    pub found: i32,
    /// The spot (sub-tile = the kerb lane), or where the spiral search ended.
    pub pos: Pos,
    /// The out flag: 1 when the way-point walk was used (also when it found nothing and the spiral ran: 0).
    pub along_route: bool,
}

/// `Vehicle_find_stop` 0x6161E0(dest, out, &flag, avenue_stop): where a vehicle stops near `dest`. First the
/// **way-point walk**: from the vehicle's position (or the target of a leading kind-1 way-point with maneuver 10 /
/// 11), tile by tile along its straight (kind-0) way-points: the first kerb tile (street kinds 0–3 / 8–11) after
/// the start whose `+0x2C` has none of 0xE0, at least 5 tiles inside the map, whose neighbour on the road side is
/// no street tile or is free in the same way, is the spot (with `avenue_stop`, an avenue lane 0x36 ends the walk
/// without a spot). The queue is then cut after that way-point, which ends at the spot (`+9` = 0). Else the square
/// spiral around `dest` ([`crate::path::find_stop_spiral`], 0 or 2 random draws).
pub fn find_stop(map: &Map, rng: &mut GameRng, q: &mut Vec<Waypoint>, v: &StopVehicle, dest: Pos, avenue_stop: bool) -> Stop {
    let trace = std::env::var_os("WF_TRACE_VEHICLE").is_some();
    if trace {
        eprintln!("FIND_STOP pre v={v:?} dest={dest:?} avenue={avenue_stop} q={q:?}");
        for y in i32::from(dest.y) - 2..=i32::from(dest.y) + 2 {
            for x in i32::from(dest.x) - 2..=i32::from(dest.x) + 2 {
                if let Some(t) = map.tile(x, y) { eprintln!("FIND_STOP tile {x},{y} kind={} street={} flags={:#X}", t.kind, t.street_kind, t.flags2c); }
            }
        }
    }
    let first = q.first().copied();
    let start = match first {
        Some(w) if w.kind == 1 && (w.b8 == 10 || w.b8 == 11) && w.b9 == 0 => w.pos,
        _ => v.pos,
    };
    let mut si = q.iter().position(|w| w.kind == 0);
    let mut found = false;
    let mut avenue = false;
    let (mut x, mut y) = (i32::from(start.x), i32::from(start.y));
    if let Some(i0) = si {
        if i0 != 0 && i32::from(q[i0].pos.x) != x && i32::from(q[i0].pos.y) != y {
            x += ((v.flags158 << 27) as i32) >> 30;
            y += ((v.flags158 << 25) as i32) >> 30;
        }
        let (w, h) = (map.tiles_w(), map.tiles_h());
        let inside = |x: i32, y: i32| 4 < x && x < w - 5 && 4 < y && y < h - 5;
        let free = |t: &crate::map::Tile| t.flags2c & 0xE0 == 0;
        let mut steps = 0;
        while let Some(i) = si {
            let s = q[i];
            let (dx, dy) = (i32::from(s.dx), i32::from(s.dy));
            while x != i32::from(s.pos.x) || y != i32::from(s.pos.y) {
                if let Some(t) = map.tile(x, y).filter(|t| t.kind == kind::STREET) {
                    let side = match t.street_kind {
                        0 | 8 => Some((1, 0)),
                        1 | 9 => Some((-1, 0)),
                        2 | 10 => Some((0, 1)),
                        3 | 11 => Some((0, -1)),
                        0x36 => {
                            if avenue_stop {
                                found = true;
                                avenue = true;
                            }
                            None
                        }
                        _ => None,
                    };
                    if let Some((ox, oy)) = side {
                        if free(t) && steps > 0 && inside(x, y) {
                            let (nx, ny) = (x + ox, y + oy);
                            match map.tile(nx, ny).filter(|n| n.kind == kind::STREET) {
                                None => found = true,
                                Some(n) => found = free(n) && inside(nx, ny),
                            }
                        }
                    }
                }
                if !found {
                    x += dx;
                    y += dy;
                }
                steps += 1;
                if found {
                    break;
                }
            }
            if found {
                break;
            }
            // the next straight way-point; across a corner the walk steps once more in the old direction
            si = (i + 1..q.len()).find(|&j| q[j].kind == 0);
            if let Some(j) = si {
                if i32::from(q[j].pos.x) != x && i32::from(q[j].pos.y) != y {
                    x += dx;
                    y += dy;
                }
            }
        }
        if let (true, Some(i)) = (found, si) {
            let on_avenue = map.tile(x, y).is_some_and(|t| t.street_kind == 0x36);
            let at_vehicle = v.pos.x == q[i].pos.x && q[i].pos.y == v.pos.y;
            if !avenue && !on_avenue && !at_vehicle {
                let mut out = dest;
                if let Some((a, b)) = map.tile(x, y).and_then(|t| crate::path::kerb_lane(t.street_kind)) {
                    out.sx = a;
                    out.sy = b;
                }
                out.x = x as i16;
                out.y = y as i16;
                q.truncate(i + 1);
                q[i].pos = out;
                q[i].b9 = 0;
                if trace { eprintln!("FIND_STOP post stop={out:?} route=true q={q:?}"); }
                return Stop { found: 1, pos: out, along_route: true };
            }
        }
    }
    let (ok, p) = crate::path::find_stop_spiral(map, rng, v.heading, v.dirs, v.tile, dest);
    let r = Stop { found: ok as i32, pos: p, along_route: false };
    if trace { eprintln!("FIND_STOP post stop={:?} route=false q={q:?}", r.pos); }
    r
}

/// What `Vehicle_set_destination` 0x618360 reads and writes of the vehicle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestVehicle {
    /// The way-point queue `+0x114`.
    pub queue: Vec<Waypoint>,
    /// `+0x4A` heading and the template's facing count (`+0x120` byte 0).
    pub heading: u8,
    pub dirs: u8,
    /// Street kind (`+0x29`) of the tile the vehicle stands on (`+0x124`).
    pub tile_kind: u8,
    /// `+0x158`: bits 3–4 = the lane offset along x (decides which coordinate of the first kept way-point is taken).
    pub flags158: u32,
    /// `+0x54` bit 2: driven for an owner (destination mark 0x60 instead of 0x40).
    pub owned: bool,
    /// `+0x12C`: the destination.
    pub dest: Pos,
    /// Out: which router made the route of the last [`set_destination`] (for [`PoolLog::set_destination`]).
    pub shape: RouteShape,
}

/// `Vehicle_set_destination` 0x618360(from, to) without its tile-slot calls (the caller runs 0x614040 before the
/// route and 0x6145C0 after it, and applies the destination marks with [`dest_marks`]):
/// - from and `to` on the same tile: returns 1, nothing else;
/// - the driving direction (`kdx`, `kdy`): the first way-point when it is straight; else the first straight one
///   after leading non-straight ones (not past a kind-2 one), whose lane (sub-x along y, sub-y along x) the start
///   takes; else the street kind of the vehicle's tile (0/8 south, 1/9 north, 2/10 west, 3/11 east, the start on
///   that lane 0x48 / 0x18); else the heading (0 north, n/4 east, n/2 south, 3n/4 west; between them (0, 0)), the
///   start's sub-tile snapped to 0x18 / 0x48;
/// - the queue: without leading kind-1 way-points it is cleared; else everything after them is dropped, and the
///   start takes the first dropped way-point's y and sub-y (when `+0x158` bits 3–4 are clear) or its x and sub-x;
/// - [`route`] from the start (kind 0); `to` becomes the route's end;
/// - the **tail fix**: when the last way-point is straight and has a straight one before it, and the tile one step
///   back along its direction is a street tile where the run comes round a corner (kerb kinds 0/1/8/9: the previous
///   run is at another row and the last one runs along y; 2/3/10/11: another column, along x; other kinds: by its
///   axis), the last way-point ends one tile earlier and a copy of it (`+9` |= 1) is appended;
/// - `dest` = `to`.
///
/// Random numbers: those of [`route`] (lane pass). Not modelled (`TODO`): a destination `to` on a building tile
/// (0x6064C0 on `to`, checked in the disassembly) is first moved to the road by 0x60C0D0 and 0x607B10 (random
/// draws); callers pass road positions.
pub fn set_destination(r: &RoadMap, rng: &mut GameRng, v: &mut DestVehicle, from: Pos, to: &mut Pos) -> Option<i32> {
    if from.x == to.x && from.y == to.y {
        return Some(1);
    }
    let mut s = from;
    let (mut kdx, mut kdy) = (0i8, 0i8);
    let straight = match v.queue.first() {
        Some(w) if w.kind == 0 => {
            (kdx, kdy) = (w.dx, w.dy);
            true
        }
        Some(_) => match v.queue.iter().find(|w| w.kind == 0 || w.kind == 2) {
            Some(w) if w.kind == 0 => {
                (kdx, kdy) = (w.dx, w.dy);
                if w.dx == 0 {
                    s.sx = w.pos.sx;
                } else {
                    s.sy = w.pos.sy;
                }
                true
            }
            _ => false,
        },
        None => false,
    };
    if !straight {
        let lane = |c: i8| if c < 0x30 { 0x18 } else { 0x48 };
        match v.tile_kind {
            0 | 8 => ((kdx, kdy), s.sx) = ((0, 1), 0x48),
            1 | 9 => ((kdx, kdy), s.sx) = ((0, -1), 0x18),
            2 | 10 => ((kdx, kdy), s.sy) = ((-1, 0), 0x48),
            3 | 11 => ((kdx, kdy), s.sy) = ((1, 0), 0x18),
            _ => {
                let (h, n) = (u32::from(v.heading), u32::from(v.dirs));
                if h == 0 {
                    ((kdx, kdy), s.sx) = ((0, -1), lane(s.sx));
                } else if h == n >> 2 {
                    ((kdx, kdy), s.sy) = ((1, 0), lane(s.sy));
                } else if h == n >> 1 {
                    ((kdx, kdy), s.sx) = ((0, 1), lane(s.sx));
                } else if h == (n * 3) >> 2 {
                    ((kdx, kdy), s.sy) = ((-1, 0), lane(s.sy));
                } else {
                    (kdx, kdy) = (0, 0);
                    s.sx = lane(s.sx);
                    s.sy = lane(s.sy);
                }
            }
        }
    }
    let lead = v.queue.iter().take_while(|w| w.kind == 1).count();
    if lead == 0 {
        v.queue.clear();
    } else if lead < v.queue.len() {
        let w = v.queue[lead];
        if v.flags158 & 0x18 == 0 {
            if w.pos.y != s.y || w.pos.sy != s.sy {
                s.y = w.pos.y;
                s.sy = w.pos.sy;
            }
        } else if w.pos.x != s.x || w.pos.sx != s.sx {
            s.x = w.pos.x;
            s.sx = w.pos.sx;
        }
        v.queue.truncate(lead);
    }
    let (res, shape) = route_shaped(r, rng, &mut v.queue, s, to, 0, kdx, kdy)?;
    v.shape = shape;
    let n = v.queue.len();
    if n > 0 && v.queue[n - 1].kind == 0 {
        let t = v.queue[n - 1];
        if let Some(prev) = v.queue[..n - 1].iter().rev().find(|w| w.kind == 0).copied() {
            let mut p = t.pos;
            if t.dx == 0 {
                p.y -= i16::from(t.dy);
            } else {
                p.x -= i16::from(t.dx);
            }
            if let Some(tile) = r.street(p.x.into(), p.y.into()) {
                let insert = match tile.street_kind {
                    0 | 1 | 8 | 9 => prev.pos.y != p.y && t.dy != 0,
                    2 | 3 | 10 | 11 => prev.pos.x != p.x && t.dx != 0,
                    _ => {
                        if t.dy == 0 {
                            prev.pos.x != p.x
                        } else {
                            prev.pos.y != p.y
                        }
                    }
                };
                if insert {
                    let mut c = t;
                    c.b9 |= 1;
                    v.queue[n - 1].pos = p;
                    v.queue.push(c);
                }
            }
        }
    }
    v.dest = *to;
    Some(res)
}

/// The destination marks of 0x618360 on the street tiles' `+0x2C`: the old destination's tile loses 0x40 (owned
/// vehicles: 0x60), the new one gets 0x40 (owned: 0x60).
pub fn dest_marks(map: &mut Map, old: Pos, new: Pos, owned: bool) {
    let m = if owned { 0x60 } else { 0x40 };
    for (p, set) in [(old, false), (new, true)] {
        if let Some(mut t) = map.tile_mut(p.x.into(), p.y.into()).filter(|t| t.kind == kind::STREET) {
            if set {
                t.flags2c |= m;
            } else {
                t.flags2c &= !m;
            }
        }
    }
}

/// What `Vehicle_park` 0x615730 reads and writes of the vehicle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkVehicle {
    /// `+4`: where the vehicle is.
    pub pos: Pos,
    /// `+0x4A` heading and the template's facing count (`+0x120` byte 0).
    pub heading: u8,
    pub dirs: u8,
    /// `+0x54` (bit 1: tested; bit 2: owned, destination mark 0x60).
    pub flags54: u32,
    /// `+0x60` (bit 6 is cleared).
    pub flags60: u32,
    /// `+0x158` (bit 0: not on a kerb / avenue tile; bit 1: driving to a stop; bits 3–6: lane offsets).
    pub flags158: u32,
    /// `+0x4F`: the drive state (6 when a stop is pushed).
    pub state4f: u8,
    /// `+0x12C`: the destination.
    pub dest: Pos,
    /// The way-point queue `+0x114`.
    pub queue: Vec<Waypoint>,
}

/// What [`park`] did besides the vehicle fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parked {
    /// The `+0x2C` changes made on the map, in order (x, y, clear, set).
    pub marks: Vec<(i16, i16, u32, u32)>,
    /// `Vehicle_set_destination` 0x618360 ran this many times (its tile-slot calls 0x614040 / 0x6145C0 are the
    /// [`SetDestSlots`] given to [`park_with`]).
    pub routed: u8,
    /// The router gave up (`None` of [`set_destination`]: runaway search, GR1–GR3); the park stopped there.
    pub route_failed: bool,
    /// The way-point blocks the park took and gave back ([`PoolLog`]).
    pub pool: PoolLog,
}

/// Run 57 a: what a park did to the game's way-point pool, so `Vehicle_move` 0x6121F0 can tell what the head
/// way-point it read before a deferred park holds afterwards (it keeps the pointer: BUGS.md GV2). The pool is one
/// LIFO free list (0x7A5920; `Waypoint_alloc` 0x5F22B0 and its inlined copies take the top block and zero it,
/// `Waypoint_free` 0x5F2320 / `WaypointQueue_clear` 0x5F2670 push), so a freed block keeps its bytes until it is
/// taken again. Emulator, busy variant 2 week 3 (probes on 0x5F2304 / 0x5F2320 / 0x5F269C and the free list read
/// before and after): tick 6997, police car 0x190F: `Vehicle_set_destination` 0x618360 cleared the 6 way-points
/// head to tail, the route (`Vehicle_route_slow` 0x5F6880, inlined takes) took its 5 straight way-points from the
/// last to the first, `Vehicle_route_corners` 0x5F31E0 the 4 corner ones from the first to the last, the tail fix
/// (0x61891B) one more, and `Vehicle_find_stop` 0x6161E0 gave back the 7 behind the stop in queue order; the old
/// head's block (6th from the top) held the first corner way-point, whose maneuver 0 the switch then started.
/// Run 56 b's sample (tick 6642, `Vehicle_route_main` 0x5F4E70) fits the same order (its "temporary" first block
/// is the last straight way-point, cut away by the stop search).
/// Block ids: 0.. the queue's way-points before the park (0 = the head), then one per block taken.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PoolLog {
    /// In order: `(true, id)` a block taken, `(false, id)` a block given back.
    pub ev: Vec<(bool, u32)>,
    /// The blocks of the queue now, in queue order.
    pub ids: Vec<u32>,
    /// The way-point each block held last (taken blocks; old blocks once given back or at the end).
    pub content: std::collections::BTreeMap<u32, Waypoint>,
    next: u32,
}

impl PoolLog {
    /// A log for a queue of `n` way-points.
    pub fn new(n: usize) -> Self {
        PoolLog { ev: vec![], ids: (0..n as u32).collect(), content: Default::default(), next: n as u32 }
    }

    /// The way-points from `k` on (queue `q`, as the log knows it) given back in queue order.
    fn free_from(&mut self, q: &[Waypoint], k: usize) {
        for (i, &b) in self.ids.iter().enumerate().skip(k) {
            self.ev.push((false, b));
            if let Some(w) = q.get(i) {
                self.content.insert(b, *w);
            }
        }
        self.ids.truncate(k);
    }

    /// `Vehicle_find_stop` cut the queue `before` to `after` (the way-points behind the stop given back).
    fn cut(&mut self, before: &[Waypoint], after: &[Waypoint]) {
        if after.len() < self.ids.len() {
            self.free_from(before, after.len());
        }
    }

    fn take(&mut self) -> u32 {
        let b = self.next;
        self.next += 1;
        self.ev.push((true, b));
        b
    }

    /// `Vehicle_set_destination`: the queue `before` lost everything after its leading kind-1 way-points (head to
    /// tail; none: `WaypointQueue_clear`), then the route was appended: its straight way-points by `shape` — a
    /// `Vehicle_route_slow` run takes its own from the last to the first (across the river: the first run's, then the
    /// second run's), `Vehicle_route_main` from the first to the last —, then the corner (kind-1) ones from the first
    /// to the last, then the tail fix's copy (the last of two straight way-points in the same direction at the end).
    /// Run 82 o: emulator-checked on 49 routes (`tests/vehicle_route_saves.rs` `dest_pool_order_matches_the_original`:
    /// 18 `Vehicle_route_main`, 10 one `Vehicle_route_slow`, 21 across the river); until then every route was taken
    /// as a slow run's (from two in-game samples, run 56 b / 57 a), which put the blocks of a main or river route in
    /// another order.
    pub fn set_destination(&mut self, before: &[Waypoint], after: &[Waypoint], shape: RouteShape) {
        let lead = before.iter().take_while(|w| w.kind == 1).count().min(self.ids.len());
        self.free_from(before, lead);
        let new = &after[lead.min(after.len())..];
        let n = new.len();
        let tail = n >= 2 && {
            let (a, b) = (new[n - 2], new[n - 1]);
            a.kind == 0 && b.kind == 0 && b.b9 & 1 != 0 && a.dx == b.dx && a.dy == b.dy
        };
        let body = if tail { n - 1 } else { n };
        let mut ids = vec![0u32; n];
        let straight: Vec<usize> = (0..body).filter(|&i| new[i].kind != 1).collect();
        let order: Vec<usize> = match shape {
            RouteShape::Main | RouteShape::None => straight,
            RouteShape::Slow => straight.into_iter().rev().collect(),
            RouteShape::Bridge { first } => {
                let k = first.min(straight.len());
                straight[..k].iter().rev().chain(straight[k..].iter().rev()).copied().collect()
            }
        };
        for i in order {
            ids[i] = self.take();
        }
        for i in (0..body).filter(|&i| new[i].kind == 1) {
            ids[i] = self.take();
        }
        if tail {
            ids[n - 1] = self.take();
        }
        self.ids.extend(ids);
    }

    /// Way-points appended in queue order (`Vehicle_add_stop` 0x5F6410).
    fn appended(&mut self, after: &[Waypoint]) {
        while self.ids.len() < after.len() {
            let b = self.take();
            self.ids.push(b);
        }
    }

    /// The queue at the end of the park.
    fn finish(&mut self, q: &[Waypoint]) {
        for (b, w) in self.ids.iter().zip(q) {
            self.content.insert(*b, *w);
        }
    }

    /// What the old head's block (id 0) holds after the park: the way-point last put into it (taken again from the
    /// free list), else its own bytes as the park left them; `None`: unchanged (the caller's copy).
    pub fn head_after(&self) -> Option<Waypoint> {
        // the top of the free list as physical blocks (old ids; u32::MAX for blocks from further down)
        let mut stack: Vec<u32> = vec![];
        let mut phys: std::collections::BTreeMap<u32, u32> = Default::default();
        let mut last = None;
        for &(take, b) in &self.ev {
            if take {
                let p = stack.pop().unwrap_or(u32::MAX);
                phys.insert(b, p);
                if p == 0 {
                    last = Some(b);
                }
            } else {
                stack.push(*phys.get(&b).unwrap_or(&b));
            }
        }
        self.content.get(&last.unwrap_or(0)).copied()
    }
}

fn park_mark(map: &mut Map, out: &mut Parked, p: Pos, clear: u32, set: u32) {
    if let Some(mut t) = map.tile_mut(p.x.into(), p.y.into()) {
        t.flags2c = (t.flags2c & !clear) | set;
        out.marks.push((p.x, p.y, clear, set));
    }
}

/// The tile-slot calls of `Vehicle_set_destination` 0x618360 (the vehicle's slot state lives with the caller):
/// `Vehicle_slot0_release` 0x614040 before the route (with the queue as it was) and `Vehicle_fill_slots` 0x6145C0
/// after the destination marks (with the new queue; may draw one random number). Neither runs when the start and
/// the target are on the same tile (0x618360 returns 1 at once: decompiled, the jump at its top skips both).
pub trait SetDestSlots {
    fn release(&mut self, map: &mut Map, pos: Pos, old: &[Waypoint]);
    fn fill(&mut self, map: &mut Map, rng: &mut GameRng, pos: Pos, queue: &[Waypoint], state4f: u8);
}

/// No slot state: the slot calls do nothing (the park cases of `tools/routecase.py` stub 0x6145C0 and start with
/// empty slots).
pub struct NoSlots;

impl SetDestSlots for NoSlots {
    fn release(&mut self, _: &mut Map, _: Pos, _: &[Waypoint]) {}
    fn fill(&mut self, _: &mut Map, _: &mut GameRng, _: Pos, _: &[Waypoint], _: u8) {}
}

/// `Vehicle_set_destination` 0x618360(from, to) with its destination marks and tile-slot calls, for [`park`].
fn park_route(
    map: &mut Map,
    g: &GameState,
    rng: &mut GameRng,
    v: &mut ParkVehicle,
    to: &mut Pos,
    out: &mut Parked,
    slots: &mut dyn SetDestSlots,
) -> bool {
    let tile_kind = map.tile(v.pos.x.into(), v.pos.y.into()).map_or(0, |t| t.street_kind);
    let owned = v.flags54 & 4 != 0;
    let target = *to;
    let moved = v.pos.x != target.x || v.pos.y != target.y;
    if moved {
        slots.release(map, v.pos, &v.queue);
    }
    let mut dv = DestVehicle { queue: std::mem::take(&mut v.queue), heading: v.heading, dirs: v.dirs, tile_kind, flags158: v.flags158, owned, dest: v.dest, shape: RouteShape::None };
    let before = dv.queue.clone();
    let r = set_destination(&RoadMap::new(map, g), rng, &mut dv, v.pos, to);
    v.queue = dv.queue;
    out.pool.set_destination(&before, &v.queue, dv.shape);
    out.routed += 1;
    if r.is_none() {
        out.route_failed = true;
        return false;
    }
    if moved {
        let m = if owned { 0x60 } else { 0x40 };
        for (p, set) in [(v.dest, false), (dv.dest, true)] {
            if map.tile(p.x.into(), p.y.into()).is_some_and(|t| t.kind == kind::STREET) {
                park_mark(map, out, p, if set { 0 } else { m }, if set { m } else { 0 });
            }
        }
        v.dest = dv.dest;
        slots.fill(map, rng, v.pos, &v.queue, v.state4f);
    }
    true
}

/// `Vehicle_park` 0x615730 (vtable slot `+0x40` of the car 0x780560 and the vehicle base 0x780780; reached from
/// 0x618D40 when a riding boss dies without a successor): find a stop near the vehicle and drive there.
/// - `+0x60` bit 6 cleared; an empty queue or a stop way-point (kind 2) at its head: nothing else;
/// - `+0x158` bit 0 = the tile it stands on (`+0x124`, read here as the tile at `+4`: every writer of `+0x124` sets
///   it to the tile of the position it gives vt `+4` (`Vehicle_load` 0x610430, `Vehicle_place_new` 0x610F50,
///   `Vehicle_place_at` 0x614E10, `Vehicle_week_reset` 0x615B90, `Vehicle_move` 0x6121F0); `Vehicle_ctor`
///   0x60FCA0 writes 0; code read run 50 d3) is not a kerb or avenue tile (street kinds 0–3, 8–11, 0x36
///   clear it);
/// - `+0x158` bits 0–1, `+0x54` bit 1 or a head way-point that is not straight (kind 0): `+0x158` bit 0 set unless
///   bit 1 is set, done;
/// - [`find_stop`] from its own position with the avenue stop; nothing found: done. Found by the spiral (not along
///   the route): `Vehicle_set_destination` to it, [`find_stop`] again (no avenue stop); again by the spiral:
///   `Vehicle_set_destination` to that one and on to the end;
/// - found along the route: the old destination's tile loses 0x80 / 0x40 / 0x20, `+0x12C` = the stop, its tile
///   loses 0x80 and gets 0x40 (owned `+0x54` bit 2: 0x60);
/// - the end: an empty queue gets a stop (`Vehicle_add_stop` 0x5F6410(`+0x12C`, 0, 0, the last stop found)) and
///   `+0x4F` = 6; `+0x158` bit 1 set.
///
/// `map` gets the tile marks (also listed in the result). Random numbers: those of [`find_stop`] (spiral) and of
/// the router. Without tile slots ([`NoSlots`]); [`park_with`] runs the slot calls of the routes.
pub fn park(map: &mut Map, g: &GameState, rng: &mut GameRng, v: &mut ParkVehicle) -> Parked {
    park_with(map, g, rng, v, &mut NoSlots)
}

/// The first part of [`park_with`] (no random numbers, no routes): `+0x60` bit 6 cleared, the early returns and the
/// `+0x158` bit 0 of the tile. False: the park ends here (a request left for later sets `+0x158` bit 0, which
/// `Vehicle_move` 0x6121F0 answers by calling the park again at the top of every round, run 36 A).
pub fn park_early(map: &Map, v: &mut ParkVehicle) -> bool {
    v.flags60 &= !0x40;
    let Some(head) = v.queue.first().map(|w| w.kind) else { return false };
    if head == 2 {
        return false;
    }
    if let Some(t) = map.tile(v.pos.x.into(), v.pos.y.into()) {
        if matches!(t.street_kind, 0..=3 | 8..=11 | 0x36) {
            v.flags158 &= !1;
        } else {
            v.flags158 |= 1;
        }
    }
    if v.flags158 & 3 != 0 || v.flags54 & 2 != 0 || head != 0 {
        if v.flags158 & 2 == 0 {
            v.flags158 |= 1;
        }
        return false;
    }
    true
}

/// [`park`] with the tile-slot calls of `Vehicle_set_destination` ([`SetDestSlots`]; the people tick passes the
/// car's slot state, `tick::officer_die::park_car`). The slot tile changes are made on `map` but not listed in
/// [`Parked::marks`].
pub fn park_with(map: &mut Map, g: &GameState, rng: &mut GameRng, v: &mut ParkVehicle, slots: &mut dyn SetDestSlots) -> Parked {
    let mut out = Parked::default();
    if !park_early(map, v) {
        return out;
    }
    out.pool = PoolLog::new(v.queue.len());
    let stop = |map: &Map, rng: &mut GameRng, v: &mut ParkVehicle, avenue: bool, pool: &mut PoolLog| {
        let tile = map.tile(v.pos.x.into(), v.pos.y.into());
        let sv = StopVehicle { pos: v.pos, heading: v.heading, dirs: v.dirs, tile, flags158: v.flags158 };
        let before = v.queue.clone();
        let s = find_stop(map, rng, &mut v.queue, &sv, v.pos, avenue);
        pool.cut(&before, &v.queue);
        s
    };
    let s = stop(map, rng, v, true, &mut out.pool);
    if s.found == 0 {
        return out;
    }
    let mut at = s.pos;
    let mut along = s.along_route;
    if !along {
        if !park_route(map, g, rng, v, &mut at, &mut out, slots) {
            return out;
        }
        let s2 = stop(map, rng, v, false, &mut out.pool);
        at = s2.pos;
        along = s2.along_route;
        if !along && !park_route(map, g, rng, v, &mut at, &mut out, slots) {
            return out;
        }
    }
    if along {
        park_mark(map, &mut out, v.dest, 0xE0, 0);
        v.dest = at;
        let set = if v.flags54 & 4 != 0 { 0x60 } else { 0x40 };
        park_mark(map, &mut out, at, 0x80, set);
    }
    if v.queue.is_empty() {
        crate::path::add_stop(&mut v.queue, v.dest, 0, 0, at);
        out.pool.appended(&v.queue);
        v.state4f = 6;
    }
    v.flags158 |= 2;
    out.pool.finish(&v.queue);
    out
}

/// The first part of [`park_ownerless_with`] (no random numbers, no routes): the guards and `+0x158` bit 0 of the
/// tile. False: the park ends there. Running it again gives the same answer (the bit only follows the tile).
pub fn park_ownerless_early(map: &Map, v: &mut ParkVehicle, class: u8) -> bool {
    if class == 8 {
        return false;
    }
    let Some(head) = v.queue.first().map(|w| w.kind) else { return false };
    if head == 2 || v.flags54 & 4 != 0 {
        return false;
    }
    if let Some(t) = map.tile(v.pos.x.into(), v.pos.y.into()) {
        if matches!(t.street_kind, 0..=3 | 8..=11 | 0x25 | 0x26 | 0x36) {
            v.flags158 &= !1;
        } else {
            v.flags158 |= 1;
        }
    }
    // street kind 0x36 also asks `Vehicle_stub_618d50`, which returns 0
    v.flags158 & 3 == 0 && v.flags54 & 2 == 0 && head == 0
}

/// `Vehicle_park_ownerless` 0x615970 (run 54 c; `Vehicle_move` 0x6121F0 / `Vehicle_set_pos` 0x615E80 call it for a
/// deferred park, `+0x158` bit 0, of a vehicle without an owner, `+0x54` bit 2 clear). From the disassembly
/// 0x615970..0x615B42, against [`park_with`] (`Vehicle_park` 0x615730):
/// - nothing for a tram (`+0x0A` class 8), an empty queue, a stop way-point (kind 2) at its head or an owned
///   vehicle; `+0x60` bit 6 is not touched;
/// - `+0x158` bit 0 by the street kind of the tile `+0x124` (the vehicle's tile): kinds 0–3, 8–11, 0x25, 0x26 and
///   0x36 clear it (the jump table 0x615B58 adds 0x25 / 0x26 to the park's list), the others set it;
/// - `+0x158` bits 0–1, `+0x54` bit 1 or a head way-point that is not straight (kind 0): done, **without** the
///   park's "bit 0 unless bit 1" (the street kind wrote bit 0 already); street kind 0x36 also asks
///   `Vehicle_stub_618d50` (returns 0: no stop);
/// - [`find_stop`] with the avenue stop; nothing found: done. Found along the route: no destination change at all
///   (the park moves `+0x12C` and its tile marks there). Found by the spiral: `Vehicle_set_destination` to it,
///   [`find_stop`] again without the avenue stop; along the route: no marks; again by the spiral: **no** second
///   `Vehicle_set_destination`, only the marks: the old destination's tile loses 0x80 / 0x40 / 0x20, `+0x12C` = that
///   stop, its tile loses 0x80 and gets 0x40;
/// - the end: an empty queue gets `Vehicle_add_stop` 0x5F6410(`+0x12C`, 1, 0x1E, the last stop found) and `+0x4F`
///   = 6; `+0x158` bit 1 set.
pub fn park_ownerless_with(
    map: &mut Map,
    g: &GameState,
    rng: &mut GameRng,
    v: &mut ParkVehicle,
    class: u8,
    slots: &mut dyn SetDestSlots,
) -> Parked {
    let mut out = Parked::default();
    if !park_ownerless_early(map, v, class) {
        return out;
    }
    out.pool = PoolLog::new(v.queue.len());
    let stop = |map: &Map, rng: &mut GameRng, v: &mut ParkVehicle, avenue: bool, pool: &mut PoolLog| {
        let tile = map.tile(v.pos.x.into(), v.pos.y.into());
        let sv = StopVehicle { pos: v.pos, heading: v.heading, dirs: v.dirs, tile, flags158: v.flags158 };
        let before = v.queue.clone();
        let s = find_stop(map, rng, &mut v.queue, &sv, v.pos, avenue);
        pool.cut(&before, &v.queue);
        s
    };
    let s = stop(map, rng, v, true, &mut out.pool);
    if s.found == 0 {
        return out;
    }
    let mut at = s.pos;
    if !s.along_route {
        if !park_route(map, g, rng, v, &mut at, &mut out, slots) {
            return out;
        }
        let s2 = stop(map, rng, v, false, &mut out.pool);
        at = s2.pos;
        if !s2.along_route {
            park_mark(map, &mut out, v.dest, 0xE0, 0);
            v.dest = at;
            park_mark(map, &mut out, at, 0x80, 0x40);
        }
    }
    if v.queue.is_empty() {
        crate::path::add_stop(&mut v.queue, v.dest, 1, 0x1E, at);
        out.pool.appended(&v.queue);
        v.state4f = 6;
    }
    v.flags158 |= 2;
    out.pool.finish(&v.queue);
    out
}
