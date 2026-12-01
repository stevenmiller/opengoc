// SPDX-License-Identifier: GPL-3.0-or-later
//! The city's size in blocks (run 79 c, Fan large city step 1; docs/fan_large_city.md).
//!
//! The original's city is always 40 × 32 blocks of 5 × 5 tiles, 200 × 160 tiles (`Game_ctor` 0x650EE0 sets game
//! `+0x2C8` = 0x28, `+0x2CC` = 0x20; no set-up value changes it, and every shipped file has it). Most of the exe asks
//! the map (`Map_width_blocks` 0x664E10 and the `+0x2C8..+0x2D4` fields), but several functions hard-code the size
//! whatever the map is. The port marks those sites with [`MapSize::FIXED`], so the Fan edition's larger city can
//! later give them the world's size ([`World::map_size`]) in one place per site, while the Legacy edition keeps the
//! exe's constant. Nothing here changes what the game does: [`MapSize::FIXED`] and [`MapSize::ORIGINAL`] are the
//! numbers the sites had before.

use crate::map::Map;
use crate::world::World;
use formats::save::objects::Coord;
use formats::save::objects::BitGrid;

/// A city size in blocks (each 5 × 5 tiles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapSize {
    pub blocks_w: u32,
    pub blocks_h: u32,
}

impl Default for MapSize {
    fn default() -> MapSize {
        MapSize::ORIGINAL
    }
}

impl MapSize {
    /// The original's city: 40 × 32 blocks, 200 × 160 tiles (`Game_ctor` 0x650EE0; the new-city generator's size).
    pub const ORIGINAL: MapSize = MapSize { blocks_w: 40, blocks_h: 32 };
    /// The size the exe hard-codes at a site whatever the map is (e.g. `Spiral_walk(x, y, 200, 160)` in
    /// `Building_street_door`, the 0x28-column block index of `Police_trouble_near` 0x666EA0), or a site where the
    /// port uses the fixed size and has not yet told whether the exe asks the map. Equal to [`MapSize::ORIGINAL`];
    /// a separate name so the Fan large city finds every such site (docs/fan_large_city.md, "Hard-coded sites").
    pub const FIXED: MapSize = MapSize::ORIGINAL;
    /// The Fan edition's "Huge" city (owner answer Q1): 80 × 64 blocks, 400 × 320 tiles, 4 × the original's area.
    pub const HUGE: MapSize = MapSize { blocks_w: 80, blocks_h: 64 };

    pub const fn new(blocks_w: u32, blocks_h: u32) -> MapSize {
        MapSize { blocks_w, blocks_h }
    }
    pub const fn tiles_w(self) -> u32 {
        self.blocks_w * 5
    }
    pub const fn tiles_h(self) -> u32 {
        self.blocks_h * 5
    }
    /// (blocks per row, block rows).
    pub const fn blocks(self) -> (u32, u32) {
        (self.blocks_w, self.blocks_h)
    }
    /// (tiles per row, tile rows).
    pub const fn tiles(self) -> (u32, u32) {
        (self.tiles_w(), self.tiles_h())
    }
    pub const fn block_count(self) -> usize {
        (self.blocks_w * self.blocks_h) as usize
    }
    pub const fn tile_count(self) -> usize {
        (self.tiles_w() * self.tiles_h()) as usize
    }
    pub const fn is_original(self) -> bool {
        self.blocks_w == MapSize::ORIGINAL.blocks_w && self.blocks_h == MapSize::ORIGINAL.blocks_h
    }
    /// Wider or taller than the original's city: a Fan large city (docs/fan_large_city.md). The Legacy edition
    /// never has one (its generator makes 40 × 32, every shipped file is 40 × 32, a Fan V2 save is refused).
    pub const fn is_large(self) -> bool {
        self.blocks_w > MapSize::ORIGINAL.blocks_w || self.blocks_h > MapSize::ORIGINAL.blocks_h
    }
    /// The size the rules use at a site where the exe hard-codes 40 × 32 / 200 × 160 ([`MapSize::FIXED`]) for a
    /// city of this size: [`MapSize::FIXED`] unless the city is [large](MapSize::is_large), else the city's own
    /// size. So every Legacy city (always 40 × 32) and every small test map keep the exe's constant, byte for byte;
    /// only a Fan large city gets its own size (run 81 c, step 2; rule 2 of the doc).
    pub const fn rule_size(self) -> MapSize {
        if self.is_large() {
            self
        } else {
            MapSize::FIXED
        }
    }
    /// How many original cities fit in this one (owner answer Q2, run 82 f): the area in blocks over 40 × 32,
    /// rounded down, at least 1; 1 for every city that is not [large](MapSize::is_large) (Huge 80 × 64: 4).
    pub const fn area_factor(self) -> i32 {
        if !self.is_large() {
            return 1;
        }
        let f = (self.blocks_w * self.blocks_h) / (MapSize::ORIGINAL.blocks_w * MapSize::ORIGINAL.blocks_h);
        if f < 1 {
            1
        } else {
            f as i32
        }
    }
    /// The `Constants.txt` values that scale with the city's area on a Fan large city (owner answers Q2 and Q4, run
    /// 82 f): civilians (line 4), police (line 13), F.B.I. agents (line 14) and `election_min_blocks` (100 → 400 on
    /// Huge), each × [`MapSize::area_factor`]. Judges and attorneys stay. Nothing changes on a city that is not
    /// large (every Legacy city). The World's tables keep the file's values (a reload must not scale twice): the
    /// readers ask [`World::constants_of_size`], the new-city generator scales its own copy.
    pub fn scale_constants(self, k: &mut formats::tables::constants::Constants) {
        let f = self.area_factor();
        if f == 1 {
            return;
        }
        k.civilians = k.civilians.saturating_mul(f);
        k.police = k.police.saturating_mul(f);
        k.fbi_agents = k.fbi_agents.saturating_mul(f);
        k.election_min_blocks = k.election_min_blocks.saturating_mul(f);
    }
    /// FL2 (run 82 ae, docs/BUGS.md "Fan large-city fixes"): the economy's city capacities CC / CC Min / CC Max
    /// (`Economics.txt`, business record `+0x58..+0x60`) × [`MapSize::area_factor`] on a Fan large city, so the
    /// new-city generator builds as many shops per block as on the original's city and each business earns what it
    /// earns there (`business_week::legal_income` divides by the number present). Applied to the generator's copy of
    /// the tables (as [`MapSize::scale_constants`]); the World's tables keep the file's values. Nothing on a city that
    /// is not large, or with `GX_FL2=0`.
    pub fn scale_economics(self, e: &mut formats::tables::economics::Economics) {
        let f = self.area_factor();
        if f == 1 || !fan_fix_fl2() {
            return;
        }
        for b in &mut e.businesses {
            b.city_capacity = b.city_capacity.saturating_mul(f);
            b.city_capacity_min = b.city_capacity_min.saturating_mul(f);
            b.city_capacity_max = b.city_capacity_max.saturating_mul(f);
        }
    }
    /// FL2: the illegal profit table's column of a racket type, the city-wide count `u_6c >> 6` (the original's
    /// `+0x6C` / 0x40, `Illegal_business_week` 0x6EC580, `market_illegal`, the profit estimate) on this city: divided
    /// by [`MapSize::area_factor`] on a Fan large city (a Huge city holds the rackets of four original cities), the
    /// count itself elsewhere. The caller caps it at the table's rows.
    #[inline]
    pub fn illegal_column(self, u_6c: u16) -> i32 {
        let v = i32::from(u_6c) >> 6;
        let f = self.area_factor();
        if f == 1 || !fan_fix_fl2() {
            v
        } else {
            v / f
        }
    }
    /// FL3 (run 82 ak, docs/BUGS.md "Fan large-city fixes"): the residential (house) record `group_first[7]`'s city
    /// capacities follow the houses the generator actually built on a Fan large city. Houses are filler (the generator
    /// does not stop at CC Max for them), so a Huge city builds about 5 × the original's houses, not the area's 4 ×,
    /// and FL2's × [`MapSize::area_factor`] left CC / present at 0.7..0.9, the HQ house earning about half of what it
    /// earns on the original's city (docs/fan_huge_ai_money.md, run 82 ai, cause (a)). Here CC, CC Min and CC Max =
    /// the file's value × present / the file's CC: on the original's city the file's CC is about the houses present,
    /// so CC / present starts where it starts there. Call right after
    /// [`crate::new_city::template::fresh_business_records`] (before the drifts). Nothing on a city that is not large,
    /// with `GX_FL3=0`, or when the file's CC or the number present is 0. Returns whether it changed the record.
    pub fn fit_house_capacity(self, e: &mut formats::save::economy::Economy, file: &formats::tables::economics::Economics) -> bool {
        if !self.is_large() || !fan_fix_fl3() {
            return false;
        }
        let r = e.group_first[7] as usize;
        let (Some(b), Some(f)) = (e.businesses.get_mut(r), file.businesses.get(r)) else { return false };
        let (present, cc) = (i64::from(b.i_58[3] as i32), i64::from(f.city_capacity));
        if cc <= 0 || present <= 0 {
            return false;
        }
        let s = |v: i32| (i64::from(v) * present / cc).clamp(0, i64::from(i32::MAX)) as u32;
        b.i_58[0] = s(f.city_capacity);
        b.i_58[1] = s(f.city_capacity_min);
        b.i_58[2] = s(f.city_capacity_max);
        true
    }
    /// Fan large-city rule FBI-AREA (run 82 ak, tuned by run 82 al; owner decisions; docs/fan_large_city.md, a rule,
    /// not a bug fix): the illegal income `+0x4F4` that `FbiSuspicion_week` ([`crate::week::fbi_suspicion_week`])
    /// weighs, times [`FBI_ILLEGAL_NUM`] / [`FBI_ILLEGAL_DEN`] (3 / 5) on a Fan large city whose
    /// [`MapSize::area_factor`] is above 1. A gang on a Huge city grows to about twice an original gang's size and
    /// the formula is absolute: without the rule the computer bosses were convicted far more often than on the
    /// original's city (run 82 ai / ak); / 4 (run 82 ak) gave none; 3 / 5 gives about the original's rate (run 82 al,
    /// 24 games of 25 weeks with 4 gangs: 18 convictions against 15). C division (towards 0), in 64 bits. The value
    /// itself on a city that is not large and with `GX_FBI_AREA=0`.
    #[inline]
    pub fn fbi_illegal_income(self, illegal: i32) -> i32 {
        if self.area_factor() == 1 || !fan_rule_fbi_area() {
            illegal
        } else {
            (i64::from(illegal) * FBI_ILLEGAL_NUM / FBI_ILLEGAL_DEN) as i32
        }
    }
    /// FL1 (run 82 ae, docs/BUGS.md "Fan large-city fixes"): a gang's three city grids at this city's size. A gang
    /// object is a copy of the scenario's gang template (`Scene1.dat`: 40 × 32 / 200 × 160); on a Fan large city its
    /// rival-claims grid `grid_a` (`+0x53C`) and territory `grid_b` (`+0x54C`) become [`MapSize::block_grid`] and its
    /// tile grid `grid_c` (`+0x56C`) [`MapSize::tile_grid`], the bits set so far kept at their (x, y). Without it
    /// [`crate::plans::gset`] drops every block outside the top-left 40 × 32: a gang with its HQ elsewhere never holds
    /// territory (docs/fan_huge_ai_money.md). A grid already at least the city's size, any city that is not large, and
    /// `GX_FL1=0`: unchanged. Returns whether a grid changed.
    pub fn fit_gang_grids(self, d: &mut formats::save::objects::person::Gang) -> bool {
        if !self.is_large() || !fan_fix_fl1() {
            return false;
        }
        let (bw, bh) = self.blocks();
        let (tw, th) = self.tiles();
        let a = widen_grid(&mut d.grid_a, bw, bh);
        let b = widen_grid(&mut d.grid_b, bw, bh);
        let c = widen_grid(&mut d.grid_c, tw, th);
        a | b | c
    }
    /// The number of start vehicles a city of this size allows (`City_spawn_vehicles` 0x53B0A0's argument 150; run
    /// 82 f, owner answer Q2: 150 × [`MapSize::area_factor`] on a Fan large city, 600 on Huge).
    pub const fn start_vehicle_cap(self) -> usize {
        150 * self.area_factor() as usize
    }
    /// A clear bit grid of one bit per block ([`crate::plans::grid`]).
    pub fn block_grid(self) -> BitGrid {
        crate::plans::grid(self.blocks_w, self.blocks_h)
    }
    /// A clear bit grid of one bit per tile ([`crate::plans::grid`]).
    pub fn tile_grid(self) -> BitGrid {
        crate::plans::grid(self.tiles_w(), self.tiles_h())
    }
    /// 0 ≤ x < tiles_w and 0 ≤ y < tiles_h.
    pub const fn contains_tile(self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.tiles_w() as i32 && y < self.tiles_h() as i32
    }
    /// 0 ≤ bx < blocks_w and 0 ≤ by < blocks_h.
    pub const fn contains_block(self, bx: i32, by: i32) -> bool {
        bx >= 0 && by >= 0 && bx < self.blocks_w as i32 && by < self.blocks_h as i32
    }
    /// The row-major block index `by · blocks_w + bx` (no range check).
    pub const fn block_index(self, bx: i32, by: i32) -> i32 {
        by * self.blocks_w as i32 + bx
    }
    /// Run 81 g (step 3): a tile coordinate the original keeps in a byte (`x as u8` in the port before step 3) for a
    /// city of this size: the exe's byte truncation on every city that is not [large](MapSize::is_large) (so a
    /// Legacy city keeps the same value, even for an off-map coordinate), the full value on a Fan large city.
    #[inline]
    pub const fn wrap_pos(self, v: i32) -> u16 {
        if self.is_large() {
            v as u16
        } else {
            v as u8 as u16
        }
    }
    /// Run 81 g (step 3): the junction index stride, `cy · stride + cx` over the block-grid vertices (0x673970
    /// hard-codes 0x29 = 41): the [rule size](MapSize::rule_size)'s `blocks_w + 1`, so 0x29 for every city that is
    /// not large (the small test maps too), `blocks_w + 1` for a Fan large city.
    pub const fn junction_stride(self) -> i32 {
        self.rule_size().blocks_w as i32 + 1
    }
    /// Run 81 g: the entries of the junction table (game `+0x6F78`, 0x5382B0 clears 0x549 dwords): one per vertex of
    /// the rule size's block grid, `(w + 1) · (h + 1)` = 0x549 for 40 × 32 (every city that is not large).
    pub const fn junction_slots(self) -> usize {
        let r = self.rule_size();
        ((r.blocks_w + 1) * (r.blocks_h + 1)) as usize
    }
    /// Run 81 g: the junction index mask of `+0x30 >> 5`: 11 bits (0x7FF, the save's `Kind0B` field and 0x673970's
    /// `& 0x7FF`) for every city that is not large, 14 bits (`+0x30` bits 5..18) for a Fan large city.
    pub const fn junction_index_mask(self) -> u32 {
        if self.is_large() {
            0x3FFF
        } else {
            JUNCTION_INDEX_MASK_LEGACY
        }
    }
    /// The size a saved city says it has (chunk 2, game `+0x2C8` / `+0x2CC`).
    pub fn of_city(c: &formats::save::city::City) -> MapSize {
        MapSize { blocks_w: c.blocks_w, blocks_h: c.blocks_h }
    }
}

/// A grid of at least `w` × `h` cells with the bits of `g` at the same (x, y); `false` (unchanged) when `g` is
/// already that big ([`MapSize::fit_gang_grids`]).
fn widen_grid(g: &mut BitGrid, w: u32, h: u32) -> bool {
    if g.w >= w && g.h >= h {
        return false;
    }
    let mut n = crate::plans::grid(g.w.max(w), g.h.max(h));
    for y in 0..g.h as i32 {
        for x in 0..g.w as i32 {
            if crate::plans::gbit(g, x, y) {
                crate::plans::gset(&mut n, x, y);
            }
        }
    }
    *g = n;
    true
}

/// A Fan large-city fix switch (docs/BUGS.md "Fan large-city fixes"): on unless the environment sets it to `0`; read
/// once per process.
fn env_on(k: &str) -> bool {
    std::env::var(k).map_or(true, |v| v != "0")
}

/// FL1 (gang grids at the city's size) is on: `GX_FL1=0` turns it off.
pub fn fan_fix_fl1() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| env_on("GX_FL1"))
}

/// FL2 (economy capacities × the area) is on: `GX_FL2=0` turns it off.
pub fn fan_fix_fl2() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| env_on("GX_FL2"))
}

/// FL3 (the house record's capacities follow the houses built) is on: `GX_FL3=0` turns it off.
pub fn fan_fix_fl3() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| env_on("GX_FL3"))
}

/// The Fan large-city F.B.I. rule: the suspicion formula reads the illegal income times this / [`FBI_ILLEGAL_DEN`]
/// on a large city ([`MapSize::fbi_illegal_income`]; tuned by run 82 al so Huge gets about the boss convictions of
/// the original's city).
pub const FBI_ILLEGAL_NUM: i64 = 3;
/// See [`FBI_ILLEGAL_NUM`].
pub const FBI_ILLEGAL_DEN: i64 = 5;

/// The Fan large-city F.B.I. rule (illegal income x 3 / 5 in the suspicion formula on a large city) is on:
/// `GX_FBI_AREA=0` turns it off.
pub fn fan_rule_fbi_area() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| env_on("GX_FBI_AREA"))
}

/// The junction index bits of the original (`+0x30` bits 5..15; the save's `Kind0B` word bits 0..10).
pub const JUNCTION_INDEX_MASK_LEGACY: u32 = 0x7FF;

/// Run 81 g (step 3) / 82 b (step 4): a tile position (u16 / i16 / i32 in memory) for a saved record's coordinate
/// (actor home `+0x3E` / `+0x3F`, gang tile lists, report entries, ledger, markers, …): u16 in memory since step 4;
/// the original layouts write its byte (debug-checked by the writer), the Fan V2 layout of a large city the u16. The
/// value must be a tile position (debug-checked).
#[inline]
pub fn pos16<T: Into<i32>>(v: T) -> u16 {
    let v = v.into();
    debug_assert!((0..0x10000).contains(&v), "tile position {v} out of range");
    v as u16
}

/// Run 82 b (step 4): a saved record's coordinate from a value the original keeps in a byte (`x as u8` before step
/// 4) where the city's size is not at hand: a negative value (off the map, -1) keeps the original's byte (255), any
/// other value is kept whole. The same as [`World::coord`] for every tile position (the Legacy cities' positions are
/// below 200); a large city's positions past 255 stay whole.
#[inline]
pub fn coord_of<T: Into<i32>>(v: T) -> Coord {
    let v = v.into();
    Coord(if v < 0 { v as u8 as u16 } else { v as u16 })
}

/// [`pos16`] as a saved record's [`Coord`].
#[inline]
pub fn coord<T: Into<i32>>(v: T) -> Coord {
    Coord(pos16(v))
}

impl World {
    /// Run 82 b (step 4): a saved record's coordinate from a value the original keeps in a byte (`x as u8` before
    /// step 4): [`MapSize::wrap_pos`] of this world's size: the byte truncation on every city that is not large (the
    /// Legacy value, also for an off-map value), the full value on a Fan large city.
    #[inline]
    pub fn coord(&self, v: i32) -> Coord {
        Coord(self.map_size().wrap_pos(v))
    }
}

impl Map {
    /// This map's size in blocks.
    pub fn size(&self) -> MapSize {
        MapSize { blocks_w: self.blocks_w.max(0) as u32, blocks_h: self.blocks_h.max(0) as u32 }
    }
    /// [`MapSize::rule_size`] of this map: [`MapSize::FIXED`] unless a Fan large city.
    pub fn rule_size(&self) -> MapSize {
        self.size().rule_size()
    }
}

impl World {
    /// `Constants.txt` as the rules read it on this city: [`MapSize::scale_constants`] of the World's tables (the
    /// file's values unless a Fan large city; run 82 f).
    pub fn constants_of_size(&self) -> std::borrow::Cow<'_, formats::tables::constants::Constants> {
        let size = self.map_size();
        if size.area_factor() == 1 {
            return std::borrow::Cow::Borrowed(&self.tables.constants);
        }
        let mut k = self.tables.constants.clone();
        size.scale_constants(&mut k);
        std::borrow::Cow::Owned(k)
    }
    /// Run 82 ae: what a load of a Fan large city made before FL1 / FL2 needs (docs/BUGS.md "Fan large-city fixes";
    /// [`World::after_game_load`]). FL1: every gang's grids widened to the city's size
    /// ([`MapSize::fit_gang_grids`]). FL2: a business record whose CC Min and CC Max are still the file's (a city
    /// built before FL2; a city built with it has them × the area, and the weekly drift never changes them) gets CC
    /// Min, CC Max and, when the file's CC is not 0, CC × [`MapSize::area_factor`] (a record with the file's CC 0 holds
    /// its number present, which stays). FL3 (run 82 ak): the house record of a city made before FL3 (see the step
    /// below). Returns (gangs widened, records rescaled); nothing on a city that is not large.
    pub fn heal_large_city(&mut self) -> (usize, usize) {
        let size = self.map_size();
        if !size.is_large() {
            return (0, 0);
        }
        let mut gangs = 0;
        for k in 0..self.gangs.len() {
            let boss = self.gangs[k].boss;
            if let crate::world::ObjData::Gang(d) = &mut self.obj_mut(boss).data {
                gangs += usize::from(size.fit_gang_grids(d));
            }
        }
        let f = size.area_factor();
        let mut recs = 0;
        let house_before = self.game.economy.businesses.get(self.game.economy.group_first[7] as usize).map(|r| r.i_58);
        if f > 1 && fan_fix_fl2() {
            let file = &self.tables.economics.businesses;
            for (r, b) in self.game.economy.businesses.iter_mut().zip(file) {
                if b.city_capacity_max == 0 || r.i_58[2] != b.city_capacity_max as u32 || r.i_58[1] != b.city_capacity_min as u32 {
                    continue;
                }
                r.i_58[1] = (b.city_capacity_min.saturating_mul(f)) as u32;
                r.i_58[2] = (b.city_capacity_max.saturating_mul(f)) as u32;
                if b.city_capacity != 0 {
                    r.i_58[0] = ((r.i_58[0] as i32).saturating_mul(f)) as u32;
                }
                recs += 1;
            }
        }
        // FL3 (run 82 ak): the house record of a city made before FL3 still has the file's CC Min / CC Max × the area
        // (or the file's with `GX_FL2=0`): all three capacities × present / (that factor × the file's CC), the same
        // CC Min / Max as [`MapSize::fit_house_capacity`] for the houses present now, CC keeping its place in the band
        if size.is_large() && fan_fix_fl3() {
            let m = if f > 1 && fan_fix_fl2() { f } else { 1 };
            let k = self.game.economy.group_first[7] as usize;
            if let (Some(r), Some(b)) = (self.game.economy.businesses.get_mut(k), self.tables.economics.businesses.get(k)) {
                let (present, cc) = (i64::from(r.i_58[3] as i32), i64::from(b.city_capacity) * i64::from(m));
                let was = r.i_58;
                if cc > 0 && present > 0 && (was[1], was[2]) == ((b.city_capacity_min.saturating_mul(m)) as u32, (b.city_capacity_max.saturating_mul(m)) as u32) {
                    for v in &mut r.i_58[..3] {
                        *v = (i64::from(*v as i32) * present / cc).clamp(0, i64::from(i32::MAX)) as u32;
                    }
                    // counted once: a record FL2 rescaled just above is already in `recs`
                    if r.i_58 != was && Some(was) == house_before {
                        recs += 1;
                    }
                }
            }
        }
        (gangs, recs)
    }
    /// The city's size in blocks (game `+0x2C8` / `+0x2CC`, the saved chunk 2).
    pub fn map_size(&self) -> MapSize {
        MapSize::of_city(&self.game.city)
    }
    /// The size the rules use where the exe hard-codes the original's (run 81 c, step 2): [`MapSize::FIXED`] in
    /// the Legacy edition and for any 40 × 32 city (so a Fan game on the original's size plays exactly as today's
    /// Fan), the world's own size for a Fan large city ([`MapSize::rule_size`]).
    pub fn rule_size(&self) -> MapSize {
        self.map_size().rule_size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_numbers() {
        let s = MapSize::ORIGINAL;
        assert_eq!((s.blocks(), s.tiles()), ((40, 32), (200, 160)));
        assert_eq!((s.block_count(), s.tile_count()), (1280, 32000));
        assert_eq!(MapSize::FIXED, s);
        assert!(s.is_original() && MapSize::default().is_original() && !MapSize::new(80, 64).is_original());
        // the same grids the sites built by hand before (`BitGrid { w: 40, h: 32, data: vec![0; 160] }`, 4000 bytes)
        let (b, t) = (s.block_grid(), s.tile_grid());
        assert_eq!((b.w, b.h, b.data.len()), (40, 32, 160));
        assert_eq!((t.w, t.h, t.data.len()), (200, 160, 4000));
        assert!(s.contains_tile(199, 159) && !s.contains_tile(200, 0) && !s.contains_tile(0, -1));
        assert!(s.contains_block(39, 31) && !s.contains_block(40, 0) && !s.contains_block(0, 32));
        assert_eq!(s.block_index(3, 2), 83);
        assert_eq!(crate::plans::BLOCKS, s.blocks());
        assert_eq!(crate::plans::TILES, s.tiles());
        assert_eq!(crate::new_city::build::SIZE, (40, 32));
    }

    /// Run 82 ak / al: the F.B.I. rule weighs the illegal income x 3 / 5 on a large city only (C division, the sign
    /// kept, no overflow), and every city that is not large (all Legacy cities, the small test maps) reads the value
    /// itself.
    #[test]
    fn fbi_illegal_income_by_area() {
        for s in [MapSize::ORIGINAL, MapSize::new(4, 4), MapSize::new(3, 2)] {
            for v in [-7, 0, 1, 999, 40_355, i32::MAX] {
                assert_eq!(s.fbi_illegal_income(v), v, "{s:?}");
            }
        }
        if fan_rule_fbi_area() {
            let h = MapSize::HUGE;
            assert_eq!((h.fbi_illegal_income(40_355), h.fbi_illegal_income(3), h.fbi_illegal_income(-7)), (24_213, 1, -4));
            assert_eq!((h.fbi_illegal_income(1), h.fbi_illegal_income(i32::MAX)), (0, 1_288_490_188));
            // a large city under twice the original's area: area factor 1, nothing changes
            assert_eq!(MapSize::new(60, 32).fbi_illegal_income(40_355), 40_355);
        }
    }

    #[test]
    fn larger_city_numbers() {
        let s = MapSize::new(80, 64);
        assert_eq!((s.tiles(), s.block_count(), s.tile_count()), ((400, 320), 5120, 128000));
        let t = s.tile_grid();
        assert_eq!(t.data.len(), 128000 / 8);
        // a 400-tile row no longer fits the original's tile position bytes (+4 / +5, u8): see the doc
        assert!(s.tiles_w() > u32::from(u8::MAX));
    }

    /// An 80 × 64 test map: `path_maps/town4.txt` (4 × 4 blocks of Week 25.011) repeated 20 × 16 times.
    fn huge_map() -> Map {
        Map::from_spec(&huge_spec())
    }

    /// The spec text of [`huge_map`].
    fn huge_spec() -> String {
        let town = include_str!("path_maps/town4.txt");
        let mut spec = String::from("size 80 64
");
        let mut rows: Vec<Vec<&str>> = Vec::new();
        let mut btype = std::collections::HashMap::new();
        let mut bands = std::collections::HashMap::new();
        for line in town.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            match p.first().copied() {
                Some("q") | Some("door") => spec += &format!("{line}
"),
                Some("band") => {
                    bands.insert(p[1].parse::<u32>().unwrap(), (p[2], p[3]));
                }
                Some("btype") => {
                    btype.insert((p[1].parse::<u32>().unwrap(), p[2].parse::<u32>().unwrap()), p[3]);
                }
                Some("row") => rows.push(p[2..].to_vec()),
                _ => {}
            }
        }
        assert_eq!((rows.len(), rows[0].len()), (20, 20));
        for c in 0..80 {
            let (v, st) = bands[&(c % 4)];
            spec += &format!("band {c} {v} {st}
");
        }
        for by in 0..64 {
            for bx in 0..80 {
                spec += &format!("btype {bx} {by} {}
", btype[&(bx % 4, by % 4)]);
            }
        }
        for y in 0..320 {
            spec += &format!("row {y}");
            for _ in 0..20 {
                for t in &rows[y % 20] {
                    spec += " ";
                    spec += t;
                }
            }
            spec += "
";
        }
        spec
    }

    /// Run 81 g (step 3): the runtime tile is no larger with u16 positions (its own position bytes are derived from the
    /// index, the anchor is `Option<(u16, u16)>`): performance budget P2.
    #[test]
    fn tile_stays_36_bytes() {
        assert_eq!(std::mem::size_of::<crate::map::Tile>(), 36);
    }

    /// Run 81 g (step 3): the junction table, index stride and mask of the rule size: the original's 0x549 slots,
    /// stride 0x29 and 11 bits for every city up to 40 × 32 (the small test maps too); (w + 1)(h + 1), w + 1 and 14
    /// bits on a Fan large city.
    #[test]
    fn junction_numbers() {
        for s in [MapSize::ORIGINAL, MapSize::new(4, 4), MapSize::new(3, 2)] {
            assert_eq!((s.junction_slots(), s.junction_stride(), s.junction_index_mask()), (0x549, 0x29, 0x7FF));
        }
        assert_eq!(crate::new_city::world_map::JUNCTION_SLOTS, 0x549);
        let h = MapSize::new(80, 64);
        assert_eq!((h.junction_slots(), h.junction_stride(), h.junction_index_mask()), (81 * 65, 81, 0x3FFF));
        assert!(h.junction_slots() <= h.junction_index_mask() as usize + 1);
        // the original's bits on 40 x 32 are unchanged (the last vertex, both avenue kinds)
        let wm = crate::new_city::world_map::junction_bits;
        assert_eq!(wm(199, 159, &[-1; 4], &[-1; 4]), crate::new_city::world_map::junction_bits_in(MapSize::ORIGINAL, 199, 159, &[-1; 4], &[-1; 4]));
        assert_eq!(wm(199, 159, &[-1; 4], &[-1; 4]) >> 5, 32 * 0x29 + 40);
        assert_eq!(MapSize::ORIGINAL.wrap_pos(-1), 255);
        assert_eq!((h.wrap_pos(300), MapSize::ORIGINAL.wrap_pos(300)), (300, 44));
        assert_eq!(pos16(299u16), 299);
    }

    /// Run 81 g (step 3): positions past 255 on the 80 × 64 map, end to end: a linked building part and its anchor
    /// (`Map::virtual_tile`, `Tile_anchor` of the part), a GX5 tile whose own bytes are another tile (past 255
    /// too), a junction tile whose index needs more than the original's 11 bits, and the tile lists.
    #[test]
    fn huge_positions_past_255() {
        let spec = huge_spec();
        let base = Map::from_spec(&spec);
        let far = || (300..398).flat_map(|x| (260..319).map(move |y| (x, y)));
        let bld = far().find(|&(x, y)| base.tile(x, y).unwrap().kind == 10 && base.tile(x + 1, y).unwrap().kind == 10).expect("a far building pair");
        let street = far().find(|&(x, y)| base.tile(x, y).unwrap().kind == crate::map::kind::STREET && x % 5 != 0 && y % 5 != 0).expect("a far street tile");
        let part = (bld.0 + 1, bld.1);
        let moved = (bld.0 + 40, bld.1 + 30);
        let extra = format!(
            "anchor {} {} {} {}
junction {} {}
own {} {} {} {}
",
            part.0, part.1, bld.0, bld.1, street.0, street.1, bld.0, bld.1, moved.0, moved.1
        );
        let map = Map::from_spec(&(spec + &extra));
        // the linked part forwards to its anchor past 255
        assert_eq!(map.tile(part.0, part.1).unwrap().anchor, Some((bld.0 as u16, bld.1 as u16)));
        assert!(std::ptr::eq(map.virtual_tile(part.0, part.1).unwrap(), map.tile(bld.0, bld.1).unwrap()));
        // Tile_anchor answers the anchor's own bytes: here a GX5-moved anchor, past 255 in both axes
        assert_eq!(map.own_xy(bld.0, bld.1), Some(moved));
        assert_eq!(map.linked_anchor_bytes(part.0, part.1), Some(moved));
        assert_eq!(crate::path::tile_anchor(&map, part.0, part.1), moved);
        assert_eq!((map.own_xy(part.0, part.1), map.moved_xy.len()), (Some(part), 1));
        // the junction index of a far vertex needs more than 11 bits: the 14-bit field holds it
        let (cx, cy) = (street.0 / 5 + 1, street.1 / 5 + 1);
        let want = (cy * 81 + cx) as u16;
        assert!(u32::from(want) > JUNCTION_INDEX_MASK_LEGACY);
        assert_eq!(map.tile(street.0, street.1).unwrap().junction_index(), Some(want));
        assert!(usize::from(want) < map.size().junction_slots());
    }

    /// Run 81 c (step 2): an 80 × 64 map from `from_spec` runs the size-driven path finders, the vehicle router and
    /// the grids at its own size without panics. What it cannot do yet (step 3, wide coordinates) is asserted as
    /// the current limit, so the step that widens it has to update this test: the tile position bytes wrap.
    #[test]
    fn huge_spec_map_runs() {
        use crate::behaviour::Pos;
        use crate::rng::GameRng;
        let map = huge_map();
        let huge = MapSize::new(80, 64);
        assert_eq!((map.size(), map.rule_size()), (huge, huge));
        assert!(huge.is_large() && !MapSize::ORIGINAL.is_large() && !MapSize::new(4, 4).is_large());
        assert_eq!(MapSize::new(4, 4).rule_size(), MapSize::FIXED);
        assert_eq!(map.bands.len(), 80);
        // the tiles are there at every position (Map::tile indexes by position) ...
        assert_eq!((map.tile(399, 319).map(|t| t.kind), map.tile(400, 0).map(|t| t.kind)), (Some(map.tile(19, 19).unwrap().kind), None));
        assert!(map.tile(361, 285).is_some_and(|t| t.kind == crate::map::kind::STREET));
        // ... and their own position bytes (game `+4 / +5`; run 81 g, step 3: derived from the index) hold them too
        assert_eq!((map.own_xy(300, 10), map.own_xy(10, 300), map.own_xy(399, 319)), (Some((300, 10)), Some((10, 300)), Some((399, 319))));
        assert_eq!(map.own_xy(400, 0), None);

        let mut rng = GameRng::new(7);
        // people: spiral / scan / door walks far past the original's 200 × 160
        let mut p = Pos { x: 363, y: 292, sx: 48, sy: 48 };
        crate::path::spiral_to_street(&map, &mut rng, &mut p);
        assert!(crate::path::on_network(&map, p.x, p.y) && p.x > 255 && p.y > 255, "{p:?}");
        let mut d = Pos { x: 363, y: 292, sx: 48, sy: 48 };
        let _ = crate::path::street_door(&map, &mut rng, &mut d);
        for (from, to) in [((3, 12), (363, 292)), ((363, 292), (343, 272)), ((1, 6), (381, 306))] {
            let mut list = crate::path::GoalList::default();
            let from = Pos { x: from.0, y: from.1, sx: 48, sy: 48 };
            let to = Pos { x: to.0, y: to.1, sx: 48, sy: 48 };
            let _ = crate::path::plan(&mut list, &map, &mut rng, from, to, 0, 0);
            assert!(list.goals.len() < 100_000);
        }
        // vehicles: `huge_mosaic_routes` (a 2 × 2 mosaic of the real city)
        // grids at the rule size: tile area of an area order, shrunk around a far block
        let mut area = huge.rule_size().tile_grid();
        assert_eq!((area.w, area.h), (400, 320));
        for y in 250..300 {
            for x in 300..350 {
                crate::plans::gset(&mut area, x, y);
            }
        }
        let at = Pos { x: 320, y: 270, sx: 48, sy: 48 };
        let r = crate::plans::shrink_area(huge.rule_size(), 7, &mut area, at, &mut |g| if crate::plans::gcount(g) <= 200 { 0 } else { -1 });
        assert_eq!(r, -10);
        assert!(crate::plans::gcount(&area) <= 200 && crate::plans::gcount(&area) > 0);
        // the ring walk over the whole large map reaches its far corner
        let mut seen = 0;
        crate::territory::ring_walk(200, 160, 400, 320, |x, y| {
            if (x, y) == (399, 319) {
                seen += 1;
            }
            true
        });
        assert_eq!(seen, 1);
    }

    /// Run 81 c: Week 25.011's map (`re/dumps/route_maps/week25.txt`, made by `vehicle_route_saves::dump_route_maps`)
    /// as a 2 × 2 mosaic of 80 × 64 blocks: the vehicle router (`route_slow`, its visited grid now the map's size)
    /// finds the same routes in the copy past (200, 160) as in the original corner. Skipped without the dump.
    #[test]
    fn huge_mosaic_routes() {
        use crate::behaviour::Pos;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/dumps/route_maps/week25.txt");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("no {}; skipped", path.display());
            return;
        };
        let mut spec = String::from("size 80 64
");
        let mut rows: Vec<String> = Vec::new();
        for line in text.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            match p.first().copied() {
                Some("band") => {
                    let c: u32 = p[1].parse().unwrap();
                    spec += &format!("band {c} {} {}
band {} {} {}
", p[2], p[3], c + 40, p[2], p[3]);
                }
                Some("btype") => {
                    let (bx, by): (u32, u32) = (p[1].parse().unwrap(), p[2].parse().unwrap());
                    for (dx, dy) in [(0, 0), (40, 0), (0, 32), (40, 32)] {
                        spec += &format!("btype {} {} {}
", bx + dx, by + dy, p[3]);
                    }
                }
                Some("row") => rows.push(p[2..].join(" ")),
                _ => {}
            }
        }
        assert_eq!(rows.len(), 160);
        for y in 0..320 {
            let r = &rows[y % 160];
            spec += &format!("row {y} {r} {r}
");
        }
        let map = Map::from_spec(&spec);
        assert_eq!(map.rule_size(), MapSize::new(80, 64));
        let r = crate::vehicle_route::RoadMap { map: &map, avenue_cols: [crate::vehicle_route::NO_AVENUE; 8], avenue_rows: [crate::vehicle_route::NO_AVENUE; 8], river_rows: (70, 109) };
        let road = |x: i32, y: i32| map.tile(x, y).is_some_and(|t| t.kind == crate::map::kind::STREET && t.flags28 & 2 != 0);
        let pos = |x: i32, y: i32| Pos { x: x as i16, y: y as i16, sx: 48, sy: 48 };
        // road tiles of the north part (rows 30..60: away from the river band and from the copies' seams, which the
        // search box of ±25 tiles would cross differently), every 7th
        let ends: Vec<(i32, i32)> = (30..60).flat_map(|y| (30..170).map(move |x| (x, y))).filter(|&(x, y)| road(x, y)).step_by(7).collect();
        let mut found = 0;
        for (i, &a) in ends.iter().enumerate() {
            let b = ends[(i * 13 + 5) % ends.len()];
            let dir = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
            let (mut q0, mut d0) = (Vec::new(), dir);
            let r0 = crate::vehicle_route::route_slow(&r, &mut q0, pos(a.0, a.1), pos(b.0, b.1), &mut d0, true);
            let (mut q1, mut d1) = (Vec::new(), dir);
            let r1 = crate::vehicle_route::route_slow(&r, &mut q1, pos(a.0 + 200, a.1 + 160), pos(b.0 + 200, b.1 + 160), &mut d1, true);
            assert_eq!((r0.is_some(), q0.len(), d0), (r1.is_some(), q1.len(), d1), "{a:?} -> {b:?}");
            for (w0, w1) in q0.iter().zip(&q1) {
                assert_eq!((i32::from(w0.pos.x) + 200, i32::from(w0.pos.y) + 160), (i32::from(w1.pos.x), i32::from(w1.pos.y)));
            }
            found += usize::from(r0.is_some() && !q0.is_empty());
            if found >= 20 {
                break;
            }
        }
        assert!(found >= 20, "only {found} routes");
        // run 81 g (step 3): the river area rows past 255 (`RoadMap::river_rows` is i32 now): routes with an end
        // within 5 rows of the river use the stretched search box; the far copy's river lies at rows 230..269
        let r_far = crate::vehicle_route::RoadMap { river_rows: (70 + 160, 109 + 160), ..r };
        let ends: Vec<(i32, i32)> = (60..120).flat_map(|y| (30..170).map(move |x| (x, y))).filter(|&(x, y)| road(x, y)).step_by(5).collect();
        let mut found = 0;
        for (i, &a) in ends.iter().enumerate() {
            let b = ends[(i * 17 + 3) % ends.len()];
            let near = |p: (i32, i32)| (65..=114).contains(&p.1);
            if !(near(a) || near(b)) {
                continue;
            }
            let dir = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
            let (mut q0, mut d0) = (Vec::new(), dir);
            let r0 = crate::vehicle_route::route_slow(&r, &mut q0, pos(a.0, a.1), pos(b.0, b.1), &mut d0, true);
            let (mut q1, mut d1) = (Vec::new(), dir);
            let r1 = crate::vehicle_route::route_slow(&r_far, &mut q1, pos(a.0 + 200, a.1 + 160), pos(b.0 + 200, b.1 + 160), &mut d1, true);
            assert_eq!((r0.is_some(), q0.len(), d0), (r1.is_some(), q1.len(), d1), "river {a:?} -> {b:?}");
            for (w0, w1) in q0.iter().zip(&q1) {
                assert_eq!((i32::from(w0.pos.x) + 200, i32::from(w0.pos.y) + 160), (i32::from(w1.pos.x), i32::from(w1.pos.y)));
            }
            found += usize::from(r0.is_some() && !q0.is_empty());
            if found >= 20 {
                break;
            }
        }
        assert!(found >= 20, "only {found} river routes");
    }

    #[test]
    fn map_size_of_spec_map() {
        let m = Map::from_spec("size 3 2\n");
        assert_eq!(m.size(), MapSize::new(3, 2));
    }

    /// Run 82 b (step 4): Week 25.011 with its city replaced by the 80 × 64 test map ([`huge_spec`]): a Fan large city
    /// in the Fan V2 save layout, with its chunk 0 / 3 / 13 tables sized to the map, a junction table of (w + 1)(h + 1)
    /// slots, a junction tile whose index needs 13 bits and a river past row 255.
    fn huge_save(bytes: &[u8]) -> formats::save::Save {
        use formats::save::city::{Slot, TileBody};
        let mut save = formats::save::parse(bytes).unwrap();
        let map = Map::from_spec(&huge_spec());
        let s = MapSize::new(80, 64);
        let c = &mut save.game.city;
        (c.blocks_w, c.blocks_h) = (s.blocks_w, s.blocks_h);
        let mut blocks = crate::new_city::save_city::to_saved_blocks(&map, &|_, _| None);
        // a junction tile far out whose index needs more than the original's 11 bits
        let (jx, jy) = (395usize, 315usize);
        let t = &mut blocks[(jy / 5) * 80 + jx / 5].tiles[(jy % 5) * 5 + jx % 5];
        t.kind = 0;
        t.b = 1;
        t.body = TileBody::Kind0B { b_29: 3, b_28: 3, bits_2c: [0x10, 0, 0], bits_30: (64 * 81 + 79) << 5 | 0b10110 };
        c.blocks = formats::save::city::Blocks::new(blocks);
        c.slots = vec![None; s.junction_slots()];
        c.slots[64 * 81 + 79] = Some(Slot { kind: 2, x: 395, y: 315, packed_4: 0x41, pairs: [[1, 2], [3, 4], [5, 6], [7, 8]] });
        let g = &mut save.game;
        let h0 = g.chunk0.history[0].clone();
        g.chunk0.history.resize(80, h0);
        (g.chunk0.g_14d8, g.chunk0.g_14d9) = (260, 269);
        for m in g.block_maps.maps.iter_mut().filter(|m| !m.is_empty()) {
            m.resize(s.block_count(), 0);
        }
        let (v0, h0) = (g.street_names.vertical[0].clone(), g.street_names.horizontal[0].clone());
        g.street_names.vertical.resize(81, v0);
        g.street_names.horizontal.resize(65, h0);
        // chunk 12's tile part follows the city's building tiles (in the block's slot order): none of them linked
        let mut tiles = Vec::new();
        for (bi, b) in save.game.city.blocks.iter().enumerate() {
            for s in 0..25 {
                let k = 5 * (s % 5) + s / 5;
                if !matches!(b.tiles[k].body, TileBody::Kind0 { .. } | TileBody::Kind0B { .. } | TileBody::Plain) {
                    tiles.push(formats::save::refs::TileRefs { block: bi as u32, tile: k as u8, f_2c: None, f_30: None });
                }
            }
        }
        save.refs.tiles = tiles;
        // and its junction part the present slots (the far one only, unlinked)
        save.refs.slots = vec![((64 * 81 + 79) as u16, None, None)];
        save
    }

    /// Run 82 b (step 4): a Fan large city saves in the Fan V2 layout and round-trips byte for byte (formats: parse ∘
    /// write; the World: load → save → load → save), keeping positions past 255 in every widened field: tile `+4 / +5`,
    /// the junction table and a 13-bit junction index, chunk 0's river rows and its 80 river columns, an actor's home
    /// `+0x3E / +0x3F`, a report entry's tile, a gang tile list, a vehicle tile slot (column 255 is a tile, not "none"),
    /// a goods delivery, a map marker. The original-size save writes exactly the original layout (no format record,
    /// chunk 0 / 2 under their own ids). Run 82 v: chunk 0 under 0x80 in V2, an old V2 file with chunk 0 under 0 loads.
    #[test]
    fn huge_v2_save_round_trip() {
        use formats::save::objects::{Coord, CoordOr};
        use formats::save::report::{Entry, EntryData};
        use formats::save::write::save_file;
        let g = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
        let Ok(bytes) = std::fs::read(g.path("Saved Games").join("Week 25.011")) else { return };
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        // the original size: the original layout, byte for byte, no Fan block
        let orig = formats::save::parse(&bytes).unwrap();
        assert!(!orig.is_wide());
        assert_eq!(save_file(&orig, None).unwrap(), bytes);
        assert_eq!(formats::save::fan_format(&bytes).unwrap(), None);

        // formats: the Fan V2 layout of the large city
        let save = huge_save(&bytes);
        assert!(save.is_wide());
        let file = save_file(&save, None).unwrap();
        let f = formats::save::fan_format(&file).unwrap().expect("format record");
        assert_eq!((f.version, f.blocks_w, f.blocks_h, f.gangs, f.flags, f.is_wide()), (2, 80, 64, 4, 0, true));
        let chunks = formats::chunks::load_packed(&file).unwrap();
        assert!(chunks.iter().any(|c| c.id == formats::save::CHUNK2_V2) && !chunks.iter().any(|c| c.id == 2), "chunk 2 under 0x82");
        assert!(chunks.iter().any(|c| c.id == formats::save::CHUNK0_V2) && !chunks.iter().any(|c| c.id == 0), "chunk 0 under 0x80 (run 82 v)");
        // a V2 file of a build before run 82 v (chunk 0 under its own id) still loads, to the same save
        let fan_block = formats::chunks::load_packed_fan(&file).unwrap().1;
        let mut old = chunks.clone();
        old.iter_mut().filter(|c| c.id == formats::save::CHUNK0_V2).for_each(|c| c.id = 0);
        let old_file = formats::save::write::write_packed_fan(&old, fan_block.as_deref()).unwrap();
        assert_ne!(old_file, file);
        let (old_back, _) = formats::save::parse_fan(&old_file).unwrap();
        assert_eq!(save_file(&old_back, None).unwrap(), file, "an old-style V2 save loads and saves in the new layout");
        // chunk 0 under both ids is refused
        let mut both = chunks.clone();
        let c0 = both.iter().find(|c| c.id == formats::save::CHUNK0_V2).unwrap().clone();
        both.push(formats::chunks::Chunk { id: 0, ..c0 });
        assert!(formats::save::parse_fan(&formats::save::write::write_packed_fan(&both, fan_block.as_deref()).unwrap()).is_err());
        let (back, fan) = formats::save::parse_fan(&file).unwrap();
        assert!(fan.is_some());
        assert_eq!(save_file(&back, None).unwrap(), file, "parse ∘ write");
        let c = &back.game.city;
        assert_eq!((c.blocks_w, c.blocks_h, c.slots.len(), c.blocks.len()), (80, 64, 81 * 65, 5120));
        let far = &c.blocks[63 * 80 + 79].tiles[24];
        assert_eq!((far.base.b_4, far.base.b_5), (399, 319));
        let j = &c.blocks[63 * 80 + 79].tiles[0];
        assert!(matches!(j.body, formats::save::city::TileBody::Kind0B { bits_30, .. } if bits_30 >> 5 == 64 * 81 + 79 && bits_30 & 0x1F == 0b10110));
        assert_eq!(c.slots[64 * 81 + 79].map(|s| (s.x, s.y)), Some((395, 315)));
        assert_eq!((back.game.chunk0.history.len(), back.game.chunk0.g_14d8, back.game.chunk0.g_14d9), (80, 260, 269));
        // the runtime map reads the wide tile and its junction index
        let m = crate::map::Map::from_world(&World::from_save(back.clone(), tables.clone()));
        assert_eq!(m.own_xy(399, 319), Some((399, 319)));
        assert_eq!(m.tile(395, 315).map(|t| (t.bits30 >> 5) & MapSize::new(80, 64).junction_index_mask()), Some(64 * 81 + 79));

        // the World: wide values in the object chunks, the report, chunk 12 and chunk 19
        let raw = back.raw.clone();
        let seed = back.game.city.seed;
        let mut w = World::from_save(back, tables.clone());
        let n = w.objects.len() as u32;
        let actor = (0..n).map(crate::world::ObjId).find(|&o| w.obj(o).data.actor().is_some()).expect("an actor");
        let a = w.obj_mut(actor).data.actor_mut().unwrap();
        (a.f_3e, a.f_3f) = (Coord(301), Coord(287));
        let car = (0..n).map(crate::world::ObjId).find(|&o| w.obj(o).data.vehicle().is_some()).expect("a vehicle");
        {
            use crate::world::ObjData::*;
            let v = match &mut w.obj_mut(car).data {
                Tram(b) => &mut b.base,
                Train(b) => &mut b.base,
                TrainCarriage(b) => &mut b.base,
                Vehicle0B(b) => &mut b.base,
                Truck(b) => &mut b.base,
                Car(b) => &mut b.base,
                _ => unreachable!(),
            };
            (v.tiles.0[0].x, v.tiles.0[0].y) = (CoordOr(255), CoordOr(311));
        }
        w.game.report.entries.push(Entry { kind: 1, v0: 7, data: EntryData::Plain { d: 333, e: 300 } });
        w.gangs[0].tiles.tiles_1dc.push([350, 299]);
        let delivery = w.gangs.iter_mut().flat_map(|g| g.deliveries.iter_mut()).next().map(|d| {
            (d.f_9, d.f_a, d.f_b, d.f_c) = (256, 257, 398, 318);
        });
        w.map_markers.markers.push(crate::map_markers::MapMarker { script: [-1, -1], step: 0, tile: Some((270, 280)), at: [Some((271, 280)), None], f_14: 0, f_1c: 0, b_20: 0 });
        let mut out = w.to_save(raw.clone());
        out.game.city.seed = seed;
        let f1 = save_file(&out, None).unwrap();
        let (s2, _) = formats::save::parse_fan(&f1).unwrap();
        let w2 = World::from_save(s2, tables);
        let mut out2 = w2.to_save(raw);
        out2.game.city.seed = seed;
        let f2 = save_file(&out2, None).unwrap();
        assert!(f1 == f2, "World: load -> save is byte-identical");
        let a = w2.obj(actor).data.actor().unwrap();
        assert_eq!((a.f_3e, a.f_3f), (Coord(301), Coord(287)));
        let v = w2.obj(car).data.vehicle().unwrap();
        assert_eq!((v.tiles.0[0].x, v.tiles.0[0].y), (CoordOr(255), CoordOr(311)), "column 255 is a tile, not 'none'");
        assert!(matches!(w2.game.report.entries.last().map(|e| &e.data), Some(EntryData::Plain { d: 333, e: 300 })));
        assert!(w2.gangs[0].tiles.tiles_1dc.contains(&[350, 299]));
        if delivery.is_some() {
            let d = w2.gangs.iter().flat_map(|g| g.deliveries.iter()).next().unwrap();
            assert_eq!((d.f_9, d.f_a, d.f_b, d.f_c), (256, 257, 398, 318));
        }
        assert!(w2.map_markers.markers.iter().any(|m| m.tile == Some((270, 280)) && m.at[0] == Some((271, 280))));
    }
}
