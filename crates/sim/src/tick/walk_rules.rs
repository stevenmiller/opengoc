// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules a walking person applies when crossing into another quarter of a street tile (`Civilian_behave`
//! 0x5D2740, walk goal; docs/systems/behaviour.md section 3 "Walk" and section 12): waiting at the kerb for the
//! traffic (`Walk_kerb_busy` 0x5DC8C0), a resident stepping aside to act (`Civilian_step_aside` 0x5DDB80), the
//! idle acts on pavement quarters (`Civilian_maybe_act` 0x5DDDC0) and the tram-stop search on entering a road tile
//! (`Walk_find_stop_object` 0x5DD9D0). **Verified** in the emulator (`tools/walkcases.py`; golden tests below).

use super::goals::{self, Body, Goal, GoalCtx, GoalQueue};
use crate::behaviour::Pos;
use crate::map::Map;

/// `Walk_kerb_busy` 0x5DC8C0(side, pos, dest): the person at `pos` walks towards the tile side `side` (0 north,
/// 1 east, 2 south, 3 west) of a street. True when a lane counter (`+0x2C` bits 8–23, set by the vehicles) of
/// the person's half is non-zero on his own tile (when it is a street) or on one of the next up to 7 street tiles
/// in that direction; the scan stops at the destination tile, at a non-street tile, off the map, and after the
/// first tile whose street kind has pavement on the person's half (quarter table game `+0x1220`). The half:
/// for north / south `pos.sx > 0x2F` (counters 0 and 2 = mask 0xF0F00, else 1 and 3 = 0xF0F000), for east / west
/// `pos.sy > 0x2F` (counters 2–3 = 0xFF0000, else 0–1 = 0xFF00). The original does not check its own tile for
/// null (here: not busy). `marks`: the tile-flag changes of this tick that the map does not show yet (run 51 a:
/// the original writes them at once, so a park earlier in the same tick changes what the walker sees).
pub fn kerb_busy(map: &Map, marks: &[crate::police_car::TileMark], side: u8, pos: Pos, dest: Pos) -> bool {
    let flags = |x: i16, y: i16, f: u32| {
        marks.iter().filter(|m| m.x == x && m.y == y).fold(f, |f, m| (f & !m.clear) | m.set)
    };
    let vertical = side == 0 || side == 2;
    let q = if vertical { pos.sx > 0x2F } else { pos.sy > 0x2F };
    let mask: u32 = match (vertical, q) {
        (true, true) => 0xF0F00,
        (true, false) => 0xF0F000,
        (false, true) => 0xFF0000,
        (false, false) => 0xFF00,
    };
    let Some(t) = map.tile(pos.x.into(), pos.y.into()) else { return false };
    if t.kind == 0 && flags(pos.x, pos.y, t.flags2c) & mask != 0 {
        return true;
    }
    let (sx, sy): (i16, i16) = match side {
        0 => (0, -1),
        1 => (1, 0),
        2 => (0, 1),
        _ => (-1, 0),
    };
    let (mut x, mut y) = (pos.x, pos.y);
    for _ in 0..7 {
        x = x.wrapping_add(sx);
        y = y.wrapping_add(sy);
        if dest.x == x && dest.y == y {
            return false;
        }
        let Some(t) = map.tile(x.into(), y.into()) else { return false };
        if t.kind != 0 {
            return false;
        }
        if flags(x, y, t.flags2c) & mask != 0 {
            return true;
        }
        let qi = i32::from(q);
        let pavement = if vertical {
            map.quarter(t.street_kind, qi, 0) || map.quarter(t.street_kind, qi, 1)
        } else {
            map.quarter(t.street_kind, 0, qi) || map.quarter(t.street_kind, 1, qi)
        };
        if pavement {
            return false;
        }
    }
    false
}

/// A byte of the quarter table (the walk rules compare it with 1, not only with 0).
fn quarter_byte(map: &Map, k: u8, qx: bool, qy: bool) -> u8 {
    map.quarters.get(usize::from(k) * 4 + usize::from(qx) * 2 + usize::from(qy)).copied().unwrap_or(0)
}

/// What the quarter rules decided for one walking step inside a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarterRule {
    /// Nothing special.
    None,
    /// Waiting at the kerb: a 16-tick stop goal was pushed, the goal restarted; the step is not taken.
    Wait,
    /// The step is taken; afterwards `Civilian_maybe_act` (same quarter, a pavement quarter).
    MaybeAct,
}

/// The quarter rules of the walk goal for a step from `b.pos` to `new` inside the same tile (`order_type` /
/// `order_flags`: the person's order; the rules are skipped for a block order of type 0, flag 0x100). Pushes the
/// kerb-wait stop goal (`GoalList_push_stop` 0x565C30(0, 0x10), `+0x64` bit 0, slot `+0x80`) or runs the step
/// aside; returns what the caller still has to do.
pub fn quarter_rules(
    b: &mut Body,
    goals: &mut GoalQueue,
    map: &Map,
    order_type: u8,
    order_flags: u16,
    new: Pos,
    ctx: &mut dyn GoalCtx,
) -> QuarterRule {
    if !(order_type != 0 || order_flags & 0x100 == 0) {
        return QuarterRule::None;
    }
    let Some(g) = goals.front() else { return QuarterRule::None };
    let (dx, dy, dest) = (g.i8(8), g.i8(9), g.pos(0xA));
    let (qx0, qy0) = (b.pos.sx > 0x2F, b.pos.sy > 0x2F);
    let (qx1, qy1) = (new.sx > 0x2F, new.sy > 0x2F);
    let k = b.tile_kind;
    if qx0 == qx1 && qy0 == qy1 {
        // single player: Net_is_networked is false
        if (k < 0x15 || k == 0x29) && quarter_byte(map, k, qx1, qy1) != 0 {
            return QuarterRule::MaybeAct;
        }
        return QuarterRule::None;
    }
    let into_road = quarter_byte(map, k, qx1, qy1) == 1 && quarter_byte(map, k, qx0, qy0) == 0;
    let side = match k {
        0 | 8 => match dx {
            1 => Some(1),
            -1 if into_road => {
                step_aside(b, goals, true, ctx);
                None
            }
            _ => None,
        },
        1 | 9 => match dx {
            -1 => Some(3),
            1 if into_road => {
                step_aside(b, goals, true, ctx);
                None
            }
            _ => None,
        },
        2 | 10 => match dy {
            1 => Some(2),
            -1 if into_road => {
                step_aside(b, goals, true, ctx);
                None
            }
            _ => None,
        },
        3 | 11 => match dy {
            -1 => Some(0),
            1 if into_road => {
                step_aside(b, goals, true, ctx);
                None
            }
            _ => None,
        },
        4..=7 | 12..=15 => {
            if quarter_byte(map, k, qx0, qy0) == 1 && quarter_byte(map, k, qx1, qy1) == 0 {
                Some(if !qx0 && qx1 {
                    1
                } else if qx0 && !qx1 {
                    3
                } else if !qy0 && qy1 {
                    2
                } else {
                    0
                })
            } else {
                None
            }
        }
        _ => None,
    };
    if let Some(s) = side {
        if kerb_busy(map, ctx.tile_marks(), s, b.pos, dest) {
            let mut stop = Goal::new(1);
            stop.set_i16(8, 0x10);
            goals.push_front(stop);
            b.flags |= 1;
            goals::start_goal(b, goals, true, ctx);
            return QuarterRule::Wait;
        }
    }
    QuarterRule::None
}

/// `Civilian_step_aside` 0x5DDB80: a resident (class 0x10) with an order and without `+0x64` bit 7: when
/// `rand() & 0x7F == 0` bit 7 is set and an act goal (kind 14) of sub-kind 1 (`rand() & 1 == 0`) or 0 is pushed
/// at the head (`GoalList_push` 0x563080), slot `+0x80`.
pub fn step_aside(b: &mut Body, goals: &mut GoalQueue, has_order: bool, ctx: &mut dyn GoalCtx) {
    if b.class != 0x10 || b.flags & 0x80 != 0 || !has_order {
        return;
    }
    if ctx.rng().next() & 0x7F != 0 {
        return;
    }
    b.flags |= 0x80;
    let mut g = Goal::new(14);
    g.b[8] = u8::from(ctx.rng().next() & 1 == 0);
    goals.push_front(g);
    goals::start_goal(b, goals, has_order, ctx);
}

/// `Walk_find_stop_object` 0x5DD9D0(pos, r) on entering a road tile (residents without the `+0x64` bits 8-10):
/// three draws (`rand() & 1` each: x direction (0: from x + r down to x - r), y direction (the same), and 0: x
/// outer / y inner, else y outer / x inner); the tiles in the order the search visits them. Run 35 B2: the objects
/// of tile `+0x24` (0x61F250) are the bodies of the people killed there; the caller takes the first street tile with
/// one (`people::find_marked_body`).
pub fn search_order(ctx: &mut dyn GoalCtx, x: i32, y: i32, r: i32) -> Vec<(i32, i32)> {
    // run 61 b: the same order without the two span vectors (`c - r ..= c + r`, falling when `down`)
    let n = if r < 0 { 0 } else { (2 * r + 1) as usize };
    let mut out = Vec::with_capacity(n * n);
    search_order_with(ctx, x, y, r, |t| out.push(t));
    out
}

/// [`search_order`] with `r` = 1 into an array (run 64 a: the walker's body search is the tick's most frequent heap
/// allocation): the same three draws and the same order.
pub fn search_order_1(ctx: &mut dyn GoalCtx, x: i32, y: i32) -> [(i32, i32); 9] {
    let mut out = [(0, 0); 9];
    let mut k = 0;
    search_order_with(ctx, x, y, 1, |t| {
        out[k] = t;
        k += 1;
    });
    out
}

fn search_order_with(ctx: &mut dyn GoalCtx, x: i32, y: i32, r: i32, mut put: impl FnMut((i32, i32))) {
    let n = if r < 0 { 0 } else { (2 * r + 1) as usize };
    let at = |down: bool, c: i32, i: usize| if down { c + r - i as i32 } else { c - r + i as i32 };
    let dx = ctx.rng().next() & 1 == 0;
    let dy = ctx.rng().next() & 1 == 0;
    if ctx.rng().next() & 1 == 0 {
        for i in 0..n {
            for j in 0..n {
                put((at(dx, x, i), at(dy, y, j)));
            }
        }
    } else {
        for j in 0..n {
            for i in 0..n {
                put((at(dx, x, i), at(dy, y, j)));
            }
        }
    }
}

/// The block types where an idle "use" act (sub-kind 7) is allowed (`Civilian_maybe_act`).
fn act7_block(kind: u32) -> bool {
    matches!(kind, 0xF..=0x12 | 0x31 | 0x37 | 0x44..=0x46)
}

/// `Civilian_maybe_act` 0x5DDDC0 (after a walking step on a pavement quarter): every 32 ticks (`+0x44 & 0x1F ==
/// 0`) a resident (class 0x10) with an order and without `+0x64` bit 7 starts an idle act when `rand() & 7 ==
/// 0`: bit 7 is set; the sub-kind by `rand() & 0x1F` (redrawn while it is 3 and the body set is not 8): 0–3 →
/// 2 (variant `+0x60` = 0) or 5; 4–6, 0xE–0x10, 0x1B–0x1F → 7 when the block type allows it ([`act7_block`]),
/// else nothing more (no slot `+0x80`); 7–0xD → 3; 0x11–0x15 → 5; 0x16–0x1A → 6. Sub-kinds 0, 1, 2, 4, 5, 6 set
/// the action and timers and push the act goal at the head; 3 and 7 pick a spot near the tile's edge (by the
/// position in the block, `x % 5`, `y % 5`) and push: walk there, the act, walk back (`Path_straight` 0x565120).
/// Then slot `+0x80`.
pub fn maybe_act(b: &mut Body, goals: &mut GoalQueue, has_order: bool, map: &Map, ctx: &mut dyn GoalCtx) {
    if b.counter & 0x1F != 0 || b.class != 0x10 || b.flags & 0x80 != 0 || !has_order {
        return;
    }
    if ctx.rng().next() & 7 != 0 {
        return;
    }
    b.flags |= 0x80;
    let mut g = Goal::new(14);
    loop {
        let sub = match ctx.rng().next() & 0x1F {
            0..=3 => {
                if b.variant == 0 {
                    2
                } else {
                    5
                }
            }
            4..=6 | 0xE..=0x10 | 0x1B..=0x1F => {
                // 0x5DDEB5..0x5DDEE4 does not check the map's edge: someone walking out of the city on the left is
                // tested against a block at the end of the row above
                let i = i32::from(b.pos.y / 5) * map.blocks_w as i32 + i32::from(b.pos.x / 5);
                let kind = usize::try_from(i).ok().and_then(|i| map.blocks.get(i)).map_or(0, |bl| bl.kind);
                if !act7_block(kind) {
                    return;
                }
                7
            }
            7..=0xD => 3,
            0x11..=0x15 => 5,
            _ => 6,
        };
        g.b[8] = sub;
        if !(b.body != 8 && sub == 3) {
            break;
        }
    }
    let r = |ctx: &mut dyn GoalCtx| ctx.rng().next() as u8;
    let tile_edge = |ctx: &mut dyn GoalCtx| (r(ctx) & 1) * 0x48 + 0xC;
    let tile_mid = |ctx: &mut dyn GoalCtx| (r(ctx) & 0x3F) + 0x10;
    match g.b[8] {
        0 | 1 | 2 | 4 => {
            b.action = [0x1C, 0x11, 0x21, 0, 0x24][usize::from(g.b[8])];
            let v = r(ctx);
            g.b[9] = if g.b[8] < 2 { (v & 7) + 8 } else { (v & 0xF) + 0x10 };
            g.b[0xA] = 0;
            goals.push_front(g);
        }
        5 => {
            b.action = 5;
            g.b[9] = (r(ctx) & 7) + 8;
            g.b[0xA] = (r(ctx) & 3) + 8;
            goals.push_front(g);
        }
        6 => {
            b.action = 4;
            g.b[9] = (r(ctx) & 0xF) + 0x10;
            g.b[0xA] = (r(ctx) & 7) + 8;
            goals.push_front(g);
        }
        sub => {
            let (bx, by) = (b.pos.x % 5, b.pos.y % 5);
            let mut spot = b.pos;
            let (sx, sy): (u8, u8);
            if sub == 3 {
                // the spot on the tile's edge that faces out of the block
                match (bx, by) {
                    (0, 0) => (sx, sy) = (0x54, 0x54),
                    (0, 4) => (sx, sy) = (0x54, 0xC),
                    (0, _) => (sx, sy) = (0x54, tile_edge(ctx)),
                    (4, 0) => (sx, sy) = (0xC, 0x54),
                    (4, 4) => (sx, sy) = (0xC, 0xC),
                    (4, _) => (sx, sy) = (0xC, tile_edge(ctx)),
                    (_, 0) => (sx, sy) = (tile_edge(ctx), 0x54),
                    (_, 4) => (sx, sy) = (tile_edge(ctx), 0xC),
                    _ => {
                        let a = tile_edge(ctx);
                        sx = a;
                        sy = tile_edge(ctx);
                    }
                }
                g.b[9] = (r(ctx) & 7) + 8;
                g.b[0xA] = (r(ctx) & 3) + 8;
            } else {
                match (bx, by) {
                    (0 | 4, _) => {
                        if by == 0 {
                            spot.y += 1;
                        } else if by == 4 {
                            spot.y -= 1;
                        }
                        sx = if bx == 0 { 0x48 } else { 0x18 };
                        sy = tile_mid(ctx);
                    }
                    (_, 0) => (sx, sy) = (tile_mid(ctx), 0x48),
                    (_, 4) => (sx, sy) = (tile_mid(ctx), 0x18),
                    _ => {
                        let a = tile_mid(ctx);
                        sx = a;
                        sy = tile_mid(ctx);
                    }
                }
                g.b[9] = (r(ctx) & 0xF) + 0x10;
                g.b[0xA] = (r(ctx) & 7) + 8;
            }
            spot.sx = sx as i8;
            spot.sy = sy as i8;
            let me = b.pos;
            push_straight(map, goals, spot, me);
            goals.push_front(g);
            push_straight(map, goals, me, spot);
        }
    }
    goals::start_goal(b, goals, has_order, ctx);
}

/// `Path_straight` 0x565120(from, to, run 0, flag 0) into a goal queue (pushed at the front).
pub fn push_straight(map: &Map, goals: &mut GoalQueue, from: Pos, to: Pos) {
    let mut l = crate::path::GoalList::default();
    crate::path::straight(&mut l, map, from, to, 0, 0);
    for w in l.goals.into_iter().rev() {
        let mut g = Goal::new(2);
        g.b[4] = w.flag;
        g.b[8] = w.dx as u8;
        g.b[9] = w.dy as u8;
        g.set_pos(0xA, w.pos);
        g.b[0x10] = w.run;
        g.b[0x11] = w.look;
        goals.push_front(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::GameRng;
    use crate::tick::goals::Other;
    use std::collections::HashMap;

    /// `Civilian_maybe_act` 0x5DDEB5..0x5DDEE4 makes the block index without an edge check, so someone who walks out of
    /// the city on the left is tested against a block at the end of the row above.
    #[test]
    fn someone_left_of_the_map_acts_by_the_block_at_the_end_of_the_row_above() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut map = Map::from_world(&crate::world::World::from_save(save, formats::tables::Tables::load(&dir).unwrap()));
        let row = 3;
        let wrapped = row * map.blocks_w as usize - 1;
        // how many of 4000 tries end in the act that needs the block's type
        let acts = |map: &Map| {
            (0..4000u32)
                .filter(|&seed| {
                    let mut b = Body {
                        me: 1,
                        class: 0x10,
                        pos: Pos { x: -6, y: row as i16 * 5 + 2, sx: 40, sy: 48 },
                        dir: 0,
                        frame: 0,
                        dir2: 8,
                        action: 1,
                        life: 0,
                        id: 1,
                        counter: 0,
                        body: 0,
                        anim: 3,
                        seen: [0; 8],
                        flags: 0,
                        tile_kind: 0,
                        variant: 0,
                        f_84: 0,
                        f_c5: 0,
                    };
                    let mut goals: GoalQueue = [Goal::new(2)].into_iter().collect();
                    let mut ctx = MapCtx { map, rng: GameRng::new(seed.wrapping_mul(0x9E37_79B1)), sin: crate::trig::Tables::build().sine_rows[7].to_vec() };
                    maybe_act(&mut b, &mut goals, true, map, &mut ctx);
                    goals.iter().any(|g| g.kind() == 14 && g.b[8] == 7)
                })
                .count()
        };
        for b in &mut map.blocks {
            b.kind = 0;
        }
        assert_eq!(acts(&map), 0);
        map.blocks[wrapped].kind = 0xF;
        assert!(acts(&map) > 0);
    }

    /// A goal context on a fabricated map: 16 directions × 8 frames, `Sprite_anim_index` = 3 (as the emulator
    /// image of tools/walkcases.py).
    struct MapCtx<'a> {
        map: &'a Map,
        rng: GameRng,
        sin: Vec<i32>,
    }

    impl GoalCtx for MapCtx<'_> {
        fn rng(&mut self) -> &mut GameRng {
            &mut self.rng
        }
        fn speed(&self) -> u8 {
            1
        }
        fn sin(&self) -> &[i32] {
            &self.sin
        }
        fn dir_count(&self, _: u8) -> u8 {
            16
        }
        fn frame_count(&self, _: u8, _: u8) -> u8 {
            8
        }
        fn anim_index(&self, _: u8, _: u8) -> u8 {
            3
        }
        fn other(&self, _: u32) -> Option<Other> {
            None
        }
        fn with_other_head(&mut self, _: u32, _: &mut dyn FnMut(&mut Goal)) {}
        fn other_face(&mut self, _: u32, _: Pos) {}
        fn other_start_goal(&mut self, _: u32) {}
        fn message(&mut self, _: u32, _: u32, _: u32) {}
        fn call(&mut self, _: u32, _: u16, _: u32) {}
        fn tile(&self, x: i16, y: i16) -> Option<(u8, u8, u8)> {
            self.map.tile(x.into(), y.into()).map(|t| (t.kind, t.street_kind, t.flags28))
        }
        fn change_tile(&mut self, _: u32, _: (i16, i16), _: (i16, i16)) {}
        fn on_network(&self, x: i16, y: i16) -> bool {
            crate::path::on_network(self.map, x, y)
        }
        fn spiral_to_street(&mut self, p: &mut Pos) {
            crate::path::spiral_to_street(self.map, &mut self.rng, p);
        }
        fn random_street_pos(&mut self) -> Pos {
            unreachable!()
        }
        fn plan_path(&mut self, goals: &mut GoalQueue, from: Pos, to: Pos, run: u8, look: u8) {
            crate::tick::people::plan_path(self.map, &mut self.rng, goals, from, to, run, look);
        }
        fn melee_attack(&mut self, _: &mut Body, _: &mut Goal) {}
        fn release_held(&mut self, _: u32) {}
        fn step_back(&mut self, _: &mut Body, _: &mut GoalQueue) {}
    }

    fn nums<T: std::str::FromStr>(s: &str) -> Vec<T>
    where
        T::Err: std::fmt::Debug,
    {
        if s == "-" {
            return vec![];
        }
        s.split(',').map(|v| v.parse().unwrap()).collect()
    }

    fn pos(s: &str) -> Pos {
        let v: Vec<i16> = nums(s);
        Pos { x: v[0], y: v[1], sx: v[2] as i8, sy: v[3] as i8 }
    }

    /// The emulator's goal print: flag kind +8 +9 i16(+A) i16(+C) +E +F +10 +11 (signed bytes).
    fn goal_line(g: &Goal) -> String {
        let s = |o: usize| (g.b[o] as i8).to_string();
        [s(4), s(5), s(8), s(9), g.i16(0xA).to_string(), g.i16(0xC).to_string(), s(0xE), s(0xF), s(0x10), s(0x11)].join(",")
    }

    /// Every case of `walk_maps/golden.txt` (tools/walkcases.py: the original functions in the p-code emulator
    /// on the same maps).
    #[test]
    fn walk_rules_match_the_original() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut maps: HashMap<String, Map> = HashMap::new();
        let text = include_str!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/walk_maps/golden.txt"));
        if text.trim().is_empty() {
            eprintln!("skipped: no walk-rule goldens here (tools/walkcases.py)");
            return;
        }
        let mut n = 0;
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let p: Vec<&str> = line.split_whitespace().collect();
            let (name, kind, mapfile) = (p[0], p[1], p[2]);
            let kv: HashMap<&str, &str> = p[3..].iter().map(|a| a.split_once('=').unwrap()).collect();
            let map = maps
                .entry(mapfile.to_string())
                .or_insert_with(|| Map::from_spec(&std::fs::read_to_string(dir.join("../..").join(mapfile)).unwrap()));
            n += 1;
            if kind == "kerb" {
                let got = kerb_busy(map, &[], kv["side"].parse().unwrap(), pos(kv["pos"]), pos(kv["dest"]));
                assert_eq!(u8::from(got), kv["ret"].parse::<u8>().unwrap(), "{name}");
                continue;
            }
            let pv: Vec<i64> = kv["person"].split(',').enumerate().map(|(i, v)| if i == 9 { i64::from_str_radix(v, 16).unwrap() } else { v.parse().unwrap() }).collect();
            let dir_ = pv[7] as u8;
            let mut b = Body {
                me: 1,
                class: u8::from_str_radix(kv["cls"], 16).unwrap(),
                pos: Pos { x: pv[0] as i16, y: pv[1] as i16, sx: pv[2] as i8, sy: pv[3] as i8 },
                dir: dir_,
                frame: pv[4] as u8,
                dir2: dir_.wrapping_add(8) & 0xF,
                action: pv[5] as u8,
                life: 0,
                id: pv[10] as u32,
                counter: pv[8] as u8,
                body: pv[6] as u8,
                anim: 3,
                seen: [0; 8],
                flags: pv[9] as u32,
                tile_kind: 0,
                variant: kv["variant"].parse().unwrap(),
                f_84: 0,
                f_c5: 0,
            };
            let mut walk = Goal::new(2);
            walk.b[9] = 1;
            walk.set_pos(0xA, Pos { x: 5, y: 10, sx: 40, sy: 48 });
            let mut goals: GoalQueue = [walk].into_iter().collect();
            let seed = u32::from_str_radix(kv["seed"], 16).unwrap();
            let mut ctx = MapCtx { map, rng: GameRng::new(seed), sin: crate::trig::Tables::build().sine_rows[7].to_vec() };
            match kind {
                "aside" => step_aside(&mut b, &mut goals, true, &mut ctx),
                _ => maybe_act(&mut b, &mut goals, true, map, &mut ctx),
            }
            let mut want = GameRng::new(seed);
            for d in nums::<i32>(kv["draws"]) {
                assert_eq!(want.next(), d, "{name}: draw");
            }
            assert_eq!(ctx.rng.seed, want.seed, "{name}: number of draws");
            let o: Vec<u8> = nums(kv["out"]);
            assert_eq!((b.dir, b.frame, b.dir2, b.action), (o[0xE], o[0xF], o[0x10], o[0x11]), "{name}: facing/frame/action");
            assert_eq!((b.body, b.anim), (o[0x58], o[0x59]), "{name}: body/anim");
            assert_eq!(b.flags, u32::from_le_bytes(o[0x64..0x68].try_into().unwrap()), "{name}: flags");
            let got: Vec<String> = goals.iter().map(goal_line).collect();
            let want_goals: Vec<&str> = if kv["goals"] == "-" { vec![] } else { kv["goals"].split(';').collect() };
            assert_eq!(got, want_goals, "{name}: goals");
        }
        assert!(n > 150);
    }
}
