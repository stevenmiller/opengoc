// SPDX-License-Identifier: GPL-3.0-or-later
//! The goal tree's **Extort** node (type 15, handler 0x695790; docs/systems/gang_ai_extort.md): the tiles to extort
//! are found by the spiral search 0x60AD60 from the HQ tile with callback 0x690F20 → 0x690F50, then block orders of
//! type 18 (extort) are made over them (`GangPlan_block_orders` 0x6753B0, [`crate::gang_ai_recruit::block_orders`]).
//!
//! Read from the disassembly (the decompiler hides the grid `this` of the callback):
//! - grid 200 × 160 (map blocks × 5); budget `(i16)(Order_budget(18) × 9) × 6` ([`extort_budget`]);
//! - callback (x, y; grid, &count, &budget, node): `budget <= count` stops the walk; a cell inside 200 × 160 not yet
//!   in the grid nor in the gang's per-week grid **`+0x55C`** (200 × 160, made by `Gang_ctor`, cleared by
//!   `Gang_week_update` 0x6D08A0, used by nothing else) whose tile is of kind 3 or 9, is its own anchor (0x5C4610),
//!   has a street spot (`Pos_street_tile_near` 0x609F40 with the gang index — draws), is controlled by none of the
//!   gangs 0..3 (tile virtual `+0x58(g)`) and not owned by us (`+0x60(gang)`) is set in both grids and counted;
//! - n = count / 24, at least 1 when any (only tested for zero): block orders 18, node `+0x44` = 1, result 2;
//!   nothing found → 0. The node's `+0x08` (blocks wanted) is never read.

use crate::behaviour::{building_enterable, Pos, StreetMap};
use crate::rng::GameRng;
use crate::gang_ai_recruit::{area_time, centre_search, order_budget, saved_tile, Streets};
use crate::plans::{gbit, gset};
use crate::world::{Class, ObjId, Ref, World};
use formats::save::city::TileBody;
use formats::save::objects::BitGrid;

/// Order type extort.
pub const EXTORT: u8 = 18;

/// The tile budget of the Extort search from `Order_budget` 0x568160(18): `(i16)(b × 9) × 6`.
pub fn extort_budget(order_budget_18: i32) -> i32 {
    i32::from(order_budget_18.wrapping_mul(9) as i16) * 6
}

/// The gang index (0..3) of a controller / owner reference: a gang object, or a member (types 0x1C..0x1F) of one.
fn gang_ix(w: &World, r: Ref) -> Option<u8> {
    let o = r.obj()?;
    let g: ObjId = match w.obj(o).class {
        Class::Gang => o,
        Class::T1C | Class::Hood | Class::T1F => crate::actions::gang_of(w, o)?,
        _ => return None,
    };
    if w.obj(g).class != Class::Gang {
        return None;
    }
    let i = crate::actions::gang_index(w, g);
    (usize::from(i) < w.gang_bytes()).then_some(i)
}

/// What the Extort tile search found.
#[derive(Debug, Clone)]
pub struct ExtortTiles {
    /// The 200 × 160 grid of the tiles taken.
    pub grid: BitGrid,
    /// [`extort_budget`].
    pub budget: i32,
    /// Tiles taken.
    pub count: i32,
    /// Kind-3 / 9 anchors looked at, and those with a street spot.
    pub anchors: i32,
    pub reachable: i32,
}

/// The Extort node's tile search (spiral 0x60AD60 from the HQ `+0x2D0` with callback 0x690F50). `planned` is the
/// gang's per-week grid `+0x55C` (200 × 160); the tiles taken are added to it.
/// The tile virtuals `+0x58` / `+0x60` are `gang_ai_recruit::tile_of_gang` (controller `+0x2C` / owner `+0x30`
/// links, a linked kind-3 / 9 part forwarding to its anchor; run 49 c4).
pub fn extort_tiles(w: &mut World, gi: usize, planned: &mut BitGrid) -> ExtortTiles {
    // 0x568160 builds its whole-map order head with ReportObject_ctor(0, 1): one order serial (run 22 emulator)
    crate::gang_ai_recruit::take_serials(w, 1);
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let budget = w.city_rules.expansion.search_budget(extort_budget(order_budget(&map, &times, EXTORT)));
    let g = crate::week::gang_data(w, gi);
    let hq = (i32::from(g.pos_2d0.x), i32::from(g.pos_2d0.y));
    let (mw, mh) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    let mut out = ExtortTiles { grid: w.rule_size().tile_grid(), budget, count: 0, anchors: 0, reachable: 0 };
    let streets = Streets(&map);
    let mut rng = w.rng;
    let wr: &World = w;
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    let bw = wr.game.city.blocks_w as i32;
    let link = |x: i32, y: i32| links.get(&((((y / 5) * bw + x / 5) as u32), ((y % 5) * 5 + x % 5) as u8)).copied();
    let me = gi as u8;
    // virtual +0x60(gang) or +0x58(gang) of a tile for the centre search of 0x609F40: a linked part answers as
    // its anchor (`gang_ai_recruit::tile_of_gang`, EmuWeek-checked for 0x609F40; run 49 c4: before, a part gave false)
    let ours = |x: i32, y: i32| -> bool { crate::gang_ai_recruit::tile_of_gang(wr, &links, x, y, gi) };
    let facts = |x: i32, y: i32| -> Option<CellFacts> {
        let t = saved_tile(wr, x, y)?;
        let (kind, anchor) = (t.kind as u8, t.a == -1);
        // run 82 s: the tile's links only for an anchor of kind 3 / 9, the only cells whose `controlled` / `owned`
        // [`extort_cell`] reads (the walk visits every tile of a Huge city: the link lookups were most of its time)
        if !((kind == 3 || kind == 9) && anchor) {
            return Some(CellFacts { kind, anchor, controlled: false, owned: false });
        }
        let (ctrl, owner) = link(x, y).unwrap_or((Ref::Null, Ref::Null));
        Some(CellFacts {
            kind,
            // Tile_anchor 0x5C4610 on kinds 3 / 9: a part of a linked business (a != -1) is not its own anchor
            anchor,
            controlled: gang_ix(wr, ctrl).is_some(),
            owned: gang_ix(wr, owner) == Some(me),
        })
    };
    let mut st = CellState { grid: &mut out.grid, planned, count: 0, budget, anchors: 0, reachable: 0 };
    // run 82 t: the walk visits every tile of the map until the budget is used (a Huge city's 128 000 tiles, each
    // read from the game's blocks); the callback does nothing on a tile that is not of kind 3 / 9 (and stops the walk
    // only by the budget, at any cell). So only the kind-3 / 9 tiles of the map (from the map's kinds) are given to
    // it, ring by ring, in the walk's order within each ring ([`crate::territory::ring_place`]): the same calls with
    // the same results and draws, the same stop.
    // run 82 aj: the rings walked directly in their order ([`crate::territory::ring_walk_in`], the order
    // `ring_place` ranks), giving the in-map kind-3 / 9 tiles to the callback: the same calls as the lists sorted by
    // ring and place, without the whole-map scan and the sorts, and the walk ends at the budget's stop
    // run 82 aj: that order of the kind-3 / 9 tiles is kept per HQ ([`with_ring_order`]) while the map's kinds stay
    let (cx, cy) = hq;
    with_ring_order(wr, &map, (cx, cy), (mw, mh), |order| {
        for &(x, y) in order {
            if !extort_cell(&mut rng, &streets, &facts, &ours, &mut st, i32::from(x), i32::from(y)) {
                break;
            }
        }
    });
    out.count = st.count;
    out.anchors = st.anchors;
    out.reachable = st.reachable;
    w.rng = rng;
    out
}

/// Run 82 aj: the in-map kind-3 / 9 tiles in [`crate::territory::ring_walk_in`] order from an HQ, kept for the
/// city's blocks (`Blocks::id`) while no block version moved, or while the kind-3 / 9 cells of the map are the same.
struct RingCache {
    src: u64,
    dims: (i32, i32),
    ver: Vec<u64>,
    /// Per map cell (row by row): kind 3 or 9.
    member: Vec<bool>,
    /// (HQ, its order), the latest last.
    orders: Vec<((i32, i32), Vec<(i16, i16)>)>,
}

thread_local! {
    static RINGS: std::cell::RefCell<Option<RingCache>> = const { std::cell::RefCell::new(None) };
}

/// `GX_RING_VERIFY=1`: every use of the kept order checks the map's kind-3 / 9 cells against the kept ones.
fn ring_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_RING_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

fn kind_members(map: &crate::map::Map, (mw, mh): (i32, i32)) -> Vec<bool> {
    let mut v = Vec::with_capacity((mw * mh).max(0) as usize);
    for y in 0..mh {
        for x in 0..mw {
            v.push(matches!(map.kind_at(x, y), Some(3 | 9)));
        }
    }
    v
}

/// The order of the extort walk's tiles from `hq` ([`with_ring_order`]), given to `f`.
fn with_ring_order<R>(w: &World, map: &crate::map::Map, hq: (i32, i32), dims: (i32, i32), f: impl FnOnce(&[(i16, i16)]) -> R) -> R {
    let blocks = &w.game.city.blocks;
    RINGS.with(|c| {
        let mut c = c.borrow_mut();
        let ok = c.as_ref().is_some_and(|k| k.src == blocks.id() && k.dims == dims);
        if !ok {
            *c = Some(RingCache { src: blocks.id(), dims, ver: blocks.versions().to_vec(), member: kind_members(map, dims), orders: vec![] });
        }
        let k = c.as_mut().expect("set above");
        if k.ver.as_slice() != blocks.versions() {
            let m = kind_members(map, dims);
            if m != k.member {
                k.member = m;
                k.orders.clear();
            }
            k.ver.clear();
            k.ver.extend_from_slice(blocks.versions());
        }
        if ring_verify() {
            assert!(kind_members(map, dims) == k.member, "extort ring cache: kinds differ");
        }
        let at = match k.orders.iter().position(|(h, _)| *h == hq) {
            Some(i) => i,
            None => {
                let (mw, mh) = dims;
                let mut list = Vec::new();
                let member = &k.member;
                crate::territory::ring_walk_in(hq.0, hq.1, mw, mh, |x, y| {
                    if member[(y * mw + x) as usize] {
                        list.push((x as i16, y as i16));
                    }
                    true
                });
                if k.orders.len() >= 16 {
                    k.orders.remove(0);
                }
                k.orders.push((hq, list));
                k.orders.len() - 1
            }
        };
        f(&k.orders[at].1)
    })
}

/// What the callback needs to know about a tile (virtuals of the tile at (x, y)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CellFacts {
    /// Virtual `+0x20`.
    pub kind: u8,
    /// `Tile_anchor` 0x5C4610 gives the tile itself.
    pub anchor: bool,
    /// Virtual `+0x58(g)` for some g in 0..3.
    pub controlled: bool,
    /// Virtual `+0x60(gang)`.
    pub owned: bool,
}

/// The callback's grids and counters.
pub struct CellState<'a> {
    pub grid: &'a mut BitGrid,
    /// Gang `+0x55C`.
    pub planned: &'a mut BitGrid,
    pub count: i32,
    pub budget: i32,
    pub anchors: i32,
    pub reachable: i32,
}

/// The callback 0x690F50 for one cell; returns false to stop the walk (count reached the budget).
/// `ours` = the gang-owned test of the centre search (virtual `+0x60(gang)` or `+0x58(gang)`).
/// Verified by EmuMap (tools/extortcase.py, 15 cases: result, count, both grid bits, draws; test `cell_golden`).
pub fn extort_cell<M: StreetMap>(
    rng: &mut GameRng,
    map: &M,
    facts: &dyn Fn(i32, i32) -> Option<CellFacts>,
    ours: &dyn Fn(i32, i32) -> bool,
    st: &mut CellState,
    x: i32,
    y: i32,
) -> bool {
    if st.budget <= st.count {
        return false;
    }
    // run 82 f: the grid is the rule size's tile grid (200 × 160 unless a Fan large city)
    if !(0..st.grid.w as i32).contains(&x) || !(0..st.grid.h as i32).contains(&y) || gbit(st.grid, x, y) || gbit(st.planned, x, y) {
        return true;
    }
    let Some(f) = facts(x, y) else { return true };
    if (f.kind != 3 && f.kind != 9) || !f.anchor {
        return true;
    }
    st.anchors += 1;
    // Pos_street_tile_near 0x609F40 with the gang index
    let found = if x % 5 == 2 && y % 5 == 2 {
        centre_search(rng, map, ours, x as i16, y as i16)
    } else {
        building_enterable(rng, map, x as i16, y as i16)
    };
    if !found {
        return true;
    }
    st.reachable += 1;
    if f.controlled || f.owned {
        return true;
    }
    gset(st.grid, x, y);
    gset(st.planned, x, y);
    st.count += 1;
    true
}

/// What the Extort node made.
#[derive(Debug, Clone)]
pub struct ExtortNode {
    pub tiles: ExtortTiles,
    /// The areas of the extort orders (manpower 1), in the order made; empty = handler result 0.
    pub areas: Vec<BitGrid>,
    /// The serials of a deleted empty block order (0 or 2, `crate::gang_ai_recruit::block_orders_counted`).
    pub tail: i16,
}

/// The Extort handler 0x695790 for gang `gi`: [`extort_tiles`], then [`crate::gang_ai_recruit::block_orders`] of type 18 when any tile was
/// found (the caller sets node `+0x44` = 1 and returns 2), else nothing (result 0).
pub fn extort_node(w: &mut World, gi: usize, planned: &mut BitGrid) -> ExtortNode {
    let tiles = extort_tiles(w, gi, planned);
    if tiles.count == 0 {
        return ExtortNode { tiles, areas: vec![], tail: 0 };
    }
    let mut g = tiles.grid.clone();
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let gd = crate::week::gang_data(w, gi);
    let hq = Pos { x: gd.pos_2d0.x, y: gd.pos_2d0.y, sx: gd.pos_2d0.f_4 as i8, sy: gd.pos_2d0.f_5 as i8 };
    let k8 = crate::population_week::Kind8Anchors::new(w);
    let wr: &World = w;
    // Tile_anchor 0x5C4610 on the cells of the inner 3 × 3 (as the Recruit node)
    let anchor = |x: i32, y: i32| -> (i32, i32) {
        match saved_tile(wr, x, y) {
            Some(t) if (t.kind == 3 || t.kind == 9) && t.a != -1 => (-1, -1),
            Some(t) => match &t.body {
                TileBody::Kind8 { b_44, .. } => k8.anchor(wr, x, y, *b_44),
                _ => (x, y),
            },
            None => (x, y),
        }
    };
    let mut time = |a: &BitGrid| area_time(&map, &times, EXTORT, a, hq);
    let (areas, tail) =
        crate::gang_ai_recruit::block_orders_counted(wr.rule_size(), &mut g, (i32::from(hq.x), i32::from(hq.y)), &anchor, &mut time);
    ExtortNode { tiles, areas, tail }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::grid;

    use crate::behaviour::TileView;

    const INNER: [(i32, i32); 9] = [(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (2, 3), (3, 1), (3, 2), (3, 3)];

    /// The 5 x 5 block of tools/extortcase.py: street ring (kind 0, street kind 5), inner tokens `kind owner type`.
    struct Block<'a>(&'a [&'a str]);
    impl Block<'_> {
        fn tok(&self, x: i32, y: i32) -> &str {
            self.0[INNER.iter().position(|&p| p == (x, y)).unwrap()]
        }
    }
    impl StreetMap for Block<'_> {
        fn tile(&self, x: i16, y: i16) -> Option<TileView> {
            let (x, y) = (i32::from(x), i32::from(y));
            if !(0..5).contains(&x) || !(0..5).contains(&y) {
                return None;
            }
            if x == 0 || y == 0 || x == 4 || y == 4 {
                return Some(TileView { kind: 0, street_ok: true, street_kind: 5, ..Default::default() });
            }
            let t = self.tok(x, y).as_bytes();
            let kind = if t[0] == b'3' { 3 } else { 10 };
            Some(TileView { kind, building_type: i16::from(t[2] - b'0'), ..Default::default() })
        }
        fn door_on_side(&self, t: i16, _side: u8) -> bool {
            t == 2
        }
        fn street_kind_used(&self, kind: u8) -> bool {
            kind == 5
        }
    }

    /// Goldens of the callback 0x690F50 (EmuMap, `python -I tools/extortcase.py`, seed 0x3039, gang 1, budget 5):
    /// name, inner tokens, x, y, flags (F count = budget, G in the search grid, P in `+0x55C`) → result, count,
    /// search-grid bit, `+0x55C` bit, draws.
    const GOLDEN: &str = "\
plain 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 1 1 1 1
owned_us 3o2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 0 0 0 1
ctrl_us 3c2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 0 0 0 1
ctrl_other 3x2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 0 0 0 1
owned_other 3y2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 1 1 1 1
no_door 3.1,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 0 0 0 1
kind10 a.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 - 1 0 0 0 0
full 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 F 0 5 0 0 0
in_grid 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 G 1 0 1 0 0
in_55c 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 1 1 P 1 0 0 1 0
centre_none 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 2 2 - 1 0 0 0 0
centre_owned_ring 3o2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 2 2 - 1 1 1 1 2
centre_ctrl_ring_nodoor 3c1,3c2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 2 2 - 1 1 1 1 3
edge_33 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 3 3 - 1 1 1 1 1
out_of_map 3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2,3.2 200 3 - 1 0 0 0 0
";

    #[test]
    fn cell_golden() {
        for line in GOLDEN.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let toks: Vec<&str> = f[1].split(',').collect();
            let (x, y): (i32, i32) = (f[2].parse().unwrap(), f[3].parse().unwrap());
            let flags = f[4];
            let want: Vec<i32> = f[5..10].iter().map(|v| v.parse().unwrap()).collect();
            let map = Block(&toks);
            let facts = |x: i32, y: i32| -> Option<CellFacts> {
                if !(1..4).contains(&x) || !(1..4).contains(&y) {
                    return Some(CellFacts::default());
                }
                let t = map.tok(x, y).as_bytes();
                Some(CellFacts {
                    kind: if t[0] == b'3' { 3 } else { 10 },
                    anchor: true,
                    controlled: matches!(t[1], b'c' | b'x'),
                    owned: t[1] == b'o',
                })
            };
            let ours = |x: i32, y: i32| (1..4).contains(&x) && (1..4).contains(&y) && matches!(map.tok(x, y).as_bytes()[1], b'o' | b'c');
            let (mut g, mut p) = (grid(200, 160), grid(200, 160));
            if flags.contains('G') {
                gset(&mut g, x, y);
            }
            if flags.contains('P') {
                gset(&mut p, x, y);
            }
            let mut st = CellState { grid: &mut g, planned: &mut p, count: if flags.contains('F') { 5 } else { 0 }, budget: 5, anchors: 0, reachable: 0 };
            let mut rng = GameRng::new(0x3039);
            let r = extort_cell(&mut rng, &map, &facts, &ours, &mut st, x, y);
            let count = st.count;
            let got = vec![i32::from(r), count, i32::from(gbit(&g, x, y)), i32::from(gbit(&p, x, y))];
            assert_eq!(got, want[..4], "{}", f[0]);
            let mut fresh = GameRng::new(0x3039);
            for _ in 0..want[4] {
                fresh.next();
            }
            assert_eq!(rng.next(), fresh.next(), "{}: {} draws", f[0], want[4]);
        }
    }

    #[test]
    fn budget_truncates_to_i16() {
        assert_eq!(extort_budget(10), 540);
        assert_eq!(extort_budget(4000), i32::from((36000i32) as i16) * 6);
    }
}
