// SPDX-License-Identifier: GPL-3.0-or-later
//! Selling a gang's property (`Gang_sell_property` 0x6D8E60) and the building virtual `+0xE8` it uses (the sale:
//! 0x527890 for kinds 1 / 2 / 6 / 7 / 8 / 10, 0x626FA0 for kinds 3 / 5 / 9), the earning value of a legal business
//! (0x627DE0), the people cleanup of a building tile (0x61FD20) and the look re-roll 0x726670.
//! docs/systems/econ3.md.
//!
//! `Gang_sell_property(gang, tile)`: nothing unless `Tile_controlled_by_gang(g)` (virtual `+0x58` 0x61FBE0: tile kind
//! 1..10, controller type 0x1C..0x1F with `+0x84 & 0x1F == g`); then by kind (virtual `+0x20`):
//! - 1: the controller is the gang object itself,
//! - 2, 3, 9, 6, 7: the controller is a 0x1C whose gang `+0x74` is the seller,
//! - 4, 5, 8, 10: no sale;
//!
//! cash `+0x514` and other income `+0x4F8` += virtual `+0xE8`; kind 2 / 3 / 9 / 6 / 7 also leave the gang's tile list
//! `+0x1FC` / (`+0x1DC` and `+0x21C`) / `+0x23C` / `+0x25C`. The weekly tile updates call it for flag 0x200 (the
//! player's "sell" order): `Tile_week_generic` 0x527640 only with a 0x1C controller (seller = its `+0x74`), the hood /
//! gang branches of 0x6272B0 / 0x52D330 / 0x55F270 with any controller (seller = the gang controller itself, else
//! `+0x74`).

use crate::business_week as bw;
use crate::net_worth::{kind6_value, kind7_value, land_price, legal_value, LegalValueIn};
use crate::new_business::LookTables;
use crate::rng::GameRng;
use crate::world::{GameList, ObjData, ObjId, World};
use formats::save::city::{TileBase, TileBody};

/// What a sale did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sale {
    /// Virtual `+0x58` false or the controller does not match: nothing (returns 0).
    NotSold,
    /// Sold for this amount (credited to cash and other income).
    Sold(i32),
}

fn link(w: &World, bi: usize, k: usize) -> (Option<ObjId>, Option<ObjId>) {
    w.tile_links
        .iter()
        .find(|t| t.block as usize == bi && usize::from(t.tile) == k)
        .map_or((None, None), |t| (t.f_2c.obj(), t.f_30.obj()))
}

fn type_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

/// `+0x84 & 0x1F` of a person of types 0x1C..0x1F (the gang slot of a hood / gang).
fn slot_84(w: &World, id: ObjId) -> u8 {
    match &w.obj(id).data {
        ObjData::Gang(g) => (g.base.flags & 0x1F) as u8,
        d => d.hood_base().map_or(0xFF, |h| (h.flags & 0x1F) as u8),
    }
}

/// The tile whose `+0x58` / `+0x60` answer for tile (bi, k): a linked part of a kind-3/9 building (`a != -1`,
/// class 0x6B7540, vtable 0x781260) forwards both (`TileLinked_controlled_by_gang` 0x6B7AB0,
/// `TileLinked_owned_by_gang` 0x6B7AD0) to its anchor `+0x6C`, the tile at in-block offset (`a`, `b`) of the
/// same block (`building_attack::part_anchor`, set by `Block_read` 0x54EE90; run 34 AC: not through the part's own
/// position bytes).
pub fn virtual_tile(w: &World, bi: usize, k: usize) -> (usize, usize) {
    let t = &w.game.city.blocks[bi].tiles[k];
    if (t.kind == 3 || t.kind == 9) && t.a != -1 {
        crate::tick::building_attack::part_anchor(w, bi, k).unwrap_or((bi, k))
    } else {
        (bi, k)
    }
}

/// `Tile_controlled_by_gang` 0x61FBE0 (virtual `+0x58`; a linked part asks its anchor, [`virtual_tile`]).
pub fn controlled_by_gang(w: &World, bi: usize, k: usize, g: u8) -> bool {
    let (bi, k) = virtual_tile(w, bi, k);
    let kind = w.game.city.blocks[bi].tiles[k].base.b_7;
    if !(1..=10).contains(&kind) {
        return false;
    }
    let (c, _) = link(w, bi, k);
    c.is_some_and(|c| (0x1C..=0x1F).contains(&type_of(w, c)) && slot_84(w, c) == g)
}

/// Block land value `+0x68` of the block of tile (bi, k).
fn land(w: &World, bi: usize) -> u8 {
    w.game.city.blocks[bi].b_68
}

/// 0x527530: the land price of the tile's block (Empty Land Cost row `land >> 4`, column 0, × 6 / 5).
fn tile_land_price(w: &World, bi: usize) -> i32 {
    let l = land(w, bi);
    land_price(w.game.economy.empty_land_cost.get(usize::from(l >> 4)).and_then(|r| r.first()).copied().unwrap_or(0))
}

/// Virtual `+0xE8` of kinds 1 / 2 / 6 / 7 / 8 / 10 (0x527890): the controller is dropped (`+0xAC(0)`, which closes the
/// building: bit 4 of `+0x28`), then the value `+0xE0(0xF)`: 0x527530 (kinds 1 / 8 / 10, kind 2 0x6ED570), 0x52C8D0
/// (kind 6), 0x55EBF0 (kind 7).
fn sell_generic(w: &mut World, bi: usize, k: usize) -> i32 {
    crate::tile_controller::set_controller(w, bi, k, None);
    let t = &w.game.city.blocks[bi].tiles[k];
    let closed = match &t.body {
        TileBody::Kind6 { building, .. } | TileBody::Kind7 { building, .. } => building.bits_28 & 0x10 != 0,
        _ => false,
    };
    match t.kind {
        6 => kind6_value(land(w, bi), closed),
        7 => kind7_value(land(w, bi), closed),
        _ => tile_land_price(w, bi),
    }
}

/// `LegalBusiness_earning_value` 0x627DE0 of a kind-3 / 5 / 9 tile with its current controller, including its side
/// effect `+0x56 = old +0x5C - old +0x5E` (as `net_worth::legal_tile_value`, without the × 6 / 5 of 0x626CA0).
pub fn earning_value(w: &mut World, bi: usize, k: usize) -> i32 {
    let (c, o) = link(w, bi, k);
    let ci = crate::week::ctrl_info(w, c.map_or(crate::world::Ref::Null, crate::world::Ref::To));
    let lp = tile_land_price(w, bi);
    let t = &w.game.city.blocks[bi].tiles[k];
    let (building, k3) = match &t.body {
        TileBody::Kind3 { building, k3 } | TileBody::Kind5 { building, k3, .. } | TileBody::Kind9 { building, k3, .. } => (building, k3),
        _ => return 0,
    };
    let e = &w.game.economy;
    let Some(r) = e.businesses.get(usize::from(k3.b_44)) else { return 0 };
    let state = building.bits_38_a & 7;
    let l = ((u32::from(r.lv_min) + u32::from(r.lv_max)) >> 1) as u8;
    let cell = |t: &[Vec<i16>], col: u8| t.get(usize::from(l >> 4)).and_then(|row| row.get(usize::from(col))).copied().unwrap_or(0);
    let div = r.i_58[3] as i32;
    // The original divides by zero here when the record's NP is 0: not reachable in play. The only such record is 150
    // = `group_first[2]`, the kind-1 lot record (`plan_overlay::type_index`), and kind-3 / 5 / 9 tiles carry types of
    // groups 0 / 1 (< 150; no such tile has 150 in the shipped saves, run 49 d probe). Taken as income 0.
    let income = if div == 0 {
        0
    } else {
        let li = bw::LegalIncomeIn {
            land_income: cell(&e.income_groups, r.profit_group),
            size: k3.b_4c,
            mult: r.i_58[0] as i32,
            div,
            add: r.b_3c[8],
            econ_pct: e.e_6c,
            stock68: k3.w_64[2],
            stock66: k3.w_64[1],
        };
        let active = bw::income_active(state, building.bits_38_b, ci.ctrl);
        bw::legal_income(active, true, ci.ctrl, &li).income
    };
    let share = crate::week::share(r, ci.share_index, w.gang_bytes());
    let costs = bw::legal_costs(ci.ctrl, o.is_some(), cell(&e.running_costs, r.b_3c[9]), r.b_3c[6], state, share, &e.market_share);
    let li = LegalValueIn { profit_56: k3.w_56 as i16, income, costs, business: k3.b_44, size: r.b_3c[4], land_price: lp };
    let v = legal_value(&li);
    let new_56 = k3.w_58[2].wrapping_sub(k3.w_58[3]);
    if let TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
        k3.w_56 = new_56;
    }
    v
}

/// Virtual `+0xE8` of kinds 3 / 5 / 9 (0x626FA0): a new independent owner (an Actor, `operator new(0x54)` +
/// `Actor_ctor` + virtual `+0xC`) is appended to game list `+0x27C` and becomes the controller (`+0xAC`), then the
/// earning value 0x627DE0. The Actor's init (virtual `+0xC` = `Actor_init` 0x5A2CD0, 18 draws) is
/// [`crate::new_business::actor_init`] with the data files, its fields stored as `building_construct`'s new owners
/// (`+0x44`, attitudes, face, id, sex / kind and body bits `+0x24` / `+0x28`: the body bits were missing before run
/// 50 d2); the rest of the record is a copy of the first Actor of list `+0x27C` placed on the tile. Without the data
/// files (tests): that copy with a new id and no draws.
fn sell_legal(w: &mut World, bi: usize, k: usize) -> i32 {
    let (x, y) = {
        let b = &w.game.city.blocks[bi].tiles[k].base;
        (b.b_4, b.b_5)
    };
    let template = w.lists.actors.iter().find_map(|&a| match &w.obj(a).data {
        ObjData::Actor(a) => Some(a.clone()),
        _ => None,
    });
    // With the data files: `Actor_init` 0x5A2CD0 (18 draws: look, face, attitudes, id from game `+0x16F4`) as the
    // other new owners (`building_construct::charity`); emulator run22e: 18 draws per sale.
    let init = match (w.person_kit(), w.assets.clone()) {
        (Some(mut kit), Some(assets)) => {
            let in_area: [bool; 4] = std::array::from_fn(|g| crate::person::Territory::in_area(&kit.territory, g, -1, -1));
            let views = assets.views();
            let bodies = views.bodies();
            let o = crate::new_business::actor_init(&kit.owner, &mut kit.names, &bodies, in_area, &mut kit.next_id, &mut w.rng);
            w.store_person_kit(&kit);
            Some(o)
        }
        _ => None,
    };
    let owner = template.map(|mut a| {
        // 0x626FA0 constructs a fresh actor (0x5A1580): nothing of the template's state is inherited.
        crate::new_business::construct_actor(&mut a);
        a.base.pos.x = x as i16;
        a.base.pos.y = y as i16;
        a.f_3e = crate::map_size::coord(x);
        a.f_3f = crate::map_size::coord(y);
        match &init {
            Some(o) => {
                a.tick_counter = o.b44;
                a.hostility = crate::gang_slots::GangBytes::from_le_bytes(o.hostility);
                a.fear = crate::gang_slots::GangBytes::from_le_bytes(o.fear);
                a.attitude = crate::gang_slots::GangBytes::from_le_bytes(o.attitude);
                a.face = o.face.0;
                a.face_part = o.face.1;
                a.game_id = o.id as u32;
                crate::new_business::store_actor_bits(&mut a.bits_24.0, w.layout, o.body, o.flags);
            }
            None => a.game_id = w.new_game_id(),
        }
        let id = w.add_object(crate::world::Class::Actor, ObjData::Actor(a), None);
        w.list_add_unique(GameList::Actors, id);
        id
    });
    crate::tile_controller::set_controller(w, bi, k, owner);
    earning_value(w, bi, k)
}

/// `Gang_sell_property` 0x6D8E60 (`this` = the selling gang object `gang`, tile (bi, k)).
pub fn gang_sell_property(w: &mut World, gang: ObjId, bi: usize, k: usize) -> Sale {
    let me = crate::tile_controller::list_pos(w, bi, k);
    sell_at(w, gang, bi, k, me)
}

/// `Gang_sell_property` 0x6D8E60 on a linked kind-3 / 9 part (`part_bi`, `part_k`) whose anchor is (`bi`, `k`): the part
/// forwards vt `+0x58` (0x6B7AB0), `+0x20`, `+0xA8` and `+0xE8` (0x6B7B90) to its anchor `+0x6C`, so the check, the
/// kind, the controller and the sale are the anchor's; the inlined `+0x1DC` / `+0x21C` removals compare the entries
/// with the part's own pointer, which the lists do not hold (they hold anchors), so the anchor stays listed (run 49 d2,
/// decompile 0x6D8E60).
pub fn gang_sell_property_part(w: &mut World, gang: ObjId, bi: usize, k: usize, part_bi: usize, part_k: usize) -> Sale {
    let me = crate::tile_controller::list_pos(w, part_bi, part_k);
    sell_at(w, gang, bi, k, me)
}

fn sell_at(w: &mut World, gang: ObjId, bi: usize, k: usize, me: [u16; 2]) -> Sale {
    let ObjData::Gang(gd) = &w.obj(gang).data else { return Sale::NotSold };
    let g = gd.gang_index;
    if !controlled_by_gang(w, bi, k, g) {
        return Sale::NotSold;
    }
    let (c, _) = link(w, bi, k);
    let Some(c) = c else { return Sale::NotSold };
    let kind = w.game.city.blocks[bi].tiles[k].base.b_7;
    let hood_of_seller = type_of(w, c) == 0x1C && w.obj(c).link("+0x74").and_then(|r| r.obj()) == Some(gang);
    let v = match kind {
        1 if c == gang => sell_generic(w, bi, k),
        2 | 6 | 7 if hood_of_seller => sell_generic(w, bi, k),
        3 | 9 if hood_of_seller => sell_legal(w, bi, k),
        _ => return Sale::NotSold,
    };
    if let ObjData::Gang(gd) = &mut w.obj_mut(gang).data {
        gd.cash = (gd.cash as i32).wrapping_add(v) as u32;
        gd.other_income = (gd.other_income as i32).wrapping_add(v) as u32;
    }
    // The tile leaves the gang's lists (0x6E7DC0 / 0x52DD10 / 0x55FAC0 and the inlined +0x1DC / +0x21C removals).
    if let Some(gi) = w.gangs.iter().position(|s| s.boss == gang) {
        // the lists hold tiles (map positions here, crate::tile_controller::list_pos), not their bytes
        let t = &mut w.gangs[gi].tiles;
        let lists: Vec<&mut Vec<[u16; 2]>> = match kind {
            2 => vec![&mut t.tiles_1fc],
            3 | 9 => vec![&mut t.tiles_1dc, &mut t.tiles_21c],
            6 => vec![&mut t.tiles_23c],
            7 => vec![&mut t.tiles_25c],
            _ => vec![],
        };
        for l in lists {
            if let Some(i) = l.iter().position(|p| *p == me) {
                l.remove(i);
            }
        }
    }
    Sale::Sold(v)
}

/// What `City_property_flags_week` 0x6654C0 did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlagsWeek {
    /// Anchors whose flag word was updated.
    pub anchors: u32,
    /// Flag-0x200 anchors sold / not sold by `Gang_sell_property`, and the money credited.
    pub sold: u32,
    pub not_sold: u32,
    pub income: i64,
    /// Flag-0x200 anchors without a controller (or a hood without a gang): the original dereferences NULL there
    /// (vt `+0xA8` = 0, `mov cl,[eax+0xa]` at 0x66561D; a NULL gang: `this + 0xF8` in 0x6D8E60), an original crash
    /// counted here and taken as no sale (docs/BUGS.md GW11; no switch: the port cannot crash). Reachable only when the controller is lost between the player's "sell"
    /// (building window kind 0x27: flags | 0x240, own buildings) and the week end: the week end sells here first
    /// (step 13; the tile weeks, which also sell, follow it) and `World_cleanup_week` 0x663A00 clears it after
    /// them (mask 0xFFFF01C0), so a sold tile does not come back here (no save of 549 has flag 0x200; run 50 d3).
    pub null_controller: u32,
}

/// `City_property_flags_week` 0x6654C0 (`Week_end` step 13): for every map position (y outer, x inner) that is its own
/// anchor (`Tile_anchor` 0x5C4610, [`crate::building_remove::is_anchor`]) with kind 1..10 (kind 3: anchors only,
/// vt `+0x11C` = 0): flag word 0x40 = NOT 0x100 (no 0x400 change); then, with flag 0x200 (for sale),
/// `Gang_sell_property(seller, tile)` with seller = the controller (vt `+0xA8`) when it is a gang object (0x1E), else
/// the controller's `+0x74` (disassembly 0x665613..0x66562B). The flag stays set.
pub fn property_flags_week(w: &mut World) -> FlagsWeek {
    let mut out = FlagsWeek::default();
    let map = w.place_map_shared();
    let (bw, bh) = (w.game.city.blocks_w as i16 * 5, w.game.city.blocks_h as i16 * 5);
    for y in 0..bh {
        for x in 0..bw {
            let Some((bi, k)) = crate::building_window::tile_index(w, x, y) else { continue };
            if !(1..=10).contains(&w.game.city.blocks[bi].tiles[k].kind) || !crate::building_remove::is_anchor(w, &map, bi, k) {
                continue;
            }
            let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) else { continue };
            let (f, sale) = crate::city_week::property_flags_week(b.bits_38_b);
            b.bits_38_b = f;
            out.anchors += 1;
            if !sale {
                continue;
            }
            let (c, _) = link(w, bi, k);
            let seller = c.and_then(|c| if type_of(w, c) == 0x1E { Some(c) } else { w.obj(c).link("+0x74").and_then(|r| r.obj()) });
            let Some(seller) = seller else {
                out.null_controller += 1;
                continue;
            };
            match gang_sell_property(w, seller, bi, k) {
                Sale::Sold(v) => {
                    out.sold += 1;
                    out.income += i64::from(v);
                }
                Sale::NotSold => out.not_sold += 1,
            }
        }
    }
    out
}

fn building_mut(b: &mut TileBody) -> Option<&mut formats::save::city::Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

/// What the people cleanup did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cleanup {
    /// Bodies taken off the tile's body list (slot `+0x3C`).
    pub bodies: u32,
    /// Entities taken off the tile's entity list.
    pub removed: u32,
}

/// The verdict of 0x61FD20 on one entity of the tile's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupRule {
    Keep,
    /// Off the tile.
    Remove,
    /// Appended to game list `+0x24` (unique), then off the tile.
    Append,
}

/// 0x61FD20's test for one entity: type `+0x0A`, word `+0x0C`, position `+4` / `+6`, the tile's (x, y) (bytes `+4` /
/// `+5`), and for types 0x0C..0x0E whether the object is in game list `+0x24` (or unknown).
fn cleanup_vehicle_is_retired_or_unknown(live: Option<ObjId>, objects: &[ObjId]) -> bool {
    live.is_none_or(|id| objects.contains(&id))
}

pub fn cleanup_rule(
    t: u8,
    word_c: u16,
    px: i16,
    py: i16,
    x: u16,
    y: u16,
    listed: bool,
) -> CleanupRule {
    if (t < 4 && word_c == 0x1F) || t == 7 {
        CleanupRule::Append
    } else if ((i32::from(px) != i32::from(x) || i32::from(py) != i32::from(y)) && px != -1)
        || t >= 0x10
    {
        CleanupRule::Remove
    } else if (0x0C..=0x0E).contains(&t) && listed {
        CleanupRule::Remove
    } else {
        CleanupRule::Keep
    }
}

/// Whether the tile cleanup takes a vehicle out of the world (vtable `+8`) and not only off its tile: its id is
/// unknown and it stands on this tile. Membership of game list `+0x24` does not matter.
fn cleanup_leaves_world(vehicle: bool, unknown: bool, on_tile: bool) -> bool {
    vehicle && unknown && on_tile
}

/// [`cleanup_rule`] on a tile's subs: the ones it does not keep are removed (rubble piles, type < 4 with word
/// `+0x0C` 0x1F, first among them). Returns which of the old entries stayed.
fn cleanup_subs(subs: &mut Vec<formats::save::city::TileSub>, x: u16, y: u16) -> Vec<bool> {
    let keep: Vec<bool> = subs
        .iter()
        .map(|s| cleanup_rule(s.kind, s.w_c, s.pos.a as i16, s.pos.b as i16, x, y, false) == CleanupRule::Keep)
        .collect();
    let mut flags = keep.iter();
    subs.retain(|_| *flags.next().unwrap_or(&true));
    keep
}

/// The people cleanup 0x61FD20 of a building tile at map (x, y) (weekly, from 0x527640 and the hood / gang branches of
/// 0x6272B0 / 0x52D330 / 0x55F270):
/// 1. slot `+0x3C` (0x61F290): the body list `+0x24` is emptied into game list `+0x24`,
/// 2. every entity of the list `+0x20` (head first; after a removal the walk restarts at the head, which removes the
///    same entities as one pass) leaves the tile (slot `+0x34`) when
///    - its type `+0x0A` < 4 and its word `+0x0C` == 0x1F, or its type is 7 (these are first appended to game list
///      `+0x24`, `List_append_unique`),
///    - its position `+4` / `+6` is not the tile's and `+4` != -1, or its type is >= 0x10 (every person),
///    - its type is 0x0C..0x0E (trucks, cars) and it is in game list `+0x24` (an object whose id `+0x80` is unknown is
///      destroyed by the original, virtual `+8`; removed objects are never on a list here).
///
/// Nothing puts them back: an entity taken off stays unlisted until its position is set again (`Entity_set_pos`,
/// [`World::place_on_map`]) or it changes tile ([`World::unlist_until_moved`]; run 30 C, emulator tile lists after
/// `Block_tiles_week` 0x557A40, `tests/run30_tile_lists.rs`).
///
/// The lists walked are the tile's own (by its map position, [`people_cleanup_tile`]); the position compared is the
/// tile's bytes `+4` / `+5`. The two differ only after a GX5 build (docs/BUGS.md): the inner tiles of a big building
/// then all have the same bytes, so the people on all but one of them leave their tiles.
pub fn people_cleanup(w: &mut World, x: u16, y: u16) -> Cleanup {
    people_cleanup_at(w, (x as i16, y as i16), x, y)
}

/// [`people_cleanup`] of save tile (bi, k): its lists (map position of the block slot) against its bytes.
pub fn people_cleanup_tile(w: &mut World, bi: usize, k: usize) -> Cleanup {
    let b = &w.game.city.blocks[bi].tiles[k].base;
    let (x, y) = (b.b_4, b.b_5);
    let at = crate::tick::building_attack::map_pos(w, bi, k);
    people_cleanup_at(w, at, x, y)
}

fn people_cleanup_at(w: &mut World, at: (i16, i16), x: u16, y: u16) -> Cleanup {
    let mut out = Cleanup::default();
    for id in w.tile_people.take_bodies(at.0, at.1) {
        // 0x61F290 (decompiled as the tail 0x61F2B4): pops the head through `+0x14`, and a body whose type `+0xA` is
        // not 0x1E is appended to game list `+0x24` unless listed (tail `+0x28`; run 50 d2).
        if type_of(w, id) != 0x1E {
            w.list_add_unique(GameList::Objects, id);
        }
        out.bodies += 1;
    }
    // the tile's street furniture is on the same list (the port keeps it as the saved `subs`)
    if let Some((bi, k)) = crate::tick::building_attack::save_tile(w, at.0, at.1) {
        let base = &mut w.game.city.blocks[bi].tiles[k].base;
        let keep = cleanup_subs(&mut base.subs, x, y);
        let gone = keep.iter().filter(|&&k| !k).count() as u32;
        if gone > 0 {
            base.sub_count = base.subs.len() as u32;
            w.tile_people.retain_subs(at.0, at.1, &keep);
            out.removed += gone;
        }
    }
    let ids = w.tile_people.at(at.0, at.1).to_vec();
    for id in ids {
        let Some(e) = w.obj(id).data.entity() else { continue };
        let (t, c, px, py) = (e.kind, e.f_0c, e.pos.x, e.pos.y);
        let vehicle = (0x0C..=0x0E).contains(&t);
        let game_id = w.obj(id).game_id;
        let live = vehicle
            .then(|| game_id.and_then(|gid| w.lookup_live(gid)))
            .flatten();
        let retired_or_unknown =
            vehicle && cleanup_vehicle_is_retired_or_unknown(live, &w.lists.objects);
        let r = cleanup_rule(t, c, px, py, x, y, retired_or_unknown);
        if r == CleanupRule::Append {
            w.list_add_unique(GameList::Objects, id);
        }
        if r != CleanupRule::Keep {
            // A promoted detective may still be listed at his spawn point. Removing that entry
            // cuts the shared link on his current tile, including the furniture behind him.
            if w.tile_people.drop_stale_entry(id, at) {
                w.apply_sub_cuts();
                out.removed += 1;
                continue;
            }
            let position_matches = px == x as i16 && py == y as i16 || px == -1;
            if cleanup_leaves_world(vehicle, live.is_none(), position_matches && !w.is_removed(id)) {
                // 0x61FD20 on an unknown +0x80 id: the passenger list +0x28 is freed, then the vehicle's vtable +8
                // releases its slots / stop and appends it to game list +0x24 (unique); merely unlinking the tile
                // entity leaves a stale 0x80. The id search does not look at vehicles in +0x24, so a car an arrest
                // moved there while it stood on the map is unknown too.
                w.obj_mut(id).links.retain(|l| l.field != "+0x28");
                w.unlink_from_map(id);
                w.vehicle_leaves.push(id);
                w.list_add_unique(GameList::Objects, id);
            } else {
                w.unlist_until_moved(id);
            }
            out.removed += 1;
        }
    }
    // run 68 h: the bird followers on this list (entities of their own in the original, `TilePeople::bird_entries`)
    // by the same rule; one taken off is listed again at its next tile change (0x624CE0) or placing (0x624550)
    let birds: Vec<(ObjId, u8)> = w.tile_people.birds_at(at);
    for (id, k) in birds {
        let ObjData::Junction(j) = &w.obj(id).data else { continue };
        let Some(e) = crate::tick::run::birds::markers(j).get(k as usize).map(|m| &m.base) else { continue };
        if cleanup_rule(e.kind, e.f_0c, e.pos.x, e.pos.y, x, y, false) != CleanupRule::Keep {
            w.tile_people.bird_leave(id, k);
            out.removed += 1;
        }
    }
    out
}

/// 0x726670(look, 3): the look of a kind-8 tile is re-rolled (called from 0x6FD880 with the tile's state; any other
/// state only clears `+0x12`). Count `n` and record `+0x0C` stay; colours `+0x0E` / `+0x10` drawn as in
/// `Look_generate`; piece 0 = the record's ground piece; for 3 <= n <= 5 one sequence of the record gives the middle
/// pieces 1..n-2 (offsets 2 i) and the top piece n-1 (offset 2 n - 2). Game RNG 0x712500.
pub fn look_reroll(base: &mut TileBase, state: u8, t: &LookTables, rng: &mut GameRng) {
    base.path_12 = 0;
    if state != 3 {
        return;
    }
    let n = base.path_words.len();
    base.path_e = t.colours0[1 + rng.below(t.colours0.len() as i32 - 1) as usize];
    base.path_10 = t.colours1[1 + rng.below(t.colours1.len() as i32 - 1) as usize];
    let Some(rec) = t.records.get(usize::from(base.path_c)) else { return };
    base.path_words.resize(n.max(1), 0);
    base.path_bytes.resize(n.max(1), 0);
    base.path_words[0] = rec.base;
    base.path_bytes[0] = 0;
    if (3..6).contains(&n) {
        let s = &t.sequences[usize::from(rec.seqs[rng.below(rec.seqs.len() as i32) as usize])];
        for i in 1..=n - 2 {
            base.path_words[i] = s.mid[rng.below(s.mid.len() as i32) as usize];
            base.path_bytes[i] = (2 * i) as u8;
        }
        base.path_words[n - 1] = s.top[rng.below(s.top.len() as i32) as usize];
        base.path_bytes[n - 1] = (2 * n - 2) as u8;
    }
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;

    /// The weekly cleanup takes the rubble piles (look 0x1F) off a tile and keeps its other street furniture.
    #[test]
    fn tile_cleanup_removes_rubble_subs_only() {
        let sub = |w_c: u16| formats::save::city::TileSub {
            b_e: 0,
            b_10: 0,
            b_f: 0,
            w_c,
            b_11: 0,
            kind: 3,
            pos: formats::save::report::Rec6 { a: 7, b: 9, c: 0, d: 0 },
        };
        let mut subs = vec![sub(0x1F), sub(0x1A), sub(0x1F)];
        assert_eq!(cleanup_subs(&mut subs, 7, 9), vec![false, true, false]);
        assert_eq!(subs, vec![sub(0x1A)]);
    }

    /// An unknown vehicle on the tile leaves the world; a known one, or one standing elsewhere, does not.
    #[test]
    fn tile_cleanup_takes_unknown_vehicles_out_of_the_world() {
        assert!(cleanup_leaves_world(true, true, true));
        assert!(!cleanup_leaves_world(true, false, true));
        assert!(!cleanup_leaves_world(true, true, false));
        assert!(!cleanup_leaves_world(false, true, true));
    }

    #[test]
    fn vehicle_tile_cleanup_distinguishes_live_retired_and_unknown_ids() {
        let active = ObjId(4);
        let retired = ObjId(9);
        assert!(!cleanup_vehicle_is_retired_or_unknown(Some(active), &[]));
        assert!(cleanup_vehicle_is_retired_or_unknown(
            Some(retired),
            &[retired]
        ));
        assert!(cleanup_vehicle_is_retired_or_unknown(None, &[]));
        assert_eq!(
            cleanup_rule(0x0c, 0, 84, 83, 84, 83, true),
            CleanupRule::Remove
        );
    }

}

#[cfg(test)]
mod owner_message_tests {
    use super::*;

    /// Fabricated message state on a copied world's actor and legal-tile scaffolding.
    #[test]
    #[ignore = "requires an install and a copied save selected through WF_SAVEDIR and WF_SAVE"]
    fn sold_business_owner_has_no_inherited_pending_message() {
        use formats::GameDir;
        let game = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let file = std::path::PathBuf::from(std::env::var_os("WF_SAVEDIR").expect("WF_SAVEDIR")).join(std::env::var_os("WF_SAVE").expect("WF_SAVE"));
        let tables = formats::tables::Tables::load(&game).expect("tables");
        let save = formats::save::parse(&std::fs::read(file).unwrap()).expect("save");
        let mut w = World::from_save(save, tables).after_game_load();
        let proto = w.lists.actors[0];
        w.obj_mut(proto).data.actor_mut().unwrap().f_4c = 0x55;
        // byte 8: the template has tipped the police about gang 1
        w.obj_mut(proto).data.actor_mut().unwrap().bits_24.0[8] = 2;
        let (bi, k) = w.game.city.blocks.iter().enumerate().find_map(|(bi, b)| {
            b.tiles.iter().position(|t| matches!(&t.body, formats::save::city::TileBody::Kind3 { .. } | formats::save::city::TileBody::Kind9 { .. })).map(|k| (bi, k))
        }).expect("legal tile scaffold");
        let before = w.lists.actors.len();
        sell_legal(&mut w, bi, k);
        assert_eq!(w.lists.actors.len(), before + 1);
        let new = *w.lists.actors.last().unwrap();
        assert_eq!(w.obj(new).data.actor().unwrap().f_4c, 0, "a new actor has no pending message");
        assert_eq!(w.obj(new).data.actor().unwrap().bits_24.0[8], 0, "a new actor has tipped nobody");
        assert_eq!(w.obj(proto).data.actor().unwrap().f_4c, 0x55, "the template's message is unchanged");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::new_business::{LookRecord, LookSequence};

    /// A bombed building's rubble piles on a street tile are gone after the tile's weekly cleanup (a loaded city
    /// is the fabricated world: its street tile gets two piles by `Tile_add_rubble`'s own entry). Skipped without
    /// the install.
    #[test]
    fn weekly_cleanup_removes_rubble_subs() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let mut w = World::from_save(save, tables.clone());
            let hit = (0..w.game.city.blocks.len()).find_map(|bi| {
                (0..25).find(|&k| w.game.city.blocks[bi].tiles[k].kind == 0).map(|k| (bi, k))
            });
            let Some((bi, k)) = hit else { continue };
            let (x, y) = (w.game.city.blocks[bi].tiles[k].base.b_4, w.game.city.blocks[bi].tiles[k].base.b_5);
            let other = formats::save::city::TileSub {
                b_e: 0,
                b_10: 0,
                b_f: 0,
                w_c: 0x1E,
                b_11: 0,
                kind: 3,
                pos: formats::save::report::Rec6 { a: x, b: y, c: 0, d: 0 },
            };
            let pile = formats::save::city::TileSub { w_c: 0x1F, ..other };
            let base = &mut w.game.city.blocks[bi].tiles[k].base;
            base.subs = vec![pile, other, pile];
            base.sub_count = 3;
            people_cleanup_tile(&mut w, bi, k);
            let base = &w.game.city.blocks[bi].tiles[k].base;
            assert_eq!((base.subs.len(), base.sub_count), (1, 1));
            assert_eq!(base.subs[0].w_c, 0x1E);
            return;
        }
    }

    /// Golden values: the original `Look_reroll` 0x726670 run in the emulator (EmuTrace, `tools/reroll_cases.py`) on
    /// the fabricated tables of `new_business::tests::golden_look` behind a fake game object; the look starts with
    /// zero pieces / offsets and `+0x12` = 5.
    #[test]
    fn golden_look_reroll() {
        let rec = |seqs: &[u8], base: u16| LookRecord { seqs: seqs.to_vec(), base };
        let seq = |mid: &[u16], extra: &[u16], top: &[u16]| LookSequence { mid: mid.to_vec(), extra: extra.to_vec(), top: top.to_vec() };
        let recs = [rec(&[0, 1], 100), rec(&[1], 101), rec(&[], 102), rec(&[2, 0, 1], 103), rec(&[2], 104), rec(&[1, 2], 105)];
        let seqs = [
            seq(&[200, 201, 202], &[], &[210, 211]),
            seq(&[300, 301], &[320, 321, 322], &[310]),
            seq(&[400], &[420], &[410, 411, 412, 413]),
        ];
        let t = LookTables {
            category_start: &[],
            records: &recs,
            sequences: &seqs,
            colours0: &[0, 11, 12, 13, 14],
            colours1: &[0, 21, 22, 23],
        };
        // (state, n, record, seed) -> (pieces, offsets, +0x0E, +0x10, seed after)
        type Case = (u8, usize, u16, u32, &'static [u16], &'static [u8], u16, u16, i32);
        let cases: [Case; 10] = [
            (3, 1, 0, 12345, &[100], &[0], 11, 21, 1_255_958_651),
            (3, 2, 1, 999, &[101, 0], &[0, 0], 11, 22, 1_981_909_401),
            (3, 3, 3, 4242, &[103, 301, 310], &[0, 2, 4], 14, 22, 1_179_646_433),
            (3, 4, 5, 777, &[105, 400, 400, 412], &[0, 2, 4, 6], 14, 22, -1_135_447_553),
            (3, 5, 4, 31337, &[104, 400, 400, 400, 412], &[0, 2, 4, 6, 8], 11, 23, 1_682_617_254),
            (3, 6, 3, 2024, &[103, 0, 0, 0, 0, 0], &[0, 0, 0, 0, 0, 0], 11, 21, 297_670_050),
            (3, 3, 0, 5, &[100, 301, 310], &[0, 2, 4], 13, 22, 1_812_736_952),
            (3, 5, 3, 1, &[103, 201, 202, 201, 210], &[0, 2, 4, 6, 8], 12, 23, 752_224_798),
            (2, 4, 3, 99, &[0, 0, 0, 0], &[0, 0, 0, 0], 0x7777, 0x8888, 99),
            (0, 3, 1, 7, &[0, 0, 0], &[0, 0, 0], 0x7777, 0x8888, 7),
        ];
        for (state, n, r, seed, pieces, offsets, c0, c1, after) in cases {
            let mut b = TileBase {
                b_7: 8,
                b_4: 0,
                b_5: 0,
                b_6: 0,
                sub_count: 0,
                subs: Vec::new(),
                b_8: 0,
                path_words: vec![0; n],
                path_bytes: vec![0; n],
                path_c: r,
                path_e: 0x7777,
                path_10: 0x8888,
                path_12: 5,
            };
            let mut rng = GameRng::new(seed);
            look_reroll(&mut b, state, &t, &mut rng);
            let got = (b.path_words.as_slice(), b.path_bytes.as_slice(), b.path_e, b.path_10, b.path_12, rng.seed as i32);
            assert_eq!(got, (pieces, offsets, c0, c1, 0, after), "state {state} n {n} record {r} seed {seed}");
        }
    }
}
