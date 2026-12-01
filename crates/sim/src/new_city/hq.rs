// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gang_place_hqs` 0x6566A0 (thunk at 0x65640B in `Game_new_city`; docs/systems/new_city.md "0x6566A0 gang
//! HQs"): the RNG side of the pass, draw-exact against the emulated `Game_new_city` of seed 1 (test
//! `new_city_rust_map`). The HQ search itself (quadrant BitGrids, `BitGrid_mean_cell`, `Spiral_walk`) draws
//! nothing; per gang the draws are the lieutenant, the HQ tile and the attitude pass:
//!
//! 1. once, before gang 0: `rand() & 3` (dropped);
//! 2. the lieutenant (`Hood1C_ctor`, virtual `+0x0C` 0x4C3D60 = [`hood_init`] 0x6F1BE0 for type 0x1C), then in the
//!    pass `+0x28 &= ~1`, `Body_reroll` (sex 0), `Name_pick` (kind `+0x28 >> 1 & 0xF`, sex 0, 2 draws),
//!    `+0x9C = (rand() & 0x7F) + 0x40` (sign-kept `abs`, as the decompile: `rand()` is never negative);
//! 3. the HQ tile: `TileKind2_ctor` 0x6EC160 (`+0x5C = rand() % 41 + 80`, 1 draw) and `TileKind2_set_type`
//!    0x6EC500(10) (type `+0x54` = 10; 0x78 is the object's size) (`Look_generate(0xD, 0, 2, 2)`, 3 draws:
//!    [`crate::new_business::look_generate`]);
//! 4. the attitude pass (6579F4): one `rand() % m` per building controller of type 0x0F within distance band 10
//!    of the HQ ([`super::hq_band`]). `TODO`: needs the controllers on the Rust map (not recorded by
//!    `StreetTiles`) and the HQ position; the test skips these draws by the emulator's counts.

use crate::person::{body_reroll, hoodbase_init, IllegalConsts, PersonWorld};
use crate::rng::GameRng;
use formats::tables::constants::Constants;
use formats::tables::hoods::CharacterGeneration;

/// What `Hood_init` 0x6F1BE0 sets (the fields the new city needs later; attitudes `+0x20` are recomputed by the
/// caller's virtual `+0x78`, not stored here).
#[derive(Clone, Debug, Default)]
pub struct HoodInit {
    pub id: i32,
    pub flags: u8,
    pub face: (u8, u8),
    pub body: u32,
    pub sprite: i16,
    pub facing: u8,
    pub home: Option<(i16, i16)>,
    pub pos: Option<(i16, i16)>,
    pub nickname: u8,
    pub loyalty: u8,
    pub intelligence: u8,
    pub skills: [u8; 10],
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    /// The `Character Generation` type `HoodGen_roll` used.
    pub gen_type: usize,
    /// `+0x44` (the `Civilian_init` draw; run 33 C, for the World objects).
    pub b44: u8,
}

/// `Hood_init` 0x6F1BE0 (virtual `+0x0C` of the hood classes; reached from `Hood1C` 0x4C3D60): `HoodBase_init`
/// 0x460640 (no hostility floor); `Body_reroll` 0x666CC0 (the HoodBase sex); `HoodGen_roll(-1)` 0x4F2730 (type,
/// intelligence, 10 skills: 12 draws); facing `+0x60 = rand() % 3 + 1`; per gang hostility
/// `HOOD_HOSTILITY_BASE + rand() % RANGE` (byte) and fear `HOOD_FEAR_BASE + rand() % RANGE` (clamped).
/// Same order as `population_week`'s 0x1D init (emulator, seed 1: 579 / 239 / 553 / 401 draws for the four
/// lieutenants including step 2's extra draws).
pub fn hood_init(
    w: &mut PersonWorld,
    cg: &CharacterGeneration,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    person_type: u8,
    rng: &mut GameRng,
) -> HoodInit {
    hood_init_type(w, cg, k, ic, nicknames, person_type, None, rng)
}

/// `Hood_init_type` 0x6F1CD0(t): [`hood_init`] with `HoodGen_roll(t)` (`Character Generation` type `t` given, no
/// type draw; `None` = `Hood_init`'s −1). Both skip the facing draw only for a weapon byte `+0xC4` of 9 / 10, which
/// a new hood never has (the check reads the weapon, not the generation type).
#[allow(clippy::too_many_arguments)]
pub fn hood_init_type(
    w: &mut PersonWorld,
    cg: &CharacterGeneration,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    person_type: u8,
    gen_type: Option<usize>,
    rng: &mut GameRng,
) -> HoodInit {
    let base = hoodbase_init(w, person_type, ic, nicknames, None, |_, _, _| 0, rng);
    let c = &base.civilian;
    let kind = base.flags >> 1;
    let sex = base.flags & 1 != 0;
    let (body, s) = body_reroll(&w.bodies, &w.sprites, kind, sex, person_type, rng);
    let r = crate::hoods::roll(cg, gen_type, true, rng);
    let facing = (rng.below(3) + 1) as u8;
    let mut n = HoodInit {
        id: c.actor.id,
        flags: base.flags,
        face: base.face,
        body,
        sprite: s.wrapping_sub(s % 4).wrapping_add(i16::from(facing)),
        facing,
        home: c.home,
        pos: c.pos,
        nickname: base.b70,
        loyalty: base.loyalty,
        intelligence: r.intelligence,
        skills: r.skills.unwrap_or_default(),
        gen_type: r.kind,
        b44: c.actor.b44,
        ..HoodInit::default()
    };
    for g in 0..4 {
        n.hostility[g] = k.hood_hostility_base.wrapping_add(rng.below(k.hood_hostility_range)) as u8;
        n.fear[g] = (k.hood_fear_base + rng.below(k.hood_fear_range)).clamp(0, 255) as u8;
    }
    n
}

/// The gang lieutenant of the HQ pass (0x6566A0 after `Hood1C_ctor`): [`hood_init`] (type 0x1C), `+0x28 &= ~1`,
/// `Body_reroll` (sex 0, type 0x1C), `Name_pick` (sex 0), `+0x9C = (rand() & 0x7F) + 0x40`. Hostility (vt `+0x68`)
/// and fear (`Actor_set_gang_attr2`) towards his gang `g` (the pass's gang loop counter, Ghidra `local_3c`) = 0x80,
/// intelligence `+0x80` = 0x80 and the fixed skills `+0xAC..+0xB5`
/// ([`super::week_tail::LIEUTENANT_SKILLS`]) take no draws; then `Gang_add_member` (wage = demand = 96).
pub fn lieutenant_init(
    w: &mut PersonWorld,
    cg: &CharacterGeneration,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    g: usize,
    rng: &mut GameRng,
) -> HoodInit {
    let mut n = hood_init(w, cg, k, ic, nicknames, 0x1C, rng);
    n.flags &= !1;
    let kind = n.flags >> 1;
    let (body, sprite) = body_reroll(&w.bodies, &w.sprites, kind, false, 0x1C, rng);
    n.body = body;
    n.sprite = sprite;
    n.face = crate::new_business::face_pick(&mut w.faces[(kind & 0xF) as usize], false, rng);
    n.hostility[g & 3] = 0x80;
    n.fear[g & 3] = 0x80;
    n.loyalty = ((rng.next() & 0x7F) + 0x40) as u8;
    n.intelligence = super::week_tail::LIEUTENANT_INTELLIGENCE;
    n.skills = super::week_tail::LIEUTENANT_SKILLS;
    n
}

/// The HQ tile's draws (`TileKind2_ctor` 0x6EC160 then `TileKind2_set_type` 0x6EC500(10); 0x78 is the
/// object size): returns
/// `+0x5C = rand() % 41 + 80`; the look goes to `look`.
pub fn hq_tile(looks: &crate::new_business::LookTables, look: &mut crate::new_business::Look, rng: &mut GameRng) -> u8 {
    let b5c = (rng.below(41) + 80) as u8;
    crate::new_business::look_generate(looks, look, 0xD, 0, 2, 2, rng);
    b5c
}

/// What the HQ search reads of the tables: the profit group `+0x34` of each economics record (game `+0x9E0`), the
/// income groups table (game `+0x9F0`, `rows[land value >> 4][group]`) and `category_start[3]` of the look
/// tables (a kind-3 tile's business record = its look record minus that).
pub struct HqTables<'a> {
    pub profit_group: Vec<u8>,
    pub income: &'a formats::tables::economics::LandValueTable,
    pub look_base3: i32,
}

/// The HQ one gang gets ([`find_hq`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HqSite {
    /// The building turned into the HQ (its controller becomes the lieutenant): a house (kind 9, new look 0x55) or
    /// a business (kind 3, look 0x76 / 0x71 / 0x6C for income group 15 / 16 / 17).
    pub building: (i32, i32),
    /// Its block's centre tile (kind 1, becomes the `TileKind2` HQ, type 10): gang `+0x2D0` / `+0x2D6`, sub 0x30/0x30.
    pub centre: (i32, i32),
    /// The income group of a business building (`local_58`), 0 for a house.
    pub group: i32,
}

/// The gang's quadrant (`BitGrid_set_rect`, inclusive, in blocks): 0 (0,0)-(20,16), 1 (20,0)-(40,16),
/// 2 (0,16)-(20,32), 3 (20,16)-(40,32). Rectangle i is set in the gang grid `(r + i) & 3` (disassembly
/// 0x65672A..0x656890: `LEA ESI, [EBP + ((r + i) & 3) * 0x10 - 0x108]`) and gang g reads grid g, so gang g takes
/// quadrant `(g - r) & 3`, r = the pass's first draw `rand() & 3` (seed 1: r = 2, HQ blocks (11,21) (29,21) (1,9)
/// (30,6) in the emulator's end map; `(g + r)` and `g ^ r` agree there, not for r = 1 / 3).
pub fn quadrant_of(g: usize, r: i32) -> usize {
    (g as i32 - r).rem_euclid(4) as usize
}

/// The first area index of the Fan start areas of a game of more than four gangs (run 82 y, owner answer 4 of
/// 2026-11-21, docs/fan_eight_gangs.md section 5): area `AREA8 + c` is the cell `c` of a 4 × 2 grid (column `c % 4`,
/// row `c / 4`). The quadrants 0..3 are the original's.
pub const AREA8: usize = 16;

/// The 4 × 2 cells (column, row) the gangs of a game of 5..8 gangs take, in this spread order (owner answer 4):
/// the four corners, then (2, 0), (1, 1), (1, 0), (2, 1).
pub const SPREAD8: [(usize, usize); 8] = [(0, 0), (3, 1), (3, 0), (0, 1), (2, 0), (1, 1), (1, 0), (2, 1)];

/// The search area of gang `g` in a game of `gangs` gangs: the original's quadrant ([`quadrant_of`]) with up to
/// four gangs, else [`AREA8`] + the cell of [`SPREAD8`] slot `(g - r) mod gangs`.
pub fn area_of(g: usize, r: i32, gangs: usize) -> usize {
    if gangs <= 4 {
        quadrant_of(g, r)
    } else {
        let (c, row) = SPREAD8[(g as i32 - r).rem_euclid(gangs as i32) as usize];
        AREA8 + row * 4 + c
    }
}

/// The blocks (inclusive rectangle) of search area `q`: quadrant `q` < 4 (half the city's size: 20 × 16 for the
/// exe's fixed 40 × 32; a Fan large city passes its own size, owner answer Q5), a cell of the Fan 4 × 2 grid for
/// `q` ≥ [`AREA8`] (exclusive of the next cell, so the cells do not overlap).
pub fn area_rect(size: crate::map_size::MapSize, q: usize) -> (i32, i32, i32, i32) {
    let (bw, bh) = (size.blocks_w as i32, size.blocks_h as i32);
    if q >= AREA8 {
        let (c, r) = (((q - AREA8) % 4) as i32, ((q - AREA8) / 4) as i32);
        (c * bw / 4, r * bh / 2, (c + 1) * bw / 4 - 1, (r + 1) * bh / 2 - 1)
    } else {
        let (qw, qh) = (bw / 2, bh / 2);
        let (x0, y0) = ((q as i32 & 1) * qw, (q as i32 >> 1) * qh);
        (x0, y0, x0 + qw, y0 + qh)
    }
}

fn in_quadrant(size: crate::map_size::MapSize, q: usize, bx: i32, by: i32) -> bool {
    let (x0, y0, x1, y1) = area_rect(size, q);
    (x0..=x1).contains(&bx) && (y0..=y1).contains(&by)
}

/// Candidate blocks (the 40 x 32 grid): types 0..3 with land value 0x31..0x3E, types 0x0F..0x12 with 0x51..0x5E.
fn candidate_block(map: &crate::map::Map, bx: i32, by: i32) -> bool {
    map.block(bx, by).is_some_and(|b| match b.kind {
        0..=3 => (0x31..0x3F).contains(&b.density),
        0x0F..=0x12 => (0x51..0x5F).contains(&b.density),
        _ => false,
    })
}

fn own_anchor_39(t: &crate::map::Tile) -> bool {
    (t.kind == 3 || t.kind == 9) && t.anchor.is_none()
}

/// The HQ search of 0x6566A0 for quadrant `q` with game `+0x25BD` = 0 (no draws): [`find_hq_near`] without the
/// start move.
pub fn find_hq(map: &crate::map::Map, t: &HqTables, q: usize, taken: &[(i32, i32)]) -> Option<HqSite> {
    find_hq_near(map, t, q, taken, None)
}

/// The radius of the HQ search's start move by game `+0x25BD` (Opponents): 1 / 3 -> 20, 2 -> 50, else none
/// (0x656A97..0x656AB9).
pub fn hq_start_radius(opponents: u8) -> Option<i32> {
    match opponents {
        1 | 3 => Some(20),
        2 => Some(50),
        _ => None,
    }
}

/// `Tile_anchor` 0x5C4610 on the new-city Map, for [`find_hq_near`]'s `Pos_random_near`: a linked kind-3 / 9 part
/// gives its anchor (`Tile::anchor` is the absolute tile; before run 21 it was added to the block origin again), kind 8 `path::kind8_anchor`, kinds 6 / 7 `path::kind67_anchor`, any other tile itself.
pub fn map_tile_anchor(map: &crate::map::Map, x: i32, y: i32) -> (i32, i32) {
    match map.tile(x, y) {
        Some(t) if (t.kind == 3 || t.kind == 9) && t.anchor.is_some() => {
            let (a, b) = t.anchor.unwrap();
            (i32::from(a), i32::from(b))
        }
        Some(t) if t.kind == 8 => crate::path::kind8_anchor(map, x, y, t.sub44),
        Some(t) if t.kind == 6 || t.kind == 7 => crate::path::kind67_anchor(map, x, y, t.kind, t.sub44),
        _ => (x, y),
    }
}

/// The start move of one HQ search (for probes): the mean cell, where `Pos_random_near` put it, the generator
/// before / after and every tile the move looked at (`StreetMap::tile` calls, in order).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NearTrace {
    pub mean: (i32, i32),
    pub moved: (i32, i32),
    pub seed_before: u32,
    pub seed_after: u32,
    pub tiles: Vec<(i16, i16)>,
}

struct Recording<'a> {
    inner: crate::gang_ai_recruit::Streets<'a>,
    tiles: std::cell::RefCell<Vec<(i16, i16)>>,
}

impl crate::behaviour::StreetMap for Recording<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<crate::behaviour::TileView> {
        self.tiles.borrow_mut().push((x, y));
        self.inner.tile(x, y)
    }
    fn door_on_side(&self, building_type: i16, side: u8) -> bool {
        self.inner.door_on_side(building_type, side)
    }
    fn street_kind_used(&self, kind: u8) -> bool {
        self.inner.street_kind_used(kind)
    }
    fn rule_tiles(&self) -> (i16, i16) {
        self.inner.rule_tiles()
    }
}

/// The HQ search's start (`BitGrid_mean_cell` 0x411FF0 of the quadrant's candidate tiles, see [`find_hq_near`]
/// step 1); `None` when there is none (the original divides by zero).
pub fn start_cell(map: &crate::map::Map, t: &HqTables, q: usize) -> Option<(i32, i32)> {
    let size = map.rule_size();
    let (w, h) = (size.tiles_w() as i32, size.tiles_h() as i32);
    let rec_of = |tile: &crate::map::Tile| i32::from(tile.building_type) - t.look_base3;
    let (mut sx, mut sy, mut n) = (0u32, 0u32, 0u32);
    for x in 0..w {
        for y in 0..h {
            if !in_quadrant(size, q, x / 5, y / 5) {
                continue;
            }
            let Some(mut tile) = map.tile(x, y) else { continue };
            // a linked kind-3 / 9 part (vtable 0x781260) forwards virtual +0x20 (kind) and +0x12C (record +0x44)
            // to its anchor: every tile of a 0x39 / 0x5B / 0x7C business counts (run 21)
            if let Some((a, b)) = tile.anchor {
                if let Some(at) = map.tile(i32::from(a), i32::from(b)) {
                    tile = at;
                }
            }
            let hit = match tile.kind {
                3 => matches!(rec_of(tile), 0x39 | 0x5B | 0x7C),
                8 => tile.sub44 == 2,
                _ => false,
            };
            if hit {
                sx += x as u32;
                sy += y as u32;
                n += 1;
            }
        }
    }
    if n == 0 {
        if q >= AREA8 {
            // a Fan 4 × 2 cell without such a business: its centre (the original's quadrants always have one)
            let (x0, y0, x1, y1) = area_rect(size, q);
            return Some(((x0 + x1) * 5 / 2 + 2, (y0 + y1) * 5 / 2 + 2));
        }
        return None;
    }
    Some(((sx / n) as i32, (sy / n) as i32))
}

/// The start move of the HQ search with Opponents 1..3: `Pos_random_near` 0x60B040 (radius `r`) from `start` on
/// the Map with [`map_tile_anchor`], traced.
pub fn start_move(map: &crate::map::Map, start: (i32, i32), r: i32, rng: &mut crate::rng::GameRng) -> NearTrace {
    let mut p = crate::behaviour::Pos { x: start.0 as i16, y: start.1 as i16, sx: 0, sy: 0 };
    let streets = Recording { inner: crate::gang_ai_recruit::Streets(map), tiles: Default::default() };
    let seed_before = rng.seed;
    crate::gang_ai_handlers7::pos_random_near(rng, &streets, &|x, y| map_tile_anchor(map, x, y), &mut p, r);
    NearTrace {
        mean: start,
        moved: (i32::from(p.x), i32::from(p.y)),
        seed_before,
        seed_after: rng.seed,
        tiles: streets.tiles.into_inner(),
    }
}

/// The HQ search of 0x6566A0 for quadrant `q`. `near` = `(radius, rng)` when game `+0x25BD` is 1..3: the start
/// cell (the mean below) is moved first by `Pos_random_near` 0x60B040 (`gang_ai_handlers7::pos_random_near` on the
/// Map with [`map_tile_anchor`]; decompiled 0x656A97, run 20; Opponents 1 draw-exact against EmuNewCity4 in run 21,
/// test `new_city_ai::opponents1_golden`; radius 50 (Opponents 2) in run 22, `opponents2_golden`).
///
/// 1. Every tile of the quadrant's blocks that is kind 3 with business record 0x39 / 0x5B / 0x7C (virtual `+0x12C`
///    = byte `+0x44`; a linked part answers both for its anchor) or kind 8 of subtype 2 is set in a 200 x 160
///    grid; the start is its mean cell (`BitGrid_mean_cell` 0x411FF0, [`start_cell`]).
/// 2. Repeatedly `Spiral_walk` 0x60AD60 from the last cell with callback 0x6697D0 (the first cell not yet
///    visited whose tile is kind 3 / 9 and its own anchor) -> visited; the cell counts when its block is in the
///    quadrant and a candidate block, and: kind 3 with income group (record's profit group, block land value) of
///    15..17 and its block centre kind 1, or (the tile, or for such a business its centre) kind 9 with centre
///    kind 1.
///
/// `taken`: the HQ buildings of the gangs before (tile positions). After each HQ the pass clears the blocks within
/// 10 of the HQ's block (`BitGrid_clear_rect` 0x413090(bx - 10, by - 10, bx + 10, by + 10), inclusive) from the
/// candidate grid, so a later gang's walk skips them (seed 1: gang 2's walk would take the house (8, 82) in block
/// (1, 16), 10 rows from gang 0's HQ block (11, 21); the emulator takes (6, 47)).
pub fn find_hq_near(
    map: &crate::map::Map,
    t: &HqTables,
    q: usize,
    taken: &[(i32, i32)],
    near: Option<(i32, &mut crate::rng::GameRng, Option<&mut Option<NearTrace>>)>,
) -> Option<HqSite> {
    let size = map.rule_size();
    let (w, h) = (size.tiles_w() as i32, size.tiles_h() as i32);
    let rec_of = |tile: &crate::map::Tile| i32::from(tile.building_type) - t.look_base3;
    let mut cur = start_cell(map, t, q)?;
    if let Some((r, rng, trace)) = near {
        let tr = start_move(map, cur, r, rng);
        cur = tr.moved;
        if let Some(t) = trace {
            *t = Some(tr);
        }
    }
    let mut visited = vec![false; (w * h) as usize];
    let centre_of = |(x, y): (i32, i32)| (x - x % 5 + 2, y - y % 5 + 2);
    for _ in 0..w * h {
        let mut found = None;
        crate::territory::ring_walk(cur.0, cur.1, w, h, |x, y| {
            if x < 0 || y < 0 || x >= w || y >= h || visited[(y * w + x) as usize] {
                return true;
            }
            if map.tile(x, y).is_some_and(own_anchor_39) {
                found = Some((x, y));
                return false;
            }
            true
        });
        let c = found?;
        visited[(c.1 * w + c.0) as usize] = true;
        cur = c;
        let (bx, by) = (c.0 / 5, c.1 / 5);
        // (a Fan 4 × 2 cell is 10 blocks wide: the clearing keeps the earlier HQs' own cells only, 3 blocks)
        let clear = if q >= AREA8 { 3 } else { 10 };
        let cleared = taken.iter().any(|&(hx, hy)| (bx - hx / 5).abs() <= clear && (by - hy / 5).abs() <= clear);
        if !(in_quadrant(size, q, bx, by) && candidate_block(map, bx, by)) || cleared {
            continue;
        }
        let mut tile = map.tile(c.0, c.1)?;
        let centre = centre_of(c);
        let mut group = 0;
        let mut ok = false;
        if tile.kind == 3 {
            let land = map.block(bx, by).map_or(0, |b| b.density);
            let gp = t.profit_group.get(rec_of(tile).max(0) as usize).copied().unwrap_or(0);
            group = t.income.rows.get(usize::from(land >> 4)).and_then(|r| r.get(usize::from(gp))).map_or(0, |&v| i32::from(v));
            if (15..=17).contains(&group) {
                tile = map.tile(centre.0, centre.1)?;
                ok = tile.kind == 1;
            }
        }
        if tile.kind == 9 {
            ok = map.tile(centre.0, centre.1).is_some_and(|ct| ct.kind == 1);
        }
        if ok {
            return Some(HqSite { building: c, centre, group });
        }
    }
    None
}

/// The building controllers the attitude pass reads, in its order (x outer 0..199, y inner 0..159): tiles of kind
/// 1..10 that are their own anchor and whose controller is of type 0x0F. On a new city these are the owners the
/// generator made: every kind-3 anchor and kind-9 tile, and of kind 7 (charity `+0x44`) every type-0 tile and the
/// top-left tile of a type-2 building (type 1 has none). Seed 1 (emulator map after 0x53B0A0, controller `+0x2C`):
/// 1605 + 487 + 9 (8 type 0, 1 type 2). `exclude`: the HQ buildings so far (their controller is now the lieutenant,
/// type 0x1C). Builders (run 48 E): `TileKind7_setup` 0x55E8B0(type) makes the owner only for type 0, and every
/// type-0 tile comes from it (0x54D850, 0x54E450, 0x54FA60 pass 0, 0x556110 its argument; 0x55EBE0 is only called with 1 / 2); type 1
/// (`Block_set_type` 0x545A40: 0x55EBE0(1) + 0x55E8B0(1)) none; type 2 (0x545A40 case 0x38: 0x55E8B0(2) on slot 7,
/// then 0x55EBE0(2) on the empty inner 3 × 3 slots) none there. The writer of the type-2 top-left owner is not
/// identified, but the result is checked (run 49 E): the owners (game list `+0x27C`: count, order, ids, positions,
/// `Actor_init` values, every other saved field) equal the emulator's on the 12 `run34_newcity` goldens (list O)
/// and `run33_newcity::actor_bits_against_emulator_objects`; kind-7 `Tile_anchor` (`kind67_anchor`) is taken as the
/// tile itself; every owner is of type 0x0F (all 2199 / 2097 owners of nc33c s2 / opp2 are).
pub fn controllers(map: &crate::map::Map, exclude: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    // run 82 k: the exe's 200 x 160 (`MapSize::FIXED`) on its own size, a Fan large city's whole map (before, the
    // owners of a Huge city were made only in its top-left 40 x 32 blocks: every other building had no controller)
    let (tw, th) = map.rule_size().tiles();
    for x in 0..tw as i32 {
        for y in 0..th as i32 {
            let Some(t) = map.tile(x, y) else { continue };
            let k7 = |cx: i32, cy: i32| map.tile(cx, cy).is_some_and(|c| c.kind == 7 && c.sub44 == 2);
            let owned = own_anchor_39(t)
                || (t.kind == 7 && (t.sub44 == 0 || (t.sub44 == 2 && !k7(x - 1, y) && !k7(x, y - 1))));
            if owned && !exclude.contains(&(x, y)) {
                out.push((x, y));
            }
        }
    }
    out
}

/// One attitude change of the pass: the controller at `pos` gets virtual `+0x68(gang, change)` and then
/// `Actor_set_gang_attr2(gang, hostility + base)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HqAttitude {
    pub pos: (i32, i32),
    pub change: i32,
    pub base: i32,
}

/// The attitude pass (6579F4) of one gang: per controller the band `Pos_distance / 0x1E0` between the HQ centre
/// (sub 0x30, 0x30) and the controller's tile (sub 0x30, 0x30: the local Pos `EBP-0x68` is made by `Pos_ctor`
/// 0x606340 at 0x656725 (−1, −1, 0x30, 0x30) and only its x / y are written at 0x657935) ->[`super::hq_band`] `(m, base)`: `rand() % m`;
/// bands >= 11 call virtual `+0x6C(gang, 2 band)` (no draw; returned with `change` = -band, `base` 0).
///
/// `size` is the map's [rule size](crate::map_size::MapSize::rule_size): `MapSize::FIXED` on every city of the
/// original's size (the exe's band of one block, 0x1E0, byte for byte). On a Fan large city (run 82 q) a band is
/// one block × (city width / 40), so the friendly bands 0..10 and the `2 band` hostility of the farther owners
/// cover the same share of the city as on the original's (Huge: two blocks a band). Before, a Huge city's owners
/// beyond 10 blocks of an HQ (about four fifths of the city) were hostile to every gang, and the Fan Recruitment
/// Office (respect = 128 − the area's average attitude) found the locals hostile almost everywhere.
pub fn attitude_pass(
    ctl: &[(i32, i32)],
    centre: (i32, i32),
    size: crate::map_size::MapSize,
    rng: &mut GameRng,
) -> Vec<HqAttitude> {
    let hq = crate::succession::Pos { x: centre.0 as i16, y: centre.1 as i16, sx: 0x30, sy: 0x30 };
    let fixed_w = crate::map_size::MapSize::FIXED.blocks_w as i32;
    let rule_w = (size.rule_size().blocks_w as i32).max(fixed_w);
    ctl.iter()
        .map(|&(x, y)| {
            let p = crate::succession::Pos { x: x as i16, y: y as i16, sx: 0x30, sy: 0x30 };
            // floor(d · 40 / (0x1E0 · w)) is floor(d / 0x1E0) when w = 40
            let band = crate::succession::pos_distance(p, hq) * fixed_w / (0x1E0 * rule_w);
            match super::hq_band(band) {
                Some((m, base)) => HqAttitude { pos: (x, y), change: rng.next() % m, base },
                None => HqAttitude { pos: (x, y), change: -band, base: 0 },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_size::MapSize;

    /// Run 82 q: the attitude bands of a Fan large city are one block × (width / 40): an owner 15 blocks (75
    /// tiles) east of the HQ is in band 15 on the original's size (no draw, `2 · 15` more hostility) and in band 7
    /// on Huge (a friendly band: one draw). On the original's size the band is the exe's `distance / 0x1E0` for
    /// every distance.
    #[test]
    fn attitude_bands_scale_on_a_large_city() {
        let centre = (100, 100);
        let ctl = [(175, 100), (102, 100), (100, 160)];
        let mut r = GameRng::new(7);
        let o = attitude_pass(&ctl, centre, MapSize::ORIGINAL, &mut r);
        assert_eq!(o[0].change, -15);
        assert!(o[1].change >= 0 && o[2].change == -12);
        let mut h = GameRng::new(7);
        let o = attitude_pass(&ctl, centre, MapSize::HUGE, &mut h);
        assert!(o[0].change >= 0 && o[1].change >= 0 && o[2].change >= 0, "{o:?}");
        let far = attitude_pass(&[(100, 100 + 5 * 30)], centre, MapSize::HUGE, &mut h);
        assert_eq!(far[0].change, -15);
        // the original's size: floor(d / 0x1E0) for every distance (also a small test map: FIXED)
        for dx in 0..200 {
            let p = (100 + dx, 100);
            let d = crate::succession::pos_distance(
                crate::succession::Pos { x: p.0 as i16, y: 100, sx: 0x30, sy: 0x30 },
                crate::succession::Pos { x: 100, y: 100, sx: 0x30, sy: 0x30 },
            );
            for size in [MapSize::ORIGINAL, MapSize::new(10, 8)] {
                let a = attitude_pass(&[p], centre, size, &mut GameRng::new(1))[0];
                if d / 0x1E0 >= 11 {
                    assert_eq!(a.change, -(d / 0x1E0));
                } else {
                    assert!(a.change >= 0);
                }
            }
        }
    }
}
