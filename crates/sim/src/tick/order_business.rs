// SPDX-License-Identifier: GPL-3.0-or-later
//! The business order steps of a gangster: **collect protection** (7, `Order_collect_step` 0x4CD730) and **extort**
//! (18, 0x4D0B10), with their shared pieces: the tile spiral 0x4D8950 + test 0x4D8EA0, the extort act 0x4DD9C0
//! and the rival check 0x4DD1B0. Docs: docs/systems/orders.md, the business-orders section.
//!
//! Both steps have the same five phases (flag bits 10-14): 0 pick the next tile (spiral from the gangster's tile,
//! first tile of the order's grid `+0x28` that passes the test) and set off, 1 arrived (`Pos_street_tile_near`
//! 0x609F40 and the rival check) → line the squad up, 2 the squad goes in (0x665A90: stub) and the act runs at
//! once in phase 3, 3 the act once, then the order timer (`+0x08`, crime.txt order time) runs down by the game
//! speed and the phase returns to 0, 4 nothing left → done.
//!
//! World changes of the original reproduced here: the extort act makes the business pay protection (owner `+0x30`
//! = the gang, fee `+0x4E` = block value × `PR` × 50 / 100 paid at once from the till `+0x48`, hostility −16 and
//! fear +16 of the owner, takings `+0x134` of the gangster); a refusal sets flag bit 2 and (human gang) the known
//! nibble; collect takes the fee `+0x4E` / arrears `+0x54` of every protected business of the block.
//! Stubs (named in the tick report; the order-failed report 0x481290 is made): sound, the witness 0x144 (a police tip), the squad
//! entering the building 0x665A90, slot `+0x8C`, `Pos_street_tile_near` (taken as `Pos_building_enterable`).

use super::order_steps::{next_order, phase, push_stop_wait, squad_ready, walk_squad, walk_to_target, with_phase};
use super::people::{order_flags, set_order_flags, PeopleRun, Person};
use super::sounds::{self, Ph};
use crate::behaviour::Pos;
use crate::plans::{gbit, gcount, gset};
use crate::world::{ObjData, ObjId, Ref, World};
use formats::save::city::{Building, TileBody};

const COLLECT: u8 = 7;
const EXTORT: u8 = 0x12;

static FIX_GO6: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// GO6: omit businesses marked empty from Collect Protection, including mixed blocks and repeat orders.
pub fn set_fix_go6(on: bool) {
    FIX_GO6.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub(super) fn fix_go6() -> bool {
    FIX_GO6.load(std::sync::atomic::Ordering::Relaxed)
}

static FIX_GO7: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// GO7: a purchase that gives the gang one empty lot costs the price of that lot.
pub fn set_fix_go7(on: bool) {
    FIX_GO7.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Match the anchor and empty flag used by the purchase at 0x4CC8F0. A damaged shop
/// can still have a keeper. Only kinds cleared by remove_destroyed, or land itself, qualify.
fn lot_price(w: &World, x: i32, y: i32) -> Option<i32> {
    if !FIX_GO7.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let (x, y) = crate::gang_intel::tile_anchor_world(w, x, y);
    let tile = crate::gang_ai_recruit::saved_tile(w, x, y)?;
    let b = crate::buildings::building_of(&tile.body)?;
    if !matches!(tile.kind, 1 | 2 | 3 | 6 | 7 | 9) || b.bits_28 & 0x10 == 0 {
        return None;
    }
    Some(crate::net_worth::tile_land_price(w, x as u16, y as u16))
}

/// Price for a fresh purchase only. The valuation used by other orders is unchanged.
pub fn premises_price(w: &mut World, x: i32, y: i32) -> i32 {
    // Even a cancelled quote refreshes the shop's saved profit at 0x627DE0.
    let value = crate::gang_ai_handlers6::tile_value(w, x, y);
    lot_price(w, x, y).unwrap_or(value)
}

/// A shop can become empty after the order was given. Never raise a booked price.
pub fn booked_premises_price(w: &World, x: i16, y: i16, quote: i32) -> i32 {
    lot_price(w, i32::from(x), i32::from(y)).map_or(quote, |land| quote.min(land))
}

pub(crate) fn order_money(w: &World, head: &formats::save::objects::person::RouteHead) -> i32 {
    let quote = head.f_20.0 as i32;
    if head.f_10 == 6 {
        booked_premises_price(w, head.pos_14.x, head.pos_14.y, quote)
    } else {
        quote
    }
}

/// The building window's empty bit (0x527520), not the separate trading flag changed by repairs.
pub(super) fn empty_shop(w: &World, bi: usize, k: usize) -> bool {
    let (bi, k) = fwd(w, bi, k);
    bld(w, bi, k).is_some_and(|b| b.bits_28 & 0x10 != 0)
}

// ---------------------------------------------------------------------------------------------------------------
// Tile virtuals
// ---------------------------------------------------------------------------------------------------------------

/// (block index, tile index) of the tile at (x, y); `None` off the map.
pub(super) fn idx(w: &World, x: i16, y: i16) -> Option<(usize, usize)> {
    if !w.tile_exists(x, y) {
        return None;
    }
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = (x as usize, y as usize);
    Some(((y / 5) * bw + x / 5, (y % 5) * 5 + x % 5))
}

fn building_mut(b: &mut TileBody) -> Option<&mut Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

fn bld_mut(w: &mut World, bi: usize, k: usize) -> Option<&mut Building> {
    building_mut(&mut w.game.city.blocks.get_mut(bi)?.tiles.get_mut(k)?.body)
}

/// The building part of save tile (bi, k) itself (run 34 AC: it went through the tile's position bytes and
/// `building_at`, which lands on another tile after a GX5 build).
pub(super) fn bld(w: &World, bi: usize, k: usize) -> Option<&Building> {
    crate::buildings::building_of(&w.game.city.blocks.get(bi)?.tiles.get(k)?.body)
}

pub(super) fn kind(w: &World, bi: usize, k: usize) -> u8 {
    w.game.city.blocks[bi].tiles[k].base.b_7
}

/// The tile that answers the virtuals of tile (bi, k): a linked part of a kind-3 / 9 business (vtable 0x781260)
/// forwards every flag / link / known / fee slot (`+0x58`, `+0x60`, `+0x88`..`+0xBC`, `+0x10C`..`+0x118`, ...;
/// each is `MOV ECX,[ECX+0x6C]` + the same slot of the anchor) to its anchor, so reads **and** writes go there
/// ([`crate::tile_sale::virtual_tile`]).
pub(super) fn fwd(w: &World, bi: usize, k: usize) -> (usize, usize) {
    crate::tile_sale::virtual_tile(w, bi, k)
}

/// Virtual `+0x88`: the flag word (`+0x38` bits 3..13); a linked part forwards (0x6B7660).
pub(super) fn flags(w: &World, bi: usize, k: usize) -> u16 {
    let (bi, k) = fwd(w, bi, k);
    bld(w, bi, k).map_or(0, |b| b.bits_38_b)
}

/// Virtual `+0x8C`; a linked part forwards (0x6B7670).
pub(super) fn set_flags(w: &mut World, bi: usize, k: usize, v: u16) {
    let (bi, k) = fwd(w, bi, k);
    if let Some(b) = bld_mut(w, bi, k) {
        b.bits_38_b = v & 0x7FF;
    }
}

/// Virtual `+0xA8` (controller `+0x2C`) and `+0xB0` (owner `+0x30`); a linked part forwards (0x6B7880 / 0x6B78B0).
pub(super) fn links(w: &World, bi: usize, k: usize) -> (Option<ObjId>, Option<ObjId>) {
    let (bi, k) = fwd(w, bi, k);
    w.tile_links.find(bi, k).map_or((None, None), |l| (l.f_2c.obj(), l.f_30.obj()))
}

/// Virtual `+0xA8` of the tile at (x, y) for every tile class ([`super::tile_virtuals::controller_a8`]): a linked
/// kind-3 / 9 part asks its anchor (0x6B7880); a kind-6 / 7 / 8 tile that is not its own anchor (`Tile_anchor`
/// 0x5C4610 = [`crate::path::kind67_anchor`] / [`crate::path::kind8_anchor`], the live `map` with its doors) asks
/// the anchor tile (`TileKind6_controller` 0x52D030, 0x55ED70, 0x6FDAD0). Emulator goldens: r_k6c (run 26 H: the
/// dock anchor (191, 76) is marked from (192, 77)); run 27 C r_wk6c / r_k8c / r_k7c (`run24_explore_golden`).
pub(super) fn controller_at(w: &World, map: &crate::map::Map, x: i16, y: i16) -> Option<ObjId> {
    super::tile_virtuals::controller_xy(w, map, x, y)
}

/// [`controller_at`] of block `bi` tile `k` (file order).
pub(super) fn controller(w: &World, map: &crate::map::Map, bi: usize, k: usize) -> Option<ObjId> {
    let bw = w.game.city.blocks_w as usize;
    controller_at(w, map, ((bi % bw) * 5 + k % 5) as i16, ((bi / bw) * 5 + k / 5) as i16)
}

/// Virtual `+0xB4` (`Tile_set_owner` 0x526570); a linked part forwards (0x6B78C0).
fn set_owner(w: &mut World, bi: usize, k: usize, gang: Option<ObjId>) {
    let (bi, k) = fwd(w, bi, k);
    crate::tile_controller::set_owner(w, bi, k, gang);
}

pub(super) fn class_byte(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

/// `+0x84 & 0x1F` of a hood / gang object, 0xF otherwise (`Tile_controller_gang` 0x61FC30 for a hood).
fn gang_byte(w: &World, id: Option<ObjId>) -> u8 {
    crate::gang_ai_handlers7::controller_gang(w, id.map_or(Ref::Null, Ref::To))
}

/// Virtual `+0x58(g)` 0x61FBE0: kind 1..10 and the controller (virtual `+0xA8`, [`controller`]: a kind-6 / 7 / 8
/// part asks its anchor) is a hood of gang g.
pub(super) fn controlled_by(w: &World, map: &crate::map::Map, bi: usize, k: usize, g: u8) -> bool {
    let (bi, k) = fwd(w, bi, k); // 0x6B7AB0
    let kd = kind(w, bi, k);
    if !(1..=10).contains(&kd) {
        return false;
    }
    let c = controller(w, map, bi, k);
    c.is_some_and(|c| (0x1C..=0x1F).contains(&class_byte(w, c)) && gang_byte(w, Some(c)) == g)
}

/// Virtual `+0x60(g)` 0x61FCA0: kind 1..10 and the owner's gang index is g.
fn owned_by(w: &World, bi: usize, k: usize, g: u8) -> bool {
    let (bi, k) = fwd(w, bi, k); // 0x6B7AD0
    let kd = kind(w, bi, k);
    if !(1..=10).contains(&kd) {
        return false;
    }
    let (_, o) = links(w, bi, k);
    o.is_some_and(|o| crate::actions::gang_index(w, o) == g)
}

/// Virtual `+0xA0(g)`: the "known" nibble of gang g (`+0x40` bits 8..23).
pub(super) fn known(w: &World, bi: usize, k: usize, g: u8) -> u8 {
    if g > 3 {
        // gangs 4..7 of a game of more gangs (run 82 z, crate::gang_bits); 0 otherwise as the original
        let (bi, k) = fwd(w, bi, k);
        return crate::gang_bits::tile_nibble(w, bi, k, usize::from(g));
    }
    let (bi, k) = fwd(w, bi, k); // 0x6B7BF0
    bld(w, bi, k).map_or(0, |b| ((b.bits_40_hi >> (4 * g)) & 0xF) as u8)
}

/// Virtual `+0xA4(g, v)`.
pub(super) fn set_known(w: &mut World, bi: usize, k: usize, g: u8, v: u8) {
    if g > 3 {
        let (bi, k) = fwd(w, bi, k);
        if bld(w, bi, k).is_some() {
            crate::gang_bits::set_tile_nibble(w, bi, k, usize::from(g), v);
        }
        return;
    }
    let (bi, k) = fwd(w, bi, k); // 0x6B7C10
    if let Some(b) = bld_mut(w, bi, k) {
        b.bits_40_hi = (b.bits_40_hi & !(0xF << (4 * g))) | (u16::from(v.min(4)) << (4 * g));
    }
}

/// Virtual `+0x94(g)`: tile bit g of `+0x28` (the gang has been here).
pub(super) fn set_gang_bit(w: &mut World, bi: usize, k: usize, g: u8, actor: ObjId, method: crate::incidents::DiscoveryMethod) {
    let (bi, k) = fwd(w, bi, k); // 0x6B7840
    crate::incidents::discover(w, bi, k, g, Some(actor), method);
    if g > 3 {
        if bld(w, bi, k).is_some() {
            crate::gang_bits::tile_mark(w, bi, k, usize::from(g));
        }
        return;
    }
    if let Some(b) = bld_mut(w, bi, k) {
        b.bits_28 |= 1 << g;
    }
}

/// `Actor_attitude` 0x5A4400 of person `id` towards gang index g (128 for g > 3).
fn attitude(w: &World, id: ObjId, g: u8) -> u8 {
    // gangs 4..7: their bytes (0 in a game of up to four gangs, so 128 as the original's g > 3)
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 128;
    }
    w.obj(id).data.actor().map_or(128, |a| {
        crate::election::attitude(a.hostility[usize::from(g)], a.fear[usize::from(g)])
    })
}

/// `n` = [`World::gang_bytes`] (the original's "nothing for g > 3" in a game of up to four gangs).
fn add_byte(word: &mut crate::gang_slots::GangBytes, g: u8, delta: i32, n: usize) {
    if usize::from(g) >= n {
        return;
    }
    let b = &mut word[usize::from(g)];
    *b = (i32::from(*b) + delta).clamp(0, 255) as u8;
}

/// `Actor_change_hostility` 0x5A2B10 (person vt `+0x6C`, the same function for every class 0x0F..0x24) /
/// `Actor_change_fear` 0x5A2BB0 (called directly): the actor part of any person class, civilians included.
fn change_attitude(w: &mut World, id: ObjId, g: u8, hostility: i32, fear: i32) {
    let n = w.gang_bytes();
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        add_byte(&mut a.hostility, g, hostility, n);
        add_byte(&mut a.fear, g, i32::from(fear as i16), n); // 0x5A2BB0 takes an i16
    }
}

/// The gangster's intimidation skill (`+0xB2`, skill 6).
fn intimidation(d: &ObjData) -> u8 {
    match d {
        ObjData::T1C(t) => t.base.skills[6],
        ObjData::T1F(t) => t.base.base.skills[6],
        ObjData::Hood(h) => h.skills[6],
        _ => 0,
    }
}

pub(super) fn takings_mut(d: &mut ObjData) -> Option<&mut u32> {
    match d {
        ObjData::T1C(t) => Some(&mut t.f_134),
        ObjData::T1F(t) => Some(&mut t.base.f_134),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The shared parts
// ---------------------------------------------------------------------------------------------------------------

/// `g_game +0x210 == gangster +0x74` (`gang`): every caller's "human gang" test is that pointer compare (decompiles
/// of the order steps / acts 0x4CC470, 0x4CE040, 0x4CE760, 0x4D0060, 0x4D0B10, 0x4D1200, 0x4D2950, 0x4D6060,
/// 0x4D6E40, 0x4DD9C0 (`DAT_007c0024[0x84]`), 0x4DE030, 0x4DFCB0, 0x4E0220, 0x75FFF0; run 51 h). After bug GX9 the
/// pointer is shifted below the gang object and no gang matches ([`crate::player_pointer::local_gang`]).
pub(super) fn is_human(w: &World, gang: Option<ObjId>) -> bool {
    gang.is_some() && gang == crate::player_pointer::local_gang(w)
}

pub(super) fn my_gang(w: &World, p: &Person) -> Option<ObjId> {
    w.obj(p.id).link("+0x74").and_then(Ref::obj)
}

pub(super) fn order_pos(p: &Person) -> Pos {
    let o = p.order.as_ref().unwrap();
    Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 }
}

pub(super) fn set_order_pos(p: &mut Person, to: Pos) {
    let o = p.order.as_mut().unwrap();
    o.pos_14 = formats::save::objects::Pos { x: to.x, y: to.y, f_4: to.sx as u8, f_5: to.sy as u8 };
}

// Tile mutations by an earlier actor must be visible inside the same tick.
struct LiveStreets<'a> {
    map: &'a crate::map::Map,
    blocks: &'a [formats::save::city::Block],
    width: usize,
    height: usize,
}

impl crate::behaviour::StreetMap for LiveStreets<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<crate::behaviour::TileView> {
        if x < 0 || y < 0 { return None; }
        let (x, y) = (x as usize, y as usize);
        if x / 5 >= self.width || y / 5 >= self.height { return None; }
        let bi = (y / 5).checked_mul(self.width)?.checked_add(x / 5)?;
        let block = self.blocks.get(bi)?;
        let physical = block.tiles.get((y % 5) * 5 + x % 5)?;
        let anchor = if matches!(physical.kind, 3 | 9) && physical.a != -1 {
            if !(0..5).contains(&physical.a) || !(0..5).contains(&physical.b) { return None; }
            block.tiles.get((physical.b * 5 + physical.a) as usize)?
        } else { physical };
        let t = crate::map::Tile::from_saved(physical);
        let a = crate::map::Tile::from_saved(anchor);
        Some(crate::behaviour::TileView {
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
        crate::behaviour::StreetMap::door_on_side(&crate::objects_week::Streets(self.map), building_type, side)
    }
    fn street_kind_used(&self, kind: u8) -> bool {
        self.map.kind_has_pavement(kind)
    }
}

#[cfg(test)]
#[test]
fn order_tile_test_observes_same_tick_anchor_damage() {
    use crate::behaviour::StreetMap;
    use formats::save::city::{Block, Kind3, Tile, TileBase};
    let mut map = crate::map::Map::from_spec("size 1 1");
    map.tile_mut(1, 1).unwrap().kind = 9;
    map.tile_mut(1, 1).unwrap().bits38 = 0x800;
    map.tile_mut(2, 1).unwrap().kind = 9;
    map.tile_mut(2, 1).unwrap().anchor = Some((1, 1));
    let building = Building {
        bits_28: 0, b_34: 0, b_35: 0, bits_40_hi: 0, bits_38_a: 2, bits_38_b: 0x40,
        bits_38_c: 0, b_3c: 0, bits_40_lo: 0,
    };
    let k3 = Kind3 {
        b_44: 0, w_4e: 0, w_54: 0, b_50: 0, b_51: 0, w_56: 0, b_52: 0,
        w_58: [0; 4], b_4c: 0, v_48: 0, w_64: [0; 3], v_60: 0,
    };
    let base = TileBase {
        b_7: 9, b_4: 0, b_5: 0, b_6: 0, sub_count: 0, subs: vec![], b_8: 0,
        path_words: vec![], path_bytes: vec![], path_c: 0, path_e: 0, path_10: 0, path_12: 0,
    };
    let tile = Tile { kind: 9, a: -1, b: -1, base, body: TileBody::Kind9 { building, k3, v_6c: 0 } };
    let mut tiles = vec![tile; 25];
    tiles[7].a = 1;
    tiles[7].b = 1;
    if let TileBody::Kind9 { building, .. } = &mut tiles[7].body {
        building.bits_38_a = 0;
        building.bits_38_b = 0x100;
    }
    let blocks = [Block {
        b_68: 0, b_69: 0, b_6e: 0, b_6f: 0, v_64: 0,
        v_6a: formats::save::objects::GangBytes::ZERO, b_78: 0,
        v_79: formats::save::objects::GangBytes::ZERO, tiles,
    }];
    let streets = LiveStreets { map: &map, blocks: &blocks, width: 1, height: 1 };
    assert_eq!(map.virtual_tile(2, 1).unwrap().bits38 & 7, 0);
    let live = streets.tile(2, 1).unwrap();
    assert_eq!((live.flags, live.busy), (0x40, 2));
    let mut rng = crate::rng::GameRng::new(0);
    assert!(!crate::behaviour::building_enterable(&mut rng, &streets, 2, 1));
    assert_eq!(rng.seed, 0, "current damage rejects the part before a door draw");
}

pub(super) fn enterable(w: &mut World, r: &PeopleRun, x: i16, y: i16) -> bool {
    let streets = LiveStreets {
        map: r.d.map, blocks: &w.game.city.blocks,
        width: w.game.city.blocks_w as usize, height: w.game.city.blocks_h as usize,
    };
    crate::behaviour::building_enterable(&mut w.rng, &streets, x, y)
}

/// `Pos_street_tile_near` 0x609F40(x, y, gang `gi`) for a building tile (kind 1..10, flags without 0x480, not
/// busy; else false, no draws):
/// - a **closed lot** (kind 1, `Building_is_closed` +0x28 bit 4) without a door onto a street
///   (`Pos_has_door_street` 0x60DB50): the inner 3 × 3 tiles of its block (not the centre; pointer slots `5·i + j`, i
///   outer, i.e. x outer / y inner, column by column like `centre_search`; run 34 AA, decompile 0x609F40) are
///   searched for the first one with a street door that the gang owns or controls (virtual `+0x60` / `+0x58`), and
///   that tile's door scan (one `rand() % 4`) is the result; none → false. No `Pos_building_enterable` on the
///   candidates (unlike the centre search). The door scan (label 0x60A3A8) runs without testing the candidate's
///   kind / flags / busy ([`crate::behaviour::door_scan`]; run 50 a, decompile 0x609F40). Emulator golden os4_9
///   (set up on the closed lot (87, 82)).
/// - a block centre: kind 2 → the main tile's door scan (the main tile by `+0x56` / `+0x58`, 0x664D50, not tested
///   either; run 50 a); else the gang-owned search
///   ([`crate::gang_ai_recruit::centre_search`]);
/// - any other tile: its own door scan (as `Pos_building_enterable` 0x609CF0).
pub(super) fn street_tile_near(w: &mut World, r: &PeopleRun, gi: u8, x: i16, y: i16) -> bool {
    use crate::behaviour::StreetMap;
    let map = r.d.map;
    let streets = LiveStreets {
        map, blocks: &w.game.city.blocks,
        width: w.game.city.blocks_w as usize, height: w.game.city.blocks_h as usize,
    };
    let Some(t) = streets.tile(x, y) else { return false };
    if !(t.kind > 0 && t.kind < 11 && t.flags & 0x480 == 0 && t.busy == 0) {
        return false;
    }
    let closed = map.tile(x.into(), y.into()).is_some_and(|t| t.flags28 & 0x10 != 0);
    let links = |w: &World| -> std::sync::Arc<crate::world::fast_hash::LinkMap> {
        crate::world::fast_hash::link_map(&w.tile_links)
    };
    let gi = usize::from(gi);
    if t.kind == 1 && closed && !crate::path::has_door_street(map, x.into(), y.into()) {
        let (bx, by) = (i32::from(x) / 5 * 5, i32::from(y) / 5 * 5);
        let links = links(w);
        for dx in 1..4 {
            for dy in 1..4 {
                if (dx, dy) == (2, 2) {
                    continue;
                }
                let (tx, ty) = (bx + dx, by + dy);
                if crate::path::has_door_street(map, tx, ty) && crate::gang_ai_recruit::tile_of_gang(w, &links, tx, ty, gi) {
                    let Some(ct) = streets.tile(tx as i16, ty as i16) else { return false };
                    return crate::behaviour::door_scan(&mut w.rng, &streets, &ct, tx as i16, ty as i16);
                }
            }
        }
        return false;
    }
    if x % 5 == 2 && y % 5 == 2 && t.kind != 2 {
        let links = links(w);
        let mut rng = w.rng;
        let ok = crate::gang_ai_recruit::centre_search(&mut rng, &streets, &|tx, ty| crate::gang_ai_recruit::tile_of_gang(w, &links, tx, ty, gi), x, y);
        w.rng = rng;
        return ok;
    }
    if x % 5 == 2 && y % 5 == 2 {
        let (mx, my) = t.main;
        let Some(mt) = streets.tile(mx, my) else { return false };
        return crate::behaviour::door_scan(&mut w.rng, &streets, &mt, mx, my);
    }
    crate::behaviour::building_enterable(&mut w.rng, &streets, x, y)
}

/// Collect at 0x4D8EA0, after checking the order's block grid.
fn collection_target(w: &mut World, r: &PeopleRun, gang: Option<ObjId>, x: i16, y: i16, skip_empty: bool) -> bool {
    let Some((bi, k)) = idx(w, x, y) else { return false };
    // 0x609CF0 can draw a random door even for an unowned shop. Keep that
    // draw before GO6 rejects an empty shop or the rest of the city changes.
    if !matches!(kind(w, bi, k), 3 | 9) || !enterable(w, r, x, y) {
        return false;
    }
    let (c, own) = links(w, bi, k);
    // The controller must be a shopkeeper (class 0x0F, emulator golden order_steps01 p17).
    if own.is_none() || own != gang || c.is_none_or(|c| class_byte(w, c) != 0x0F) {
        return false;
    }
    let f = flags(w, bi, k);
    f & 1 == 0 && f & 8 == 0 && f & 2 == 0 && !(skip_empty && empty_shop(w, bi, k))
}

/// `Order_tile_test` 0x4D8EA0 for order types 7 and 0x12 (other types: false): may the tile (x, y) be worked next?
fn tile_test(w: &mut World, r: &PeopleRun, p: &Person, ty: u8, x: i16, y: i16) -> bool {
    let o = p.order.as_ref().unwrap();
    let gang = my_gang(w, p);
    match ty {
        COLLECT => {
            if !gbit(&o.grid_28, i32::from(x / 5), i32::from(y / 5)) {
                return false;
            }
            collection_target(w, r, gang, x, y, fix_go6())
        }
        EXTORT => {
            if !gbit(&o.grid_28, i32::from(x), i32::from(y)) {
                return false;
            }
            let Some((bi, k)) = idx(w, x, y) else { return false };
            if !matches!(kind(w, bi, k), 3 | 9) || !enterable(w, r, x, y) {
                return false;
            }
            let (_, own) = links(w, bi, k);
            if own.is_some() && own == gang {
                let f = flags(w, bi, k);
                set_flags(w, bi, k, f | 4);
                return false;
            }
            let f = flags(w, bi, k);
            f & 4 == 0 && f & 2 == 0
        }
        INTIMIDATE => {
            if !gbit(&o.grid_28, i32::from(x), i32::from(y)) {
                return false;
            }
            let Some((bi, k)) = idx(w, x, y) else { return false };
            if !matches!(kind(w, bi, k), 3 | 9) || !enterable(w, r, x, y) {
                return false;
            }
            let f = flags(w, bi, k);
            f & 4 == 0 && f & 2 == 0 && f & 0x10 == 0
        }
        // explore (12): a building (kind 1..11) of a listed block that the gang has not been in (virtual +0x90)
        12 => {
            if !gbit(&o.grid_28, i32::from(x / 5), i32::from(y / 5)) {
                return false;
            }
            let Some((bi, k)) = idx(w, x, y) else { return false };
            if !(1..12).contains(&kind(w, bi, k)) || !enterable(w, r, x, y) {
                return false;
            }
            let me = (p.body.f_84 & 0x1F) as u8;
            !super::order_explore::gang_bit(w, bi, k, me) && flags(w, bi, k) & 2 == 0
        }
        _ => false,
    }
}

/// `Order_pick_tile` 0x4D8950: the first tile that passes [`tile_test`] on growing square rings around the
/// gangster's tile (ring order: the four axis points, then per offset i the eight points (x+i, y±r), (x−i, y±r),
/// (x+r, y±i), (x−r, y±i) in that order (run 54 a: (x+r, y−i) before (x−r, y+i), decompile 0x4D8950; emulator W
/// trace, hum2 week 14 tick 13578), then the four corners); the gangster's own position when a whole ring is off the
/// map. The sub-tile bytes of a found tile are 0x30 (`Pos_init` 0x606340).
///
/// Run 82 r (every edition, the same tiles): [`tile_test`] is false without side effects for every tile whose bit of
/// the order's grid `+0x28` is clear (its first test) and for every other order type; so the rings that miss the
/// grid's set bits are skipped, the search stops (the gangster's position, as the last ring off the map gives) past
/// the farthest of them, and only the tiles of a set bit are tested. The whole-map search of a gangster whose grid
/// had no tile left was 4 % of a late Huge tick.
pub(super) fn pick_tile(w: &mut World, r: &PeopleRun, p: &Person, ty: u8) -> Pos {
    let (mw, mh) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    // the grid cell a tile tests (`x / 5` rounds towards 0, as the test does) and the set cells' bounds
    let blocks = match ty {
        COLLECT | 12 => true,
        EXTORT | INTIMIDATE => false,
        _ => return p.body.pos,
    };
    let Some(bounds) = p.order.as_ref().and_then(|o| grid_bounds(&o.grid_28)) else { return p.body.pos };
    match ring_pick((p.body.pos.x, p.body.pos.y), (mw, mh), Some((bounds, blocks)), |x, y| tile_test(w, r, p, ty, x, y)) {
        Some((x, y)) => Pos { x, y, sx: 0x30, sy: 0x30 },
        None => p.body.pos,
    }
}

/// [`pick_tile`]'s rings round `(px, py)` on a city of `mw` × `mh` tiles: the first tile in ring order that passes
/// `test`, `None` (the start position) once a whole ring is off the city. `skip` = (the set cells' bounds of the
/// grid, whether a cell is a block): the tiles outside them are not tested, the rings that miss them are skipped
/// and the search ends past the farthest of them (`test` must be false without side effects there).
pub(super) fn ring_pick(
    (px, py): (i16, i16),
    (mw, mh): (i32, i32),
    skip: Option<(((i32, i32), (i32, i32)), bool)>,
    mut test: impl FnMut(i16, i16) -> bool,
) -> Option<(i16, i16)> {
    let (cx, cy) = (i32::from(px), i32::from(py));
    // the tiles whose cell can be inside the bounds (a superset: `x / 5` of −4..−1 is 0) and the farthest ring
    let area = skip.map(|((g0, g1), blocks)| {
        let (t0, t1) = if blocks { ((g0.0 * 5 - 4, g0.1 * 5 - 4), (g1.0 * 5 + 4, g1.1 * 5 + 4)) } else { (g0, g1) };
        let reach = [t0.0 - cx, t1.0 - cx, t0.1 - cy, t1.1 - cy].iter().map(|d| d.abs()).max().unwrap_or(0);
        (g0, g1, blocks, t0, t1, reach)
    });
    let in_grid = |x: i16, y: i16| match area {
        None => true,
        Some((g0, g1, blocks, ..)) => {
            let cell = |v: i16| if blocks { i32::from(v / 5) } else { i32::from(v) };
            (g0.0..=g1.0).contains(&cell(x)) && (g0.1..=g1.1).contains(&cell(y))
        }
    };
    for rad in 1i32.. {
        let (rx, ry) = (rad as i16, rad as i16);
        if cx - rad < 0 && mw <= cx + rad && mh <= cy + rad && cy - rad < 0 {
            return None;
        }
        if let Some((_, _, _, t0, t1, reach)) = area {
            if rad > reach {
                // no later ring reaches a tile of a set bit: every test is false up to the last ring
                return None;
            }
            // the ring (the square's edge) misses the tiles of the bounds: every test false
            let meets = t0.0 <= cx + rad
                && t1.0 >= cx - rad
                && t0.1 <= cy + rad
                && t1.1 >= cy - rad
                && (t0.0 <= cx - rad || t1.0 >= cx + rad || t0.1 <= cy - rad || t1.1 >= cy + rad);
            if !meets {
                continue;
            }
        }
        let mut cand: Vec<(i16, i16)> = vec![(px, py + ry), (px, py - ry), (px + rx, py), (px - rx, py)];
        for i in 1..rad {
            let i = i as i16;
            cand.extend([
                (px + i, py + ry),
                (px + i, py - ry),
                (px - i, py + ry),
                (px - i, py - ry),
                (px + rx, py + i),
                (px + rx, py - i),
                (px - rx, py + i),
                (px - rx, py - i),
            ]);
        }
        cand.extend([(px + rx, py + ry), (px + rx, py - ry), (px - rx, py + ry), (px - rx, py - ry)]);
        for (x, y) in cand {
            if in_grid(x, y) && test(x, y) {
                return Some((x, y));
            }
        }
    }
    unreachable!()
}

/// The smallest and largest x and y of the set bits of `g` inside its `w` × `h` cells (`None`: no bit set).
fn grid_bounds(g: &formats::save::objects::BitGrid) -> Option<((i32, i32), (i32, i32))> {
    let (gw, gh) = (g.w as usize, g.h as usize);
    let n = (gw * gh).min(g.data.len() * 8);
    let mut b: Option<((i32, i32), (i32, i32))> = None;
    for (i, &byte) in g.data.iter().enumerate() {
        if byte == 0 || i * 8 >= n {
            continue;
        }
        for k in 0..8 {
            let c = i * 8 + k;
            if c >= n || byte & (0x80 >> k) == 0 {
                continue;
            }
            let (x, y) = ((c % gw) as i32, (c / gw) as i32);
            b = Some(match b {
                None => ((x, y), (x, y)),
                Some((lo, hi)) => ((lo.0.min(x), lo.1.min(y)), (hi.0.max(x), hi.1.max(y))),
            });
        }
    }
    b
}

/// `Order_rivals_check` 0x4DD1B0 on the tile (x, y): false when a hood of a rival gang stands on it, his gang is
/// marked by the squad (`HoodBase_marked_for_gang` 0x461600 = `+0x84` bit 8 + g of the gangster or a hood of
/// `+0x114`), he himself is marked for our gang (0x461600 with ECX = that hood, disassembly 0x4DD2E9; run 24 R,
/// emulator golden r_rival) and the stance `+0x4BB` towards his gang is above 1; also marks the tile
/// for the gang (tile bit g of `+0x28`) and the controller's hood bit. Ignored (true) for crime types whose table
/// byte (0x79D538) is 2 and for orders with flag bit 1.
/// The controller can be the gangster himself (his HQ): the mark then goes to his loaded copy `p` as well, or
/// `r.store` would overwrite it (run 24 R, emulator golden r_hq in `run24_explore_golden`).
pub(super) fn rivals_ok(w: &mut World, map: &crate::map::Map, p: &mut Person, x: i16, y: i16) -> bool {
    let me = (p.body.f_84 & 0x1F) as u8;
    // the known-by bits: `+0x84` bits 8..11 and (run 82 z) gangs 4..7 of a game of more gangs (crate::gang_bits)
    let hood_bits = |w: &World, id: ObjId| w.obj(id).data.hood_base().map_or(0, |_| crate::gang_bits::hood_known_mask(w, id));
    let mut mask = ((p.body.f_84 >> 8) & 0xF) as u8 | w.wide_bits.hood_known.get(&p.id).copied().unwrap_or(0) << 4;
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        mask |= hood_bits(w, h);
    }
    let gang = my_gang(w, p);
    let stance = gang.and_then(|g| match &w.obj(g).data {
        ObjData::Gang(d) => Some(d.stance),
        _ => None,
    });
    let n = w.gang_bytes();
    let mut conflict = false;
    for &e in w.tile_people.at(x, y) {
        if !matches!(class_byte(w, e), 0x1C | 0x1D | 0x1F) {
            continue;
        }
        let Some(h) = w.obj(e).data.hood_base() else { continue };
        let og = (h.flags & 0x1F) as u8;
        if og != 0xF
            && (p.body.f_84 ^ h.flags) & 0x1F != 0
            && usize::from(og) < n
            && mask & (1 << og) != 0
            && (if me < 4 { h.flags & (0x100 << me) != 0 } else { crate::gang_bits::hood_knows(w, e, usize::from(me)) })
            && stance.is_some_and(|s| s[usize::from(og)] > 1)
        {
            conflict = true;
        }
    }
    if let Some((bi, k)) = idx(w, x, y) {
        let order = p.order.as_ref().map(|o| o.f_10);
        set_gang_bit(w, bi, k, me, p.id, crate::incidents::DiscoveryMethod::Approach { order });
        // virtual +0xA8 (0x4DD340): a kind-6 / 7 / 8 part marks its anchor's controller (run 27 C, golden r_wk6c)
        if let Some(c) = controller(w, map, bi, k) {
            if matches!(class_byte(w, c), 0x1C | 0x1E) && me >= 4 {
                crate::gang_bits::hood_mark(w, c, usize::from(me));
            } else if matches!(class_byte(w, c), 0x1C | 0x1E) && me < 4 {
                if let Some(hb) = super::people::hood_base_mut(&mut w.obj_mut(c).data) {
                    hb.flags |= 1 << (8 + me);
                }
                if c == p.id {
                    p.body.f_84 |= 1 << (8 + me);
                }
            }
        }
    }
    let o = p.order.as_ref().unwrap();
    // the first 32 entries of the order-fight table (0x79D538), 0 for the other order types
    let t = if o.f_10 < 32 { super::gang_fight::order_fight(o.f_10 as u8) } else { 0 };
    if t == 2 || order_flags(o) & 2 != 0 {
        conflict = false;
    }
    !conflict
}

/// A one-phrase speech of the human gang's gangster `p` (`Speech_say` 0x6ABEA0; a [`Ph::Rand`] draws the CRT
/// `rand()` 0x76B160, not the game generator — emulator: draws from 0x4D0E59 / 0x4D0EC0). `tick::sounds`.
pub(super) fn say(w: &mut World, p: &Person, human: bool, ph: Ph) {
    sounds::human_say1(w, human, p.id, p.body.pos, ph);
}

/// The gangster's "Offer" and the bribed person's answer (0x4D0060): accepted "OkNormal1..3" (one draw), refused
/// "NoBribe" (none); the answer in the voice of `to` (the order target, 0 without one).
pub(super) fn bribe_speech(w: &mut World, p: &Person, human: bool, to: Option<ObjId>, ok: bool) {
    let g2 = to.map_or(0, |t| sounds::gender(w, t));
    sounds::human_say(w, human, p.id, p.body.pos, |w, g| [(0xD, g), (if ok { sounds::roll(w, 0x31, 3) } else { 0x41 }, g2), sounds::NO]);
}

/// The intimidation speech (0x4D1200): the answer of `to` (voice 0 without one) is drawn first — "OkWeak1..4" when
/// he gives in, else "HuhNoWay1..4" — then the gangster's "WordWanted1..3".
pub(super) fn intimidate_speech(w: &mut World, p: &Person, human: bool, to: Option<ObjId>, ok: bool) {
    let g2 = to.map_or(0, |t| sounds::gender(w, t));
    sounds::human_say(w, human, p.id, p.body.pos, |w, g| {
        let reply = sounds::roll(w, if ok { 0x34 } else { 0x46 }, 4);
        [(sounds::roll(w, 0x1D, 3), g), (reply, g2), sounds::NO]
    });
}

/// `Order_report_failed` 0x481290 (kind 8 "<order> order failed." on the gang's log, `message_log`) when the
/// order has flag bit 5 or 7 and he is in a gang. The police tip (virtual `+0x144` → crime event `+0x24` += 5,
/// 0x5A4780) is [`super::crime_commit::tip`].
pub(super) fn report_failed(w: &mut World, _r: &mut PeopleRun, p: &Person, me: u8) {
    if let Some(o) = p.order.as_ref().filter(|o| me != 0xF && order_flags(o) & 0xA0 != 0) {
        crate::message_log::order_report(w, crate::message_log::KIND_ORDER_FAILED, p.id, p.body.f_84, p.body.pos, o.f_10);
    }
}

/// The protection amount of a business: block byte `+0x79 + g` × the record's `PR` × 50 / 100 (C division).
fn protection_amount(w: &World, bi: usize, b_44: u8, g: u8) -> i32 {
    // the block's `+0x79 + g` bytes: `v_79` is the unaligned u32 at +0x79, so byte g of it
    let byte = if usize::from(g) < crate::gang_slots::MAX_GANGS { i32::from(w.game.city.blocks[bi].v_79[usize::from(g)]) } else { 0 };
    let pr = w.game.economy.businesses.get(usize::from(b_44)).map_or(0, |r| i32::from(r.protection as i16));
    (byte * pr * 50) / 100
}

/// Virtual `+0x114(gangster, mode)` of a kind-3 / 9 tile 0x626EE0: mode 1 = the fee `+0x4E`, mode 2 = the arrears
/// `+0x54`; −1 unless the tile's owner is the gangster's gang; paid from the till `+0x48` when it holds enough
/// (the arrears are zeroed, `-1` and the fee added to the arrears when not).
fn take_fee(w: &mut World, bi: usize, k: usize, gang: Option<ObjId>, mode: u8) -> i32 {
    let (bi, k) = fwd(w, bi, k); // 0x6B77E0
    let (_, own) = links(w, bi, k);
    if own.is_none() || own != gang {
        return -1;
    }
    let (TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. }) = &mut w.game.city.blocks[bi].tiles[k].body else { return -1 };
    let amount = match mode {
        1 => i32::from(k3.w_4e as i16),
        2 => i32::from(k3.w_54 as i16),
        _ => return -1,
    };
    if amount <= k3.v_48 as i32 {
        if mode == 2 {
            k3.w_54 = k3.w_54.wrapping_sub(amount as u16);
        }
        k3.v_48 = (k3.v_48 as i32 - amount) as u32;
        return amount;
    }
    if mode == 1 {
        k3.w_54 = k3.w_54.wrapping_add(amount as u16);
    }
    -1
}

/// The common tail of a successful extortion: hostility −16, fear +16, owner = the gang, fee set and taken.
/// The owner call is `+0xB4(gang, gangster +0xC0)`; `Tile_set_owner` 0x526570 (`RET 8`) never reads its second
/// argument, so it has no effect.
#[allow(clippy::too_many_arguments)]
fn take_over(w: &mut World, p: &Person, ctrl: ObjId, bi: usize, k: usize, gang: Option<ObjId>, me: u8) {
    // every tile call below (`+0xA4`, `+0xB4`, `+0x12C` type, `+0x138` fee, `+0x114`) forwards on a linked part;
    // the block (`+0x79 + g`) is the part's own, the same block as the anchor's
    let (bi, k) = fwd(w, bi, k);
    if is_human(w, gang) {
        set_known(w, bi, k, me, 0);
    }
    change_attitude(w, ctrl, me, -16, 16);
    set_owner(w, bi, k, gang);
    let b_44 = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } => k3.b_44,
        _ => 0,
    };
    let amount = protection_amount(w, bi, b_44, me);
    if let TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
        k3.w_4e = amount as u16;
    }
    let a = take_fee(w, bi, k, gang, 1);
    let b = take_fee(w, bi, k, gang, 2);
    if a + b > 0 {
        if let Some(t) = takings_mut(&mut w.obj_mut(p.id).data) {
            *t = t.wrapping_add((a + b) as u32);
        }
    }
}

/// A refused demand: the known nibble (human gang), flag bit 2, report, tip.
fn refused(w: &mut World, r: &mut PeopleRun, p: &Person, bi: usize, k: usize, ctrl: ObjId, gang: Option<ObjId>, me: u8) {
    if is_human(w, gang) && known(w, bi, k, me) == 0 {
        set_known(w, bi, k, me, 1);
    }
    let f = flags(w, bi, k);
    set_flags(w, bi, k, f | 4);
    report_failed(w, r, p, me);
    super::crime_commit::tip(p, w, r, ctrl);
}

/// `Order_extort_act` 0x4DD9C0 on the tile at (x, y): true = the business now pays protection.
pub fn extort_act(p: &Person, w: &mut World, r: &mut PeopleRun, x: i16, y: i16) -> bool {
    let Some((bi, k)) = idx(w, x, y) else { return false };
    if !matches!(kind(w, bi, k), 3 | 9) {
        return false;
    }
    let (ctrl, _) = links(w, bi, k);
    let Some(ctrl) = ctrl else { return false };
    if w.obj(ctrl).data.actor().is_some_and(|a| a.bits_24b != 0) {
        return false;
    }
    let me = (p.body.f_84 & 0x1F) as u8;
    let gang = my_gang(w, p);
    if (0..4).any(|g| controlled_by(w, r.d.map, bi, k, g)) {
        // a gang runs the business: only a mark when it is not ours
        if !controlled_by(w, r.d.map, bi, k, me) {
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f | 4);
            report_failed(w, r, p, me);
        }
        return false;
    }
    let skill = i32::from(intimidation(&w.obj(p.id).data));
    if (0..4).any(|g| owned_by(w, bi, k, g)) {
        if owned_by(w, bi, k, me) {
            return false;
        }
        // owned by another gang: take over only when the owner's pull is weaker
        let (_, owner) = links(w, bi, k);
        let Some(owner) = owner else { return false };
        let og = crate::actions::gang_index(w, owner);
        let count = |w: &World, g: Option<ObjId>| match g.map(|g| &w.obj(g).data) {
            Some(ObjData::Gang(d)) => gcount(&d.grid_b),
            _ => 0,
        };
        // the counts are crossed (disassembly 0x4DDCF3..0x4DDD4E, emulator golden): the owner's attitude goes with
        // our grid +0x54C count, ours with the owner's
        let theirs = i32::from(attitude(w, ctrl, og)) + count(w, gang);
        let mine = i32::from(attitude(w, ctrl, me)) + count(w, Some(owner)) + 0x14;
        if mine >= theirs {
            if is_human(w, gang) && known(w, bi, k, me) == 0 {
                set_known(w, bi, k, me, 1);
            }
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f | 4);
            report_failed(w, r, p, me);
            return false;
        }
    }
    if i32::from(attitude(w, ctrl, me)) >= skill + 0x6C {
        refused(w, r, p, bi, k, ctrl, gang, me);
        return false;
    }
    take_over(w, p, ctrl, bi, k, gang, me);
    true
}

// ---------------------------------------------------------------------------------------------------------------
// The step functions
// ---------------------------------------------------------------------------------------------------------------

/// `0x4D0B10` (`ty` = 18) and `0x4CD730` (`ty` = 7).
pub fn step(p: &mut Person, w: &mut World, r: &mut PeopleRun, ty: u8) {
    let Some(o) = p.order.as_ref() else { return };
    let f = order_flags(o);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    let reload = w.tables.crimes.get(usize::from(ty)).map_or(0, |c| c.order_time) as i16;
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pick = pick_tile(w, r, p, ty);
            set_order_pos(p, pick);
            let o = p.order.as_mut().unwrap();
            let same = pick.x == p.body.pos.x && pick.y == p.body.pos.y && pick.sx == p.body.pos.sx && pick.sy == p.body.pos.sy;
            if same {
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 4));
                return;
            }
            // the walk goes to the street spot next to the building; the order keeps the building's position
            if w.tile_exists(pick.x, pick.y) {
                let (bi, k) = idx(w, pick.x, pick.y).unwrap();
                if (1..11).contains(&kind(w, bi, k)) {
                    let mut spot = pick;
                    if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                        set_order_pos(p, spot);
                    }
                }
            }
            walk_to_target(p, w, r);
            set_order_pos(p, pick);
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, with_phase(f, 1));
        }
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            let ok = enterable(w, r, pos.x, pos.y) && (ty == COLLECT || rivals_ok(w, r.d.map, p, pos.x, pos.y));
            if ty == COLLECT && !ok {
                // 0x411E80 on the grid (a no-op: the bit is set) and back to phase 0
                let o = p.order.as_mut().unwrap();
                let f = order_flags(o);
                set_order_flags(o, f & 0x83FF);
                gset(&mut o.grid_28, i32::from(pos.x / 5), i32::from(pos.y / 5));
                return;
            }
            if ok {
                let o = p.order.as_ref().unwrap();
                let f = order_flags(o);
                if f & 0x100 == 0 {
                    walk_squad(p, w, r);
                    let o = p.order.as_mut().unwrap();
                    set_order_flags(o, with_phase(f, 2));
                    super::squad_enter::arrival_alarm(p, w, r);
                } else {
                    set_order_flags(p.order.as_mut().unwrap(), f & !0x100);
                    super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
                }
                return;
            }
            // extort: the way is blocked — mark the building and start again
            let human = is_human(w, my_gang(w, p));
            sounds::human_say1(w, human, p.id, p.body.pos, Ph::Rand(4, 2)); // "Targetdestroyed1/2"
            if let Some((bi, k)) = idx(w, pos.x, pos.y) {
                if (1..11).contains(&kind(w, bi, k)) {
                    let f = flags(w, bi, k);
                    set_flags(w, bi, k, f | 4);
                }
            }
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, f & 0x83FF);
        }
        2 | 3 => {
            if phase(f) == 2 {
                let o = p.order.as_mut().unwrap();
                set_order_flags(o, with_phase(f, 3));
                super::squad_enter::enter(p, w, r);
                if ty == COLLECT {
                    // collect returns here (case 2 of 0x4CD730); extort goes on into phase 3 (emulator golden)
                    return;
                }
            }
            let pos = order_pos(p);
            let o = p.order.as_mut().unwrap();
            if o.f_08 == reload {
                match ty {
                    EXTORT => {
                        // 0x411E80 on grid +0x38 at the gangster's tile
                        let (gx, gy) = (p.body.pos.x, p.body.pos.y);
                        let o = p.order.as_mut().unwrap();
                        if o.grid_38.w > 0 {
                            gset(&mut o.grid_38, i32::from(gx), i32::from(gy));
                        }
                        // the tile's controller (+0xA8, read before the act) answers in his voice
                        let ctrl = controller_at(w, r.d.map, pos.x, pos.y);
                        let ok = extort_act(p, w, r, pos.x, pos.y);
                        let human = is_human(w, my_gang(w, p));
                        // two CRT draws on both outcomes (emulator golden): the answer first ("OkWeak1..4" when he
                        // pays, else "NotPaying1..3"), then the gangster's "Extort1..4"
                        let g2 = ctrl.map_or(0, |c| sounds::gender(w, c));
                        sounds::human_say(w, human, p.id, p.body.pos, |w, g| {
                            let reply = if ok { sounds::roll(w, 0x34, 4) } else { sounds::roll(w, 0x38, 3) };
                            [(sounds::roll(w, 0x19, 4), g), (reply, g2), sounds::NO]
                        });
                    }
                    _ => collect_act(p, w, r, pos),
                }
            }
            let o = p.order.as_mut().unwrap();
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(i16::from(w.game.city.g_16d8));
            } else {
                o.f_08 = reload;
                let f = order_flags(o);
                set_order_flags(o, f & 0x83FF);
            }
        }
        4 => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, f | 1);
        }
        _ => {
            if ty == COLLECT {
                let o = p.order.as_mut().unwrap();
                set_order_flags(o, f | 1);
            }
        }
    }
}

/// Phase 3 of the collect step: every protected business (owner = the gang, controller not ours) of the inner 3 × 3
/// tiles of the order's block that was not collected yet pays its fee and arrears to the gangster.
fn collect_act(p: &mut Person, w: &mut World, r: &mut PeopleRun, pos: Pos) {
    use crate::city_rules::Collection;
    let human = is_human(w, my_gang(w, p));
    let (bx, by) = (i32::from(pos.x / 5), i32::from(pos.y / 5));
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let bi = (by * bw + bx) as usize;
    if bi >= w.game.city.blocks.len() {
        return;
    }
    let skip_empty = fix_go6();
    let (mut all_ok, paid) = collect_block(p, w, r, bi, false, skip_empty);
    // Game Rules: a paying stop can cover its immediate neighbours. Never chain
    // from those blocks, invent a second visit or move money past the collector.
    let reach = w.city_rules.collection;
    if human && paid && reach != Collection::Block {
        for (x, y) in hit_blocks(bx, by, 1, bw, bh) {
            if (x, y) != (bx, by) && reach.covers(x - bx, y - by) {
                all_ok &= collect_block(p, w, r, (y * bw + x) as usize, true, skip_empty).0;
            }
        }
    }
    // the speech (CRT `rand()`): the answer "OkWeak1..4" (all paid) or "NotPaying1..3" first (voice 0), then the
    // gangster's "HereForTheMoney1..3"
    sounds::human_say(w, human, p.id, p.body.pos, |w, g| {
        let reply = if all_ok { sounds::roll(w, 0x34, 4) } else { sounds::roll(w, 0x38, 3) };
        [(sounds::roll(w, 0x10, 3), g), (reply, 0), sounds::NO]
    });
}

/// Returns (no refusals, collected money). Extra blocks get no second
/// attempt at a refused shop and must pass the door check without a walk.
fn collect_block(p: &mut Person, w: &mut World, r: &mut PeopleRun, bi: usize, extra: bool, skip_empty: bool) -> (bool, bool) {
    let gang = my_gang(w, p);
    let me = (p.body.f_84 & 0x1F) as u8;
    let human = is_human(w, gang);
    let mut paid = false;
    let mut all_ok = true;
    // the inner 3 x 3 tiles of the block (the block's tile pointers from +0x18 = slot 6; emulator golden)
    for rr in 1..4usize {
        for cc in 1..4usize {
            let k = 5 * cc + rr;
            // `+0x11C` = the anchor of a linked part (0x6B7A20), 0 for the business tile itself (0x626DB0): parts
            // are skipped, so a business pays once however many inner tiles it covers
            if !matches!(kind(w, bi, k), 3 | 9) || fwd(w, bi, k) != (bi, k) {
                continue;
            }
            if skip_empty && empty_shop(w, bi, k) {
                continue;
            }
            if !owned_by(w, bi, k, me) || controlled_by(w, r.d.map, bi, k, me) || flags(w, bi, k) & 1 != 0 {
                continue;
            }
            let (ctrl, _) = links(w, bi, k);
            let Some(ctrl) = ctrl else { continue };
            let (tx, ty) = (w.game.city.blocks[bi].tiles[k].base.b_4 as i16, w.game.city.blocks[bi].tiles[k].base.b_5 as i16);
            if extra && (flags(w, bi, k) & (2 | 8) != 0 || class_byte(w, ctrl) != 0x0F || !enterable(w, r, tx, ty)) {
                continue;
            }
            if class_byte(w, ctrl) == 0x0F && attitude(w, ctrl, me) < 0xB4 && rivals_ok(w, r.d.map, p, tx, ty) {
                let a = take_fee(w, bi, k, gang, 1);
                let b = take_fee(w, bi, k, gang, 2);
                if a + b < 0 {
                    let f = flags(w, bi, k);
                    if human && known(w, bi, k, me) == 0 {
                        set_known(w, bi, k, me, 1);
                    }
                    set_flags(w, bi, k, f | 8);
                    super::crime_commit::tip(p, w, r, ctrl);
                    all_ok = false;
                } else {
                    if human {
                        set_known(w, bi, k, me, 0);
                    }
                    let f = flags(w, bi, k);
                    set_flags(w, bi, k, f | 1);
                    paid |= a + b > 0;
                    if let Some(t) = takings_mut(&mut w.obj_mut(p.id).data) {
                        *t = t.wrapping_add((a + b) as u32);
                    }
                }
                continue;
            }
            change_attitude(w, ctrl, me, 16, 0);
            if human && known(w, bi, k, me) == 0 {
                set_known(w, bi, k, me, 1);
            }
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f | 8);
        }
    }
    (all_ok, paid)
}

// ---------------------------------------------------------------------------------------------------------------
// Bribe (17)
// ---------------------------------------------------------------------------------------------------------------

const BRIBE: u8 = 17;

/// The hood's intelligence (`+0x80`) of a gangster / lieutenant.
fn intelligence(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.hood_base().map_or(0, |h| h.intelligence)
}

/// `Actor_set_flag16` 0x5A3B50 / `Actor_clear_flag16` 0x5A3BB0: virtual `+0x34` / `+0x38` sets / clears
/// `+0x24` bit 16 + gang. In saved actor bits this is byte 7, bit gang (`ActorBits` keeps this byte).
pub fn set_bribed_flag(bits: &mut [u8], gang: u8) {
    if gang < 4 {
        if let Some(b) = bits.get_mut(7) {
            *b |= 1 << gang;
        }
    }
}

/// `Order_bribe_act` 0x4DD6A0 on `target` (an actor class 0x0F / 0x18 / 0x19 / 0x23): when the target's attitude
/// towards the gang is below skill + intelligence the gang pays (`+0x514` cash down, `+0x500` up by the order's
/// money `+0x20`), the target is marked (virtual `+0x34`: `+0x24` bit 16 + g, saved byte 7, above), its hostility
/// goes to 80 % and its fear to 110 %; else nothing is paid and `crime_commit::tip` handles any police tip. A
/// class-0x10 resident: the same unless he is a witness (`+0x64` bit 16): then the crime event holding
/// him (police 0x579470, then FBI 0x4F8620) loses him (0x723BB0) when one of its perpetrators is of our gang
/// (0x724D50; `tick::order_chain`). Other classes (police) only pay.
pub fn bribe_act(p: &Person, w: &mut World, r: &mut PeopleRun, target: ObjId) -> bool {
    let me = (p.body.f_84 & 0x1F) as u8;
    let skill = i32::from(intimidation(&w.obj(p.id).data));
    let intel = i32::from(intelligence(w, p.id));
    if skill + intel <= i32::from(attitude(w, target, me)) {
        super::crime_commit::tip(p, w, r, target);
        return false;
    }
    let money = p.order.as_ref().map_or(0, |o| o.f_20.0);
    if let Some(g) = my_gang(w, p) {
        if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
            d.cash = d.cash.wrapping_sub(money);
            d.f_500 = d.f_500.wrapping_add(money);
        }
    }
    if let Some(a) = w.obj_mut(target).data.actor_mut() {
        set_bribed_flag(&mut a.bits_24.0, me);
    }
    let tclass = class_byte(w, target);
    let witness = tclass == 0x10 && super::order_chain::flags64(w, target) & super::order_chain::WITNESS != 0;
    match tclass {
        // a witness (class 0x10, `+0x64` bit 16) leaves his crime event when a perpetrator is of our gang
        0x10 if witness => super::order_chain::bribe_witness(w, target, me),
        0x0F | 0x10 | 0x18 | 0x19 | 0x23 => {
            if usize::from(me) < w.gang_bytes() {
                // vt `+0x68` = `Actor_set_hostility` 0x5A2C50 and `Actor_set_gang_attr2` 0x5A42E0 on any class
                if let Some(a) = w.obj_mut(target).data.actor_mut() {
                    let m = usize::from(me);
                    a.hostility[m] = (u32::from(a.hostility[m]) * 0x50 / 100) as u8;
                    a.fear[m] = (u32::from(a.fear[m]) * 0x6E / 100).min(255) as u8;
                }
            }
        }
        _ => {}
    }
    true
}

/// The bribe step 0x4D0060. Targets of class 0x0F / 0x18 / 0x19 / 0x23 are walked to (their `+0x3E` / `+0x3F`
/// tile) and bribed in phase 3; a class-0x10 resident is met at an arrest marker (`tick::order_chain`: summoned in
/// phase 0, bribed in phase 1 once he waits there).
/// Phase 1 for the other targets: the street tile near the place, the rivals test and `Other_officers_near` 0x4C6A10
/// (run 35 M2) at the order's place; the street test is `Pos_street_tile_near` 0x609F40 on the place with no building
/// pre-test (decompile 0x4D0060; a non-building place fails at once, no draw): emulator `bribe_officers_golden` bof_0
/// at (74, 97) (back in the cases file, run 49 a6; it passed before with "a street tile passes").
pub fn bribe_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = p.order.as_ref() else { return };
    let f = order_flags(o);
    if f & 1 != 0 {
        if squad_ready(w, p.id) {
            next_order(p, w, r);
        }
        return;
    }
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    let tclass = target.map_or(0, |t| class_byte(w, t));
    let person_target = matches!(tclass, 0x0F | 0x18 | 0x19 | 0x23);
    let reload = w.tables.crimes.get(usize::from(BRIBE)).map_or(0, |c| c.order_time) as i16;
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let Some(t) = target else {
                next_order(p, w, r);
                return;
            };
            if person_target {
                let (tx, ty) = w.obj(t).data.actor().map_or((0, 0), |a| (i16::from(a.f_3e), i16::from(a.f_3f)));
                let pick = Pos { x: tx, y: ty, sx: 0x30, sy: 0x30 };
                set_order_pos(p, pick);
                if let Some((bi, k)) = idx(w, tx, ty) {
                    if (1..11).contains(&kind(w, bi, k)) {
                        let mut spot = pick;
                        if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                            set_order_pos(p, spot);
                        }
                    }
                }
                walk_to_target(p, w, r);
                set_order_pos(p, pick);
                let o = p.order.as_mut().unwrap();
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 1));
            } else if tclass == 0x10 {
                super::order_chain::meet_start(p, w, r, t);
            } else {
                next_order(p, w, r);
            }
        }
        1 if tclass == 0x10 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            super::order_chain::meet_step(p, w, r, target, super::order_chain::Meet::Bribe);
        }
        1 => {
            if !person_target {
                next_order(p, w, r);
                return;
            }
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            // run 35 M2: `Other_officers_near` 0x4C6A10 at the order's place, last (0x4D0060: street tile near,
            // rivals 0x4DD1B0, then no officers; code-read)
            let street_ok = street_tile_near(w, r, (p.body.f_84 & 0x1F) as u8, pos.x, pos.y);
            let ok = street_ok && rivals_ok(w, r.d.map, p, pos.x, pos.y) && !officers_at_order(p, w, r, target);
            if !ok {
                let human = is_human(w, my_gang(w, p));
                say(w, p, human, Ph::Rand(4, 2)); // "Targetdestroyed1/2"
                report_failed(w, r, p, (p.body.f_84 & 0x1F) as u8);
                let o = p.order.as_mut().unwrap();
                set_order_flags(o, f | 1);
                return;
            }
            if f & 0x100 == 0 {
                super::order_steps::walk_squad_n(p, w, r, 10);
                let o = p.order.as_mut().unwrap();
                set_order_flags(o, with_phase(f, 2));
                super::squad_enter::arrival_alarm(p, w, r);
            } else {
                set_order_flags(p.order.as_mut().unwrap(), f & !0x100);
                super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
            }
        }
        2 => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, with_phase(f, 3));
            super::squad_enter::enter(p, w, r);
        }
        3 => {
            let o = p.order.as_ref().unwrap();
            if o.f_08 == reload {
                let ok = target.is_some_and(|t| bribe_act(p, w, r, t));
                let human = is_human(w, my_gang(w, p));
                bribe_speech(w, p, human, target, ok);
                if !ok {
                    report_failed(w, r, p, (p.body.f_84 & 0x1F) as u8);
                    let o = p.order.as_mut().unwrap();
                    let f = order_flags(o);
                    set_order_flags(o, f | 1);
                }
            }
            let o = p.order.as_mut().unwrap();
            if o.f_08 < 1 {
                let f = order_flags(o);
                set_order_flags(o, with_phase(f, 4) | 1);
            } else {
                o.f_08 = o.f_08.wrapping_sub(i16::from(w.game.city.g_16d8));
            }
        }
        _ => {
            let o = p.order.as_mut().unwrap();
            set_order_flags(o, f | 1);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Intimidate (19)
// ---------------------------------------------------------------------------------------------------------------

const INTIMIDATE: u8 = 19;

/// `Other_officers_near` 0x4C6A10 at the order position (the arrival test of the intimidate step).
pub(crate) fn officers_at_order(p: &Person, w: &mut World, r: &mut PeopleRun, target: Option<ObjId>) -> bool {
    use super::fight_counts::{ent, other_officers_near, WorldCounts};
    let lawyer = super::gangster_orders::lawyer_gang(w, p.id);
    let order = p.order.as_ref().map(|o| (order_flags(o), target.map(|t| ent(w, t))));
    // the order's place `+0x14` (0x4D1200 passes `+0x54 → +0x14`; run 35 B: with bug GM3 the line of sight reads
    // its sub-tile x, so his own position gave another answer), not his position
    let at0 = order_pos(p);
    let mut c = WorldCounts { w: &mut *w, r: &mut *r, at: at0 };
    let at = c.tile();
    other_officers_near(&mut c, at, lawyer, order)
}

/// `Order_intimidate_act` 0x4DE030 (`this` = the gangster, arg = the person): false when he is gone or too hard
/// a nut (his attitude towards the gang `>=` the intimidation of the squad `+ 0x78`: the building he runs gets
/// mark bit 2, `+0xA4(gang, 2)` for the human gang; a squealing target tips the police: stub). Success: a
/// shopkeeper (class 0x0F) of a building that is free or ours becomes ours (hostility -32, fear +32, owner = the
/// gang, flag 0x10, known nibble 0); owned by another gang only the mark (flag 4); officials 0x18 / 0x19 / 0x23
/// fear +10; class 0x10 (`+0x64` bit 16 clear) fear +10; a class-0x10 witness: the event is looked up with the
/// gangster instead of the witness (BUGS.md GO5) and loses the witness when found (`tick::order_chain`). The owner
/// call `+0xB4(gang, 0)` (the extort act passes its `+0xC0`): `Tile_set_owner` 0x526570 ignores that argument.
pub fn intimidate_act(p: &Person, w: &mut World, r: &mut PeopleRun, target: ObjId) -> bool {
    if w.is_removed(target) || w.obj(target).data.life_state() != Some(0) {
        return false;
    }
    let me = (p.body.f_84 & 0x1F) as u8;
    let gang = my_gang(w, p);
    let human = is_human(w, gang);
    let mut sum = i32::from(intimidation(&w.obj(p.id).data));
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        sum += i32::from(intimidation(&w.obj(h).data));
    }
    let tclass = class_byte(w, target);
    let tile = w.obj(target).data.actor().and_then(|a| idx(w, i16::from(a.f_3e), i16::from(a.f_3f)));
    let business = tile.filter(|&(bi, k)| tclass == 0x0F && (1..11).contains(&kind(w, bi, k)));
    if sum + 0x78 <= i32::from(attitude(w, target, me)) {
        super::crime_commit::tip(p, w, r, target);
        report_failed(w, r, p, me);
        if let Some((bi, k)) = business {
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f | 4);
            if human {
                set_known(w, bi, k, me, 2);
            }
        }
        return false;
    }
    match tclass {
        0x0F => {
            if let Some((bi, k)) = business {
                let (_, owner) = links(w, bi, k);
                if owner.is_none() || owner == gang {
                    change_attitude(w, target, me, -32, 32);
                    let f = flags(w, bi, k);
                    set_flags(w, bi, k, f | 0x10);
                    set_owner(w, bi, k, gang);
                    set_known(w, bi, k, me, 0);
                } else {
                    let f = flags(w, bi, k);
                    set_flags(w, bi, k, f | 4);
                    if human {
                        set_known(w, bi, k, me, 2);
                    }
                }
            }
        }
        0x10 => {
            if super::order_chain::flags64(w, target) & super::order_chain::WITNESS == 0 {
                change_attitude(w, target, me, 0, 10);
            } else {
                super::order_chain::intimidate_witness(w, p.id, target, r.opts.fix_go5);
            }
        }
        0x18 | 0x19 | 0x23 => change_attitude(w, target, me, 0, 10),
        _ => {
            if let Some((bi, k)) = tile.filter(|&(bi, k)| (1..11).contains(&kind(w, bi, k))) {
                let f = flags(w, bi, k);
                set_flags(w, bi, k, f | 4);
            }
            return false;
        }
    }
    true
}

/// `Order_intimidate_step` 0x4D1200. With a target person (class 0x0F / 0x18 / 0x19 / 0x23; a class-0x10
/// resident is met at an arrest marker instead, `tick::order_chain`): walk to his tile, arrive (rivals / officers test), the squad goes in, and when the
/// timer equals the order time the act runs on him; the timer then runs out and the order ends. Without a target
/// (an area of tiles `+0x28`): the extort-like loop - pick the next tile (0x4D8950 / test 0x4D8EA0 case 0x13:
/// kind 3 / 9, enterable, flags 4 / 2 / 0x10 clear), walk, arrive, enter, wait out the timer and act on the
/// shopkeeper (virtual `+0xA8`), then back to phase 0 (the original clears the phase after the act, also on
/// success). Sounds: CRT `rand()` draws only (emulator goldens p36..p41 / os42..os55 compare the CRT state). The
/// arrival test of both branches is `Pos_street_tile_near` 0x609F40(order place, gang slot), as the decompile of
/// 0x4D1200 (run 49 a6; it was "enterable, or a street tile passes": a block-centre kind-3 / 9 tile, about 47 per
/// save, takes the gang-owned centre search, a closed lot (467 class-0x0F homes in 490 saves) its inner-ring search,
/// a non-building tile fails). 0x609130 is `Pos_not_equal` (his position against the picked spot).
pub fn intimidate_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(o) = p.order.as_ref() else { return };
    let f = order_flags(o);
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    let me = (p.body.f_84 & 0x1F) as u8;
    if f & 1 != 0 {
        if squad_ready(w, p.id) {
            next_order(p, w, r);
        }
        return;
    }
    let reload = w.tables.crimes.get(usize::from(INTIMIDATE)).map_or(0, |c| c.order_time) as i16;
    let human = is_human(w, my_gang(w, p));
    let speed = i16::from(w.game.city.g_16d8);
    let set = |p: &mut Person, v: u16| set_order_flags(p.order.as_mut().unwrap(), v);
    // walk to the picked spot (the order keeps the building's position); this closure is both `Pos_street_spot`
    // sites of 0x4D1200 (0x4D12E8 / 0x4D1C0C: target and area phase 0; `Pos_is_building` 1..=11 is 1..=10 here:
    // kind 11 does not load)
    let go = |p: &mut Person, w: &mut World, r: &mut PeopleRun, pick: Pos| {
        set_order_pos(p, pick);
        if let Some((bi, k)) = idx(w, pick.x, pick.y) {
            if (1..11).contains(&kind(w, bi, k)) {
                let mut spot = pick;
                if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                    set_order_pos(p, spot);
                }
            }
        }
        walk_to_target(p, w, r);
        set_order_pos(p, pick);
    };
    if let Some(t) = target {
        let tclass = class_byte(w, t);
        let person_target = matches!(tclass, 0x0F | 0x18 | 0x19 | 0x23);
        match phase(f) {
            0 => {
                if !squad_ready(w, p.id) {
                    push_stop_wait(p, w, r);
                    return;
                }
                if person_target {
                    let (tx, ty) = w.obj(t).data.actor().map_or((0, 0), |a| (i16::from(a.f_3e), i16::from(a.f_3f)));
                    go(p, w, r, Pos { x: tx, y: ty, sx: 0x30, sy: 0x30 });
                    let f = order_flags(p.order.as_ref().unwrap());
                    set(p, with_phase(f, 1));
                } else if tclass == 0x10 {
                    super::order_chain::meet_start(p, w, r, t);
                } else {
                    next_order(p, w, r);
                }
            }
            1 if tclass == 0x10 => {
                if !squad_ready(w, p.id) {
                    push_stop_wait(p, w, r);
                    return;
                }
                super::order_chain::meet_step(p, w, r, Some(t), super::order_chain::Meet::Intimidate);
            }
            1 => {
                if !person_target {
                    next_order(p, w, r);
                    return;
                }
                if !squad_ready(w, p.id) {
                    push_stop_wait(p, w, r);
                    return;
                }
                let pos = order_pos(p);
                let ok = street_tile_near(w, r, me, pos.x, pos.y) && rivals_ok(w, r.d.map, p, pos.x, pos.y) && !officers_at_order(p, w, r, Some(t));
                if !ok {
                    say(w, p, human, Ph::Rand(4, 2));
                    report_failed(w, r, p, me);
                    let f = order_flags(p.order.as_ref().unwrap());
                    set(p, f | 1);
                    return;
                }
                if f & 0x100 == 0 {
                    super::order_steps::walk_squad_n(p, w, r, 10);
                    super::squad_enter::arrival_alarm(p, w, r);
                    set(p, with_phase(f, 2));
                } else {
                    set(p, f & !0x100);
                    super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
                }
            }
            2 => {
                set(p, with_phase(f, 3));
                super::squad_enter::enter(p, w, r);
            }
            3 => {
                if p.order.as_ref().unwrap().f_08 == reload {
                    let ok = intimidate_act(p, w, r, t);
                    intimidate_speech(w, p, human, Some(t), ok);
                    if !ok {
                        let f = order_flags(p.order.as_ref().unwrap());
                        set(p, f | 1);
                    }
                }
                let o = p.order.as_mut().unwrap();
                if o.f_08 < 1 {
                    let f = order_flags(o);
                    set_order_flags(o, with_phase(f, 4) | 1);
                } else {
                    o.f_08 = o.f_08.wrapping_sub(speed);
                }
            }
            _ => set(p, f | 1),
        }
        return;
    }
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pick = pick_tile(w, r, p, INTIMIDATE);
            set_order_pos(p, pick);
            let b = p.body.pos;
            if (pick.x, pick.y, pick.sx, pick.sy) == (b.x, b.y, b.sx, b.sy) {
                set(p, with_phase(f, 3) | 1);
            } else {
                go(p, w, r, pick);
                let f = order_flags(p.order.as_ref().unwrap());
                set(p, with_phase(f, 1));
            }
        }
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            let ok = street_tile_near(w, r, me, pos.x, pos.y) && rivals_ok(w, r.d.map, p, pos.x, pos.y) && !officers_at_order(p, w, r, None);
            if !ok {
                say(w, p, human, Ph::Rand(4, 2));
                let (mx, my) = (p.body.pos.x, p.body.pos.y);
                if let Some((bi, k)) = idx(w, mx, my) {
                    if (1..12).contains(&kind(w, bi, k)) {
                        let fl = flags(w, bi, k);
                        set_flags(w, bi, k, fl | 2);
                    }
                }
                set(p, f & 0x83FF);
            } else if f & 0x100 == 0 {
                super::order_steps::walk_squad_n(p, w, r, 10);
                super::squad_enter::arrival_alarm(p, w, r);
                set(p, with_phase(f, 2));
            } else {
                set(p, f & !0x100);
                super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
            }
        }
        2 => {
            set(p, with_phase(f, 3));
            super::squad_enter::enter(p, w, r);
        }
        3 => {
            let o = p.order.as_mut().unwrap();
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(speed);
                return;
            }
            let pos = order_pos(p);
            if let Some((bi, k)) = idx(w, pos.x, pos.y) {
                if (1..11).contains(&kind(w, bi, k)) {
                    if let Some(c) = controller(w, r.d.map, bi, k) {
                        let ok = intimidate_act(p, w, r, c);
                        intimidate_speech(w, p, human, Some(c), ok);
                    }
                }
            }
            let o = p.order.as_mut().unwrap();
            let f = order_flags(o);
            set_order_flags(o, f & 0x83FF);
            o.f_08 = reload;
        }
        _ => set(p, f | 1),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Fight acts (assault 24 / kill 26): act roll 0x4DFCB0, kill act 0x4E0220, hit effects 0x4DE430
// ---------------------------------------------------------------------------------------------------------------

/// The fighting skill `+0xAD` (skills[1]) of a gangster / lieutenant.
fn fight_skill(d: &ObjData) -> u8 {
    match d {
        ObjData::T1C(t) => t.base.skills[1],
        ObjData::T1F(t) => t.base.base.skills[1],
        ObjData::Hood(h) => h.skills[1],
        _ => 0,
    }
}

/// The squad of 0x4DFCB0 sorted by the random-pivot quicksort (the inline first level + 0x4EAA80, as
/// [`crate::gang_ai_arm::arm_sort`]) with the comparator 0x4E01F0 (`-1` when the node's `+0xAD` is below the
/// pivot's): the strongest first. One game draw for 2 or more hoods, more for each partition.
pub fn assault_sort(hoods: Vec<u8>, rng: &mut crate::rng::GameRng) -> Vec<u8> {
    crate::gang_ai_arm::arm_sort(hoods, rng, &|&pv, &n| (i32::from(n) - i32::from(pv)).signum())
}

/// The squad strength of 0x4DFCB0: `(own << 3` + the three strongest hoods `<< 2 / 1 / 0`) `>> 3`.
pub fn assault_strength(own: u8, sorted: &[u8]) -> i32 {
    let mut total = i32::from(own) << 3;
    for (i, s) in sorted.iter().take(3).enumerate() {
        total += i32::from(*s) << (2 - i);
    }
    total >> 3
}

/// The target's strength in 0x4DFCB0: police / FBI (0x11..0x14) their byte `+0x70 >> 2`, gangsters (0x1C / 0x1D /
/// 0x1F) their `+0xAD`, others 0x10.
pub fn assault_threshold(tclass: u8, f70: u8, skill: u8) -> i32 {
    match tclass {
        0x11..=0x14 => i32::from(f70 >> 2),
        0x1C | 0x1D | 0x1F => i32::from(skill),
        _ => 0x10,
    }
}

/// The byte `+0x70` of a policeman / detective / agent / FBI leader.
fn police_f70(d: &ObjData) -> u8 {
    match d {
        ObjData::T11(t) => t.f_70,
        ObjData::T12(t) => t.base.f_70,
        ObjData::T13(t) => t.f_70,
        ObjData::T14(t) => t.base.f_70,
        _ => 0,
    }
}

/// Assault act roll `Order_assault_act` 0x4DFCB0 (`this` = the gangster, arg = the target): the squad's strength
/// (his `+0xAD` x 8 plus the hoods' sorted by skill with weights 4 / 2 / 1, then / 8) must beat the target's
/// (gangster classes: his `+0xAD`; police 0x11..0x14: `+0x70 >> 2`; others 0x10).
/// Failure: squealing target tip (stub), speech "HuhNoWay1..4" (human). Success on a shopkeeper (class 0x0F) of a building
/// that is free or ours: hostility -32, fear +32, owner = the gang, flag 0x10, known nibble 0; owned by another
/// gang only the mark (flag 4, known 2 for the human gang). Then the shot sound 0x6ABCA0(3) (`tick::sounds`) and the speech "NoPlease1..3".
pub fn assault_act(p: &Person, w: &mut World, r: &mut PeopleRun, target: ObjId) -> bool {
    let me = (p.body.f_84 & 0x1F) as u8;
    let gang = my_gang(w, p);
    let human = is_human(w, gang);
    let own = fight_skill(&w.obj(p.id).data);
    let hoods: Vec<u8> = w.obj(p.id).child_list("hoods").iter().map(|&h| fight_skill(&w.obj(h).data)).collect();
    let sorted = assault_sort(hoods, &mut w.rng);
    let total = assault_strength(own, &sorted);
    let tclass = class_byte(w, target);
    let thr = assault_threshold(tclass, police_f70(&w.obj(target).data), fight_skill(&w.obj(target).data));
    if total <= thr {
        super::crime_commit::tip(p, w, r, target);
        say(w, p, human, Ph::Rand(0x46, 4)); // "HuhNoWay1..4"
        return false;
    }
    let tile = w.obj(target).data.actor().and_then(|a| idx(w, i16::from(a.f_3e), i16::from(a.f_3f)));
    if let Some((bi, k)) = tile.filter(|&(bi, k)| tclass == 0x0F && (1..11).contains(&kind(w, bi, k))) {
        let (_, owner) = links(w, bi, k);
        if owner.is_some() && owner != gang {
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f | 4);
            if human {
                set_known(w, bi, k, me, 2);
            }
        } else {
            change_attitude(w, target, me, -32, 32);
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f | 0x10);
            set_owner(w, bi, k, gang);
            set_known(w, bi, k, me, 0);
        }
    }
    let (x, y) = super::sounds::at(p.body.pos);
    super::sounds::play_kind(w, x, y, super::sounds::KIND_SHOT);
    say(w, p, human, Ph::Rand(0x2D, 3)); // "NoPlease1..3" (in the gangster's voice, as the original)
    true
}

/// Kill act `Order_kill_act` 0x4E0220: the person dies (his slot `+0x30`, [`super::hood_goals::die`]), a witness
/// is looked for (virtual `+0x144` on the target, [`super::crime_commit::slot_144`]) and the kill sound made (0x6ABCA0(6), `tick::sounds`); speech (human)
/// first.
pub fn kill_act(p: &Person, w: &mut World, r: &mut PeopleRun, target: ObjId) -> bool {
    let human = is_human(w, my_gang(w, p));
    say(w, p, human, Ph::Rand(0x2D, 3)); // "NoPlease1..3" at the killer, in his voice
    crate::incidents::wound(w, target, Some(p.id), crate::incidents::Cause::Hit);
    super::hood_goals::die(w, r, target);
    super::crime_commit::slot_144(p, w, r, Some(target));
    let (x, y) = super::sounds::at(p.body.pos);
    super::sounds::play_kind(w, x, y, super::sounds::KIND_KILLED);
    true
}

/// The blocks `(x, y)` that 0x4DE430 visits in loop order (rows outside, columns inside): the square of
/// `radius` blocks round the target's block `(bx, by)`, cut to the `bw` x `bh` blocks of the city.
pub fn hit_blocks(bx: i32, by: i32, radius: i32, bw: i32, bh: i32) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for cy in (by - radius)..=(by + radius) {
        for cx in (bx - radius)..=(bx + radius) {
            if cx >= 0 && cy >= 0 && cx < bw && cy < bh {
                v.push((cx, cy));
            }
        }
    }
    v
}

/// The fear a shopkeeper in range gets (`Actor_change_fear` 0x5A2BB0 takes an `i16`): `amount x 0x30 / 100` when
/// the business is ours, else `amount x 8 / 100`.
pub fn hit_shop_fear(amount: i32, owned: bool) -> i32 {
    let amt = if owned { amount * 0x30 } else { amount << 3 };
    i32::from((amt / 100) as i16)
}

/// Hit effects `Order_hit_effects` 0x4DE430(`amount`, target), disassembly read (run 24 C). `me` = our gang byte
/// (`+0x84 & 0x1F`), `k10 = amount x 10 / 100 + 100`, `k20 = amount x 0x14 / 100 + 100`.
///
/// 1. The target by class (`+0x0A`; no target counts as 0x0F):
///    - 0x0F: fear += `amount x 0x30 / 100` (`Actor_change_fear` 0x5A2BB0, i16).
///    - 0x10: a witness (`+0x64` bit 16) is taken off the crime event holding him (police 0x579470, else FBI
///      0x4F8620; `CrimeEvent_remove_witness` 0x723BB0) and fear += `amount x 32 / 100`; else fear = fear x k10 / 100.
///    - 0x11, 0x12, 0x15, 0x16, 0x18, 0x19, 0x20, 0x21, 0x23: fear = fear x k10 / 100 (`Actor_set_gang_attr2`
///      0x5A42E0, clamped 0..255).
///    - 0x13, 0x14, 0x22: hostility = hostility x k20 / 100 (vt `+0x68`, the low byte).
///    - 0x1A, 0x1B: without a gang (`+0x84 & 0x1F` = 0xF) the fear as above, else the hostility with k10.
///    - 0x1C..0x1F: hostility = hostility x k10 / 100 (vt `+0x68`; the gang boss 0x1E: at least 0x6A).
///    - any other class: nothing more.
/// 2. Who else hears of it (vt `+0x6C` = `Actor_hostility_add` 0x5A2B10 for every class, i16, clamped; mayor =
///    game `+0x2A4`, police = `+0x29C`, FBI = `+0x2A0`, each through its civilian part `+0x48`; the police-force value =
///    the iterator 0x573BA0 ([`crate::police_week::force_people`]), "FBI force" = 0x4F7A80 (leaders `+0xB8` each
///    with his squad `+0x9C`, then the agents `+0xD8`); judges = game list `+0xE4`, attorneys `+0x104`; the
///    amounts are `(amount << n) / 100`):
///    - 0x0F, 0x10, 0x1A..0x1F with a target: for every gang g whose byte `+0x6A + g` of the target's block is set,
///      mayor and police hostility(g) += `amount x 4 / 100`; then the shopkeepers of the businesses (the inner 3 x 3
///      tiles per block, vt `+0x20` kind 1..10, vt `+0xA8` controller of class 0x0F) in the blocks within 2 (order
///      flag bit 2 set) or 5 blocks: fear += `amount x 0x30 / 100` when the business is ours (vt `+0xB0` = our gang
///      `+0x74`), else `amount x 8 / 100`; then 0x5A2AE0: hostility(g) += `amount x 8 / 100` for every g whose byte
///      `+0x6A + g` of **that** block is set.
///    - 0x11 / 0x12: mayor << 3; with a police: police << 4 and the police force << 3.
///    - 0x13 / 0x14: mayor << 3; with an FBI: FBI << 4 and the FBI force << 3.
///    - 0x15: mayor, police, FBI << 4; judges other than the target << 5; attorneys << 4.
///    - 0x16: mayor, police, FBI << 4; judges << 4; attorneys other than the target << 5.
///    - 0x18: mayor << 6, police << 6, FBI << 5; judges and attorneys << 5; the class-0x18 residents (game list
///      `+0x04`) other than the target << 6; every type 0x23 (`+0x44`) and each of its members (`+0x7C`) << 4.
///    - 0x19 / 0x23: every type 0x23 and each of its members, the target excepted, << 6.
///    - 0x20: with a police: police << 6 and its force << 3; with an FBI: FBI << 6 and its force << 3; judges and
///      attorneys << 5.
///    - 0x21: mayor << 6, FBI << 6; the police force << 3 (no police test in the original); judges, attorneys << 4.
///    - 0x22: mayor << 6, FBI << 6; the FBI force << 3; judges, attorneys << 4.
///
/// Our gang byte above 3 changes no attitude (the attitude functions only take gangs 0..3). The block hostility overlay
/// that 0x5A2C50 / 0x5A2B10 refresh on a class-0x0F actor (block `+0x72`) is not kept by the World. The tile loop
/// asks virtual `+0x20` / `+0xA8` / `+0xB0` of every inner tile with no `+0x11C` (part) skip, unlike the collect
/// step 0x4CD730: a linked kind-3 / 9 part forwards `+0xA8` / `+0xB0` to its anchor, so a multi-tile business
/// frightens its shopkeeper once per tile it covers (decompile of 0x4DE430, run 15; the golden
/// `hit_effects_shopkeeper_matches_the_emulator` gives one shopkeeper on all 9 tiles and sees 9 adds per block).
pub fn hit_effects(p: &Person, w: &mut World, r: &mut PeopleRun, amount: i32, target: Option<ObjId>) {
    hit_effects_map(p, w, Some(r.d.map), amount, target);
}

/// `Actor_fear` 0x5A42B0 (`+0x1C + g`, g 0..3).
fn fear_of(w: &World, id: ObjId, g: u8) -> u8 {
    let g = w.gang_slot_index(usize::from(g));
    w.obj(id).data.actor().map_or(0, |a| a.fear[g])
}

/// fear(g) = fear(g) x `k` / 100 (`Actor_set_gang_attr2` 0x5A42E0, clamped to 0..255).
fn scale_fear(w: &mut World, id: ObjId, g: u8, k: i32) {
    if usize::from(g) >= w.gang_bytes() {
        return;
    }
    let v = (i32::from(fear_of(w, id, g)) * k / 100).clamp(0, 255) as u8;
    if let Some(a) = w.obj_mut(id).data.actor_mut() {
        a.fear[usize::from(g)] = v;
    }
}

/// hostility(g) = hostility(g) x `k` / 100 through vt `+0x68` (the low byte; the gang boss at least 0x6A).
fn scale_hostility(w: &mut World, id: ObjId, g: u8, k: i32) {
    let h = i32::from(super::plan_finish::hostility(&w.obj(id).data, g));
    super::plan_finish::set_hostility(&mut w.obj_mut(id).data, g, (h * k / 100) as u8);
}

/// vt `+0x6C` (`Actor_hostility_add` 0x5A2B10) with `(amount << shift) / 100` as an i16.
fn hostility_add(w: &mut World, id: Option<ObjId>, g: u8, amount: i32, shift: u32) {
    if let Some(id) = id {
        super::plan_finish::hostility_add(&mut w.obj_mut(id).data, g, ((amount << shift) / 100) as i16);
    }
}

/// The FBI's people in the order of the iterator 0x4F7A80 / 0x4F7AE0 / 0x4F7B80: every leader of `+0xB8` (type
/// 0x14) followed by his squad `+0x9C`, then the agent pool `+0xD8` (type 0x13).
fn fbi_people(w: &World) -> Vec<ObjId> {
    let Some(f) = w.lists.t22 else { return Vec::new() };
    let mut out = Vec::new();
    for &l in w.obj(f).child_list("type14") {
        out.push(l);
        out.extend(w.obj(l).child_list("members").iter().copied());
    }
    out.extend(w.obj(f).child_list("type13").iter().copied());
    out
}

/// [`hit_effects`] for callers without a [`PeopleRun`] (e.g. the plan walk 0x4D7AD0 / 0x4D79E0 in
/// [`super::plan_finish`]); nothing is a stub any more.
pub fn hit_effects_stubs(p: &Person, w: &mut World, _stubs: &mut super::people::Stubs, amount: i32, target: Option<ObjId>) {
    hit_effects_map(p, w, None, amount, target);
}

/// [`hit_effects`] with the tick's map when there is one (the area part asks a kind-6 / 7 / 8 tile's anchor for
/// its controller; without a map the place map is built when such a tile is met, [`super::tile_virtuals::LazyAnchors`]).
fn hit_effects_map(p: &Person, w: &mut World, map: Option<&crate::map::Map>, amount: i32, target: Option<ObjId>) {
    let me = (p.body.f_84 & 0x1F) as u8;
    let gang = my_gang(w, p);
    let tclass = target.map_or(0x0F, |t| class_byte(w, t));
    let k10 = amount * 10 / 100 + 100;
    let k20 = amount * 0x14 / 100 + 100;
    // the first switch: the target itself
    match (tclass, target) {
        (0x0F, None) => {}
        (0x0F, Some(t)) => change_attitude(w, t, me, 0, amount * 0x30 / 100),
        (0x10, Some(t)) => {
            if super::order_chain::flags64(w, t) & super::order_chain::WITNESS != 0 {
                if let Some(e) = super::order_chain::witness_event(w, t) {
                    super::order_chain::remove_witness(w, e, t);
                }
                let n = w.gang_bytes();
                if let Some(a) = w.obj_mut(t).data.actor_mut() {
                    add_byte(&mut a.fear, me, i32::from(((amount << 5) / 100) as i16), n);
                }
            } else {
                scale_fear(w, t, me, k10);
            }
        }
        (0x11 | 0x12 | 0x15 | 0x16 | 0x18 | 0x19 | 0x20 | 0x21 | 0x23, Some(t)) => scale_fear(w, t, me, k10),
        (0x13 | 0x14 | 0x22, Some(t)) => scale_hostility(w, t, me, k20),
        (0x1A | 0x1B, Some(t)) => {
            if w.obj(t).data.hood_base().is_some_and(|h| h.flags & 0x1F == 0xF) {
                scale_fear(w, t, me, k10);
            } else {
                scale_hostility(w, t, me, k10);
            }
        }
        (0x1C..=0x1F, Some(t)) => scale_hostility(w, t, me, k10),
        _ => return,
    }
    let (mayor, police, fbi) = (w.lists.t20, w.lists.t21, w.lists.t22);
    let judges = w.lists.t15.clone();
    let attorneys = w.lists.t16.clone();
    // the second switch: who else hears of it
    match tclass {
        0x0F | 0x10 | 0x1A..=0x1F => {
            if let Some(t) = target {
                hit_area(p, w, &mut super::tile_virtuals::LazyAnchors::new(map), me, gang, amount, t);
            }
        }
        0x11 | 0x12 => {
            hostility_add(w, mayor, me, amount, 3);
            if police.is_some() {
                hostility_add(w, police, me, amount, 4);
                for o in crate::police_week::force_people(w) {
                    hostility_add(w, Some(o), me, amount, 3);
                }
            }
        }
        0x13 | 0x14 => {
            hostility_add(w, mayor, me, amount, 3);
            if fbi.is_some() {
                hostility_add(w, fbi, me, amount, 4);
                for o in fbi_people(w) {
                    hostility_add(w, Some(o), me, amount, 3);
                }
            }
        }
        0x15 | 0x16 => {
            for o in [mayor, police, fbi] {
                hostility_add(w, o, me, amount, 4);
            }
            for (list, own) in [(&judges, 0x15), (&attorneys, 0x16)] {
                for &o in list {
                    // the target's own list: everyone but him << 5; the other list << 4
                    if tclass == own && Some(o) == target {
                        continue;
                    }
                    hostility_add(w, Some(o), me, amount, if tclass == own { 5 } else { 4 });
                }
            }
        }
        0x18 => {
            hostility_add(w, mayor, me, amount, 6);
            hostility_add(w, police, me, amount, 6);
            hostility_add(w, fbi, me, amount, 5);
            for &o in judges.iter().chain(&attorneys) {
                hostility_add(w, Some(o), me, amount, 5);
            }
            for o in w.lists.residents.clone() {
                if class_byte(w, o) == 0x18 && Some(o) != target {
                    hostility_add(w, Some(o), me, amount, 6);
                }
            }
            for l in w.lists.t23.clone() {
                hostility_add(w, Some(l), me, amount, 4);
                for o in w.obj(l).child_list("members").to_vec() {
                    hostility_add(w, Some(o), me, amount, 4);
                }
            }
        }
        0x19 | 0x23 => {
            for l in w.lists.t23.clone() {
                if Some(l) != target {
                    hostility_add(w, Some(l), me, amount, 6);
                }
                for o in w.obj(l).child_list("members").to_vec() {
                    if Some(o) != target {
                        hostility_add(w, Some(o), me, amount, 6);
                    }
                }
            }
        }
        0x20 => {
            if police.is_some() {
                hostility_add(w, police, me, amount, 6);
                for o in crate::police_week::force_people(w) {
                    hostility_add(w, Some(o), me, amount, 3);
                }
            }
            if fbi.is_some() {
                hostility_add(w, fbi, me, amount, 6);
                for o in fbi_people(w) {
                    hostility_add(w, Some(o), me, amount, 3);
                }
            }
            for &o in judges.iter().chain(&attorneys) {
                hostility_add(w, Some(o), me, amount, 5);
            }
        }
        0x21 | 0x22 => {
            hostility_add(w, mayor, me, amount, 6);
            hostility_add(w, fbi, me, amount, 6);
            let force = if tclass == 0x21 { crate::police_week::force_people(w) } else { fbi_people(w) };
            for o in force {
                hostility_add(w, Some(o), me, amount, 3);
            }
            for &o in judges.iter().chain(&attorneys) {
                hostility_add(w, Some(o), me, amount, 4);
            }
        }
        _ => {}
    }
}

/// The area part of 0x4DE430 for targets of class 0x0F, 0x10, 0x1A..0x1F (see [`hit_effects`] step 2).
fn hit_area(p: &Person, w: &mut World, anchors: &mut super::tile_virtuals::LazyAnchors, me: u8, gang: Option<ObjId>, amount: i32, t: ObjId) {
    let Some(e) = w.obj(t).data.entity() else { return };
    let (bx, by) = (i32::from(e.pos.x / 5), i32::from(e.pos.y / 5));
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let gangs_of = |w: &World, bi: usize| w.game.city.blocks[bi].v_6a;
    let here = gangs_of(w, (by * bw + bx) as usize);
    for g in 0..w.gang_bytes() as u8 {
        if here[usize::from(g)] != 0 {
            hostility_add(w, w.lists.t20, g, amount, 2);
            hostility_add(w, w.lists.t21, g, amount, 2);
        }
    }
    let rad = if p.order.as_ref().is_some_and(|o| order_flags(o) & 4 == 0) { 5 } else { 2 };
    for (cx, cy) in hit_blocks(bx, by, rad, bw, bh) {
        let bi = (cy * bw + cx) as usize;
        // the inner 3 x 3 tiles (the block's tile pointers from +0x18 = slot 6, as in the collect step)
        for row in 1..4usize {
            for col in 1..4usize {
                let k = row * 5 + col;
                if !(1..11).contains(&kind(w, bi, k)) {
                    continue;
                }
                // virtual +0xA8 (0x4DE87B; a kind-6 / 7 / 8 part asks its anchor) and +0xB0 (the tile's own owner)
                let c = anchors.controller(w, (cx * 5) as i16 + (k % 5) as i16, (cy * 5) as i16 + (k / 5) as i16);
                let (_, owner) = links(w, bi, k);
                let Some(c) = c.filter(|&c| class_byte(w, c) == 0x0F) else { continue };
                change_attitude(w, c, me, 0, hit_shop_fear(amount, owner.is_some() && owner == gang));
                // 0x5A2AE0(block +0x6A, amount x 8 / 100): hostility of every gang marked in that block
                let gs = gangs_of(w, bi);
                for g in 0..4u8 {
                    if gs[usize::from(g)] != 0 {
                        hostility_add(w, Some(c), g, amount, 3);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod pick_tile_tests {
    use super::{grid_bounds, ring_pick};
    use crate::plans::gbit;
    use formats::save::objects::BitGrid;

    /// Run 82 r: the rings with the grid's bounds find what the full rings find (every tile tested in ring order),
    /// for block and tile grids, starts inside and outside the city, and grids with few, many or no bits.
    #[test]
    fn bounds_find_what_the_full_rings_find() {
        let mut rng = crate::rng::GameRng::new(0x5EED);
        for case in 0..400 {
            let blocks = case % 2 == 0;
            let (mw, mh) = (40 + (case % 3) * 20, 30 + (case % 5) * 10);
            let (gw, gh) = if blocks { (mw / 5, mh / 5) } else { (mw, mh) };
            let mut g = BitGrid { w: gw as u32, h: gh as u32, data: vec![0u8; ((gw * gh + 7) / 8) as usize].into() };
            let bits = rng.below(6);
            for _ in 0..bits {
                let (x, y) = (rng.below(gw), rng.below(gh));
                crate::plans::gset(&mut g, x, y);
            }
            let start = ((rng.below(mw + 20) - 10) as i16, (rng.below(mh + 20) - 10) as i16);
            let pass = rng.below(4) as i16;
            let cell = |v: i16| if blocks { i32::from(v / 5) } else { i32::from(v) };
            // the test: the grid bit (first, as `tile_test`), then a pattern that fails some tiles of a set bit
            let mut calls_full = Vec::new();
            let full = ring_pick(start, (mw, mh), None, |x, y| {
                let ok = gbit(&g, cell(x), cell(y));
                if ok {
                    calls_full.push((x, y));
                }
                ok && (x + y).rem_euclid(4) >= pass
            });
            let mut calls_fast = Vec::new();
            let fast = ring_pick(start, (mw, mh), grid_bounds(&g).map(|b| (b, blocks)), |x, y| {
                let ok = gbit(&g, cell(x), cell(y));
                if ok {
                    calls_fast.push((x, y));
                }
                ok && (x + y).rem_euclid(4) >= pass
            });
            let fast = if grid_bounds(&g).is_none() { None } else { fast };
            assert_eq!(full, fast, "case {case}");
            // the tiles of a set bit are tested in the same order (their tests may have side effects)
            assert_eq!(calls_full, calls_fast, "case {case}");
        }
    }

    #[test]
    fn grid_bounds_of_set_bits() {
        let mut g = BitGrid { w: 10, h: 7, data: vec![0u8; 9].into() };
        assert_eq!(grid_bounds(&g), None);
        crate::plans::gset(&mut g, 3, 5);
        crate::plans::gset(&mut g, 8, 1);
        assert_eq!(grid_bounds(&g), Some(((3, 1), (8, 5))));
    }
}

/// The Game Rule "No squealer tips" (`GTIP`, `crime_commit::no_tips`) on a real scenario: a refused protection
/// demand, a failed bribe and the lawyer's refused bribe of a squealer make no tip with the rule on and the same tip
/// as before with it off; the refusal mark and the unconditional crime record stay. Skipped without the install.
#[cfg(test)]
mod no_tips_tests {
    use super::*;
    use crate::tick::{crime_commit, people, TickState};

    fn scene() -> Option<World> {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped the no-tips test without the installed scenario");
            return None;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").ok()?).ok()?;
        Some(World::from_save(save, formats::tables::Tables::load(&dir).ok()?))
    }

    fn with_run<T>(w: &mut World, f: impl FnOnce(&mut World, &mut PeopleRun) -> T) -> T {
        let mut st = TickState::new(w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut st;
        let d = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        f(w, &mut r)
    }

    /// The first lieutenant, his gang index, and the police object.
    fn lieutenant(w: &World) -> (ObjId, u8, ObjId) {
        let lt = ObjId(w.objects.iter().position(|o| matches!(o.data, ObjData::T1F(_))).unwrap() as u32);
        let g = w.obj(lt).data.hood_base().map(|h| (h.flags & 0x1F) as u8).unwrap();
        (lt, g, w.lists.t21.unwrap())
    }

    /// `id` squeals on gang g (stored attitude 255) and hates it (hostility 255, fear 0).
    fn make_squealer(w: &mut World, id: ObjId, g: u8) {
        let a = w.obj_mut(id).data.actor_mut().unwrap();
        a.attitude[usize::from(g)] = 255;
        a.hostility[usize::from(g)] = 255;
        a.fear[usize::from(g)] = 0;
    }

    /// The police events, the report's tip pairs, and the squealer mark of `target`.
    fn seen(w: &World, police: ObjId, target: ObjId, g: u8) -> (usize, usize, bool) {
        (w.obj(police).child_list("events").len(), w.game.report.pairs.len(), crate::gang_bits::tipped(w, target, usize::from(g)))
    }

    /// A free shop (kind 3 / 9, controlled and owned by no gang) with a shopkeeper (class 0x0F) in charge.
    fn free_shop(w: &World, map: &crate::map::Map) -> Option<(i16, i16, usize, usize, ObjId)> {
        let bw = w.game.city.blocks_w as usize;
        for bi in 0..w.game.city.blocks.len() {
            for k in 0..25 {
                if !matches!(kind(w, bi, k), 3 | 9) || w.game.city.blocks[bi].tiles[k].a != -1 {
                    continue;
                }
                let (Some(ctrl), None) = links(w, bi, k) else { continue };
                if class_byte(w, ctrl) != 0x0F || w.obj(ctrl).data.actor().is_none_or(|a| a.bits_24b != 0) {
                    continue;
                }
                if (0..4).any(|g| controlled_by(w, map, bi, k, g) || owned_by(w, bi, k, g)) {
                    continue;
                }
                let (x, y) = (((bi % bw) * 5 + k % 5) as i16, ((bi / bw) * 5 + k / 5) as i16);
                if idx(w, x, y) == Some((bi, k)) {
                    return Some((x, y, bi, k, ctrl));
                }
            }
        }
        None
    }

    #[test]
    fn go6_keeps_the_door_draw_even_when_neither_mode_can_collect() {
        let Some(w) = scene() else { return };
        let dir = formats::test_game_dir().unwrap();
        let loc = formats::locations::parse_locations(&dir.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        let doors = loc.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect();
        let mut w = w.with_assets(crate::world::GameAssets { doors, ..Default::default() });
        let gang = Some(w.gangs[0].boss);
        with_run(&mut w, |w, r| {
            let (x, y, bi, k, _) = free_shop(w, r.d.map).unwrap();
            // Give the same shop synthetic ownership and vacancy states.
            for (owned, empty, skip, eligible) in [
                (false, true, false, false),
                (false, true, true, false),
                (true, true, false, true),
                (true, true, true, false),
                (true, false, true, true),
            ] {
                set_owner(w, bi, k, if owned { gang } else { None });
                let (TileBody::Kind3 { building, .. } | TileBody::Kind9 { building, .. }) =
                    &mut w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
                building.bits_28 = (building.bits_28 & !0x10) | if empty { 0x10 } else { 0 };
                building.bits_38_b = 0x40;
                let mut after_door = w.rng;
                after_door.next();
                assert_eq!(collection_target(w, r, gang, x, y, skip), eligible);
                assert_eq!(w.rng.seed, after_door.seed, "owned={owned}, empty={empty}, GO6={skip}");
            }
        });
    }

    #[test]
    fn go6_empty_shop_is_not_charged_or_marked_even_in_a_visited_block() {
        let Some(base) = scene() else { return };
        let (lt, g, _) = lieutenant(&base);
        let map = crate::map::Map::from_world(&base);
        let (_, _, bi, k, keeper) = free_shop(&base, &map).unwrap();
        // Empty with no cash, empty with cash, and a non-trading shop without the empty bit.
        for (empty, cash, skip, expected) in [
            (true, 0, false, (8, 0, 10)),
            (true, 0, true, (0, 0, 0)),
            (true, 25, false, (1, 15, 0)),
            (true, 25, true, (0, 25, 0)),
            (false, 25, true, (1, 15, 0)),
        ] {
            let mut w = base.clone();
            let gang = w.gangs[usize::from(g)].boss;
            crate::patrol::officer::set_link(&mut w, lt, "+0x74", Some(gang));
            set_owner(&mut w, bi, k, Some(gang));
            let a = w.obj_mut(keeper).data.actor_mut().unwrap();
            a.hostility[usize::from(g)] = 0;
            a.fear[usize::from(g)] = 0;
            let (TileBody::Kind3 { building, k3 } | TileBody::Kind9 { building, k3, .. }) =
                &mut w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
            building.bits_28 = (building.bits_28 & !0x10) | if empty { 0x10 } else { 0 };
            building.bits_38_b = 0x40;
            k3.v_48 = cash;
            k3.w_4e = 10;
            k3.w_54 = 0;
            with_run(&mut w, |w, r| {
                let mut p = r.load(w, lt).unwrap();
                let mut order = people::new_order(r.next_order_id);
                order.f_10 = COLLECT;
                set_order_flags(&mut order, 2); // no rival veto in this comparison
                p.order = Some(order);
                collect_block(&mut p, w, r, bi, false, skip);
            });
            let (TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. }) =
                &w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
            assert_eq!((flags(&w, bi, k) & 9, k3.v_48, k3.w_54), expected, "empty={empty}, cash={cash}, skip={skip}");
        }
    }

    #[test]
    fn a_refused_protection_demand_makes_no_tip_but_keeps_the_refusal() {
        let Some(base) = scene() else { return };
        let (lt, g, police) = lieutenant(&base);
        let map = crate::map::Map::from_world(&base);
        let (x, y, bi, k, ctrl) = free_shop(&base, &map).expect("a free shop in the scenario");
        let before = seen(&base, police, ctrl, g);
        assert!(!before.2);
        for no_tips in [false, true] {
            let mut w = base.clone();
            w.city_rules.no_tips = no_tips;
            make_squealer(&mut w, ctrl, g);
            let ok = with_run(&mut w, |w, r| {
                let mut p = r.load(w, lt).unwrap();
                let mut o = people::new_order(r.next_order_id);
                o.f_10 = EXTORT;
                p.order = Some(o);
                extort_act(&p, w, r, x, y)
            });
            assert!(!ok, "the squealer refuses");
            // the refusal itself is recorded either way (flag bit 2: the clipboard's refused list)
            assert_ne!(flags(&w, bi, k) & 4, 0);
            let after = seen(&w, police, ctrl, g);
            if no_tips {
                assert_eq!(after, before, "no event, no report entry, no mark");
            } else {
                assert_eq!(after, (before.0 + 1, before.1 + 1, true), "the tip of 0x4DD9C0");
            }
        }
    }

    fn with_extort_order(w: &mut World, lt: ObjId, who: u8, x: i16, y: i16, f: impl FnOnce(&mut Person, &mut World, &mut PeopleRun)) {
        let boss = w.gangs[usize::from(who)].boss;
        crate::patrol::officer::set_link(w, lt, "+0x74", Some(boss));
        let hood = super::super::people::hood_base_mut(&mut w.obj_mut(lt).data).unwrap();
        hood.flags = hood.flags & !0x1F | u32::from(who);
        with_run(w, |w, r| {
            let mut p = r.load(w, lt).unwrap();
            let mut o = people::new_order(r.next_order_id);
            o.f_10 = EXTORT;
            set_order_flags(&mut o, 0x20);
            o.grid_28 = crate::plans::galloc(w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
            gset(&mut o.grid_28, i32::from(x), i32::from(y));
            p.order = Some(o);
            f(&mut p, w, r);
        });
    }

    /// The blocked approach at 0x4D0B10 sets the same flag as a refused demand without ever asking the keeper.
    #[test]
    fn gu55_two_blocked_visits_to_an_explored_shop_do_not_prove_refusal() {
        use crate::building_window::{protection_trouble, view, Trouble};
        let Some(mut w) = scene() else { return };
        let (lt, g, _) = lieutenant(&w);
        let (x, y, bi, k, keeper) = free_shop(&w, &crate::map::Map::from_world(&w)).unwrap();
        w.values.g_505 = g;
        w.obj_mut(lt).data.actor_mut().unwrap().bits_24b = 0;
        w.obj_mut(keeper).data.actor_mut().unwrap().bits_24.0.resize(13, 0);
        let b = bld_mut(&mut w, bi, k).unwrap();
        b.bits_28 = 0;
        b.bits_40_hi = 0;
        set_gang_bit(&mut w, bi, k, g, lt, crate::incidents::DiscoveryMethod::Explore);
        for week in 1..=2 {
            let b = bld_mut(&mut w, bi, k).unwrap();
            b.bits_38_b &= !7;
            b.bits_38_a = 1; // busy, so the squad cannot enter
            with_extort_order(&mut w, lt, g, x, y, |p, w, r| {
                set_order_pos(p, Pos { x, y, sx: 0, sy: 0 });
                set_order_flags(p.order.as_mut().unwrap(), with_phase(0x20, 1));
                step(p, w, r, EXTORT);
                assert_ne!(flags(w, bi, k) & 4, 0);
                assert_eq!(known(w, bi, k, g), week - 1, "no demand was made");
                bld_mut(w, bi, k).unwrap().bits_38_a = 0;
                super::super::order_report::gangster_report_orders(w, r.stubs, p);
            });
            assert_eq!(known(&w, bi, k, g), week, "each report adds a mark");
            let v = view(&mut w, x, y, usize::from(g)).unwrap();
            assert_eq!(protection_trouble(&w, &v, usize::from(g)), Some(Trouble::NotPaying), "week {week}");
        }
    }

    /// GU55 on the real demand (0x4DD9C0), extort report (0x4D1000) and owner change (0x526570). A change of owner
    /// forgets our visit and leaves our mark, and a rival's report writes the shopkeeper's flag we share with him.
    #[test]
    fn gu55_owner_changes_and_rival_reports_leave_the_reason_open() {
        use crate::building_window::{protection_trouble, view, Trouble};
        use crate::tile_controller::set_owner;
        let Some(mut base) = scene() else { return };
        let (lt, g, _) = lieutenant(&base);
        let map = crate::map::Map::from_world(&base);
        let (x, y, bi, k, keeper) = free_shop(&base, &map).expect("a free shop in the scenario");
        let rival = (0..4).find(|&i| i != g).unwrap();
        let (us, them) = (base.gangs[usize::from(g)].boss, base.gangs[usize::from(rival)].boss);
        base.values.g_505 = g;
        // A scenario file has retired lieutenants and no paying bit; a game in progress has both people and bit.
        base.obj_mut(lt).data.actor_mut().unwrap().bits_24b = 0;
        base.obj_mut(keeper).data.actor_mut().unwrap().bits_24.0.resize(13, 0);
        for who in [g, rival] {
            make_squealer(&mut base, keeper, who);
        }
        bld_mut(&mut base, bi, k).unwrap().bits_28 = 0;
        bld_mut(&mut base, bi, k).unwrap().bits_40_hi = 0;
        let ask = |w: &mut World, who: u8| with_extort_order(w, lt, who, x, y, |p, w, r| {
            set_gang_bit(w, bi, k, who, lt, crate::incidents::DiscoveryMethod::Approach { order: Some(EXTORT) });
            assert!(!extort_act(p, w, r, x, y), "he refuses");
        });
        let report = |w: &mut World, who: u8| with_extort_order(w, lt, who, x, y, |p, w, r| {
            super::super::order_report::gangster_report_orders(w, r.stubs, p);
        });
        let explore = |w: &mut World| set_gang_bit(w, bi, k, g, lt, crate::incidents::DiscoveryMethod::Explore);
        let next_week = |w: &mut World| {
            let f = flags(w, bi, k);
            set_flags(w, bi, k, f & !7);
        };
        let note = |w: &World| {
            let mut w = w.clone();
            let v = view(&mut w, x, y, usize::from(g)).unwrap();
            protection_trouble(&w, &v, usize::from(g))
        };
        assert_eq!(note(&base), None);

        let mut missed = base.clone();
        report(&mut missed, g);
        assert_eq!(note(&missed), Some(Trouble::NotAsked));

        let mut refused = base.clone();
        ask(&mut refused, g);
        report(&mut refused, g);
        assert_eq!(known(&refused, bi, k, g), 2);
        assert_eq!(note(&refused), Some(Trouble::NotPaying), "same record as two blocked visits");

        // Refused, then a rival who never got here reports that nobody turned him down.
        let mut w = refused.clone();
        next_week(&mut w);
        report(&mut w, rival);
        assert_eq!(note(&w), Some(Trouble::NotPaying), "a rival's report");
        // He takes the shop. Our visit is forgotten and the mark stays.
        set_owner(&mut w, bi, k, Some(them));
        assert!(known(&w, bi, k, g) != 0 && bld(&w, bi, k).unwrap().bits_28 & 1 << g == 0);
        assert_eq!(note(&w), Some(Trouble::NotPaying), "a rival owns it");
        // His gang ends, with and without a successor in its slot.
        let mut gone = w.clone();
        crate::succession::gang_end(&mut gone, them, Some(usize::from(rival)));
        assert!(links(&gone, bi, k).1.is_none(), "free again");
        let mut dead_slot = gone.clone();
        dead_slot.game.city.g_20c[usize::from(rival)] = 0;
        assert_eq!(note(&dead_slot), Some(Trouble::NotPaying), "the owner is gone");
        gone.obj_mut(them).data.actor_mut().unwrap().bits_24b = 3;
        assert_eq!(note(&gone), Some(Trouble::NotPaying), "the owner was replaced");

        // We missed the shop twice and only explored it. The refusal was the rival's.
        let mut w = missed.clone();
        report(&mut w, g);
        explore(&mut w);
        ask(&mut w, rival);
        report(&mut w, rival);
        assert!(known(&w, bi, k, g) >= 2);
        assert_eq!(note(&w), Some(Trouble::NotPaying), "a rival's refusal");

        // Missed once, then refused, and the crew died before it could report.
        let mut w = missed.clone();
        ask(&mut w, g);
        next_week(&mut w);
        assert_eq!(note(&w), Some(Trouble::NotPaying), "a lost report");

        // Once the shop is ours the mark starts again.
        let mut w = refused.clone();
        set_owner(&mut w, bi, k, Some(us));
        assert_eq!(note(&w), None);
    }

    /// 0x4DD9C0 with 0x61FBE0: a shop run by a rival boss is run by his gang (0x4DDFC0: only the flag), also when he is
    /// no longer the boss of any gang: `+0x84` keeps his number. The clipboard's refusal mark is for free shopkeepers.
    /// Found in a recorded campaign (week 37, two shops of a boss whose gang was gone).
    #[test]
    fn a_shop_run_by_a_former_boss_still_belongs_to_his_gang() {
        let Some(base) = scene() else { return };
        let (lt, g, _) = lieutenant(&base);
        let map = crate::map::Map::from_world(&base);
        let (x, y, bi, k, keeper) = free_shop(&base, &map).expect("a free shop in the scenario");
        let rival = (0..4).find(|&i| i != g).unwrap();
        let boss = base.gangs[usize::from(rival)].boss;
        for (who, former, mark) in [(keeper, false, 1), (boss, false, 0), (boss, true, 0)] {
            let mut w = base.clone();
            // the marks are the player's: his gang, and the lieutenant (a candidate in the scenario) in it
            w.values.g_505 = g;
            let mine = w.gangs[usize::from(g)].boss;
            crate::patrol::officer::set_link(&mut w, lt, "+0x74", Some(mine));
            make_squealer(&mut w, who, g);
            w.tile_links.find_mut(bi, k).unwrap().f_2c = Ref::To(who);
            if former {
                w.gangs[usize::from(rival)].boss = w.gangs[usize::from(g)].boss;
            }
            assert_eq!(controlled_by(&w, &map, bi, k, rival), who == boss);
            let ok = with_run(&mut w, |w, r| {
                let mut p = r.load(w, lt).unwrap();
                let mut o = people::new_order(r.next_order_id);
                o.f_10 = EXTORT;
                p.order = Some(o);
                extort_act(&p, w, r, x, y)
            });
            assert!(!ok);
            assert_ne!(flags(&w, bi, k) & 4, 0);
            assert_eq!(known(&w, bi, k, g), mark, "former boss: {former}");
        }
    }

    #[test]
    fn a_failed_bribe_makes_no_tip_and_pays_nothing() {
        let Some(base) = scene() else { return };
        let (lt, g, police) = lieutenant(&base);
        let map = crate::map::Map::from_world(&base);
        let (.., ctrl) = free_shop(&base, &map).expect("a free shop in the scenario");
        let before = seen(&base, police, ctrl, g);
        let cash = |w: &World| w.gangs.iter().map(|s| match &w.obj(s.boss).data { ObjData::Gang(d) => d.cash, _ => 0 }).collect::<Vec<_>>();
        for no_tips in [false, true] {
            let mut w = base.clone();
            w.city_rules.no_tips = no_tips;
            make_squealer(&mut w, ctrl, g);
            let paid = with_run(&mut w, |w, r| {
                let mut p = r.load(w, lt).unwrap();
                let mut o = people::new_order(r.next_order_id);
                o.f_10 = 17;
                o.f_20.0 = 1000;
                p.order = Some(o);
                bribe_act(&p, w, r, ctrl)
            });
            assert!(!paid, "the bribe fails");
            assert_eq!(cash(&w), cash(&base));
            let after = seen(&w, police, ctrl, g);
            assert_eq!(after, if no_tips { before } else { (before.0 + 1, before.1 + 1, true) });
            // the lawyer's refused bribe (0x75F940, `tip_simple`) follows the same rule
            let mut w2 = base.clone();
            w2.city_rules.no_tips = no_tips;
            make_squealer(&mut w2, ctrl, g);
            let e = with_run(&mut w2, |w, r| {
                let p = r.load(w, lt).unwrap();
                crime_commit::tip_simple(&p, w, r, ctrl)
            });
            assert_eq!(e.is_none(), no_tips);
            assert_eq!(seen(&w2, police, ctrl, g), if no_tips { before } else { (before.0 + 1, before.1 + 1, true) });
        }
    }

    /// The unconditional crime record (slot `+0x144`, as the assault and kill steps call it) is still made with the
    /// rule on; only the attitude-triggered tip is skipped.
    #[test]
    fn the_unconditional_crime_record_stays() {
        let Some(mut w) = scene() else { return };
        let (lt, g, police) = lieutenant(&w);
        let map = crate::map::Map::from_world(&w);
        let (.., ctrl) = free_shop(&w, &map).expect("a free shop in the scenario");
        w.city_rules.no_tips = true;
        make_squealer(&mut w, ctrl, g);
        let before = seen(&w, police, ctrl, g);
        let (tip, record) = with_run(&mut w, |w, r| {
            let mut p = r.load(w, lt).unwrap();
            let mut o = people::new_order(r.next_order_id);
            o.f_10 = 24;
            p.order = Some(o);
            (crime_commit::tip(&p, w, r, ctrl), crime_commit::slot_144(&p, w, r, Some(ctrl)))
        });
        assert!(tip.is_none());
        assert!(record.is_some(), "the crime itself is still reported");
        let after = seen(&w, police, ctrl, g);
        assert_eq!(after, (before.0 + 1, before.1, false), "one event, no tip pair, no mark");
    }
}
