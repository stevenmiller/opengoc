// SPDX-License-Identifier: GPL-3.0-or-later
//! The "normal" new game: `Game_new_city` 0x654C50 (launch mode 2, Normal / Short game) builds the whole city from
//! nothing (docs/systems/new_city.md). This module ports its first steps at the **block level**:
//!
//! 1. [`Setup`]: the 10 launch dwords → game `+0x25A8`, the time constants and the economy level `+0xA04`.
//! 2. [`create_blocks`]: `Block_ctor` 0x545890 for every block, row by row (one draw each: `+0x69 = rand() & 3`).
//! 3. [`layout`]: the first part of `Economy_new` 0x5330C0 — river, elevated railway + station, tram avenues,
//!    border land values and the city centre — as block types (`+0x64`), the river table (game `+0x1398`) and the
//!    land-value plan (global 0x7C48B8).
//!
//! Every block type change goes through `Block_set_type` 0x545A40, which also builds the block's 25 tiles; each
//! street tile's kind setter 0x711AE0 runs `Look_generate` 0x726C40 (random draws). That tile layer is **not
//! ported**: it is the [`TileLayer`] hook, and only with a draw-exact implementation of it does [`layout`] keep the
//! original random sequence (`TODO`, next session). Without it ([`NoTiles`]) the block layout follows the same rules
//! on a different sequence.

use crate::rng::GameRng;

pub mod build;
pub mod finish;
pub mod hq;
pub mod save_city;
pub mod start;
pub mod steps;
pub mod emu_map;
pub mod start_vehicles;
pub mod template;
pub mod owners;
pub mod people;
pub mod world_map;
pub mod gangs;
pub mod police;
pub mod patrol_pos;
pub mod patrols;
pub mod week_tail;
pub mod populate;
pub mod train;
pub mod large;
pub mod streets;

/// "Unset" block type: `Block_ctor` sets `+0x64 = 0x3A`; building types are only applied over it.
pub const UNSET: u32 = 0x3A;

/// The setup block of the launch (0x902910 `+0x04`, 10 dwords), copied to game `+0x25A8` by `Game_new_city`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Setup(pub [u32; 10]);

impl Setup {
    /// Game `+0x25BC` (byte 0 of dword 5): economy level 0 / 1 / 2.
    pub fn economy(&self) -> u8 {
        self.0[5] as u8
    }
    /// Game `+0x25BD` (byte 1 of dword 5): the Opponents choice. Read by the HQ placement 0x6566A0 (1 or 3 →
    /// 0x60B040(20), 2 → 0x60B040(50), else no call): `Pos_random_enterable_near` moves the start of each HQ
    /// search ([`new_city::hq::hq_start_radius`](crate::new_city::hq::hq_start_radius); decompile 0x656A8D..).
    pub fn f_25bd(&self) -> u8 {
        (self.0[5] >> 8) as u8
    }
    /// Game `+0x25C4` clamped to 2..=50 by `Game_new_city` (written back); minus 1 is the argument of the four
    /// calls `Gang_new_city_members` 0x6CC190: the set-up's starting hoods per gang, boss included
    /// ([`new_city::people`](crate::new_city::people) `start_member_arg`).
    pub fn f_25c4(&self) -> i32 {
        (self.0[7] as i32).clamp(2, 50)
    }
    /// Game `+0x25C8` clamped to 1..=50 by 0x6566A0 (written back); minus 1 goes to `Spiral_walk` around each HQ.
    pub fn f_25c8(&self) -> i32 {
        (self.0[8] as i32).clamp(1, 50)
    }
}

/// The game fields `Game_new_city` sets before the map exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartValues {
    /// Game `+0x86E8` = 12000 and `+0x86E4` = 720000.
    pub g_86e8: u32,
    pub g_86e4: u32,
    /// Globals 0x7C4754 = `+0x86E8 / 24` and 0x7C4750 = `+0x86E4 / (0x7C4754 · 60)`.
    pub g_7c4754: u32,
    pub g_7c4750: u32,
    /// Game `+0xA04` from the economy level (0 → 80, 1 → 100, 2 → 120; other values leave it unchanged = `None`).
    pub economy_a04: Option<u8>,
}

/// The fixed start values of `Game_new_city` for a setup.
pub fn start_values(s: &Setup) -> StartValues {
    let g_86e8 = 12_000u32;
    let g_86e4 = 720_000u32;
    let g_7c4754 = g_86e8 / 24;
    StartValues {
        g_86e8,
        g_86e4,
        g_7c4754,
        g_7c4750: g_86e4 / (g_7c4754 * 60),
        economy_a04: match s.economy() {
            0 => Some(80),
            1 => Some(100),
            2 => Some(120),
            _ => None,
        },
    }
}

/// One block at the block level (the 0x80-byte object without its tiles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockPlan {
    /// `+0x64` block type (map.md).
    pub kind: u32,
    /// `+0x68` density / land value byte (`Block_ctor`: 1).
    pub f68: u8,
    /// `+0x69` = `rand() & 3` in `Block_ctor`.
    pub f69: u8,
    /// `+0x70`, `+0x71`: set by `Economy_new` right before each `Block_set_type` (0 from `Block_ctor`; the
    /// `Game_new_city` loop after `Economy_new` sets every tile's own position).
    pub x: u8,
    pub y: u8,
}

/// `Block_ctor` 0x545890 (verified in the emulator): `+0x69 = rand() & 3`, `+0x64 = 0x3A`, `+0x68 = 1`, the 25
/// tile pointers, `+0x6A`, `+0x6E`, `+0x6F`, `+0x70..+0x78` 0, `+0x79..+0x7C` = 2.
pub fn block_ctor(rng: &mut GameRng) -> BlockPlan {
    BlockPlan { kind: UNSET, f68: 1, f69: (rng.next() & 3) as u8, x: 0, y: 0 }
}

/// The block grid of a new city.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CityPlan {
    /// Blocks per row / rows (game `+0x2C8` / `+0x2CC`; 40 × 32).
    pub w: i32,
    pub h: i32,
    /// Row by row (`y · w + x`), like game `+0x000`.
    pub blocks: Vec<BlockPlan>,
    /// River table game `+0x1398` (one entry per block column): bit 0 diagonal, bits 1–7 the row, and the signed
    /// step byte (map.md "The river").
    pub river: Vec<RiverColumn>,
    /// Game `+0x2D8`: the river's block row (after the river phase: the row it ends in; no river: `h`).
    pub river_row: i32,
    /// Game `+0x14D8` / `+0x14D9`: the river's first / last **tile** row (block rows × 5, last + 4); the vehicle
    /// router's band (map.md). i32 since run 81 c (the original's bytes; a Fan large city's rows pass 255 tiles):
    /// the same numbers for every city up to 51 block rows; the save still writes bytes (`build::write`).
    pub river_top: i32,
    pub river_bottom: i32,
    /// Whether this city has a river / an elevated railway (`rand() % 20`: 0 → river only, 1 → railway only).
    pub has_river: bool,
    pub has_rail: bool,
    /// Game `+0x2DC`: block column of the elevated railway (`w` without one).
    pub rail_col: i32,
    /// The station block (type 0x26) and its tile position game `+0x24C2` / `+0x24C4` (`x·5+2`, `y·5+2`).
    pub station: Option<(i32, i32)>,
    /// Tram avenue block columns (game `+0x320 + 0x44·i`) and rows (`+0x430 + 0x44·i`): 4 + 4 on a city of the
    /// original size, [`large::AVENUES`] + [`large::AVENUES`] on a Fan large city (run 82 c).
    pub tram_cols: Vec<i32>,
    pub tram_rows: Vec<i32>,
    /// Land-value plan (global 0x7C48B8, `(x·32 + y)·2`; column stride [`CityPlan::plan_stride`]): value byte and
    /// "fixed" byte (0xFF free, 0xFE fixed).
    pub plan: Vec<(u8, u8)>,
    /// City centre block (game `+0x2414` / `+0x2416`), type 0x32.
    pub centre: (i32, i32),
    /// The six type-0x31 blocks around the centre (game Pos array `+0x2432 + 6·k`: x, y; `Pos_ctor` leaves
    /// (−1, −1) until [`landmarks`] fills them).
    pub landmarks: [(i32, i32); 6],
    /// Step 8a: the six civic buildings ([`CIVIC_TYPES`] order; game Pos slots `+0x23FC`, `+0x2402`, `+0x23F6`,
    /// `+0x23F0`, `+0x240E`, `+0x2408`).
    pub civic: [(i32, i32); 6],
    /// A civic building whose `Block_set_type` was refused (the try counter of [`civic`] ran out on a set block):
    /// its game Pos slot keeps the raw block position, which the distance tests divide by 5 like the tile
    /// positions `Block_set_type` 0x545A40 writes for a built one (cases 0x2A..0x36: `x·5 + 2`, `y·5 + 1`, anchor).
    pub civic_refused: [bool; 6],
    /// Steps 8b–8d: the type-0x10, type-4 and type-7 blocks by outer corner (game `+0x241A`, `+0x2456`, `+0x246E`
    /// + 6·i).
    pub blocks10: [(i32, i32); 4],
    pub blocks4: [(i32, i32); 4],
    pub blocks7: [(i32, i32); 4],
    /// Step 8e: the four two-block lots (game `+0x2486 + 6k`, by quadrant NW, NE, SW, SE).
    pub blocks2486: [(i32, i32); 4],
    /// Step 9: the type-0x39 blocks (game `+0x24A4 + 6i`), the type-0x38 block, the multi-block buildings
    /// ([`MULTI_BLOCKS`] order) and the land-value growth seeds (0x7C52C0).
    pub blocks39: [(i32, i32); 4],
    pub block38: (i32, i32),
    pub multi: [(i32, i32); 4],
    pub seeds: Vec<GrowthSeed>,
    /// Step 10: the docks block (game `+0x24BC` / `+0x24BE`; type 9 with a river) and the type-8 / type-6 blocks.
    pub docks: (i32, i32),
    pub block8: (i32, i32),
    pub block6: (i32, i32),
    /// Fan large city (run 82 c, [`large`]): the secondary business centres, each its centre block first, then its
    /// landmark blocks (type 0x31). Empty on a city of the original size.
    pub secondary: Vec<Vec<(i32, i32)>>,
}

/// One entry of the river table game `+0x1398` (8 bytes: u32 value, u32 whose low byte is the step).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RiverColumn {
    pub diagonal: bool,
    pub row: u8,
    pub step: i8,
}

impl RiverColumn {
    /// The saved u32 value (bit 0 diagonal, bits 1–7 row).
    pub fn value(&self) -> u32 {
        u32::from(self.diagonal) | u32::from(self.row & 0x7F) << 1
    }
}

/// `Block_set_type` 0x545A40 at the block level: the type the block ends with (`None` = refused, nothing changes).
/// River pieces 0x13–0x18 and the station 0x26 always apply; 0x22 over 0x23 gives the crossing 0x24 and over the
/// elevated railway 0x27 the railway crossing 0x29; 0x23 over river 0x14 gives the bridge 0x25 and over 0x22 the
/// crossing 0x24; 0x27 over 0x14 gives 0x28, over 0x22 0x29. Building types (0–0x12, 0x19–0x21, 0x2A–0x43 …)
/// only apply over [`UNSET`]; 0x0B–0x0E add `rand() & 3` (a draw, see [`TileLayer`]), 0x0F/0x11/0x12 pick one of
/// the three by a draw. The composite types 0x24 / 0x25 / 0x28 / 0x29 asked for directly apply only over 0x3A, as two
/// nested calls (0x22+0x23, 0x14+0x23, 0x14+0x27, 0x22+0x27; decompile 0x545A40 cases 0x24..0x29) that end in the
/// same type; `Economy_new` never asks for them directly (the tile layer's two-call draws are not needed).
pub fn set_type_result(cur: u32, new: u32) -> Option<u32> {
    match new {
        // 5 and the two-block buildings 0x44-0x46 apply over anything (they rebuild three tiles, Block_set_type
        // case 5/0x44/0x45/0x46)
        0x13..=0x18 | 0x26 | 5 | 0x44..=0x46 => Some(new),
        0x22 => Some(match cur {
            0x23 => 0x24,
            0x27 => 0x29,
            _ => 0x22,
        }),
        0x23 => Some(match cur {
            0x14 => 0x25,
            0x22 => 0x24,
            _ => 0x23,
        }),
        0x27 => Some(match cur {
            0x14 => 0x28,
            0x22 => 0x29,
            _ => 0x27,
        }),
        0x24 | 0x25 | 0x28 | 0x29 => (cur == UNSET).then_some(new),
        _ => (cur == UNSET).then_some(new),
    }
}

/// The tile layer of `Block_set_type` 0x545A40 (tiles, street kinds 0x711AE0 and their `Look_generate` draws) and
/// the vehicle objects the layout creates. Called after the block-level change.
pub trait TileLayer {
    /// The block `(x, y)` went from `from` to `to` through `Block_set_type(requested)`.
    /// `value` is the block's `+0x68` land value at the call (the small-lot builder 0x54C090 tests it).
    fn set_type(&mut self, _rng: &mut GameRng, _x: i32, _y: i32, _requested: u32, _from: u32, _to: u32, _value: u8) {}
    /// `Train09_ctor` 0x52B230 (8 draws: [`StreetTiles::train_draws`]), then `0x52B820(row)` (1 draw; skipped by
    /// the original when the station search used all `2·h` tries). `Train09_reenter(1)` 0x52B680 (`rand() % 3 + 2`
    /// carriages, `rand() & 0x1F` stop jitter) comes after the railway blocks, through [`TileLayer::call`].
    fn train(&mut self, _rng: &mut GameRng, _station_row: Option<i32>) {}
    /// A builder `func` (its address) that `Economy_new` calls directly, with its arguments (block or tile
    /// position, values): the decorations 0x548BB0, the multi-block buildings 0x553840, the land-value spread
    /// 0x5370B0 … Only their random draws matter at the block level (`TODO` port them).
    fn call(&mut self, _rng: &mut GameRng, _func: u32, _args: &[i32]) {}
    /// The tile builders of a lot block with edge mask `mask` (pick_lot 0x539F60: 0x54AE60 / 0x554D50 (mask &
    /// 0xF), 0x54A970 / 0x553C70 (mask >> 4); big lots 0x5394A0 use 0x554070 instead of 0x554D50). Untraced
    /// callees in the emulator: by default an untraced `call(0, ..)`.
    fn lot(&mut self, rng: &mut GameRng, x: i32, y: i32, mask: i32, _big: bool) {
        self.call(rng, 0, &[x, y, mask]);
    }
    /// Economy_new without a river (line 1869): economics record 0x7C (the docks) gets `+0x58..+0x67` = 0 (cc,
    /// cc max, supply). No draws.
    fn no_docks(&mut self) {}
    /// `Block_decorate_lot` 0x5487C0(chance) on a big-lot block of type `ty` (untraced: `call(0, ..)`).
    fn decorate(&mut self, rng: &mut GameRng, x: i32, y: i32, chance: i32, _ty: u32) {
        self.call(rng, 0, &[x, y, chance]);
    }
    /// The fences of a big lot (0x5394A0's end, lot at block (x, y), `w` × `h` blocks): per inner block border of
    /// the top row, the bottom row, the left column, the right column one `rand() & 3` (1 → 2) = the piece count.
    fn fences(&mut self, rng: &mut GameRng, _x: i32, _y: i32, w: i32, h: i32) {
        for _ in 0..2 * (w - 1) + 2 * (h - 1) {
            rng.next();
        }
    }
    /// The type the last `set_type` call really left (0x0B-0x0E add `rand() & 3`, 0x0F / 0x11 / 0x12 pick one by
    /// `rand() % 3` after the building's tile and resident draws): `None` = as [`set_type_result`] (`TODO` port).
    fn drawn_type(&mut self) -> Option<u32> {
        None
    }
    /// The `Actor` (0x54) object Economy_new puts on the type-0x38 block (step 9, linked into game `+0x27C`):
    /// `Actor_init` 0x5A2CD0 (18 draws); by default an untraced callee.
    fn actor38(&mut self, rng: &mut GameRng, x: i32, y: i32) {
        self.call(rng, 0, &[x, y]);
    }
    /// Economy_new step 8 after the two-block building (0x44 / 0x45 / 0x46) on the lot at block (x, y) and its two
    /// 0x548BB0 calls: the street tiles of the lot's inner part get `+0x28 = 0` (no walking, no driving):
    /// vertical (0x44 / 0x45) block (x, y) tiles x 1..=3, y 1..=4 and block (x, y + 1) x 1..=3, y 0..=3;
    /// horizontal (0x46) block (x, y) x 1..=4, y 1..=3 and block (x + 1, y) x 0..=3, y 1..=3 (Economy_new
    /// 0x535330..0x53547E). No draws.
    fn close_lot_streets(&mut self, _x: i32, _y: i32, _horizontal: bool) {}
    /// 0x5382B0, the tile finishing pass at the end of `Economy_new` ([`finish`]); by default a traced call.
    fn finish(&mut self, rng: &mut GameRng, _p: &CityPlan) {
        self.call(rng, 0x5382B0, &[]);
    }
}

/// No tile layer: block level only (the random sequence then differs from the original's).
pub struct NoTiles;
impl TileLayer for NoTiles {}

/// The draw-exact tile layer of `Block_set_type` 0x545A40, **river pieces 0x13–0x18 only** so far: per block the
/// 25 tile slots (`(x % 5) · 5 + y % 5`, occupied or not) and, for every street-kind call 0x711AE0(kind), its
/// `Look_generate(look, 0, kind, 2, 2, 0)` draws. Other types are not handled ([`StreetTiles::apply`] returns
/// false and draws nothing).
pub struct StreetTiles<'a> {
    pub looks: crate::new_business::LookTables<'a>,
    w: i32,
    slots: Vec<[bool; 25]>,
    /// Per block and slot: the business record of a kind-3 tile (a `TileKind3` 0x626520 or a linked part 0x6B74D0,
    /// whose virtuals `+0x20` / `+0x12C` answer as its anchor), as `Block_build_businesses` 0x54D850 reads it.
    records: Vec<[Option<u8>; 25]>,
    /// The economics records and their running supply counters (needed by the businesses 0xF / 0x11 / 0x12).
    econ: Option<Econ>,
    /// `House_setup` 0x58E9A0 calls so far (each adds 0x40 to the residential record `first[7]`; run 34 T).
    houses_made: std::cell::Cell<i32>,
    /// Type-0 small-lot blocks so far (0x54C090 adds 0x40 to record `first[4]` after the layout; run 34 T).
    small_lot_blocks: std::cell::Cell<i32>,
    /// [`StreetTiles::clear_docks_record`] ran (no river: record 0x7C's capacities and count are 0).
    docks_cleared: bool,
    /// Run the record-list builders (businesses 0x54D850, industry 0x54D3E0): on by default (run 9: every
    /// `Block_set_type` call of seeds 1 / 2 / 6 draw-exact, every `Business_setup` record equal to the emulator's).
    pub lists: bool,
    /// Per block: bit i set = slot i holds a street tile of kind 0x29 (read by the decorations 0x548BB0).
    k29: Vec<u32>,
    /// Per block and slot: the street kind `+0x29` of a street tile (`None`: no tile or another tile class), as
    /// 0x5382B0 reads it ([`finish`]); `cur` = the block the tile builders work on.
    kinds: std::cell::RefCell<Vec<[finish::Slot; 25]>>,
    cur: std::cell::Cell<usize>,
    /// The type the last [`StreetTiles::apply`] drew inside `Block_set_type` ([`TileLayer::drawn_type`]).
    last_type: Option<u32>,
    /// Per block and slot: a street tile's `+0x28` when it is not the class byte of its kind
    /// ([`world_map::street_class`], set by 0x711AE0): `Block_set_type`'s 0x711C50 (`|= 1`, pavement across the
    /// avenues) or Economy_new's step-8 lot streets (`= 0`). Cleared by every kind change.
    b28: std::cell::RefCell<Vec<[Option<u8>; 25]>>,
    /// Per block and slot: the building tile the builders made there (run 11: the houses branch only so far;
    /// `None`: a street tile, no tile or a builder not ported yet).
    build: std::cell::RefCell<Vec<[Option<BuildTile>; 25]>>,
    /// Per block and slot: a street tile's `+0x18`, the record of the last look made on it (0x711AE0(kind) passes
    /// the kind before the 0x21..0x24 remap; a later `Look_generate(0, k)` on the same tile overwrites it).
    look18: std::cell::RefCell<Vec<[Option<i16>; 25]>>,
    /// Per block and slot: the street furniture on the tile (`TileSub` list `+0x20`, creation order; run 32 I):
    /// the decorations 0x548BB0 and 0x548E50 ([`finish::block_extras_with`]). A new tile in the slot starts empty.
    furn: std::cell::RefCell<Vec<Vec<Vec<finish::Furn>>>>,
    /// Per block and slot: the whole look (`TilePath` `+0x0C..+0x1E`) of the last look a builder made for the tile
    /// (run 32 I): street tiles from 0x711AE0, building tiles from the look whose record [`StreetTiles::put`] gets
    /// (the latest one made with that record, [`StreetTiles::recent`]). `None`: not tracked (a stand-in is used).
    full: std::cell::RefCell<Vec<Vec<Option<crate::new_business::Look>>>>,
    /// The last looks the builders made (newest last, at most 64).
    recent: std::cell::RefCell<Vec<crate::new_business::Look>>,
    /// The pass-flag array of `Block_build_businesses` 0x54D850 (`local_160`, a stack array): its bytes stay from
    /// one call to the next (consecutive calls reuse the same frame), see [`StreetTiles::businesses`].
    biz_flags: std::cell::Cell<[u8; 256]>,
    /// The street slot whose 0x711AE0 look the next [`StreetTiles::kind`] makes (set by `set_kind_of`).
    pending: std::cell::Cell<Option<(usize, usize)>>,
    /// Run 33 C: every owner `Economy_new` makes (a new Actor 0x5A1580 + `Actor_init`: `Business_setup`,
    /// `House_setup`, the kind-7 set-ups, the type-0x38 block's actor), in creation order = id order (game
    /// `+0x16F4` from 0): (block, slot; `usize::MAX` = no tile).
    owners: std::cell::RefCell<Vec<(usize, usize)>>,
    /// Run 33 C: the train's id after `Train09_reenter(1)` (its carriages the next four).
    train_id: std::cell::Cell<Option<usize>>,
    /// Run 34 L: the train and carriages `Train09_ctor` / `0x52B820` / `Train09_reenter(1)` made ([`train`]).
    new_train: std::cell::RefCell<Option<train::NewTrain>>,
    /// Run 33 C: owners (index into `owners`) standing on another slot of their block than their building's.
    owner_at: std::cell::RefCell<Vec<(usize, usize)>>,
    /// Run 34 B: per block and slot the tile byte `+6` when a builder set it (`None`: the constructors' 0xFF):
    /// the elevated railway's middle column (`Block_set_type` 0x27 / 0x28 / 0x29 and the station 0x26).
    b6: std::cell::RefCell<Vec<[Option<u8>; 25]>>,
    /// Run 34 B: the owners' `Actor_init` 0x5A2CD0 for real (constants, body tables; [`StreetTiles::with_owner_init`]),
    /// else 18 skipped draws. The face picks take the name pool `owner_faces`, which the later people share.
    owner_ctx: Option<(crate::new_business::OwnerConsts, crate::new_business::BodyTables<'a>)>,
    owner_faces: std::cell::RefCell<Vec<crate::new_business::FaceSlot>>,
    /// Run 34 B: owner index (into `owners`) -> its `Actor_init` values.
    owner_inits: std::cell::RefCell<std::collections::HashMap<usize, crate::new_business::ActorInit>>,
    /// Run 34 T: owner index -> the draws of its building's set-up (`Business_setup` / `House_setup`).
    owner_setups: std::cell::RefCell<std::collections::HashMap<usize, OwnerSetup>>,
    /// Per block and slot: a kind-7 tile made by `TileKind7_setup` 0x55E8B0 ([`StreetTiles::put_kind7`]'s
    /// `owner_less`), whose `+0x48` the set-up writes to 999. The saved kind-7 body keeps `+0x44` / `+0x48` / `+0x4C`
    /// as `v_44[0..3]`, so `v_44[1]` is 999 on exactly those tiles (emulated seed 1: 13 of the 29 kind-7 tiles = all
    /// 8 type-0, the four type-1 slot-17 tiles and the type-2 slot-7 tile, i.e. exactly the 0x55E8B0 ones). The
    /// `+0x40` bit 4 the set-up sets does not survive the land-band write.
    k7_ctor: std::cell::RefCell<Vec<(usize, usize)>>,
}

/// The draws of a business's set-up after its owner (run 34 T): `Business_setup` 0x6268D0: start percent `+0x52` =
/// `rand() % 81 + 10`, the bank `+0x48` = record `+0x68` × start percent / 100, efficiency `+0x4C` = `rand() % 41 +
/// 80`; `House_setup` 0x58E9A0: start percent (0x628490), the bank = record `+0x68` × (`rand() % 51`) / 100
/// (0x6284B0, `bank_pct`), efficiency (0x627A00). Both set the protection `+0x4E` = record `+0x3A` (vt `+0x138`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerSetup {
    pub start_pct: u8,
    /// `House_setup`'s own bank draw (`None`: `Business_setup`, the bank follows the start percent).
    pub bank_pct: Option<u8>,
    pub efficiency: u8,
}

impl OwnerSetup {
    /// The bank `+0x48` for a record whose `+0x68` is `record_bank`.
    pub fn bank(&self, record_bank: i32) -> i32 {
        record_bank.wrapping_mul(i32::from(self.bank_pct.unwrap_or(self.start_pct))) / 100
    }
}

/// A building tile as a `Block_set_type` builder leaves it (the fields [`world_map::map_from_plan`] writes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildTile {
    /// `+7` tile kind (1 `TileBuilding` 0x77F710, 3 kind-3 part 0x781260, 9 house 0x77FF68, …).
    pub kind: u8,
    /// `+0x18`: the look record (`Look_generate`'s `category_start[cat] + index`).
    pub look: i16,
    /// `+0x28` (building tiles: the packed byte), `+0x38`, `+0x3C`, `+0x40`.
    pub b28: u8,
    pub x38: u32,
    pub x3c: u8,
    pub x40: u32,
    /// `+0x56`, `+0x58` (kinds 2 / 4): the main tile.
    pub main: (i16, i16),
    /// A linked part (0x781260): the slot of its anchor tile in the same block.
    pub anchor: Option<u8>,
    /// `+0x44`: kind 8 the municipal sub-type (the building number n), kind 7 the charity type.
    pub sub44: u8,
}

/// One economics record as the new-city tile layer reads it (`economics.txt`, game `+0x9E0`, 0x84 each).
#[derive(Clone, Debug, Default)]
pub struct EconRec {
    /// `+0x36` / `+0x37`: land value range.
    pub lv_min: u8,
    pub lv_max: u8,
    /// `+0x40`: tiles occupied (1, 3, 8, …).
    pub size: u8,
    /// `+0x58` city capacity, `+0x60` its maximum.
    pub cc: i32,
    pub cc_max: i32,
}

/// The economics object (game `+0x998`) as far as the generator uses it.
#[derive(Clone, Debug)]
struct Econ {
    recs: Vec<EconRec>,
    /// Record `+0x64`: supply (number present × 0x40); 0 after loading, raised by every new business.
    supply: Vec<i32>,
    /// `+0x24 + 4·slot` first record / `+0x04 + 4·slot` count per group slot (3 and 4 swapped against the file ids).
    first: [usize; 8],
    count: [i32; 8],
}

impl<'a> StreetTiles<'a> {
    pub fn new(looks: crate::new_business::LookTables<'a>, w: i32, h: i32) -> Self {
        let n = (w * h).max(0) as usize;
        StreetTiles {
            looks,
            w,
            slots: vec![[false; 25]; n],
            records: vec![[None; 25]; n],
            econ: None,
            houses_made: std::cell::Cell::new(0),
            small_lot_blocks: std::cell::Cell::new(0),
            biz_flags: std::cell::Cell::new([0; 256]),
            docks_cleared: false,
            lists: true,
            k29: vec![0; n],
            kinds: std::cell::RefCell::new(vec![[None; 25]; n]),
            cur: std::cell::Cell::new(0),
            last_type: None,
            b28: std::cell::RefCell::new(vec![[None; 25]; n]),
            build: std::cell::RefCell::new(vec![[None; 25]; n]),
            look18: std::cell::RefCell::new(vec![[None; 25]; n]),
            furn: std::cell::RefCell::new(vec![vec![vec![]; 25]; n]),
            full: std::cell::RefCell::new(vec![vec![None; 25]; n]),
            b6: std::cell::RefCell::new(vec![[None; 25]; n]),
            owner_ctx: None,
            owner_faces: std::cell::RefCell::new(Vec::new()),
            owner_inits: std::cell::RefCell::new(Default::default()),
            owner_setups: std::cell::RefCell::new(Default::default()),
            k7_ctor: std::cell::RefCell::new(Vec::new()),
            recent: std::cell::RefCell::new(Vec::new()),
            pending: std::cell::Cell::new(None),
            owners: Default::default(),
            train_id: Default::default(),
            new_train: Default::default(),
            owner_at: Default::default(),
        }
    }

    /// Adds the economics records (`Data\economics.txt`): without them the businesses are not ported.
    /// Run 34 B: run the owners' `Actor_init` with these constants, name pool and body tables (the pool comes back
    /// with [`StreetTiles::take_faces`]; the values with [`StreetTiles::owner_inits`]).
    pub fn with_owner_init(
        mut self,
        consts: crate::new_business::OwnerConsts,
        faces: Vec<crate::new_business::FaceSlot>,
        bodies: crate::new_business::BodyTables<'a>,
    ) -> Self {
        self.owner_ctx = Some((consts, bodies));
        self.owner_faces = std::cell::RefCell::new(faces);
        self
    }

    /// Run 34 B: the name pool after the owners' face picks.
    pub fn take_faces(&self) -> Vec<crate::new_business::FaceSlot> {
        std::mem::take(&mut *self.owner_faces.borrow_mut())
    }

    /// Run 34 B: the owners' `Actor_init` values by owner index (= id; empty without [`StreetTiles::with_owner_init`]).
    pub fn owner_inits(&self) -> std::collections::HashMap<usize, crate::new_business::ActorInit> {
        self.owner_inits.borrow().clone()
    }

    /// Run 34 T: owner index (into [`StreetTiles::owner_tiles`]) -> its building's set-up draws.
    pub fn owner_setups(&self) -> std::collections::HashMap<usize, OwnerSetup> {
        self.owner_setups.borrow().clone()
    }

    /// `Actor_init` 0x5A2CD0 of the owner the caller logs next (18 draws): for real with [`StreetTiles::with_owner_init`]
    /// (the gang-area tests 0x6096B0 are false: attitude + 20, EmuNewCity8 seed 2, the orphan owners keep it), else
    /// skipped.
    fn owner_actor_init(&self, rng: &mut GameRng) {
        let Some((c, bodies)) = &self.owner_ctx else {
            for _ in 0..18 {
                rng.next();
            }
            return;
        };
        let k = self.owners.borrow().len();
        let mut id = k as i32;
        let init = crate::new_business::actor_init(c, &mut self.owner_faces.borrow_mut(), bodies, [false; 4], &mut id, rng);
        self.owner_inits.borrow_mut().insert(k, init);
    }

    pub fn with_economics(mut self, e: &formats::tables::economics::Economics) -> Self {
        let mut first = [0usize; 8];
        let mut count = [0i32; 8];
        for g in &e.groups {
            first[g.slot()] = g.first;
            count[g.slot()] = g.count;
        }
        let recs: Vec<EconRec> = e
            .businesses
            .iter()
            .map(|b| EconRec {
                lv_min: b.land_value_min,
                lv_max: b.land_value_max,
                size: b.size,
                cc: b.city_capacity,
                cc_max: b.city_capacity_max,
            })
            .collect();
        let supply = vec![0; recs.len()];
        self.econ = Some(Econ { recs, supply, first, count });
        self
    }

    /// `Look_generate` 0x726C40 (copy-from null) that also keeps the look in [`StreetTiles::recent`].
    fn gen(&self, look: &mut crate::new_business::Look, cat: u32, idx: i32, floors: u8, mode: u8, rng: &mut GameRng) -> bool {
        let ok = crate::new_business::look_generate(&self.looks, look, cat, idx, floors, mode, rng);
        if ok {
            self.remember(look);
        }
        ok
    }

    fn remember(&self, look: &crate::new_business::Look) {
        let mut r = self.recent.borrow_mut();
        if r.len() >= 64 {
            r.remove(0);
        }
        r.push(look.clone());
    }

    /// A plain look `Look_generate(look, cat, idx, 2, 2, 0)` (e.g. 0x61F760 = category 0xD, index 0: the
    /// `TileBuilding` / plain tile look).
    fn look(&self, rng: &mut GameRng, cat: u32, idx: i32) -> crate::new_business::Look {
        let mut look = crate::new_business::Look::default();
        self.gen(&mut look, cat, idx, 2, 2, rng);
        look
    }

    /// `Look_generate(look, cat, idx, floors, mode, copy)` with a template look `copy` (0x726C40's copy-from
    /// branch, taken when `copy.n ≥ floors + 2`): mode draw (2), the two colours, the sequence pick; mode 0 copies
    /// the middle and top pieces; mode 1 with "extra" pieces in the sequence copies them when the template has
    /// the same count (`floors + 3`), else draws one extra piece and copies the top. Run 32 I: the pieces are the
    /// template's (middles and top; checked against the emulator's tile pieces by `run33_newcity`
    /// `emulator_seed_goldens`, which compares every tile look's pieces / offsets / record / colours).
    fn look_copy(
        &self,
        rng: &mut GameRng,
        cat: u32,
        idx: i32,
        floors: u8,
        mode: u8,
        copy: Option<&crate::new_business::Look>,
    ) -> crate::new_business::Look {
        let mut look = crate::new_business::Look::default();
        let Some(c) = copy.filter(|c| c.pieces.len() >= usize::from(floors) + 2) else {
            self.gen(&mut look, cat, idx, floors, mode, rng);
            return look;
        };
        let t = &self.looks;
        let mode = if mode == 2 { (rng.next() & 1) as u8 } else { mode };
        let r = t.category_start.get(cat as usize).map_or(0, |&v| v as i32).wrapping_add(idx);
        if r < 0 || r >= t.records.len() as i32 {
            return look;
        }
        look.record = r as i16;
        look.colour0 = t.colours0[1 + rng.below(t.colours0.len() as i32 - 1) as usize];
        look.colour1 = t.colours1[1 + rng.below(t.colours1.len() as i32 - 1) as usize];
        let rec = &t.records[r as usize];
        if rec.seqs.is_empty() {
            look.pieces = vec![rec.base];
            look.offsets = vec![0];
            self.remember(&look);
            return look;
        }
        let sq = &t.sequences[rec.seqs[rng.below(rec.seqs.len() as i32) as usize] as usize];
        let f = usize::from(floors);
        let mut n = f + 2;
        let top = *c.pieces.last().unwrap_or(&rec.base);
        let mut pieces: Vec<u16> = std::iter::once(rec.base).chain(c.pieces[1..=f].iter().copied()).collect();
        let mut offsets: Vec<u8> = (0..n).map(|i| (2 * i) as u8).collect();
        if mode != 0 && !sq.extra.is_empty() {
            n += 1;
            let extra = if c.pieces.len() != n { sq.extra[rng.below(sq.extra.len() as i32) as usize] } else { c.pieces[f + 1] };
            pieces.push(extra);
            offsets.push((2 * n - 3) as u8);
        }
        pieces.push(top);
        look.pieces = pieces;
        look.offsets = offsets;
        self.remember(&look);
        look
    }

    /// `Business_setup` 0x6268D0(rec, floors, mode) on a new kind-3 tile without controller: supply `+0x64` += 0x40,
    /// look (category 3, index rec), the owner `Actor_init` (18 draws), start percent and efficiency (2 draws).
    fn business(&mut self, rng: &mut GameRng, rec: u8, floors: u8, mode: u8) -> crate::new_business::Look {
        if let Some(e) = &mut self.econ {
            if let Some(v) = e.supply.get_mut(usize::from(rec)) {
                *v += 0x40;
            }
        }
        let mut look = crate::new_business::Look::default();
        self.gen(&mut look, 3, i32::from(rec), floors, mode, rng);
        let k = self.owners.borrow().len();
        self.owner_actor_init(rng);
        let start_pct = (rng.below(81) + 10) as u8;
        let efficiency = (rng.below(41) + 80) as u8;
        self.owner_setups.borrow_mut().insert(k, OwnerSetup { start_pct, bank_pct: None, efficiency });
        // the owner (its slot: the `put_business` that follows every call)
        self.owners.borrow_mut().push((self.cur.get(), usize::MAX));
        look
    }

    /// 0x711AE0(kind) on a tile: its look `(0, kind, 2, 2)`; kept for the slot `set_kind_of` named last.
    fn kind(&self, rng: &mut GameRng, kind: i32) {
        let mut look = crate::new_business::Look::default();
        self.gen(&mut look, 0, kind, 2, 2, rng);
        if let Some((b, i)) = self.pending.take() {
            self.full.borrow_mut()[b][i] = Some(look);
        }
    }

    /// A new street tile (TileKind0 0x710F10, no draws) in slot `i`, then 0x711AE0(kind).
    fn new_tile(&self, s: &mut [bool; 25], rng: &mut GameRng, i: usize, kind: i32) {
        s[i] = true;
        self.furn.borrow_mut()[self.cur.get()][i].clear();
        self.b6.borrow_mut()[self.cur.get()][i] = None;
        self.kind_at(rng, i, kind);
    }

    /// 0x711AE0(kind) on the street tile in slot `i` of the current block: its draws (the look of `kind`), and the
    /// slot's kind `+0x29` (the street ring kinds 0x21 / 0x22 / 0x23 / 0x24 are stored as 1 / 2 / 3 / 0).
    fn kind_at(&self, rng: &mut GameRng, i: usize, kind: i32) {
        self.set_kind_of(self.cur.get(), i, kind);
        self.kind(rng, kind);
    }

    /// The kind 0x711AE0(kind) stores in slot `i` of block `b`.
    fn set_kind_of(&self, b: usize, i: usize, kind: i32) {
        let k = match kind {
            0x21 => 1,
            0x22 => 2,
            0x23 => 3,
            0x24 => 0,
            k => k as u8,
        };
        self.kinds.borrow_mut()[b][i] = Some(k);
        self.b28.borrow_mut()[b][i] = None;
        self.build.borrow_mut()[b][i] = None;
        self.look18.borrow_mut()[b][i] = Some(self.street_look(kind));
        self.full.borrow_mut()[b][i] = None;
        self.pending.set(Some((b, i)));
    }

    /// The look record of `Look_generate(look, 0, kind, ..)`: `category_start[0] + kind`.
    fn street_look(&self, kind: i32) -> i16 {
        (self.looks.category_start.first().map_or(0, |&v| v as i32) + kind) as i16
    }

    /// Per block and slot: the street tiles' `+0x18` (look record).
    pub fn street_looks(&self) -> Vec<[Option<i16>; 25]> {
        self.look18.borrow().clone()
    }

    /// A building tile in slot `i` of the current block (no street kind there any more).
    fn put(&self, i: usize, t: BuildTile) {
        let b = self.cur.get();
        // a new tile in the slot: no `TileKind7_setup` mark any more
        self.k7_ctor.borrow_mut().retain(|&(bb, ss)| bb != b || ss != i);
        self.b6.borrow_mut()[b][i] = None;
        self.kinds.borrow_mut()[b][i] = None;
        self.b28.borrow_mut()[b][i] = None;
        self.build.borrow_mut()[b][i] = Some(t);
        let l = self.recent.borrow().iter().rev().find(|l| l.record == t.look).cloned();
        self.full.borrow_mut()[b][i] = l;
    }

    /// Run 34 B: `Tile_rail_crossing_pieces` 0x7112C0 on the street tile in slot `i` of the current block (the
    /// railway crossing an avenue, block 0x29): two TileSub pieces of class 3, sprite 0x18 (vt `+0x30`): at sub-tile
    /// (0, 0x5F) with `+0x0E` / `+0x10` = 0 / 1, then at (0x5F, 0x5F) with 1 / 0 (EmuNewCity8 seeds 2 / 3). No draws.
    fn rail_crossing_pieces(&self, i: usize) {
        let mut f = self.furn.borrow_mut();
        let v = &mut f[self.cur.get()][i];
        v.push(finish::Furn { kind: 3, cat: 0x18, dir: finish::Furn::fixed(0, 1), sx: 0, sy: 0x5F });
        v.push(finish::Furn { kind: 3, cat: 0x18, dir: finish::Furn::fixed(1, 0), sx: 0x5F, sy: 0x5F });
    }

    /// Run 34 B: the tile byte `+6` of slot `i` of the current block.
    fn set_b6(&self, i: usize, v: u8) {
        self.b6.borrow_mut()[self.cur.get()][i] = Some(v);
    }

    /// Run 34 B: `Look_generate` into the look (virtual `+0x1C` = `Tile_look`, `+0x0C`) of the existing tile in slot
    /// `i` of the current block: its `+0x18` becomes the new record.
    fn relook(&self, i: usize, look: crate::new_business::Look) {
        let b = self.cur.get();
        if let Some(t) = self.build.borrow_mut()[b][i].as_mut() {
            t.look = look.record;
        } else if let Some(l) = self.look18.borrow_mut()[b][i].as_mut() {
            *l = look.record;
        }
        self.full.borrow_mut()[b][i] = Some(look);
    }

    /// Run 34 B: per block and slot the tile byte `+6` the builders set (`None`: 0xFF).
    pub fn tile_b6(&self) -> Vec<[Option<u8>; 25]> {
        self.b6.borrow().clone()
    }

    /// Run 33 C: the position of the owners that do not stand on their building (creation index -> tile).
    pub fn owner_positions(&self) -> std::collections::HashMap<usize, (i32, i32)> {
        let w = self.w as usize;
        let o = self.owners.borrow();
        self.owner_at
            .borrow()
            .iter()
            .filter_map(|&(k, i)| o.get(k).map(|&(b, _)| (k, (((b % w) * 5 + i / 5) as i32, ((b / w) * 5 + i % 5) as i32))))
            .collect()
    }

    /// Run 33 C: the train's id (game `+0x16F4` at `Train09_reenter(1)`), its carriages the next four.
    pub fn train_id(&self) -> Option<usize> {
        self.train_id.get()
    }

    /// Run 34 L: the new city's train and carriages as `Economy_new` left them ([`train::NewTrain::records`]).
    pub fn new_train(&self) -> Option<train::NewTrain> {
        *self.new_train.borrow()
    }

    /// Run 33 C: the tile of every owner `Economy_new` made, in creation order (= id order from 0, with the train's
    /// ids in between; `None`: the train, the type-0x38 block's actor).
    pub fn owner_tiles(&self) -> Vec<Option<(i32, i32)>> {
        let w = self.w as usize;
        self.owners
            .borrow()
            .iter()
            .map(|&(b, i)| (i != usize::MAX).then(|| (((b % w) * 5 + i / 5) as i32, ((b / w) * 5 + i % 5) as i32)))
            .collect()
    }

    /// The kind-7 tiles made by `TileKind7_setup` 0x55E8B0, as map positions: their saved body has `v_44[1]` = 999
    /// (the set-up's `+0x48`). Emulated seed 1: 13 of the 29 kind-7 tiles, exactly these.
    pub fn kind7_constructed(&self) -> Vec<(i32, i32)> {
        let w = self.w as usize;
        self.k7_ctor.borrow().iter().map(|&(b, i)| (((b % w) * 5 + i / 5) as i32, ((b / w) * 5 + i % 5) as i32)).collect()
    }

    /// Per block and slot: the whole look of each tile as the builders made it (run 32 I; `None` = not tracked).
    pub fn tile_looks(&self) -> Vec<Vec<Option<crate::new_business::Look>>> {
        self.full.borrow().clone()
    }

    /// Per block and slot: the building tiles the ported builders made.
    pub fn building_tiles(&self) -> Vec<[Option<BuildTile>; 25]> {
        self.build.borrow().clone()
    }

    /// The business record of the kind-3 tile at map tile (x, y) (slot `(x % 5) · 5 + y % 5` of block
    /// `(x / 5, y / 5)`, as [`world_map::map_from_plan`]); `None` for other tiles or outside the map.
    pub fn record(&self, x: i32, y: i32) -> Option<u8> {
        let h = self.records.len() as i32 / self.w.max(1);
        if x < 0 || y < 0 || x >= self.w * 5 || y >= h * 5 {
            return None;
        }
        self.records[((y / 5) * self.w + x / 5) as usize][((x % 5) * 5 + y % 5) as usize]
    }

    /// A kind-3 business tile (plain 0x780AC0, or a linked part 0x781260 of the anchor slot): `+0x38` = 0x800
    /// (emulator seed 1, every business block).
    fn put_business(&self, i: usize, look: &crate::new_business::Look, anchor: Option<usize>) {
        self.put(i, BuildTile { kind: 3, look: look.record, x38: 0x800, anchor: anchor.map(|a| a as u8), ..BuildTile::default() });
        if anchor.is_none() {
            if let Some(o) = self.owners.borrow_mut().last_mut().filter(|o| o.1 == usize::MAX && o.0 == self.cur.get()) {
                o.1 = i;
            }
        }
    }

    /// The centre `TileBuilding` (kind 1, 0x77F710) of a business block and its look (0xD, 0): `+0x28` = 0x10,
    /// `+0x38` = 0x800, `+0x40` = 0x10 (emulator seed 1).
    /// A kind-8 municipal tile (0x781A10) of building `n`: `+0x28` = 0xF, `+0x38` = 0x800, `+0x44` = n (emulator
    /// seed 1, every municipal block).
    fn put_municipal(&self, i: usize, look: &crate::new_business::Look, n: u8) {
        self.put(i, BuildTile { kind: 8, look: look.record, b28: 0xF, x38: 0x800, sub44: n, ..BuildTile::default() });
    }

    /// A kind-7 tile (0x77FAC8) of charity type `c`: `+0x38` = 0x800, `+0x40` = 0x10 when made by 0x55E8B0
    /// (`owner_less`), 0 by 0x55EBE0 (emulator seed 1).
    fn put_kind7(&self, i: usize, look: &crate::new_business::Look, c: u8, owner_less: bool) {
        let x40 = if owner_less { 0x10 } else { 0 };
        self.put(i, BuildTile { kind: 7, look: look.record, x38: 0x800, x40, sub44: c, ..BuildTile::default() });
        if owner_less {
            // `TileKind7_setup` 0x55E8B0 writes `+0x48` = 999; 0x55EBE0 leaves the constructor's 0
            self.k7_ctor.borrow_mut().push((self.cur.get(), i));
        }
    }

    fn centre_building(&self, rng: &mut GameRng) {
        let look = self.look(rng, 0xD, 0);
        self.put(12, BuildTile { kind: 1, look: look.record, b28: 0x10, x38: 0x800, x40: 0x10, ..BuildTile::default() });
    }

    /// 0x711C50 on the street tile in slot `i` of the current block: `+0x28 |= 1` (no draws).
    fn pave(&self, i: usize) {
        let b = self.cur.get();
        if let Some(k) = self.kinds.borrow()[b][i] {
            self.b28.borrow_mut()[b][i] = Some(world_map::street_class(k) | 1);
        }
    }

    /// Per block and slot: the street tiles' `+0x28` where it differs from the class byte of the kind.
    pub fn street_b28(&self) -> Vec<[Option<u8>; 25]> {
        self.b28.borrow().clone()
    }

    /// Records slot `i` of the current block: `Some(kind)` a street tile, `None` another tile (or none).
    fn set_kind(&self, i: usize, k: Option<u8>) {
        self.kinds.borrow_mut()[self.cur.get()][i] = k;
        self.b28.borrow_mut()[self.cur.get()][i] = None;
        if k.is_some() {
            self.build.borrow_mut()[self.cur.get()][i] = None;
        }
    }

    /// The street kinds of every block (`None`: no street tile), as [`finish`] reads them.
    pub fn street_kinds(&self) -> Vec<[finish::Slot; 25]> {
        self.kinds.borrow().clone()
    }

    /// `Block_lay_street_ring` 0x54AB00(mask): the street tiles around a block (bit 1 north row 0x23, 8 east column
    /// 0x24, 4 south row 0x22, 2 west column 0x21, then the corners 0x10 / 0x20 / 0x40 / 0x80 if still empty);
    /// an edge that meets an existing corner re-kinds it (4, 7, 5, 6) instead of making a new tile.
    fn ring(&self, s: &mut [bool; 25], rng: &mut GameRng, mask: u8) {
        if mask & 1 != 0 {
            for i in 0..5 {
                self.new_tile(s, rng, i * 5, 0x23);
            }
        }
        if mask & 8 != 0 {
            let occ = s[20];
            if occ {
                self.kind_at(rng, 20, 4);
            }
            for u in usize::from(occ)..5 {
                self.new_tile(s, rng, 20 + u, 0x24);
            }
        }
        if mask & 4 != 0 {
            let mut i = 4i32;
            if s[24] {
                i = 3;
                self.kind_at(rng, 24, 7);
            }
            while i >= 0 {
                self.new_tile(s, rng, i as usize * 5 + 4, 0x22);
                i -= 1;
            }
        }
        if mask & 2 != 0 {
            let start = usize::from(s[0]);
            if s[0] {
                self.kind_at(rng, 0, 5);
            }
            let mut end = 4;
            if s[4] {
                self.kind_at(rng, 4, 6);
                end = 3;
            }
            for u in start..=end {
                self.new_tile(s, rng, u, 0x21);
            }
        }
        for (bit, slot, kind) in [(0x10u8, 0usize, 0x11), (0x80, 20, 0x10), (0x40, 24, 0x13), (0x20, 4, 0x12)] {
            if mask & bit != 0 && !s[slot] {
                self.new_tile(s, rng, slot, kind);
            }
        }
    }

    /// `Block_lay_pavement_ring` 0x54AE60(0xF): for i = 1..3 the edge tiles (i, 0) kind 3, (i, 4) kind 2, (0, i)
    /// kind 1, (4, i) kind 0, then the corners (0,0) 5, (4,0) 4, (0,4) 6, (4,4) 7 — each only where no tile is.
    fn pavement_ring(&self, s: &mut [bool; 25], rng: &mut GameRng) {
        for i in 1..4usize {
            for (slot, kind) in [(5 * i, 3), (5 * i + 4, 2), (i, 1), (20 + i, 0)] {
                if !s[slot] {
                    self.new_tile(s, rng, slot, kind);
                }
            }
        }
        for (slot, kind) in [(0usize, 5), (20, 4), (4, 6), (24, 7)] {
            if !s[slot] {
                self.new_tile(s, rng, slot, kind);
            }
        }
    }

    /// The type-0 lot layouts of 0x54C090 (`rand() & 7`), as their look calls per inner row y = 1..3 (tile order
    /// along the row below; the street kinds equal the emulator's map): `T(n)` = a kind-10 tile with look 0x5A8AD0(n)
    /// = `Look_generate(look, 10, n, 2, 2, 0)`, `K(k)` = a street tile 0x711AE0(k), `L` = a second look
    /// `Look_generate(look, 0, 0x29, 2, 2, 0)` of the street tile before it (its kind stays). Layout 6 first draws
    /// `n = rand() % 3`.
    fn small_lots(&self, rng: &mut GameRng, layout: i32) {
        self.small_lot_blocks.set(self.small_lot_blocks.get() + 1);
        #[derive(Clone, Copy)]
        enum C {
            T(i32),
            K(i32),
            L,
            R,
        }
        use C::*;
        let rows: [&[C]; 3] = match layout {
            0 => [&[T(2), K(0x38), K(0x3C)], &[T(1), K(0x3B), L, K(0x3B)], &[T(1), K(0x3B), L, K(0x3F)]],
            1 => [&[T(0), K(0x38), K(0x3C)], &[T(0), K(0x3B), L, K(0x3B), L], &[T(0), K(0x3A), K(0x3F)]],
            2 => [&[T(1), K(0x38), K(0x3C)], &[T(1), K(0x3B), L, K(0x3B), L], &[T(1), K(0x3A), K(0x3F)]],
            3 => [&[T(2), K(0x3B), L, K(0x3C)], &[T(2), K(0x3B), L, K(0x3B)], &[T(2), K(0x3A), K(0x3F)]],
            4 => [&[T(1), K(0x38), K(0x3D)], &[T(1), K(0x3B), L, K(0x3B), L], &[K(0x3F), K(0x3A), K(0x3E)]],
            5 => [&[K(0x3D), K(0x38), K(0x3C)], &[T(0), K(0x3B), L, K(0x3B)], &[T(0), K(0x3B), L, K(0x3F)]],
            6 => [&[R, K(0x3C), K(0x3D)], &[R, K(0x3B), L, K(0x3B), L], &[R, K(0x3F), K(0x3E)]],
            _ => [&[K(0x3C), K(0x38), K(0x3D)], &[T(2), K(0x3B), L, K(0x39)], &[T(2), K(0x3B), L, K(0x3E)]],
        };
        let r = if layout == 6 { rng.next() % 3 } else { 0 };
        for (yy, col) in rows.into_iter().enumerate() {
            // the tile order along the row (emulator map): x = 3, 2, 1 for layouts 0–3 / 5, 1, 2, 3 for 4 / 7,
            // 2, 1, 3 for 6
            let order: [usize; 3] = match layout {
                4 | 7 => [1, 2, 3],
                6 => [2, 1, 3],
                _ => [3, 2, 1],
            };
            let mut n = 0;
            let mut prev = 0usize;
            for &c in col {
                let i = order[n.min(2)] * 5 + yy + 1;
                let lprev = prev;
                if matches!(c, L) {
                    self.look18.borrow_mut()[self.cur.get()][prev] = Some(self.street_look(0x29));
                }
                prev = i;
                match c {
                    K(k) => self.set_kind_of(self.cur.get(), i, k),
                    T(_) | R => self.set_kind(i, None),
                    L => {}
                }
                if !matches!(c, L) {
                    n += 1;
                }
                let mut look = crate::new_business::Look::default();
                // A kind-10 lot tile (0x7801B0): +0x18 its look, +0x38 = 0x800 (emulator seed 1, 353 tiles).
                let lot = |look: &crate::new_business::Look| BuildTile { kind: 10, look: look.record, x38: 0x800, ..BuildTile::default() };
                match c {
                    T(n) => {
                        self.gen(&mut look, 10, n, 2, 2, rng);
                        self.put(i, lot(&look));
                    }
                    R => {
                        self.gen(&mut look, 10, r, 2, 2, rng);
                        self.put(i, lot(&look));
                    }
                    K(k) => self.kind(rng, k),
                    L => {
                        // the look (0, 0x29) goes to the previous tile of the row
                        self.pending.set(Some((self.cur.get(), lprev)));
                        self.kind(rng, 0x29)
                    }
                }
            }
        }
    }

    /// The houses branch of `Block_build_small_lots` 0x54C090 (land value < 0x43), draw for draw (emulator, seeds
    /// 1 / 2 / 6): pavement ring 0x54AE60(0xF); type `rand() % 3` (0 → 2, 1 → 1, 2 → 3: block level, see
    /// [`TileLayer::drawn_type`]); if the centre tile (block `+0x30`) is empty a `TileBuilding` there whose
    /// virtual `+4` makes a look (3 draws: vtable 0x77F710 slot +4 = 0x524660 → `Tile_plain_look` 0x61F760 = look (0xD, 0, 2, 2), then vt +0x24(1), `+0x28` |= 0x10, `+0x40` bits 2..5 = block `+0x68` >> 4); `rand() & 1` → the house tile (1, 2) or (3, 2) (`TileKind9` 0x58E880); `n = rand() & 3` and
    /// `House_setup` 0x58E9A0(n, 2, 2): look (9, n, 2, 2), a new owner `Actor_init` 0x5A2CD0 (18 draws), then 0x628490 / 0x6284B0 / 0x627A00 (one draw
    /// each); then every empty tile of the inner 3 × 3 (7: the centre is the TileBuilding) a `TileKind3` 0x6B74D0 (no draws), `m = rand() & 3`
    /// and look (9, m, 2, 2). (EmuNewCity's stack-scanned chain splits these looks 4 + 3: only its first entry is
    /// exact.)
    fn houses(&self, s: &mut [bool; 25], rng: &mut GameRng) -> u32 {
        let look9 = |rng: &mut GameRng, n: i32| -> i16 {
            let mut look = crate::new_business::Look::default();
            self.gen(&mut look, 9, n, 2, 2, rng);
            look.record
        };
        // Emulator (seed 1, 487 house blocks): TileBuilding kind 1 +0x28 = 0x10, +0x38 = 0x800, +0x40 = 0x10; the
        // house (kind 9) and its parts (kind 3, 0x781260, anchored on the house) +0x38 = 0x800, the rest 0.
        let part = |kind: u8, look: i16| BuildTile { kind, look, x38: 0x800, ..BuildTile::default() };
        self.pavement_ring(s, rng);
        let ty = match rng.next() % 3 {
            0 => 2,
            1 => 1,
            _ => 3,
        };
        if !s[12] {
            // TileBuilding (block +0x30 = the centre tile) and its look (0xD, 0, 2, 2): 3 draws (record 307 on the
            // EmuNewCity7 real1 map, run 32 I)
            let look = self.look(rng, 0xD, 0).record;
            s[12] = true;
            self.put(12, BuildTile { kind: 1, look, b28: 0x10, x38: 0x800, x40: 0x10, ..BuildTile::default() });
        }
        let side = rng.next() & 1;
        let house = if side == 0 { 7 } else { 17 };
        let n = rng.next() & 3;
        let hl = look9(rng, n);
        self.houses_made.set(self.houses_made.get() + 1);
        self.owner_actor_init(rng);
        self.owners.borrow_mut().push((self.cur.get(), house));
        // the house owner stands on tile (3, 3) of the block (run 33 C, EmuNewCity8 seed 2: every house owner)
        self.owner_at.borrow_mut().push((self.owners.borrow().len() - 1, 18));
        // 0x628490, 0x6284B0, 0x627A00
        let start_pct = (rng.below(81) + 10) as u8;
        let bank_pct = Some(rng.below(51) as u8);
        let efficiency = (rng.below(41) + 80) as u8;
        self.owner_setups.borrow_mut().insert(self.owners.borrow().len() - 1, OwnerSetup { start_pct, bank_pct, efficiency });
        s[house] = true;
        self.put(house, part(9, hl));
        for x in 1..4 {
            for y in 1..4 {
                let i = x * 5 + y;
                if !s[i] {
                    s[i] = true;
                    let m = rng.next() & 3;
                    let l = look9(rng, m);
                    self.put(i, BuildTile { anchor: Some(house as u8), ..part(3, l) });
                }
            }
        }
        ty
    }

    /// Slot of position `p & 7` on the ring of the eight inner tiles (0x54D850 / 0x552910): (1,1) (2,1) (3,1)
    /// (3,2) (3,3) (2,3) (1,3) (1,2) as (x, y), slot `x·5 + y`.
    fn ring_slot(p: u8) -> usize {
        let (x, y) = match p & 7 {
            0 => (1, 1),
            1 => (2, 1),
            2 => (3, 1),
            3 => (3, 2),
            4 => (3, 3),
            5 => (2, 3),
            6 => (1, 3),
            _ => (1, 2),
        };
        x * 5 + y
    }

    /// 0x552910(p, d, rec): a three-tile shop along the ring from position p in direction d. Records without a
    /// part table build nothing (no draws). `mode = rand() & 1`; records 0xF / 0x5F: anchor at the first position,
    /// the two parts with their own looks (0xB, part, 2, mode); others: anchor in the middle, parts (0xB, part,
    /// 2, mode) copying the anchor's look.
    fn shop3(&mut self, s: &mut [bool; 25], r: &mut [Option<u8>; 25], rng: &mut GameRng, p: u8, d: u8, rec: u8) {
        let (a, b) = match rec {
            4 => (0x11, 0),
            5 => (0x12, 0),
            0xF => (0x1A, 0x1B),
            0x13 => (0x13, 0),
            0x1A => (0x14, 0),
            0x30 => (4, 0),
            0x47 => (0x1E, 0),
            0x49 => (0x15, 0),
            0x4F => (6, 0),
            0x5F => (0x1C, 0x1D),
            0x60 => (7, 0),
            0x66 => (0, 0),
            0x67 => (5, 0),
            0x6E => (9, 0),
            _ => return,
        };
        let q = [0u8, 1, 2].map(|i| Self::ring_slot(p.wrapping_add(d.wrapping_mul(i))));
        for &i in &q {
            s[i] = true;
            r[i] = Some(rec);
        }
        let mode = (rng.next() & 1) as u8;
        if matches!(rec, 0xF | 0x5F) {
            let look = self.business(rng, rec, 2, mode);
            self.put_business(q[0], &look, None);
            let l = self.look_copy(rng, 0xB, b, 2, mode, None);
            self.put_business(q[1], &l, Some(q[0]));
            let l = self.look_copy(rng, 0xB, a, 2, mode, None);
            self.put_business(q[2], &l, Some(q[0]));
        } else {
            let look = self.business(rng, rec, 2, mode);
            self.put_business(q[1], &look, None);
            let l = self.look_copy(rng, 0xB, a, 2, mode, Some(&look));
            self.put_business(q[0], &l, Some(q[1]));
            let l = self.look_copy(rng, 0xB, a, 2, mode, Some(&look));
            self.put_business(q[2], &l, Some(q[1]));
        }
    }

    /// `Block_build_businesses` 0x54D850 (this = a block of type 0x3A whose centre is already a `TileBuilding`).
    /// Returns the block type it sets itself (0x37 for record 0x44), else `None` (then `Block_set_type` picks
    /// 0xF / 0x11 / 0x12 by `rand() % 3`).
    fn businesses(
        &mut self,
        s: &mut [bool; 25],
        r: &mut [Option<u8>; 25],
        rng: &mut GameRng,
        x: i32,
        y: i32,
        value: u8,
    ) -> Option<u32> {
        let mut p = (rng.next() & 6) as u8;
        let d: u8 = if rng.next() & 1 == 0 { 0xFF } else { 1 };
        self.pavement_ring(s, rng);
        let e = self.econ.as_ref().expect("economics");
        let (first, end) = (e.first[0], e.first[0] + e.count[0].max(0) as usize);
        let cap = |i: usize| {
            let (c, v) = (&e.recs[i], e.supply[i]);
            v + 0x40 <= c.cc || (c.cc == 0 && v + 0x40 <= c.cc_max)
        };
        let excluded = |i: usize| matches!(i, 0x66 | 0x1F | 0x43);
        // the candidate list and its pass flags; passes 1 and 2 write the flag one entry too far (quirk, kept):
        // the first entry of a pass keeps the stack byte left there, i.e. the array as the previous call left it
        // (run 51 d, emulator new city S3 with probes at 0x54D96E / 0x54DD71: four consecutive calls at x = 38
        // with pass 1; the stale entries of the 2nd and 3rd picked with flag 1, the 4th's with 0, as this model
        // gives; all 2000 picks of S3, record and flag, equal the port's; before, 0 was taken). Every removal shifts
        // only the list's own entries (0x54DC66 / 0x54DD84 loops).
        let mut list: Vec<u8> = Vec::new();
        let mut flags = self.biz_flags.get();
        for i in first..end {
            let c = &e.recs[i];
            if cap(i) && c.lv_min <= value && value <= c.lv_max && !excluded(i) {
                flags[list.len()] = 0;
                list.push(i as u8);
            }
        }
        if list.len() < 8 {
            for i in first..end {
                if cap(i) && value <= e.recs[i].lv_max && !excluded(i) {
                    list.push(i as u8);
                    flags[list.len()] = 1;
                }
            }
            if list.len() < 8 {
                for i in first..end {
                    if cap(i) && e.recs[i].lv_min <= value && !excluded(i) {
                        list.push(i as u8);
                        flags[list.len()] = 2;
                    }
                }
                if list.is_empty() {
                    self.biz_flags.set(flags);
                    self.inner_buildings(s, rng);
                    return None;
                }
            }
        }
        // businesses already in the 3 × 3 blocks around (own block included) are struck from the list while it
        // holds more than 8
        let h = self.slots.len() as i32 / self.w;
        for ny in y - 1..=y + 1 {
            for nx in x - 1..=x + 1 {
                if ny < 0 || ny >= h || nx < 0 || nx >= self.w {
                    continue;
                }
                let nr = &self.records[(ny * self.w + nx) as usize];
                for j in 1..4 {
                    for k in 1..4 {
                        if list.len() <= 8 {
                            continue;
                        }
                        if let Some(rec) = nr[k * 5 + j] {
                            if let Some(at) = list.iter().position(|&v| v == rec) {
                                flags.copy_within(at + 1..list.len(), at);
                                list.remove(at);
                            }
                        }
                    }
                }
            }
        }
        if list.is_empty() {
            self.biz_flags.set(flags);
            self.inner_buildings(s, rng);
            return None;
        }
        // up to eight picks
        let mut picks: Vec<(u8, u8)> = Vec::new();
        while picks.len() < 8 && !list.is_empty() {
            let i = (rng.next() % list.len() as i32) as usize;
            picks.push((list[i], flags[i]));
            flags.copy_within(i + 1..list.len(), i);
            list.remove(i);
        }
        self.biz_flags.set(flags);
        let e = self.econ.as_ref().expect("economics");
        let size = |rec: u8| e.recs[usize::from(rec)].size;
        let np = picks.len();
        for i in 0..np.saturating_sub(1) {
            for j in i + 1..np {
                if size(picks[i].0) < size(picks[j].0) && picks[j].1 < picks[i].1 {
                    picks.swap(i, j);
                }
            }
        }
        let sizes: Vec<u8> = picks.iter().map(|&(rec, _)| size(rec)).collect();
        let mut used = 0u8;
        let mut k = 0usize;
        let mut set = None;
        loop {
            let rec = picks[k].0;
            match sizes[k] {
                1 => {
                    let i = Self::ring_slot(p);
                    s[i] = true;
                    r[i] = Some(rec);
                    let look = self.business(rng, rec, 2, 2);
                    self.put_business(i, &look, None);
                    p = p.wrapping_add(d);
                    used += 1;
                    k += 1;
                }
                3 if p & 1 == 0 => {
                    if used < 6 {
                        self.shop3(s, r, rng, p, d, rec);
                        used += 3;
                        p = p.wrapping_add(d.wrapping_mul(3));
                    }
                    k += 1;
                }
                3 => {
                    // not a corner: skip one position (left for the fill below) and retry
                    if used > 4 {
                        k += 1;
                    } else {
                        p = p.wrapping_add(d);
                        used += 1;
                    }
                }
                8 if used == 0 => {
                    if rec == 0x44 {
                        self.building44(s, r, rng);
                        set = Some(0x37);
                    } else {
                        // records 0x1F / 0x43 (0x5534A0 / 0x5532D0) are never candidates
                        let mut q = [0usize; 8];
                        q[0] = Self::ring_slot(p);
                        for qi in q.iter_mut().skip(1) {
                            p = p.wrapping_add(d);
                            *qi = Self::ring_slot(p);
                        }
                        // quirk (kept): the anchor goes on the second position
                        s[q[1]] = true;
                        r[q[1]] = Some(rec);
                        let mode = (rng.next() & 1) as u8;
                        let look = self.business(rng, rec, 2, mode);
                        self.put_business(q[1], &look, None);
                        for (n, &i) in q.iter().enumerate() {
                            if n != 1 {
                                s[i] = true;
                                r[i] = Some(rec);
                                let l = self.look_copy(rng, 3, i32::from(rec), 2, mode, Some(&look));
                                self.put_business(i, &l, Some(q[1]));
                            }
                        }
                    }
                    used += 8;
                    k += 2;
                }
                _ => k += 1,
            }
            if used >= 8 || k >= np {
                break;
            }
        }
        // the empty inner tiles: the first on an edge middle a plain tile with two looks (0xD), the first other
        // a kind-7 tile (0x55E8B0(0): look (7, 0, 2, 2) + owner, record first[5] supply += 0x40), the rest plain
        // kind-13 tiles (one look (0xD, 0))
        let (mut made0, mut made7) = (false, false);
        for yy in 1..4 {
            for xx in 1..4 {
                let i = xx * 5 + yy;
                if s[i] {
                    continue;
                }
                s[i] = true;
                if (xx != 2 && yy != 2) || made0 {
                    if made7 {
                        // kind 13 (0x780890 too): +0x18 = +0x40 = the look's record (307), +0x38 = 0 (run 34 B,
                        // EmuNewCity8 seed 2: tile (88, 123))
                        let look = self.look(rng, 0xD, 0);
                        self.put(i, BuildTile { kind: 13, look: look.record, x40: look.record as u32, ..BuildTile::default() });
                    } else {
                        made7 = true;
                        let look = self.look(rng, 7, 0);
                        // kind 7 (0x77FAC8): +0x38 = 0x800, +0x40 = 0x10 (emulator seed 1)
                        self.put_kind7(i, &look, 0, true);
                        self.owner_actor_init(rng);
                        self.owners.borrow_mut().push((self.cur.get(), i));
                        if let Some(e) = &mut self.econ {
                            let f = e.first[5];
                            if let Some(v) = e.supply.get_mut(f) {
                                *v += 0x40;
                            }
                        }
                    }
                } else {
                    made0 = true;
                    // kind 12 (`Tile_ctor` 0x61ED70, vtable 0x780890): emulator seed 1 (65 tiles): +0x18 = 306, +0x40 =
                    // 307, +0x38 = 0. Disassembly 0x54E2EB..0x54E315: virtual +4 (0x61F760, look (0xD, 0)), +0x24(0xC),
                    // then `Look_generate(+0x1C look, 0xC, 0, 2, 2, 0)`: category 0xC index 0 = record 306
                    self.look(rng, 0xD, 0);
                    self.look(rng, 0xC, 0);
                    self.put(i, BuildTile { kind: 12, look: 306, x40: 307, ..BuildTile::default() });
                }
            }
        }
        set
    }

    /// No candidate record: eight `TileBuilding`s (look 0xD each) on the inner tiles around the centre.
    fn inner_buildings(&mut self, s: &mut [bool; 25], rng: &mut GameRng) {
        for yy in 1..4 {
            for xx in 1..4 {
                if xx != 2 || yy != 2 {
                    s[xx * 5 + yy] = true;
                    self.look(rng, 0xD, 0);
                }
            }
        }
    }

    /// 0x553670: the eight-tile building of record 0x44 (block type 0x37). Pavement ring (no new tiles), anchor
    /// by `rand() & 3` on an edge middle ((2,1) (1,2) (2,3) (3,2)), `mode = rand() & 1`, `Business_setup(0x44, 2,
    /// mode)`, then every empty inner tile a part copying the anchor's look: (3, 0x44) on the middle row /
    /// column, (0xB, 5) on the corners.
    fn building44(&mut self, s: &mut [bool; 25], r: &mut [Option<u8>; 25], rng: &mut GameRng) {
        self.pavement_ring(s, rng);
        let anchor = match rng.next() & 3 {
            0 => 2 * 5 + 1,
            1 => 5 + 2,
            2 => 2 * 5 + 3,
            _ => 3 * 5 + 2,
        };
        s[anchor] = true;
        r[anchor] = Some(0x44);
        let mode = (rng.next() & 1) as u8;
        let look = self.business(rng, 0x44, 2, mode);
        self.put_business(anchor, &look, None);
        for xx in 1..4 {
            for yy in 1..4 {
                let i = xx * 5 + yy;
                if s[i] {
                    continue;
                }
                s[i] = true;
                r[i] = Some(0x44);
                let (cat, idx) = if xx == 2 || yy == 2 { (3, 0x44) } else { (0xB, 5) };
                let l = self.look_copy(rng, cat, idx, 2, mode, Some(&look));
                self.put_business(i, &l, Some(anchor));
            }
        }
    }

    /// 0x552170(rec) on a block of type 0x3A: a nine-tile industrial building. Pavement ring 0x54AE60(0xF), two
    /// dropped draws, start `b = rand() & 4`, `mode = rand() & 1`, shape `v = rand() % 6` (redrawn while 1);
    /// floors 3 for v = 2 / 4 / 5 else 2; `b += 2` for v = 1..3 or record 0x8B. Anchor (kind 3,
    /// `Business_setup(rec, floors, mode)`) at ring position b, then seven linked parts at b+1 … b+7 with looks by
    /// (v, part) ([`Self::industrial_part`]), then a linked part in the centre: look (0xB, 0x19, floors, mode,
    /// anchor) for 0x8B or v = 3, else (0xD, 0, 2, 2). Record 0x8E goes to 0x551600 instead (not ported: false).
    fn industrial(&mut self, s: &mut [bool; 25], r: &mut [Option<u8>; 25], rng: &mut GameRng, rec: u8) -> bool {
        if rec == 0x8E {
            self.radio(s, r, rng);
            return true;
        }
        self.pavement_ring(s, rng);
        rng.next();
        rng.next();
        let mut b = (rng.next() & 4) as u8;
        let mode = (rng.next() & 1) as u8;
        let v = loop {
            let v = rng.next() % 6;
            if v != 1 {
                break v;
            }
        };
        let floors: u8 = if matches!(v, 2 | 4 | 5) { 3 } else { 2 };
        if matches!(v, 1..=3) || rec == 0x8B {
            b = b.wrapping_add(2);
        }
        let anchor = Self::ring_slot(b);
        s[anchor] = true;
        r[anchor] = Some(rec);
        let look = self.business(rng, rec, floors, mode);
        self.put_business(anchor, &look, None);
        for j in 1..8 {
            b = b.wrapping_add(1);
            let i = Self::ring_slot(b);
            s[i] = true;
            r[i] = Some(rec);
            if let Some((cat, idx, fl, m, copy)) = Self::industrial_part(rec, v, j, floors, mode) {
                let l = self.look_copy(rng, cat, idx, fl, m, copy.then_some(&look));
                self.put_business(i, &l, Some(anchor));
            } else {
                // not reachable: `industrial_part` is None only for records outside 0x75..=0x95, and the callers
                // pass industrial records (economics group 1 = records 0x75..0x95) or 0x8B / 0x7C
                self.put_business(i, &crate::new_business::Look::default(), Some(anchor));
            }
        }
        s[12] = true;
        r[12] = Some(rec);
        let l = if rec == 0x8B || v == 3 {
            self.look_copy(rng, 0xB, 0x19, floors, mode, Some(&look))
        } else {
            self.look(rng, 0xD, 0)
        };
        self.put_business(12, &l, Some(anchor));
        true
    }

    /// 0x551600 (type 4 over 0x3A, and 0x552170(0x8E)): the radio station, record 0x8E. Pavement ring,
    /// `p = rand() & 6`, direction `rand() & 1` (0 → −1), `mode = rand() & 1`; anchor `Business_setup(0x8E, 2,
    /// mode)` at ring position p, seven linked parts at p + d … p + 7d: parts 1, 2, 4–6 look (0xB, 0x19, 2, mode,
    /// anchor), 3 (0xB, 0x16, 3, mode, anchor), 7 (0xB, 0x18, 2, 2); a linked centre part with look (0xD, 0, 2, 2).
    fn radio(&mut self, s: &mut [bool; 25], r: &mut [Option<u8>; 25], rng: &mut GameRng) {
        self.pavement_ring(s, rng);
        let mut p = (rng.next() & 6) as u8;
        let d: u8 = if rng.next() & 1 == 0 { 0xFF } else { 1 };
        let mode = (rng.next() & 1) as u8;
        let anchor = Self::ring_slot(p);
        s[anchor] = true;
        r[anchor] = Some(0x8E);
        let look = self.business(rng, 0x8E, 2, mode);
        self.put_business(anchor, &look, None);
        for j in 1..8 {
            p = p.wrapping_add(d);
            let i = Self::ring_slot(p);
            s[i] = true;
            r[i] = Some(0x8E);
            let l = match j {
                3 => self.look_copy(rng, 0xB, 0x16, 3, mode, Some(&look)),
                7 => self.look_copy(rng, 0xB, 0x18, 2, 2, None),
                _ => self.look_copy(rng, 0xB, 0x19, 2, mode, Some(&look)),
            };
            self.put_business(i, &l, Some(anchor));
        }
        s[12] = true;
        r[12] = Some(0x8E);
        let l = self.look(rng, 0xD, 0);
        self.put_business(12, &l, Some(anchor));
    }

    /// The look of part j (1..7) of [`Self::industrial`]: (category, index, floors, mode, copies the anchor).
    fn industrial_part(rec: u8, v: i32, j: i32, floors: u8, mode: u8) -> Option<(u32, i32, u8, u8, bool)> {
        let p19 = |f: u8| (0xB, 0x19, f, mode, true);
        let p17 = |f: u8| (0xB, 0x17, f, mode, false);
        let p18 = (0xB, 0x18, 2, 2, false);
        let k6 = (6, 0, 2, 2, false);
        let own = |f: u8| (3, i32::from(rec), f, mode, true);
        if rec == 0x8B {
            return Some(if matches!(j, 4..=6) { k6 } else { p19(floors) });
        }
        if !matches!(rec, 0x75..=0x95) || rec == 0x8E {
            return None;
        }
        Some(match (v, j) {
            (0, 1 | 5) => p18,
            (0, 2) => own(2),
            (0, 3 | 7) => p19(2),
            (0, _) => p17(2),
            (1, 1) => p19(2),
            (1, 2) => p17(2),
            (1, 3 | 7) => p18,
            (1, _) => k6,
            (2, 1 | 3) => p19(3),
            (2, 2 | 4) => p17(3),
            (2, 5 | 7) => p18,
            (2, _) => k6,
            (3, 1 | 7) => p19(2),
            (3, 2 | 3) => p17(2),
            (3, _) => k6,
            (4, 1 | 5) => p19(3),
            (4, 2 | 4) => p17(3),
            (4, 3 | 7) => p18,
            (4, _) => own(3),
            (_, 1..=5) => p19(3),
            (_, 6) => own(3),
            (_, _) => p18,
        })
    }

    /// `Block_build_industry` 0x54D3E0 (types 0x0B–0x0E over 0x3A): two dropped draws, pavement ring, the
    /// industrial records (group slot 1) with room (`supply + 0x40 ≤ cc`) and the block's land value in range,
    /// else those with `cc = 0` and room below `cc_max`; none: nine kind-6 tiles ([`Self::kind6_tiles`], look (6, 0)
    /// each, emulator seed 1), block type 10, record first[3] supply −0x200. Otherwise the records present on kind-3 tiles of
    /// the 3 × 3 blocks around are struck, then `rand() % n` picks one for [`Self::industrial`]. Returns the type it
    /// sets (10) or None, or Err(()) when an unported branch was taken.
    fn industry(
        &mut self,
        s: &mut [bool; 25],
        r: &mut [Option<u8>; 25],
        rng: &mut GameRng,
        x: i32,
        y: i32,
        value: u8,
    ) -> Result<Option<u32>, ()> {
        rng.next();
        rng.next();
        self.pavement_ring(s, rng);
        let e = self.econ.as_ref().expect("economics");
        let (first, end) = (e.first[1], e.first[1] + e.count[1].max(0) as usize);
        let in_lv = |i: usize| e.recs[i].lv_min <= value && value <= e.recs[i].lv_max;
        let mut list: Vec<u8> =
            (first..end).filter(|&i| e.supply[i] + 0x40 <= e.recs[i].cc && in_lv(i)).map(|i| i as u8).collect();
        if list.is_empty() {
            list = (first..end)
                .filter(|&i| e.recs[i].cc == 0 && e.supply[i] + 0x40 <= e.recs[i].cc_max && in_lv(i))
                .map(|i| i as u8)
                .collect();
            if list.is_empty() {
                self.kind6_tiles(s, rng);
                return Ok(Some(10));
            }
        }
        let h = self.slots.len() as i32 / self.w;
        for ny in y - 1..=y + 1 {
            for nx in x - 1..=x + 1 {
                if ny < 0 || ny >= h || nx < 0 || nx >= self.w {
                    continue;
                }
                let nr = &self.records[(ny * self.w + nx) as usize];
                for j in 1..4 {
                    for k in 1..4 {
                        if let Some(rec) = nr[k * 5 + j] {
                            if let Some(at) = list.iter().position(|&v| v == rec) {
                                list.remove(at);
                            }
                        }
                    }
                }
            }
        }
        if list.is_empty() {
            // all struck: the same nine kind-6 tiles, but the block stays 0x3A (Block_set_type then adds
            // `rand() & 3` to the requested type)
            self.kind6_tiles(s, rng);
            return Ok(None);
        }
        let i = (rng.next() % list.len() as i32) as usize;
        if self.industrial(s, r, rng, list[i]) {
            Ok(None)
        } else {
            Err(())
        }
    }

    /// The fences of a lot block: 0x554D50(mask & 0xF) (pick_lot; overwrites, no emptiness test) or 0x554070
    /// (big lots: the same with the middle step of each loop and some corners left out), as (slot, kind).
    fn lot_fences(mask: i32, big: bool) -> &'static [(u8, u8)] {
        const S: [&[(u8, u8)]; 16] = [
            &[],
            &[(1, 0x38), (6, 0x38), (11, 0x38), (16, 0x38), (21, 0x38)],
            &[(5, 0x3B), (6, 0x3B), (7, 0x3B), (8, 0x3B), (9, 0x3B)],
            &[(11, 0x38), (7, 0x3B), (16, 0x38), (8, 0x3B), (21, 0x38), (9, 0x3B), (6, 0x3C)],
            &[(3, 0x3A), (8, 0x3A), (13, 0x3A), (18, 0x3A), (23, 0x3A)],
            &[(1, 0x38), (3, 0x3A), (6, 0x38), (8, 0x3A), (11, 0x38), (13, 0x3A), (16, 0x38), (18, 0x3A), (21, 0x38), (23, 0x3A)],
            &[(13, 0x3A), (7, 0x3B), (18, 0x3A), (6, 0x3B), (23, 0x3A), (5, 0x3B), (8, 0x3F)],
            &[(11, 0x38), (13, 0x3A), (16, 0x38), (18, 0x3A), (21, 0x38), (23, 0x3A), (6, 0x3C), (7, 0x3B), (8, 0x3F)],
            &[(15, 0x39), (16, 0x39), (17, 0x39), (18, 0x39), (19, 0x39)],
            &[(1, 0x38), (19, 0x39), (6, 0x38), (18, 0x39), (11, 0x38), (17, 0x39), (16, 0x3D)],
            &[(5, 0x3B), (15, 0x39), (6, 0x3B), (16, 0x39), (7, 0x3B), (17, 0x39), (8, 0x3B), (18, 0x39), (9, 0x3B), (19, 0x39)],
            &[(7, 0x3B), (17, 0x39), (8, 0x3B), (18, 0x39), (9, 0x3B), (19, 0x39), (6, 0x3C), (11, 0x38), (16, 0x3D)],
            &[(15, 0x39), (3, 0x3A), (16, 0x39), (8, 0x3A), (17, 0x39), (13, 0x3A), (18, 0x3E)],
            &[(1, 0x38), (3, 0x3A), (6, 0x38), (8, 0x3A), (11, 0x38), (13, 0x3A), (16, 0x3D), (17, 0x39), (18, 0x3E)],
            &[(5, 0x3B), (15, 0x39), (6, 0x3B), (16, 0x39), (7, 0x3B), (17, 0x39), (8, 0x3F), (13, 0x3A), (18, 0x3E)],
            &[(6, 0x3C), (11, 0x38), (16, 0x3D), (17, 0x39), (18, 0x3E), (13, 0x3A), (8, 0x3F), (7, 0x3B)],
        ];
        const B: [&[(u8, u8)]; 16] = [
            &[],
            &[(1, 0x38), (6, 0x38), (16, 0x38), (21, 0x38)],
            &[(5, 0x3B), (6, 0x3B), (8, 0x3B), (9, 0x3B)],
            &[(16, 0x38), (8, 0x3B), (21, 0x38), (9, 0x3B), (6, 0x3C)],
            &[(3, 0x3A), (8, 0x3A), (18, 0x3A), (23, 0x3A)],
            &[(1, 0x38), (3, 0x3A), (6, 0x38), (8, 0x3A), (16, 0x38), (18, 0x3A), (21, 0x38), (23, 0x3A)],
            &[(18, 0x3A), (6, 0x3B), (23, 0x3A), (5, 0x3B), (8, 0x3F)],
            &[(16, 0x38), (18, 0x3A), (21, 0x38), (23, 0x3A), (6, 0x3C), (8, 0x3F)],
            &[(15, 0x39), (16, 0x39), (18, 0x39), (19, 0x39)],
            &[(1, 0x38), (19, 0x39), (6, 0x38), (18, 0x39), (16, 0x3D)],
            &[(5, 0x3B), (15, 0x39), (6, 0x3B), (16, 0x39), (8, 0x3B), (18, 0x39), (9, 0x3B), (19, 0x39)],
            &[(8, 0x3B), (18, 0x39), (9, 0x3B), (19, 0x39), (6, 0x3C), (16, 0x3D)],
            &[(15, 0x39), (3, 0x3A), (16, 0x39), (8, 0x3A), (18, 0x3E)],
            &[(1, 0x38), (3, 0x3A), (6, 0x38), (8, 0x3A), (16, 0x3D), (18, 0x3E)],
            &[(5, 0x3B), (15, 0x39), (6, 0x3B), (16, 0x39), (8, 0x3F), (18, 0x3E)],
            &[(6, 0x3C), (16, 0x3D), (8, 0x3F), (18, 0x3E)],
        ];
        if big { B[(mask & 0xF) as usize] } else { S[(mask & 0xF) as usize] }
    }

    /// The tile builders of a lot block ([`TileLayer::lot`]): 0x54AE60(mask & 0xF) street edges into empty slots
    /// (north row kind 3, west column 1, south row 2, east column 0; a corner shared by two edges 5 / 4 / 6 / 7),
    /// the fences ([`Self::lot_fences`]), 0x54A970(mask >> 4) corner street tiles (bit 1 slot 0 kind 0x11, 2 slot 4
    /// 0x12, 4 slot 24 0x13, 8 slot 20 0x10) and 0x553C70(mask >> 4) inner corner fences (bit 1 slots 6 / 5 / 1,
    /// 2: 8 / 9 / 3, 4: 18 / 19 / 23, 8: 16 / 15 / 21), each only into an empty slot.
    /// The edge tiles `Block_lay_pavement_ring` 0x54AE60(mask & 0xF) makes, in its order (one switch case per mask; bit 1
    /// north row (i, 0) kind 3, 2 west column (0, i) kind 1, 4 south row (i, 4) kind 2, 8 east column (4, i) kind 0;
    /// the corners where two edges meet (kinds 5 / 4 / 6 / 7) after the loop). Run 34 B: the order sets which tile
    /// gets which look (the colours); EmuNewCity8 seed 2 probes on 0x711AE0 (case 7 on block (7, 6)).
    fn ring_order(e: i32) -> Vec<(usize, i32)> {
        let mut v: Vec<(usize, i32)> = Vec::new();
        match e {
            1 => v.extend((0..5).map(|i| (5 * i, 3))),
            2 => v.extend((0..5).map(|i| (i, 1))),
            3 => {
                for i in 1..5 {
                    v.extend([(5 * i, 3), (i, 1)]);
                }
                v.push((0, 5));
            }
            4 => v.extend((0..5).map(|i| (5 * i + 4, 2))),
            5 => (0..5).for_each(|i| v.extend([(5 * i, 3), (5 * i + 4, 2)])),
            6 => {
                for j in 0..4 {
                    v.extend([(5 * (j + 1) + 4, 2), (j, 1)]);
                }
                v.push((4, 6));
            }
            7 => {
                for i in 1..5 {
                    v.extend([(5 * i, 3), (5 * i + 4, 2)]);
                    if i < 4 {
                        v.push((i, 1));
                    }
                }
                v.extend([(0, 5), (4, 6)]);
            }
            8 => v.extend((0..5).map(|i| (20 + i, 0))),
            9 => {
                for i in 0..4 {
                    v.extend([(5 * i, 3), (21 + i, 0)]);
                }
                v.push((20, 4));
            }
            10 => (0..5).for_each(|i| v.extend([(i, 1), (20 + i, 0)])),
            11 => {
                for i in 1..5 {
                    v.extend([(i, 1), (20 + i, 0)]);
                    if i < 4 {
                        v.push((5 * i, 3));
                    }
                }
                v.extend([(0, 5), (20, 4)]);
            }
            12 => {
                for i in 0..4 {
                    v.extend([(20 + i, 0), (5 * i + 4, 2)]);
                }
                v.push((24, 7));
            }
            13 => {
                for i in 0..4 {
                    v.extend([(5 * i, 3), (5 * i + 4, 2)]);
                    if i != 0 {
                        v.push((20 + i, 0));
                    }
                }
                v.extend([(20, 4), (24, 7)]);
            }
            14 => {
                for i in 0..4 {
                    v.extend([(i, 1), (20 + i, 0)]);
                    if i != 0 {
                        v.push((5 * i + 4, 2));
                    }
                }
                v.extend([(4, 6), (24, 7)]);
            }
            15 => {
                for i in 1..4 {
                    v.extend([(5 * i, 3), (5 * i + 4, 2), (i, 1), (20 + i, 0)]);
                }
                v.extend([(0, 5), (20, 4), (4, 6), (24, 7)]);
            }
            _ => {}
        }
        v
    }

    pub fn lot_tiles(&mut self, rng: &mut GameRng, x: i32, y: i32, mask: i32, big: bool) {
        let idx = (y * self.w + x) as usize;
        self.cur.set(idx);
        let mut s = self.slots[idx];
        let edge = Self::ring_order(mask & 0xF);
        for (i, k) in edge {
            if !s[i] {
                self.new_tile(&mut s, rng, i, k);
            }
        }
        for &(i, k) in Self::lot_fences(mask, big) {
            s[usize::from(i)] = true;
            self.kind_at(rng, usize::from(i), i32::from(k));
        }
        let c = (mask >> 4) & 0xF;
        for (bit, slot, kind) in [(1, 0usize, 0x11), (2, 4, 0x12), (4, 24, 0x13), (8, 20, 0x10)] {
            if c & bit != 0 && !s[slot] {
                self.new_tile(&mut s, rng, slot, kind);
            }
        }
        for (bit, list) in [
            (1, [(6usize, 0x40), (5, 0x3B), (1, 0x38)]),
            (2, [(8, 0x43), (9, 0x3B), (3, 0x3A)]),
            (4, [(18, 0x42), (19, 0x39), (23, 0x3A)]),
            (8, [(16, 0x41), (15, 0x39), (21, 0x38)]),
        ] {
            if c & bit != 0 {
                for (slot, kind) in list {
                    if !s[slot] {
                        self.new_tile(&mut s, rng, slot, kind);
                    }
                }
            }
        }
        self.slots[idx] = s;
    }

    /// `Block_decorate_lot` 0x5487C0(chance) on a big-lot block of type `ty`: a rectangle of slots by type
    /// (columns x0..x1, rows y0..y1: 0x19 3..5 / 0..5, 0x1A 0..5 / 0..5, 0x1B 0..2 / 3..5, 0x1C 3..5 / 3..5, 0x1D
    /// 0..5 / 0..2, 0x1E 0..2 / 0..2, 0x1F 3..5 / 0..2, 0x20 0..2 / 0..5, 0x21 0..5 / 3..5, 0x3E 3..5 / 3..2 (none),
    /// 0x3F 0..2 / 3..2 (none), 0x40 3..2 / 3..5 (none), 0x41 3..2 (none), 0x42 0..5 / 3..2 (none), 0x43 3..2
    /// (none)); per slot (rows outer) `rand() % 100 < chance` → a `TileSub` decoration: two `rand() % 0x21`
    /// offsets, `rand() % 3` picks frame 0x26–0x28.
    pub fn decorate_lot(&mut self, rng: &mut GameRng, x: i32, y: i32, chance: i32, ty: u32) {
        // (x0, x1, y0, y1) = (local_14, local_1c, local_28, local_18)
        let (x0, x1, y0, y1) = match ty {
            0x19 => (3, 5, 0, 5),
            0x1A => (0, 5, 0, 5),
            0x1B => (0, 2, 3, 5),
            0x1C => (3, 5, 3, 5),
            0x1D => (0, 5, 0, 2),
            0x1E => (0, 2, 0, 2),
            0x1F => (3, 5, 0, 2),
            0x20 => (0, 2, 0, 5),
            0x21 => (0, 5, 3, 5),
            0x3E => (3, 5, 3, 2),
            0x3F => (0, 2, 3, 2),
            0x40 => (3, 2, 3, 5),
            0x41 => (3, 2, 0, 2),
            0x42 => (0, 5, 3, 2),
            0x43 => (3, 2, 0, 5),
            // not reachable: the only caller (big_lots) passes the lot type it has just set on an unset block
            // (`lot_type`: 0x19..0x21, 0x3E..0x43); other types would read stale locals (0x5487C0 default)
            _ => return,
        };
        let bi = (y * self.w + x) as usize;
        for yy in y0..y1 {
            for xx in x0..x1 {
                if rng.next() % 100 < chance {
                    // run 32 I: a class-1 piece, sprite 0x26 + rand() % 3, at (0x20 + b % 0x21, 0x20 + a % 0x21),
                    // `+0x0E` = `+0x10` = 0 (decompile re/notes/decomp/FUN_005487c0.c)
                    let a = rng.next();
                    let b = rng.next();
                    let cat = 0x26 + (rng.next() % 3) as u16;
                    let f = finish::Furn { kind: 1, cat, dir: finish::Furn::fixed(0, 0), sx: (b % 0x21) as u8 + 0x20, sy: (a % 0x21) as u8 + 0x20 };
                    if let Some(l) = self.furn.borrow_mut().get_mut(bi) {
                        l[(xx * 5 + yy) as usize].push(f);
                    }
                }
            }
        }
    }

    /// The fences at the end of 0x5394A0 (`re/notes/decomp/FUN_005394a0.c`) on the big lot at block (x, y) of
    /// `w` × `h` blocks: per inner block border k of the top row (tile row `5y + 2`, sub-tile y 3), the bottom row
    /// (row `5(y + h) − 3`, sub y 0x5C), the left column (column `5x + 2`, sub x 3) and the right column (column
    /// `5(x + w) − 3`, sub x 0x5C): `n = rand() & 3` (1 → 2) sprite-5 class-3 pieces spaced `0x180 / n` sub-units
    /// from `0x180 / n / 2` along the border starting at the tile `5(x + k) + 3` (rows) / `5(y + k) + 3` (columns)
    /// (`Pos_carry`: 0x60 sub-units per tile), each only on a street tile; directions (`+0x0E`, `+0x10`) top (1, 3),
    /// bottom (3, 1), left (2, 0), right (0, 2).
    fn big_lot_fences(&mut self, rng: &mut GameRng, x: i32, y: i32, w: i32, h: i32) {
        let sides: [(bool, i32, u8, u8, u8); 4] = [
            (true, y * 5 + 2, 3, 1, 3),
            (true, (y + h) * 5 - 3, 0x5C, 3, 1),
            (false, x * 5 + 2, 3, 2, 0),
            (false, (x + w) * 5 - 3, 0x5C, 0, 2),
        ];
        for (rows, line, sub, e, d2) in sides {
            let count = if rows { w - 1 } else { h - 1 };
            for k in 0..count {
                let mut n = rng.next() & 3;
                if n == 1 {
                    n = 2;
                }
                if n == 0 {
                    continue;
                }
                let step = 0x180 / n;
                let start = if rows { (x + k) * 5 + 3 } else { (y + k) * 5 + 3 };
                for j in 0..n {
                    let along = (step >> 1) + j * step;
                    let t = start + along / 0x60;
                    let s = (along % 0x60) as u8;
                    let (tx, ty, sx, sy) = if rows { (t, line, s, sub) } else { (line, t, sub, s) };
                    let (bx, by) = (tx / 5, ty / 5);
                    if bx < 0 || by < 0 || bx >= self.w {
                        continue;
                    }
                    let bi = (by * self.w + bx) as usize;
                    let slot = ((tx % 5) * 5 + ty % 5) as usize;
                    let street = self.kinds.borrow().get(bi).is_some_and(|k| k[slot].is_some());
                    if street {
                        let f = finish::Furn { kind: 3, cat: 5, dir: finish::Furn::fixed(e, d2), sx, sy };
                        if let Some(l) = self.furn.borrow_mut().get_mut(bi) {
                            l[slot].push(f);
                        }
                    }
                }
            }
        }
    }

    /// `Block_decorate_streets` 0x548BB0 (the two lot blocks of each step-8 lot): per column two kinds `rand() % 10`
    /// (0–2 → 0x15, 3–5 → 0x16, 6–8 → 0x17, 9 → none) a / b; per street tile of kind 0x29 in that column four
    /// tries a, b, a, b: `rand() & 3` ≠ 0 with a kind → a `TileSub` with frame `rand() % frames` (the emulator
    /// has no sprite table: same draws, other values).
    fn decorate_streets(&mut self, rng: &mut GameRng, x: i32, y: i32) {
        let bi = (y * self.w + x) as usize;
        let k = self.k29[bi];
        // the sprite type (0x15 / 0x16 / 0x17) or none
        let pick = |r: i32| match r % 10 {
            0..=2 => Some(0x15u16),
            3..=5 => Some(0x16),
            6..=8 => Some(0x17),
            _ => None,
        };
        for col in 0..5 {
            let a = pick(rng.next());
            let b = pick(rng.next());
            for yy in 0..5 {
                if k & (1 << (col * 5 + yy)) == 0 {
                    continue;
                }
                // the four quarters (0x10, 0x10) a, (0x40, 0x10) b, (0x10, 0x40) a, (0x40, 0x40) b
                for j in 0..4u8 {
                    let has = if j & 1 == 0 { a } else { b };
                    if rng.next() & 3 != 0 {
                        if let Some(cat) = has {
                            let dir = rng.next() as u32;
                            let f = finish::Furn { kind: 3, cat, dir, sx: 0x10 + 0x30 * (j & 1), sy: 0x10 + 0x30 * (j >> 1) };
                            self.furn.borrow_mut()[bi][col * 5 + yy].push(f);
                        }
                    }
                }
            }
        }
    }

    /// Per block and slot: the street furniture of the tiles that are street tiles at the end (run 32 I).
    pub fn furniture(&self) -> Vec<Vec<Vec<finish::Furn>>> {
        let kinds = self.kinds.borrow();
        let mut out = self.furn.borrow().clone();
        for (b, slots) in out.iter_mut().enumerate() {
            for (i, f) in slots.iter_mut().enumerate() {
                if kinds[b][i].is_none() {
                    f.clear();
                }
            }
        }
        out
    }

    /// [`TileLayer::no_docks`]: record 0x7C's cc, cc max and supply become 0.
    pub fn clear_docks_record(&mut self) {
        self.docks_cleared = true;
        if let Some(e) = &mut self.econ {
            if let Some(r) = e.recs.get_mut(0x7C) {
                r.cc = 0;
                r.cc_max = 0;
            }
            if let Some(v) = e.supply.get_mut(0x7C) {
                *v = 0;
            }
        }
    }

    /// Whether `Economy_new` cleared the docks record 0x7C (`+0x58..+0x67` = 0: no river; run 34 T, EmuNewCity8 h10e).
    pub fn docks_cleared(&self) -> bool {
        self.docks_cleared
    }

    /// The number present `+0x64` of every business record as `Economy_new` leaves it (run 34 T, EmuNewCity8
    /// snapshot after the call, seed 3: all 171 records): the generator's supply counters (`Business_setup` and the
    /// kind-6 / 7 / 8 set-ups) plus 0x40 per `House_setup` on the residential record `first[7]` and 0x40 per
    /// type-0 small-lot block of 0x54C090 on record `first[4]` (after its layout, decomp 0x54C090 tail). A building a later
    /// block type deletes keeps its count (the original does not take it back). `None` without economics.
    pub fn supply(&self) -> Option<Vec<i32>> {
        let e = self.econ.as_ref()?;
        let mut v = e.supply.clone();
        if let Some(r) = v.get_mut(e.first[7]) {
            *r += 0x40 * self.houses_made.get();
        }
        if let Some(r) = v.get_mut(e.first[4]) {
            *r += 0x40 * self.small_lot_blocks.get();
        }
        Some(v)
    }

    /// Adds `d` to the supply counter `+0x64` of municipal record `first[6] + n` (and returns the old value).
    fn municipal_supply(&mut self, n: usize, d: i32) -> Option<(i32, i32)> {
        self.slot_supply(6, n, d)
    }

    /// Adds `d` to the supply counter of record `first[slot] + n`; returns the old value and the record's cc.
    fn slot_supply(&mut self, slot: usize, n: usize, d: i32) -> Option<(i32, i32)> {
        let e = self.econ.as_mut()?;
        let i = e.first[slot] + n;
        let cc = e.recs.get(i)?.cc;
        let v = e.supply.get_mut(i)?;
        let old = *v;
        *v += d;
        Some((old, cc))
    }

    /// The anchor of a municipal building: a `TileKind8` 0x6FD6B0 whose 0x6FD7F0(n, floors, mode) sets the subtype
    /// and makes the look `Look_generate(look, 8, n, floors, mode, 0)`.
    fn kind8_anchor(&self, rng: &mut GameRng, n: u8, floors: u8, mode: u8) -> crate::new_business::Look {
        self.look_copy(rng, 8, i32::from(n), floors, mode, None)
    }

    /// `Block_build_municipal` 0x553840(n) (civic types 0x2A / 0x2C / 0x2D / 0x2F / 0x30 / 0x33 / 0x34 / 0x36 /
    /// 0x39 and Economy_new's multi-block buildings; this = a block of type 0x3A). n = 4 → 0x552DF0, 5 →
    /// 0x552FA0, 8 → 0x551950 (not ported: false), 10 → nothing. Else, when municipal record `first[6] + n` has
    /// `supply < cc`: supply += 0x40, pavement ring, `p = (rand() & 6) + 1` (an edge middle), direction `rand() &
    /// 1` (0 → −1), `mode = rand() & 1`; kind-8 anchor at ring position p (look (8, n, 2, mode)); a kind-8 centre
    /// with look (8, n, 2, mode, anchor); seven kind-8 parts at p + d … p + 7d: odd positions (8, n), even ones
    /// (0xB, part) copying the anchor, part = 10 / 0x10 / 0x1F / 0xF / – / – / 0x20 / 0xB / – / 0x21 / – / 8 / 0x22 /
    /// 0x23 for n = 0..0xD. Kind-8 tiles carry no business record.
    fn municipal(&mut self, s: &mut [bool; 25], rng: &mut GameRng, n: u8) -> bool {
        let part = match n {
            0 => 10,
            1 => 0x10,
            2 => 0x1F,
            3 => 0xF,
            4 => return self.municipal4(s, rng),
            5 => return self.municipal5(s, rng),
            6 => 0x20,
            7 => 0xB,
            8 => return self.municipal8(s, rng),
            9 => 0x21,
            10 => return true,
            0xB => 8,
            0xC => 0x22,
            0xD => 0x23,
            // not reachable: callers pass n = 0..7, 9, 0xB, 0xC (Block_set_type's civic types, MULTI_BLOCKS);
            // the switch would leave the part index unset
            _ => return false,
        };
        match self.municipal_supply(usize::from(n), 0) {
            Some((v, cc)) if v < cc => {
                self.municipal_supply(usize::from(n), 0x40);
            }
            Some(_) => return true,
            None => return false,
        }
        self.pavement_ring(s, rng);
        let mut p = ((rng.next() & 6) + 1) as u8;
        let d: u8 = if rng.next() & 1 == 0 { 0xFF } else { 1 };
        let mode = (rng.next() & 1) as u8;
        s[Self::ring_slot(p)] = true;
        let look = self.kind8_anchor(rng, n, 2, mode);
        self.put_municipal(Self::ring_slot(p), &look, n);
        s[12] = true;
        let l = self.look_copy(rng, 8, i32::from(n), 2, mode, Some(&look));
        self.put_municipal(12, &l, n);
        for _ in 1..8 {
            p = p.wrapping_add(d);
            s[Self::ring_slot(p)] = true;
            let l = if p & 1 != 0 {
                self.look_copy(rng, 8, i32::from(n), 2, mode, Some(&look))
            } else {
                self.look_copy(rng, 0xB, part, 2, mode, Some(&look))
            };
            self.put_municipal(Self::ring_slot(p), &l, n);
        }
        true
    }

    /// 0x551950 (type 6 and 0x553840(8): municipal record 8, no capacity test): pavement ring, `p = rand() & 6` (a
    /// corner), direction `rand() & 1` (0 → −1), `mode = rand() & 1`; kind-8 anchor at ring position p (look (8, 8,
    /// 2, mode)); parts at p + d … p + 7d: 1 / 7 (0xB, 0x19, 2, mode) copying the anchor, 2–4 (6, 0, 2, 2), 5 / 6
    /// (0xB, 0x17, 2, mode); centre (0xB, 0x19, 2, mode) copying. Supply += 0x40.
    fn municipal8(&mut self, s: &mut [bool; 25], rng: &mut GameRng) -> bool {
        self.pavement_ring(s, rng);
        let mut p = (rng.next() & 6) as u8;
        let d: u8 = if rng.next() & 1 == 0 { 0xFF } else { 1 };
        let mode = (rng.next() & 1) as u8;
        s[Self::ring_slot(p)] = true;
        let look = self.kind8_anchor(rng, 8, 2, mode);
        self.put_municipal(Self::ring_slot(p), &look, 8);
        for j in 1..8 {
            p = p.wrapping_add(d);
            s[Self::ring_slot(p)] = true;
            let l = match j {
                1 | 7 => self.look_copy(rng, 0xB, 0x19, 2, mode, Some(&look)),
                2..=4 => self.look_copy(rng, 6, 0, 2, 2, None),
                _ => self.look_copy(rng, 0xB, 0x17, 2, mode, None),
            };
            self.put_municipal(Self::ring_slot(p), &l, 8);
        }
        s[12] = true;
        let l = self.look_copy(rng, 0xB, 0x19, 2, mode, Some(&look));
        self.put_municipal(12, &l, 8);
        self.municipal_supply(8, 0x40);
        true
    }

    /// 0x551CC0 (type 8: municipal record 0xD, no capacity test): pavement ring, `p = rand() & 6`, direction
    /// `rand() & 1` (0 → −1), `mode = rand() & 1`; kind-8 anchor at ring position p + 2d (look (8, 0xD, 1, mode));
    /// along p, p + d, …: steps 0 / 1 / 3 / 4 (0xB, 0x19, 1, mode) copying the anchor, 2 is the anchor, 5–7 street
    /// looks (0, k, 1, mode) and the centre (0, k, 1, mode) with k from a table by p and d (0x4C–0x4F). Supply +=
    /// 0x40.
    fn municipal13(&mut self, s: &mut [bool; 25], rng: &mut GameRng) -> bool {
        self.pavement_ring(s, rng);
        let p = (rng.next() & 6) as u8;
        let d: u8 = if rng.next() & 1 == 0 { 0xFF } else { 1 };
        let a = p.wrapping_add(d.wrapping_mul(2));
        // kinds for steps 5, 6, 7 and the centre, by the anchor's corner and the direction
        let k: [i32; 4] = match (a & 7, d == 1) {
            (0, false) => [0x4C, 0x4D, 0x4E, 0x4F],
            (0, true) => [0x4E, 0x4D, 0x4C, 0x4F],
            (2, false) => [0x4F, 0x4C, 0x4D, 0x4E],
            (2, true) => [0x4D, 0x4C, 0x4F, 0x4E],
            (4, false) => [0x4E, 0x4F, 0x4C, 0x4D],
            (4, true) => [0x4C, 0x4F, 0x4E, 0x4D],
            (_, false) => [0x4D, 0x4E, 0x4F, 0x4C],
            (_, true) => [0x4F, 0x4E, 0x4D, 0x4C],
        };
        let mode = (rng.next() & 1) as u8;
        s[Self::ring_slot(a)] = true;
        let look = self.kind8_anchor(rng, 0xD, 1, mode);
        self.put_municipal(Self::ring_slot(a), &look, 0xD);
        let mut q = p;
        for i in 0..8 {
            s[Self::ring_slot(q)] = true;
            match i {
                0 | 1 | 3 | 4 => {
                    let l = self.look_copy(rng, 0xB, 0x19, 1, mode, Some(&look));
                    self.put_municipal(Self::ring_slot(q), &l, 0xD);
                }
                5..=7 => {
                    let l = self.look_copy(rng, 0, k[i - 5], 1, mode, None);
                    self.put_municipal(Self::ring_slot(q), &l, 0xD);
                }
                _ => {}
            }
            q = q.wrapping_add(d);
        }
        s[12] = true;
        let l = self.look_copy(rng, 0, k[3], 1, mode, None);
        self.put_municipal(12, &l, 0xD);
        self.municipal_supply(0xD, 0x40);
        true
    }

    /// 0x552DF0 (type 0x2E, municipal record 4; no capacity test): pavement ring, anchor column `x = (rand() & 1) ·
    /// 2 + 1` at (x, 2), `mode = rand() & 1`, anchor look (8, 4, 2, mode); every empty inner tile (columns outer) a
    /// kind-8 part copying it: (8, 4) on the middle row, else (0xB, 3). Supply += 0x40 at the end.
    fn municipal4(&mut self, s: &mut [bool; 25], rng: &mut GameRng) -> bool {
        self.pavement_ring(s, rng);
        let x = ((rng.next() & 1) * 2 + 1) as usize;
        s[x * 5 + 2] = true;
        let mode = (rng.next() & 1) as u8;
        let look = self.kind8_anchor(rng, 4, 2, mode);
        self.put_municipal(x * 5 + 2, &look, 4);
        for xx in 1..4 {
            for yy in 1..4 {
                let i = xx * 5 + yy;
                if s[i] {
                    continue;
                }
                s[i] = true;
                let l = if yy == 2 {
                    self.look_copy(rng, 8, 4, 2, mode, Some(&look))
                } else {
                    self.look_copy(rng, 0xB, 3, 2, mode, Some(&look))
                };
                self.put_municipal(i, &l, 4);
            }
        }
        self.municipal_supply(4, 0x40);
        true
    }

    /// 0x552FA0 (type 0x2B, municipal record 5; no capacity test): pavement ring, anchor on an edge middle by
    /// `rand() & 3` ((2,1) (1,2) (2,3) (3,2)), `mode = rand() & 1`, anchor look (8, 5, 2, mode), centre (8, 5)
    /// copying; then the corners (1,1) (1,3) (3,1) (3,3) (0xB, 0xE) copying, each followed by the edge middle
    /// beside it ((2,1) (2,3) (1,2) (3,2)) with (8, 5) when still empty. Supply += 0x40 at the end.
    fn municipal5(&mut self, s: &mut [bool; 25], rng: &mut GameRng) -> bool {
        self.pavement_ring(s, rng);
        let anchor = match rng.next() & 3 {
            0 => 2 * 5 + 1,
            1 => 5 + 2,
            2 => 2 * 5 + 3,
            _ => 3 * 5 + 2,
        };
        s[anchor] = true;
        let mode = (rng.next() & 1) as u8;
        let look = self.kind8_anchor(rng, 5, 2, mode);
        self.put_municipal(anchor, &look, 5);
        s[12] = true;
        let l = self.look_copy(rng, 8, 5, 2, mode, Some(&look));
        self.put_municipal(12, &l, 5);
        for (corner, mid) in [(6usize, 11usize), (8, 13), (16, 7), (18, 17)] {
            if s[corner] {
                continue;
            }
            s[corner] = true;
            let l = self.look_copy(rng, 0xB, 0xE, 2, mode, Some(&look));
            self.put_municipal(corner, &l, 5);
            if !s[mid] {
                s[mid] = true;
                let l = self.look_copy(rng, 8, 5, 2, mode, Some(&look));
                self.put_municipal(mid, &l, 5);
            }
        }
        self.municipal_supply(5, 0x40);
        true
    }

    /// 0x5534A0 (landmark 0x31, record 0x1F, part look (0xB, 2)) / 0x5532D0 (centre 0x32, record 0x43, part look
    /// (0xB, 0)), after `Block_set_type` put a `TileBuilding` (look (0xD, 0)) in the centre: pavement ring, anchor
    /// (kind 3) on an edge middle by `rand() & 3` ((2,1) (1,2) (2,3) (3,2)), `mode = rand() & 1`,
    /// `Business_setup(rec, 2, mode)`; every empty inner tile (columns outer) a linked part copying the anchor's
    /// look: (3, rec) on the middle row / column, else (0xB, part).
    fn landmark(&mut self, s: &mut [bool; 25], r: &mut [Option<u8>; 25], rng: &mut GameRng, rec: u8, part: i32) {
        self.pavement_ring(s, rng);
        let anchor = match rng.next() & 3 {
            0 => 2 * 5 + 1,
            1 => 5 + 2,
            2 => 2 * 5 + 3,
            _ => 3 * 5 + 2,
        };
        s[anchor] = true;
        r[anchor] = Some(rec);
        let mode = (rng.next() & 1) as u8;
        let look = self.business(rng, rec, 2, mode);
        self.put_business(anchor, &look, None);
        for xx in 1..4 {
            for yy in 1..4 {
                let i = xx * 5 + yy;
                if s[i] {
                    continue;
                }
                s[i] = true;
                r[i] = Some(rec);
                let l = if xx == 2 || yy == 2 {
                    self.look_copy(rng, 3, i32::from(rec), 2, mode, Some(&look))
                } else {
                    self.look_copy(rng, 0xB, part, 2, mode, Some(&look))
                };
                self.put_business(i, &l, Some(anchor));
            }
        }
    }

    /// `Block_build_corner_shops` 0x54E450 (type 0x10 over 0x3A, after the centre `TileBuilding`): `p = rand() &
    /// 6`, direction `rand() & 1` (0 → −1), pavement ring; commercial records (slot 0) with room (`supply + 0x40 ≤
    /// cc`, or `cc = 0` and `≤ cc max`), the block's land value in range, size < 4 and not 0x66. None → eight
    /// `TileBuilding`s. Else the records on kind-3 tiles of the 3 × 3 blocks around are struck (always), then up to
    /// seven picks `rand() % n` after a fixed first entry **0x66** (quirk: always placed first), entries 1.. sorted
    /// by size (bigger first, exchange sort). Placement as 0x54D850 (size 1 `Business_setup(rec, 2, m)` where m
    /// is the loop variable of the sort = number of picks when ≥ 2, else 1 — quirk: modes like 7; size 3 0x552910
    /// on a corner, else one position skipped; size 8 with nothing placed: anchor on the second position, `m =
    /// rand() & 1`, seven parts (3, rec)) while < 8 tiles are used. Then the empty inner tiles (rows outer): until
    /// a plain tile is made, `rand() & 1` (0 plain, 1 kind 7; 0 on a corner → kind 7) unless a kind-7 tile exists
    /// (then plain, corners `TileBuilding`); after the plain tile: kind 7 until one exists, then `TileBuilding`s.
    fn corner_shops(&mut self, s: &mut [bool; 25], r: &mut [Option<u8>; 25], rng: &mut GameRng, x: i32, y: i32, value: u8) {
        let mut p = (rng.next() & 6) as u8;
        let d: u8 = if rng.next() & 1 == 0 { 0xFF } else { 1 };
        self.pavement_ring(s, rng);
        let e = self.econ.as_ref().expect("economics");
        let (first, end) = (e.first[0], e.first[0] + e.count[0].max(0) as usize);
        let mut list: Vec<u8> = (first..end)
            .filter(|&i| {
                let (c, v) = (&e.recs[i], e.supply[i]);
                let room = v + 0x40 <= c.cc || (c.cc == 0 && v + 0x40 <= c.cc_max);
                room && c.lv_min <= value && value <= c.lv_max && c.size < 4 && i != 0x66
            })
            .map(|i| i as u8)
            .collect();
        if !list.is_empty() {
            let h = self.slots.len() as i32 / self.w;
            for ny in y - 1..=y + 1 {
                for nx in x - 1..=x + 1 {
                    if ny < 0 || ny >= h || nx < 0 || nx >= self.w {
                        continue;
                    }
                    let nr = self.records[(ny * self.w + nx) as usize];
                    for j in 1..4 {
                        for k in 1..4 {
                            if let Some(rec) = nr[k * 5 + j] {
                                if let Some(at) = list.iter().position(|&v| v == rec) {
                                    list.remove(at);
                                }
                            }
                        }
                    }
                }
            }
        }
        if list.is_empty() {
            self.inner_buildings(s, rng);
            return;
        }
        let mut picks: Vec<u8> = vec![0x66];
        while picks.len() < 8 && !list.is_empty() {
            let i = (rng.next() % list.len() as i32) as usize;
            picks.push(list.remove(i));
        }
        let e = self.econ.as_ref().expect("economics");
        let size = |rec: u8| e.recs[usize::from(rec)].size;
        let np = picks.len();
        for i in 1..np.saturating_sub(1) {
            for j in i + 1..np {
                if size(picks[i]) < size(picks[j]) {
                    picks.swap(i, j);
                }
            }
        }
        let sizes: Vec<u8> = picks.iter().map(|&rec| size(rec)).collect();
        let mut mode: u8 = if np - 1 > 1 { (np - 1) as u8 } else { 1 };
        let mut used = 0u8;
        let mut k = 0usize;
        loop {
            let rec = picks[k];
            match sizes[k] {
                1 => {
                    let i = Self::ring_slot(p);
                    s[i] = true;
                    r[i] = Some(rec);
                    let look = self.business(rng, rec, 2, mode);
                    self.put_business(i, &look, None);
                    p = p.wrapping_add(d);
                    used += 1;
                    k += 1;
                }
                3 if p & 1 == 0 => {
                    if used < 6 {
                        self.shop3(s, r, rng, p, d, rec);
                        used += 3;
                        p = p.wrapping_add(d.wrapping_mul(3));
                    }
                    k += 1;
                }
                3 => {
                    if used > 4 {
                        k += 1;
                    } else {
                        p = p.wrapping_add(d);
                        used += 1;
                    }
                }
                8 if used == 0 => {
                    let mut q = [0usize; 8];
                    q[0] = Self::ring_slot(p);
                    for qi in q.iter_mut().skip(1) {
                        p = p.wrapping_add(d);
                        *qi = Self::ring_slot(p);
                    }
                    s[q[1]] = true;
                    r[q[1]] = Some(rec);
                    mode = (rng.next() & 1) as u8;
                    let look = self.business(rng, rec, 2, mode);
                    self.put_business(q[1], &look, None);
                    for (n, &i) in q.iter().enumerate() {
                        if n != 1 {
                            s[i] = true;
                            r[i] = Some(rec);
                            let l = self.look_copy(rng, 3, i32::from(rec), 2, mode, Some(&look));
                            self.put_business(i, &l, Some(q[1]));
                        }
                    }
                    used += 8;
                    k += 1;
                }
                _ => k += 1,
            }
            if used >= 8 || k >= np {
                break;
            }
        }
        let (mut made0, mut made7) = (false, false);
        for yy in 1..4 {
            for xx in 1..4 {
                let i = xx * 5 + yy;
                if s[i] {
                    continue;
                }
                s[i] = true;
                let mut b = if !made0 {
                    if made7 {
                        0
                    } else {
                        rng.next() & 1
                    }
                } else if made7 {
                    2
                } else {
                    1
                };
                if b == 0 && xx != 2 && yy != 2 {
                    b = if made7 { 2 } else { 1 };
                }
                match b {
                    0 => {
                        // plain tile 0x28: virtual +4 (vtable 0x780890 slot +4 = 0x61F760: look (0xD, 0)), +0x24(0xC),
                        // look (0xC, 0)
                        made0 = true;
                        let a = self.look(rng, 0xD, 0);
                        let b = self.look(rng, 0xC, 0);
                        // kind 12 (0x780890): +0x18 the look (0xC, 0), +0x40 the record of the first look
                        self.put(i, BuildTile { kind: 12, look: b.record, x40: a.record as u32, ..BuildTile::default() });
                    }
                    1 => {
                        made7 = true;
                        let look = self.look(rng, 7, 0);
                        self.put_kind7(i, &look, 0, true);
                        self.owner_actor_init(rng);
                        self.owners.borrow_mut().push((self.cur.get(), i));
                        if let Some(e) = &mut self.econ {
                            let f = e.first[5];
                            if let Some(v) = e.supply.get_mut(f) {
                                *v += 0x40;
                            }
                        }
                    }
                    _ => {
                        self.look(rng, 0xD, 0);
                    }
                }
            }
        }
    }

    /// No industrial record for a 0xB–0xE block: nine `TileKind6` 0x52C820 on the inner tiles, each started by
    /// its virtual `+4` 0x52C210 (look (6, 0, 2, 2), record first[3] supply += 0x40), then that supply −0x200.
    fn kind6_tiles(&mut self, s: &mut [bool; 25], rng: &mut GameRng) {
        // rows outer (run 32 I: the colours of the EmuNewCity7 map; same draws either way)
        for yy in 1..4 {
            for xx in 1..4 {
                s[xx * 5 + yy] = true;
                let look = self.look(rng, 6, 0);
                // kind 6 (0x77F8B0): +0x38 = 0x800, +0x40 = 0x10 (emulator seed 1, 153 tiles)
                self.put(xx * 5 + yy, BuildTile { kind: 6, look: look.record, x38: 0x800, x40: 0x10, ..BuildTile::default() });
                self.slot_supply(3, 0, 0x40);
            }
        }
        self.slot_supply(3, 0, -0x200);
    }

    /// A builder `Economy_new` calls directly ([`TileLayer::call`]); false = not ported (no draws). Ported:
    /// 0x552170(x, y, rec) on the docks block (the caller [`step10`] makes the call only on an unset block, as
    /// 0x552170's own type test `+0x64 == 0x3A`), 0x553840(x, y, n) on the multi-block buildings.
    pub fn builder(&mut self, rng: &mut GameRng, func: u32, args: &[i32]) -> bool {
        match (func, args) {
            // the land-value growth seed 0x5370B0: table only, no draws
            (0x5370B0, _) => true,
            // Train09_reenter(1) 0x52B680: `rand() % 3 + 2` carriages, `rand() & 0x1F` stop jitter (2 draws)
            (0x52B680, _) => {
                // the re-entered train and carriages get new ids (run 33 C: emulator seed 2 ids 35..39, the train
                // 35); the World's train takes them ([`StreetTiles::train_id`], run 34 L [`train::NewTrain`])
                let mut o = self.owners.borrow_mut();
                self.train_id.set(Some(o.len()));
                let mut next = o.len() as u32;
                match self.new_train.borrow_mut().as_mut() {
                    Some(t) => t.reenter(rng, &mut next),
                    None => {
                        rng.next();
                        rng.next();
                    }
                }
                o.extend([(usize::MAX, usize::MAX); 5]);
                true
            }
            (0x548BB0, &[x, y]) => {
                self.decorate_streets(rng, x, y);
                true
            }
            (0x553840, &[x, y, n]) if self.econ.is_some() => {
                let idx = (y * self.w + x) as usize;
                self.cur.set(idx);
                let mut s = self.slots[idx];
                if !self.municipal(&mut s, rng, n as u8) {
                    return false;
                }
                self.slots[idx] = s;
                true
            }
            (0x552170, &[x, y, rec]) if self.econ.is_some() => {
                let idx = (y * self.w + x) as usize;
                self.cur.set(idx);
                let (mut s, mut rs) = (self.slots[idx], self.records[idx]);
                if !self.industrial(&mut s, &mut rs, rng, rec as u8) {
                    return false;
                }
                self.slots[idx] = s;
                self.records[idx] = rs;
                true
            }
            _ => false,
        }
    }

    /// The tile part of `Block_set_type(requested)` for block (x, y); false = type not ported (no draws).
    pub fn apply(&mut self, rng: &mut GameRng, x: i32, y: i32, requested: u32, from: u32, value: u8) -> bool {
        if set_type_result(from, requested).is_none() {
            // refused (a building type over a set block): no tiles, no draws (emulator: 0 draws in every case)
            return true;
        }
        let idx = (y * self.w + x) as usize;
        self.cur.set(idx);
        self.last_type = None;
        let mut s = self.slots[idx];
        let mut rs = self.records[idx];
        let mid = |i: usize| match i {
            1 => 0,
            2 => 1,
            3 => 2,
            _ => 3,
        };
        match requested {
            0x13 => {
                self.ring(&mut s, rng, 10);
                for i in 0..5 {
                    self.new_tile(&mut s, rng, i + 5, 0x44);
                    self.new_tile(&mut s, rng, i + 10, 0x54);
                    self.new_tile(&mut s, rng, i + 15, 0x45);
                }
            }
            0x14 => {
                self.ring(&mut s, rng, 5);
                for i in 0..5 {
                    self.new_tile(&mut s, rng, i * 5 + 1, 0x46);
                    self.new_tile(&mut s, rng, i * 5 + 2, 0x54);
                    self.new_tile(&mut s, rng, i * 5 + 3, 0x47);
                }
            }
            // Diagonal pieces: a diagonal of slots (anti-diagonal 0x14 − 4i for 0x15 / 0x17, main diagonal 6i for
            // 0x16 / 0x18) gets the centre kinds, the slots beside it the bank kinds (pairs per diagonal step).
            0x15 | 0x16 | 0x17 | 0x18 => {
                let (mask, diag, pairs, last): (u8, [i32; 3], [[i32; 2]; 3], &[i32]) = match requested {
                    0x15 => (0x29, [0x4E, 0x54, 0x48], [[0x46, 0x45], [0x54, 0x54], [0x47, 0x44]], &[]),
                    0x16 => (0x1C, [0x4B, 0x54, 0x4D], [[0x46, 0x44], [0x54, 0x54], [0x47, 0x45]], &[0x52, 0x50]),
                    0x17 => (0x86, [0x4A, 0x54, 0x4C], [[0x47, 0x44], [0x54, 0x54], [0x46, 0x45]], &[]),
                    _ => (0x43, [0x4F, 0x54, 0x49], [[0x46, 0x44], [0x54, 0x54], [0x47, 0x45]], &[0x53, 0x51]),
                };
                self.ring(&mut s, rng, mask);
                for i in 0..5usize {
                    let d = if matches!(requested, 0x15 | 0x17) { 0x14 - 4 * i } else { 6 * i };
                    s[d] = true;
                    if (1..=3).contains(&i) {
                        self.kind_at(rng, d, diag[mid(i)]);
                    } else if requested == 0x17 && i == 4 {
                        self.kind_at(rng, d, 6);
                    }
                    // pairs per step: 0x15 / 0x17 j in 0..4−i, 0x16 j in 0..i, 0x18 j in i+1..5
                    let n = match requested {
                        0x15 | 0x17 => 4 - i,
                        0x16 => i,
                        _ => 4 - i,
                    };
                    if (1..=3).contains(&i) {
                        let js: Vec<usize> = match requested {
                            0x16 => (0..i).collect(),
                            0x18 => (i + 1..5).collect(),
                            _ => (0..n).collect(),
                        };
                        for j in js {
                            let (sa, sb) = match requested {
                                0x15 => (j * 5 + i, 0x18 - (i * 5 + j)),
                                0x17 => (0x18 - (j * 5 + i), i * 5 + j),
                                _ => (j * 5 + i, i * 5 + j),
                            };
                            let [a, b] = pairs[mid(i)];
                            self.new_tile(&mut s, rng, sa, a);
                            self.new_tile(&mut s, rng, sb, b);
                        }
                    }
                }
                // 0x16: (1, 0) 0x52 and (0, 1) 0x50; 0x18: (4, 3) 0x53 and (3, 4) 0x51 (kinds equal the emulator map)
                let last_slots: &[usize] = if requested == 0x16 { &[5, 1] } else { &[23, 19] };
                for (&k, &i) in last.iter().zip(last_slots) {
                    self.kind_at(rng, i, k);
                }
            }
            // Avenue crossing (0x22 over 0x23, 0x23 over 0x22): the existing tiles get the crossing kinds
            // (5 × 0x25 or 0x26, 4 × 0x36, 0x27); 0x711C50 twice (no draws).
            0x22 | 0x23 if from == if requested == 0x22 { 0x23 } else { 0x22 } => {
                // 0x22: the middle row (i, 2) 0x25, the pavements (0, 1) (4, 1) (0, 3) (4, 3) lanes; 0x23: the middle
                // column (2, i) 0x26, (1, 0) (1, 4) (3, 0) (3, 4) lanes; the centre 0x27 (the kinds and the looks' colours
                // equal the emulator's map)
                let row = requested == 0x22;
                for i in 0..5 {
                    self.kind_at(rng, if row { i * 5 + 2 } else { 10 + i }, if row { 0x25 } else { 0x26 });
                }
                // run 34 B: the lane looks' order (their colours; EmuNewCity8 seeds 2 / 3 / 6 / 7)
                let lanes = if row { [1, 21, 3, 23] } else { [5, 9, 15, 19] };
                for i in lanes {
                    self.kind_at(rng, i, 0x36);
                }
                self.kind_at(rng, 12, 0x27);
                // 0x711C50 on the ends of the centre line (0x5470B9 / 0x54761D)
                for i in if row { [2, 22] } else { [10, 14] } {
                    self.pave(i);
                }
            }
            // New avenue block (over an unset block; 0x23 also over the river 0x14 = bridge): per row / column
            // 5 new tiles: pavement (kind 3 / 1 + its own look 0x16 / 0x18), lane 0x36, centre line 0x25 / 0x26,
            // lane 0x36, pavement (2 / 0 + look 0x15 / 0x17); then the corners 5, 6, 4, 7 and their looks.
            // The bridge keeps the river tiles' corners (no 5/6/4/7 calls) and adds the bank kinds 0x57 0x55 0x59
            // (block column ≠ 0) and 0x58 0x56 0x5A (column ≠ 39).
            // 0x22 over the railway 0x27 (a level crossing): every tile is deleted, then 0x22 over 0x3A (the
            // avenue below), then the block becomes 0x29 (0x7112C0 × 2: no draws).
            0x22 if from == 0x27 => {
                self.kinds.borrow_mut()[idx] = [None; 25];
                s = [false; 25];
                rs = [None; 25];
                self.k29[idx] = 0;
                self.slots[idx] = s;
                self.records[idx] = rs;
                self.b6.borrow_mut()[idx] = [None; 25];
                let r = self.apply(rng, x, y, 0x22, UNSET, value);
                // then the block becomes 0x29: the middle column's `+6` = 1 and 0x7112C0 on (2, 0) and (2, 3)
                self.cur.set(idx);
                for i in 10..15 {
                    self.set_b6(i, 1);
                }
                self.rail_crossing_pieces(10);
                self.rail_crossing_pieces(13);
                return r;
            }
            // 0x27 over the river 0x14 (→ 0x28), an avenue 0x22 (→ 0x29, 0x7112C0 × 2) or the station: no tiles; over
            // the river / an avenue the middle column's tiles get `+6` = 1.
            0x27 if matches!(from, 0x14 | 0x22 | 0x26) => {
                if from != 0x26 {
                    for i in 10..15 {
                        self.set_b6(i, 1);
                    }
                }
                if from == 0x22 {
                    self.rail_crossing_pieces(10);
                    self.rail_crossing_pieces(13);
                }
            }
            // The station 0x26 (over any block): every tile deleted, pavement ring 0x54AE60(0xF), kind-0x14 tiles
            // (1,1) (1,2) (1,3), kind-8 tiles (2,1) (2,2) (2,3) each 0x6FD7F0(10, 2, 2) (look (8, 10, 2, 2)), the
            // first and last with a second look (0xB, 0xC) / (0xB, 0xD); kind 0x14 at (3,1) (3,2) (3,3); municipal
            // record first[6] + 10 supply += 0x40; then every street tile with kind 0–7 (rows outer) gets kind + 8.
            0x26 => {
                self.kinds.borrow_mut()[idx] = [None; 25];
                self.b6.borrow_mut()[idx] = [None; 25];
                s = [false; 25];
                rs = [None; 25];
                self.k29[idx] = 0;
                self.pavement_ring(&mut s, rng);
                for i in [6usize, 7, 8] {
                    self.new_tile(&mut s, rng, i, 0x14);
                }
                // run 34 B: kind-8 tiles (+0x44 = 10); the second look replaces the first in the tile (records 282 /
                // 259 / 283 on EmuNewCity8 seed 2)
                s[11] = true;
                let l = self.look(rng, 8, 10);
                self.put_municipal(11, &l, 10);
                let l = self.look(rng, 0xB, 0xC);
                self.relook(11, l);
                s[12] = true;
                let l = self.look(rng, 8, 10);
                self.put_municipal(12, &l, 10);
                s[13] = true;
                let l = self.look(rng, 8, 10);
                self.put_municipal(13, &l, 10);
                let l = self.look(rng, 0xB, 0xD);
                self.relook(13, l);
                for i in [16usize, 17, 18] {
                    self.new_tile(&mut s, rng, i, 0x14);
                }
                self.municipal_supply(10, 0x40);
                // `+6` = 1 on the ring tiles (2, 0) and (2, 4) (run 34 B, EmuNewCity8 seed 2)
                self.set_b6(10, 1);
                self.set_b6(14, 1);
                // the 16 ring tiles (kinds 0–7), rows outer: (x, y) for y 0..5, x 0..5
                for yy in 0..5usize {
                    for xx in 0..5usize {
                        let k = match (xx, yy) {
                            (0, 0) => 5,
                            (4, 0) => 4,
                            (0, 4) => 6,
                            (4, 4) => 7,
                            (_, 0) => 3,
                            (_, 4) => 2,
                            (0, _) => 1,
                            (4, _) => 0,
                            _ => continue,
                        };
                        self.kind_at(rng, xx * 5 + yy, k + 8);
                    }
                }
            }
            0x22 | 0x23 if from == UNSET || (requested == 0x23 && from == 0x14) => {
                let (a, la, c, b, lb) = if requested == 0x22 { (3, 0x16, 0x25, 2, 0x15) } else { (1, 0x18, 0x26, 0, 0x17) };
                // 0x22: column i of the block holds (i, 0..4); 0x23: row i holds (0..4, i)
                let at = |i: usize, j: usize| if requested == 0x22 { i * 5 + j } else { j * 5 + i };
                for i in 0..5 {
                    self.kind_at(rng, at(i, 0), a);
                    self.kind(rng, la);
                    self.kind_at(rng, at(i, 1), 0x36);
                    self.kind_at(rng, at(i, 2), c);
                    self.kind_at(rng, at(i, 3), 0x36);
                    self.kind_at(rng, at(i, 4), b);
                    self.kind(rng, lb);
                }
                // 0x711C50 on the inner three tiles of the first and last line across the avenue (0x546FED /
                // 0x5473D1 / 0x547506)
                for j in 1..4 {
                    self.pave(at(0, j));
                    self.pave(at(4, j));
                }
                if from == UNSET {
                    for (i, k) in [(0, 5), (4, 6), (20, 4), (24, 7)] {
                        self.kind_at(rng, i, k);
                    }
                    let looks = if requested == 0x22 { [0x1C, 0x1B, 0x1A, 0x19] } else { [0x1E, 0x20, 0x1D, 0x1F] };
                    for k in looks {
                        self.kind(rng, k);
                    }
                } else {
                    // the bank tiles of the river blocks beside the bridge: (4, 1..3) of the west one, (0, 1..3) of
                    // the east one
                    if x != 0 {
                        for (j, k) in [0x57, 0x55, 0x59].into_iter().enumerate() {
                            self.set_kind_of(idx - 1, 21 + j, k);
                            self.kind(rng, k);
                        }
                    }
                    if x != 0x27 {
                        for (j, k) in [0x58, 0x56, 0x5A].into_iter().enumerate() {
                            self.set_kind_of(idx + 1, 1 + j, k);
                            self.kind(rng, k);
                        }
                    }
                }
                s = [true; 25];
            }
            // Types 0–3 (only over an unset block) with land value ≥ 0x43: `Block_build_small_lots` 0x54C090 makes
            // it type 0: the pavement ring 0x54AE60(0xF), then one of eight 3 × 3 lot layouts by `rand() & 7`.
            // Below 0x43 it picks type 1–3 by `rand() % 3` and builds houses (resident draws): not ported.
            0..=3 if from == UNSET && value >= 0x43 => {
                self.pavement_ring(&mut s, rng);
                let layout = rng.next() & 7;
                self.small_lots(rng, layout);
                self.last_type = Some(0);
                s = [true; 25];
            }
            // Below 0x43: houses (also under the elevated railway, 0x27 over a plain block, which first clamps
            // `+0x68` > 0x42 to 0x41 and afterwards sets two looks (0xC, 0) on the middle tiles).
            0..=3 if from == UNSET => {
                self.last_type = Some(self.houses(&mut s, rng));
            }
            // Run 34 B: the two looks go into the tiles (2, 1) and (2, 3) (record 306 = (0xC, 0)); `+6` of the middle
            // column = 1, 0, 1, 0, 1.
            0x27 if !matches!(from, 0x14 | 0x22 | 0x26) => {
                self.houses(&mut s, rng);
                self.set_b6(10, 1);
                let l = self.look(rng, 0xC, 0);
                self.relook(11, l);
                self.set_b6(12, 1);
                self.set_b6(11, 0);
                let l = self.look(rng, 0xC, 0);
                self.relook(13, l);
                self.set_b6(13, 0);
                self.set_b6(14, 1);
            }
            // Businesses (over an unset block, with the economics records): a `TileBuilding` in the centre (look
            // 0xD), `Block_build_businesses` 0x54D850, then (type still 0x3A) the type by `rand() % 3`.
            // Industry (types 0x0B-0x0E over an unset block): 0x54D3E0, then (type not 10) `+ rand() & 3`.
            0x0B..=0x0E if from == UNSET && self.econ.is_some() && self.lists => match self.industry(&mut s, &mut rs, rng, x, y, value) {
                Ok(Some(t)) => self.last_type = Some(t),
                Ok(None) => {
                    // the type stayed 0x3A: requested + (rand() & 3)
                    self.last_type = Some(requested + (rng.next() & 3) as u32);
                }
                Err(()) => return false,
            },
            // 6 / 8 over an unset block: municipal buildings 0x551950 / 0x551CC0.
            0x06 if from == UNSET && self.econ.is_some() => {
                self.municipal8(&mut s, rng);
            }
            0x08 if from == UNSET && self.econ.is_some() => {
                self.municipal13(&mut s, rng);
            }
            // 4 over an unset block: the radio station 0x551600.
            0x04 if from == UNSET && self.econ.is_some() => self.radio(&mut s, &mut rs, rng),
            // 7 / 9 over an unset block: 0x552170(0x8B / 0x7C).
            0x07 | 0x09 if from == UNSET && self.econ.is_some() => {
                if !self.industrial(&mut s, &mut rs, rng, if requested == 7 { 0x8B } else { 0x7C }) {
                    return false;
                }
            }
            // Civic and other municipal buildings: 0x553840(n) (0x2B → 0x552FA0, 0x2E → 0x552DF0).
            0x2A | 0x2B | 0x2C | 0x2D | 0x2E | 0x2F | 0x30 | 0x33 | 0x34 | 0x36 | 0x39
                if from == UNSET && self.econ.is_some() =>
            {
                let n = match requested {
                    0x2A => 0,
                    0x2B => 5,
                    0x2C => 7,
                    0x2D => 2,
                    0x2E => 4,
                    0x2F => 0xC,
                    0x30 => 6,
                    0x33 => 1,
                    0x34 => 9,
                    0x36 => 3,
                    _ => 0xB,
                };
                if !self.municipal(&mut s, rng, n) {
                    return false;
                }
            }
            // Landmark 0x31 / centre 0x32: a centre `TileBuilding` (look (0xD, 0)), then 0x5534A0 / 0x5532D0.
            0x31 | 0x32 if from == UNSET && self.econ.is_some() => {
                s[12] = true;
                self.centre_building(rng);
                if requested == 0x31 {
                    self.landmark(&mut s, &mut rs, rng, 0x1F, 2);
                } else {
                    self.landmark(&mut s, &mut rs, rng, 0x43, 0);
                }
            }
            // 5 / 0x44–0x46 (over any block): the tiles (1,2) (2,2) (3,2) are replaced by kind-7 tiles: the first two
            // 0x55EBE0(1) + look (0xB, 1, 2, 2), the third 0x55E8B0(1) (look (7, 1, 2, 2), no owner); municipal
            // record first[5] + 1 supply += 0x40.
            // Lots 0x19–0x21 / 0x3E–0x43 (over 0x3A): every empty slot (columns outer) a street tile of kind 0x29.
            0x19..=0x21 | 0x3E..=0x43 if from == UNSET => {
                for i in 0..25 {
                    if !s[i] {
                        s[i] = true;
                        self.furn.borrow_mut()[idx][i].clear();
                        self.k29[idx] |= 1 << i;
                        self.kind_at(rng, i, 0x29);
                    }
                }
            }
            0x05 | 0x44 | 0x45 | 0x46 => {
                for i in [7usize, 12, 17] {
                    s[i] = true;
                    rs[i] = None;
                    self.set_kind(i, None);
                    self.k29[idx] &= !(1 << i);
                }
                let a = self.look(rng, 0xB, 1);
                self.put_kind7(7, &a, 1, false);
                let b = self.look(rng, 0xB, 1);
                self.put_kind7(12, &b, 1, false);
                let c = self.look(rng, 7, 1);
                self.put_kind7(17, &c, 1, true);
                self.slot_supply(5, 1, 0x40);
            }
            // 0x38 (over 0x3A): pavement ring, a kind-7 tile at (1,2) with 0x55E8B0(2) (look (7, 2, 2, 2), no
            // owner), every other empty inner tile kind 7 with 0x55EBE0(2) + look (7, 2, 2, 2); municipal record
            // first[5] + 2 supply += 0x40.
            0x38 if from == UNSET && self.econ.is_some() => {
                self.pavement_ring(&mut s, rng);
                s[7] = true;
                let look = self.look(rng, 7, 2);
                self.put_kind7(7, &look, 2, true);
                for xx in 1..4 {
                    for yy in 1..4 {
                        let i = xx * 5 + yy;
                        if !s[i] {
                            s[i] = true;
                            let look = self.look(rng, 7, 2);
                            self.put_kind7(i, &look, 2, false);
                        }
                    }
                }
                self.slot_supply(5, 2, 0x40);
            }
            // 0x10: a centre `TileBuilding`, then the corner shops 0x54E450.
            0x10 if from == UNSET && self.econ.is_some() => {
                s[12] = true;
                self.centre_building(rng);
                self.corner_shops(&mut s, &mut rs, rng, x, y, value);
            }
            0x0F | 0x11 | 0x12 if from == UNSET && self.econ.is_some() && self.lists => {
                s[12] = true;
                self.centre_building(rng);
                self.last_type = Some(match self.businesses(&mut s, &mut rs, rng, x, y, value) {
                    Some(t) => t,
                    None => match rng.next() % 3 {
                        0 => 0xF,
                        1 => 0x11,
                        _ => 0x12,
                    },
                });
            }
            _ => return false,
        }
        self.slots[idx] = s;
        self.records[idx] = rs;
        true
    }
}

impl StreetTiles<'_> {
    /// 0x5382B0 on the modelled street kinds ([`finish::finish`]): re-kinding along the avenues, then 0x548E50 per
    /// block (draw-exact against the emulator, seeds 1 / 2 / 6).
    pub fn finish_city(&mut self, rng: &mut GameRng, p: &CityPlan) {
        let types: Vec<u32> = p.blocks.iter().map(|b| b.kind).collect();
        let values: Vec<u8> = p.blocks.iter().map(|b| b.f68).collect();
        let mut tiles = self.kinds.borrow().clone();
        let looks = &self.looks;
        // every look 0x711AE0 makes (the re-kinded tiles, then one lane look per block with one)
        let made = std::cell::RefCell::new(Vec::new());
        let mut kind = |rng: &mut GameRng, k: i32| {
            let mut look = crate::new_business::Look::default();
            crate::new_business::look_generate(looks, &mut look, 0, k, 2, 2, rng);
            made.borrow_mut().push(look);
        };
        let mut g = finish::Grid { w: p.w, h: p.h, types: &types, values: &values, tiles: &mut tiles };
        let mut furn = self.furn.borrow_mut();
        let mut rekinded = Vec::new();
        let lanes =
            finish::finish_with(rng, &mut g, &p.tram_cols, &p.tram_rows, &p.river, &mut kind, &mut |b, i, f| furn[b][i].push(f), &mut |b, i| rekinded.push((b, i)));
        drop(furn);
        {
            let made = made.borrow();
            let mut full = self.full.borrow_mut();
            for (k, &(b, i)) in rekinded.iter().enumerate() {
                full[b][i] = made.get(k).cloned();
            }
            for (k, &(b, slot, _)) in lanes.iter().enumerate() {
                full[b][slot] = made.get(rekinded.len() + k).cloned();
            }
        }
        // a re-kinded tile gets its class byte back (0x711AE0); the re-kinding never sets a paved kind (0x25 /
        // 0x26 / 0x36) again, so "kind changed" is "re-kinded" for the overrides
        let old = self.kinds.borrow();
        let mut b28 = self.b28.borrow_mut();
        for (b, (o, n)) in old.iter().zip(&tiles).enumerate() {
            for i in 0..25 {
                if o[i] != n[i] {
                    b28[b][i] = None;
                    if let Some(k) = n[i] {
                        self.look18.borrow_mut()[b][i] = Some(self.street_look(i32::from(k)));
                    }
                }
            }
        }
        drop((old, b28));
        *self.kinds.borrow_mut() = tiles;
        // 0x548E50's look on one lane tile (kind 0x36) per block: +0x18 = its record
        for (b, slot, idx) in lanes {
            self.look18.borrow_mut()[b][slot] = Some(self.street_look(idx));
        }
    }
}

impl StreetTiles<'_> {
    /// The draws of the train set-up in `Economy_new` (emulator: seeds 1 / 2 / 6). `Train09_ctor` 0x52B230:
    /// `Vehicle_ctor` 0x60FCA0 for the train and its four carriages (`Carriage0A_ctor`; one draw each: colour bits
    /// 3–6 of `+0x54`), `Train09_reenter(1)` 0x52B680 (`rand() % 3 + 2` carriages, `rand() & 0x1F` stop jitter),
    /// then the start at the middle row `h / 2` (`+0x16C`; `+0x178` = 1 after the re-entry: `+0x168 =
    /// (carriages − 4)·0x42 + row·0x1E0`, `+0x164 = +0x168 − 0x268 − (rand() & 0x1F)`) — which the constructor then
    /// clears (`+0x164 / +0x168 / +0x16C / +0x178 / +0x17C`, carriages `+0x190`, `+0x172`, `+0x174` = 0). Then
    /// `0x52B820(row)` (station row, or `h / 2` without a railway): `+0x16C = row`, with `+0x178` = 0 `+0x168 =
    /// 0x2E8 + row·0x1E0` and `+0x164 = +0x168 + 0x268 + (rand() & 0x1F)`. The objects: [`train::NewTrain`].
    pub fn train_draws(rng: &mut GameRng, station_row: Option<i32>) {
        // run 34 L: the train itself ([`train::NewTrain::ctor`]; 5 colours, 2 re-entry draws, the cleared start
        // position's jitter, 0x52B820's jitter)
        train::NewTrain::ctor(rng, station_row, &mut 0);
    }
}

impl TileLayer for StreetTiles<'_> {
    fn close_lot_streets(&mut self, x: i32, y: i32, horizontal: bool) {
        // (block, tile x range, tile y range)
        let parts = if horizontal {
            [((x, y), 1..5, 1..4), ((x + 1, y), 0..4, 1..4)]
        } else {
            [((x, y), 1..4, 1..5), ((x, y + 1), 1..4, 0..4)]
        };
        let kinds = self.kinds.borrow();
        let mut b28 = self.b28.borrow_mut();
        for ((bx, by), xs, ys) in parts {
            let b = (by * self.w + bx) as usize;
            for tx in xs {
                for ty in ys.clone() {
                    let i = (tx * 5 + ty) as usize;
                    if kinds[b][i].is_some() {
                        b28[b][i] = Some(0);
                    }
                }
            }
        }
    }
    fn actor38(&mut self, rng: &mut GameRng, x: i32, y: i32) {
        // Actor_init 0x5A2CD0
        self.owner_actor_init(rng);
        // the owner of the block's type-2 charity building: controller of tile (1, 1), standing on (3, 3) (run 33
        // C, EmuNewCity8 Opponents-2 run: id 41 at (103, 113) on seed 1)
        let k = {
            let mut o = self.owners.borrow_mut();
            o.push(((y * self.w + x) as usize, 6));
            o.len() - 1
        };
        self.owner_at.borrow_mut().push((k, 18));
    }
    fn drawn_type(&mut self) -> Option<u32> {
        self.last_type.take()
    }
    fn finish(&mut self, rng: &mut GameRng, p: &CityPlan) {
        self.finish_city(rng, p);
    }
    fn train(&mut self, rng: &mut GameRng, station_row: Option<i32>) {
        // the train and its four carriages take ids of game `+0x16F4` too (run 33 C: emulator seed 2 ids 0..4)
        let mut next = self.owners.borrow().len() as u32;
        *self.new_train.borrow_mut() = Some(train::NewTrain::ctor(rng, station_row, &mut next));
        self.owners.borrow_mut().extend([(usize::MAX, usize::MAX); 5]);
    }
    fn set_type(&mut self, rng: &mut GameRng, x: i32, y: i32, requested: u32, from: u32, _to: u32, value: u8) {
        self.apply(rng, x, y, requested, from, value);
    }
    fn call(&mut self, rng: &mut GameRng, func: u32, args: &[i32]) {
        self.builder(rng, func, args);
    }
    fn lot(&mut self, rng: &mut GameRng, x: i32, y: i32, mask: i32, big: bool) {
        self.lot_tiles(rng, x, y, mask, big);
    }
    fn no_docks(&mut self) {
        self.clear_docks_record();
    }
    fn decorate(&mut self, rng: &mut GameRng, x: i32, y: i32, chance: i32, ty: u32) {
        self.decorate_lot(rng, x, y, chance, ty);
    }
    fn fences(&mut self, rng: &mut GameRng, x: i32, y: i32, w: i32, h: i32) {
        self.big_lot_fences(rng, x, y, w, h);
    }
}

/// `Game_new_city` 0x654C50: the block grid, `Block_ctor` row by row (y outer, x inner).
/// The number of tram avenue columns (and rows) of a `w` × `h` city: the original's 4, [`large::AVENUES`] on a Fan
/// large city.
pub fn avenue_count(w: i32, h: i32) -> usize {
    if crate::map_size::MapSize::new(w.max(0) as u32, h.max(0) as u32).is_large() {
        large::AVENUES
    } else {
        4
    }
}

/// The first four avenues as the original's array (the layout edit's report; the editor knows only 4 + 4).
fn four(v: &[i32]) -> [i32; 4] {
    std::array::from_fn(|i| v.get(i).copied().unwrap_or(0))
}

pub fn create_blocks(w: i32, h: i32, rng: &mut GameRng) -> CityPlan {
    let blocks = (0..w * h).map(|_| block_ctor(rng)).collect();
    CityPlan {
        w,
        h,
        blocks,
        river: vec![RiverColumn::default(); w as usize],
        river_row: 0,
        river_top: 0,
        river_bottom: 0,
        has_river: false,
        has_rail: false,
        rail_col: w,
        station: None,
        tram_cols: vec![0; avenue_count(w, h)],
        tram_rows: vec![0; avenue_count(w, h)],
        plan: vec![(0, 0xFF); (w.max(1) * h.max(32)) as usize],
        centre: (0, 0),
        landmarks: [(-1, -1); 6],
        civic: [(-1, -1); 6],
        civic_refused: [false; 6],
        blocks10: [(-1, -1); 4],
        blocks4: [(-1, -1); 4],
        blocks7: [(-1, -1); 4],
        blocks2486: [(-1, -1); 4],
        blocks39: [(-1, -1); 4],
        block38: (-1, -1),
        multi: [(-1, -1); 4],
        seeds: Vec::new(),
        docks: (-1, -1),
        block8: (-1, -1),
        block6: (-1, -1),
        secondary: Vec::new(),
    }
}

impl CityPlan {
    pub fn block(&self, x: i32, y: i32) -> &BlockPlan {
        &self.blocks[(y * self.w + x) as usize]
    }
    /// The block the civic distance tests of Economy_new see for civic building `k`: its game Pos slot divided by
    /// 5 (disassembly 0x53466A..: `IDIV` by 5 of the short), i.e. the block of a built one and the raw block
    /// position / 5 of a refused one ([`CityPlan::civic_refused`]).
    fn civic_cmp(&self, k: usize) -> (i32, i32) {
        let (x, y) = self.civic[k];
        // original bug NC1 (docs/BUGS.md), kept; `set_fix_nc1` compares the refused one's block too
        if self.civic_refused[k] && !FIX_NC1.load(std::sync::atomic::Ordering::Relaxed) {
            (x / 5, y / 5)
        } else {
            (x, y)
        }
    }
    /// The plan array's column stride: the original's 32 (`(x·32 + y)·2`) for every city up to 32 rows (the
    /// generator's reads past a column's end keep landing in the next column, as the original's), the rows of a
    /// taller (Fan large) city (run 81 c).
    pub fn plan_stride(&self) -> i32 {
        self.h.max(32)
    }
    /// A Fan large city (wider or taller than 40 × 32: `MapSize::is_large`): the generator takes the Fan layout
    /// stage ([`large`]); every other city is the original's code and draws.
    pub fn is_large(&self) -> bool {
        crate::map_size::MapSize::new(self.w as u32, self.h as u32).is_large()
    }
    /// The index of the first avenue of the inner (downtown) box: 1 of the original's 4 (the box between avenues 1
    /// and 2), the middle pair of a large city's ([`large::AVENUES`] = 6: avenues 2 and 3).
    pub fn inner_index(&self) -> usize {
        (self.tram_cols.len() >> 1) - 1
    }
    /// The inner tram box: columns c1, c2 and rows r1, r2 (`tram_cols[1]`, `[2]`, `tram_rows[1]`, `[2]` on the
    /// original's map).
    pub fn inner_box(&self) -> (i32, i32, i32, i32) {
        let i = self.inner_index();
        (self.tram_cols[i], self.tram_cols[i + 1], self.tram_rows[i], self.tram_rows[i + 1])
    }
    /// The outer tram box: the first and last avenue column and row (`tram_cols[0]`, `[3]`, `tram_rows[0]`, `[3]`
    /// on the original's map).
    pub fn outer_box(&self) -> (i32, i32, i32, i32) {
        let (c, r) = (&self.tram_cols, &self.tram_rows);
        (c[0], c[c.len() - 1], r[0], r[r.len() - 1])
    }
    /// The growth seed table's size: the original's 12 (`0x5370B0` ignores more), [`large::SEEDS`] on a large city.
    pub fn seed_cap(&self) -> usize {
        if self.is_large() {
            large::SEEDS
        } else {
            12
        }
    }
    fn plan_mut(&mut self, x: i32, y: i32) -> &mut (u8, u8) {
        let i = (x * self.plan_stride() + y) as usize;
        &mut self.plan[i]
    }
    /// Sets `+0x70/+0x71` and runs `Block_set_type`.
    fn set(&mut self, t: &mut dyn TileLayer, rng: &mut GameRng, x: i32, y: i32, ty: u32) {
        let i = (y * self.w + x) as usize;
        let b = &mut self.blocks[i];
        b.x = x as u8;
        b.y = y as u8;
        let from = b.kind;
        if let Some(to) = set_type_result(from, ty) {
            b.kind = to;
        }
        let to = b.kind;
        if ty == 0x27 && !matches!(from, 0x14 | 0x22 | 0x26) {
            // the elevated railway over a plain block builds houses below (0x54C090): +0x68 above 0x42 → 0x41
            if b.f68 > 0x42 {
                b.f68 = 0x41;
            }
        }
        let value = b.f68;
        t.set_type(rng, x, y, ty, from, to, value);
        if let Some(k) = t.drawn_type() {
            self.blocks[i].kind = k;
        }
    }
}

/// The first part of `Economy_new` 0x5330C0 (after the table loaders): river, railway, tram avenues, avenue
/// blocks, border land values, city centre. Stops before the six type-0x31 blocks around the centre.
pub fn layout(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        c.1.size = crate::map_size::MapSize::new(p.w.max(0) as u32, p.h.max(0) as u32);
        // run 82 q: choices made for the other kind of layout stage are refused (no draw changes)
        let (four, large) = (c.0.tram_cols.iter().chain(&c.0.tram_rows).any(Option::is_some), !c.0.large.is_empty());
        if p.is_large() && four {
            c.1.refused.push("four tram avenues chosen for a large city (it has 6 + 6: cols / rows of 6 values)".into());
        }
        if !p.is_large() && large {
            c.1.refused.push("large-city avenues / secondary centres chosen for a city of the original size".into());
        }
    });
    if p.is_large() {
        // Fan large city (run 82 c, docs/fan_large_city_step5.md): its own layout stage; the rest is shared
        large::layout(p, rng, t);
        return;
    }
    let (w, h) = (p.w, p.h);
    let r = rng.next() % 20;
    (p.has_rail, p.has_river) = chosen_kind(match r {
        0 => (false, true),
        1 => (true, false),
        _ => (true, true),
    });
    river(p, rng, t);
    rail(p, rng, t);
    // Tram avenues: columns, then rows (re-drawn while on a diagonal river column / the railway column / the
    // station row).
    let diag = |p: &CityPlan, c: i32| p.river[c as usize].diagonal;
    let col_fns: [&dyn Fn(i32) -> i32; 4] = [&|r| (r & 3) + 4, &|r| 14 - (r & 3), &|r| (r & 3) + 26, &|r| w - (r & 3) - 2];
    for (i, f) in col_fns.iter().enumerate() {
        loop {
            let c = loop {
                let c = f(rng.next());
                if !diag(p, c) {
                    break c;
                }
            };
            if c != p.rail_col {
                p.tram_cols[i] = c;
                break;
            }
        }
        if let Some(c) = chosen_avenue(p, true, i) {
            p.tram_cols[i] = c;
        }
    }
    let row_fns: [&dyn Fn(i32) -> i32; 4] = [&|r| r % 3 + 3, &|r| 12 - r % 3, &|r| r % 3 + 21, &|r| h + r % 3 - 6];
    for (i, f) in row_fns.iter().enumerate() {
        loop {
            let r = f(rng.next());
            p.tram_rows[i] = r;
            if !p.has_rail || p.block(p.rail_col, r).kind != 0x26 {
                break;
            }
        }
        if let Some(r) = chosen_avenue(p, false, i) {
            p.tram_rows[i] = r;
        }
    }
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        (c.1.tram_cols, c.1.tram_rows) = (four(&p.tram_cols), four(&p.tram_rows));
        (c.1.has_rail, c.1.has_river, c.1.rail_col, c.1.station_row) = (p.has_rail, p.has_river, p.rail_col, p.station.map(|s| s.1));
    });
    for i in 0..4 {
        let c = p.tram_cols[i];
        for y in 0..h {
            if matches!(p.block(c, y).kind, 0x22 | UNSET | 0x14) {
                p.set(t, rng, c, y, 0x23);
            }
        }
        let r = p.tram_rows[i];
        for x in 0..w {
            if matches!(p.block(x, r).kind, 0x23 | UNSET | 0x27) {
                p.set(t, rng, x, r, 0x22);
            }
        }
    }
    border(p, rng, t);
    centre(p, rng, t);
    landmarks(p, rng, t);
}

/// `Economy_new` 0x5330C0 after the table loaders, as far as it is ported: [`layout`] (steps 1–7), then
/// [`step8`], [`step9`], [`step10`] (up to the 12th growth seed). `TODO`: the rest of step 10.
pub fn economy_new(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    layout(p, rng, t);
    step8(p, rng, t);
    step9(p, rng, t);
    step10(p, rng, t);
}

/// Fan Edition map editor (docs/map_editor.md section 20): the river course and tram avenue positions of a generated
/// city chosen by the user instead of drawn. The generator still makes every draw it makes for the seed; a chosen
/// value only replaces the drawn one (`None` keeps the draw), so a [`LayoutEdit`] that chooses the seed's own values
/// builds the seed's city byte for byte. Every later step (blocks, tiles, re-kinding, junctions, trams, buildings,
/// people) is the generator's own code on the edited plan. The Legacy Edition never sets one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutEdit {
    /// Tram avenue columns `+0x320 + 0x44·i`: within the original's own draw range of avenue `i` (4..7, 11..14,
    /// 26..29, w−5..w−2), not a diagonal river column, not the railway column.
    pub tram_cols: [Option<i32>; 4],
    /// Tram avenue rows `+0x430 + 0x44·i`: within 3..5, 10..12, 21..23, h−6..h−4, not the station's row.
    pub tram_rows: [Option<i32>; 4],
    /// The river's course draws in draw order: the start (`rand() & 3`: row 16 + it), then per stretch the run
    /// (`rand() & 3`: 5 + it columns) and, while not at the east edge, the bend (`rand() & 7`: 0 up 2 rows, 1..2 up
    /// one, 3..4 straight, 5..6 down one, 7 down 2; the generator's row limits 15 / 20 still apply). Masked like
    /// the draw; entries past the end (or `None`) keep the drawn value.
    pub river: Vec<Option<u8>>,
    /// A river or none (replacing the outcome of the `rand() % 20` draw: 0 no railway, 1 no river, else both);
    /// `None` keeps the draw, except that a chosen course value implies a river ([`LayoutEdit::wants_river`]).
    pub has_river: Option<bool>,
    /// A railway or none; `None` keeps the draw, except that a chosen railway column or station row implies one.
    pub has_rail: Option<bool>,
    /// The railway column (`w/2 + rand() % 6`, then -16 or +10: 4..9 or 30..35 on 40 columns, [`rail_ranges`]), not
    /// a diagonal river column.
    pub rail_col: Option<i32>,
    /// The station's block row (`rand() % (h - 10) + 5`: 5..h-6, [`station_range`]), on a block of the railway
    /// column still free there (not the river's).
    pub station_row: Option<i32>,
    /// Run 76 e (real-map city): the city centre block (type 0x32, the main growth seed and the middle of the
    /// landmarks), within the original's draw window `((c1+c2)/2 ± 2, (r1+r2)/2 ± 2)` on a block still free there.
    pub centre: Option<(i32, i32)>,
    /// Run 76 e: the land-value growth draws of step 9 replaced: `[a % 0x33 (0..50), b % 0x29 (0..40), the centre
    /// seed's value − 195 (0..10)]`. `top = A + 200`, `mid = A + 0x88 + B`: the centre seed spreads over
    /// `mid − 6·(mid >> 3)` blocks, each landmark over `mid >> 3`, the outer 0x10 corner seeds over `(64 − B) >> 2`
    /// (A: a bigger high-value downtown; B: downtown against the outer business areas).
    pub growth: [Option<i32>; 3],
    /// Run 76 e: park blocks (type 0, as the border pass lays them: land value `rand() % 13 + 0x43`, plan fixed),
    /// laid just before the growth seeds grow (step 10) on blocks still free in the plan; the grown business areas,
    /// lots and houses then go around them. Not an original draw: an input of the generator's own park builder.
    pub parks: Vec<(i32, i32)>,
    /// Run 82 q: the size of the city the edit is for ([`MapSize::ORIGINAL`] by default). The generator does not read
    /// it (the build's size decides); it travels with the edit so the map editor's `new:` spec (`size=huge`) and the
    /// real-map import build the city at that size.
    pub size: crate::map_size::MapSize,
    /// Run 82 q: the choices of a Fan large city's layout stage ([`large::layout`]); on a city of the original's size
    /// a chosen value here is refused (and the four-avenue [`LayoutEdit::tram_cols`] / `tram_rows` on a large one).
    pub large: LargeLayoutEdit,
}

/// The layout choices of a Fan large city (run 82 q, docs/fan_large_city_step8.md "What a Huge realmap would take"):
/// like the original-size fields, a chosen value replaces the generator's draw after the draw is made, a refused one
/// keeps the draw (noted in [`LayoutReport::refused`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LargeLayoutEdit {
    /// Tram avenue column `i` of [`large::AVENUES`]: within [`large::avenue_window`] (columns), not a diagonal river
    /// column, not the railway column.
    pub cols: [Option<i32>; large::AVENUES],
    /// Tram avenue row `i`: within [`large::avenue_window`] (rows), not the station's row.
    pub rows: [Option<i32>; large::AVENUES],
    /// The centre block of secondary business centre `k` (the `k`-th one laid, of [`large::SECONDARY`]): strictly
    /// inside its avenue box ([`large::secondary_box`]), off the map border, on a block still free there.
    pub secondary: [Option<(i32, i32)>; large::SECONDARY],
}

impl LargeLayoutEdit {
    pub fn is_empty(&self) -> bool {
        self.cols.iter().chain(&self.rows).all(Option::is_none) && self.secondary.iter().all(Option::is_none)
    }
}

impl LayoutEdit {
    pub fn is_empty(&self) -> bool {
        self.tram_cols.iter().chain(&self.tram_rows).all(Option::is_none)
            && self.river.iter().all(Option::is_none)
            && self.has_river.is_none()
            && self.has_rail.is_none()
            && self.rail_col.is_none()
            && self.station_row.is_none()
            && self.centre.is_none()
            && self.growth.iter().all(Option::is_none)
            && self.parks.is_empty()
            && self.large.is_empty()
    }

    /// The river choice: the explicit one, else a river when a course value is chosen, else the draw (`None`).
    pub fn wants_river(&self) -> Option<bool> {
        self.has_river.or(self.river.iter().any(Option::is_some).then_some(true))
    }

    /// The railway choice: the explicit one, else a railway when its column or station row is chosen, else the draw.
    pub fn wants_rail(&self) -> Option<bool> {
        self.has_rail.or((self.rail_col.is_some() || self.station_row.is_some()).then_some(true))
    }
}

/// The original's two draw ranges of the railway column on a `w`-column map (`rail`: `w/2 + rand() % 6`, then -16
/// or +10).
pub fn rail_ranges(w: i32) -> [std::ops::RangeInclusive<i32>; 2] {
    [(w >> 1) - 16..=(w >> 1) - 11, (w >> 1) + 10..=(w >> 1) + 15]
}

/// The original's draw range of the station's block row on an `h`-row map (`rand() % (h - 10) + 5`).
pub fn station_range(h: i32) -> std::ops::RangeInclusive<i32> {
    5..=h - 6
}

/// The original's draw range of tram avenue column / row `i` on a `w` × `h` map (`layout`'s draws).
pub fn tram_range(column: bool, i: usize, w: i32, h: i32) -> std::ops::RangeInclusive<i32> {
    match (column, i) {
        (true, 0) => 4..=7,
        (true, 1) => 11..=14,
        (true, 2) => 26..=29,
        (true, _) => w - 5..=w - 2,
        (false, 0) => 3..=5,
        (false, 1) => 10..=12,
        (false, 2) => 21..=23,
        (false, _) => h - 6..=h - 4,
    }
}

/// What a build under [`with_layout_edit`] did with the layout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutReport {
    /// Chosen avenues the generator's own rules reject (out of the draw range, on a diagonal river column, the
    /// railway column or the station row); the drawn value is kept for them.
    pub refused: Vec<String>,
    /// The river's course values the city got (the chosen ones, else the draws), in [`LayoutEdit::river`] order.
    pub river: Vec<u8>,
    /// The mask of each river course draw (3: the start or a run, 7: a bend), for naming them.
    pub river_masks: Vec<u8>,
    /// The tram avenue columns / rows the city got.
    pub tram_cols: [i32; 4],
    pub tram_rows: [i32; 4],
    /// Railway and river the city got, its railway column (`w` without one) and station row.
    pub has_rail: bool,
    pub has_river: bool,
    pub rail_col: i32,
    pub station_row: Option<i32>,
    /// The centre block the city got, and whether it was chosen (then the spec names it).
    pub centre: (i32, i32),
    pub centre_chosen: bool,
    /// The growth values the city got (`[a % 0x33, b % 0x29, centre seed value − 195]`), and whether any was chosen.
    pub growth: [i32; 3],
    pub growth_chosen: bool,
    /// The chosen park blocks laid (in the order chosen).
    pub parks: Vec<(i32, i32)>,
    /// Run 82 q: the city's size, and on a Fan large city its 6 + 6 avenues (the report's four-entry `tram_cols` /
    /// `tram_rows` stay 0 there), the centres of its secondary business centres and whether any was chosen.
    pub size: crate::map_size::MapSize,
    pub large_cols: Vec<i32>,
    pub large_rows: Vec<i32>,
    pub secondary: Vec<(i32, i32)>,
    pub secondary_chosen: bool,
    /// The avenue box (`large::secondary_box` quadrant 0..3) of each secondary centre in laying order (the one the
    /// generator's skip draw leaves out is missing): `LargeLayoutEdit::secondary[k]` must lie in box `[k]`.
    pub secondary_quadrants: Vec<usize>,
}

impl LayoutReport {
    /// The layout in the editor's `new:` syntax (`cols=..:rows=..:river=..`): choosing it builds the same city.
    pub fn spec(&self) -> String {
        let j = |v: &[i32]| v.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
        let mut river = String::new();
        for (k, v) in self.river.iter().enumerate() {
            if k > 0 {
                river.push(if k % 2 == 1 { '/' } else { ',' });
            }
            river.push_str(&v.to_string());
        }
        let rail = match (self.has_rail, self.station_row) {
            (false, _) => "rail=off".to_string(),
            (true, Some(s)) => format!("rail={}:station={s}", self.rail_col),
            (true, None) => format!("rail={}", self.rail_col),
        };
        if !self.has_river {
            river = "off".into();
        }
        let mut s = if self.size.is_large() {
            // run 82 q: a large city's spec names its size and its 6 + 6 avenues
            let size = if self.size == crate::map_size::MapSize::HUGE { "huge".to_string() } else { format!("{}x{}", self.size.blocks_w, self.size.blocks_h) };
            format!("size={size}:cols={}:rows={}:{rail}:river={river}", j(&self.large_cols), j(&self.large_rows))
        } else {
            format!("cols={}:rows={}:{rail}:river={river}", j(&self.tram_cols), j(&self.tram_rows))
        };
        if self.centre_chosen {
            s += &format!(":centre={},{}", self.centre.0, self.centre.1);
        }
        if self.growth_chosen {
            s += &format!(":growth={}/{}/{}", self.growth[0], self.growth[1], self.growth[2]);
        }
        if !self.parks.is_empty() {
            s += ":parks=";
            s += &self.parks.iter().map(|(x, y)| format!("{x}/{y}")).collect::<Vec<_>>().join(",");
        }
        if self.secondary_chosen {
            s += ":secondary=";
            s += &self.secondary.iter().map(|(x, y)| format!("{x}/{y}")).collect::<Vec<_>>().join(",");
        }
        s
    }
}

thread_local! {
    static LAYOUT_EDIT: std::cell::RefCell<(LayoutEdit, LayoutReport)> = std::cell::RefCell::new(Default::default());
}

/// Runs `f` (a city build) with the layout edit `e`; returns its result and what the generator did with the layout
/// (refused choices, the drawn river course, the avenues it laid).
pub fn with_layout_edit<R>(e: &LayoutEdit, f: impl FnOnce() -> R) -> (R, LayoutReport) {
    LAYOUT_EDIT.with(|c| *c.borrow_mut() = (e.clone(), LayoutReport::default()));
    let r = f();
    let report = LAYOUT_EDIT.with(|c| std::mem::take(&mut *c.borrow_mut()).1);
    (r, report)
}

/// One course draw of the river (`rng.next() & mask`), replaced by the next chosen value of the layout edit.
fn river_draw(rng: &mut GameRng, mask: i32) -> i32 {
    let v = rng.next() & mask;
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let k = c.1.river.len();
        let v = c.0.river.get(k).copied().flatten().map_or(v, |s| i32::from(s) & mask);
        c.1.river.push(v as u8);
        c.1.river_masks.push(mask as u8);
        v
    })
}

/// The chosen tram avenue column / row `i`, if the generator's rules allow it (else noted as refused).
fn chosen_avenue(p: &CityPlan, column: bool, i: usize) -> Option<i32> {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let v = if column { c.0.tram_cols[i] } else { c.0.tram_rows[i] }?;
        let what = if column { "column" } else { "row" };
        let why = if !tram_range(column, i, p.w, p.h).contains(&v) {
            Some(format!("outside {:?}", tram_range(column, i, p.w, p.h)))
        } else if column && p.river[v as usize].diagonal {
            Some("a diagonal river column".into())
        } else if column && v == p.rail_col {
            Some("the railway column".into())
        } else if !column && p.has_rail && p.block(p.rail_col, v).kind == 0x26 {
            Some("the station's row".into())
        } else {
            None
        };
        match why {
            Some(w) => {
                c.1.refused.push(format!("tram avenue {what} {i} = {v}: {w}"));
                None
            }
            None => Some(v),
        }
    })
}

/// The railway / river choice of the layout edit replacing the `rand() % 20` outcome `drawn` (railway, river); a city
/// with neither is refused (the original's generator never builds one) and keeps the draw.
fn chosen_kind(drawn: (bool, bool)) -> (bool, bool) {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let k = (c.0.wants_rail().unwrap_or(drawn.0), c.0.wants_river().unwrap_or(drawn.1));
        if k == (false, false) {
            c.1.refused.push("no railway and no river: the original's generator never builds a city without both".into());
            return drawn;
        }
        if !k.0 && (c.0.rail_col.is_some() || c.0.station_row.is_some()) {
            c.1.refused.push("railway column / station row chosen for a city without railway".into());
        }
        k
    })
}

/// The chosen railway column, if the generator's rules allow it (else noted as refused).
fn chosen_rail_col(p: &CityPlan) -> Option<i32> {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let v = c.0.rail_col?;
        let [a, b] = rail_ranges(p.w);
        let why = if !a.contains(&v) && !b.contains(&v) {
            Some(format!("outside {a:?} and {b:?}"))
        } else if p.river[v as usize].diagonal {
            Some("a diagonal river column".into())
        } else {
            None
        };
        match why {
            Some(w) => {
                c.1.refused.push(format!("railway column {v}: {w}"));
                None
            }
            None => Some(v),
        }
    })
}

/// The chosen station row, if the generator's rules allow it (in the draw range, a free block of the railway column).
fn chosen_station(p: &CityPlan) -> Option<i32> {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let v = c.0.station_row?;
        let why = if !station_range(p.h).contains(&v) {
            Some(format!("outside {:?}", station_range(p.h)))
        } else if p.block(p.rail_col, v).kind != UNSET {
            Some("the river's block in the railway column".into())
        } else {
            None
        };
        match why {
            Some(w) => {
                c.1.refused.push(format!("station row {v}: {w}"));
                None
            }
            None => Some(v),
        }
    })
}

/// The chosen centre (run 76 e) in place of the drawn one `drawn` (the draw loop has run), if the generator's rules
/// allow it: inside the draw window `((c1+c2)/2 ± 2, (r1+r2)/2 ± 2)` and still free.
fn chosen_centre(p: &CityPlan, drawn: (i32, i32)) -> (i32, i32) {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let mut got = drawn;
        if let Some((x, y)) = c.0.centre {
            let (c1, c2, r1, r2) = p.inner_box();
            let (mx, my) = ((c1 + c2) >> 1, (r2 + r1) >> 1);
            let why = if (x - mx).abs() > 2 || (y - my).abs() > 2 {
                Some(format!("outside the draw window {}..={}, {}..={}", mx - 2, mx + 2, my - 2, my + 2))
            } else if p.block(x, y).kind != UNSET {
                Some(format!("block taken (type {:#x})", p.block(x, y).kind))
            } else {
                None
            };
            match why {
                Some(w) => c.1.refused.push(format!("centre {x},{y}: {w}")),
                None => got = (x, y),
            }
        }
        c.1.centre = got;
        c.1.centre_chosen = c.0.centre.is_some();
        got
    })
}

/// The chosen growth values (run 76 e) in place of the drawn `[a % 0x33, b % 0x29, centre value draw % 11]`.
fn chosen_growth(drawn: [i32; 3]) -> [i32; 3] {
    LAYOUT_EDIT.with(|c| {
        let mut c = c.borrow_mut();
        let mut got = drawn;
        for (i, max) in [50, 40, 10].into_iter().enumerate() {
            if let Some(v) = c.0.growth[i] {
                if (0..=max).contains(&v) {
                    got[i] = v;
                } else {
                    c.1.refused.push(format!("growth value {i} = {v}: outside 0..={max}"));
                }
            }
        }
        c.1.growth = got;
        c.1.growth_chosen = c.0.growth.iter().any(Option::is_some);
        got
    })
}

/// The chosen park blocks (run 76 e), laid as the border pass lays its parks (land value `rand() % 13 + 0x43`, type
/// 0 by `Block_set_type`, plan fixed), each on a block still unset and free in the plan; others are refused.
fn chosen_parks(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let parks = LAYOUT_EDIT.with(|c| c.borrow().0.parks.clone());
    for (k, &(x, y)) in parks.iter().enumerate() {
        let why = if x < 0 || y < 0 || x >= p.w || y >= p.h {
            Some("off the map".to_string())
        } else if parks[..k].contains(&(x, y)) {
            Some("chosen twice".to_string())
        } else if p.block(x, y).kind != UNSET {
            Some(format!("block taken (type {:#x})", p.block(x, y).kind))
        } else if p.plan[(x * p.plan_stride() + y) as usize].1 != 0xFF {
            Some("a growth seed's block".to_string())
        } else {
            None
        };
        if let Some(w) = why {
            LAYOUT_EDIT.with(|c| c.borrow_mut().1.refused.push(format!("park {x},{y}: {w}")));
            continue;
        }
        let v = (rng.next() % 13 + 0x43) as u8;
        p.blocks[(y * p.w + x) as usize].f68 = v;
        p.set(&mut *t, rng, x, y, 0);
        *p.plan_mut(x, y) = (v, 0xFE);
        LAYOUT_EDIT.with(|c| c.borrow_mut().1.parks.push((x, y)));
    }
}

static FIX_NC1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the NC1 fix (docs/BUGS.md): the civic distance tests of a new city see a refused civic building at its
/// block, not at its block position / 5.
pub fn set_fix_nc1(on: bool) {
    FIX_NC1.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Types of the six civic buildings of [`civic`], in placement order k = 0..5: municipal records (`0x553840(n)`,
/// economics group 6 = records 0x9C..0xA9) City Hall (n 0), Courthouse (1), F.B.I. Headquarters (3), Police
/// Headquarters (7), Hospital (5, 0x552FA0), Fire Department (4, 0x552DF0).
pub const CIVIC_TYPES: [u32; 6] = [0x2A, 0x33, 0x36, 0x2C, 0x2B, 0x2E];

/// Sets the land value of block (x, y) (`+0x68` and the plan, fixed) and its type.
fn place(p: &mut CityPlan, t: &mut dyn TileLayer, rng: &mut GameRng, x: i32, y: i32, v: u8, ty: u32) {
    *p.plan_mut(x, y) = (v, 0xFE);
    p.blocks[(y * p.w + x) as usize].f68 = v;
    p.set(t, rng, x, y, ty);
}

/// Step 8a (Economy_new lines 743–932): six civic buildings ([`CIVIC_TYPES`]) on the inner side of the inner tram
/// box (columns `c1 < x < c2`, rows `r1 < y < r2`). Per building a side `rand() & 3` different from the previous
/// draw (0 west column, 1 north row, 2 east column, 3 south row), then a position along it, redrawn while the
/// block is set — the try counter starts at k (sic) and gives up at 24 (the type is then refused by
/// `Block_set_type`, the land value still written). Land value `rand() % 9 + 0x42`.
///
/// A candidate closer than 3 blocks (Manhattan) to an earlier civic block is rejected: the test divides the stored
/// Pos slots by 5, and `Block_set_type` 0x545A40 has turned a built civic block's slot into its tile position
/// (`x·5 + 2`, `y·5 + 1`, then `Tile_anchor`), so the test sees plain blocks; a refused one keeps the raw block
/// position, seen as `/ 5` ([`CityPlan::civic_refused`]).
fn civic(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (c1, c2, r1, r2) = p.inner_box();
    let mut k = 0usize;
    let mut prev = -1;
    while k < 6 {
        let side = loop {
            let s = rng.next() & 3;
            if s != prev {
                break s;
            }
        };
        let mut tries = k as i32;
        let (x, y) = loop {
            let (x, y) = match side {
                0 => (c1 + 1, r1 + 1 + rng.next() % (r2 - r1 - 1)),
                1 => (c1 + 1 + rng.next() % (c2 - c1 - 1), r1 + 1),
                2 => (c2 - 1, r1 + 1 + rng.next() % (r2 - r1 - 1)),
                _ => (c1 + 1 + rng.next() % (c2 - c1 - 1), r2 - 1),
            };
            tries += 1;
            if p.block(x, y).kind == UNSET || tries >= 24 {
                break (x, y);
            }
        };
        let near = (0..k).any(|j| {
            let (sx, sy) = p.civic_cmp(j);
            (sy - y).abs() + (sx - x).abs() < 3
        });
        if !near {
            let v = (rng.next() % 9 + 0x42) as u8;
            p.civic_refused[k] = p.block(x, y).kind != UNSET;
            place(p, t, rng, x, y, v, CIVIC_TYPES[k]);
            p.civic[k] = (x, y);
            k += 1;
        }
        prev = side;
    }
}

/// The four corners of the outer tram box, in the order steps 8b–8d and 9a visit them: (c0, r0), (c3, r0),
/// (c3, r3), (c0, r3).
fn outer_corners(p: &CityPlan) -> [(i32, i32); 4] {
    let (c0, c3, r0, r3) = p.outer_box();
    [(c0, r0), (c3, r0), (c3, r3), (c0, r3)]
}

/// An offset of 1..=n either way: `d = rand() & (2n − 1)`, `d − (n − 1)` when ≥ 1, else `d − n`.
fn offset(rng: &mut GameRng, n: i32) -> i32 {
    let d = rng.next() & (2 * n - 1);
    if d - (n - 1) >= 1 {
        d - (n - 1)
    } else {
        d - n
    }
}

/// Steps 8b–8d and 9a: per corner of the outer tram box one block of type `ty` at a random free block offset by
/// `off` (draws dx then dy, redrawn while out of the map or set); land value `value(rng)`. Positions → `out`.
fn corner_blocks(
    p: &mut CityPlan,
    rng: &mut GameRng,
    t: &mut dyn TileLayer,
    ty: u32,
    off: &dyn Fn(&mut GameRng) -> (i32, i32),
    value: &dyn Fn(&mut GameRng) -> u8,
) -> [(i32, i32); 4] {
    let mut out = [(0, 0); 4];
    for (i, (cx, cy)) in outer_corners(p).into_iter().enumerate() {
        let (x, y) = loop {
            let (dx, dy) = off(rng);
            let (x, y) = (cx + dx, cy + dy);
            if x >= 0 && x < p.w && y >= 0 && y < p.h && p.block(x, y).kind == UNSET {
                break (x, y);
            }
        };
        let v = value(rng);
        place(p, t, rng, x, y, v, ty);
        out[i] = (x, y);
    }
    out
}

/// Step 8 (part, Economy_new lines 743–1088): the six civic buildings, then per outer corner a type-0x10 block
/// (±1, value `rand() % 11 + 0x91`), a type-4 block (±1..4, value `rand() % 11 + 0x46`) and a type-7 block (same).
pub fn step8(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    civic(p, rng, t);
    let pm1 = |rng: &mut GameRng| {
        let dx = if rng.next() & 1 == 0 { -1 } else { 1 };
        let dy = if rng.next() & 1 == 0 { -1 } else { 1 };
        (dx, dy)
    };
    p.blocks10 = corner_blocks(p, rng, t, 0x10, &pm1, &|rng| (rng.next() % 11 - 0x6F) as u8);
    let pm4 = |rng: &mut GameRng| {
        let dx = offset(rng, 4);
        (dx, offset(rng, 4))
    };
    let v46 = |rng: &mut GameRng| (rng.next() % 11 + 0x46) as u8;
    p.blocks4 = corner_blocks(p, rng, t, 4, &pm4, &v46);
    p.blocks7 = corner_blocks(p, rng, t, 7, &pm4, &v46);
    for k in 0..4 {
        let (x, y) = pick_lot(p, rng, t, k);
        let horizontal = matches!(p.block(x + 1, y).kind, 0x19..=0x21 | 0x3E..=0x43);
        let (dx, dy) = if horizontal { (1, 0) } else { (0, 1) };
        for i in 0..2 {
            let v = (rng.next() % 11 + 0x46) as u8;
            let (bx, by) = (x + dx * i, y + dy * i);
            *p.plan_mut(bx, by) = (v, 0xFE);
            p.blocks[(by * p.w + bx) as usize].f68 = v;
        }
        let (ty, u) = if horizontal {
            (0x46, 0)
        } else {
            let u = rng.next() & 1;
            (if u == 0 { 0x45 } else { 0x44 }, u)
        };
        // Block_set_type runs on the block stored at +0x2486 + 6k: (x + 1, y) horizontal, (x, y + u) vertical
        // (emulator: seeds 1 / 6)
        p.set(t, rng, x + dx, y + u, ty);
        p.blocks2486[k as usize] = (x + dx, y + u);
        // decorations: horizontal (x, y) then (x + 1, y); vertical (x, y + u) then (x, y + 1 − u) (disassembly
        // 0x5352C9 / 0x5353AF)
        if horizontal {
            t.call(rng, 0x548BB0, &[x, y]);
            t.call(rng, 0x548BB0, &[x + 1, y]);
        } else {
            t.call(rng, 0x548BB0, &[x, y + u]);
            t.call(rng, 0x548BB0, &[x, y + 1 - u]);
        }
        t.close_lot_streets(x, y, horizontal);
    }
}

/// `0x539F60(&x, &y, 0, 0, quadrant)` (`Economy_new_pick_lot`): a free 1 x 2 or 2 x 1 site in a quadrant of the
/// map (0 NW, 1 NE, 2 SW, 3 SE: x from `w/2 + 1` for 1 / 3, y from `h/2 + 1` for 2 / 3). Per try: `rand() & 1`
/// (0: 1 wide, 2 high), `x = x0 + rand() % (w/2 - width - 1)`, `y = y0 + rand() % (h/2 - height - 1)`; accepted
/// when every block is unset and it keeps off the river band (north quadrants: `y + height < river_top/5 - 1`,
/// south: `y > river_bottom/5 + 1`). Then per block (column-major) the street masks (0x54AE60, 0x554D50 with the low
/// nibble, 0x54A970, 0x553C70 with the high one: tile layer), `+0x68 = (rand() & 7) + 0x43` and `Block_set_type` by
/// the edge mask (0x3E / 0x3F horizontal, 0x40 / 0x41 vertical ...). After 1000 tries it gives up and returns the
/// last position without building, even when the 1000th try was free (decompile 0x53A0F0..: `tries < 1000` test
/// after the increment; never seen on the emulated maps).
fn pick_lot(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer, k: i32) -> (i32, i32) {
    let (w, h) = (p.w, p.h);
    let x0 = if k == 1 || k == 3 { (w >> 1) + 1 } else { 0 };
    let y0 = if k == 2 || k == 3 { (h >> 1) + 1 } else { 0 };
    let mut tries = 0;
    loop {
        let (cw, ch) = if rng.next() & 1 == 0 { (1, 2) } else { (2, 1) };
        let x = x0 + rng.next() % ((w >> 1) - cw - 1);
        let y = y0 + rng.next() % ((h >> 1) - ch - 1);
        let mut free = 0;
        for yy in y..y + ch {
            for xx in x..x + cw {
                if p.block(xx, yy).kind == UNSET {
                    free += 1;
                }
            }
        }
        let off_river = match k {
            0 | 1 => p.river_top / 5 - 1 > y + ch,
            _ => y > p.river_bottom / 5 + 1,
        };
        if !off_river {
            free = 0;
        }
        tries += 1;
        if free == cw * ch || tries > 999 {
            if tries < 1000 {
                build_lot(p, rng, t, x, y, cw, ch);
            }
            return (x, y);
        }
    }
}

/// The building half of [`pick_lot`]: the original's 2 x 2 cell array (index `col * 2 + row`, -1 = off the map or
/// set) and its edge-mask rules, kept literally (the flat neighbour offsets +-1 / +-3 mix rows and columns).
fn build_lot(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer, x: i32, y: i32, cw: i32, ch: i32) {
    let mut c = [0i32; 4];
    for col in 0..cw {
        for row in 0..ch {
            let (bx, by) = (x + col, y + row);
            let ok = bx >= 0 && by >= 0 && bx < p.w && by < p.h && p.block(bx, by).kind == UNSET;
            c[(row + col * 2) as usize] = if ok { 0 } else { -1 };
        }
    }
    for col in 0..cw {
        for row in 0..ch {
            let i = (col * 2 + row) as usize;
            if c[i] < 0 {
                continue;
            }
            let at = |c: &[i32; 4], d: i32| c[(i as i32 + d) as usize];
            let last = cw - 1;
            if col != 0 && row != 0 && at(&c, -3) < 0 {
                c[i] |= 0x10;
            }
            if col < last && row != 0 && at(&c, 1) < 0 {
                c[i] |= 0x80;
            }
            if col != 0 && row < ch - 1 && at(&c, -1) < 0 {
                c[i] |= 0x20;
            }
            if col < last && row < ch - 1 && at(&c, 3) < 0 {
                c[i] |= 0x40;
            }
            if col == 0 || at(&c, -2) < 0 {
                c[i] = c[i] & 0xCF | 2;
            }
            if (col < last && at(&c, 2) < 0) || cw - col == 1 {
                c[i] = c[i] & 0x3F | 8;
            }
            if row == 0 || at(&c, -1) < 0 {
                c[i] = c[i] & 0x6F | 1;
            }
            if (row < ch - 1 && at(&c, 1) < 0) || ch - row == 1 {
                c[i] = c[i] & 0x9F | 4;
            }
        }
    }
    for col in 0..cw {
        for row in 0..ch {
            let m = c[(col * 2 + row) as usize];
            if m < 0 {
                continue;
            }
            let (bx, by) = (x + col, y + row);
            // street / pavement rings and fences of the lot (tile layer)
            t.lot(rng, bx, by, m, false);
            let v = ((rng.next() & 7) + 0x43) as u8;
            p.blocks[(by * p.w + bx) as usize].f68 = v;
            let ty = match m & 0xF {
                0 | 0xF => 0x1A,
                1 => 0x21,
                2 => 0x19,
                3 => 0x1C,
                4 => 0x1D,
                5 => 0x42,
                6 => 0x1F,
                7 => 0x3E,
                8 => 0x20,
                9 => 0x1B,
                10 => 0x43,
                11 => 0x40,
                12 => 0x1E,
                13 => 0x3F,
                _ => 0x41,
            };
            p.set(t, rng, bx, by, ty);
        }
    }
}

/// The multi-block buildings of step 9: `0x553840(n)` argument and the type `Economy_new` then writes directly
/// (Employment Exchange, Museum, Public Baths, US Post).
pub const MULTI_BLOCKS: [(i32, u32); 4] = [(2, 0x2D), (6, 0x30), (9, 0x34), (0xC, 0x2F)];

/// One land-value growth seed of 0x5370B0 (table 0x7C52C0, at most 12; grown by 0x537170 / 0x5394A0):
/// block, value, then four parameters (globals 0x7C52E8..0x7C52F4, read by [`grow_seeds`] / [`build_grown`]): the
/// spread (cells to claim), the jitter percent (10), the minimum value (0x50 / 0x40) and the block type the grown
/// cells get (0xF businesses / 0xB industry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowthSeed {
    pub x: i32,
    pub y: i32,
    pub value: u8,
    pub params: [i32; 4],
}

/// `0x5370B0`: registers a growth seed (ignored past 12); a still-free plan cell gets the value and the seed index
/// as its "fixed" byte.
fn growth_seed(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer, x: i32, y: i32, value: u8, params: [i32; 4]) {
    t.call(rng, 0x5370B0, &[x, y, i32::from(value)]);
    if p.seeds.len() == p.seed_cap() {
        return;
    }
    let idx = p.seeds.len() as u8;
    let c = p.plan_mut(x, y);
    if c.1 == 0xFF {
        *c = (value, idx);
    }
    p.seeds.push(GrowthSeed { x, y, value, params });
}

/// Step 9 (Economy_new lines 1254-1757): four type-0x39 blocks at the outer corners (+-1..8), one type-0x38 block
/// anywhere in the outer tram box (plus an `Actor` 0x54 object on its tile: untraced draws), the four multi-block
/// buildings [`MULTI_BLOCKS`] in the inner box (at least 3 blocks from each other and from the civic buildings), then 11 growth seeds: the centre, the six landmarks, the four 0x10 blocks.
pub fn step9(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let pm8 = |rng: &mut GameRng| {
        let dx = offset(rng, 8);
        (dx, offset(rng, 8))
    };
    let v46 = |rng: &mut GameRng| (rng.next() % 11 + 0x46) as u8;
    p.blocks39 = corner_blocks(p, rng, t, 0x39, &pm8, &v46);
    let (c0, c3, r0, r3) = p.outer_box();
    let (c1, c2, r1, r2) = p.inner_box();
    let (x, y) = loop {
        let x = rng.next() % (c3 - c0 + 1) + c0;
        let y = rng.next() % (r3 - r0 + 1) + r0;
        if p.block(x, y).kind == UNSET {
            break (x, y);
        }
    };
    let v = v46(rng);
    place(p, t, rng, x, y, v, 0x38);
    p.block38 = (x, y);
    t.actor38(rng, x, y);
    for k in 0..4 {
        let (x, y) = loop {
            let x = rng.next() % (c2 - c1 + 1) + c1;
            let y = rng.next() % (r2 - r1 + 1) + r1;
            let near_civic = (0..6).any(|j| {
                let (sx, sy) = p.civic_cmp(j);
                (sx - x).abs() + (sy - y).abs() < 3
            });
            let near = p.multi[..k].iter().any(|&(mx, my)| (mx - x).abs() + (my - y).abs() < 3);
            if !near_civic && !near && p.block(x, y).kind == UNSET {
                break (x, y);
            }
        };
        let v = v46(rng);
        *p.plan_mut(x, y) = (v, 0xFE);
        let b = &mut p.blocks[(y * p.w + x) as usize];
        b.f68 = v;
        b.x = x as u8;
        b.y = y as u8;
        let (n, ty) = MULTI_BLOCKS[k];
        t.call(rng, 0x553840, &[x, y, n]);
        p.blocks[(y * p.w + x) as usize].kind = ty;
        p.multi[k] = (x, y);
    }
    let a = rng.next();
    let b = rng.next();
    let cv = rng.next() % 11;
    let [a, b, cv] = chosen_growth([a % 0x33, b % 0x29, cv]);
    let top = a + 200;
    let mid = a + 0x88 + b;
    let centre_spread = mid + (mid >> 3) * -6;
    let cv = (cv - 0x3D) as u8;
    // the spreads (cells a seed claims) of a Fan large city are [`large::SPREAD`] × the original's (1 otherwise)
    let k = if p.is_large() { large::SPREAD } else { 1 };
    growth_seed(p, rng, t, p.centre.0, p.centre.1, cv, [centre_spread * k, 10, 0x50, 0xF]);
    for j in 0..6 {
        let (x, y) = p.landmarks[j];
        let v = p.block(x, y).f68;
        growth_seed(p, rng, t, x, y, v, [(mid >> 3) * k, 10, 0x50, 0xF]);
    }
    let q = (top - mid) >> 2;
    for j in 0..3 {
        let (x, y) = p.blocks10[j];
        let v = p.block(x, y).f68;
        growth_seed(p, rng, t, x, y, v, [q * k, 10, 0x50, 0xF]);
    }
    let (x, y) = p.blocks10[3];
    let v = p.block(x, y).f68;
    growth_seed(p, rng, t, x, y, v, [(top + q * -3 - mid) * k, 10, 0x50, 0xF]);
    if p.is_large() {
        large::secondary_seeds(p, rng, t, centre_spread, mid);
    }
}

/// Step 10 (start, Economy_new lines 1758-1968): the docks. Start column: the railway's (else `rand() & 1` picks
/// outer tram column 0 or 3), start row: the river's row there (else `rand() & 1` picks inner tram row 1 or 2);
/// direction `rand() & 3`, sign `rand() & 1`, then a square spiral (at most 0x500 steps) to the first free plan
/// cell; with a river, one next to it (row +-1 of the river row or of row + step). Its plan value
/// `rand() % 11 + 0x91`; with a river the block becomes the docks: `0x552170(0x7C)`, type 9 (written directly),
/// tile `(x*5+2, y*5+2)`. Then a type-8 and a type-6 block within +-1..4 columns of it (next to the river if there
/// is one, else a random row between the inner tram rows), and the 12th growth seed at the docks.
/// Then [`grow_seeds`] 0x537170, [`build_grown`] 0x537D70, [`big_lots`] 0x5394A0, [`fill_houses`] and
/// 0x5382B0 (tile level, `TODO`).
pub fn step10(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (w, h) = (p.w, p.h);
    // outer avenue column 0 or the last; inner avenue row 1 or 2 (a large city: its inner box's)
    let (last, inner) = (p.tram_cols.len() - 1, p.inner_index());
    let mut x = if p.has_rail { p.rail_col } else { p.tram_cols[(rng.next() & 1) as usize * last] };
    let mut y = if p.has_river { i32::from(p.river[x as usize].row) } else { p.tram_rows[(rng.next() & 1) as usize + inner] };
    let (mut a, mut b) = match rng.next() & 3 {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        _ => (0, -1),
    };
    let sign = if rng.next() & 1 == 0 { 1 } else { -1 };
    let (mut len, mut cnt, mut half, mut iter) = (1, 0, 0, 0);
    loop {
        x += sign * a;
        y += sign * b;
        let mut found = false;
        if x >= 0 && x < w && y >= 0 && y < h && p.plan[(x * p.plan_stride() + y) as usize].1 == 0xFF {
            found = true;
            if p.has_river {
                let c = p.river[x as usize];
                let (d1, d2) = (i32::from(c.row) - y, i32::from(c.step) + i32::from(c.row) - y);
                found = d1.abs() == 1 || d2.abs() == 1;
            }
        }
        cnt += 1;
        if cnt == len {
            cnt = 0;
            if half != 0 {
                len += 1;
            }
            half = 1 - half;
            if a == 0 {
                a = if b < 1 { 1 } else { -1 };
                b = 0;
            } else {
                b = if a < 1 { -1 } else { 1 };
                a = 0;
            }
        }
        if found {
            break;
        }
        iter += 1;
        if iter >= 0x500 {
            break;
        }
    }
    p.docks = (x, y);
    let v = (rng.next() % 11 - 0x6F) as u8;
    p.plan_mut(x, y).0 = v;
    if p.has_river {
        p.plan_mut(x, y).1 = 0xFE;
        let bl = &mut p.blocks[(y * w + x) as usize];
        bl.f68 = v;
        bl.x = x as u8;
        bl.y = y as u8;
        // 0x552170 returns at once (no tiles, no draws) unless the block is still unset (`+0x64` = 0x3A, the head of
        // 0x552170): the spiral ends on a free plan cell, so only a spiral that ran out (0x500 steps) can miss it
        if p.blocks[(y * w + x) as usize].kind == UNSET {
            t.call(rng, 0x552170, &[x, y, 0x7C]);
        }
        p.blocks[(y * w + x) as usize].kind = 9;
    } else {
        // no river: the docks record 0x7C gets cc, +0x5C, cc max and supply 0 (so no industry block picks it)
        t.no_docks();
    }
    for ty in [8, 6] {
        let (bx, by) = loop {
            let d = rng.next() & 7;
            let bx = if d < 4 { d - 4 } else { d - 3 } + x;
            let by;
            if bx < 0 || bx >= w || !p.has_river {
                let (_, _, r1, r2) = p.inner_box();
                by = r1 + rng.next() % (r2 - r1 + 1);
            } else {
                let r = i32::from(p.river[bx as usize].row);
                if p.block(bx, r - 1).kind == UNSET {
                    break (bx, r - 1);
                }
                by = r + 1;
                if p.block(bx, by).kind == UNSET {
                    break (bx, by);
                }
            }
            if bx >= 0 && bx < w && p.block(bx, by).kind == UNSET {
                break (bx, by);
            }
        };
        let v = (rng.next() % 11 + 0x46) as u8;
        place(p, t, rng, bx, by, v, ty);
        if ty == 8 {
            p.block8 = (bx, by);
        } else {
            p.block6 = (bx, by);
        }
    }
    let r = rng.next();
    let v = p.plan[(x * p.plan_stride() + y) as usize].0;
    let k = if p.is_large() { large::SPREAD } else { 1 };
    growth_seed(p, rng, t, x, y, v, [(r % 10 + 0x2E) * k, 10, 0x40, 0xB]);
    chosen_parks(p, rng, t);
    grow_seeds(p, rng);
    build_grown(p, rng, t);
    big_lots(p, rng, t);
    fill_houses(p, rng, t);
    // 0x72E160: UI message pump (no game effect); 0x5382B0: tile-level finishing.
    t.finish(rng, p);
}

/// `0x537D70` (`Economy_new_build_grown`): square rings r = 0, 1, … around the centre until a ring lies wholly off
/// the map; per ring and i = 0..=r the cells (x−r, y−i), (x−r, y+i) [left column], (x+r, y+i), (x+r, y−i) [right,
/// r ≠ 0], (x+i, y−r), (x−i, y−r) [top, i ≠ r], (x−i, y+r), (x+i, y+r) [bottom, i ≠ r]; every cell owned by a growth
/// seed (plan "fixed" byte < 0xFE = the seed index) gets `+0x68` = its plan value and `Block_set_type(seed type)`
/// (the seed's last parameter: 0xF, 0xB for the docks). Cells on the axes come twice (the original calls
/// `Block_set_type` again; refused then). No draws of its own.
fn build_grown(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (cx, cy) = p.centre;
    let (w, h) = (p.w, p.h);
    let mut one = |p: &mut CityPlan, rng: &mut GameRng, x: i32, y: i32| {
        if x < 0 || x >= w || y < 0 || y >= h {
            return;
        }
        let (v, owner) = p.plan[(x * p.plan_stride() + y) as usize];
        if owner >= 0xFE {
            return;
        }
        let ty = p.seeds[owner as usize].params[3] as u32;
        let b = &mut p.blocks[(y * w + x) as usize];
        b.f68 = v;
        p.set(t, rng, x, y, ty);
    };
    let mut r = 0;
    loop {
        if cx - r < 0 && cx + r >= w && cy - r < 0 && cy + r >= h {
            break;
        }
        for i in 0..=r {
            if cx - r >= 0 && cx - r < w {
                one(p, rng, cx - r, cy - i);
                one(p, rng, cx - r, cy + i);
            }
            if cx + r >= 0 && cx + r < w && r != 0 {
                one(p, rng, cx + r, cy + i);
                one(p, rng, cx + r, cy - i);
            }
            if cy - r >= 0 && cy - r < h && i != r {
                one(p, rng, cx + i, cy - r);
                one(p, rng, cx - i, cy - r);
            }
            if cy + r >= 0 && cy + r < h && i != r {
                one(p, rng, cx - i, cy + r);
                one(p, rng, cx + i, cy + r);
            }
        }
        r += 1;
    }
}

/// The lot type of an edge mask (low nibble) in [`build_lot`] / [`big_lots`].
fn lot_type(m: i32) -> u32 {
    match m & 0xF {
        0 | 0xF => 0x1A,
        1 => 0x21,
        2 => 0x19,
        3 => 0x1C,
        4 => 0x1D,
        5 => 0x42,
        6 => 0x1F,
        7 => 0x3E,
        8 => 0x20,
        9 => 0x1B,
        10 => 0x43,
        11 => 0x40,
        12 => 0x1E,
        13 => 0x3F,
        _ => 0x41,
    }
}

/// `0x5394A0(0, 0, w − 1, h − 1)` (`Economy_new_big_lots`): one lot of 2..4 × 2..3 blocks per quadrant (0 NW, 1 NE,
/// 2 SW, 3 SE). Per try: width `rand() % 3 + 2`, height `(rand() & 1) + 2`, `x = x0 + rand() % (w/2 − width − 1)`,
/// `y = y0 + rand() % (h/2 − height − 1)`, accepted when all blocks are unset and off the river band (as
/// [`pick_lot`]); none after 1000 tries. Edge masks as [`build_lot`] on a proper 4 × 4 grid; per block (column-major)
/// the tile builders (untraced draws), `+0x68 = (rand() & 7) + 0x43`, `Block_set_type(lot type)`; then per block a
/// decoration value (`rand() % 25 + 0x32` inside, `rand() % 15 + 0x23` on the edge) for 0x5487C0 (tile layer); then
/// `rand() & 3` (1 → 2) fence pieces per inner block border, top and bottom rows (width − 1 draws each), left and
/// right columns (height − 1 each).
fn big_lots(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (w, h) = (p.w, p.h);
    for k in 0..4 {
        let x0 = if k == 1 || k == 3 { (w >> 1) + 1 } else { 0 };
        let y0 = if k == 2 || k == 3 { (h >> 1) + 1 } else { 0 };
        let mut tries = 0;
        let (x, y, cw, ch) = loop {
            let cw = rng.next() % 3 + 2;
            let ch = (rng.next() & 1) + 2;
            let x = x0 + rng.next() % ((w >> 1) - cw - 1);
            let y = rng.next() % ((h >> 1) - ch - 1) + y0;
            let mut free = 0;
            for yy in y..y + ch {
                for xx in x..x + cw {
                    if p.block(xx, yy).kind == UNSET {
                        free += 1;
                    }
                }
            }
            let off_river = match k {
                0 | 1 => p.river_top / 5 - 1 > y + ch,
                _ => y > p.river_bottom / 5 + 1,
            };
            if !off_river {
                free = 0;
            }
            tries += 1;
            if free == cw * ch || tries >= 1000 {
                break (x, y, cw, ch);
            }
        };
        if tries >= 1000 {
            continue;
        }
        let mut c = [0i32; 16];
        for col in 0..cw {
            for row in 0..ch {
                let (bx, by) = (x + col, y + row);
                let ok = bx >= 0 && by >= 0 && bx < w && by < h && p.block(bx, by).kind == UNSET;
                c[(row + col * 4) as usize] = if ok { 0 } else { -1 };
            }
        }
        for col in 0..cw {
            for row in 0..ch {
                let i = (col * 4 + row) as usize;
                if c[i] < 0 {
                    continue;
                }
                let at = |c: &[i32; 16], d: i32| c[(i as i32 + d) as usize];
                let last = cw - 1;
                if col != 0 && row != 0 && at(&c, -5) < 0 {
                    c[i] |= 0x10;
                }
                if col < last && row != 0 && at(&c, 3) < 0 {
                    c[i] |= 0x80;
                }
                if col != 0 && row < ch - 1 && at(&c, -3) < 0 {
                    c[i] |= 0x20;
                }
                if col < last && row < ch - 1 && at(&c, 5) < 0 {
                    c[i] |= 0x40;
                }
                if col == 0 || at(&c, -4) < 0 {
                    c[i] = c[i] & 0xCF | 2;
                }
                if (col < last && at(&c, 4) < 0) || cw - col == 1 {
                    c[i] = c[i] & 0x3F | 8;
                }
                if row == 0 || at(&c, -1) < 0 {
                    c[i] = c[i] & 0x6F | 1;
                }
                if (row < ch - 1 && at(&c, 1) < 0) || ch - row == 1 {
                    c[i] = c[i] & 0x9F | 4;
                }
            }
        }
        for col in 0..cw {
            for row in 0..ch {
                let m = c[(col * 4 + row) as usize];
                if m < 0 {
                    continue;
                }
                let (bx, by) = (x + col, y + row);
                t.lot(rng, bx, by, m, true);
                let v = ((rng.next() & 7) + 0x43) as u8;
                p.blocks[(by * w + bx) as usize].f68 = v;
                p.set(t, rng, bx, by, lot_type(m));
            }
        }
        for col in 0..cw {
            for row in 0..ch {
                let m = c[(col * 4 + row) as usize];
                if m < 0 {
                    continue;
                }
                let d = if m == 0 { rng.next() % 25 + 0x32 } else { rng.next() % 15 + 0x23 };
                t.decorate(rng, x + col, y + row, d, p.block(x + col, y + row).kind);
            }
        }
        t.fences(rng, x, y, cw, ch);
    }
}

/// Economy_new lines 1972–2040: every block still free in the plan (fixed byte 0xFF), row by row, becomes type 2;
/// its land value is the mean over the in-map 5 × 5 neighbourhood (without itself) of `rand() % 5 + 0x26` (type
/// 0xB), `rand() % 9 + 0x4C` (river 0x13–0x18) or `rand() % 7 + 0x39` (others), drawn neighbour by neighbour (rows
/// outer). Below 0x43 `+0x68` = mean before `Block_set_type(2)`; else `+0x68` = 0x42 for the call (houses, not small
/// lots) and the mean afterwards.
fn fill_houses(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (w, h) = (p.w, p.h);
    for y in 0..h {
        for x in 0..w {
            if p.plan[(x * p.plan_stride() + y) as usize].1 != 0xFF {
                continue;
            }
            let (mut sum, mut n) = (0, 0);
            for ny in y - 2..=y + 2 {
                if ny < 0 || ny >= h {
                    continue;
                }
                for nx in x - 2..=x + 2 {
                    if nx < 0 || nx >= w || (nx == x && ny == y) {
                        continue;
                    }
                    sum += match p.block(nx, ny).kind {
                        0xB => rng.next() % 5 + 0x26,
                        0x13..=0x18 => rng.next() % 9 + 0x4C,
                        _ => rng.next() % 7 + 0x39,
                    };
                    n += 1;
                }
            }
            if n == 0 {
                continue;
            }
            let mean = sum / n;
            let i = (y * w + x) as usize;
            if mean < 0x43 {
                p.blocks[i].f68 = mean as u8;
                p.set(t, rng, x, y, 2);
            } else {
                p.blocks[i].f68 = 0x42;
                p.set(t, rng, x, y, 2);
                p.blocks[i].f68 = mean as u8;
            }
        }
    }
}

/// `0x537170` (`Economy_new_grow_seeds`), first part: rounds over the growth seeds until none is active. A seed
/// with fewer claimed cells than its spread (`params[0]`) walks the midpoint circle of its radius (from 1): first
/// the rows `cy ∓ a` with columns `cx ∓ i` (i = 0..=b), then — after the midpoint step — the rows `cy ∓ b` with
/// columns `cx ∓ j` (j = 0..=a). Per column pair: value `v = (int)(seed value · √0.5 ^ (int)√d²)` (d² = i² + a² in
/// the first half; in the second the original squares `j − cx` instead of j: **quirk**, kept), at least `params[2]`,
/// jitter `v − m/2 + rand() % m` with `m = params[1]·v/100 + 1`, clamped to `params[2]..=255`. Each of the four
/// cells (row 1 col 1, row 1 col 2, row 2 col 1, row 2 col 2) is claimed when free (0xFF), or taken from another seed
/// whose value there is lower — for the first two cells the "other seed" test reads the owner of the **mirror** cell
/// in the other row (quirk, kept). A seed whose whole circle claimed nothing grows its radius.
/// Second part: from the middle outwards in steps of 2, four mirrored 4 × 4 windows each shuffle their cells that are
/// not fixed and worth < 0x78 (`rand() % n` picks, the rest shifts down).
fn grow_seeds(p: &mut CityPlan, rng: &mut GameRng) {
    let (w, h) = (p.w, p.h);
    let n = p.seeds.len();
    // per seed: radius [0], a [1], b [2], [3], [4], err [5], claimed [6]
    let mut st: Vec<[i32; 7]> = (0..n).map(|_| [1, 0, 1, 1, 1, 0, 0]).collect();
    let half = 0.5f64.sqrt();
    loop {
        let mut active = false;
        for s in 0..n {
            let sd = p.seeds[s];
            let (cx, cy, max, pct, min) = (sd.x, sd.y, sd.params[0], sd.params[1], sd.params[2]);
            if st[s][6] >= max {
                continue;
            }
            active = true;
            let mut quiet = true;
            st[s][1] = 0;
            st[s][3] = 1;
            st[s][5] = 0;
            st[s][2] = st[s][0];
            st[s][4] = st[s][0] * 2 - 1;
            // One column pair: rows r1 / r2 (r1 = the "near" row of the mirror quirk), columns c1 / c2.
            let cells = |p: &mut CityPlan, rng: &mut GameRng, st: &mut Vec<[i32; 7]>, quiet: &mut bool, r1: i32, r2: i32, c1: i32, c2: i32, d2: i32| {
                let k = (f64::from(d2)).sqrt() as i32;
                let mut f = 1.0f64;
                for _ in 0..k {
                    f = half * f;
                }
                let mut v = (f64::from(sd.value) * f) as i32;
                if v < min {
                    v = min;
                }
                let m = pct * v / 100 + 1;
                v = v - (m >> 1) + rng.next() % m;
                if v < min {
                    v = min;
                }
                if v > 0xFF {
                    v = 0xFF;
                }
                let me = s as u8;
                let claim = |p: &mut CityPlan, st: &mut Vec<[i32; 7]>, quiet: &mut bool, col: i32, row: i32, mirror: Option<i32>| {
                    let i = (col * p.plan_stride() + row) as usize;
                    let (val, owner) = p.plan[i];
                    if owner == 0xFE {
                        return;
                    }
                    if owner != 0xFF {
                        let other = match mirror {
                            Some(mr) => p.plan[(col * p.plan_stride() + mr) as usize].1,
                            None => owner,
                        };
                        if other == me || i32::from(val) >= v {
                            return;
                        }
                        st[owner as usize][6] -= 1;
                    }
                    *quiet = false;
                    p.plan[i] = (v as u8, me);
                    st[s][6] += 1;
                };
                if r1 >= 0 && r1 < h {
                    if c1 >= 0 {
                        claim(p, st, quiet, c1, r1, Some(r2));
                    }
                    if c2 != c1 && c2 < w && st[s][6] < max {
                        claim(p, st, quiet, c2, r1, Some(r2));
                    }
                }
                if r2 != r1 && r2 >= 0 && r2 < h && st[s][6] < max {
                    if c1 >= 0 {
                        claim(p, st, quiet, c1, r2, None);
                    }
                    if c2 != c1 && c2 < w && st[s][6] < max {
                        claim(p, st, quiet, c2, r2, None);
                    }
                }
            };
            loop {
                let a = st[s][1];
                let (r1, r2) = (cy - a, cy + a);
                for i in 0..=st[s][2] {
                    let (c1, c2) = (cx - i, cx + i);
                    if c1 < w && c2 >= 0 && st[s][6] < max && ((r1 >= 0 && r1 < h) || (r2 >= 0 && r2 < h)) {
                        cells(p, rng, &mut st, &mut quiet, r1, r2, c1, c2, i * i + a * a);
                    }
                }
                let a = st[s][1] + 1;
                let e = st[s][5] + st[s][3];
                st[s][1] = a;
                st[s][5] = e;
                st[s][3] += 2;
                let q = st[s][4];
                let b = st[s][2];
                if q < e * 2 && a < b {
                    st[s][5] = e - q;
                    st[s][4] = q - 2;
                    let (r1, r2) = (cy - b, cy + b);
                    for j in 0..=a {
                        let (c1, c2) = (cx - j, cx + j);
                        if c1 < w && c2 >= 0 && st[s][6] < max && ((r1 >= 0 && r1 < h) || (r2 >= 0 && r2 < h)) {
                            cells(p, rng, &mut st, &mut quiet, r1, r2, c1, c2, (j - cx) * (j - cx) + b * b);
                        }
                    }
                    st[s][2] -= 1;
                }
                if st[s][1] > st[s][2] {
                    break;
                }
            }
            if quiet {
                st[s][0] += 1;
            }
        }
        if !active {
            break;
        }
    }
    let mut r = (h >> 1) - 1;
    while r >= 2 {
        let mut c = (w >> 1) - 1;
        while c > 1 {
            for q in 0..4 {
                let (row, col) = match q {
                    0 => (r, c),
                    1 => (r, w - c - 2),
                    2 => (h - r - 2, w - c - 2),
                    _ => (h - r - 2, c),
                };
                let pick = |cell: (u8, u8)| cell.1 != 0xFE && cell.0 < 0x78;
                let mut list = Vec::with_capacity(16);
                for dr in 0..4 {
                    for dc in 0..4 {
                        let cell = p.plan[((col + dc) * p.plan_stride() + row + dr) as usize];
                        if pick(cell) {
                            list.push(cell);
                        }
                    }
                }
                let mut out = Vec::with_capacity(list.len());
                while !list.is_empty() {
                    let k = (rng.next() % list.len() as i32) as usize;
                    out.push(list.remove(k));
                }
                let mut it = out.into_iter();
                for dr in 0..4 {
                    for dc in 0..4 {
                        let i = ((col + dc) * p.plan_stride() + row + dr) as usize;
                        if pick(p.plan[i]) {
                            p.plan[i] = it.next().unwrap();
                        }
                    }
                }
            }
            c -= 2;
        }
        r -= 2;
    }
}

/// River phase (0x5330C0, after `rand() % 20`): runs of straight river blocks (type 0x14) of `(rand() & 3) + 5 − 1`
/// blocks while fewer than 5 columns since the last bend, then a bend draw `rand() & 7`: 0–2 up (0x16 [+ 0x13 for
/// 0] + 0x18) while the row is > 15, 5–7 down (0x15 [+ 0x13 for 7] + 0x17) while < 20, 3–4 one straight block.
fn river(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    river_with(p, rng, t, RiverBand::ORIGINAL);
}

/// The river's draw window in block rows: start row `start_row + (draw & start_mask)`, bends up while the row is
/// above `lo`, down while below `hi`. The original's 16 + (0..3), 15, 20; a Fan large city's are scaled by the map
/// height ([`large`], run 82 c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiverBand {
    pub start_row: i32,
    pub start_mask: i32,
    pub lo: i32,
    pub hi: i32,
}

impl RiverBand {
    pub const ORIGINAL: RiverBand = RiverBand { start_row: 0x10, start_mask: 3, lo: 15, hi: 20 };
}

/// [`river`] in the band `band` (the original's code with its numbers named).
fn river_with(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer, band: RiverBand) {
    let w = p.w;
    p.river_bottom = 0;
    // the minimum's start: the original's 0x28 rows (above every river row of a city up to 40 rows), a taller Fan
    // large city's own rows
    p.river_top = 0x28.max(p.h);
    if !p.has_river {
        for c in p.river.iter_mut() {
            *c = RiverColumn { diagonal: false, row: p.h as u8, step: 0 };
        }
        p.river_row = p.h;
        // the original's bytes `h·5` and `h + 4` (not `h·5 + 4`), unwrapped
        p.river_top = p.h * 5;
        p.river_bottom = p.h + 4;
        return;
    }
    p.river_row = river_draw(rng, band.start_mask) + band.start_row;
    let mut seg = 0;
    let mut x = 0i32;
    let widen = |p: &mut CityPlan, v: i32| {
        if v < p.river_top {
            p.river_top = v;
        }
        if p.river_bottom < v {
            p.river_bottom = v;
        }
    };
    loop {
        let run = river_draw(rng, 3) + 5;
        if seg < 5 {
            let row = p.river_row;
            widen(p, row);
            let mut left = run;
            loop {
                let y = p.river_row;
                p.set(t, rng, x, y, 0x14);
                p.river[x as usize] = RiverColumn { diagonal: false, row: y as u8, step: 0 };
                x += 1;
                left -= 1;
                if w <= x || left <= 1 {
                    break;
                }
            }
        }
        if x < w - 2 {
            seg += run;
            let bend = river_draw(rng, 7);
            {
                let c = &mut p.river[x as usize];
                c.row = p.river_row as u8;
                c.step = 0;
            }
            let applied = match bend {
                0..=2 if p.river_row > band.lo => {
                    p.set(t, rng, x, p.river_row, 0x16);
                    p.river_row -= 1;
                    p.river[x as usize].step -= 1;
                    p.river[x as usize].diagonal = true;
                    if bend == 0 && p.river_row > band.lo {
                        p.set(t, rng, x, p.river_row, 0x13);
                        p.river_row -= 1;
                        p.river[x as usize].step -= 1;
                    }
                    p.set(t, rng, x, p.river_row, 0x18);
                    seg = 0;
                    true
                }
                5..=7 if p.river_row < band.hi => {
                    p.set(t, rng, x, p.river_row, 0x15);
                    p.river_row += 1;
                    p.river[x as usize].step += 1;
                    p.river[x as usize].diagonal = true;
                    if bend == 7 && p.river_row < band.hi {
                        p.set(t, rng, x, p.river_row, 0x13);
                        p.river_row += 1;
                        p.river[x as usize].step += 1;
                    }
                    p.set(t, rng, x, p.river_row, 0x17);
                    seg = 0;
                    true
                }
                0..=2 | 5..=7 => false,
                _ => {
                    p.set(t, rng, x, p.river_row, 0x14);
                    p.river[x as usize].step = 0;
                    p.river[x as usize].diagonal = false;
                    true
                }
            };
            if applied {
                let v = p.river_row + i32::from(p.river[x as usize].step);
                widen(p, v);
                x += 1;
            }
        } else {
            seg = 0;
        }
        if x >= w {
            break;
        }
    }
    p.river_top *= 5;
    p.river_bottom = p.river_bottom * 5 + 4;
}

/// Railway phase: the column `w/2 + rand() % 6 + (−16 or 10)` (redrawn on a diagonal river column), the station
/// (type 0x26) at a free row `rand() % (h − 10) + 5` (at most `2·h` tries), the train, then type 0x27 on the rest
/// of the column with land value `rand() % 9 + 0x3E` (fixed in the plan).
fn rail(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (w, h) = (p.w, p.h);
    if !p.has_rail {
        p.rail_col = w;
        t.train(rng, Some(h >> 1));
        t.call(rng, 0x52B680, &[1]); // Train09_reenter(1)
        return;
    }
    p.rail_col = loop {
        let off = if rng.next() & 1 == 0 { -16 } else { 10 };
        let c = (w >> 1) + rng.next() % 6 + off;
        if !p.river[c as usize].diagonal {
            break c;
        }
    };
    if let Some(c) = chosen_rail_col(p) {
        p.rail_col = c;
    }
    let col = p.rail_col;
    let mut tries = 0;
    let mut row = 0;
    let mut found = false;
    while tries < h * 2 {
        row = rng.next() % (h - 10) + 5;
        found = p.block(col, row).kind == UNSET;
        tries += 1;
        if found {
            break;
        }
    }
    // a chosen station row replaces the found draw (as if the search had drawn it; after a failed search, at its
    // last try)
    if let Some(r) = chosen_station(p) {
        (row, found) = (r, true);
    }
    if found {
        p.set(t, rng, col, row, 0x26);
        p.station = Some((col, row));
    }
    t.train(rng, (h * 2 != tries).then_some(row));
    for y in 0..h {
        if p.block(col, y).kind != 0x26 {
            let v = (rng.next() % 9 + 0x3E) as u8;
            *p.plan_mut(col, y) = (v, 0xFE);
            p.blocks[(y * w + col) as usize].f68 = v;
            p.set(t, rng, col, y, 0x27);
        }
    }
    t.call(rng, 0x52B680, &[1]); // Train09_reenter(1), after the railway blocks
}

/// Border land values: every still-unset block of the outer ring (top and bottom row per column, then the left
/// and right column per inner row) and of the 2 × 2 corners inside it gets `+0x68 = rand() % 13 + 0x43`, type 0,
/// fixed in the plan; then every block that is not unset is marked fixed.
fn border(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (w, h) = (p.w, p.h);
    let mut one = |p: &mut CityPlan, rng: &mut GameRng, x: i32, y: i32| {
        if p.block(x, y).kind == UNSET {
            let v = (rng.next() % 13 + 0x43) as u8;
            p.blocks[(y * w + x) as usize].f68 = v;
            p.set(&mut *t, rng, x, y, 0);
            *p.plan_mut(x, y) = (v, 0xFE);
        }
    };
    for x in 0..w {
        one(p, rng, x, 0);
        one(p, rng, x, h - 1);
    }
    for y in 1..h - 1 {
        one(p, rng, 0, y);
        one(p, rng, w - 1, y);
    }
    for a in 0..2 {
        for b in 0..2 {
            one(p, rng, b + 1, a + 1);
            one(p, rng, w - b - 2, a + 1);
            one(p, rng, w - b - 2, h - a - 2);
            one(p, rng, b + 1, h - a - 2);
        }
    }
    for x in 0..w {
        for y in 0..h {
            if p.block(x, y).kind != UNSET {
                p.plan_mut(x, y).1 = 0xFE;
            }
        }
    }
}

/// City centre: a free block near the middle of the inner tram avenues (`(c1 + c2) / 2 + rand() % 5 − 2`,
/// `(r1 + r2) / 2 + rand() % 5 − 2`), land value `rand() % 11 + 195`, type 0x32.
fn centre(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (cx, cy) = loop {
        let (c1, c2, r1, r2) = p.inner_box();
        let cx = ((c1 + c2) >> 1) + rng.next() % 5 - 2;
        let cy = ((r2 + r1) >> 1) + rng.next() % 5 - 2;
        if p.block(cx, cy).kind == UNSET {
            break (cx, cy);
        }
    };
    let (cx, cy) = chosen_centre(p, (cx, cy));
    p.centre = (cx, cy);
    let v = (rng.next() % 11 - 0x3D) as u8;
    *p.plan_mut(cx, cy) = (v, 0xFE);
    p.blocks[(cy * p.w + cx) as usize].f68 = v;
    p.set(t, rng, cx, cy, 0x32);
}

/// Six type-0x31 blocks around the centre (Economy_new lines 680–742): for k = 0..5, quadrant `k & 3` (0: −dx,
/// −dy; 1: +dx, −dy; 2: −dx, +dy; 3: +dx, +dy), `dx = (rand() & 3) + 2`, `dy = (rand() & 3) + 2`, redrawn until the
/// block is unset; land value `rand() % 11 + 195` (plan fixed), type 0x31.
///
/// Original quirk (kept): the "at least 3 blocks from the earlier ones" test compares the **stale** slot k (still
/// the `Pos_ctor` value (−1, −1)) with slots 0..k−1 instead of the candidate, so it never rejects; the loop always
/// places six blocks (a rejection would redraw without a new quadrant draw — unreachable).
fn landmarks(p: &mut CityPlan, rng: &mut GameRng, t: &mut dyn TileLayer) {
    let (cx, cy) = p.centre;
    let mut k = 0usize;
    while k < 6 {
        let q = k & 3;
        let (x, y) = loop {
            let mut dx = (rng.next() & 3) + 2;
            let mut dy = (rng.next() & 3) + 2;
            match q {
                0 => {
                    dx = -dx;
                    dy = -dy;
                }
                1 => dy = -dy,
                2 => dx = -dx,
                _ => {}
            }
            let (x, y) = (cx + dx, cy + dy);
            if p.block(x, y).kind == UNSET {
                break (x, y);
            }
        };
        let stale = p.landmarks[k];
        let near = p.landmarks[..k].iter().any(|&(lx, ly)| (stale.0 - lx).abs() + (stale.1 - ly).abs() < 3);
        if near {
            continue;
        }
        let v = (rng.next() % 11 - 0x3D) as u8;
        *p.plan_mut(x, y) = (v, 0xFE);
        p.blocks[(y * p.w + x) as usize].f68 = v;
        p.set(t, rng, x, y, 0x31);
        p.landmarks[k] = (x, y);
        k += 1;
    }
}

/// `0x53A520`: the 64 trams (8 per avenue), no draws. First the horizontal avenues (row `r = tram_rows[i]`, line objects 4–7 at
/// game `+0x2E0 + 0x44·(4+i)`), 4 trams eastbound (waypoint tile `(w·5, r·5+2)`, sub (0x30, 0x48), dx = 1) then 4
/// westbound (`(−1, r·5+2)`, sub (0x30, 0x18), dx = −1), placed at tile x = `w/2 + k·w`; then the vertical avenues
/// (column `c = tram_cols[i]`, line objects 0–3): 4 southbound (`(c·5+2, h·5)`, sub (0x18, 0x30), dy = 1), 4
/// northbound (`(c·5+2, −1)`, sub (0x48, 0x30), dy = −1) at tile y = `h/2 + k·h`. The tram's `+0x184` byte = `i`.
pub fn tram_starts(w: i32, h: i32, rows: [i32; 4], cols: [i32; 4]) -> Vec<TramStart> {
    let mut out = Vec::with_capacity(64);
    for (line, &r) in rows.iter().enumerate() {
        for k in 0..4 {
            out.push(TramStart { line: line as u8, along: (w >> 1) + k * w, waypoint: (w * 5, r * 5 + 2), sub: (0x30, 0x48), dir: (1, 0) });
        }
        for k in 0..4 {
            out.push(TramStart { line: line as u8, along: (w >> 1) + k * w, waypoint: (-1, r * 5 + 2), sub: (0x30, 0x18), dir: (-1, 0) });
        }
    }
    for (line, &c) in cols.iter().enumerate() {
        for k in 0..4 {
            out.push(TramStart { line: line as u8, along: (h >> 1) + k * h, waypoint: (c * 5 + 2, h * 5), sub: (0x18, 0x30), dir: (0, 1) });
        }
        for k in 0..4 {
            out.push(TramStart { line: line as u8, along: (h >> 1) + k * h, waypoint: (c * 5 + 2, -1), sub: (0x48, 0x30), dir: (0, -1) });
        }
    }
    out
}

/// One tram of [`tram_starts`]: `+0x184` = line, placed by virtual `+0x30` at `along` on its avenue, heading to
/// `waypoint` (tile) / `sub` (sub-tile), speed `0x10000` in `+0x64` (dx) or `+0x68` (dy), `+0x6C`/`+0x70` = dir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TramStart {
    pub line: u8,
    pub along: i32,
    pub waypoint: (i32, i32),
    pub sub: (u8, u8),
    pub dir: (i8, i8),
}

/// `0x53B0A0(150)`: the number of start vehicles — blocks of the building types listed there, divided by 5, at
/// most 150. Each then draws `rand() & 1` (0 → truck 0x0C, else car 0x0D with `rand() % 10 == 0` → model 1;
/// plus the draws of `Pos_random_vehicle_destination`, `TODO`).
pub fn start_vehicle_count(p: &CityPlan) -> i32 {
    let n = p.blocks.iter().filter(|b| matches!(b.kind, 1..=4 | 6..=0x12 | 0x27 | 0x2A..=0x39)).count() as i32;
    (n / 5).min(150)
}

/// `0x6566A0` (HQ placement) end: attitude of every building's controller towards the new gang by the distance
/// band `Pos_distance / 0x1E0` to the HQ: `(rand() % m, base)`; virtual `+0x68(gang, rand() % m)` then
/// `Actor_set_gang_attr2(gang, hostility + base)`. Bands ≥ 11 call virtual `+0x6C(gang, 2·band)` instead.
pub fn hq_band(band: i32) -> Option<(i32, i32)> {
    Some(match band {
        0 => (50, 100),
        1 => (60, 90),
        2 => (70, 90),
        3 => (80, 80),
        4 => (90, 80),
        5 | 6 => (100, 70),
        7 | 8 => (110, 60),
        9 | 10 => (120, 50),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Block_ctor` 0x545890 in the emulator (EmuCall, 2026-10-28, block at 0x20000000): seed 1 → `+0x69` = 1, seed
    /// after 2745024; 0x12345678 → after 0xB3E8_A85B (−1276544165); 0xDEADBEEF → after 0xC7A1_4BF6 (−945693194);
    /// `+0x64` = 0x3A, `+0x68` = 1, `+0x79` = 0x02020202, the rest 0.
    #[test]
    fn block_ctor_golden() {
        for (seed, after) in [(1u32, 2_745_024u32), (0x1234_5678, -1_276_544_165i32 as u32), (0xDEAD_BEEF, -945_693_194i32 as u32)] {
            let mut rng = GameRng::new(seed);
            let mut peek = GameRng::new(seed);
            let b = block_ctor(&mut rng);
            assert_eq!(rng.seed, after);
            assert_eq!(b, BlockPlan { kind: 0x3A, f68: 1, f69: (peek.next() & 3) as u8, x: 0, y: 0 });
        }
        // The emulator gave +0x69 = 1 for all three seeds.
        for seed in [1u32, 0x1234_5678, 0xDEAD_BEEF] {
            assert_eq!(block_ctor(&mut GameRng::new(seed)).f69, 1);
        }
    }

    #[test]
    fn start_values_fixed() {
        let mut s = Setup::default();
        s.0[5] = 0x0201;
        let v = start_values(&s);
        assert_eq!((v.g_86e8, v.g_86e4, v.g_7c4754, v.g_7c4750, v.economy_a04), (12_000, 720_000, 500, 24, Some(100)));
        assert_eq!(s.f_25bd(), 2);
        assert_eq!((s.f_25c4(), s.f_25c8()), (2, 1));
    }

    #[test]
    fn set_type_transitions() {
        assert_eq!(set_type_result(0x23, 0x22), Some(0x24));
        assert_eq!(set_type_result(0x14, 0x23), Some(0x25));
        assert_eq!(set_type_result(0x14, 0x27), Some(0x28));
        assert_eq!(set_type_result(0x27, 0x22), Some(0x29));
        assert_eq!(set_type_result(0x14, 0), None);
        assert_eq!(set_type_result(UNSET, 0), Some(0));
    }

    /// Block-level layout invariants on many seeds (no tile layer, so not the original sequence).
    #[test]
    fn layout_invariants() {
        for seed in 0..200u32 {
            let mut rng = GameRng::new(seed.wrapping_mul(7919));
            let mut p = create_blocks(40, 32, &mut rng);
            layout(&mut p, &mut rng, &mut NoTiles);
            if p.has_river {
                for c in &p.river {
                    assert!((14..=21).contains(&c.row), "seed {seed}: river row {}", c.row);
                }
                assert!(p.river_top <= p.river_bottom);
            }
            if p.has_rail {
                assert!((4..=9).contains(&p.rail_col) || (30..=35).contains(&p.rail_col));
                if let Some((x, y)) = p.station {
                    assert_eq!(p.block(x, y).kind, 0x26);
                }
            } else {
                assert_eq!(p.rail_col, 40);
            }
            assert!(p.tram_cols.iter().all(|&c| c != p.rail_col && !p.river[c as usize].diagonal));
            assert_eq!(p.block(p.centre.0, p.centre.1).kind, 0x32);
            assert_eq!(p.block(0, 0).kind, 0);
        }
    }

    /// The whole block-level generator on many seeds (no tile layer): terminates, every block set, 12 growth
    /// seeds.
    #[test]
    fn economy_new_invariants() {
        for seed in 0..60u32 {
            let mut rng = GameRng::new(seed.wrapping_mul(104_729).wrapping_add(17));
            let mut p = create_blocks(40, 32, &mut rng);
            economy_new(&mut p, &mut rng, &mut NoTiles);
            assert!(p.blocks.iter().all(|b| b.kind != UNSET), "seed {seed}: unset block left");
            assert_eq!(p.seeds.len(), 12);
        }
    }

    /// Run 72 h (docs/map_editor.md section 20): every tram avenue value of the original's draw range and random river
    /// courses, chosen through [`LayoutEdit`], on many seeds: the block-level generator still finishes (every block
    /// set, 12 growth seeds), the city gets the chosen avenue unless the generator's own rules refuse it, the river
    /// keeps its limits; choosing the reported layout again gives the same plan.
    #[test]
    fn layout_edit_invariants() {
        let run = |seed: u32, e: &LayoutEdit| {
            with_layout_edit(e, || {
                let mut rng = GameRng::new(seed);
                let mut p = create_blocks(40, 32, &mut rng);
                economy_new(&mut p, &mut rng, &mut NoTiles);
                p
            })
        };
        for seed in 0..12u32 {
            let seed = seed.wrapping_mul(104_729).wrapping_add(5);
            let (plain, rep) = run(seed, &LayoutEdit::default());
            assert!(rep.refused.is_empty());
            assert_eq!((rep.tram_cols.to_vec(), rep.tram_rows.to_vec()), (plain.tram_cols.clone(), plain.tram_rows.clone()));
            for column in [true, false] {
                for i in 0..4 {
                    for v in tram_range(column, i, 40, 32) {
                        let mut e = LayoutEdit::default();
                        if column { e.tram_cols[i] = Some(v) } else { e.tram_rows[i] = Some(v) }
                        let (p, rep) = run(seed, &e);
                        assert!(p.blocks.iter().all(|b| b.kind != UNSET), "seed {seed}: unset block left");
                        assert_eq!(p.seeds.len(), 12);
                        let got = if column { p.tram_cols[i] } else { p.tram_rows[i] };
                        assert_eq!(got == v, rep.refused.is_empty(), "seed {seed} {column} {i} {v}: {:?}", rep.refused);
                        if v == (if column { plain.tram_cols[i] } else { plain.tram_rows[i] }) {
                            assert_eq!(p, plain, "the seed's own value chosen");
                        }
                    }
                }
            }
            let mut r = GameRng::new(seed ^ 0x5A5A);
            for _ in 0..8 {
                let e = LayoutEdit { river: (0..30).map(|_| Some((r.next() & 7) as u8)).collect(), ..LayoutEdit::default() };
                let (p, rep) = run(seed, &e);
                assert!(p.blocks.iter().all(|b| b.kind != UNSET));
                if p.has_river {
                    assert!(p.river.iter().all(|c| (14..=21).contains(&c.row)), "seed {seed}: {:?}", p.river);
                }
                let again = LayoutEdit { river: rep.river.iter().map(|&v| Some(v)).collect(), ..LayoutEdit::default() };
                assert_eq!(run(seed, &again).0, p);
            }
        }
    }

    /// Run 76 e (real-map city): the centre, the growth values and park blocks chosen through [`LayoutEdit`] on many
    /// seeds: the block-level generator finishes (every block set, 12 growth seeds), every centre of the draw window is
    /// taken unless its block is set (then refused, the drawn centre kept), the seed's own centre / growth values give
    /// the unedited plan, the growth values set the seeds' spreads, chosen parks are type-0 blocks with a park land
    /// value (refused only on blocks taken before step 10's growth), the reported layout chosen again the same plan.
    #[test]
    fn layout_edit_centre_growth_parks() {
        let run = |seed: u32, e: &LayoutEdit| {
            with_layout_edit(e, || {
                let mut rng = GameRng::new(seed);
                let mut p = create_blocks(40, 32, &mut rng);
                economy_new(&mut p, &mut rng, &mut NoTiles);
                p
            })
        };
        let check = |seed: u32, p: &CityPlan| {
            assert!(p.blocks.iter().all(|b| b.kind != UNSET), "seed {seed}: unset block left");
            assert_eq!(p.seeds.len(), 12);
        };
        for seed in 0..12u32 {
            let seed = seed.wrapping_mul(7919).wrapping_add(3);
            let (plain, rep) = run(seed, &LayoutEdit::default());
            assert!(!rep.centre_chosen && !rep.growth_chosen && rep.parks.is_empty());
            assert_eq!(rep.centre, plain.centre);
            // the seed's own centre and growth values: the unedited plan
            let own = LayoutEdit { centre: Some(plain.centre), growth: rep.growth.map(Some), ..LayoutEdit::default() };
            let (p, r2) = run(seed, &own);
            assert_eq!(p, plain, "seed {seed}: own centre / growth");
            assert!(r2.refused.is_empty() && r2.spec().contains(&format!(":centre={},{}", plain.centre.0, plain.centre.1)));
            // every centre of the draw window
            let (mx, my) = ((plain.tram_cols[1] + plain.tram_cols[2]) >> 1, (plain.tram_rows[1] + plain.tram_rows[2]) >> 1);
            for x in mx - 3..=mx + 3 {
                for y in my - 3..=my + 3 {
                    let (p, r) = run(seed, &LayoutEdit { centre: Some((x, y)), ..LayoutEdit::default() });
                    check(seed, &p);
                    if (x - mx).abs() > 2 || (y - my).abs() > 2 {
                        assert!(r.refused[0].contains("outside the draw window"), "{:?}", r.refused);
                        assert_eq!(p, plain);
                    } else if r.refused.is_empty() {
                        assert_eq!(p.centre, (x, y));
                        assert_eq!(p.block(x, y).kind, 0x32);
                        assert_eq!((p.seeds[0].x, p.seeds[0].y), (x, y));
                    } else {
                        assert!(r.refused[0].contains("block taken"), "{:?}", r.refused);
                        assert_eq!(p, plain);
                    }
                }
            }
            // growth values set the seeds' spreads (step 9: centre, landmarks, the 0x10 corner seeds)
            for (a, b, v) in [(0, 0, 0), (50, 40, 10), (25, 7, 3)] {
                let (p, r) = run(seed, &LayoutEdit { growth: [Some(a), Some(b), Some(v)], ..LayoutEdit::default() });
                assert!(r.refused.is_empty());
                check(seed, &p);
                let mid = a + 0x88 + b;
                assert_eq!(p.seeds[0].params[0], mid - 6 * (mid >> 3));
                assert_eq!(p.seeds[0].value, (195 + v) as u8);
                assert_eq!(p.seeds[1].params[0], mid >> 3);
                assert_eq!(p.seeds[7].params[0], (a + 200 - mid) >> 2);
                assert_eq!(run(seed, &LayoutEdit { growth: r.growth.map(Some), ..LayoutEdit::default() }).0, p);
            }
            let (_, r) = run(seed, &LayoutEdit { growth: [Some(51), None, Some(-1)], ..LayoutEdit::default() });
            assert_eq!(r.refused.len(), 2);
            // parks: ten blocks of the inner city and one off the map
            let mut rr = GameRng::new(seed ^ 0x5EED);
            let mut parks: Vec<(i32, i32)> = (0..10).map(|_| (rr.next() % 36 + 2, rr.next() % 28 + 2)).collect();
            parks.push((40, 3));
            let (p, r) = run(seed, &LayoutEdit { parks: parks.clone(), ..LayoutEdit::default() });
            check(seed, &p);
            assert!(r.refused.iter().any(|w| w.starts_with("park 40,3: off the map")));
            for &(x, y) in &r.parks {
                assert_eq!(p.block(x, y).kind, 0, "seed {seed}: park {x},{y}");
                assert!((0x43..0x50).contains(&p.block(x, y).f68));
            }
            for &(x, y) in parks.iter().filter(|q| !r.parks.contains(q)) {
                let why = r.refused.iter().find(|w| w.starts_with(&format!("park {x},{y}:"))).expect("refused with a reason");
                if (0..40).contains(&x) {
                    assert!(plain.block(x, y).kind != UNSET && (why.contains("block taken") || why.contains("growth seed") || why.contains("twice")), "{why}");
                }
            }
            // the layout reported chosen again: the same city
            let again = LayoutEdit { parks: r.parks.clone(), centre: Some(r.centre), growth: r.growth.map(Some), ..LayoutEdit::default() };
            let (p2, r3) = run(seed, &again);
            assert!(r3.refused.is_empty());
            assert_eq!(p2, p, "seed {seed}: parks chosen again");
        }
    }

    /// Run 72 j (docs/map_editor.md section 20): every railway column and station row of the original's draw ranges,
    /// and a city without river / without railway, chosen through [`LayoutEdit`] on many seeds: the block-level
    /// generator still finishes, the city gets the choice unless the generator's own rules refuse it (and is then the
    /// unedited city), the seed's own value gives the unedited plan, the reported layout chosen again the same plan.
    #[test]
    fn layout_edit_rail_invariants() {
        let run = |seed: u32, e: &LayoutEdit| {
            with_layout_edit(e, || {
                let mut rng = GameRng::new(seed);
                let mut p = create_blocks(40, 32, &mut rng);
                economy_new(&mut p, &mut rng, &mut NoTiles);
                p
            })
        };
        let again = |rep: &LayoutReport| LayoutEdit {
            tram_cols: rep.tram_cols.map(Some),
            tram_rows: rep.tram_rows.map(Some),
            river: rep.river.iter().map(|&v| Some(v)).collect(),
            has_river: Some(rep.has_river),
            has_rail: Some(rep.has_rail),
            rail_col: rep.has_rail.then_some(rep.rail_col),
            station_row: rep.station_row,
            ..LayoutEdit::default()
        };
        let check = |seed: u32, p: &CityPlan| {
            assert!(p.blocks.iter().all(|b| b.kind != UNSET), "seed {seed}: unset block left");
            assert_eq!(p.seeds.len(), 12);
        };
        for seed in 0..12u32 {
            let seed = seed.wrapping_mul(104_729).wrapping_add(5);
            let (plain, rep) = run(seed, &LayoutEdit::default());
            assert_eq!((rep.has_rail, rep.has_river, rep.rail_col), (plain.has_rail, plain.has_river, plain.rail_col));
            assert_eq!(run(seed, &again(&rep)).0, plain, "seed {seed}: its own layout chosen");
            for v in rail_ranges(40).into_iter().flatten() {
                let e = LayoutEdit { rail_col: Some(v), ..LayoutEdit::default() };
                let (p, rep) = run(seed, &e);
                check(seed, &p);
                assert!(p.has_rail);
                assert_eq!(p.rail_col == v, rep.refused.is_empty(), "seed {seed} rail {v}: {:?}", rep.refused);
                if !rep.refused.is_empty() {
                    assert!(rep.refused[0].contains("diagonal river column"), "{:?}", rep.refused);
                }
                if plain.has_rail && v == plain.rail_col {
                    assert_eq!(p, plain, "seed {seed}: the seed's own railway column chosen");
                }
                assert_eq!(run(seed, &again(&rep)).0, p, "seed {seed} rail {v}: reported layout again");
            }
            for v in station_range(32) {
                let e = LayoutEdit { station_row: Some(v), ..LayoutEdit::default() };
                let (p, rep) = run(seed, &e);
                check(seed, &p);
                assert_eq!(p.station.map(|s| s.1) == Some(v), rep.refused.is_empty(), "seed {seed} station {v}: {:?}", rep.refused);
                if plain.station == Some((plain.rail_col, v)) {
                    assert_eq!(p, plain, "seed {seed}: the seed's own station row chosen");
                }
                // the tram rows never sit on the station's row
                assert!(!p.tram_rows.contains(&p.station.unwrap().1));
                assert_eq!(run(seed, &again(&rep)).0, p, "seed {seed} station {v}: reported layout again");
            }
            for (rail, river) in [(Some(false), None), (None, Some(false)), (Some(false), Some(false)), (Some(true), Some(true))] {
                let e = LayoutEdit { has_rail: rail, has_river: river, ..LayoutEdit::default() };
                let (p, rep) = run(seed, &e);
                check(seed, &p);
                let want = (rail.unwrap_or(plain.has_rail), river.unwrap_or(plain.has_river));
                if want == (false, false) {
                    // refused: the city keeps the draw
                    assert_eq!(rep.refused.len(), 1);
                    assert_eq!(p, plain);
                    continue;
                }
                assert!(rep.refused.is_empty(), "{:?}", rep.refused);
                assert_eq!((p.has_rail, p.has_river), want);
                if !p.has_river {
                    assert!(p.blocks.iter().all(|b| !(0x13..=0x18).contains(&b.kind) && b.kind != 0x25 && b.kind != 0x28));
                }
                if !p.has_rail {
                    assert!(p.station.is_none() && p.blocks.iter().all(|b| !matches!(b.kind, 0x26..=0x29)));
                }
                if want == (plain.has_rail, plain.has_river) {
                    assert_eq!(p, plain);
                }
                assert_eq!(run(seed, &again(&rep)).0, p, "seed {seed} {rail:?} {river:?}: reported layout again");
            }
        }
    }

    #[test]
    fn trams_and_bands() {
        let s = tram_starts(40, 32, [4, 10, 22, 27], [4, 13, 26, 37]);
        assert_eq!(s.len(), 64);
        assert_eq!((s[0].along, s[3].along, s[0].waypoint), (20, 140, (200, 22)));
        assert_eq!(hq_band(0), Some((50, 100)));
        assert_eq!(hq_band(11), None);
    }
}
