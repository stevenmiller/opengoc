// SPDX-License-Identifier: GPL-3.0-or-later
//! The city map as the simulation reads it (docs/systems/map.md): tiles in blocks of 5 × 5, the street "quarter"
//! table (game `+0x1220`), the river bands (game `+0x1398`) and the block types.
//!
//! [`Map`] is an owned copy of the runtime fields the rules read, built from a parsed save
//! ([`Map::from_game`] / [`Map::from_world`]) or from a small text description for tests ([`Map::from_spec`]).
//! Field names follow the runtime tile object (`+0x28` …), not the save's read order; the conversion from the
//! saved bytes is in [`Tile::from_saved`].

use crate::behaviour::{city_side, Pos};
use formats::save::city::{City, TileBody};
use formats::save::game::GameState;

/// Tile kinds (the byte `+7`, virtual slot `+0x20`; the save's `kind` byte).
pub mod kind {
    /// Street, pavement, road, park … (classes 0x710F10 / 0x6737A0).
    pub const STREET: u8 = 0;
    /// Empty building lot (class 0x523FD0).
    pub const LOT: u8 = 1;
    /// Block centre tile of a big building (class 0x6EC160).
    pub const CENTRE: u8 = 2;
    /// Plain tiles (class 0x61ED70) — kinds 12 and 13 (13 is the constructor's default).
    pub const PLAIN_12: u8 = 12;
    pub const PLAIN_13: u8 = 13;
}

/// Bits of a street tile's `+0x2C` (docs/systems/map.md).
pub mod flag2c {
    /// Bits 0–3: lane / approach mask (vehicles compare it with their own lane mask).
    pub const LANES: u32 = 0x0F;
    /// The tile is part of a junction (set by the junction tile class 0x6737A0; `+0x30` holds the index).
    pub const JUNCTION: u32 = 0x10;
    /// Destination of an owned vehicle (set with 0x40 by `Vehicle_set_destination` 0x618360).
    pub const OWNED_DEST: u32 = 0x20;
    /// Destination of a vehicle (0x618360 sets it on the new destination tile, clears it on the old one).
    pub const DEST: u32 = 0x40;
    /// A vehicle stands on the tile (way-point kind 2 "stop on the tile and take it").
    pub const TAKEN: u32 = 0x80;
}

/// One map tile: the runtime fields the rules read. Building fields are zero on street tiles and vice versa.
///
/// The tile's own position bytes `+4` / `+5` are not stored here (run 81 g, Fan large city step 3): they equal the
/// map position except after a GX5 build; [`Map::own_xy`] answers them (the map position, or the entry of
/// [`Map::moved_xy`]). That keeps the tile at 36 bytes with u16 positions (`Tile::SIZE` test).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Tile {
    /// `+7`: tile kind (0 street, 1 lot, 2 block centre, 3–10 buildings, 12/13 plain).
    pub kind: u8,
    /// `+6` (constructor 0xFF): the tile's overlay location, an index into location list `+0x828` (the street
    /// drawer's case 7 at 0x5C35D0 / 0x71FFB0, the elevated railway column; 0xFF = none; `game::street`).
    /// `+8` (constructor 0): the hot-spot / Recent Events flag (`Tile_set_hot_spot` 0x61F7F0, vt `+0x2C`; bits 1
    /// bomb, 2 body, 4 fire; docs/systems/trouble.md). The rules read and write it on the save tile
    /// ([`crate::trouble`], `World::or_hot_spot`); this map copy is only carried along (save -> map, and a new
    /// city's 0 into its save).
    pub b6: u8,
    pub b8: u8,
    /// `+0x18`: building type (index into the building-type table game `+0x7BC`, 0x14 bytes each); the save's
    /// `path_c` word of the tile base.
    pub building_type: u16,
    /// `+0x28`: street tiles: bit 0 = people may walk here (pavement), bit 1 = vehicles may drive here (road);
    /// building tiles: the packed byte `bits_28` (bits 0–3, 4 = closed / for sale, 5–7).
    pub flags28: u8,
    /// `+0x29` (street tiles): the street kind, index into the quarter table (4 bytes per kind). 0x36 = not part of
    /// the street network (both path finders stop there); 0x37+ never walkable for the people path finder.
    pub street_kind: u8,
    /// `+0x2C` (street tiles): [`flag2c`] bits 0–7 and four 4-bit counters at bits 8–23 (the saved 3 bytes).
    /// Building tiles: a pointer in the game (the controlling object), 0 here.
    pub flags2c: u32,
    /// `+0x30` (junction street tiles, class 0x6737A0): bits 5–15 junction index (game `+0x6F78` table; run 81 g:
    /// bits 5–18 on a Fan large city, [`crate::map_size::MapSize::junction_index_mask`]), bits 2–3
    /// the junction side a vehicle enters by (copied into the vehicle's `+0x140` bits 2–3 and read by
    /// `junction_lane`, `tick::vehicle_slots_run`). Bits 2–4 are one 3-bit field written by `TileKind0B_set_junction`
    /// 0x673970 (`new_city::world_map::junction_bits`): the tile's corner of its crossing 0–3, 4 (bit 4) in an avenue
    /// crossing; 0x673970 reads it back to choose the junction kind, and 0x611300 copies only bits 2–3 (`& 0xC`).
    /// Bits 0–1 are only loaded and saved (`w >> 14` / `w << 14`, 0x6738E0 / 0x673880); no other reader in the dump
    /// (run 50 d2 scan for `+0x30` field reads).
    pub bits30: u32,
    /// `+0x38`, `+0x3C`, `+0x40` (building tiles): packed fields of the saved `Building` part.
    pub bits38: u32,
    pub b3c: u8,
    pub bits40: u32,
    /// `+0x56`, `+0x58` (block centre tiles, kinds 2 and 4): the main tile of the building.
    pub main: (i16, i16),
    /// A linked part of a multi-tile building (kind-3 class 0x6B74D0, vtable 0x781260): the map position of its
    /// anchor tile (pointer at `+0x6C`, where its virtuals forward); `Tile_anchor` 0x5C4610 (virtual `+0x11C`; the
    /// plain kind-3 tile 0x780AC0 answers 0 = itself) returns that tile's own `x` / `y` (`+4`, `+5`; differs from the
    /// map position only after a GX5 build). `None` for every other tile. From saves: the tile's `a` / `b`
    /// (anchor column / row in the block) when `a` ≠ −1 ([`Tile::from_saved`]).
    pub anchor: Option<(u16, u16)>,
    /// Kind-8 tiles (class 0x6FD6B0, vtable 0x781A10): the sub-type byte `+0x44` (`Kind8_subtype` 0x6FD860), which
    /// groups the tiles of one kind-8 building for `Kind8_anchor` 0x5C4A60 ([`crate::path::kind8_anchor`]). 0 for
    /// every other tile. Kind-7 tiles: the charity type `+0x44` (`Charity_type` 0x55EBD0, compared by 0x5C4700).
    pub sub44: u8,
}

impl Tile {
    /// The runtime fields of a saved tile (the readers' bit packing: docs/systems/map.md).
    pub fn from_saved(t: &formats::save::city::Tile) -> Tile {
        let b = &t.base;
        let mut out = Tile {
            kind: t.kind,
            b6: b.b_6,
            b8: b.b_8,
            building_type: b.path_c,
            ..Tile::default()
        };
        // Linked kind-3 / 9 parts (TileKind3B, vtable 0x781260): the saved a / b are the anchor's tile column / row
        // inside the block (the anchor itself has a = -1: `Block_read` 0x54EE90 makes kind 3 / 9 with a == -1 a
        // `TileKind3_ctor` / `TileKind9_ctor` tile and any other a a `TileKind3B_ctor` 0x6B7540 part, run 49 d).
        if (t.kind == 3 || t.kind == 9) && t.a != -1 {
            let (bx, by) = (u16::from(b.b_4) - u16::from(b.b_4) % 5, u16::from(b.b_5) - u16::from(b.b_5) % 5);
            // a / b in 0..5: a tile of the block (any map size); anything else is the original's byte sum (wraps)
            let add = |p: u16, d: i32| if (0..5).contains(&d) { p + d as u16 } else { u16::from((p as u8).wrapping_add(d as u8)) };
            out.anchor = Some((add(bx, t.a), add(by, t.b)));
        }
        let street = |out: &mut Tile, b_29: u8, b_28: u8, bits: &[u8; 3]| {
            out.street_kind = b_29;
            out.flags28 = b_28;
            out.flags2c = u32::from(bits[0]) | u32::from(bits[1]) << 8 | u32::from(bits[2]) << 16;
        };
        match &t.body {
            TileBody::Kind0 { b_29, b_28, bits_2c } => street(&mut out, *b_29, *b_28, bits_2c),
            TileBody::Kind0B { b_29, b_28, bits_2c, bits_30 } => {
                street(&mut out, *b_29, *b_28, bits_2c);
                // TileKind0B_read 0x6738E0; the constructor sets the junction flag.
                // the object's +0x30 as the reader builds it (formats::save::city::junction_word_from_v1)
                out.bits30 = *bits_30;
                out.flags2c |= flag2c::JUNCTION;
            }
            TileBody::Plain => {}
            body => {
                let bl = match body {
                    TileBody::Kind1 { building }
                    | TileBody::Kind2 { building, .. }
                    | TileBody::Kind3 { building, .. }
                    | TileBody::Kind4 { building, .. }
                    | TileBody::Kind5 { building, .. }
                    | TileBody::Kind6 { building, .. }
                    | TileBody::Kind7 { building, .. }
                    | TileBody::Kind8 { building, .. }
                    | TileBody::Kind9 { building, .. }
                    | TileBody::Kind10 { building } => building,
                    TileBody::Kind0 { .. } | TileBody::Kind0B { .. } | TileBody::Plain => unreachable!(),
                };
                // TileBuilding_read 0x5241B0.
                out.flags28 = bl.bits_28;
                out.bits38 = u32::from(bl.bits_38_a & 7)
                    | (u32::from(bl.bits_38_b) & 0x7FF) << 3
                    | (u32::from(bl.bits_38_c) & 1) << 14;
                out.b3c = bl.b_3c;
                if let TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } = body {
                    out.main = (k2.rec_56.a as i16, k2.rec_56.b as i16);
                }
                if let TileBody::Kind8 { b_44, .. } = body {
                    out.sub44 = *b_44;
                }
                // Kind 7: the charity type (`Charity_type` 0x55EBD0 = `+0x44`, 0..2; TileKind7_read 0x55E810 reads
                // v_44[0] into +0x44).
                if let TileBody::Kind7 { v_44, .. } = body {
                    out.sub44 = v_44[0] as u8;
                }
                let lo = u32::from(bl.bits_40_lo);
                out.bits40 = (lo >> 7) | ((lo >> 6) & 1) << 1 | (lo & 3) << 6 | u32::from(bl.bits_40_hi) << 8;
            }
        }
        out
    }

    /// The junction index of a junction tile (`+0x30 >> 5`).
    pub fn junction_index(&self) -> Option<u16> {
        (self.kind == kind::STREET && self.flags2c & flag2c::JUNCTION != 0).then_some((self.bits30 >> 5) as u16)
    }

    /// One of the four 4-bit counters of `+0x2C` (bits 8–23): per lane (bit 4 → `i` = 0, 1 → 1, 2 → 2, 8 → 3), the
    /// number of vehicle slots on this tile in that lane, 0..=15 (`tick::vehicle::slots::count_slots`, 0x614400 /
    /// 0x6144D0).
    pub fn counter(&self, i: u32) -> u8 {
        ((self.flags2c >> (8 + 4 * i)) & 0xF) as u8
    }

    /// Building tile kinds as `Pos_is_building` 0x6064C0 counts them: 1..=11.
    pub fn is_building(&self) -> bool {
        (1..12).contains(&self.kind)
    }
}

/// One block of 5 × 5 tiles: the fields the path code reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Block {
    /// `+0x64`: block type (0x25 = a bridge over the river, 0x22..0x29 river-side types; docs/systems/map.md).
    pub kind: u32,
    /// `+0x68`: density byte (civilian destinations, vehicle destinations).
    pub density: u8,
}

/// One column of the river table (game `+0x1398 + 8·column`, chunk 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Band {
    /// Bit 0: the river turns (runs diagonally) in this column; bits 1–7: its block row.
    pub value: u32,
    /// The signed number of block rows the river moves in this column (only used when bit 0 is set).
    pub step: i8,
}

impl Band {
    /// The river's block row in this column (`(value & 0xFE) >> 1`).
    pub fn row(&self) -> i32 {
        ((self.value & 0xFE) >> 1) as i32
    }
    pub fn slanted(&self) -> bool {
        self.value & 1 != 0
    }
}

/// A band entry that puts the river below every map row (fabricated maps without a river).
pub const NO_RIVER: Band = Band { value: 0xFE, step: 0 };

/// The map: blocks, tiles, the quarter table and the river table.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Map {
    /// Blocks per row / block rows (game `+0x2C8`, `+0x2CC`); tiles: 5 × these (`+0x2D0`, `+0x2D4`).
    pub blocks_w: i32,
    pub blocks_h: i32,
    /// Blocks row by row.
    pub blocks: Vec<Block>,
    /// Tiles row by row (`y · tiles_w + x`).
    pub tiles: Vec<Tile>,
    /// Game `+0x1220` (chunk 11): 4 bytes per street kind; byte `2·qx + qy` is non-zero when the quarter (qx, qy)
    /// of the tile (sub-tile coordinates / 0x30) is pavement people may stand on.
    pub quarters: Vec<u8>,
    /// Game `+0x1398` (chunk 0): 40 columns.
    pub bands: Vec<Band>,
    /// Game `+0x2DC` (chunk 0): the railway's block column (`new_city::train`: the train enters at x = `+0x2DC` · 5 +
    /// 2; `new_city::template` sets it with the map); `0x606640` compares x with it. Run 49 d5.
    pub g_2dc: i32,
    /// The four door bytes (west, south, north, east; −1 = none) of each building type: game `+0x7BC` records,
    /// bytes `+0xA..+0xD` = the `b` field of the `locations.dat` records ([`Map::set_doors`]). Empty = no doors.
    pub doors: Vec<[i8; 4]>,
    /// Run 62 a: what [`Map::sync_bits38`] last copied (not map data: equal in every map, see [`BitsSync`]).
    #[canonical(skip)]
    pub(crate) sync: BitsSync,
    /// Run 64 b: the kind byte of every tile, compact (see [`KindCache`]).
    #[canonical(skip)]
    pub(crate) kinds: KindCache,
    /// Run 81 g: the tiles whose own position bytes `+4` / `+5` differ from their map position (bug GX5: a big
    /// building's inner tiles), by tile index `y · tiles_w + x`. Empty on almost every map; [`Map::own_xy`].
    pub moved_xy: std::collections::BTreeMap<u32, (u16, u16)>,
}

/// Run 64 b: a copy of every tile's `kind` (one byte per tile, row by row) so the hot street tests ([`Map::kind_at`]:
/// the vehicle slots, the officers' scan) do not read the 176-byte tiles. Valid only while it has one byte per
/// tile; built by [`Map::index_kinds`] (each [`Map::sync_bits38`], i.e. every tick); [`Map::tile_mut`] hands out a
/// [`TileMut`] that writes the tile's kind back into it when dropped. The map's other writers (the builders
/// `from_spec` / `from_city`) run before it is built. `GX_KINDS_VERIFY=1` checks every read against the tile and
/// the whole copy on every `index_kinds`. Not map data: equal and printed the same in every map.
#[derive(Clone, Default)]
pub(crate) struct KindCache(Vec<[u8; 2]>);

impl PartialEq for KindCache {
    fn eq(&self, _: &KindCache) -> bool {
        true
    }
}

impl Eq for KindCache {}

impl std::fmt::Debug for KindCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("..")
    }
}

pub(crate) fn kinds_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_KINDS_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

/// The tile [`Map::tile_mut`] hands out: writes its kind into the map's [`KindCache`] when dropped.
pub struct TileMut<'a> {
    tile_ref: &'a mut Tile,
    /// Run 82 t: the kind and the street kind (`+0x29`) of the tile.
    kind_slot: Option<&'a mut [u8; 2]>,
}

impl std::ops::Deref for TileMut<'_> {
    type Target = Tile;
    fn deref(&self) -> &Tile {
        self.tile_ref
    }
}

impl std::ops::DerefMut for TileMut<'_> {
    fn deref_mut(&mut self) -> &mut Tile {
        self.tile_ref
    }
}

impl Drop for TileMut<'_> {
    fn drop(&mut self) {
        if let Some(k) = self.kind_slot.as_deref_mut() {
            *k = [self.tile_ref.kind, self.tile_ref.street_kind];
        }
    }
}

/// The state of [`Map::sync_bits38`] (run 62 a): the id of the game's [`formats::save::city::Blocks`] it last
/// copied from and the version of each block then. A block whose version did not move has not been mutably
/// accessed since, so its building bits / density still equal the map's copy. `src == 0`: nothing copied yet (the
/// next sync reads every block). Compares equal and prints the same in every map (bookkeeping, not data).
#[derive(Clone, Default)]
pub(crate) struct BitsSync {
    src: u64,
    seen: Vec<u64>,
    /// Run 64 b: per saved tile (block `bi`, tile `k` at `25 bi + k`) what the tile virtual `+0x20` reads, copied
    /// with the building bits: [present, kind, `base.b_7`, linked anchor `5 b + a` of an in-range linked kind-3 / 9
    /// part or 0xFF] ([`Map::saved_block_kinds`]).
    saved: Vec<[u8; 4]>,
}

impl PartialEq for BitsSync {
    fn eq(&self, _: &BitsSync) -> bool {
        true
    }
}

impl Eq for BitsSync {}

impl std::fmt::Debug for BitsSync {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BitsSync")
    }
}

/// `GX_BITS38_VERIFY=1` (read once): every [`Map::sync_bits38`] also makes the full re-read on a copy of the map and
/// panics when the block-version path left anything different (a writer that bypassed the marks).
fn bits38_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_BITS38_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

/// Run 82 t: the `+0x2C` flag word of every tile of a map ([`Map::flags2c_copy`]): the week's vehicle placements
/// kept a whole copy of a map (≈ 4.6 MB on Huge) only to compare these words afterwards.
pub struct Flags2cCopy {
    pub blocks_w: i32,
    pub blocks_h: i32,
    v: Vec<Flags2c>,
}

/// One tile's word of [`Flags2cCopy`].
#[derive(Clone, Copy)]
pub struct Flags2c {
    pub flags2c: u32,
}

impl Flags2cCopy {
    /// The word of tile (x, y), as [`Map::tile`] answers.
    pub fn tile(&self, x: i32, y: i32) -> Option<&Flags2c> {
        let (w, h) = (self.blocks_w * 5, self.blocks_h * 5);
        (x >= 0 && y >= 0 && x < w && y < h).then(|| &self.v[(y * w + x) as usize])
    }
}

impl Map {
    /// The flag words `+0x2C` of every tile ([`Flags2cCopy`]).
    pub fn flags2c_copy(&self) -> Flags2cCopy {
        Flags2cCopy { blocks_w: self.blocks_w, blocks_h: self.blocks_h, v: self.tiles.iter().map(|t| Flags2c { flags2c: t.flags2c }).collect() }
    }

    pub fn tiles_w(&self) -> i32 {
        self.blocks_w * 5
    }
    pub fn tiles_h(&self) -> i32 {
        self.blocks_h * 5
    }

    /// `Map_tile_at` 0x664D50: `None` outside 0 ≤ x < tiles_w, 0 ≤ y < tiles_h.
    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        (x >= 0 && y >= 0 && x < self.tiles_w() && y < self.tiles_h()).then(|| &self.tiles[(y * self.tiles_w() + x) as usize])
    }

    /// The tile that answers the virtuals `+0x20` (kind), `+0x88` (flag word) and `+0xC8` (state) of the tile at
    /// (x, y): a linked kind-3 / 9 part (vtable 0x781260) forwards them to its anchor `+0x6C`
    /// (`Pos_building_enterable` 0x609CF0 reads all three through the vtable); any other tile is its own. Run 56 a:
    /// the order tile test of a collect order (default city seed 4, week 5 tick 12912) found a damaged part (state 2)
    /// whose anchor was repaired (state 0) enterable in the original.
    pub fn virtual_tile(&self, x: i32, y: i32) -> Option<&Tile> {
        let t = self.tile(x, y)?;
        Some(t.anchor.and_then(|(ax, ay)| self.tile(i32::from(ax), i32::from(ay))).unwrap_or(t))
    }

    /// `Tile_anchor` 0x5C4610 of a linked kind-3 / 9 part at (x, y): its anchor tile's own position bytes (`None`
    /// for any other tile).
    pub fn linked_anchor_bytes(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let (ax, ay) = self.tile(x, y)?.anchor?;
        self.own_xy(ax.into(), ay.into())
    }

    /// The own position bytes `+4` / `+5` of the tile at map (x, y) (`None` off the map): (x, y) itself, or the
    /// [`Map::moved_xy`] entry of a tile a GX5 build moved. Run 81 g: derived, so they hold any map position.
    #[inline]
    pub fn own_xy(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if !(x >= 0 && y >= 0 && x < self.tiles_w() && y < self.tiles_h()) {
            return None;
        }
        if self.moved_xy.is_empty() {
            return Some((x, y));
        }
        let i = (y * self.tiles_w() + x) as u32;
        Some(self.moved_xy.get(&i).map_or((x, y), |&(a, b)| (i32::from(a), i32::from(b))))
    }

    /// Sets the own position bytes of the tile at map (x, y) (see [`Map::own_xy`]); off the map: nothing.
    pub fn set_own_xy(&mut self, x: i32, y: i32, own: (i32, i32)) {
        if !(x >= 0 && y >= 0 && x < self.tiles_w() && y < self.tiles_h()) {
            return;
        }
        let i = (y * self.tiles_w() + x) as u32;
        if own == (x, y) {
            self.moved_xy.remove(&i);
        } else {
            self.moved_xy.insert(i, (own.0 as u16, own.1 as u16));
        }
    }

    pub fn tile_mut(&mut self, x: i32, y: i32) -> Option<TileMut<'_>> {
        let w = self.tiles_w();
        if !(x >= 0 && y >= 0 && x < w && y < self.tiles_h()) {
            return None;
        }
        let i = (y * w + x) as usize;
        let kind_slot = if self.kinds.0.len() == self.tiles.len() { self.kinds.0.get_mut(i) } else { None };
        Some(TileMut { tile_ref: &mut self.tiles[i], kind_slot })
    }

    /// The kind of the tile at (x, y) (`None` off the map), from the compact [`KindCache`] when it is built (run 64 b).
    #[inline]
    /// Run 69 f: asks the CPU for what [`Map::kind_at`] and [`Map::tile`] read of tile (x, y). A hint only.
    #[inline]
    pub fn prefetch_tile(&self, x: i32, y: i32) {
        if x >= 0 && y >= 0 && x < self.tiles_w() && y < self.tiles_h() {
            let i = (y * self.tiles_w() + x) as usize;
            if let Some(k) = self.kinds.0.get(i) {
                crate::tick::people::prefetch(k);
            }
            if let Some(t) = self.tiles.get(i) {
                crate::tick::people::prefetch(t);
            }
        }
    }

    #[inline]
    pub fn kind_at(&self, x: i32, y: i32) -> Option<u8> {
        if !(x >= 0 && y >= 0 && x < self.tiles_w() && y < self.tiles_h()) {
            return None;
        }
        let i = (y * self.tiles_w() + x) as usize;
        if self.kinds.0.len() != self.tiles.len() {
            return Some(self.tiles[i].kind);
        }
        let k = self.kinds.0[i][0];
        if kinds_verify() {
            assert_eq!(k, self.tiles[i].kind, "GX_KINDS_VERIFY: kind copy of tile ({x}, {y}) differs from the tile");
        }
        Some(k)
    }

    /// Run 82 t: the street kind `+0x29` of the tile at (x, y) when it is a street tile (`None` for any other tile
    /// and off the map), from the compact [`KindCache`] when it is built (the router's breadth-first search steps
    /// over thousands of tiles per search).
    #[inline]
    pub fn street_kind_of(&self, x: i32, y: i32) -> Option<u8> {
        if !(x >= 0 && y >= 0 && x < self.tiles_w() && y < self.tiles_h()) {
            return None;
        }
        let i = (y * self.tiles_w() + x) as usize;
        if self.kinds.0.len() != self.tiles.len() {
            let t = &self.tiles[i];
            return (t.kind == kind::STREET).then_some(t.street_kind);
        }
        let [k, s] = self.kinds.0[i];
        if kinds_verify() {
            let t = &self.tiles[i];
            assert_eq!([k, s], [t.kind, t.street_kind], "GX_KINDS_VERIFY: kind copy of tile ({x}, {y}) differs from the tile");
        }
        (k == kind::STREET).then_some(s)
    }

    /// Builds the [`KindCache`] when it does not have one byte per tile (run 64 b); with `GX_KINDS_VERIFY=1` checks
    /// the whole copy against the tiles.
    pub fn index_kinds(&mut self) {
        if self.kinds.0.len() != self.tiles.len() {
            self.kinds.0.clear();
            self.kinds.0.extend(self.tiles.iter().map(|t| [t.kind, t.street_kind]));
        } else if kinds_verify() {
            let bad = self.tiles.iter().zip(&self.kinds.0).position(|(t, &k)| [t.kind, t.street_kind] != k);
            assert!(bad.is_none(), "GX_KINDS_VERIFY: kind copy differs from tile {bad:?}");
        }
    }

    /// The block at block coordinates (no range check in the original: callers stay inside the map).
    pub fn block(&self, bx: i32, by: i32) -> Option<&Block> {
        (bx >= 0 && by >= 0 && bx < self.blocks_w && by < self.blocks_h).then(|| &self.blocks[(by * self.blocks_w + bx) as usize])
    }

    /// The block holding tile (x, y) (C division by 5, as the game's `x / 5` on i16).
    pub fn block_of(&self, x: i16, y: i16) -> Option<&Block> {
        self.block(i32::from(x / 5), i32::from(y / 5))
    }

    /// A byte of the quarter table: street kind `k`, quarter (`qx`, `qy`).
    pub fn quarter(&self, k: u8, qx: i32, qy: i32) -> bool {
        self.quarters.get(usize::from(k) * 4 + (qx * 2 + qy) as usize).is_some_and(|&b| b != 0)
    }

    /// Whether any quarter of street kind `k` is pavement.
    pub fn kind_has_pavement(&self, k: u8) -> bool {
        (0..4).any(|i| self.quarters.get(usize::from(k) * 4 + i).is_some_and(|&b| b != 0))
    }

    /// The river band of a tile column (`x / 5`).
    pub fn band(&self, x: i16) -> Band {
        self.bands.get((x / 5) as usize).copied().unwrap_or(NO_RIVER)
    }

    /// `Pos_city_side` 0x606540: −1 / 0 / 1 = north of the river / on it / south of it.
    pub fn side(&self, x: i16, y: i16) -> i8 {
        // The original indexes by signed column. West of the map the two bytes it uses
        // can fall in the quarter table (+0x1220), just before the river table (+0x1398).
        let column = x / 5;
        if column < 0 {
            let offset = (0x1398 - 0x1220) + 8 * i32::from(column);
            if let Some(bytes) = self.quarters.get(offset as usize..).filter(|s| s.len() >= 5) {
                return city_side(x, y, u32::from(bytes[0]), bytes[4] as i8);
            }
        }
        let b = self.band(x);
        city_side(x, y, b.value, b.step)
    }

    /// `0x606450`: a street tile whose quarter under the sub-tile position is pavement.
    pub fn on_pavement(&self, p: Pos) -> bool {
        self.tile(p.x.into(), p.y.into())
            .is_some_and(|t| t.kind == kind::STREET && self.quarter(t.street_kind, i32::from(p.sx / 0x30), i32::from(p.sy / 0x30)))
    }

    /// Builds the map of a parsed save.
    pub fn from_game(g: &GameState) -> Map {
        let c: &City = &g.city;
        let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
        let mut tiles = vec![Tile::default(); (bw * bh * 25) as usize];
        let mut blocks = Vec::with_capacity((bw * bh) as usize);
        let mut moved_xy = std::collections::BTreeMap::new();
        for (bi, b) in c.blocks.iter().enumerate() {
            blocks.push(Block { kind: b.v_64, density: b.b_68 });
            put_block_tiles(&mut tiles, &mut moved_xy, bw, bi, b);
        }
        let bands = g.chunk0.history.iter().map(|h| Band { value: h.value, step: h.step as u8 as i8 }).collect();
        Map {
            blocks_w: bw,
            blocks_h: bh,
            blocks,
            tiles,
            quarters: g.chunk11.g_1220.clone(),
            bands,
            g_2dc: g.chunk0.g_2dc as i32,
            doors: vec![],
            // the first sync_bits38 re-reads every block
            sync: BitsSync::default(),
            kinds: KindCache::default(),
            moved_xy,
        }
    }

    /// Run 65 a: [`Map::from_game`] through `cache` (`World::place_map`: the week passes build the map thousands of
    /// times a week, ~0.7 ms each). The cache holds the map of the last call with the [`formats::save::city::Blocks`]
    /// instance and block versions it was built from; a block whose version did not move was not mutably accessed
    /// since, so only the blocks that moved are rebuilt (the same code as `from_game`), and the other inputs (sizes,
    /// quarter / river tables, `+0x2DC`) are compared. Exact by construction; `GX_MAPCACHE_VERIFY=1` checks every
    /// answer against `from_game`.
    pub fn from_game_cached(g: &GameState, cache: &MapCache) -> Map {
        let mut slot = cache.0.lock().unwrap_or_else(|e| e.into_inner());
        Map::cached_update(g, &mut slot).clone()
    }

    /// Run 82 f: [`Map::from_game_cached`] with the door table `doors` (as `World::place_map` sets it) as a shared,
    /// read-only map: when neither the game's blocks nor the other inputs nor the doors changed since the last call,
    /// the same map is returned again instead of a copy (a copy of a Huge city's tiles is ≈ 4.6 MB, ≈ 0.9 ms). Equal
    /// to `from_game_cached` + the doors by construction (`GX_MAPCACHE_VERIFY=1` checks it).
    pub fn from_game_shared(g: &GameState, cache: &MapCache, doors: Option<&Vec<[i8; 4]>>) -> std::sync::Arc<Map> {
        let mut slot = cache.0.lock().unwrap_or_else(|e| e.into_inner());
        Map::cached_update(g, &mut slot);
        let k = slot.as_mut().expect("cached_update fills the slot");
        let fresh = k.shared.as_ref().is_some_and(|s| match doors {
            Some(d) => s.doors == *d,
            None => s.doors == k.map.doors,
        });
        if !fresh {
            let mut m = k.map.clone();
            if let Some(d) = doors {
                m.doors.clone_from(d);
            }
            k.shared = Some(std::sync::Arc::new(m));
        }
        let m = k.shared.clone().expect("set above");
        if mapcache_verify() {
            let mut want = Map::from_game(g);
            if let Some(d) = doors {
                want.doors.clone_from(d);
            }
            assert!(*m == want, "GX_MAPCACHE_VERIFY: the shared map differs from Map::from_game");
        }
        m
    }

    /// Run 82 t: whether `map`'s inputs other than the blocks — the street quarter table, the bands, `+0x2DC` and the
    /// door table — are those [`World::place_map`](crate::world::World::place_map) would give it now.
    pub(crate) fn from_world_inputs_equal(map: &Map, w: &crate::world::World) -> bool {
        let g = &w.game;
        let same_bands = map.bands.len() == g.chunk0.history.len()
            && map.bands.iter().zip(&g.chunk0.history).all(|(b, h)| b.value == h.value && b.step == h.step as u8 as i8);
        let doors = match &w.assets {
            Some(a) => map.doors == a.doors,
            None => map.doors.is_empty(),
        };
        map.quarters == g.chunk11.g_1220 && same_bands && map.g_2dc == g.chunk0.g_2dc as i32 && doors
    }

    /// The update of [`Map::from_game_cached`]'s cache (the blocks that moved, the other inputs); returns the cached
    /// map. Drops the shared answer when anything changed.
    fn cached_update<'a>(g: &GameState, slot: &'a mut Option<CachedMap>) -> &'a Map {
        let c: &City = &g.city;
        let blocks = &c.blocks;
        let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
        match slot.as_mut() {
            Some(k) if k.src == blocks.id() && k.ver.len() == blocks.len() && k.map.blocks_w == bw && k.map.blocks_h == bh => {
                let ver = blocks.versions();
                let mut changed = false;
                // run 82 r: the shared answer, when no one holds it any more, takes the same block updates in place
                // (it is the cached map with another door table; a copy of a Huge map per change was a fifth of a
                // late Huge gang turn: the plan scans change blocks between their map requests)
                let mut shared = k.shared.as_mut().and_then(std::sync::Arc::get_mut);
                for bi in 0..ver.len() {
                    if k.ver[bi] != ver[bi] {
                        let b = &blocks[bi];
                        k.map.blocks[bi] = Block { kind: b.v_64, density: b.b_68 };
                        put_block_tiles(&mut k.map.tiles, &mut k.map.moved_xy, bw, bi, b);
                        if let Some(s) = shared.as_deref_mut() {
                            s.blocks[bi] = Block { kind: b.v_64, density: b.b_68 };
                            put_block_tiles(&mut s.tiles, &mut s.moved_xy, bw, bi, b);
                        }
                        k.ver[bi] = ver[bi];
                        changed = true;
                    }
                }
                if k.map.quarters != g.chunk11.g_1220 {
                    k.map.quarters.clone_from(&g.chunk11.g_1220);
                    changed = true;
                }
                let same_bands = k.map.bands.len() == g.chunk0.history.len()
                    && k.map.bands.iter().zip(&g.chunk0.history).all(|(b, h)| b.value == h.value && b.step == h.step as u8 as i8);
                if !same_bands {
                    k.map.bands = g.chunk0.history.iter().map(|h| Band { value: h.value, step: h.step as u8 as i8 }).collect();
                    changed = true;
                }
                if k.map.g_2dc != g.chunk0.g_2dc as i32 {
                    k.map.g_2dc = g.chunk0.g_2dc as i32;
                    changed = true;
                }
                if changed {
                    match shared {
                        Some(s) => {
                            s.quarters.clone_from(&k.map.quarters);
                            s.bands.clone_from(&k.map.bands);
                            s.g_2dc = k.map.g_2dc;
                        }
                        None => k.shared = None,
                    }
                }
            }
            _ => {
                let m = Map::from_game(g);
                *slot = Some(CachedMap { map: m, src: blocks.id(), ver: blocks.versions().to_vec(), shared: None });
            }
        }
        let m = &slot.as_ref().expect("filled above").map;
        if mapcache_verify() {
            assert!(*m == Map::from_game(g), "GX_MAPCACHE_VERIFY: the cached map differs from Map::from_game");
        }
        m
    }

    /// The door bytes of the building types from `locations.dat` (records read by 0x726890; game `+0x7BC` points
    /// at them; 0x726610 bounds the index by the i16 record count at game `+0x7B8` and reads the 0x14-byte records
    /// at `+0x7BC`; the draw-exact path goldens run on real maps with this table).
    pub fn set_doors(&mut self, loc: &formats::locations::LocationsDat) {
        self.doors = loc.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect();
    }

    /// The map of a world with its door table when the world has its assets (run 38 D: the original's map always has
    /// the door table; same as `World::place_map`).
    pub fn from_world(w: &crate::world::World) -> Map {
        w.place_map()
    }

    /// The building flags `+0x38` (bits 0–2 the "busy" count, 3–13 the flags, 14) of every tile and each block's
    /// `+0x68` read again from the game: the tick's map is built once at the load, but the week's events change them
    /// (fire, a raid's mark, an attack lowering `+0x68`; run 35 B: a resident's random destination 0x606840 drew its
    /// density test on a stale `+0x68`, busy week sadasd.01 tick 3082). `tick::run_tick` calls it every tick.
    /// Run 62 a: re-reads only the blocks whose [`formats::save::city::Blocks`] version moved since the last sync
    /// (every block on the first sync, or when the game's blocks are another instance); exact by construction, and
    /// `GX_BITS38_VERIFY=1` checks it against the full re-read on every call.
    pub fn sync_bits38(&mut self, g: &GameState) {
        let blocks = &g.city.blocks;
        let full = self.sync.src != blocks.id() || self.sync.seen.len() != blocks.len();
        let check = bits38_verify().then(|| {
            let mut m = self.clone();
            m.sync_bits38_blocks(g, |_| true);
            m
        });
        if full {
            self.sync_bits38_blocks(g, |_| true);
        } else {
            // run 62 a: only the blocks mutably accessed since the last sync ([`formats::save::city::Blocks`]); the
            // others still hold what the last sync copied (the map's bits38 / density have no other writer)
            let seen = std::mem::take(&mut self.sync.seen);
            let ver = blocks.versions();
            self.sync_bits38_blocks(g, |bi| seen[bi] != ver[bi]);
            self.sync.seen = seen;
        }
        self.sync.src = blocks.id();
        self.sync.seen.clear();
        self.sync.seen.extend_from_slice(blocks.versions());
        self.index_kinds();
        if let Some(m) = check {
            if m.blocks != self.blocks || m.tiles != self.tiles {
                let bad = (0..self.blocks.len().min(m.blocks.len()))
                    .find(|&bi| {
                        m.blocks[bi] != self.blocks[bi] || {
                            let w = self.tiles_w();
                            let (bx, by) = ((bi as i32 % self.blocks_w) * 5, (bi as i32 / self.blocks_w) * 5);
                            (0..25).any(|k| {
                                let i = ((by + k / 5) * w + bx + k % 5) as usize;
                                m.tiles.get(i) != self.tiles.get(i)
                            })
                        }
                    });
                panic!("GX_BITS38_VERIFY: block-version sync differs from the full re-read (block {bad:?})");
            }
        }
    }

    /// Run 64 b: the 25 [present, kind, `b_7`, link] entries of saved block `bi` copied by the last
    /// [`Map::sync_bits38`] from `blocks`, when that block has not been mutably accessed since (its
    /// [`formats::save::city::Blocks`] version did not move); `None` otherwise (read the saved tiles).
    pub(crate) fn saved_block_kinds(&self, blocks: &formats::save::city::Blocks, bi: usize) -> Option<&[[u8; 4]]> {
        if self.sync.src != blocks.id() || self.sync.seen.get(bi) != blocks.versions().get(bi) {
            return None;
        }
        self.sync.saved.get(bi * 25..bi * 25 + 25)
    }

    /// The re-read of [`Map::sync_bits38`] for the blocks `pick` selects.
    fn sync_bits38_blocks(&mut self, g: &GameState, pick: impl Fn(usize) -> bool) {
        let bw = g.city.blocks_w as i32;
        self.sync.saved.resize(g.city.blocks.len() * 25, [0; 4]);
        for (bi, b) in g.city.blocks.iter().enumerate() {
            if !pick(bi) {
                continue;
            }
            let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
            for (k, t) in b.tiles.iter().enumerate() {
                let link = if matches!(t.kind, 3 | 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b) {
                    (t.b * 5 + t.a) as u8
                } else {
                    0xFF
                };
                self.sync.saved[bi * 25 + k] = [1, t.kind, t.base.b_7, link];
                let (x, y) = (bx * 5 + k as i32 % 5, by * 5 + k as i32 / 5);
                let i = (y * bw * 5 + x) as usize;
                let Some(m) = self.tiles.get_mut(i) else { continue };
                let live_flags2c = m.flags2c;
                let mut fresh = Tile::from_saved(t);
                if m.kind == kind::STREET && fresh.kind == kind::STREET {
                    fresh.flags2c = live_flags2c;
                }
                *m = fresh;
                self.set_own_xy(x, y, (i32::from(t.base.b_4), i32::from(t.base.b_5)));
            }
            // the block's `+0x68` too (bomb / smash / torch lower it: destination density).
            if let Some(m) = self.blocks.get_mut(bi) {
                m.density = b.b_68;
            }
        }
    }

    /// A small fabricated map from text (golden tests; the emulator image builder `tools/mapcase.py` reads the same
    /// format). Lines: `size W H` (blocks), `q K b0 b1 b2 b3` (quarter bytes of street kind K, hex), `band C V S`
    /// (column, value hex, signed step), `btype BX BY T` (block type hex), `door T w s n e` (door bytes of building
    /// type T, decimal), `row Y t…` (5·W tile tokens of row Y). Run 81 g (large city step 3): `anchor X Y AX AY` makes
    /// the tile (X, Y) a linked kind-3 part of the kind-3 anchor (AX, AY), `junction X Y` makes the street tile (X, Y) a
    /// junction tile with `+0x30` = `junction_bits_in(size, X, Y, no avenues)`, `own X Y OX OY` gives the tile (X, Y)
    /// the own position bytes (OX, OY) (a GX5 tile); they must follow the rows.
    /// Tokens: `#` / `#t` = building (kind 10, type 0 / t hex), `Snn` / `Rnn` / `Bnn` / `Xnn` = street tile of street kind `nn` (hex)
    /// with `+0x28` = 1 / 2 / 3 / 0, optionally `:hh` = `+0x2C` (hex). Unlisted rows are buildings, unlisted bands have no river.
    pub fn from_spec(spec: &str) -> Map {
        let mut m = Map { blocks_w: 0, blocks_h: 0, blocks: vec![], tiles: vec![], quarters: vec![0; 376], bands: vec![NO_RIVER; 40], g_2dc: 0, doors: vec![], sync: BitsSync::default(), kinds: KindCache::default(), moved_xy: Default::default() };
        let hex = |s: &str| u32::from_str_radix(s, 16).unwrap_or_else(|_| panic!("bad hex {s}"));
        for line in spec.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            match p.first().copied() {
                Some("size") => {
                    m.blocks_w = p[1].parse().unwrap();
                    m.blocks_h = p[2].parse().unwrap();
                    m.blocks = vec![Block::default(); (m.blocks_w * m.blocks_h) as usize];
                    m.tiles = vec![Tile { kind: 10, ..Tile::default() }; (m.blocks_w * m.blocks_h * 25) as usize];
                    // the river table: the original's 40 columns (game `+0x1398`), one per column of a wider map
                    // (run 81 c; identical for every map up to 40 columns)
                    m.bands.resize((m.blocks_w as usize).max(40), NO_RIVER);
                }
                Some("q") => {
                    let k = hex(p[1]) as usize;
                    for i in 0..4 {
                        m.quarters[k * 4 + i] = hex(p[2 + i]) as u8;
                    }
                }
                Some("band") => m.bands[p[1].parse::<usize>().unwrap()] = Band { value: hex(p[2]), step: p[3].parse().unwrap() },
                Some("door") => {
                    let t: usize = p[1].parse().unwrap();
                    if m.doors.len() <= t {
                        m.doors.resize(t + 1, [-1; 4]);
                    }
                    for i in 0..4 {
                        m.doors[t][i] = p[2 + i].parse().unwrap();
                    }
                }
                Some("btype") => {
                    let (bx, by): (i32, i32) = (p[1].parse().unwrap(), p[2].parse().unwrap());
                    m.blocks[(by * m.blocks_w + bx) as usize].kind = hex(p[3]);
                }
                Some("row") => {
                    let y: i32 = p[1].parse().unwrap();
                    assert_eq!(p.len() - 2, m.tiles_w() as usize, "row {y}: {} tokens", p.len() - 2);
                    for (x, tok) in p[2..].iter().enumerate() {
                        let mut t = m.tile_mut(x as i32, y).unwrap();
                        if let Some(ty) = tok.strip_prefix('#') {
                            t.kind = 10;
                            t.building_type = if ty.is_empty() { 0 } else { hex(ty) as u16 };
                            continue;
                        }
                        t.kind = kind::STREET;
                        let (tok, f2c) = tok.split_once(':').unwrap_or((tok, "0"));
                        t.flags2c = hex(f2c);
                        t.flags28 = match &tok[..1] {
                            "S" => 1,
                            "R" => 2,
                            "B" => 3,
                            "X" => 0,
                            o => panic!("bad tile token {o}"),
                        };
                        t.street_kind = hex(&tok[1..]) as u8;
                    }
                }
                Some("anchor") => {
                    let n: Vec<i32> = p[1..5].iter().map(|s| s.parse().unwrap()).collect();
                    m.tile_mut(n[2], n[3]).expect("anchor on the map").kind = 3;
                    let mut t = m.tile_mut(n[0], n[1]).expect("part on the map");
                    t.kind = 3;
                    t.anchor = Some((n[2] as u16, n[3] as u16));
                }
                Some("junction") => {
                    let (x, y): (i32, i32) = (p[1].parse().unwrap(), p[2].parse().unwrap());
                    let bits = crate::new_city::world_map::junction_bits_in(m.size(), x, y, &[-1; 4], &[-1; 4]);
                    let mut t = m.tile_mut(x, y).expect("junction on the map");
                    assert_eq!(t.kind, kind::STREET, "junction ({x}, {y}) on a street tile");
                    t.flags2c |= flag2c::JUNCTION;
                    t.bits30 = bits;
                }
                Some("own") => {
                    let n: Vec<i32> = p[1..5].iter().map(|s| s.parse().unwrap()).collect();
                    m.set_own_xy(n[0], n[1], (n[2], n[3]));
                }
                Some(o) if !o.starts_with('#') => panic!("bad map line {line}"),
                _ => {}
            }
        }
        m
    }
}

/// The tiles of saved block `bi` into `tiles` (a map `bw` blocks wide): [`Map::from_game`]'s per-block loop.
fn put_block_tiles(tiles: &mut [Tile], moved_xy: &mut std::collections::BTreeMap<u32, (u16, u16)>, bw: i32, bi: usize, b: &formats::save::city::Block) {
    let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
    for (k, t) in b.tiles.iter().enumerate() {
        // File order: row-major inside the block (Block_read 0x54EE90 / Map_tile_at 0x664D50).
        let (x, y) = (bx * 5 + k as i32 % 5, by * 5 + k as i32 / 5);
        let mut m = Tile::from_saved(t);
        // run 34 AG: the part's anchor +0x6C is the block's pointer 5 a + b (Block_read 0x54EE90), i.e. the
        // map position (x0 + a, y0 + b) of this block (from_saved took the block of the part's bytes: the
        // same except after a GX5 build). Tile_anchor 0x5C4610 answers that tile's own bytes (`x` / `y`).
        if m.anchor.is_some() && (0..5).contains(&t.a) && (0..5).contains(&t.b) {
            m.anchor = Some(((bx * 5 + t.a) as u16, (by * 5 + t.b) as u16));
        }
        let i = (y * bw * 5 + x) as u32;
        let own = (u16::from(t.base.b_4), u16::from(t.base.b_5));
        if own != (x as u16, y as u16) {
            moved_xy.insert(i, own);
        } else if !moved_xy.is_empty() {
            moved_xy.remove(&i);
        }
        tiles[i as usize] = m;
    }
}

/// Run 65 a: the cache of [`Map::from_game_cached`] (`World::map_cache`). Not world data: a clone starts empty, it
/// compares equal and prints as nothing.
#[derive(Default)]
pub struct MapCache(std::sync::Mutex<Option<CachedMap>>);

pub struct CachedMap {
    map: Map,
    src: u64,
    ver: Vec<u64>,
    /// Run 82 f: [`Map::from_game_shared`]'s last answer (the map with the door table it was given), dropped
    /// whenever the cached map changes.
    shared: Option<std::sync::Arc<Map>>,
}

impl Clone for MapCache {
    fn clone(&self) -> Self {
        MapCache::default()
    }
}

impl std::fmt::Debug for MapCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("..")
    }
}

/// `GX_MAPCACHE_VERIFY=1`: [`Map::from_game_cached`] checks every answer against [`Map::from_game`].
pub(crate) fn mapcache_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("GX_MAPCACHE_VERIFY").is_some_and(|v| v == "1"))
}

#[cfg(test)]
mod world_tile_sync_tests {
    use super::Map;
    use crate::{tick::TickState, world::World};

    #[test]
    fn west_edge_walk_reads_the_quarter_table_for_negative_river_columns() {
        let mut map = Map::from_spec("size 2 3");
        assert_eq!(map.side(-4, 6), -1); // signed division still gives column zero
        assert_eq!(map.side(-5, 6), 1);
        // Column -1 starts eight bytes before the river table. Give it a diagonal band.
        map.quarters[368] = 1;
        map.quarters[372] = 1;
        assert_eq!(map.side(-6, 6), 0);
        assert_eq!(map.side(-10, 6), 1);
        assert_eq!(map.side(-239, 6), 1); // first quarter record
        assert_eq!(map.side(-240, 6), -1); // outside the known table
        assert_eq!(map.side(i16::MIN, 6), -1);
    }

    /// Measured Week-8 route tile: (88,38) is kind 3 / building 203 in city1.01 and the W6 checkpoint. The original
    /// turns it into kind 1 by the W7 save; a TickState map built once from W6 must pick that class up on its next
    /// per-tick World sync, or #4414's destination search enters the building-door gate incorrectly.
    #[test]
    fn sync_bits38_refreshes_changed_tile_class_and_keeps_live_street_flags() {
        let Some(g) = formats::test_game_dir() else { return };
        let Ok(bytes) = std::fs::read(g.path("Saved Games/city1.01")) else { return };
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let save = formats::save::parse(&bytes).expect("installed city save");
        let mut w = World::from_save(save, tables).after_game_load();
        let mut st = TickState::new(&w);

        let start = st.map.tile(88, 38).unwrap();
        assert_eq!(start.kind, 3);
        assert_eq!(start.building_type, 203);
        assert_eq!(start.bits38, 0x800);
        assert_eq!((start.bits38 >> 3) & 0xFFFF_07FF & 0x4C0, 0, "candidate flags pass if its class is eligible");
        assert_eq!(start.bits38 & 7, 0, "candidate is not busy");
        st.map.doors.resize(204, [-1; 4]);
        st.map.doors[203] = [45, 45, 51, 51];
        let street = (85..90).flat_map(|y| (85..90).map(move |x| (x, y)))
            .find(|&(x, y)| st.map.tile(x, y).is_some_and(|t| t.kind == super::kind::STREET));
        let (sx, sy) = street.expect("measured block has a street tile");
        let street_flags = {
            let mut t = st.map.tile_mut(sx, sy).unwrap();
            t.flags2c |= 0x8040;
            t.flags2c
        };

        // Same city operation used by Block_week when a kind-3 business is cleared to an empty lot.
        let bi = 7 * w.game.city.blocks_w as usize + 17;
        crate::block_lots::tile_clear_building(&mut w, bi, 3, 3);
        assert_eq!(w.game.city.blocks[bi].tiles[18].kind, 1);
        assert_eq!(st.map.tile(88, 38).unwrap().kind, 3, "the copy is stale before the sync");

        st.map.sync_bits38(&w.game);
        let fresh = Map::from_world(&w);
        assert_eq!(st.map.tile(88, 38), fresh.tile(88, 38));
        assert_eq!(st.map.tile(88, 38).unwrap().kind, 1, "the next tick sees the World tile class");
        assert_eq!(st.map.kind_at(88, 38), Some(1), "the compact kind cache follows the tile");
        assert_eq!(st.map.doors[203], [45, 45, 51, 51], "asset door data is not part of the World map");
        assert_eq!(st.map.tile(sx, sy).unwrap().flags2c, street_flags, "live street slot flags survive the sync");
    }
}
