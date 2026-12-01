// SPDX-License-Identifier: GPL-3.0-or-later
//! The tile virtuals that `Person_alarm_tile` 0x5DD420 (person slot `+0x8C`) asks of the alarmed tile, per tile
//! class (run 20, helper "alarm"; docs/systems/tick_stubs.md "Run 20"):
//!
//! - **`+0x20` (kind)**: `Tile_kind` 0x61F7C0 (`MOV AL,[ECX+7]`) for every class but the linked part of a kind-3 / 9
//!   business (vtable 0x781260, `a != -1`), whose 0x6B79A0 forwards to its anchor `+0x6C` (`MOV ECX,[ECX+0x6C];
//!   JMP [vt+0x20]`).
//! - **`+0xA8` (controller)**: `Tile_controller` 0x525700 (`MOV EAX,[ECX+0x2C]`) for kinds 1 / 2 / 3 / 4 / 5 / 9
//!   / 10 (vtables 0x77F710, 0x781600, 0x780AC0, 0x781B58, 0x77E140, 0x77FF68, 0x7801B0); the linked part forwards
//!   to its anchor (0x6B7880, same pattern); kinds 6 / 7 / 8 (0x52D030 / 0x55ED70 / 0x6FDAD0, 120 bytes each,
//!   identical): `Tile_anchor` 0x5C4610 on the tile's own `+4/+5`; the tile itself → its `+0x2C`, else the
//!   anchor tile's (`Map_tile_at` 0x664D50) slot `+0xA8`. The street classes (0x782040, 0x780EB8) and the
//!   kind-12 / 13 class 0x780890 have no controller method in that slot (0 / a destructor / an unrelated
//!   routine): only reachable when a kind-6 / 7 door search finds nothing and lands on (bx + 5, by + 5);
//!   taken as "no controller"; never reached on the four city layouts of the saves (run 49 a5 scan, see
//!   [`controller_a8`]).
//!
//! Emulator golden: `tools/alarmtilecases.py` (0x5DD420 on real tile vtables), `crates/sim/tests/alarm_tile_golden.rs`.

use crate::world::{ObjId, World};

/// Which code answers slots `+0x20` / `+0xA8` of a tile (by its loader class, docs/formats/save_state.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileClass {
    /// Kinds 0 (streets) and 12 / 13: `Tile_kind`, no controller method.
    NoController,
    /// Kinds 1 / 2 / 3 / 4 / 5 / 9 / 10: `Tile_kind`, `Tile_controller` (`+0x2C`).
    Plain,
    /// A linked part of a kind-3 / 9 business: both slots of the anchor tile at this position.
    Linked { anchor: (i32, i32) },
    /// Kinds 6 / 7 / 8: `Tile_kind`; the controller of `Tile_anchor` 0x5C4610's tile.
    Anchored,
}

/// What the virtuals read of the map. `None` = no tile there (`Map_tile_at` 0x664D50 gives 0).
pub trait TileView<T: Copy> {
    fn class(&self, x: i32, y: i32) -> Option<TileClass>;
    /// `+7` (the kind byte `Tile_kind` returns).
    fn kind_byte(&self, x: i32, y: i32) -> u8;
    /// `+0x2C`.
    fn field_2c(&self, x: i32, y: i32) -> Option<T>;
    /// `Tile_anchor` 0x5C4610 of map position (x, y).
    fn anchor(&self, x: i32, y: i32) -> (i32, i32);
    /// The position bytes `+4` / `+5` of the tile at (x, y) (default: the map position, which they are except after
    /// a GX5 build, docs/BUGS.md).
    fn bytes(&self, x: i32, y: i32) -> (i32, i32) {
        (x, y)
    }
}

/// Slot `+0x20` of the tile at (x, y); `None` off the map.
pub fn kind_20<T: Copy>(v: &impl TileView<T>, x: i32, y: i32) -> Option<u8> {
    match v.class(x, y)? {
        TileClass::Linked { anchor: (ax, ay) } => v.class(ax, ay).map(|_| v.kind_byte(ax, ay)),
        _ => Some(v.kind_byte(x, y)),
    }
}

/// [`kind_20`] on [`WorldTiles`] from the map's copy of the saved tiles ([`crate::map::Map::saved_block_kinds`],
/// run 64 b: `Person_alarm_area` asks it on up to 21 x 21 tiles), the saved tiles when that block's copy is not
/// current. `GX_KINDS_VERIFY=1` checks every answer against [`kind_20`].
pub fn kind_20_world(v: &WorldTiles<'_>, x: i32, y: i32) -> Option<u8> {
    let got = kind_20_copy(v, x, y).unwrap_or_else(|| kind_20(v, x, y));
    if crate::map::kinds_verify() {
        assert_eq!(got, kind_20(v, x, y), "GX_KINDS_VERIFY: saved kind copy of tile ({x}, {y}) differs");
    }
    got
}

/// `Some(answer)` from the copy, `None` when the block's copy is not current.
fn kind_20_copy(v: &WorldTiles<'_>, x: i32, y: i32) -> Option<Option<u8>> {
    let c = &v.w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return Some(None);
    }
    let bi = ((y / 5) * bw + x / 5) as usize;
    let e = v.map.saved_block_kinds(&c.blocks, bi)?;
    let t = e[((y % 5) * 5 + x % 5) as usize];
    if t[0] == 0 {
        return Some(None);
    }
    if t[3] == 0xFF {
        return Some(Some(t[2]));
    }
    // a linked part: its anchor (in-block (a, b), the same block) answers when it is there
    let a = e[usize::from(t[3])];
    Some((a[0] != 0).then_some(a[2]))
}

/// Slot `+0xA8` of the tile at (x, y). The kind-6 / 7 / 8 recursion is cut after 8 steps (the original would
/// recurse for ever on an anchor chain that does not settle). Not reached: run 49 a5 scan with the door records
/// (`locations.dat`) of the 4 shipped saves and the 485 kept `.sav` files of `re/extract/state` (four city
/// layouts: 291 / 251 / 265 / 326 kind-6 / 7 / 8 tiles): every chain settles after at most one step (e.g. Week
/// 25.011: 41 tiles are their own anchor, 250 point at a tile that is), always on a kind-6 / 7 / 8 tile, never on a
/// street / kind-12 / 13 tile or a linked part.
pub fn controller_a8<T: Copy>(v: &impl TileView<T>, x: i32, y: i32) -> Option<T> {
    controller_depth(v, x, y, 8)
}

fn controller_depth<T: Copy>(v: &impl TileView<T>, x: i32, y: i32, depth: u8) -> Option<T> {
    if depth == 0 {
        return None;
    }
    match v.class(x, y)? {
        TileClass::NoController => None,
        TileClass::Plain => v.field_2c(x, y),
        TileClass::Linked { anchor: (ax, ay) } => controller_depth(v, ax, ay, depth - 1),
        // 0x52D030 / 0x55ED70 / 0x6FDAD0: `Tile_anchor` of the tile's own `+4` / `+5`; the same = its own `+0x2C`,
        // else slot `+0xA8` of the tile `Map_tile_at` gives at the anchor
        TileClass::Anchored => {
            let p = v.bytes(x, y);
            let a = v.anchor(p.0, p.1);
            if a == p {
                v.field_2c(x, y)
            } else {
                controller_depth(v, a.0, a.1, depth - 1)
            }
        }
    }
}

/// [`TileView`] on the World and the tick's map (kind 6 / 7 / 8 anchors from the map's door records, as
/// `building_remove::is_anchor`: without door records a kind-6 / 7 tile is its own anchor).
pub struct WorldTiles<'a> {
    pub w: &'a World,
    pub map: &'a crate::map::Map,
}

impl WorldTiles<'_> {
    fn saved(&self, x: i32, y: i32) -> Option<&formats::save::city::Tile> {
        crate::gang_ai_recruit::saved_tile(self.w, x, y)
    }
}

impl TileView<ObjId> for WorldTiles<'_> {
    fn class(&self, x: i32, y: i32) -> Option<TileClass> {
        let t = self.saved(x, y)?;
        Some(match t.kind {
            3 | 9 if t.a != -1 => {
                // 0x6B7540's +0x6C: the tile at in-block (a, b) (as tile_sale::virtual_tile; out of range: itself;
                // not reachable, run 49 a3 / a4: all 4107 linked tiles of each of the 4 saves are in range and the
                // port writes only -1 there)
                if (0..5).contains(&t.a) && (0..5).contains(&t.b) {
                    TileClass::Linked { anchor: (x / 5 * 5 + t.a, y / 5 * 5 + t.b) }
                } else {
                    TileClass::Plain
                }
            }
            1..=5 | 9 | 10 => TileClass::Plain,
            6..=8 => TileClass::Anchored,
            _ => TileClass::NoController,
        })
    }

    fn kind_byte(&self, x: i32, y: i32) -> u8 {
        self.saved(x, y).map_or(0, |t| t.base.b_7)
    }

    fn field_2c(&self, x: i32, y: i32) -> Option<ObjId> {
        let (bi, k) = super::order_business::idx(self.w, x as i16, y as i16)?;
        self.w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj())
    }

    fn bytes(&self, x: i32, y: i32) -> (i32, i32) {
        self.saved(x, y).map_or((x, y), |t| (i32::from(t.base.b_4), i32::from(t.base.b_5)))
    }

    /// `Tile_anchor` 0x5C4610 ([`crate::path::tile_anchor`] on the World's saved tiles: a linked kind-3 / 9 part
    /// gives its anchor's own bytes, kinds 6 / 7 / 8 the door searches of the map from the tile's own bytes).
    fn anchor(&self, x: i32, y: i32) -> (i32, i32) {
        let Some(t) = self.saved(x, y) else { return (x, y) };
        let sub = self.map.tile(x, y).map_or(0, |m| m.sub44);
        match t.kind {
            3 | 9 => crate::gang_intel::linked_anchor_bytes(self.w, x, y).unwrap_or((x, y)),
            6 | 7 if self.map.doors.is_empty() => (x, y),
            6 | 7 => crate::path::kind67_anchor(self.map, x, y, t.kind, sub),
            8 => crate::path::kind8_anchor(self.map, x, y, sub),
            _ => (x, y),
        }
    }
}

/// Slot `+0xA8` of the tile at (x, y) on the World and a map with its door records (run 27 C: every caller of the
/// controller in the order steps; the original calls the slot on whatever tile it holds, so a kind-6 / 7 / 8 part
/// answers with its anchor's controller).
pub fn controller_xy(w: &World, map: &crate::map::Map, x: i16, y: i16) -> Option<ObjId> {
    controller_a8(&WorldTiles { w, map }, x.into(), y.into())
}

/// Slot `+0xA8` for callers without the tick's map (the week's gang AI, the plan walk, `hit_effects_stubs`): a
/// kind-6 / 7 / 8 tile builds the place map (`World::place_map`, with the door records when the World has
/// assets) once; every other tile class needs no map.
pub struct LazyAnchors<'m> {
    given: Option<&'m crate::map::Map>,
    own: Option<std::sync::Arc<crate::map::Map>>,
}

impl<'m> LazyAnchors<'m> {
    pub fn new(map: Option<&'m crate::map::Map>) -> LazyAnchors<'m> {
        LazyAnchors { given: map, own: None }
    }

    pub fn controller(&mut self, w: &World, x: i16, y: i16) -> Option<ObjId> {
        if let Some(m) = self.given {
            return controller_xy(w, m, x, y);
        }
        if !crate::gang_ai_recruit::saved_tile(w, x.into(), y.into()).is_some_and(|t| matches!(t.kind, 6..=8)) {
            // kinds 1..5 / 9 / 10 and linked kind-3 / 9 parts (their anchor is a kind-3 / 9 tile): no map read
            let (bi, k) = super::order_business::idx(w, x, y)?;
            let (bi, k) = super::order_business::fwd(w, bi, k);
            return super::order_business::links(w, bi, k).0;
        }
        let m = &**self.own.get_or_insert_with(|| w.place_map_shared());
        controller_xy(w, m, x, y)
    }
}
