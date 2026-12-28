// SPDX-License-Identifier: GPL-3.0-or-later
//! The candidate list of Rob Business, 0x6911E0 (node 12: `crate::gang_ai_handlers5::rob_business`), and the
//! goal-tree handler Obtain Info (29, 0x6761B0) (docs/systems/gang_ai_handlers7.md), checked against the emulated
//! original (tools/handlers7case.py).

use crate::behaviour::{building_enterable, Pos, StreetMap};
use crate::gang_ai_goals::{info_search_budget, info_search_radius};
use crate::plans::{gbit, gcentre, gset};
use formats::save::objects::BitGrid;
use crate::gang_ai_handlers5::RobCandidate;
use crate::gang_ai_recruit::{centre_search, saved_tile, tile_of_gang, Streets};
use crate::rng::GameRng;
use crate::world::{Ref, World};
use formats::save::city::TileBody;

// ---------------------------------------------------------------------------------------------------------------
// Rob Business candidates (0x6911E0)

/// What 0x6911E0 reads of the robbing gang and the police chief.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RobScan {
    /// Map size in blocks (game `+0x2C8` / `+0x2CC`).
    pub blocks: (i32, i32),
    /// Our gang's slot (`+0xF8`; `Game_gang_by_index` 0x666AC0 gives our own object for it).
    pub me: usize,
    /// Gang `+0x4BA` (temper; 2 skips the rival-territory test).
    pub temper: u8,
    /// Gang `+0x4BB + g` (stance towards gang g; 3 / 4 = Aggression / War), one per gang slot in play.
    pub stance: Vec<u8>,
    /// `Actor_attitude` 0x5A4400 of the police chief (game `+0x29C`, actor `+0x48`) towards gangs 0..3 (one per gang
    /// slot in play: `World::gang_bytes`, run 82 y).
    pub chief: Vec<u8>,
}

/// The tile virtuals 0x6911E0 reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RobTile {
    /// Virtual `+0x20`.
    pub kind: u8,
    /// `Tile_anchor` 0x5C4610 of the tile's position (kind 3: itself, or the linked record's `+4/+5`).
    pub anchor: (i32, i32),
    /// Virtual `+0x68` (`Tile_controller_gang` 0x61FC30: 0xF = nobody), as a byte.
    pub ctrl: u8,
    /// Virtual `+0xE4` (security, 0x524720).
    pub security: u8,
}

/// The world behind 0x6911E0 (the World handlers and the emulator-golden test implement it).
pub trait RobMap {
    /// Bit (bx, by) of gang slot g's territory grid `+0x54C`.
    fn in_territory(&self, g: usize, bx: i32, by: i32) -> bool;
    /// Block bytes `+0x6A..+0x6D` (named `patrol` here before the meaning was known): the number of the block's tiles
    /// owned by gang 0..3 (`Tile_set_owner` 0x526570 counts the old owner −1 / the new +1; read as "gang present"
    /// by 0x6DEAE0 and `Gang_week_update`; run 49 c3, docs). Non-zero = set.
    fn patrol(&self, bx: i32, by: i32) -> crate::gang_slots::GangBytes;
    fn tile(&self, x: i32, y: i32) -> RobTile;
    /// Run 82 aj: [`RobMap::tile`] where `anchor`, `ctrl` and `security` may be left out of a tile whose kind is
    /// not 3, and `security` of every tile (asked by [`RobMap::security`] when needed).
    fn tile_head(&self, x: i32, y: i32) -> RobTile {
        self.tile(x, y)
    }
    /// Run 82 aj: the `security` of [`RobMap::tile`].
    fn security(&self, x: i32, y: i32) -> u8 {
        self.tile(x, y).security
    }
    /// `Pos_street_tile_near` 0x609F40(our slot) at (x, y) (draws).
    fn street(&mut self, x: i32, y: i32) -> bool;
}

/// 0x6911E0: the police chief's attitudes `[127 ("nobody"), a0, a1, a2, a3]`; `best` = the first strict maximum,
/// its entry is then **zeroed**, `second` = the maximum of the rest. Blocks x outer, y inner: skipped when in our
/// territory; unless temper 2, when in the territory of another gang slot we are not at Aggression / War with
/// (stance 3 / 4); when patrolled for a gang (byte `+0x6A + i` set) whose (zeroed-array) attitude equals `best` or
/// `second`; and, when no patrol byte is set, unless `best` and `second` both differ from 127. In a block the inner
/// tiles (x offset 1..3 outer, y offset 1..3 inner) of kind 3 are taken when `Tile_anchor` gives **the offsets
/// themselves** (bug GA16: the absolute anchor is compared with the in-block offsets, so only block (0, 0) — or
/// a linked tile whose anchor happens to sit at those coordinates — qualifies; `fix_ga16` compares with the tile's
/// position), the controller is nobody (0xF) or a gang other than us at Aggression / War, security < 4 and the
/// street test passes. Appended unless present (never: each tile is seen once). Verified (EmuCases, 23 cases).
pub fn rob_candidates(s: &RobScan, m: &mut dyn RobMap, fix_ga16: bool) -> Vec<(i32, i32)> {
    let mut att: Vec<u8> = std::iter::once(0x7Fu8).chain(s.chief.iter().copied()).collect();
    let mut best = 0u8;
    let mut bi = 0;
    for (i, &a) in att.iter().enumerate() {
        if best < a {
            best = a;
            bi = i;
        }
    }
    att[bi] = 0;
    let second = att.iter().copied().max().unwrap_or(0);
    let stance = |g: u8| s.stance.get(usize::from(g)).copied().unwrap_or(0);
    let mut out: Vec<(i32, i32)> = Vec::new();
    for bx in 0..s.blocks.0 {
        for by in 0..s.blocks.1 {
            if m.in_territory(s.me, bx, by) {
                continue;
            }
            let mut skip = false;
            if s.temper != 2 {
                for g in 0..s.chief.len() as u8 {
                    if usize::from(g) != s.me && m.in_territory(usize::from(g), bx, by) && !matches!(stance(g), 3 | 4) {
                        skip = true;
                    }
                }
            }
            let mut patrolled = false;
            for (i, &p) in m.patrol(bx, by).bytes().iter().enumerate().take(s.chief.len()) {
                if p != 0 {
                    patrolled = true;
                    if best == att[i + 1] || second == att[i + 1] {
                        skip = true;
                    }
                }
            }
            if skip || (!patrolled && (best == 0x7F || second == 0x7F)) {
                continue;
            }
            for a in 1..4 {
                for b in 1..4 {
                    let (x, y) = (bx * 5 + a, by * 5 + b);
                    let t = m.tile_head(x, y);
                    if t.kind != 3 {
                        continue;
                    }
                    let want = if fix_ga16 { (x, y) } else { (a, b) };
                    if t.anchor != want {
                        continue;
                    }
                    let ok = t.ctrl == 0xF || (usize::from(t.ctrl) != s.me && matches!(stance(t.ctrl), 3 | 4));
                    if !ok || m.security(x, y) >= 4 || !m.street(x, y) {
                        continue;
                    }
                    // run 82 aj: (x, y) is new (each block once, each tile of it once): no "already listed" scan
                    out.push((x, y));
                }
            }
        }
    }
    out
}

/// The gang index of a tile controller for `Tile_controller_gang` 0x61FC30: a person of type 0x1C..0x1F gives
/// `+0x84 & 0x1F` (a gang object 0x1E: 0xF00 + its slot; run 49 c, the shipped saves Week 25.011 / 26.012, sds.02,
/// sadasd.01), else 0xF. A boss who was replaced keeps his number, and the shops he ran keep him as controller, so
/// they still count as run by his gang.
pub(crate) fn controller_gang(w: &World, c: Ref) -> u8 {
    let Some(c) = c.obj() else { return 0xF };
    let o = w.obj(c);
    match o.data.entity().map_or(0, |e| e.kind) {
        0x1C..=0x1F => o.data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8),
        _ => 0xF,
    }
}

struct WorldRob<'a> {
    w: &'a World,
    links: std::sync::Arc<crate::world::fast_hash::LinkMap>,
    map: std::sync::Arc<crate::map::Map>,
    rng: GameRng,
    gi: usize,
}

impl WorldRob<'_> {
    fn link(&self, x: i32, y: i32) -> (Ref, Ref) {
        let bw = self.w.game.city.blocks_w as i32;
        self.links.get(&((((y / 5) * bw + x / 5) as u32), ((y % 5) * 5 + x % 5) as u8)).copied().unwrap_or((Ref::Null, Ref::Null))
    }
}

impl RobMap for WorldRob<'_> {
    fn in_territory(&self, g: usize, bx: i32, by: i32) -> bool {
        g < self.w.gang_bytes() && crate::week::gang_alive(self.w, g) && crate::plans::gbit(crate::week::territory_grid(crate::week::gang_data(self.w, g)), bx, by)
    }
    fn patrol(&self, bx: i32, by: i32) -> crate::gang_slots::GangBytes {
        let c = &self.w.game.city;
        c.blocks.get((by * c.blocks_w as i32 + bx) as usize).map_or(crate::gang_slots::GangBytes::ZERO, |b| b.v_6a)
    }
    fn tile(&self, x: i32, y: i32) -> RobTile {
        self.tile_head_full(x, y, true)
    }
    fn tile_head(&self, x: i32, y: i32) -> RobTile {
        self.tile_head_full(x, y, false)
    }
    fn security(&self, x: i32, y: i32) -> u8 {
        self.tile_head_full(x, y, true).security
    }
    fn street(&mut self, x: i32, y: i32) -> bool {
        let streets = Streets(&self.map);
        crate::gang_ai_recruit::street_tile_near(self.w, &self.links, &self.map, &streets, &mut self.rng, x as i16, y as i16, self.gi)
    }
}

impl WorldRob<'_> {
    /// [`RobMap::tile`]; without `full` a tile of another kind than 3 has only its kind, and no tile its security.
    fn tile_head_full(&self, x: i32, y: i32, full: bool) -> RobTile {
        // run 82 aj: the kind from the map's compact kinds (the saved tile's kind, copied by `put_block_tiles` at the
        // same place) before the 36-byte tiles of the city's blocks are read (the scan looks at most of the map)
        if !full {
            match self.map.kind_at(x, y) {
                Some(3) => {}
                Some(k) => return RobTile { kind: k, ..RobTile::default() },
                None => return RobTile::default(),
            }
        }
        let Some(t) = saved_tile(self.w, x, y) else { return RobTile::default() };
        let kind = t.kind as u8;
        if !full && kind != 3 {
            return RobTile { kind, ..RobTile::default() };
        }
        // a linked part of a business (a != -1): `Tile_anchor` gives its anchor's position bytes
        // (`gang_intel::linked_anchor_bytes`; run 49 c4)
        let anchor = if (kind == 3 || kind == 9) && t.a != -1 {
            crate::gang_intel::linked_anchor_bytes(self.w, x, y).unwrap_or((-1, -1))
        } else {
            (x, y)
        };
        let (c, o) = self.link(x, y);
        let ctrl = if (1..=10).contains(&kind) { controller_gang(self.w, c) } else { 0xF };
        // security 0x524720 (as building_window)
        let w = self.w;
        let ctrl_v = c.obj().map(|c| {
            let ob = w.obj(c);
            (ob.data.entity().map_or(0, |e| e.kind), ob.data.hood_base().map_or(0, |h| h.flags as u8))
        });
        let owner_gang = o.obj().and_then(|o| w.gangs.iter().position(|g| g.boss == o)).map(|g| g as u8);
        if !full {
            return RobTile { kind, anchor, ctrl, security: 0 };
        }
        let g = crate::legal_business::security_gang(owner_gang, o.obj().is_some(), ctrl_v);
        let people: Vec<(u8, u32)> = w
            .tile_people
            .at(x as i16, y as i16)
            .iter()
            .map(|&id| {
                let ob = w.obj(id);
                (ob.data.entity().map_or(0, |e| e.kind), ob.data.hood_base().map_or(0, |h| u32::from(h.flags)))
            })
            .collect();
        RobTile { kind, anchor, ctrl, security: crate::legal_business::security(g, &people) }
    }
}

/// [`RobScan`] of gang `gi` from the World. Without a police object the chief's attitudes are taken as 128 (the
/// original would read through a null pointer); not reachable (run 49 c3): a new city makes the police object
/// (`new_city::police`), every save has one, and `chief_die` replaces it.
pub fn rob_scan(w: &World, gi: usize) -> RobScan {
    let g = crate::week::gang_data(w, gi);
    let nb = w.gang_bytes();
    let chief = w.lists.t21.and_then(|p| w.obj(p).data.actor()).map_or(vec![128; nb], |a| {
        let (h, f) = (a.hostility, a.fear);
        (0..nb).map(|k| crate::election::attitude(h[k], f[k])).collect()
    });
    RobScan {
        blocks: (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32),
        me: gi,
        temper: g.personality[6],
        stance: g.stance.bytes()[..nb].to_vec(),
        chief,
    }
}

/// The Rob Business candidates of gang `gi` on the World ([`rob_candidates`]; the street tests draw from `w.rng`),
/// with the profit group of each business (economics record `+0x34` of the tile's business type).
pub fn rob_candidates_world(w: &mut World, gi: usize, fix_ga16: bool) -> Vec<RobCandidate> {
    rob_candidates_world_with(w, gi, fix_ga16, false)
}

/// [`rob_candidates_world`] with the GA10 fix for the candidates' `Tile_gang_bits`.
fn rob_candidates_world_with(w: &mut World, gi: usize, fix_ga16: bool, fix_ga10: bool) -> Vec<RobCandidate> {
    let scan = rob_scan(w, gi);
    let links = crate::world::fast_hash::link_map(&w.tile_links);
    let mut m = WorldRob { w, links, map: w.place_map_shared(), rng: w.rng, gi };
    let list = rob_candidates(&scan, &mut m, fix_ga16 || w.city_rules.ga16);
    let rng = m.rng;
    w.rng = rng;
    let map = w.place_map_shared();
    list.into_iter()
        .map(|(x, y)| {
            let group = match saved_tile(w, x, y).map(|t| &t.body) {
                Some(TileBody::Kind3 { k3, .. }) => w.game.economy.businesses.get(usize::from(k3.b_44)).map_or(0, |r| r.profit_group),
                _ => 0,
            };
            let b3c = map.tile(x, y).map_or(0, |t| t.b3c);
            let bits = crate::gang_ai_goals::tile_gang_bits_at(w, x, y, b3c, gi as u8, fix_ga10);
            RobCandidate { pos: (x as u16, y as u16), group, bits }
        })
        .collect()
}

/// Rob Business (12, 0x691F10) on the World: [`rob_candidates_world`], then
/// `crate::gang_ai_handlers5::rob_business` with `Gang_size` 0x6D8B80 and `Tile_gang_bits` 0x528FB0 of each picked
/// candidate's tile (ECX = the list value taken, 0x6920DE; run 49 c3, disassembly: before, the HQ tile was used).
/// `Err` = bug GA5 (the original divides by zero): the caller keeps the node unported.
pub fn rob_business_world(
    w: &mut World,
    gi: usize,
    node: &mut crate::gang_ai_tree::GoalNode,
) -> Result<(u8, Vec<crate::gang_ai_handlers5::RobOrder>), crate::gang_ai_goals::DivideByZero> {
    rob_business_world_with(w, gi, node, crate::gang_ai_turn::AiPlanFixes::default())
}

/// [`rob_business_world`] with bug-fix options (GA5, GA10, GA16).
pub fn rob_business_world_with(
    w: &mut World,
    gi: usize,
    node: &mut crate::gang_ai_tree::GoalNode,
    fixes: crate::gang_ai_turn::AiPlanFixes,
) -> Result<(u8, Vec<crate::gang_ai_handlers5::RobOrder>), crate::gang_ai_goals::DivideByZero> {
    let cands = rob_candidates_world_with(w, gi, fixes.ga16, fixes.ga10);
    let size = crate::hoods::gang_size(w, w.gangs[gi].boss);
    let mut rng = w.rng;
    let r = crate::gang_ai_handlers5::rob_business(node, cands, size, &mut rng, fixes.ga5);
    w.rng = rng;
    r
}

// ---------------------------------------------------------------------------------------------------------------
// Obtain Info (29, 0x6761B0)

pub const OBTAIN_INFO: u8 = 29;
/// Order type explore.
pub const EXPLORE: u8 = 12;

/// The tile virtuals the Obtain Info block callback 0x675D60 reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InfoTile {
    /// Virtual `+0x20` (compared as a signed byte: 1..10 wanted).
    pub kind: u8,
    /// Virtual `+0x90(our slot)` (0x5256A0: bit g of `+0x28`, the building is known to us).
    pub known: bool,
    /// `Tile_anchor` 0x5C4610 of the tile's position.
    pub anchor: (i32, i32),
}

/// The world behind Obtain Info.
pub trait InfoMap {
    fn tile(&self, x: i32, y: i32) -> InfoTile;
}

/// The block callback 0x675D30 -> 0x675D60 of Obtain Info's spiral (block (bx, by)): skipped when set in the
/// gang's per-week grid `+0x57C` (`planned`), in block column 0 (the test is `bx > 0`), or outside `grid`; a budget
/// of 0 or less stops the walk (false). Else the tiles of x offsets 1..3 (outer) and **y offsets 0..3** (inner)
/// are looked at: the first of kind 1..10, not known to us and its own anchor sets the block in `grid` and in
/// `planned` and takes one from the budget. Verified through the handler (tools/handlers7info.py).
pub fn info_block(m: &dyn InfoMap, grid: &mut BitGrid, planned: &mut BitGrid, budget: &mut i32, bx: i32, by: i32) -> bool {
    if gbit(planned, bx, by) || bx <= 0 || bx >= grid.w as i32 || by < 0 || by >= grid.h as i32 {
        return true;
    }
    if *budget < 1 {
        return false;
    }
    for a in 1..4 {
        for b in 0..4 {
            let (x, y) = (bx * 5 + a, by * 5 + b);
            let t = m.tile(x, y);
            if (1..11).contains(&(t.kind as i8)) && !t.known && t.anchor == (x, y) {
                gset(grid, bx, by);
                gset(planned, bx, by);
                *budget -= 1;
                return true;
            }
        }
    }
    true
}

/// What Obtain Info reads besides the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoInput {
    /// Game `+0x86E8` (the week length, 12000).
    pub hour: u32,
    /// Game `+0x1878`: the `crime.txt` order time of explore (record 12 of `+0x16F8`, run 34 J).
    pub g1878: u32,
    /// Map size in blocks.
    pub blocks: (i32, i32),
    /// Gang slots 0..3 (every slot in play since run 82 y): the HQ `+0x2D0` of the gang object there (`None` = empty
    /// slot).
    pub hq: Vec<Option<Pos>>,
    /// Our HQ (target 15).
    pub own_hq: Pos,
    /// Our intel grid about the target (gang `+0x5A8 + 0x94 t`); `None` = empty.
    pub intel: Option<BitGrid>,
    /// Fix of bug GA22 (docs/BUGS.md): the intel grid's mean cell is a block, so the search starts at that
    /// block (its centre tile `x · 5 + 2`) instead of at block `x / 5`.
    pub fix_ga22: bool,
}

/// Obtain Info (29, 0x6761B0), `+0x08` low 4 bits = target t. Flag 0x80 (the informer purchase, only asked by
/// Attack People, which is never created) -> `Err(Unported)` here: that branch is [`obtain_info_informer`]. Else: budget [`info_search_budget`]; centre = the
/// mean cell (0x411FF0) of our intel grid about t when it has cells (**taken in tile units**: the block grid's
/// mean is divided by 5 again, bug GA22: `GangIntel_update` 0x6DEED0 writes block cells; `fix_ga22` starts at
/// the mean block), else the HQ of t (slot 0..3; 15 = ours;
/// other t -> 0 without draws) moved by [`info_search_centre`] (2 draws) and snapped by `snap` (0x60B040,
/// [`pos_random_near`]) within [`info_search_radius`]`(gang +0x80)`. Spiral 0x60AD60 from (x / 5, y / 5) over the
/// blocks with [`info_block`]; no block -> 0; else the found block grid (for `GangPlan_block_orders` 0x6753B0 with
/// type 12), `+0x44` = 1, 2. An empty slot t (the original reads an uninitialised position) -> `Err(Unported)`.
/// Verified (EmuCases, tools/handlers7info.py: 15 cases, the snap replaced).
#[allow(clippy::too_many_arguments)]
pub fn obtain_info(
    node: &mut crate::gang_ai_tree::GoalNode,
    inp: &InfoInput,
    m: &dyn InfoMap,
    planned: &mut BitGrid,
    gang_80: u8,
    rng: &mut GameRng,
    snap: &mut dyn FnMut(&mut GameRng, &mut Pos, i32),
) -> Result<(u8, Option<BitGrid>), crate::gang_ai_handlers4::Unported> {
    let flags = node.data[0];
    if flags & 0x80 != 0 {
        return Err(crate::gang_ai_handlers4::Unported);
    }
    let t = flags & 0xF;
    let mut budget = info_search_budget(inp.hour, inp.g1878) as i32;
    let pos = match inp.intel.as_ref().and_then(gcentre) {
        Some((x, y)) if inp.fix_ga22 => Pos { x: (x * 5 + 2) as i16, y: (y * 5 + 2) as i16, ..crate::path::NONE },
        Some((x, y)) => Pos { x: x as i16, y: y as i16, ..crate::path::NONE },
        None => {
            let hq = match t {
                0..=7 if usize::from(t) < inp.hq.len() => inp.hq[usize::from(t)].ok_or(crate::gang_ai_handlers4::Unported)?,
                15 => inp.own_hq,
                _ => return Ok((0, None)),
            };
            let rule = crate::map_size::MapSize::new(inp.blocks.0 as u32, inp.blocks.1 as u32).rule_size();
            let (x, y) = crate::gang_ai_goals::info_search_centre_in(rule, (hq.x, hq.y), rng);
            let mut p = Pos { x, y, ..hq };
            snap(rng, &mut p, info_search_radius(gang_80));
            p
        }
    };
    let mut grid = crate::plans::grid(inp.blocks.0 as u32, inp.blocks.1 as u32);
    crate::territory::ring_walk(i32::from(pos.x / 5), i32::from(pos.y / 5), inp.blocks.0, inp.blocks.1, |x, y| {
        info_block(m, &mut grid, planned, &mut budget, x, y)
    });
    if crate::plans::gcount(&grid) < 1 {
        return Ok((0, None));
    }
    node.expanded = true;
    Ok((2, Some(grid)))
}

/// Obtain Info's informer flag (`+0x08` bit 7; only Attack People (28), which no code creates, sets it).
pub const INFO_INFORMER: u8 = 0x80;

/// One informer of game list `+0x144` (all of them, sold this week or not) as Obtain Info's informer branch sees him.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InformerOffer {
    /// `Informer_knows` 0x631F10(t): his `+0x9C[t]` (0 in a network game).
    pub knows: i32,
    /// `Informer_price` 0x631F40(t, our slot `+0xF8`) (only asked when `knows` > 0).
    pub price: i32,
}

/// Obtain Info (29, 0x6761B0) with flag [`INFO_INFORMER`] (disassembly 0x676228..0x676356, run 24): of the informers
/// with `knows` > 0 the first one with the lowest price (a later one only when strictly cheaper; no draws) is chosen;
/// none -> 0 (`+0x44` untouched). `allowance` (`+0x518`) > price: 0x631FC0 is paid by the caller (the chosen index
/// and price are returned), `+0x44` = 1, result 2. Else a Gain Money (1) child with `+0x08` = price is made
/// (0x674590) and expanded at once (0x6773F0): 0 -> deleted, 0; else added (child slots `+0x48`, at most 20; a full
/// list deletes it, 0), **`+0x44` = 0**, result 1 (also when the child finished, 2: it is kept).
pub fn obtain_info_informer(
    tree: &mut crate::gang_ai_tree::GoalTree,
    node: &mut crate::gang_ai_tree::GoalNode,
    offers: &[InformerOffer],
    allowance: i32,
    h: &mut dyn crate::gang_ai_tree::Handlers,
) -> (u8, Option<(usize, i32)>) {
    let mut best: Option<(usize, i32)> = None;
    for (i, o) in offers.iter().enumerate() {
        if o.knows > 0 && best.is_none_or(|(_, p)| o.price < p) {
            best = Some((i, o.price));
        }
    }
    let Some((i, price)) = best else { return (0, None) };
    if price < allowance {
        node.expanded = true;
        return (2, Some((i, price)));
    }
    let mut n = tree.new_node(crate::gang_ai_handlers3::GAIN_MONEY);
    n.data[..4].copy_from_slice(&price.to_le_bytes());
    if crate::gang_ai_tree::expand(tree, &mut n, h) == 0 {
        tree.delete(n);
        return (0, None);
    }
    if !crate::gang_ai_officials::add_child(tree, node, n) {
        return (0, None);
    }
    node.expanded = false;
    (1, None)
}

/// The [`InformerOffer`]s of game list `+0x144` (World list `t24`, every informer) for gang `gi` about gang slot t
/// (0..4; 4 = the unattached hoods): `+0x9C[t]` from [`World::informer_knows`] (t >= 5 taken as 0: not reachable,
/// the informer branch of Obtain Info is latent and its targets are gang slots 0..3, run 49 c), the price [`crate::informer::price`] with our slot.
pub fn informer_offers(w: &World, gi: usize, t: usize) -> Vec<(crate::world::ObjId, InformerOffer)> {
    let me = usize::from(crate::week::gang_data(w, gi).gang_index);
    w.lists
        .t24
        .iter()
        .copied()
        .filter(|&id| !w.is_removed(id))
        .map(|id| {
            // the informer's five slots: gangs 0..3 and the unattached hoods (run 82 z: a gang past the fourth reads 0)
            let slot = if t == crate::informer::UNATTACHED { Some(4) } else { Some(t).filter(|&t| t < 4) };
            let knows = slot.and_then(|t| w.informer_knows.get(&id).and_then(|k| k.get(t).copied())).unwrap_or(0);
            let price = if knows > 0 { crate::informer::price(w, id, t, me, knows) } else { 0 };
            (id, InformerOffer { knows, price })
        })
        .collect()
}

/// The pay step of the informer branch: 0x631FC0(t, our slot) on the chosen informer (we get to know the first
/// `knows` members of gang slot t we did not know, [`crate::informer::reveal`]), then allowance `+0x518` and cash
/// `+0x514` − price.
pub fn informer_pay(w: &mut World, gi: usize, t: usize, knows: i32, price: i32) {
    let me = usize::from(crate::week::gang_data(w, gi).gang_index);
    crate::informer::reveal(w, t, me, knows);
    let g = crate::week::gang_data_mut(w, gi);
    g.allowance = (g.allowance as i32).wrapping_sub(price) as _;
    g.cash = (g.cash as i32).wrapping_sub(price) as _;
}

/// 0x60B040 (`this` = the position, radius r): up to 50 tries of a random tile `pos + rand() % 2r - r` (x draw,
/// then y; 16-bit sums clamped to 0..199 / 0..159) whose tile is of kind 1..11 and enterable
/// (`Pos_building_enterable` 0x609CF0: one more draw); the first one found becomes the position (its `Tile_anchor`,
/// sub-tile 0x30 / 0x30). After 50 failures r grows by 5 and it tries again (the original never gives up; here
/// after r > 1000: from r >= 200 every tile of the map can be drawn, so the cut, after >= 8000 tries, differs only
/// on a map without an enterable kind 1..11 tile, where the original hangs; run 48 C). Verified (EmuMap, tools/mapcase.py near: 10 cases on town4).
pub fn pos_random_near<M: StreetMap>(rng: &mut GameRng, map: &M, anchor: &dyn Fn(i32, i32) -> (i32, i32), p: &mut Pos, mut r: i32) -> bool {
    let (tw, th) = map.rule_tiles();
    while r <= 1000 {
        for _ in 0..50 {
            // run 82 f: the rule size's tiles (`StreetMap::rule_tiles`; 200 × 160 unless a Fan large city)
            let x = (rng.below(r * 2) as i16).wrapping_sub(r as i16).wrapping_add(p.x).clamp(0, tw - 1);
            let y = p.y.wrapping_add(rng.below(r * 2) as i16).wrapping_sub(r as i16).clamp(0, th - 1);
            let Some(t) = map.tile(x, y) else { continue };
            if !(1..12).contains(&t.kind) {
                continue;
            }
            if building_enterable(rng, map, x, y) {
                let (ax, ay) = anchor(i32::from(x), i32::from(y));
                *p = Pos { x: ax as i16, y: ay as i16, sx: 0x30, sy: 0x30 };
                return true;
            }
        }
        r += 5;
    }
    false
}

/// 0x60B040 on the World with the tick's map (the people's order steps: the "target spread" 0x60B040(25) of a
/// return-to-base order with hood `+0x84` bit 23): [`pos_random_near`] with [`world_anchor`].
pub fn pos_random_near_world(w: &mut World, map: &crate::map::Map, p: &mut Pos, r: i32) -> bool {
    let k8 = crate::population_week::Kind8Anchors::new(w);
    pos_random_near_k8(w, map, &k8, p, r)
}

/// [`pos_random_near_world`] with the kind-8 anchors built by the caller (run 82 f: a loop of tries builds them once;
/// they read only the tiles, which the tries do not change).
pub fn pos_random_near_k8(w: &mut World, map: &crate::map::Map, k8: &crate::population_week::Kind8Anchors, p: &mut Pos, r: i32) -> bool {
    let mut rng = w.rng;
    let ok = {
        let wr: &World = w;
        pos_random_near(&mut rng, &Streets(map), &|x, y| world_anchor(wr, &k8, x, y), p, r)
    };
    w.rng = rng;
    ok
}

/// `Tile_anchor` 0x5C4610 on the World (kind 3 / 9 linked parts: vt `+0x11C` gives the anchor tile `+0x6C` (the
/// tile at in-block offset (`a`, `b`)), whose own `+4/+5` is returned, `gang_intel::linked_anchor_bytes`; kind 8: 0x5C4A60;
/// kinds 6 / 7: 0x5C4950 / 0x5C4700 = `path::kind67_anchor`, run 13). Before run 12 this gave (-1, -1) for a linked part, which
/// sent 0x60B040 to the map corner (Gang_ai_meetings golden).
pub fn world_anchor(w: &World, k8: &crate::population_week::Kind8Anchors, x: i32, y: i32) -> (i32, i32) {
    match saved_tile(w, x, y) {
        Some(t) if (t.kind == 3 || t.kind == 9) && t.a != -1 => {
            if let Some(a) = crate::gang_intel::linked_anchor_bytes(w, x, y) {
                a
            } else {
                (-1, -1)
            }
        }
        Some(t) => match &t.body {
            TileBody::Kind8 { b_44, .. } => k8.anchor(w, x, y, *b_44),
            // 0x5C4950 / 0x5C4700 (run 13: a kind-6 tile at (191,48) in the Gang_ai_meetings golden; before, the
            // tile itself)
            _ if t.kind == 6 || t.kind == 7 => {
                let sub = k8.map().tile(x, y).map_or(0, |m| m.sub44);
                crate::path::kind67_anchor(k8.map(), x, y, t.kind as u8, sub)
            }
            _ => (x, y),
        },
        None => (x, y),
    }
}

struct WorldInfo<'a> {
    w: &'a World,
    me: usize,
    k8: &'a crate::population_week::Kind8Anchors,
}

impl InfoMap for WorldInfo<'_> {
    fn tile(&self, x: i32, y: i32) -> InfoTile {
        let Some(t) = saved_tile(self.w, x, y) else { return InfoTile::default() };
        // virtual +0x90(g) 0x5256A0: bit g of the building's +0x28
        let known = building_bits_28(&t.body).is_some_and(|b| if self.me < 4 { b >> self.me & 1 != 0 } else { crate::gang_bits::knows_at(self.w, x, y, self.me) });
        InfoTile { kind: t.kind as u8, known, anchor: world_anchor(self.w, self.k8, x, y) }
    }
}

pub(crate) fn building_bits_28(b: &TileBody) -> Option<u32> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(u32::from(building.bits_28))
        }
        _ => None,
    }
}

/// Obtain Info on the World for gang `gi` ([`obtain_info`], then `GangPlan_block_orders` 0x6753B0 with type 12 from
/// our HQ): returns the result and the areas of the explore orders (manpower 1). `planned` = gang `+0x57C` (map
/// blocks, not saved, cleared weekly). `intel` = our intel grid about the target (gang `+0x5A8 + 0x94 t`, rebuilt
/// by `crate::gang_intel` at the start of the tree turn; `None` for t >= 4, not reachable (run 49 c): the target
/// byte comes from an Attack Enemy (26) node (Make Them Weak 0x73A130: gang slots 0..3; Elections: a candidate
/// gang's `+0xF8`) and is copied down to the Obtain Info child as `t | 0x40`). Game `+0x1878` is the order time of explore (crime record 12). Gang `+0x80` is the gang
/// object's own intelligence byte (`gangs[gi].boss` is the type-0x1E gang object, a HoodBase; run 49 c3).
pub fn obtain_info_world(
    w: &mut World,
    gi: usize,
    node: &mut crate::gang_ai_tree::GoalNode,
    planned: &mut BitGrid,
    intel: Option<&BitGrid>,
    fix_ga22: bool,
) -> Result<(u8, (Vec<BitGrid>, i16)), crate::gang_ai_handlers4::Unported> {
    let pos_of = |g: usize| {
        let p = &crate::week::gang_data(w, g).pos_2d0;
        Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 }
    };
    let hq: Vec<Option<Pos>> = (0..w.gang_bytes()).map(|g| (g < w.gangs.len()).then(|| pos_of(g))).collect();
    let own_hq = pos_of(gi);
    let gang_80 = w.obj(w.gangs[gi].boss).data.hood_base().map_or(0, |h| h.intelligence);
    let inp = InfoInput {
        hour: crate::plans::WEEK as u32,
        // game +0x1878 = +0x16F8 + 0x20 × 12: the crime.txt order time of explore (run 34 J: emulator sadasd.01,
        // the search took 36 blocks = 4 × 9, Rust with 0 took 45)
        g1878: w.tables.crimes.get(0xC).map_or(0, |c| c.order_time as u32),
        blocks: (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32),
        hq,
        own_hq,
        intel: intel.filter(|g| crate::plans::gcount(g) > 0).cloned(),
        fix_ga22,
    };
    let map = w.place_map_shared();
    let k8 = crate::population_week::Kind8Anchors::new(w);
    let mut rng = w.rng;
    let r = {
        let wr: &World = w;
        let streets = Streets(&map);
        let mut snap = |rng: &mut GameRng, p: &mut Pos, r: i32| {
            pos_random_near(rng, &streets, &|x, y| world_anchor(wr, &k8, x, y), p, r);
        };
        let wi = WorldInfo { w: wr, me: gi, k8: &k8 };
        obtain_info(node, &inp, &wi, planned, gang_80, &mut rng, &mut snap)
    };
    w.rng = rng;
    let (res, grid) = r?;
    let Some(g) = grid else { return Ok((res, (vec![], 0))) };
    Ok((res, block_orders_world(w, gi, EXPLORE, g)))
}

/// `GangPlan_block_orders` 0x6753B0(`g`, `kind`) on the World for gang `gi` (`crate::gang_ai_recruit::block_orders`
/// with the order times from our HQ `+0x2D0` and `Tile_anchor` on the World): the areas of the orders (manpower 1).
/// Returns the areas and the serials of a deleted empty order (`gang_ai_recruit::block_orders_counted`; the caller
/// puts the orders on the planning list with `WorldHandlers::push_block_orders`).
pub fn block_orders_world(w: &mut World, gi: usize, kind: u8, mut g: BitGrid) -> (Vec<BitGrid>, i16) {
    let p = &crate::week::gang_data(w, gi).pos_2d0;
    let own_hq = Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 };
    let map = w.place_map_shared();
    let k8 = crate::population_week::Kind8Anchors::new(w);
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let mut time = |a: &BitGrid| crate::gang_ai_recruit::area_time(&map, &times, kind, a, own_hq);
    crate::gang_ai_recruit::block_orders_counted(
        w.rule_size(),
        &mut g,
        (i32::from(own_hq.x), i32::from(own_hq.y)),
        &|x, y| world_anchor(w, &k8, x, y),
        &mut time,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Map;
    use std::collections::HashMap as Map2;

    /// 0x60B040 against the emulator (tools/mapcase.py near, cases and golden in crates/sim/tests/near_cases/):
    /// result, draws and the position (the shipped test maps have one-tile buildings: anchor = the tile).
    #[test]
    fn pos_random_near_golden() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let golden_text = include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/near_cases/golden.txt"));
        if golden_text.trim().is_empty() {
            eprintln!("skipped: no near-case goldens here (tools/mapcase.py near)");
            return;
        }
        let golden: Map2<String, String> = golden_text.lines()
            .map(|l| (l.split_whitespace().next().unwrap().to_string(), l.to_string()))
            .collect();
        let mut maps: Map2<String, Map> = Map2::new();
        let mut checked = 0;
        for line in include_str!(concat!(env!("OUT_DIR"), "/fixtures/tests/near_cases/cases.txt")).lines() {
            let p: Vec<&str> = line.split('#').next().unwrap().split_whitespace().collect();
            if p.is_empty() || !golden.contains_key(p[0]) {
                continue;
            }
            let (name, mapfile, seed) = (p[0], p[1], u32::from_str_radix(p[2], 16).unwrap());
            let v: Vec<i32> = p[4].strip_prefix("pos=").unwrap().split(',').map(|x| x.parse().unwrap()).collect();
            let r: i32 = p[5].strip_prefix("r=").unwrap().parse().unwrap();
            let map = maps.entry(mapfile.to_string()).or_insert_with(|| Map::from_spec(&std::fs::read_to_string(root.join(mapfile)).unwrap()));
            let mut q = Pos { x: v[0] as i16, y: v[1] as i16, sx: v[2] as i8, sy: v[3] as i8 };
            let mut rng = GameRng::new(seed);
            let ret = pos_random_near(&mut rng, &Streets(map), &|x, y| (x, y), &mut q, r);
            let mut probe = GameRng::new(seed);
            let mut n = 0;
            while probe.seed != rng.seed {
                probe.next();
                n += 1;
            }
            let got = format!("{name} ret={} draws={n} pos={},{},{},{}", ret as u8, q.x, q.y, q.sx, q.sy);
            assert_eq!(got, golden[name], "{name}");
            checked += 1;
        }
        assert_eq!(checked, golden.len());
    }
}
