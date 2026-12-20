// SPDX-License-Identifier: GPL-3.0-or-later
//! The type-0x23 group's followers (type 0x19): their init `Person19_init` 0x702710 (Person19 vtable 0x781E58
//! slot `+0x0C`, also run on the leader) and the creation of new followers until there are 8, as in
//! `Group23_regroup_home` 0x6EFA50 (Type23 vtable 0x781748 slot `+0x0C`) and the tail of `Type23_week` 0x6F0320.
//! Spec: docs/systems/unlink_callers.md. Goldens: crates/sim/tests/regroup_golden.rs (`tools/regroupcases.py`).

use crate::new_business::face_pick;
use crate::person::{body_reroll, civilian_init, CivilianInit, PersonWorld};
use crate::rng::GameRng;
use crate::world::{Class, ObjData, ObjId, World};
use formats::save::objects::person::Type19;
use formats::save::objects::Pos;

/// The per-gang loop of 0x702710: per gang g = 0..3 the hostility (virtual `+0x68`, the low byte, no clamp) then
/// the fear (`Actor_set_gang_attr2` 0x5A42E0, clamped to 0..255 — never reached), each one `rand()`:
///
/// | gang (`GangIsAi`) / difficulty game `+0x25BD` | hostility | fear |
/// |---|---|---|
/// | AI gang, or a difficulty > 3 | `(r & 31) + 0x76` | `(r & 63) + 0x56` |
/// | 0 | `(r & 31) + 0x46` | `(r & 63) + 100` |
/// | 1, 3 | `(r & 31) + 0x78` | `(r & 63) + 0x56` |
/// | 2 | `(r & 31) + 0xB4` (byte) | `(r & 63) + 0x28` |
pub fn person19_gang_rolls(ai: [bool; 4], difficulty: u8, rng: &mut GameRng) -> ([u8; 4], [u8; 4]) {
    let mut h = [0u8; 4];
    let mut f = [0u8; 4];
    for g in 0..4 {
        let (hb, fb): (u8, i32) = match (ai[g], difficulty) {
            (false, 0) => (0x46, 100),
            (false, 1) | (false, 3) => (0x78, 0x56),
            (false, 2) => (0xB4, 0x28),
            _ => (0x76, 0x56),
        };
        h[g] = ((rng.next() & 31) as u8).wrapping_add(hb);
        f[g] = (((rng.next() & 63) as i32) + fb).clamp(0, 255) as u8;
    }
    (h, f)
}

/// Person19 virtual `+0x78` 0x7029B0 (stored by `Actor_set_attitude`, no clamp needed): the byte
/// `(in gang g's area ? 0 : 20) − fear + hostility + REPORTER_SQUEAL_BASE` (0x902800).
pub fn person19_attitude(hostility: u8, fear: u8, in_area: bool, squeal_base: i32) -> u8 {
    let bonus: u8 = if in_area { 0 } else { 0x14 };
    bonus.wrapping_sub(fear).wrapping_add(hostility).wrapping_add(squeal_base as u8)
}

/// What [`person19_init`] sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person19Init {
    /// `Civilian_init` 0x5D1FB0 (its hostility / fear / attitude are overwritten below).
    pub civilian: CivilianInit,
    /// Bits 0–4 of `+0x28`: the civilian's with the sex bit 0 cleared.
    pub flags: u8,
    /// `+0x3C`, `+0x3D`: `Name_pick` (= `Face_pick` 0x58DD20) with sex 0.
    pub face: (u8, u8),
    /// Bits 0–14 of `+0x24` and the sprite `+0x0C` from `Body_reroll` 0x666CC0 (sex 0, type 0x19).
    pub body: u32,
    pub sprite: i16,
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    pub attitude: [u8; 4],
    /// `u8 +0x58` = 6.
    pub b58: u8,
}

/// `Person19_init` 0x702710. RNG order: [`civilian_init`] (type 0x19); `+0x28 &= ~1`; face pick (2+ draws);
/// [`body_reroll`] (6); [`person19_gang_rolls`] (8); the attitudes [`person19_attitude`] at the position
/// `Civilian_init` placed him (`Pos_in_gang_territory` 0x4038C3 on `+4`); `+0x58` = 6.
/// Golden (tests/regroup_golden.rs): the gang loop, the attitudes and `+0x28` / `+0x58` with `Civilian_init`, the
/// face pick and the body re-roll stubbed (each verified on its own).
pub fn person19_init(
    w: &mut PersonWorld,
    ai: [bool; 4],
    difficulty: u8,
    squeal_base: i32,
    rng: &mut GameRng,
) -> Person19Init {
    let civilian = civilian_init(w, 0x19, rng);
    let flags = civilian.actor.flags & !1;
    let kind = flags >> 1;
    let face = face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = body_reroll(&w.bodies, &w.sprites, kind, false, 0x19, rng);
    let (hostility, fear) = person19_gang_rolls(ai, difficulty, rng);
    let (px, py) = civilian.pos.unwrap_or((-1, -1));
    let attitude: [u8; 4] =
        std::array::from_fn(|g| person19_attitude(hostility[g], fear[g], w.territory.in_area(g, px, py), squeal_base));
    Person19Init { civilian, flags, face, body, sprite, hostility, fear, attitude, b58: 6 }
}

fn bytes(b: [u8; 4]) -> u32 {
    u32::from_le_bytes(b)
}

/// Writes an init into a Civilian part (the fields `World::create_civilians` stores). The packed actor bytes `+0x24`
/// / `+0x28` (body, sex, name group) are written by the caller from the same init (`set_body_flags`, as
/// `create_civilians` (run 49 b2) and the new city's civilians, whose bytes equal the emulator's:
/// `run33_newcity::actor_bits_against_emulator_objects`); run 51 d.
pub(crate) fn store(c: &mut formats::save::objects::person::Civilian, i: &Person19Init) {
    let a = &mut c.base.base;
    a.base.f_0c = i.sprite as u16;
    a.tick_counter = i.civilian.actor.b44;
    a.hostility = crate::gang_slots::GangBytes::from_u32(bytes(i.hostility));
    a.fear = crate::gang_slots::GangBytes::from_u32(bytes(i.fear));
    a.attitude = crate::gang_slots::GangBytes::from_u32(bytes(i.attitude));
    a.face = i.face.0;
    a.face_part = i.face.1;
    a.game_id = i.civilian.actor.id as u32;
    c.base.f_58 = i.b58;
    c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
    c.f_60 = i.civilian.facing;
}

/// The member loop of 0x6EFA50 / 0x6F0320 for the type-0x23 leader `leader`: while his members list `+0x7C`
/// (count `+0x88`) has fewer than 8, a new type-0x19 object (`Person19_ctor` 0x702640) gets [`person19_init`],
/// is unlinked from the map, moved to the leader's home `+0xCC` (virtual `+4`), home `+0x3E/+0x3F` = its low
/// bytes, owner `+0x70` = the leader, and is appended to the list (0x45E470). Returns the new objects; `None`
/// without assets (nothing is created then).
///
/// The new object (run 50 d3): `Person19_ctor` 0x702640 = `Civilian_ctor` 0x5D1D20 plus `+0x0C` word, `+0x0E`,
/// `+0x0F`, `+0x70`, `+0x7A`, `+0x7B` = 0, type 0x19 and a Pos at `+0x74` (none of them saved past the Civilian
/// part, `Type19`), so its saved fields are those of the weekly civilians ([`World::create_civilians`]: `+0x10` =
/// `+0x11` = `+0x4C` = anim `+0x59` = 0, `+0x64` = the ctor's 0x80018, a new empty route from `Person_init` under
/// `Civilian_init`: the next order serial), the init's body / sex / name-group bits, `+0x58` = 6; run 50 d6: every
/// other saved field is the constructed object's ([`crate::world::ctor_civilian`]; was a copy of a follower, else
/// the first civilian).
/// vt `+4` (`Civilian_set_pos` 0x5D1E50): `+0x6C` = the home tile's street kind (0x29 on a building, 0x36 off the
/// map; [`crate::lt_week_start::person_set_pos`]).
pub fn fill_members(w: &mut World, leader: ObjId) -> Option<Vec<ObjId>> {
    let (Some(mut kit), Some(assets)) = (w.person_kit(), w.assets.clone()) else { return None };
    let ObjData::T23(t) = &w.obj(leader).data else { return Some(vec![]) };
    let home: Pos = t.pos.clone();
    let have = w.obj(leader).child_list("members").len();
    if have >= 8 {
        return Some(vec![]);
    }
    // run 50 d6: a freshly constructed Civilian (`crate::world::ctor_civilian`), was a copy of a follower / civilian
    let template = crate::world::ctor_civilian(w.layout);
    let ai: [bool; 4] = std::array::from_fn(|g| crate::week::gang_is_ai(w, g));
    let difficulty = crate::week::difficulty_byte(w);
    let squeal = w.tables.constants.reporter_squeal_base;
    let views = assets.views();
    let mut inits = Vec::new();
    for _ in have..8 {
        let mut pw = kit.person_world(&views);
        inits.push(person19_init(&mut pw, ai, difficulty, squeal, &mut w.rng));
    }
    w.store_person_kit(&kit);
    let mut out = Vec::new();
    let sg = crate::new_game::sex_group_index(w.layout);
    let map = w.place_map_shared();
    for i in inits {
        let mut c = template.clone();
        store(&mut c, &i);
        // the constructor chain's defaults and Person_init's new route (as World::create_civilians)
        c.base.base.base.f_10 = 0;
        c.base.base.base.f_11 = 0;
        c.base.base.f_4c = 0;
        c.base.anim = 0;
        c.bits_64 = crate::tick::people::flags64_to_saved(0x80018);
        let mut serial = w.order_serial;
        c.base.route = Some(formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut serial), steps: vec![] });
        w.order_serial = serial;
        crate::new_city::populate::set_body_flags(&mut c.base.base, sg, i.body, i.flags);
        let a = &mut c.base.base;
        a.base.kind = 0x19;
        a.base.f_0e = 0;
        a.base.f_0f = 0;
        a.f_3e = crate::map_size::coord_of(home.x);
        a.f_3f = crate::map_size::coord_of(home.y);
        a.bits_24b = 0;
        let id = w.add_object(Class::T19, ObjData::T19(Box::new(Type19 { base: c })), Some((leader, "members")));
        // owner `+0x70` = the leader (saved as `Type19Refs::f_70`, as the new city's followers; was missing: such a
        // follower was saved with a NULL leader)
        w.obj_mut(id).links.push(crate::world::Link { field: "+0x70", at: [0; 3], target: crate::world::Ref::To(leader) });
        // unlinked (0x712810), then vt +4 to the home: street kind, position, at the head of the home tile
        let to = crate::behaviour::Pos { x: home.x, y: home.y, sx: home.f_4 as i8, sy: home.f_5 as i8 };
        crate::lt_week_start::person_set_pos(w, &map, id, to);
        out.push(id);
    }
    Some(out)
}

/// `Group23_regroup_home` 0x6EFA50 (Type23 vtable `+0x0C`, the group's init): [`person19_init`] on the leader
/// himself (0x702710), unlinked from the map, moved to his home `+0xCC` (`+0x3E/+0x3F` = its low bytes), then
/// [`fill_members`]. Called by `Block_add_dock_group` 0x559080 ([`crate::building_construct::dock_group`]) on a new dock group; `false` without
/// assets.
pub fn regroup_home(w: &mut World, leader: ObjId) -> bool {
    let (Some(mut kit), Some(assets)) = (w.person_kit(), w.assets.clone()) else { return false };
    let ai: [bool; 4] = std::array::from_fn(|g| crate::week::gang_is_ai(w, g));
    let difficulty = crate::week::difficulty_byte(w);
    let squeal = w.tables.constants.reporter_squeal_base;
    let views = assets.views();
    let init = {
        let mut pw = kit.person_world(&views);
        person19_init(&mut pw, ai, difficulty, squeal, &mut w.rng)
    };
    w.store_person_kit(&kit);
    w.unlink_from_map(leader);
    let sg = crate::new_game::sex_group_index(w.layout);
    let mut serial = w.order_serial;
    if let ObjData::T23(t) = &mut w.obj_mut(leader).data {
        let home = t.pos.clone();
        let c = &mut t.base.base;
        store(c, &init);
        // run 50 d3: what the init writes besides `store`: the body / sex / name-group bits (as the new city's
        // leaders) and `Person_init`'s new empty route for the freshly constructed leader (the next order serial)
        crate::new_city::populate::set_body_flags(&mut c.base.base, sg, init.body, init.flags);
        c.base.route = Some(formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut serial), steps: vec![] });
        let a = &mut c.base.base;
        a.base.pos = home.clone();
        a.f_3e = crate::map_size::coord_of(home.x);
        a.f_3f = crate::map_size::coord_of(home.y);
    }
    w.order_serial = serial;
    // the init gave him his id: from now on he is found by it
    w.sync_game_id(leader);
    fill_members(w, leader).is_some()
}
