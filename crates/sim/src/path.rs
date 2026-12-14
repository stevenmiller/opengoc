// SPDX-License-Identifier: GPL-3.0-or-later
//! The people path finder (`Path_plan` 0x564060 and its helpers; docs/systems/pathfinding.md).
//!
//! A path is a list of **walk goals** (goal kind 2, docs/systems/behaviour.md): each says "walk along x (or y) in
//! direction `dx` / `dy` until the destination `pos` is reached". The planner works **backwards** from the
//! destination and pushes every new goal at the **front** of the order's goal list, so the list ends up in walking
//! order. Every rule, limit and random draw is the original's (verified in the emulator on fabricated maps:
//! `tools/mapcase.py`, tests below).

use crate::behaviour::Pos;
use crate::map::{kind, Map};
use crate::rng::GameRng;
use std::collections::VecDeque;

/// A walk goal (0x28-byte goal record of kind 2; only the fields the planner sets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Goal {
    /// `+4`: 1 on the straight legs to / from a snapped start or end (`Path_straight` called with 1), else 0.
    pub flag: u8,
    /// `+8`, `+9`: direction of the walk (one of them is 0).
    pub dx: i8,
    pub dy: i8,
    /// `+0xA`: where the walk ends.
    pub pos: Pos,
    /// `+0x10`: the action while walking (0 walk, 1 run).
    pub run: u8,
    /// `+0x11`: the look-around flag (the planner's 4th argument; only set on the goals of the main search).
    pub look: u8,
}

impl Goal {
    fn new() -> Goal {
        // Goal_ctor 0x5614D0, kind 2: position = Pos_ctor (-1, -1, 0x30, 0x30), the rest 0.
        Goal { flag: 0, dx: 0, dy: 0, pos: NONE, run: 0, look: 0 }
    }
}

/// `Pos_ctor` 0x606340.
pub const NONE: Pos = Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 };

/// The order's goal list (`+0x54`): `+4` count, `+8` head (walked first), `+0x10` "a river side is 0" flag of the
/// last [`leg`]. `extra`: goals the original's list already holds that are not in `goals` (they count towards
/// `+4`, which [`leg`] caps at [`MAX_GOALS`]: e.g. `GoalList_rebase` plans in front of the goals it rebases).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoalList {
    pub goals: VecDeque<Goal>,
    pub unconstrained: bool,
    pub extra: i16,
}

impl GoalList {
    fn push(&mut self, g: Goal) {
        self.goals.push_front(g);
    }
}

fn sign(v: i32) -> i32 {
    v.signum()
}

/// `0x609060`: a walkable street tile (`+0x28` bit 0) of a street kind other than 0x36 with any pavement quarter.
pub fn on_network(map: &Map, x: i16, y: i16) -> bool {
    // run 64 b: the compact kind first (most tiles are not streets)
    if map.kind_at(x.into(), y.into()) != Some(kind::STREET) {
        return false;
    }
    map.tile(x.into(), y.into()).is_some_and(|t| {
        t.kind == kind::STREET && t.flags28 & 1 != 0 && t.street_kind != 0x36 && map.kind_has_pavement(t.street_kind)
    })
}

/// `0x606700`(mode): a street tile of street kind < 0x37 that people may walk on (`+0x28` bit 0), or with mode 0
/// also a road (`+0x28` bit 1). The people planner always passes mode 1.
pub fn walkable(map: &Map, x: i16, y: i16, mode: u8) -> bool {
    map.tile(x.into(), y.into()).is_some_and(|t| {
        t.kind == kind::STREET && t.street_kind < 0x37 && (t.flags28 & 1 != 0 || (mode == 0 && t.flags28 & 2 != 0))
    })
}

/// `0x607E80`: on a walkable street tile whose quarter under the sub-tile position is not pavement (or the sub-tile
/// position is outside 0..=0x5F), move the sub-tile position into the first pavement quarter (order (0,0), (0,1),
/// (1,0), (1,1); `qx·48 + 0x12 + rand() % 12`, x drawn first), or to the middle (`0x2A + rand() % 12`) if the
/// street kind has none. 0 or 2 draws.
pub fn pavement_sub(map: &Map, rng: &mut GameRng, p: &mut Pos) {
    let Some(t) = map.tile(p.x.into(), p.y.into()) else { return };
    if t.kind != kind::STREET || t.flags28 & 1 == 0 {
        return;
    }
    let inside = (0..=0x5F).contains(&p.sx) && (0..=0x5F).contains(&p.sy);
    if inside && map.quarter(t.street_kind, i32::from(p.sx / 0x30), i32::from(p.sy / 0x30)) {
        return;
    }
    for qx in 0..2 {
        for qy in 0..2 {
            if map.quarter(t.street_kind, qx, qy) {
                p.sx = (qx * 0x30 + rng.next() % 12 + 0x12) as i8;
                p.sy = (qy * 0x30 + rng.next() % 12 + 0x12) as i8;
                return;
            }
        }
    }
    p.sx = (rng.next() % 12 + 0x2A) as i8;
    p.sy = (rng.next() % 12 + 0x2A) as i8;
}

/// `0x608B00`: the nearest [`on_network`] tile in square rings around `p` (ring order: below, above, right, left,
/// then per offset i = 1..r−1 the eight tiles (±i, ±r) / (±r, ±i), then the four corners); the result's sub-tile
/// position starts at (0x30, 0x30) and goes through [`pavement_sub`]. Gives up (leaves `p`) when the ring lies
/// outside a 200 × 160 map on all four sides (the size is hard-coded).
pub fn spiral_to_street(map: &Map, rng: &mut GameRng, p: &mut Pos) {
    let (x, y) = (i32::from(p.x), i32::from(p.y));
    // the exe's 200 × 160; a Fan large city's own size (`Map::rule_size`, run 81 c)
    let (tw, th) = (map.rule_size().tiles_w() as i32, map.rule_size().tiles_h() as i32);
    let mut r = 0i32;
    loop {
        if x - r < 0 && x + r >= tw && y + r >= th && y - r < 0 {
            return;
        }
        let mut cands = vec![(x, y + r), (x, y - r), (x + r, y), (x - r, y)];
        for i in 1..r {
            cands.extend([(x + i, y + r), (x + i, y - r), (x - i, y + r), (x - i, y - r)]);
            cands.extend([(x + r, y + i), (x + r, y - i), (x - r, y + i), (x - r, y - i)]);
        }
        cands.extend([(x + r, y + r), (x + r, y - r), (x - r, y + r), (x - r, y - r)]);
        for (cx, cy) in cands {
            let (cx, cy) = (cx as i16, cy as i16);
            if on_network(map, cx, cy) {
                let mut q = Pos { x: cx, y: cy, sx: 0x30, sy: 0x30 };
                pavement_sub(map, rng, &mut q);
                *p = q;
                return;
            }
        }
        r += 1;
    }
}

/// `0x608090`(dx, dy): the first [`on_network`] tile in a straight line from `p` (inside 200 × 160), keeping the
/// sub-tile position and passing it through [`pavement_sub`]; none → [`spiral_to_street`].
fn scan_to_street(map: &Map, rng: &mut GameRng, p: &mut Pos, dx: i16, dy: i16) {
    let mut q = *p;
    q.x += dx;
    q.y += dy;
    let size = map.rule_size();
    while size.contains_tile(q.x.into(), q.y.into()) {
        if on_network(map, q.x, q.y) {
            pavement_sub(map, rng, &mut q);
            *p = q;
            return;
        }
        q.x += dx;
        q.y += dy;
    }
    spiral_to_street(map, rng, p);
}

/// `0x608140` (`this` = `p`, argument `other`): move a position that is not on pavement to the street people can
/// walk on, by its tile's street kind and the direction towards `other` (docs/systems/pathfinding.md, table).
pub fn snap_to_street(map: &Map, rng: &mut GameRng, p: &mut Pos, other: Pos) {
    let sx = sign((i32::from(other.x) - i32::from(p.x)) * 96 - i32::from(p.sx) + i32::from(other.sx)) as i16;
    let sy = sign((i32::from(other.y) - i32::from(p.y)) * 96 - i32::from(p.sy) + i32::from(other.sy)) as i16;
    let Some(t) = map.tile(p.x.into(), p.y.into()) else { return spiral_to_street(map, rng, p) };
    if t.kind != kind::STREET {
        return spiral_to_street(map, rng, p);
    }
    let or1 = |v: i16| if v == 0 { 1 } else { v };
    match t.street_kind {
        0 | 8 | 0x24 if sx == 1 => scan_to_street(map, rng, p, 1, 0),
        1 | 9 | 0x21 if sx == -1 => scan_to_street(map, rng, p, -1, 0),
        2 | 10 | 0x22 if sy == 1 => scan_to_street(map, rng, p, 0, 1),
        3 | 11 | 0x23 if sy == -1 => scan_to_street(map, rng, p, 0, -1),
        0 | 8 | 0x24 | 1 | 9 | 0x21 | 2 | 10 | 0x22 | 3 | 11 | 0x23 => pavement_sub(map, rng, p),
        4 | 0xC if sx == 1 => scan_to_street(map, rng, p, 1, 0),
        4 | 0xC if sy == -1 => scan_to_street(map, rng, p, 0, -1),
        5 | 0xD if sx == -1 => scan_to_street(map, rng, p, -1, 0),
        5 | 0xD if sy == -1 => scan_to_street(map, rng, p, 0, -1),
        6 | 0xE if sx == -1 => scan_to_street(map, rng, p, -1, 0),
        6 | 0xE if sy == 1 => scan_to_street(map, rng, p, 0, 1),
        7 | 0xF if sx == 1 => scan_to_street(map, rng, p, 1, 0),
        7 | 0xF if sy == 1 => scan_to_street(map, rng, p, 0, 1),
        4..=7 | 0xC..=0xF | 0x10..=0x14 => pavement_sub(map, rng, p),
        0x25..=0x27 | 0x2A..=0x36 => match map.block_of(p.x, p.y).map(|b| b.kind) {
            Some(0x22 | 0x29) => scan_to_street(map, rng, p, 0, or1(sy)),
            Some(0x23 | 0x25) => scan_to_street(map, rng, p, or1(sx), 0),
            Some(0x24) => scan_to_street(map, rng, p, or1(sx), or1(sy)),
            _ => spiral_to_street(map, rng, p),
        },
        _ => spiral_to_street(map, rng, p),
    }
}

/// `0x607D90`(goal): the sub-tile position of a turning point: walking along x (`goal.dx != 0`) the x sub-tile
/// becomes `0x12 + rand() % 12` if the west quarter at this y half is pavement, else `0x42 + rand() % 12`; walking
/// along y the same for the y sub-tile and the north quarter. One draw.
fn turn_sub(map: &Map, rng: &mut GameRng, p: &mut Pos, g: &Goal) {
    let Some(t) = map.tile(p.x.into(), p.y.into()) else { return };
    // The street kind byte is read whatever the tile kind (callers only pass street tiles).
    let k = i32::from(t.street_kind) * 4;
    let q = |i: i32| map.quarters.get((k + i) as usize).is_some_and(|&b| b != 0);
    if g.dx != 0 {
        let pav = q(i32::from(p.sy / 0x30));
        p.sx = (rng.next() % 12 + if pav { 0x12 } else { 0x42 }) as i8;
    } else {
        let pav = q(i32::from(p.sx / 0x30) * 2);
        p.sy = (rng.next() % 12 + if pav { 0x12 } else { 0x42 }) as i8;
    }
}

/// `0x565120`(from, to, run, flag): one or two straight walk goals from `from` to `to` (an L shape), pushed in
/// front; no random numbers. Which axis is walked first: see docs/systems/pathfinding.md.
pub fn straight(list: &mut GoalList, map: &Map, from: Pos, to: Pos, run: u8, flag: u8) -> bool {
    let dx = (i32::from(to.x) - i32::from(from.x)) * 96 - i32::from(from.sx) + i32::from(to.sx);
    let dy = (i32::from(to.y) - i32::from(from.y)) * 96 - i32::from(from.sy) + i32::from(to.sy);
    let to_building = map.tile(to.x.into(), to.y.into()).is_some_and(|t| t.is_building());
    let shorter_first = dy.abs() <= dx.abs();
    // 0x565120 uses a flat index. A start west of the map can still reach a block
    // in the previous row. Keep the fallback for indices outside the block array.
    let block = || {
        let index = i32::from(from.y / 5) * map.blocks_w + i32::from(from.x / 5);
        map.blocks.get(index as usize).map_or(0, |b| b.kind)
    };
    let (pt, pf) = (map.on_pavement(to), map.on_pavement(from));
    let y_first = if to_building {
        dy.abs() > dx.abs()
    } else if pt && !pf {
        match block() {
            0x22 | 0x29 => true,
            0x23 | 0x25 => false,
            _ => shorter_first,
        }
    } else if !pt && pf {
        match block() {
            0x22 | 0x29 => false,
            0x23 | 0x25 => true,
            _ => shorter_first,
        }
    } else {
        shorter_first
    };
    let goal = |dx: i8, dy: i8, pos: Pos| Goal { flag, dx, dy, pos, run, look: 0 };
    if y_first {
        if dx != 0 {
            list.push(goal(sign(dx) as i8, 0, to));
        }
        if dy != 0 {
            list.push(goal(0, sign(dy) as i8, Pos { x: from.x, y: to.y, sx: from.sx, sy: to.sy }));
        }
    } else {
        if dy != 0 {
            list.push(goal(0, sign(dy) as i8, to));
        }
        if dx != 0 {
            list.push(goal(sign(dx) as i8, 0, Pos { x: to.x, y: from.y, sx: to.sx, sy: from.sy }));
        }
    }
    true
}

/// Why a [`leg`] gave up.
pub const MAX_GOALS: i16 = 300;
pub const MAX_STEPS: i32 = 100_000;

/// `0x564850`(from, to, run, look, mode): the main search, from `to` backwards to `from` along the streets
/// (docs/systems/pathfinding.md). Pushes walk goals in front of `list`; false when the list grows past
/// [`MAX_GOALS`] or the search takes more than [`MAX_STEPS`] steps (the goals pushed so far stay).
#[allow(clippy::too_many_arguments)]
pub fn leg(list: &mut GoalList, map: &Map, rng: &mut GameRng, from: Pos, to: Pos, run: u8, look: u8, mode: u8) -> bool {
    let mut iter: i32 = 0;
    let side_to = map.side(to.x, to.y);
    list.unconstrained = side_to == 0 || map.side(from.x, from.y) == 0;
    let mut g = Goal::new();
    g.pos = to;
    let mut sx = (g.pos.x - from.x).signum();
    let mut sy = (g.pos.y - from.y).signum();
    let (mut px, mut py): (i16, i16);
    // A missing tile here would be a NULL dereference in the original; unreachable while `from` and `to` are on the
    // map: the tested tile (`to` minus one step towards `from`, per axis) lies between the two (run 50 d2).
    let street_walk = |x: i16, y: i16| map.tile(x.into(), y.into()).is_some_and(|t| t.kind == kind::STREET && t.flags28 & 1 != 0);
    if side_to == 0 && map.side(from.x, from.y) != 0 {
        g.dy = -map.side(from.x, from.y);
        py = 0;
        px = sx;
    } else if sx != 0 {
        if street_walk(g.pos.x - sx, g.pos.y) {
            py = sy;
            g.dx = sx as i8;
            px = 0;
        } else {
            g.dy = if sy == 0 { 1 } else { sy as i8 };
            py = 0;
            px = sx;
        }
    } else if street_walk(g.pos.x, g.pos.y - sy) {
        px = sx;
        g.dy = sy as i8;
        py = 0;
    } else {
        g.dx = 1;
        px = 0;
        py = sy;
    }
    let none = |p: &Pos| p.x == -1 && p.y == -1;
    loop {
        let count = list.goals.len() as i16 + list.extra;
        iter += 1;
        if count > MAX_GOALS || iter > MAX_STEPS {
            return false;
        }
        let mut cur = g;
        cur.run = run;
        cur.look = look;
        let mut last2 = NONE;
        let mut last1 = NONE;
        let mut p = cur.pos;
        let (mut bend, mut blocked, mut found) = (false, false, false);
        while !blocked && !found {
            p.x -= i16::from(cur.dx);
            p.y -= i16::from(cur.dy);
            iter += 1;
            if p.x == from.x && p.y == from.y {
                found = true;
            } else if !walkable(map, p.x, p.y, mode) {
                blocked = true;
            } else if (list.unconstrained || map.side(p.x, p.y) != 0) && walkable(map, p.x - px, p.y - py, mode) {
                last2 = last1;
                last1 = p;
                turn_sub(map, rng, &mut last1, &cur);
                let d = (p.x.wrapping_sub(from.x)).wrapping_mul(i16::from(cur.dx).abs())
                    .wrapping_add((p.y.wrapping_sub(from.y)).wrapping_mul(i16::from(cur.dy).abs()));
                let s = d.signum();
                if s != i16::from(cur.dy) + i16::from(cur.dx) && s != 0 {
                    bend = true;
                    break;
                }
            }
        }
        if found {
            list.push(cur);
            let head = list.goals[0].pos;
            straight(list, map, from, head, run, 0);
            return true;
        }
        let mut n = Goal::new();
        let mut stuck = false;
        if bend {
            list.push(cur);
            n.pos = if none(&last2) { last1 } else { last2 };
        } else if none(&last1) {
            if none(&last2) {
                stuck = true;
            } else {
                list.push(cur);
                n.pos = last2;
            }
        } else {
            list.push(cur);
            n.pos = last1;
        }
        if stuck {
            // A dead end right at the start of this goal: turn the other way, at random (the goal is dropped).
            n.pos = cur.pos;
            let flip = |base: i16, r: i32| if r % 2 == 0 { base } else { -base };
            if cur.dx == 0 {
                n.dx = if px == 0 { flip(1, rng.next()) } else { flip(px, rng.next()) } as i8;
                n.dy = 0;
                px = 0;
                py = sy;
            } else {
                n.dy = if py == 0 { flip(1, rng.next()) } else { flip(py, rng.next()) } as i8;
                n.dx = 0;
                py = 0;
                px = sx;
            }
        } else {
            sx = (n.pos.x - from.x).signum();
            sy = (n.pos.y - from.y).signum();
            let pick = |s: i16, rng: &mut GameRng| if s != 0 { s as i8 } else if rng.next() & 1 != 0 { 1 } else { -1 };
            if cur.dx == 0 {
                n.dx = pick(sx, rng);
                px = 0;
                py = sy;
            } else {
                n.dy = pick(sy, rng);
                py = 0;
                px = sx;
            }
        }
        g = n;
    }
}

/// `0x563DB0`(from, to, run, look, mode): when `from` lies within the rows the river covers between the two
/// columns, first go to the nearest walkable tile beyond the river rows on `from`'s side (searching column by
/// column towards `to`), then [`leg`] twice; else one [`leg`]. Always returns true (the legs' results are
/// dropped). The column search never ends when `from.x == to.x` and that column has no walkable tile there
/// (BUGS.md GM1); `None` is returned after `max_columns` columns instead.
#[allow(clippy::too_many_arguments)]
pub fn river_leg(list: &mut GoalList, map: &Map, rng: &mut GameRng, from: Pos, to: Pos, run: u8, look: u8, mode: u8) -> Option<bool> {
    let sx = i32::from(to.x - from.x).signum();
    let (lo, hi) = if to.x > from.x { (from.x / 5, to.x / 5) } else { (to.x / 5, from.x / 5) };
    let (mut minr, mut maxr) = (0x27i32, 0i32);
    for c in lo..=hi {
        let b = map.bands.get(c as usize).copied().unwrap_or(crate::map::NO_RIVER);
        if b.slanted() {
            let r2 = i32::from(b.step) + b.row();
            minr = minr.min(r2);
            maxr = maxr.max(r2);
        }
        minr = minr.min(b.row());
        maxr = maxr.max(b.row());
    }
    let (top, bot) = (minr * 5, maxr * 5 + 5);
    if top <= i32::from(from.y) && i32::from(from.y) <= bot {
        let mut side = i32::from(map.side(from.x, from.y));
        if side == 0 {
            side = i32::from(map.side(to.x, to.y));
            if side == 0 {
                side = 1;
            }
        }
        let mut off: i32 = 0;
        let mut p = Pos { x: -1, y: -1, sx: -1, sy: -1 };
        let mut columns = 0;
        'outer: loop {
            let mut step = (side * 5) as i16;
            loop {
                p.x = (i32::from(from.x) + off) as i16;
                p.y = (if side == 1 { bot } else { top }) as i16 + step;
                if map.tile(p.x.into(), p.y.into()).is_none() {
                    break;
                }
                if walkable(map, p.x, p.y, 1) {
                    pavement_sub(map, rng, &mut p);
                    break 'outer;
                }
                step += side as i16;
            }
            off += sx;
            columns += 1;
            if columns > 1000 {
                return None;
            }
        }
        leg(list, map, rng, p, to, run, look, mode);
        leg(list, map, rng, from, p, run, look, mode);
    } else {
        leg(list, map, rng, from, to, run, look, mode);
    }
    Some(true)
}

/// `0x5643A0`(from, to): the bridge to cross the river by — the first column, from `from`'s towards `to`'s side
/// and then the other way, whose river block (not slanted) has block type 0x25. The point is the bridge block's
/// near edge (x = 5c, or 5c + 4 when the bridge lies west of `from`'s column) in the river row's middle tile
/// (5·row + 2), sub-tile position through [`pavement_sub`].
pub fn bridge(map: &Map, rng: &mut GameRng, from: Pos, to: Pos) -> Option<Pos> {
    let mut dir = i32::from(to.x - from.x).signum();
    if dir == 0 {
        dir = 1;
    }
    let c0 = i32::from(from.x / 5);
    let test = |c: i32| -> Option<Pos> {
        let b = map.bands.get(c as usize).copied().unwrap_or(crate::map::NO_RIVER);
        (!b.slanted() && map.block(c, b.row()).is_some_and(|k| k.kind == 0x25)).then(|| {
            let d = if c == c0 { 1 } else { (c - c0).signum() };
            let x = if d == 1 { c * 5 } else { c * 5 + 4 };
            Pos { x: x as i16, y: (((b.value >> 1) & 0x7F) * 5 + 2) as i16, sx: 0x30, sy: 0x30 }
        })
    };
    let mut found = None;
    for back in [false, true] {
        let mut c = c0;
        while found.is_none() && (0..map.blocks_w).contains(&c) {
            found = test(c);
            c += if back { -dir } else { dir };
        }
        if found.is_some() {
            break;
        }
    }
    let mut p = found.unwrap_or(NONE);
    pavement_sub(map, rng, &mut p);
    found.map(|_| p)
}

/// `0x5642C0`(from, to, run, look, mode): same tile → [`straight`]; on different river sides → via the [`bridge`]
/// (both halves recursively; false without a bridge); else [`river_leg`].
#[allow(clippy::too_many_arguments)]
pub fn walk(list: &mut GoalList, map: &Map, rng: &mut GameRng, from: Pos, to: Pos, run: u8, look: u8, mode: u8) -> bool {
    if from.x == to.x && from.y == to.y {
        return straight(list, map, from, to, run, 1);
    }
    let (a, b) = (map.side(to.x, to.y), map.side(from.x, from.y));
    if a != 0 && b != 0 && a != b {
        let Some(mid) = bridge(map, rng, from, to) else { return false };
        let r = walk(list, map, rng, mid, to, run, look, mode);
        return walk(list, map, rng, from, mid, run, look, mode) & r;
    }
    river_leg(list, map, rng, from, to, run, look, mode).unwrap_or(false)
}

/// `Building_street_door` 0x6071E0: step from a building tile onto the street through one of its doors
/// (docs/systems/pathfinding.md). On the block centre (x % 5 = y % 5 = 2) the position first moves to the centre
/// tile's main tile (kind 2) or one tile west, then `Tile_anchor` 0x5C4610: a linked kind-3 / 9 part moves to its
/// anchor tile ([`crate::map::Tile::anchor`]); the building type is read on that tile (virtual `+0x1C` =
/// `Tile_look` 0x61F7B0 = the tile's own `+0xC`, so the type at `+0x18`, for every tile class, kind 8's 0x781A10
/// included). Kind-8 parts move to [`kind8_anchor`], kinds 6 / 7 to [`kind67_anchor`].
/// On a lot (kind 1) the position first walks the spiral to a tile with a street door. 1 draw, 2 when a door is
/// found.
pub fn street_door(map: &Map, rng: &mut GameRng, p: &mut Pos) -> bool {
    door_step(map, rng, p, 1)
}

/// `Pos_street_spot_far` 0x60B5C0 (fastcall, ECX = the position, changed in place): the spot across the street
/// from a building, for the outside bomb / smash up / torch (docs/systems/order_steps5.md). [`street_door`] runs on
/// a **copy** `d` (failure → 0, `p` unchanged). Then by `d`'s tile column / row inside its block:
/// x % 5 = 0 / 4 → `p` = (x ∓ 1, y) with the sub-tile x mirrored `0x60 − sx`; else y % 5 = 0 / 4 → (x, y ∓ 1),
/// sub-tile y mirrored; else (not on a block edge) [`street_door`] again **on `p` itself** and its result is
/// returned (a second set of draws). On an edge, the shifted spot must be a street tile whose quarter
/// (sub-tile / 0x30, game `+0x1220`) is pavement, else the mirrored sub-tile coordinate goes back to `d`'s (the
/// tile shift stays); then the same test on the result, failing → `p` = `d`. Returns 1.
pub fn street_spot_far(map: &Map, rng: &mut GameRng, p: &mut Pos) -> bool {
    let mut d = *p;
    if !street_door(map, rng, &mut d) {
        return false;
    }
    // Map_tile_at + slot +0x20 (0 = street) + the quarter byte 4·kind + 2·(sx / 0x30) + sy / 0x30 (signed bytes).
    let pave = |q: &Pos| {
        map.tile(q.x.into(), q.y.into()).is_some_and(|t| {
            t.kind == kind::STREET && map.quarter(t.street_kind, i32::from(q.sx / 0x30), i32::from(q.sy / 0x30))
        })
    };
    let mirror = |s: i8| 0x60u8.wrapping_sub(s as u8) as i8;
    let (cx, cy) = (d.x % 5, d.y % 5);
    if cx == 0 || cx == 4 {
        *p = Pos { x: if cx == 0 { d.x - 1 } else { d.x + 1 }, y: d.y, sx: mirror(d.sx), sy: d.sy };
        if !pave(p) {
            p.sx = d.sx;
        }
    } else if cy == 0 || cy == 4 {
        *p = Pos { x: d.x, y: if cy == 0 { d.y - 1 } else { d.y + 1 }, sx: d.sx, sy: mirror(d.sy) };
        if !pave(p) {
            p.sy = d.sy;
        }
    } else {
        return street_door(map, rng, p);
    }
    if !pave(p) {
        *p = d;
    }
    true
}

/// `Building_road_door` 0x60C0D0: [`street_door`] for vehicles — the street tile next to the door must have bit 1
/// of `+0x28` (road) instead of bit 0 (pavement); the same draws (1, 2 when a door is found). Unlike it, no lot
/// search and no `Tile_anchor` (the centre tile only moves to the main tile / one west; checked in the
/// decompile of 0x60C0D0, run 10).
pub fn road_door(map: &Map, rng: &mut GameRng, p: &mut Pos) -> bool {
    door_step(map, rng, p, 2)
}

/// `Pos_has_door_street` 0x60DB50: a building tile (kind 1..=10) one of whose doors (the type's four door bytes,
/// read as in [`street_door`]) opens onto a street tile with pavement (`+0x28` bit 0, the street kind has a pavement
/// quarter). No draws.
pub fn has_door_street(map: &Map, x: i32, y: i32) -> bool {
    let Some(t) = map.tile(x, y).filter(|t| (1..=10).contains(&t.kind)) else { return false };
    let doors = map.doors.get(usize::from(t.building_type)).copied().unwrap_or([-1; 4]);
    (0..4).any(|dir| {
        let (dx, dy) = [(-1, 0), (0, 1), (0, -1), (1, 0)][dir];
        doors[dir] != -1
            && map.tile(x + dx, y + dy).is_some_and(|n| {
                n.kind == kind::STREET && n.flags28 & 1 != 0 && map.kind_has_pavement(n.street_kind)
            })
    })
}

/// `Pos_has_door` 0x60A510: as `Pos_building_enterable` 0x609CF0 without the flag / busy tests and the random
/// start side: a building tile (kind 1..=10; on the block centre the main tile of a kind-2 centre, else the tile
/// west of it) one of whose doors (sides 0..3 in order) opens onto a street tile with pavement (`+0x28` bit 0, the
/// street kind has a pavement quarter). No draws.
pub fn pos_has_door(map: &Map, x: i32, y: i32) -> bool {
    let ok = |t: &&crate::map::Tile| (1..=10).contains(&t.kind);
    let Some(mut t) = map.tile(x, y).filter(ok) else { return false };
    let (mut x, mut y) = (x, y);
    if x % 5 == 2 && y % 5 == 2 {
        (x, y) = if t.kind == kind::CENTRE { (i32::from(t.main.0), i32::from(t.main.1)) } else { (x - 1, y) };
        let Some(n) = map.tile(x, y).filter(ok) else { return false };
        t = n;
    }
    let doors = map.doors.get(usize::from(t.building_type)).copied().unwrap_or([-1; 4]);
    (0..4).any(|side| {
        let (dx, dy) = [(-1, 0), (0, 1), (0, -1), (1, 0)][side];
        doors[side] != -1
            && map.tile(x + dx, y + dy).is_some_and(|n| {
                n.kind == kind::STREET && n.flags28 & 1 != 0 && map.kind_has_pavement(n.street_kind)
            })
    })
}

/// The position bytes `+4` / `+5` of the tile at map (x, y) (unsigned bytes), (x, y) itself off the map: where the
/// door searches 0x5C4950 / 0x5C4700 / 0x5C4A60 start (they take the tile, not a position).
fn own_bytes(map: &Map, x: i32, y: i32) -> (i32, i32) {
    map.own_xy(x, y).unwrap_or((x, y))
}

/// `Tile_anchor` 0x5C4610 of map position (x, y) (the tile `Map_tile_at` gives there; its kind is vt `+0x20`, which
/// a linked part forwards to its anchor):
/// - kinds 3 / 9: a linked part (vt `+0x11C` = its anchor `+0x6C`) gives the anchor's own position bytes `+4` /
///   `+5` ([`Map::linked_anchor_bytes`]); an anchor (vt `+0x11C` = 0) leaves (x, y) as it is;
/// - kind 6: 0x5C4950, kind 7: `Charity_type` 0x55EBD0 of the tile, then 0x5C4700, kind 8: `Kind8_subtype` 0x6FD860,
///   then 0x5C4A60 ([`kind67_anchor`] / [`kind8_anchor`], from the tile's own bytes);
/// - any other kind: (x, y).
///
/// Without the door records (no assets) a kind-6 / 7 tile gives (x, y): a port-only case (the original loads the
/// door bytes with the look records before any map exists). The two differ from "the building's anchor tile" only when position bytes are not the tile's position
/// (docs/BUGS.md GX5): run 35 I emulator `anch` / `gx5_anch` (Week 25.011, 68 positions of kinds 3 / 6 / 7 / 8, with
/// and without other bytes), `crates/sim/tests/run35_gx5.rs`. No draws.
pub fn tile_anchor(map: &Map, x: i32, y: i32) -> (i32, i32) {
    let Some(t) = map.tile(x, y) else { return (x, y) };
    match t.kind {
        3 | 9 => map.linked_anchor_bytes(x, y).unwrap_or((x, y)),
        6 | 7 if map.doors.is_empty() => (x, y),
        6 | 7 => kind67_anchor(map, x, y, t.kind, t.sub44),
        8 => kind8_anchor(map, x, y, t.sub44),
        _ => (x, y),
    }
}

/// The 3 × 3 neighbour orders of `Kind8_anchor` 0x5C4A60 (tables 0x7A45D0 / 0x7A4718: x / y offsets inside the
/// block for each position of the inner 3 × 3).
const K8_DX: [[i32; 9]; 9] = [
    [1, 2, 3, 1, 1, 2, 3, 3, 2],
    [2, 1, 3, 1, 2, 3, 2, 1, 3],
    [3, 1, 2, 3, 3, 2, 1, 1, 2],
    [1, 1, 1, 2, 2, 2, 3, 3, 3],
    [2, 2, 2, 1, 3, 1, 3, 1, 3],
    [3, 3, 3, 2, 2, 2, 1, 1, 1],
    [1, 2, 3, 1, 1, 2, 3, 3, 2],
    [2, 3, 1, 1, 2, 3, 2, 1, 3],
    [3, 2, 1, 3, 3, 2, 1, 1, 2],
];
const K8_DY: [[i32; 9]; 9] = [
    [1, 1, 1, 2, 3, 3, 3, 2, 2],
    [1, 1, 1, 2, 2, 2, 3, 3, 3],
    [1, 1, 1, 2, 3, 3, 3, 2, 2],
    [2, 3, 1, 3, 2, 1, 2, 3, 1],
    [2, 1, 3, 2, 2, 1, 1, 3, 3],
    [2, 3, 1, 3, 2, 1, 2, 3, 1],
    [3, 3, 3, 2, 1, 1, 1, 2, 2],
    [3, 3, 3, 2, 2, 2, 1, 1, 1],
    [3, 3, 3, 2, 1, 1, 1, 2, 2],
];

/// `Kind8_anchor` 0x5C4A60 for the kind-8 tile at (x, y) with sub-type `sub` (`+0x44`): the smallest (x, then y)
/// tile of its neighbour order ([`K8_DX`] / [`K8_DY`]) that is kind 8 with the same sub-type and [`pos_has_door`];
/// else the first such tile of the block (x outer, y inner) without the door test; else (bx + 5, by + 5). Tiles
/// outside the inner 3 × 3 of a block would index outside the tables in the original ("no neighbours" here);
/// unreachable: save probe run 50 d2 (517 saves, 150 780 kind 6/7/8 tiles): every one lies in, and has position
/// bytes in, the inner 3 × 3, and the callers pass such a tile (or `(bx + 1, by + 1)`). The block and the table row come from the **position bytes** `+4` / `+5` of the tile at (x, y)
/// (0x5C4A60 takes the tile, [`own_bytes`]); the candidates are looked up by map position (`Map_tile_at`). The two
/// differ only when the tile's bytes are not its position (docs/BUGS.md GX5; run 35 I emulator `gx5_anch`: a kind-8
/// tile with the bytes of a tile in another block anchors in that block, or at (bx + 5, by + 5) of it).
/// Used by `population_week::Kind8Anchors`. (An emulated original without the look records loaded,
/// i.e. no door bytes, anchors these groups at the block-scan tile; the saved police kind-8 records and residents'
/// homes sit on the door-test anchor.) No draws.
pub fn kind8_anchor(map: &Map, x: i32, y: i32, sub: u8) -> (i32, i32) {
    let (x, y) = own_bytes(map, x, y);
    let (bx, by) = (x / 5 * 5, y / 5 * 5);
    let (mut ax, mut ay) = (bx + 5, by + 5);
    let same = |cx: i32, cy: i32| map.tile(cx, cy).is_some_and(|t| t.kind == 8 && t.sub44 == sub);
    let mut found = false;
    let (lx, ly) = (x % 5 - 1, y % 5 - 1);
    if (0..3).contains(&lx) && (0..3).contains(&ly) {
        let row = (ly * 3 + lx) as usize;
        for k in 0..9 {
            let (cx, cy) = (K8_DX[row][k] + bx, K8_DY[row][k] + by);
            if same(cx, cy) && pos_has_door(map, cx, cy) {
                found = true;
                if cx < ax || (cx == ax && cy < ay) {
                    (ax, ay) = (cx, cy);
                }
            }
        }
    }
    if !found {
        'scan: for i in 0..5 {
            for j in 0..5 {
                if same(bx + i, by + j) {
                    (ax, ay) = (bx + i, by + j);
                    break 'scan;
                }
            }
        }
    }
    (ax, ay)
}

/// `0x5C4950` (kind 6) / `0x5C4700` (kind 7, with `Charity_type` 0x55EBD0 = the tile's `+0x44`): the anchor of a
/// kind-6 / 7 building part at (x, y) for `Tile_anchor` 0x5C4610. As [`kind8_anchor`]'s first pass: the smallest
/// (x, then y) tile of the neighbour order ([`K8_DX`] / [`K8_DY`]) with the same kind (kind 7: also the same
/// `+0x44`, `sub`) and [`pos_has_door`]; else (bx + 5, by + 5). Unlike kind 8 there is **no** fallback block scan.
/// Tiles outside the inner 3 × 3 index outside the tables in the original (unreachable, see [`kind8_anchor`]; "no neighbours" here;
/// `Tile_anchor` callers pass the centre or the tile west of it). As [`kind8_anchor`] the block and the row come
/// from the tile's own bytes `+4` / `+5` ([`own_bytes`]; run 35 I emulator `gx5_anch`). No draws. Decoded run 11.
pub fn kind67_anchor(map: &Map, x: i32, y: i32, k: u8, sub: u8) -> (i32, i32) {
    let (x, y) = own_bytes(map, x, y);
    let (bx, by) = (x / 5 * 5, y / 5 * 5);
    let (mut ax, mut ay) = (bx + 5, by + 5);
    let (lx, ly) = (x % 5 - 1, y % 5 - 1);
    if (0..3).contains(&lx) && (0..3).contains(&ly) {
        let row = (ly * 3 + lx) as usize;
        for i in 0..9 {
            let (cx, cy) = (K8_DX[row][i] + bx, K8_DY[row][i] + by);
            let same = map.tile(cx, cy).is_some_and(|t| t.kind == k && (k != 7 || t.sub44 == sub));
            if same && pos_has_door(map, cx, cy) && (cx < ax || (cx == ax && cy < ay)) {
                (ax, ay) = (cx, cy);
            }
        }
    }
    (ax, ay)
}

fn door_step(map: &Map, rng: &mut GameRng, p: &mut Pos, mask: u8) -> bool {
    // Building_street_door only: on a lot (kind 1) first `Spiral_walk` 0x60AD60(x, y, 200, 160) with callback
    // 0x60DB10, which moves the position to every cell it visits and stops at the first one with
    // [`has_door_street`] (when none: the last cell of the walk, outside the map).
    if mask == 1 && map.tile(p.x.into(), p.y.into()).is_some_and(|t| t.kind == 1) {
        let size = map.rule_size();
        crate::territory::ring_walk(p.x.into(), p.y.into(), size.tiles_w() as i32, size.tiles_h() as i32, |x, y| {
            p.x = x as i16;
            p.y = y as i16;
            !has_door_street(map, x, y)
        });
    }
    let Some(t) = map.tile(p.x.into(), p.y.into()) else { return false };
    if !(1..=10).contains(&t.kind) {
        return false;
    }
    let mut t = *t;
    if p.x % 5 == 2 && p.y % 5 == 2 {
        if t.kind == kind::CENTRE {
            p.x = t.main.0;
            p.y = t.main.1;
        } else {
            p.x -= 1;
        }
        // Only Building_street_door 0x6071E0 (mask 1) then calls Tile_anchor 0x5C4610 on the new position; the
        // road version 0x60C0D0 does not. Kinds 3 / 9: a linked part moves to its anchor tile (virtual +0x11C);
        // kind 8: Kind8_subtype 0x6FD860 + Kind8_anchor 0x5C4A60 ([`kind8_anchor`]); kinds 6 / 7: 0x5C4950 /
        // Charity_type + 0x5C4700 ([`kind67_anchor`]).
        if mask == 1 {
            let (ax, ay) = tile_anchor(map, p.x.into(), p.y.into());
            p.x = ax as i16;
            p.y = ay as i16;
        }
        let Some(a) = map.tile(p.x.into(), p.y.into()) else { return false };
        t = *a;
    }
    door_scan(map, rng, p, t.building_type, mask)
}

/// The door scan of `Building_street_door` 0x6071E0 / `Pos_street_spot` 0x607530 / `Building_road_door` 0x60C0D0
/// on a building of type `building_type` at `p` (after the lot walk and the block-centre step): `rand() & 3` start
/// side, then up to two `rand() % 12` for the sub-tile; `p` moves onto the street tile found.
pub fn door_scan(map: &Map, rng: &mut GameRng, p: &mut Pos, building_type: u16, mask: u8) -> bool {
    let doors = map.doors.get(usize::from(building_type)).copied().unwrap_or([-1; 4]);
    let mut dir = (rng.next() & 3) as usize;
    let mut found = None;
    for _ in 0..4 {
        let door = doors[dir];
        if door != -1 {
            let (dx, dy, set_x, set_y) = match dir {
                0 => (-1, 0, -1, door),
                1 => (0, 1, door, -1),
                2 => (0, -1, door, -1),
                _ => (1, 0, -1, door),
            };
            if map.tile(i32::from(p.x + dx), i32::from(p.y + dy)).is_some_and(|n| {
                n.kind == kind::STREET && n.flags28 & mask != 0 && map.kind_has_pavement(n.street_kind)
            }) {
                found = Some((dx, dy, set_x, set_y));
                break;
            }
        }
        dir = (dir + 1) & 3;
    }
    let Some((dx, dy, set_x, set_y)) = found else { return false };
    if dx < 0 {
        p.sx = (0x5C - rng.next() % 12) as i8;
    } else if dx > 0 {
        p.sx = (rng.next() % 12 + 4) as i8;
    }
    if dy < 0 {
        p.sy = (0x5C - rng.next() % 12) as i8;
    } else if dy > 0 {
        p.sy = (rng.next() % 12 + 4) as i8;
    }
    p.x += dx;
    p.y += dy;
    if set_x != -1 {
        p.sx = set_x;
    }
    if set_y != -1 {
        p.sy = set_y;
    }
    true
}

/// `Pos_lane_spot` 0x607B10: a lane position on the tile of `p`. Two draws `rand() & 1` set the sub-tile x / y to
/// 0x48 (odd) or 0x18. Street tiles only: street kind 0x14 tries the 4 neighbours (start `rand() & 3`, step ±1 by
/// `rand() & 1`; 0 east, 1 south, 2 west, 3 north) for a road tile (kind 0, `+0x28` bit 1, street kind 0–3 / 8–11)
/// at least 5 tiles inside the map and moves there; then the kerb lane of the street kind of the **last tile
/// looked at** ([`kerb_lane`]; for kind 0x14 that is the last neighbour checked even when none was taken — the
/// original's register reuse; a missing neighbour tile crashes the original, here it is skipped).
pub fn lane_spot(map: &Map, rng: &mut GameRng, p: &mut Pos) {
    p.sx = if rng.next() & 1 != 0 { 0x48 } else { 0x18 };
    p.sy = if rng.next() & 1 != 0 { 0x48 } else { 0x18 };
    let Some(t) = map.tile(p.x.into(), p.y.into()) else { return };
    if t.kind != kind::STREET {
        return;
    }
    let mut last = t.street_kind;
    if t.street_kind == 0x14 {
        let mut dir = rng.next() & 3;
        let step = if rng.next() & 1 != 0 { 1 } else { -1 };
        for _ in 0..4 {
            dir = dir.rem_euclid(4);
            let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][dir as usize];
            let (x, y) = (i32::from(p.x) + dx, i32::from(p.y) + dy);
            if 4 < x && x < map.tiles_w() - 5 && 4 < y && y < map.tiles_h() - 5 {
                if let Some(n) = map.tile(x, y) {
                    last = n.street_kind;
                    if n.kind == kind::STREET && n.flags28 & 2 != 0 && matches!(n.street_kind, 0..=3 | 8..=11) {
                        p.x = x as i16;
                        p.y = y as i16;
                        break;
                    }
                }
            }
            dir += step;
        }
    }
    if let Some((a, b)) = kerb_lane(last) {
        p.sx = a;
        p.sy = b;
    }
}

/// `Pos_random_vehicle_destination` 0x606AF0(from): a random building with a road door for a cruising vehicle.
/// As the civilians' 0x606840 (`behaviour::destination_threshold`, sides, density) but: `x = rand() % (5w − 10) + 5`,
/// `y = rand() % (5h − 10) + 5`, both drawn again while `from` is given and both are within 9 tiles of it; tile kind
/// 1..=11 (slot `+0x20`), slot `+0x88` without 0x4C0, slot `+0xC8` 0, then [`road_door`] on a copy (its moves are
/// dropped). A density-accepted candidate returns immediately. Otherwise, the original keeps the last suitable
/// candidate and, once its wrapping byte counter is greater than 99, returns that fallback; with no suitable
/// candidate it keeps searching (BUGS.md GB1). This port uses `max` as a safety cap and returns the last fallback
/// after that many attempts (or `None` if none was found); it returns at once, without draws, if the door table is
/// absent (`locations.dat` not loaded: no building has a door).
///
/// Fan large city (run 82 g, docs/fan_large_city_step6.md "P5"): with `from` given on a large city the draws are the
/// same but inside a window of the original city's size (200 × 160 tiles, [`vehicle_destination_window`]) round
/// `from`, so a cruise is as long as on the original's city (the router's search box grows with the trip: on the
/// whole Huge map it cost six times the original's per tick). Every city that is not large draws over the map.
pub fn random_vehicle_destination(map: &Map, rng: &mut GameRng, from: Option<Pos>, max: u32) -> Option<Pos> {
    if map.doors.is_empty() {
        return None;
    }
    let (threshold, cross) = crate::behaviour::destination_threshold(rng.next() % 10);
    let (wm, hm, ox, oy) = vehicle_destination_window(map, from);
    let mut found = None;
    let mut attempts: u8 = 0;
    for _ in 0..max {
        // Original 0x606AF0 checks its u8 counter before each candidate. Keep the wrapping increment below: if
        // the first suitable fallback appears after counter wrap, search until the counter again exceeds 99.
        if attempts > 99 && found.is_some() {
            return found;
        }
        let (mut x, mut y);
        let mut redraws = 0;
        loop {
            x = (rng.next() % wm + ox) as i16;
            y = (rng.next() % hm + oy) as i16;
            redraws += 1;
            match from {
                Some(f) if (x - f.x).abs() <= 9 && (y - f.y).abs() < 10 && redraws < 100_000 => {}
                _ => break,
            }
        }
        let mut accept = false;
        let ok = vehicle_destination_tile_eligible(map, x, y)
            && road_door(map, rng, &mut Pos { x, y, sx: 0x30, sy: 0x30 });
        if ok {
            let side_ok = cross
                || from.is_none_or(|f| {
                    let (d, s) = (map.side(x, y), map.side(f.x, f.y));
                    d == 0 || s == 0 || d == s
                });
            if side_ok {
                let density = map.block_of(x, y).map_or(0, |b| b.density);
                if threshold < density && (rng.next() & 0xFF) < i32::from(density) {
                    accept = true;
                }
                found = Some(Pos { x, y, sx: 0x30, sy: 0x30 });
            }
        }
        attempts = attempts.wrapping_add(1);
        if accept {
            return found;
        }
    }
    found
}

/// The original calls the tile's `+0x20`, `+0x88` and `+0xC8` virtuals before checking its road door. Linked kind-3 / 9
/// tiles forward those virtuals to their anchor (`Map::virtual_tile`); applying the raw part's flags could call the
/// door finder on a tile the original rejects.
fn vehicle_destination_tile_eligible(map: &Map, x: i16, y: i16) -> bool {
    map.virtual_tile(i32::from(x), i32::from(y)).is_some_and(|t| {
        (1..12).contains(&(t.kind as i8)) && ((t.bits38 >> 3) & 0xFFFF_07FF) & 0x4C0 == 0 && t.bits38 & 7 == 0
    })
}

/// The draw ranges of [`random_vehicle_destination`]: (x modulus, y modulus, x offset, y offset). The original's
/// `5w − 10`, `5h − 10`, 5, 5; on a Fan large city with `from` given, a window of [`MapSize::FIXED`]'s tiles round
/// `from` (moved inside the map's 5-tile border).
fn vehicle_destination_window(map: &Map, from: Option<Pos>) -> (i32, i32, i32, i32) {
    let (wm, hm) = ((map.blocks_w * 5 - 10).max(1), (map.blocks_h * 5 - 10).max(1));
    match from {
        Some(f) if map.size().is_large() => {
            let (fw, fh) = crate::map_size::MapSize::FIXED.tiles();
            let (ww, wh) = (wm.min(fw as i32 - 10), hm.min(fh as i32 - 10));
            let ox = (i32::from(f.x) - ww / 2).clamp(5, 5 + wm - ww);
            let oy = (i32::from(f.y) - wh / 2).clamp(5, 5 + hm - wh);
            (ww, wh, ox, oy)
        }
        _ => (wm, hm, 5, 5),
    }
}

/// `Path_plan` 0x564060(from, to, run, look): the whole path of a person (docs/systems/pathfinding.md). Returns
/// the original's result (1 = planned; 0 when a building has no usable door or a search gave up — the goals made
/// so far stay in the list either way). With two buildings the end's door result replaces the start's (BUGS.md
/// GM2); [`plan_with`] can fix that.
pub fn plan(list: &mut GoalList, map: &Map, rng: &mut GameRng, from: Pos, to: Pos, run: u8, look: u8) -> bool {
    plan_with(list, map, rng, from, to, run, look, FIX_GM2.load(std::sync::atomic::Ordering::Relaxed))
}

static FIX_GM2: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GM2 correction used by [`plan`]. Original behavior remains the simulation default.
pub fn set_fix_gm2(on: bool) {
    FIX_GM2.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// [`plan`] with the option `fix_gm2`: a start building without a usable door makes the result 0 too.
#[allow(clippy::too_many_arguments)]
pub fn plan_with(list: &mut GoalList, map: &Map, rng: &mut GameRng, from: Pos, to: Pos, run: u8, look: u8, fix_gm2: bool) -> bool {
    if from.x == to.x && from.y == to.y {
        return straight(list, map, from, to, run, 0);
    }
    let mut ok = true;
    let (mut f, mut t) = (from, to);
    let building = |p: &Pos| map.tile(p.x.into(), p.y.into()).is_some_and(|t| t.is_building());
    let (mut from_b, mut to_b, mut from_snapped, mut to_snapped) = (false, false, false, false);
    // No door: `Tile_anchor` 0x5C4610 moves the tile to the building's anchor (always "found", the sub-tile bytes
    // kept) and a second try, which draws again (run 36 F4: the lieutenant cases of `melee_golden::tail_foot_golden`,
    // a multi-tile building whose first door search fails; before, the second try searched the same tile).
    let door = |rng: &mut GameRng, p: &mut Pos| {
        street_door(map, rng, p) || {
            let (x, y) = tile_anchor(map, p.x.into(), p.y.into());
            (p.x, p.y) = (x as i16, y as i16);
            street_door(map, rng, p)
        }
    };
    if building(&f) {
        ok = door(rng, &mut f);
        from_b = true;
    } else if !map.on_pavement(f) {
        from_snapped = true;
        snap_to_street(map, rng, &mut f, to);
    }
    if building(&t) {
        let d = door(rng, &mut t);
        ok = if fix_gm2 { ok && d } else { d };
        to_b = true;
    } else if !map.on_pavement(t) {
        to_snapped = true;
        snap_to_street(map, rng, &mut t, from);
    }
    let near = |a: i32| a.abs() < 0x1E0;
    let dxs = (i32::from(to.x) - i32::from(from.x)) * 96 - i32::from(from.sx) + i32::from(to.sx);
    let dys = (i32::from(to.y) - i32::from(from.y)) * 96 - i32::from(from.sy) + i32::from(to.sy);
    if !from_b && !to_b && (from_snapped || to_snapped) && near(dxs) && near(dys) && street_rect(map, from, to) {
        straight(list, map, from, to, run, 0);
        return ok;
    }
    if t != to {
        ok &= straight(list, map, t, to, run, 1);
    }
    ok &= walk(list, map, rng, f, t, run, look, 1);
    if f != from {
        ok &= straight(list, map, from, f, run, 1);
    }
    ok
}

/// `0x60C3C0`: every tile of the rectangle between two positions is a street tile of street kind ≤ 0x36.
fn street_rect(map: &Map, a: Pos, b: Pos) -> bool {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    (x0..=x1).all(|x| {
        (y0..=y1).all(|y| map.tile(x.into(), y.into()).is_some_and(|t| t.kind == kind::STREET && t.street_kind <= 0x36))
    })
}

/// A vehicle way-point (0x18-byte node of the queue `+0x114`; pool 0x7A5920): `+0` kind (0 straight along x / y,
/// 1 drive to a point, 2 stop on the tile, 3 stop, 4 like 0), `+2` position, `+8`, `+9` (kind 1: `+8` the maneuver;
/// kind 2: `+8` wait ticks), `+0xA`, `+0xB` direction of a straight way-point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waypoint {
    pub kind: u8,
    pub pos: Pos,
    pub b8: u8,
    pub b9: u8,
    pub dx: i8,
    pub dy: i8,
}

/// `Vehicle_add_stop` 0x5F6410(pos, wait, b9, cur): append to the way-point queue a kind-1 way-point to `pos` with
/// `+8` = 4 when `cur` and `pos` share exactly one tile coordinate, then a kind-1 way-point with `+8` = 2 and a
/// kind-2 way-point (`+8` = wait, `+9` = b9), all at `pos`. No random numbers.
pub fn add_stop(queue: &mut Vec<Waypoint>, pos: Pos, wait: u8, b9: u8, cur: Pos) {
    let wp = |kind, b8, b9| Waypoint { kind, pos, b8, b9, dx: 0, dy: 0 };
    if (cur.x == pos.x) != (cur.y == pos.y) {
        queue.push(wp(1, 4, 0));
    }
    queue.push(wp(1, 2, 0));
    queue.push(wp(2, wait, b9));
}

/// The lane position of a vehicle stopping on a kerb tile (by street kind; 0x5F2F60, 0x6161E0, 0x607B10).
pub fn kerb_lane(street_kind: u8) -> Option<(i8, i8)> {
    match street_kind {
        0 | 8 => Some((0x48, 0x18)),
        1 | 9 => Some((0x18, 0x48)),
        2 | 10 => Some((0x48, 0x48)),
        3 | 11 => Some((0x18, 0x18)),
        _ => None,
    }
}

/// `Vehicle_find_stop` 0x6161E0 when the vehicle's way-point queue holds no straight way-point (kind 0): a square
/// spiral from `start` for a free kerb tile to stop on (docs/systems/pathfinding.md §2). `heading` = vehicle
/// `+0x4A`, `dirs` = its template's facing count, `tile` = the tile it stands on (`+0x124`). The first direction
/// comes from the heading (0 → north, n/4 → east, n/2 → south, 3n/4 → west), else from the tile's street kind, else
/// at random (`rand() & 1` odd → along x with sign `rand() & 1`, even → along y). The spiral turns clockwise, its
/// runs grow by one every second turn; a tile qualifies when it is a street tile at least 5 tiles inside the map,
/// not the start, `+0x2C` without 0x10 / 0x20 / 0x40 / 0x80 and of street kind 0–3 / 8–11 whose neighbour on the road
/// side is a street tile without 0x20 / 0x40 / 0x80. Returns whether one was found within 10 000 steps and where
/// the search stopped (sub-tile = [`kerb_lane`] when found).
pub fn find_stop_spiral(map: &Map, rng: &mut GameRng, heading: u8, dirs: u8, tile: Option<&crate::map::Tile>, start: Pos) -> (bool, Pos) {
    let coin = |rng: &mut GameRng| if rng.next() & 1 != 0 { 1i8 } else { -1 };
    let random = |rng: &mut GameRng| if rng.next() & 1 != 0 { (coin(rng), 0i8) } else { (0, coin(rng)) };
    let (mut dx, mut dy): (i8, i8) = if heading == 0 {
        (0, -1)
    } else if dirs >> 2 == heading {
        (1, 0)
    } else if dirs >> 1 == heading {
        (0, 1)
    } else if ((u32::from(dirs) * 3) >> 2) as u8 == heading {
        (-1, 0)
    } else {
        match tile.map(|t| t.street_kind) {
            Some(0 | 8) => (0, 1),
            Some(1 | 9) => (0, -1),
            Some(2 | 10) => (1, 0),
            Some(3 | 11) => (-1, 0),
            _ => random(rng),
        }
    };
    let (xmax, ymax) = (map.tiles_w() - 5, map.tiles_h() - 5);
    let mut out = start;
    let (mut run, mut steps, mut grow) = (1, 0, false);
    let free = |x: i32, y: i32| map.tile(x, y).is_some_and(|n| n.kind == kind::STREET && n.flags2c & 0xE0 == 0);
    for _ in 0..10_000 {
        out.x += i16::from(dx);
        out.y += i16::from(dy);
        let (x, y) = (i32::from(out.x), i32::from(out.y));
        let mut found = false;
        if (out.x != start.x || out.y != start.y) && 4 < x && x < xmax && 4 < y && y < ymax {
            if let Some(t) = map.tile(x, y).filter(|t| t.kind == kind::STREET && t.flags2c & 0xE0 == 0) {
                let side = match t.street_kind {
                    0 | 8 => Some((1, 0)),
                    1 | 9 => Some((-1, 0)),
                    2 | 10 => Some((0, 1)),
                    3 | 11 => Some((0, -1)),
                    _ => None,
                };
                if let Some((sx, sy)) = side {
                    found = t.flags2c & 0x10 == 0 && free(x + sx, y + sy);
                }
            }
        }
        steps += 1;
        if steps == run {
            steps = 0;
            if grow {
                run += 1;
            }
            if dx == 0 {
                dx = if dy < 1 { 1 } else { -1 };
                dy = 0;
            } else {
                dy = if dx < 1 { -1 } else { 1 };
                dx = 0;
            }
            grow = !grow;
        }
        if found {
            if let Some((a, b)) = map.tile(x, y).and_then(|t| kerb_lane(t.street_kind)) {
                out.sx = a;
                out.sy = b;
            }
            return (true, out);
        }
    }
    (false, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn pos(s: &str) -> Pos {
        let v: Vec<i32> = s.split(',').map(|x| x.parse().unwrap()).collect();
        Pos { x: v[0] as i16, y: v[1] as i16, sx: v[2] as i8, sy: v[3] as i8 }
    }

    #[test]
    fn west_edge_walk_uses_the_flat_block_index_for_the_first_axis() {
        let mut map = Map::from_spec("size 1 2");
        map.blocks[0].kind = 0x25;
        map.tile_mut(0, 6).unwrap().kind = kind::STREET;
        map.quarters.fill(1);
        let from = Pos { x: -5, y: 5, sx: 16, sy: 16 };
        let to = Pos { x: 0, y: 6, ..from };
        let mut list = GoalList::default();
        assert!(straight(&mut list, &map, from, to, 0, 1));
        assert_eq!(list.goals[0].pos, Pos { x: 0, ..from });
        // One more block west puts the flat index before the very first block.
        let outside = Pos { x: -10, ..from };
        let mut list = GoalList::default();
        assert!(straight(&mut list, &map, outside, to, 0, 1));
        assert_eq!(list.goals[0].pos, Pos { y: 6, ..outside });
    }

    fn draw_count(start: u32, rng: &GameRng) -> u32 {
        let mut probe = GameRng::new(start);
        let mut n = 0;
        while probe.seed != rng.seed {
            probe.next();
            n += 1;
            assert!(n < 1_000_000);
        }
        n
    }

    fn vehicle_destination_map() -> Map {
        Map::from_spec(include_str!("path_maps/town4.txt"))
    }

    #[test]
    fn vehicle_destination_returns_density_accepted_candidate_immediately() {
        let mut map = vehicle_destination_map();
        for block in &mut map.blocks {
            block.density = 200;
        }
        let mut rng = GameRng::new(3039);
        let from = Pos { x: 0, y: 0, sx: 48, sy: 48 };
        assert_eq!(
            random_vehicle_destination(&map, &mut rng, Some(from), 100),
            Some(Pos { x: 11, y: 7, sx: 48, sy: 48 }),
        );
        assert_eq!(draw_count(3039, &rng), 16, "the accepted candidate must return without another search");
    }

    #[test]
    fn vehicle_destination_tile_gate_uses_linked_anchor_flags() {
        let mut map = Map::from_spec("size 2 1");
        {
            let mut part = map.tile_mut(2, 2).unwrap();
            part.kind = 3;
            part.bits38 = 0x800;
            part.anchor = Some((3, 3));
        }
        {
            let mut anchor = map.tile_mut(3, 3).unwrap();
            anchor.kind = 3;
            anchor.bits38 = 0x200;
        }

        let raw = map.tile(2, 2).unwrap();
        assert!((1..12).contains(&(raw.kind as i8)));
        assert_eq!(((raw.bits38 >> 3) & 0xFFFF_07FF) & 0x4C0, 0);
        assert_eq!(raw.bits38 & 7, 0);
        assert!(!vehicle_destination_tile_eligible(&map, 2, 2));
    }

    #[test]
    fn vehicle_destination_exhaustion_returns_fallback_after_byte_counter_wrap() {
        let mut map = Map::from_spec("size 4 4");
        map.doors = vec![[-1; 4]; 2];
        map.doors[1][3] = 0;
        map.quarters[0] = 1;
        for y in 0..map.tiles_h() {
            for x in 0..map.tiles_w() {
                map.tile_mut(x, y).unwrap().kind = 0;
            }
        }
        {
            let mut t = map.tile_mut(14, 10).unwrap();
            t.kind = 1;
            t.building_type = 1;
        }
        {
            let mut t = map.tile_mut(15, 10).unwrap();
            t.kind = kind::STREET;
            t.flags28 = 2;
            t.street_kind = 0;
        }

        // Seed 401's first suitable candidate is on attempt 257. The original u8 counter has wrapped by then,
        // so it continues through attempt 356 (counter 100) and returns that fallback when max is exhausted.
        let mut rng = GameRng::new(401);
        assert_eq!(
            random_vehicle_destination(&map, &mut rng, None, 356),
            Some(Pos { x: 14, y: 10, sx: 48, sy: 48 }),
        );
        assert!(draw_count(401, &rng) > 700, "must continue past the first counter wrap");
    }

    /// Every case of `path_maps/cases.txt` against the original's results in `path_maps/golden.txt` (made by
    /// `tools/mapcase.py`: the original functions run in the p-code emulator on the same maps).
    #[test]
    fn path_finder_matches_the_original() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let golden_text = include_str!(concat!(env!("OUT_DIR"), "/fixtures/src/path_maps/golden.txt"));
        if golden_text.trim().is_empty() {
            eprintln!("skipped: no path-finder goldens here (tools/mapcase.py)");
            return;
        }
        let golden: HashMap<String, String> = golden_text.lines()
            .map(|l| (l.split_whitespace().next().unwrap().to_string(), l.to_string()))
            .collect();
        let mut maps: HashMap<String, Map> = HashMap::new();
        let mut checked = 0;
        for line in include_str!("path_maps/cases.txt").lines() {
            let p: Vec<&str> = line.split('#').next().unwrap().split_whitespace().collect();
            if p.is_empty() {
                continue;
            }
            let (name, mapfile, seed, func) = (p[0], p[1], u32::from_str_radix(p[2], 16).unwrap(), p[3]);
            let kv: HashMap<&str, &str> = p[4..].iter().map(|a| a.split_once('=').unwrap()).collect();
            let map = maps
                .entry(mapfile.to_string())
                .or_insert_with(|| Map::from_spec(&std::fs::read_to_string(dir.join("../..").join(mapfile)).unwrap()));
            let want = &golden[name];
            let field = |k: &str| want.split_whitespace().find_map(|w| w.strip_prefix(k)).map(str::to_string);
            let mut rng = GameRng::new(seed);
            let num = |k: &str| kv.get(k).map_or(0, |v| v.parse::<u8>().unwrap());
            let mut got_pos = None;
            // pre=N: the original's list already holds N goals (tools/mapcase.py; a dummy node there)
            let mut list = GoalList { extra: kv.get("pre").map_or(0, |v| v.parse().unwrap()), ..Default::default() };
            let ret = match func {
                "plan" => Some(plan(&mut list, map, &mut rng, pos(kv["from"]), pos(kv["to"]), num("run"), num("flag"))),
                "leg" => Some(leg(&mut list, map, &mut rng, pos(kv["from"]), pos(kv["to"]), num("run"), num("flag"), num("mode"))),
                "walk" => Some(walk(&mut list, map, &mut rng, pos(kv["from"]), pos(kv["to"]), num("run"), num("flag"), num("mode"))),
                "snap" | "spiral" | "pavsub" => {
                    let mut q = pos(kv["pos"]);
                    match func {
                        "snap" => snap_to_street(map, &mut rng, &mut q, pos(kv["other"])),
                        "spiral" => spiral_to_street(map, &mut rng, &mut q),
                        _ => pavement_sub(map, &mut rng, &mut q),
                    }
                    got_pos = Some(q);
                    None
                }
                "addstop" => {
                    let mut q = vec![];
                    add_stop(&mut q, pos(kv["pos"]), kv["wait"].parse().unwrap(), kv["b9"].parse().unwrap(), pos(kv["cur"]));
                    let wps: Vec<String> = q
                        .iter()
                        .map(|w| format!("{},{},{},{},{},{},{},{},{}", w.kind, w.pos.x, w.pos.y, w.pos.sx, w.pos.sy, w.b8 as i8, w.b9 as i8, w.dx, w.dy))
                        .collect();
                    assert_eq!(field("goals=").unwrap_or_default(), wps.join(";"), "{name}: way-points");
                    None
                }
                "stop" => {
                    let tile = kv.get("tile").and_then(|t| t.split_once(',')).map(|(a, b)| *map.tile(a.parse().unwrap(), b.parse().unwrap()).unwrap());
                    let (found, q) = find_stop_spiral(map, &mut rng, kv["heading"].parse().unwrap(), kv.get("dirs").map_or(16, |d| d.parse().unwrap()), tile.as_ref(), pos(kv["pos"]));
                    got_pos = Some(q);
                    Some(found)
                }
                "bridge" => {
                    let b = bridge(map, &mut rng, pos(kv["from"]), pos(kv["to"]));
                    got_pos = Some(b.unwrap_or(Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 }));
                    Some(b.is_some())
                }
                f => panic!("{f}"),
            };
            if let Some(r) = ret {
                assert_eq!(field("ret=").unwrap(), (r as u8).to_string(), "{name}: result");
            }
            assert_eq!(field("draws=").unwrap(), draw_count(seed, &rng).to_string(), "{name}: draws");
            if let Some(q) = got_pos {
                assert_eq!(field("pos=").unwrap(), format!("{},{},{},{}", q.x, q.y, q.sx, q.sy), "{name}: position");
            }
            if ret.is_some() && func != "bridge" && func != "stop" {
                let goals: Vec<String> = list
                    .goals
                    .iter()
                    .map(|g| format!("{},2,{},{},{},{},{},{},{},{}", g.flag, g.dx, g.dy, g.pos.x, g.pos.y, g.pos.sx, g.pos.sy, g.run, g.look))
                    .collect();
                assert_eq!(field("goals=").unwrap_or_default(), goals.join(";"), "{name}: goals");
            }
            checked += 1;
        }
        assert_eq!(checked, golden.len());
    }

    /// BUGS.md GM2: from a building without a usable door to one with a door — the original reports success.
    #[test]
    fn gm2_door_result() {
        let map = Map::from_spec(include_str!("path_maps/town4.txt"));
        let (from, to) = (Pos { x: 3, y: 12, sx: 48, sy: 48 }, Pos { x: 1, y: 6, sx: 48, sy: 48 });
        for (fix, want) in [(false, true), (true, false)] {
            let mut list = GoalList::default();
            let mut rng = GameRng::new(7);
            assert_eq!(plan_with(&mut list, &map, &mut rng, from, to, 0, 0, fix), want);
        }
    }

    /// Vehicle_leave_world (0x618CD0) releases the removed vehicle's destination mark before a later stop search.
    /// A fabricated two-road-tile layout keeps the candidate valid but its road-side tile reserved until the leave.
    #[test]
    fn retired_vehicle_releases_road_side_destination_before_stop_search() {
        let mut map = Map::from_spec("size 4 4");
        for (x, flags) in [(11, 0), (12, 0x60)] {
            let mut t = map.tile_mut(x, 10).unwrap();
            t.kind = kind::STREET;
            t.street_kind = 0;
            t.flags2c = flags;
        }
        let start = Pos { x: 10, y: 10, sx: 0x30, sy: 0x30 };
        let mut rng = GameRng::new(7);
        assert!(!find_stop_spiral(&map, &mut rng, 4, 16, None, start).0, "the reservation blocks the only kerb");

        crate::tick::vehicle_leave::apply_week_map_changes(
            &mut map,
            |map| {
                crate::tick::vehicle::slots::leave_world(
                    &crate::tick::vehicle::slots::SlotState::default(), start, &[], (12, 10), map,
                );
            },
            &[],
        );
        assert_eq!(map.tile(12, 10).unwrap().flags2c & 0xE0, 0, "retirement releases the reservation bits");
        let (found, stop) = find_stop_spiral(&map, &mut rng, 4, 16, None, start);
        assert!(found);
        assert_eq!((stop.x, stop.y), (11, 10));
    }
}
