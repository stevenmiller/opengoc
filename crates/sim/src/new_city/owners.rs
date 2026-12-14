// SPDX-License-Identifier: GPL-3.0-or-later
//! Step 3 of "a World from the new city" (re/notes/run14_newcity2_handover.md): the tile links and the owners.
//!
//! The save keeps one link record (`+0x2C` controller, `+0x30` owner gang) per building tile (tile classes derived
//! from 0x523FD0: every tile body other than street / plain), walked block by block in pointer-slot order
//! (`k = 5 (s % 5) + s / 5`), as `refs::map` reads it. [`links`] makes those records with no references.
//!
//! [`place_owners`] puts the generator's owners on them: every owner the new city made (`Business_setup` 0x6268D0,
//! `House_setup` 0x58E9A0, `TileKind7_setup` 0x55E8B0(0), ...: a new Actor 0x5A1580 (type 0x0F, 0x54 bytes) +
//! `Actor_init` 0x5A2CD0, appended unique to game `+0x27C`, made the tile's controller `+0x2C`) is an Actor object in
//! `lists.actors` and the `f_2c` of its tile's link. The tiles are [`super::hq::controllers`] (seed 1: 1605 kind-3
//! anchors, 487 houses, 9 kind-7, emulator map after 0x53B0A0); the HQ buildings' controller is the lieutenant
//! (type 0x1C, plan step 4/5), so they are passed in `exclude` and left without controller here.
//!
//! Checked (run 49 E) against the emulator's new-city end dumps:
//! - the Actor field values ([`OwnerInit::init`], from the build's `Actor_init` replay) and the creation order
//!   (object order, game list `+0x27C` order, ids): list O of the 12 `run34_newcity` goldens (position, sprite,
//!   facing, id, hostility / fear / attitude, face, `+0x44`, body, sex / group) is equal;
//! - the 0x5A1580 ctor defaults: every other saved field (`+0x0A` = 0x0F, `+0x11`, `+0x4C`, `+0x24` bits 15-31,
//!   `+0x28` bits 5-31, home `+0x3E/+0x3F` = the position) equals the raw bytes of all owners of nc33c s2 / opp2
//!   (`run33_newcity::actor_bits_against_emulator_objects`; there all are 0 but the home).

use crate::new_business::ActorInit;
use crate::world::{Class, GameList, ObjData, ObjId, Ref, TileLink, World};
use formats::save::city::TileBody;
use formats::save::objects::person::Actor;

/// True for the tiles that have a link record in the save (see the module documentation).
pub fn is_building_tile(b: &TileBody) -> bool {
    !matches!(b, TileBody::Kind0 { .. } | TileBody::Kind0B { .. } | TileBody::Plain)
}

/// One empty link record per building tile of `w.game.city`, in the save's order.
pub fn links(w: &World) -> Vec<TileLink> {
    let mut out = Vec::new();
    for (bi, b) in w.game.city.blocks.iter().enumerate() {
        for s in 0..25 {
            let k = 5 * (s % 5) + s / 5;
            if b.tiles.get(k).is_some_and(|t| is_building_tile(&t.body)) {
                out.push(TileLink { block: bi as u32, tile: k as u8, f_2c: Ref::Null, f_30: Ref::Null });
            }
        }
    }
    out
}

/// An owner to create: its tile and (when known) the `Actor_init` values.
#[derive(Clone, Debug, Default)]
pub struct OwnerInit {
    pub pos: (i32, i32),
    pub init: Option<ActorInit>,
    /// Run 34 B: an owner whose building a later `Block_set_type` deleted (the house of a railway block 0x27 that
    /// an avenue 0x22 turns into the crossing 0x29): it stays in list `+0x27C` at (0, 0) and controls no tile
    /// (EmuNewCity8 seed 2, four such owners).
    pub orphan: bool,
}

/// A fresh type-0x0F Actor from a template Actor (the template's other fields are the ctor's: see the module
/// documentation).
pub fn blank_actor(proto: &Actor) -> Actor {
    let mut a = proto.clone();
    a.base.f_0e = 0;
    a.base.f_10 = 0;
    a.base.f_0f = 0;
    a.base.f_11 = 0;
    a.base.kind = 0x0F;
    a.tick_counter = 0;
    a.hostility = crate::gang_slots::GangBytes::from_u32(0);
    a.fear = crate::gang_slots::GangBytes::from_u32(0);
    a.attitude = crate::gang_slots::GangBytes::from_u32(0);
    a.face = 0;
    a.face_part = 0;
    a.game_id = 0;
    a.f_4c = 0;
    a.bits_24b = 0;
    a.bits_24.0.iter_mut().for_each(|b| *b = 0);
    a
}

/// Sets the tile links of `w` ([`links`]) and creates one owner Actor per entry of `owners` (in that order, ids from
/// `*next_id` when `init` is `None`), linked as its tile's controller. Returns the new objects (`None`: the tile has
/// no link record, nothing created).
pub fn place_owners(w: &mut World, proto: &Actor, owners: &[OwnerInit], next_id: &mut i32) -> Vec<Option<ObjId>> {
    place_owners_with(w, proto, owners, &mut |_| {
        let id = *next_id;
        *next_id += 1;
        id
    })
}

/// The Actor of one owner: the `Actor_init` record of its creation in `Economy_new` (or `game_id` only) in a fresh
/// `blank_actor` at `pos`, as the game's `Business_setup` / `House_setup` / ... leaves it.
fn owner_actor(w: &World, proto: &Actor, init: Option<&ActorInit>, game_id: i32, pos: (i32, i32)) -> Actor {
    let (sex_i, group_i) = crate::new_game::sex_group_index(w.layout);
    let mut a = blank_actor(proto);
    a.base.pos.x = pos.0 as i16;
    a.base.pos.y = pos.1 as i16;
    a.f_3e = w.coord(i32::from(pos.0));
    a.f_3f = w.coord(i32::from(pos.1));
    match init {
        Some(i) => {
            a.tick_counter = i.b44;
            a.hostility = crate::gang_slots::GangBytes::from_le_bytes(i.hostility);
            a.fear = crate::gang_slots::GangBytes::from_le_bytes(i.fear);
            a.attitude = crate::gang_slots::GangBytes::from_le_bytes(i.attitude);
            a.face = i.face.0;
            a.face_part = i.face.1;
            a.game_id = i.id as u32;
            let b = &mut a.bits_24.0;
            if b.len() > group_i {
                let f = i.body;
                b[0] = (f & 0x3F) as u8;
                b[1] = (f >> 6 & 3) as u8;
                b[2] = (f >> 8 & 7) as u8;
                b[3] = (f >> 11 & 1) as u8;
                b[4] = (f >> 12 & 7) as u8;
                b[sex_i] = i.flags & 1;
                b[group_i] = i.flags >> 1 & 0xF;
            }
        }
        None => a.game_id = game_id as u32,
    }
    a
}

/// An owner the HQ pass takes his building from: the original removes him from the owner list `+0x27C` but does not
/// free him - he stays in game list `+0x24` (the retired objects, saved in chunk 15) at his standing position
/// (emulated seed 1: the four HQ buildings' owners, ids 1753 / 1808 / 1928 / 1972 at (133, 38) / (78, 58) /
/// (163, 103) / (33, 123), 62 saved leaves each). The build dropped them (76 objects in chunk 15 against 80).
pub fn retire_owner(w: &mut World, proto: &Actor, init: Option<&ActorInit>, game_id: i32, pos: (i32, i32)) -> ObjId {
    let mut a = owner_actor(w, proto, init, game_id, pos);
    // `Entity 0x7127B0` (the "leave the world" step of every class) writes the life state 3: the retired owners
    // (`bits_24` bits 15-19) are 3 in the emulated save, the live ones 0
    a.bits_24b = 3;
    let id = w.add_object(Class::Actor, ObjData::Actor(Box::new(a)), None);
    w.list_add_unique(GameList::Objects, id);
    w.reindex();
    id
}

/// [`place_owners`] with the id of the k-th owner (`init` `None`) from `id_of(k)` (run 33 C: the build gives each
/// owner the id of its creation in `Economy_new`).
pub fn place_owners_with(w: &mut World, proto: &Actor, owners: &[OwnerInit], id_of: &mut dyn FnMut(usize) -> i32) -> Vec<Option<ObjId>> {
    w.tile_links = links(w).into();
    let mut out = Vec::with_capacity(owners.len());
    for (n, o) in owners.iter().enumerate() {
        // the tile link of the owner's building (none for an orphan: it stays at (0, 0))
        let li = if o.orphan {
            None
        } else {
            let Some((bi, k)) = crate::building_window::tile_index(w, o.pos.0 as i16, o.pos.1 as i16) else {
                out.push(None);
                continue;
            };
            let Some(li) = w.tile_links.iter().position(|l| l.block as usize == bi && usize::from(l.tile) == k) else {
                out.push(None);
                continue;
            };
            Some(li)
        };
        let pos = if o.orphan { (0, 0) } else { o.pos };
        let a = owner_actor(w, proto, o.init.as_ref(), if o.init.is_some() { 0 } else { id_of(n) }, pos);
        let id = w.add_object(Class::Actor, ObjData::Actor(Box::new(a)), None);
        w.list_add_unique(GameList::Actors, id);
        if let Some(li) = li {
            w.tile_links[li].f_2c = Ref::To(id);
        }
        out.push(Some(id));
    }
    w.reindex();
    out
}

/// The tiles the people of `Game_new_city` steps 14-17 become the controller of (emulator seed 1, controllers new
/// between the step-11 map `nc12/seed1.6552b0.map` and the map after the HQ pass `nc15/seed1.65640b.map`, matched by
/// allocation order): the mayor (type 0x20) on the city hall Pos (game `+0x23FC` = `civic[0]`), the police chief
/// (type 0x21) on the police HQ Pos (`+0x23F0` = `civic[3]`), the FBI head (type 0x22) on `+0x23F6` (`civic[2]`),
/// each the tile (5 bx + 1, 5 by + 2) of its civic block (bx, by) unless construction was refused, and the four
/// step-17 type-0x18 people, gang g on the tile (5 bx + 3, 5 by + 2) of the two-block lot `+0x2486 + 6g`
/// (`blocks2486[g]`, a kind-7 type-1 tile).
///
/// This is the "unknown writer" of the four kind-7 tiles' `+0x28 = 0x0F`: `Tile_set_controller` 0x525710 with a new
/// controller of type 0x18 / 0x20 / 0x21 / 0x22 sets `+0x28 |= 0x0F` (`tile_controller::set_controller`).
/// Writer of the type-0x18 person's tile (run 48 E): `Game_new_city` 0x654C50 (the step-17 loop, init at
/// 0x655D4D) takes (5 bx + 1, 5 by + 2) of the stored lot block (Economy_new: (x + 1, y) horizontal, (x, y + u)
/// vertical) and moves it to its `Tile_anchor` 0x5C4610 (kind 7: 0x5C4700, the door search), which is (3, 2) of
/// that block for every lot type: seed 1 (four horizontal) and seed 6 (types 0x44, 0x45, 0x46, 0x46; test
/// `new_city_owners::person18_sites_seed6_vertical_lots` against the EmuNewCity8 S6 map). (`path::tile_anchor` on
/// the bare generator map does not find that door on one seed-6 lot; the people's tiles do not use it.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeopleSites {
    pub mayor: (i32, i32),
    pub chief: (i32, i32),
    pub fbi_head: (i32, i32),
    pub person18: [(i32, i32); 4],
}

pub fn people_sites(p: &super::CityPlan) -> PeopleSites {
    // 0x4C2FD0, 0x56D040 and 0x4F3EA0 read the stored position. A refused site still holds block coordinates.
    let civic = |k: usize| {
        let (x, y) = p.civic[k];
        if p.civic_refused[k] { (x, y) } else { (x * 5 + 1, y * 5 + 2) }
    };
    PeopleSites {
        mayor: civic(0),
        chief: civic(3),
        fbi_head: civic(2),
        person18: p.blocks2486.map(|(x, y)| (x * 5 + 3, y * 5 + 2)),
    }
}

/// Makes `id` (a person of type 0x18 / 0x20 / 0x21 / 0x22) the controller of the building tile at `pos`, as
/// `Tile_set_controller` 0x525710 does for those types on a new city's tile without controller: link `f_2c` = `id`,
/// owner `f_30` = none, tile `+0x28 |= 0x0F` ([`crate::tile_controller::set_controller`]). Civic officials require a
/// kind-8 tile. All four types require a link record.
pub fn set_person_controller(w: &mut World, pos: (i32, i32), id: ObjId) -> bool {
    let Some((bi, k)) = crate::building_window::tile_index(w, pos.0 as i16, pos.1 as i16) else { return false };
    // The raw block position of a refused site can land on an unrelated building.
    if w.game.city.blocks[bi].tiles[k].kind != 8 && w.obj(id).data.entity().is_some_and(|e| matches!(e.kind, 0x20..=0x22)) {
        return false;
    }
    if !w.tile_links.iter().any(|l| l.block as usize == bi && usize::from(l.tile) == k) {
        return false;
    }
    crate::tile_controller::set_controller(w, bi, k, Some(id));
    true
}

#[cfg(test)]
mod tests {
    use super::people_sites;
    use crate::new_city::{create_blocks, template::civic_records};
    use crate::rng::GameRng;

    #[test]
    fn officials_use_the_stored_site_even_when_construction_is_refused() {
        let mut plan = create_blocks(40, 40, &mut GameRng::new(0));
        plan.civic = [(10, 13), (12, 14), (14, 18), (20, 16), (16, 15), (20, 21)];
        for mask in 0..64 {
            plan.civic_refused = std::array::from_fn(|i| mask & (1 << i) != 0);
            let records = civic_records(&plan);
            let sites = people_sites(&plan);
            for (i, pos) in [sites.chief, sites.fbi_head, sites.mayor].into_iter().enumerate() {
                assert_eq!(pos, (i32::from(records[i].a), i32::from(records[i].b)), "mask {mask}, site {i}");
            }
        }
    }
}
