// SPDX-License-Identifier: GPL-3.0-or-later
//! The goal tree's **Recruit** node (type 30, handler 0x6760B0) and the block-order machinery it uses
//! (`GangPlan_block_orders` 0x6753B0), run by `Gang_ai_plan` 0x6D4690 when a job was short of men
//! (docs/systems/gang_ai.md "More men").
//!
//! - [`recruit_budget`] 0x568160(15): recruit tiles one order can cover in a week.
//! - [`recruit_tiles`]: the spiral search 0x60AD60 from the HQ with callback 0x675F50 (tiles to recruit at).
//! - [`block_orders`] 0x6753B0: up to 10 orders, each with the cells nearest to the HQ that fit in a week
//!   ([`anchor_tiles_only`] 0x678810, [`fill_order_area`] 0x6756F0, [`trim_area`] 0x567860).

use crate::behaviour::{building_enterable, StreetMap, TileView};
use crate::map::Map;
use crate::behaviour::Pos;
use crate::plans::{gbit, gclear, gcount, grid, gset, order_time, Env, Plan, WEEK};
use crate::rng::GameRng;
use crate::world::{Class, World};
use formats::save::city::TileBody;
use formats::save::objects::BitGrid;

/// Order type recruit.
pub const RECRUIT: u8 = 15;

/// `0x678810`: on a 200 × 160 tile grid with cells, every set cell of the inner 3 × 3 of each block (offsets 1..=3)
/// that is not its own anchor (`Tile_anchor` 0x5C4610) is cleared. Other grids are left alone. Run 82 f: the tile grid
/// of the rule size `size` (`MapSize::rule_size`: 200 × 160 unless a Fan large city).
pub fn anchor_tiles_only(size: crate::map_size::MapSize, g: &mut BitGrid, anchor: &dyn Fn(i32, i32) -> (i32, i32)) {
    let (tw, th) = (size.tiles_w() as i32, size.tiles_h() as i32);
    if g.w != tw as u32 || g.h != th as u32 || gcount(g) < 1 {
        return;
    }
    for by in (0..th).step_by(5) {
        for bx in (0..tw).step_by(5) {
            for dx in 1..4 {
                for dy in 1..4 {
                    let (x, y) = (bx + dx, by + dy);
                    if gbit(g, x, y) && anchor(x, y) != (x, y) {
                        gclear(g, x, y);
                    }
                }
            }
        }
    }
}

/// `0x6756F0` (`grid`, order `area`): starting at the HQ, repeatedly the set cell of `grid` nearest to the last
/// cell taken (spiral 0x60AD60 with callback 0x6757F0) is set in `area`; while the order's time (`time`, from the
/// HQ, compared unsigned with the week `+0x86E8`) fits it is cleared from `grid`, else it is taken out of `area`
/// again (and stays in `grid`) and the fill ends.
pub fn fill_order_area(g: &mut BitGrid, area: &mut BitGrid, hq: (i32, i32), time: &mut dyn FnMut(&BitGrid) -> i32) {
    let (w, h) = (g.w as i32, g.h as i32);
    let mut cur = hq;
    // run 82 t: the grid's count kept (one less per set cell cleared) instead of counted per cell, and the nearest
    // set cell by `ring_first` (the walk's answer without visiting the empty cells one by one)
    let mut n = gcount(g);
    if n < 1 {
        return;
    }
    loop {
        if let Some(c) = crate::territory::ring_first(g, cur.0, cur.1, w, h) {
            cur = c;
        }
        gset(area, cur.0, cur.1);
        if time(area) as u32 > WEEK as u32 {
            gclear(area, cur.0, cur.1);
            gset(g, cur.0, cur.1);
            return;
        }
        if gbit(g, cur.0, cur.1) {
            n -= 1;
        }
        gclear(g, cur.0, cur.1);
        if n < 1 {
            return;
        }
    }
}

/// `0x567860` (`this` = the order head): while the order's time is over the week (unsigned), the first set cell
/// (x outer, y inner) of its area is cleared.
pub fn trim_area(area: &mut BitGrid, time: &mut dyn FnMut(&BitGrid) -> i32) {
    while time(area) as u32 > WEEK as u32 {
        let mut found = None;
        'o: for x in 0..area.w as i32 {
            for y in 0..area.h as i32 {
                if gbit(area, x, y) {
                    found = Some((x, y));
                    break 'o;
                }
            }
        }
        let Some((x, y)) = found else { return };
        gclear(area, x, y);
        if gcount(area) == 0 {
            return;
        }
    }
}

/// `GangPlan_block_orders` 0x6753B0(`grid`, type): [`anchor_tiles_only`], then while the grid has cells and fewer
/// than 10 orders were made: a new order (manpower 1, serial from global 0x79D59C, area the size of the grid)
/// filled by [`fill_order_area`] and [`trim_area`]; an order left without cells is deleted and ends the loop.
/// Returns the areas of the orders kept, in order.
pub fn block_orders(
    size: crate::map_size::MapSize,
    g: &mut BitGrid,
    hq: (i32, i32),
    anchor: &dyn Fn(i32, i32) -> (i32, i32),
    time: &mut dyn FnMut(&BitGrid) -> i32,
) -> Vec<BitGrid> {
    block_orders_counted(size, g, hq, anchor, time).0
}

/// [`block_orders`] and the order serials (global 0x79D59C) of the order it deleted: every order made takes `+0x08`
/// (`GangPlan_new_order` 0x6751F0, `ReportObject_ctor(0, 1)`) and `+0x0A` = the next serial, and an order that comes
/// out empty is deleted after taking both (run 22, EmuWeek on Week 25.011). The kept orders' pairs are taken when
/// they go on the planning list (`gang_ai_turn::WorldHandlers::push_block_order`), the tail (0 or 2) after them
/// ([`take_serials`]).
pub fn block_orders_counted(
    size: crate::map_size::MapSize,
    g: &mut BitGrid,
    hq: (i32, i32),
    anchor: &dyn Fn(i32, i32) -> (i32, i32),
    time: &mut dyn FnMut(&BitGrid) -> i32,
) -> (Vec<BitGrid>, i16) {
    // run 34 J: as the emulator's "G6753b0" probe (tools/ghidra_scripts/EmuMarker.java), without the seed
    crate::draw_probe::note(|| {
        let mut cells = String::new();
        let mut n = 0;
        for i in 0..(g.data.len() * 8) {
            if g.w > 0 && g.data[i >> 3] & (0x80 >> (i & 7)) != 0 {
                cells += &format!("{},{};", i as u32 % g.w, i as u32 / g.w);
                n += 1;
            }
        }
        format!("G {}x{}:{n}:{cells}", g.w, g.h)
    });
    anchor_tiles_only(size, g, anchor);
    let mut out = Vec::new();
    let mut tail: i16 = 0;
    while gcount(g) >= 1 && out.len() < 10 {
        let mut area = grid(g.w, g.h);
        fill_order_area(g, &mut area, hq, time);
        trim_area(&mut area, time);
        if gcount(&area) < 1 {
            tail = 2;
            break;
        }
        out.push(area);
    }
    (out, tail)
}

/// Takes one order serial of global 0x79D59C (`World::order_serial`, post-incremented as `OrderHead_ctor` 0x566900
/// does) and returns it.
pub fn take_serial(w: &mut World) -> i16 {
    let s = w.order_serial;
    w.order_serial = s.wrapping_add(1);
    s
}

/// Takes `n` order serials (see [`take_serial`]): order heads that are not kept (the budget head of 0x568160, a
/// deleted empty block order of [`block_orders_counted`]).
pub fn take_serials(w: &mut World, n: i16) {
    w.order_serial = w.order_serial.wrapping_add(n);
}

/// A plan of `kind` over `area` (a fresh order head: no target, no flags).
fn head(kind: u8, area: &BitGrid) -> Plan {
    let mut p = Plan::new(kind, crate::path::NONE);
    p.area = area.clone();
    p
}

/// `Order_time` 0x5679E0 of a fresh order head of `kind` over `area`, on foot from `from`. Explore (12) counts the
/// buildings of each block (0x568080, [`crate::plans::world::block_buildings`]; run 34 J: was 0, so Attack
/// Business's explore blocks all fitted one order where the original splits them, emulator sadasd.01).
pub fn area_time(map: &Map, order_times: &[i32], kind: u8, area: &BitGrid, from: Pos) -> i32 {
    let mut rng = crate::rng::GameRng::new(0);
    let (mut np, mut no) = (0, 0);
    let bb = |bx: i32, by: i32| crate::plans::world::block_buildings(map, bx, by);
    let env = Env { map, rng: &mut rng, order_times, block_buildings: &bb, next_plan_id: &mut np, next_order_id: &mut no };
    order_time(&mut head(kind, area), from, false, &env)
}

/// `0x568160`(type): the tiles of an area order one lieutenant gets through in a week: a whole-map area (40 × 32
/// blocks for collect / explore / patrol 7, 12, 14; 200 × 160 tiles for recruit, intimidate, extort 15, 19, 18),
/// timed on foot from tile (100, 80): `count × 11000 / time`; 1 for other types or a time ≤ 0. Run 82 f (owner answer
/// Q9): the rule size's whole map timed from its centre (the exe's 40 × 32 / 200 × 160 from (100, 80) unless a Fan
/// large city).
pub fn order_budget(map: &Map, order_times: &[i32], kind: u8) -> i32 {
    let rule = map.rule_size();
    let (w, h) = match kind {
        7 | 0xC | 0xE => rule.blocks(),
        0xF | 0x13 | 0x12 => rule.tiles(),
        _ => return 1,
    };
    // run 82 aj: `Order_time` of a whole-map area of these types reads only the rule size and the type's crime time
    // (no map tile: explore 12 alone counts buildings), so its answer is kept per (type, sizes, crime time); the
    // extort search asked for it at every call (an eighth of a late Huge 8-gang turn)
    let key = (kind, rule.blocks(), rule.tiles(), order_times.get(usize::from(kind)).copied().unwrap_or(0));
    if kind != 0xC {
        if let Some(v) = BUDGETS.with(|b| b.borrow().iter().find(|(k, _)| *k == key).map(|(_, v)| *v)) {
            return v;
        }
    }
    let v = order_budget_walk(map, order_times, kind, w, h);
    if kind != 0xC {
        BUDGETS.with(|b| b.borrow_mut().push((key, v)));
    }
    v
}

type BudgetKey = (u8, (u32, u32), (u32, u32), i32);

thread_local! {
    /// Run 82 aj: [`order_budget`]'s answers of the types that do not read the map.
    static BUDGETS: std::cell::RefCell<Vec<(BudgetKey, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// [`order_budget`] timed (the walk over the whole-map area).
fn order_budget_walk(map: &Map, order_times: &[i32], kind: u8, w: u32, h: u32) -> i32 {
    let rule = map.rule_size();
    let mut area = grid(w, h);
    area.data.iter_mut().for_each(|b| *b = 0xFF);
    let from = Pos { x: (rule.tiles_w() / 2) as i16, y: (rule.tiles_h() / 2) as i16, ..crate::path::NONE };
    let t = area_time(map, order_times, kind, &area, from);
    if t > 0 {
        gcount(&area) * 11000 / t
    } else {
        1
    }
}

/// [`order_budget`] for recruit (15).
pub fn recruit_budget(map: &Map, order_times: &[i32]) -> i32 {
    order_budget(map, order_times, RECRUIT)
}

/// The World's map as a [`StreetMap`] (as `population_week`'s).
pub(crate) struct Streets<'a>(pub(crate) &'a Map);

impl StreetMap for Streets<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<TileView> {
        let t = self.0.tile(i32::from(x), i32::from(y))?;
        // a linked kind-3/9 part (vtable 0x781260) forwards +0x20 / +0x88 / +0xC8 to its anchor +0x6C (run 12)
        let a = t.anchor.and_then(|(ax, ay)| self.0.tile(i32::from(ax), i32::from(ay))).unwrap_or(t);
        Some(TileView {
            kind: a.kind as i8,
            flags: (a.bits38 >> 3) & 0xFFFF_07FF,
            busy: (a.bits38 & 7) as u8,
            building_type: t.building_type as i16,
            main: t.main,
            street_ok: t.flags28 & 1 != 0,
            street_kind: t.street_kind,
        })
    }
    fn door_on_side(&self, building_type: i16, side: u8) -> bool {
        self.0.doors.get(building_type as usize).is_some_and(|d| d[usize::from(side)] != -1)
    }
    fn street_kind_used(&self, kind: u8) -> bool {
        self.0.kind_has_pavement(kind)
    }
    fn rule_tiles(&self) -> (i16, i16) {
        let (w, h) = self.0.rule_size().tiles();
        (w as i16, h as i16)
    }
}

/// The saved tile at (x, y) (block `(y/5)·bw + x/5`, tile `(y%5)·5 + x%5`).
pub(crate) fn saved_tile(w: &World, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    c.blocks.get(((y / 5) * bw + x / 5) as usize)?.tiles.get(((y % 5) * 5 + x % 5) as usize)
}

/// `Pos_street_tile_near` 0x609F40 on the centre tile of a block that is not kind 2 (a kind 3 / 8 anchor there):
/// the tile must be usable (kind 1..10, flags without 0x480, not busy); then the 3 x 3 tiles inside the block, x
/// outer 1..=3 and y inner 1..=3 without the centre, are tried in turn: the first one that `owned` (virtual `+0x60`
/// owner, or `+0x58` controller, is the gang) and passes `Pos_building_enterable` 0x609CF0 (one draw each when its
/// tile is usable) is taken, and its own door scan (the tail of 0x609F40, one more `rand() % 4`) gives the result.
/// Verified by EmuMap (tools/recruitcase.py, 8 cases: result and draw count; test `centre_search_golden`) and on
/// Week 25.011 by EmuWeek `Z` probes (run 16; the logged 0x609CF0 candidates are x outer / y inner, linked parts
/// included; tests `centre_search_world_golden_*`). The kind-1 closed-lot and kind-2 variants are in
/// [`centre_search_world`] (also emulator-checked there; the recruit tiles never reach them).
pub fn centre_search<M: StreetMap>(rng: &mut GameRng, map: &M, owned: &dyn Fn(i32, i32) -> bool, x: i16, y: i16) -> bool {
    match map.tile(x, y) {
        Some(t) if t.kind > 0 && t.kind < 11 && t.flags & 0x480 == 0 && t.busy == 0 => {}
        _ => return false,
    }
    let (bx, by) = (i32::from(x) / 5 * 5, i32::from(y) / 5 * 5);
    for dx in 1..4 {
        for dy in 1..4 {
            if (dx, dy) == (2, 2) {
                continue;
            }
            let (tx, ty) = (bx + dx, by + dy);
            if owned(tx, ty) && building_enterable(rng, map, tx as i16, ty as i16) {
                return building_enterable(rng, map, tx as i16, ty as i16);
            }
        }
    }
    false
}

/// Tile virtuals `+0x60` / `+0x58` of the saved tile (x, y) for gang `gi`: a building tile (kind 1..10) whose owner
/// (`+0x30`) is the gang, or whose controller (`+0x2C`) is the gang or one of its members (type 0x1C..0x1F with
/// gang bits `+0x84 & 0x1F` = gang). A linked part (kinds 3 / 9, `a != -1`, vtable 0x781260) answers as its
/// anchor `+0x6C` (0x6B7AB0 / 0x6B7AD0; [`crate::tile_sale::virtual_tile`], the in-block (a, b) offset).
/// Verified by EmuWeek `Z` probes of 0x609F40 on Week 25.011 (run 16): e.g. at (137, 92) for gang 2 the first
/// candidate is the part (136, 91), whose anchor +0x6C is (138, 93) (tests `centre_search_world_golden_*`).
pub(crate) fn tile_of_gang(w: &World, links: &crate::world::fast_hash::LinkMap, x: i32, y: i32, gi: usize) -> bool {
    let c = &w.game.city;
    let bw = c.blocks_w as i32;
    if x < 0 || y < 0 || x >= bw * 5 {
        return false;
    }
    let bi = ((y / 5) * bw + x / 5) as usize;
    let k = ((y % 5) * 5 + x % 5) as usize;
    if c.blocks.get(bi).and_then(|b| b.tiles.get(k)).is_none() {
        return false;
    }
    let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
    let t = &c.blocks[bi].tiles[k];
    if !(1..=10).contains(&t.kind) || ((t.kind == 3 || t.kind == 9) && t.a != -1) {
        return false;
    }
    let Some(&(ctrl, owner)) = links.get(&(bi as u32, k as u8)) else { return false };
    let is_gang = |g: crate::world::ObjId| w.obj(g).class == Class::Gang && usize::from(crate::actions::gang_index(w, g)) == gi;
    if owner.obj().is_some_and(is_gang) {
        return true;
    }
    match ctrl.obj() {
        Some(c) if w.obj(c).class == Class::Gang => is_gang(c),
        Some(c) if matches!(w.obj(c).class, Class::T1C | Class::Hood | Class::T1F) => {
            crate::actions::gang_of(w, c).is_some_and(is_gang)
        }
        _ => false,
    }
}

/// `Pos_street_spot` 0x607530(gang `gi`, the caller's gang byte `+0xF8`): the street spot by a building's door, as
/// `Building_street_door` 0x6071E0 ([`crate::path::street_door`]: the lot walk, the block-centre step, `Tile_anchor`,
/// the door scan with its draws) except on a block centre (x % 5 = y % 5 = 2): there 0x607530 walks the block's
/// inner ring (block slots 5·a + b, a outer 1..=3, b inner 1..=3, without the centre; `Map_tile_at`'s slot is
/// (x % 5)·5 + y % 5, so x outer / y inner as in 0x609F40) for the first
/// tile whose virtual `+0x60(gang)` / `+0x58(gang)` holds ([`tile_of_gang`]) and that passes
/// `Pos_building_enterable` 0x609CF0 at the tile's own position bytes `+4` / `+5` (one draw when that tile is usable)
/// and moves there. A centre that is not kind 2 runs the walk first and only when nothing is found steps one tile
/// west (0x6071E0 always steps west); a kind-2 centre moves to its main tile and runs the walk only when that tile
/// is off the map (none found: fail). Then `Tile_anchor` and the door scan as 0x6071E0 (decompile and disassembly
/// 0x607610..0x607876, run 49 c4; the street side test is the same: kind 0, `+0x28` bit 0, a pavement quarter).
pub fn street_spot(w: &World, links: &crate::world::fast_hash::LinkMap, map: &Map, rng: &mut GameRng, p: &mut Pos, gi: usize) -> bool {
    street_spot_by(w, &mut |x, y| tile_of_gang(w, links, x, y, gi), map, rng, p)
}

/// [`street_spot`] for the order steps (`Order_goto_step`, guard, own business, set up, buy, collect, donate,
/// explore, lie low, return to base, recruit, bribe, extort, intimidate, raid, bomb, smash up, torch, assault, kill
/// and `Accountant_audit_step`: every call pushes the gangster's gang byte `+0x84 & 0x1F`, disassembly of the 23
/// call sites of the thunk 0x402CFC, run 49 c5) on the World's RNG; the tile links are built only when the ring walk
/// runs (block centres).
pub fn street_spot_w(w: &mut World, map: &Map, p: &mut Pos, gang: u8) -> bool {
    let mut rng = w.rng;
    let mut links: Option<std::sync::Arc<crate::world::fast_hash::LinkMap>> = None;
    let wr: &World = w;
    let r = street_spot_by(
        wr,
        &mut |x, y| {
            let l = links.get_or_insert_with(|| crate::world::fast_hash::link_map(&wr.tile_links));
            tile_of_gang(wr, l, x, y, usize::from(gang & 0x1F))
        },
        map,
        &mut rng,
        p,
    );
    w.rng = rng;
    r
}

fn street_spot_by(w: &World, ours: &mut dyn FnMut(i32, i32) -> bool, map: &Map, rng: &mut GameRng, p: &mut Pos) -> bool {
    if map.tile(p.x.into(), p.y.into()).is_some_and(|t| t.kind == 1) {
        // run 82 f: the rule size (200 × 160 unless a Fan large city)
        let (rw, rh) = map.rule_size().tiles();
        crate::territory::ring_walk(p.x.into(), p.y.into(), rw as i32, rh as i32, |x, y| {
            p.x = x as i16;
            p.y = y as i16;
            !crate::path::has_door_street(map, x, y)
        });
    }
    let Some(t) = map.tile(p.x.into(), p.y.into()) else { return false };
    if !(1..=10).contains(&t.kind) {
        return false;
    }
    let mut t = *t;
    if p.x % 5 == 2 && p.y % 5 == 2 {
        let streets = Streets(map);
        let mut ring = |p: &mut Pos| -> bool {
            let (bx, by) = (i32::from(p.x) / 5 * 5, i32::from(p.y) / 5 * 5);
            for dx in 1..4 {
                for dy in 1..4 {
                    if (dx, dy) == (2, 2) {
                        continue;
                    }
                    let (tx, ty) = (bx + dx, by + dy);
                    let Some(st) = saved_tile(w, tx, ty) else { continue };
                    let (ox, oy) = ((st.base.b_4 as i16), (st.base.b_5 as i16));
                    if ours(tx, ty) && building_enterable(rng, &streets, ox, oy) {
                        p.x = ox;
                        p.y = oy;
                        return true;
                    }
                }
            }
            false
        };
        if t.kind == crate::map::kind::CENTRE {
            p.x = t.main.0;
            p.y = t.main.1;
            if map.tile(p.x.into(), p.y.into()).is_none() && !ring(p) {
                return false;
            }
        } else if !ring(p) {
            p.x -= 1;
        }
        let (ax, ay) = crate::path::tile_anchor(map, p.x.into(), p.y.into());
        p.x = ax as i16;
        p.y = ay as i16;
        let Some(a) = map.tile(p.x.into(), p.y.into()) else { return false };
        t = *a;
    }
    crate::path::door_scan(map, rng, p, t.building_type, 1)
}

/// [`tile_of_gang`] with the links built from the World (for tests and one-off callers).
pub fn gang_tile(w: &World, x: i32, y: i32, gi: usize) -> bool {
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    tile_of_gang(w, &links, x, y, gi)
}

/// The whole `Pos_street_tile_near` 0x609F40(x, y, gang `gi`) on the World's map (for tests; the game callers
/// reach only the [`centre_search`] case): the tile must be usable (else false, no draw); a closed kind-1 lot
/// (`+0xDC`, flags28 bit 4) without a street door (0x60DB50) searches its inner 3 x 3 tiles (x outer) for the first
/// with a street door that the gang owns or controls (no draw) and takes that tile's door scan (one draw); a kind-2
/// block centre takes its main tile's door scan; any other block centre runs [`centre_search`]; any other tile its
/// own door scan. Emulator goldens: test `centre_search_world_golden_*` (Week 25.011, run 16).
pub fn centre_search_world(w: &World, rng: &mut GameRng, x: i16, y: i16, gi: usize) -> bool {
    let map = w.place_map_shared();
    let streets = Streets(&map);
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    street_tile_near(w, &links, &map, &streets, rng, x, y, gi)
}

/// `Pos_street_tile_near` 0x609F40 for a position (x, y) on a prepared street view: the whole function, so that
/// every caller (Set Up Illegal's places 0x6923E0 / 0x692AE0 / 0x692140, the Rob scan, the recruit tiles) takes the
/// closed kind-1 lot branch as well (run 39 b: sds.02 week 67, a closed lot without a street door and without a
/// gang tile in its block draws nothing in the original; the two scans used to draw one `rand() % 4` there).
/// `streets` answers the tile virtuals (it may forward a linked part to its anchor), `map` is the saved map.
#[allow(clippy::too_many_arguments)]
pub fn street_tile_near<M: StreetMap>(
    w: &World,
    links: &crate::world::fast_hash::LinkMap,
    map: &crate::map::Map,
    streets: &M,
    rng: &mut GameRng,
    x: i16,
    y: i16,
    gi: usize,
) -> bool {
    let Some(t) = streets.tile(x, y) else { return false };
    if !(t.kind > 0 && t.kind < 11 && t.flags & 0x480 == 0 && t.busy == 0) {
        return false;
    }
    let closed = map.tile(x.into(), y.into()).is_some_and(|t| t.flags28 & 0x10 != 0);
    if t.kind == 1 && closed && !crate::path::has_door_street(map, x.into(), y.into()) {
        let (bx, by) = (i32::from(x) / 5 * 5, i32::from(y) / 5 * 5);
        for dx in 1..4 {
            for dy in 1..4 {
                let (tx, ty) = (bx + dx, by + dy);
                if (dx, dy) != (2, 2) && crate::path::has_door_street(map, tx, ty) && tile_of_gang(w, links, tx, ty, gi) {
                    // 0x60A0F3 jumps straight to the selected tile's door scan: it does not
                    // recheck that tile's busy state or 0x480 flags (MP9 W24, (136,127)).
                    return closed_lot_selected_door(rng, streets, tx as i16, ty as i16);
                }
            }
        }
        return false;
    }
    if x % 5 == 2 && y % 5 == 2 && t.kind != 2 {
        return centre_search(rng, streets, &|tx, ty| tile_of_gang(w, links, tx, ty, gi), x, y);
    }
    building_enterable(rng, streets, x, y)
}

fn closed_lot_selected_door<M: StreetMap>(rng: &mut GameRng, map: &M, x: i16, y: i16) -> bool {
    map.tile(x, y).is_some_and(|t| crate::behaviour::door_scan(rng, map, &t, x, y))
}

/// What the recruit tile search found.
#[derive(Debug, Clone)]
pub struct RecruitTiles {
    /// The 200 × 160 grid of the tiles taken.
    pub grid: BitGrid,
    /// The budget `0x568160(15)`.
    pub budget: i32,
    /// Always 0 now (the block-centre search of 0x609F40 is modelled, [`centre_search`]); kept for callers.
    pub centre_skipped: u32,
    /// Block-centre anchors (not kind 2) that ran the gang-owned search of 0x609F40.
    pub centre_searches: u32,
}

/// The Recruit node's tile search: spiral 0x60AD60 from the HQ `+0x2D0` over the map (blocks × 5) with callback
/// 0x675F50: a tile of kind 3 whose business type (virtual `+0x12C`) is '[' / '9' / '|' (0x5B, 0x39, 0x7C), or of
/// kind 8 with sub-type (0x6FD860, byte `+0x44`) 2, that is its own anchor (0x5C4610) and has a street tile at a
/// door (`Pos_street_tile_near` 0x609F40: one `rand() % 4` for the first side tried, as 0x609CF0) is set and
/// counted; the walk goes on while the count is below the budget.
pub fn recruit_tiles(w: &mut World, gi: usize) -> RecruitTiles {
    // 0x568160 builds its whole-map order head with ReportObject_ctor(0, 1): one order serial (run 22 emulator)
    take_serials(w, 1);
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let budget = recruit_budget(&map, &times);
    let g = crate::week::gang_data(w, gi);
    let hq = (i32::from(g.pos_2d0.x), i32::from(g.pos_2d0.y));
    let k8 = crate::population_week::Kind8Anchors::new(w);
    let (mw, mh) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    let mut out = RecruitTiles { grid: w.rule_size().tile_grid(), budget, centre_skipped: 0, centre_searches: 0 };
    let mut count = 0;
    let streets = Streets(&map);
    let mut rng = w.rng;
    let wr: &World = w;
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    crate::territory::ring_walk(hq.0, hq.1, mw, mh, |x, y| {
        if let Some(t) = saved_tile(wr, x, y) {
            let wanted = match (&t.body, t.kind) {
                (TileBody::Kind3 { k3, .. }, 3) => matches!(k3.b_44, 0x5B | 0x39 | 0x7C) && t.a == -1,
                (TileBody::Kind8 { b_44, .. }, 8) => *b_44 == 2 && k8.anchor(wr, x, y, *b_44) == (x, y),
                _ => false,
            };
            if wanted {
                let found = if x % 5 == 2 && y % 5 == 2 && t.kind != 2 {
                    out.centre_searches += 1;
                    centre_search(&mut rng, &streets, &|tx, ty| tile_of_gang(wr, &links, tx, ty, gi), x as i16, y as i16)
                } else {
                    building_enterable(&mut rng, &streets, x as i16, y as i16)
                };
                if found {
                    gset(&mut out.grid, x, y);
                    count += 1;
                }
            }
        }
        count < budget
    });
    w.rng = rng;
    out
}

/// What the Recruit node made.
#[derive(Debug, Clone)]
pub struct RecruitNode {
    pub tiles: RecruitTiles,
    /// The areas of the recruit orders (manpower 1), in the order made; empty = handler result 0.
    pub areas: Vec<BitGrid>,
    /// The serials of a deleted empty block order (0 or 2), taken after the orders' own ([`block_orders_counted`]).
    pub tail: i16,
}

/// The Recruit node handler 0x6760B0 for gang `gi`: [`recruit_tiles`], then when any tile was found
/// [`block_orders`] of type 15 (node `+0x44` = 1, result 2); else no orders (result 0).
pub fn recruit_node(w: &mut World, gi: usize) -> RecruitNode {
    let tiles = recruit_tiles(w, gi);
    let mut g = tiles.grid.clone();
    if gcount(&g) < 1 {
        return RecruitNode { tiles, areas: vec![], tail: 0 };
    }
    let (areas, tail) = recruit_block_orders(w, gi, &mut g);
    RecruitNode { tiles, areas, tail }
}

/// `GangPlan_block_orders` 0x6753B0(`g`, 15) for gang `gi` on the World: [`block_orders`] from the HQ `+0x2D0` with
/// the tile anchors and the recruit order time (also used by Recruit Lawyer / Recruit Accountant,
/// `crate::gang_ai_handlers8`). Returns the areas and the deleted order's serials ([`block_orders_counted`]).
pub fn recruit_block_orders(w: &mut World, gi: usize, g: &mut BitGrid) -> (Vec<BitGrid>, i16) {
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let gd = crate::week::gang_data(w, gi);
    let hq = Pos { x: gd.pos_2d0.x, y: gd.pos_2d0.y, sx: gd.pos_2d0.f_4 as i8, sy: gd.pos_2d0.f_5 as i8 };
    let k8 = crate::population_week::Kind8Anchors::new(w);
    let wr: &World = w;
    // Tile_anchor 0x5C4610 on the tiles left in the grid (`gang_ai_handlers7::world_anchor`: a linked kind-3 / 9
    // part gives its anchor's bytes, kind 8 0x5C4A60, kinds 6 / 7 0x5C4950 / 0x5C4700; run 49 c4: before, a part gave
    // (-1, -1) and kinds 6 / 7 the tile itself; the grid holds the recruit / lawyer / accountant tiles).
    let anchor = |x: i32, y: i32| -> (i32, i32) { crate::gang_ai_handlers7::world_anchor(wr, &k8, x, y) };
    let mut time = |a: &BitGrid| area_time(&map, &times, RECRUIT, a, hq);
    block_orders_counted(wr.rule_size(), g, (i32::from(hq.x), i32::from(hq.y)), &anchor, &mut time)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times() -> Vec<i32> {
        let mut t = vec![0; 32];
        t[15] = 100;
        t
    }

    /// Goldens: 0x568160 run by EmuCall (game at 0x20000000, crime time at `+0x16F8 + 0x20 type`, the static grid
    /// guard 0x7C4708 preset): (type, crime time) → budget.
    #[test]
    fn order_budget_golden() {
        let map = Map::from_spec("size 40 32");
        for (kind, crime, want) in [(15u8, 100, 30), (15, 300, 19), (19, 0, 42), (18, 500, 14)] {
            let mut t = vec![0; 32];
            t[usize::from(kind)] = crime;
            assert_eq!(order_budget(&map, &t, kind), want, "type {kind} time {crime}");
        }
        assert_eq!(order_budget(&map, &[0; 32], 3), 1);
    }

    /// Golden: 0x6756F0 run by EmuCall (HQ (10, 10), recruit crime time 100, week 12000, grid cells x 10..=49 on
    /// row 10): the order takes x 10..=37, the grid keeps x 38..=49.
    #[test]
    fn fill_order_area_golden() {
        let map = Map::from_spec("size 40 32");
        let t = times();
        let from = Pos { x: 10, y: 10, sx: 0, sy: 0 };
        let mut g = grid(200, 160);
        for x in 10..50 {
            gset(&mut g, x, 10);
        }
        let mut area = grid(200, 160);
        let mut time = |a: &BitGrid| area_time(&map, &t, RECRUIT, a, from);
        fill_order_area(&mut g, &mut area, (10, 10), &mut time);
        let row = |g: &BitGrid| (0..200).filter(|&x| gbit(g, x, 10)).collect::<Vec<_>>();
        assert_eq!(row(&area), (10..38).collect::<Vec<_>>());
        assert_eq!(row(&g), (38..50).collect::<Vec<_>>());
        assert_eq!(gcount(&area) + gcount(&g), 40);
    }

    #[test]
    fn fill_and_trim_fit_a_week() {
        let map = Map::from_spec("size 40 32");
        let t = times();
        let from = Pos { x: 10, y: 10, ..crate::path::NONE };
        let mut g = grid(200, 160);
        for x in 0..30 {
            gset(&mut g, x, 10);
        }
        let mut time = |a: &BitGrid| area_time(&map, &t, RECRUIT, a, from);
        let areas = block_orders(crate::map_size::MapSize::FIXED, &mut g, (10, 10), &|x, y| (x, y), &mut time);
        assert!(!areas.is_empty());
        for a in &areas {
            assert!(area_time(&map, &t, RECRUIT, a, from) <= WEEK);
        }
        let total: i32 = areas.iter().map(gcount).sum::<i32>() + gcount(&g);
        assert_eq!(total, 30);
        // the first order starts at the HQ cell
        assert!(gbit(&areas[0], 10, 10));
    }
    /// A 5 x 5 block for [`centre_search`]: street ring (kind 0, street kind 5), building tiles (kind 10) inside whose
    /// type 2 has doors on every side, type 1 none.
    struct Block5 {
        types: [u8; 8],
    }
    const RING: [(i16, i16); 8] = [(1, 1), (1, 2), (1, 3), (2, 1), (2, 3), (3, 1), (3, 2), (3, 3)];
    impl StreetMap for Block5 {
        fn tile(&self, x: i16, y: i16) -> Option<TileView> {
            if !(0..5).contains(&x) || !(0..5).contains(&y) {
                return None;
            }
            if x == 0 || y == 0 || x == 4 || y == 4 {
                return Some(TileView { kind: 0, street_ok: true, street_kind: 5, ..Default::default() });
            }
            let ty = if (x, y) == (2, 2) { 2 } else { i16::from(self.types[RING.iter().position(|&r| r == (x, y)).unwrap()]) };
            Some(TileView { kind: 10, building_type: ty, ..Default::default() })
        }
        fn door_on_side(&self, t: i16, _side: u8) -> bool {
            t == 2
        }
        fn street_kind_used(&self, kind: u8) -> bool {
            kind == 5
        }
    }

    #[test]
    fn closed_lot_selected_busy_building_still_draws_for_its_door() {
        struct Busy(Block5);
        impl StreetMap for Busy {
            fn tile(&self, x: i16, y: i16) -> Option<TileView> {
                self.0.tile(x, y).map(|mut t| { if (x, y) == (1, 1) { t.busy = 4; } t })
            }
            fn door_on_side(&self, t: i16, side: u8) -> bool { self.0.door_on_side(t, side) }
            fn street_kind_used(&self, kind: u8) -> bool { self.0.street_kind_used(kind) }
        }
        let map = Busy(Block5 { types: [2; 8] });
        let mut rng = GameRng::new(12345);
        assert!(closed_lot_selected_door(&mut rng, &map, 1, 1));
        let mut expected = GameRng::new(12345);
        expected.next();
        assert_eq!(rng.seed, expected.seed);
        let mut blocked = GameRng::new(12345);
        assert!(!building_enterable(&mut blocked, &map, 1, 1));
        assert_eq!(blocked.seed, 12345);
    }

    /// Goldens: 0x609F40 on the centre tile of a fabricated block (EmuMap, tools/recruitcase.py): (types of the 8
    /// ring tiles, owned ring tiles) → (result, draws).
    #[test]
    fn centre_search_golden() {
        let t2 = [2u8; 8];
        let owned = |set: &'static [usize]| move |x: i32, y: i32| set.contains(&RING.iter().position(|&r| r == (x as i16, y as i16)).unwrap_or(99));
        let cases: [([u8; 8], &'static [usize], bool, u32); 7] = [
            (t2, &[], false, 0),
            (t2, &[0], true, 2),
            (t2, &[7], true, 2),
            (t2, &[], false, 0), // other gang's tiles: not owned
            ([1, 1, 2, 2, 2, 2, 2, 2], &[0, 1, 2], true, 4),
            ([1; 8], &[0, 1, 2, 3, 4, 5, 6, 7], false, 8),
            (t2, &[1, 2], true, 2),
        ];
        for (i, (types, set, want, draws)) in cases.into_iter().enumerate() {
            let map = Block5 { types };
            let mut rng = GameRng::new(0x3039);
            let own = owned(set);
            assert_eq!(centre_search(&mut rng, &map, &own, 2, 2), want, "case {i}");
            let mut fresh = GameRng::new(0x3039);
            for _ in 0..draws {
                fresh.next();
            }
            assert_eq!(rng.next(), fresh.next(), "case {i}: {draws} draws");
        }
    }
}
