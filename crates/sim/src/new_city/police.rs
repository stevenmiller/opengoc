// SPDX-License-Identifier: GPL-3.0-or-later
//! The police of a new city as World objects: the police object (type 0x21, `w.lists.t21`) with its pool of
//! policemen (type 0x11, child list `type11` = the pool `+0x1B8`) from the step-16c init records
//! ([`super::people::People::policemen`]).
//!
//! The police object is the scenario's police object as a template with every child list emptied (garage,
//! events, detective lists, pool, vehicles), its business records and references cleared, at the police HQ tile.
//! Each policeman is the scenario's first pool policeman as a template with the `Civilian_init` record applied,
//! standing at the police HQ (step 16c moves them there) with the init's home tile.
//!
//! `TODO`: the garage cars; creation order / object ids (made after
//! `Population_week` here, in the original at step 16c); the FBI (type 0x22) the same way.

use formats::save::objects::person::{Civilian, Type11};

use crate::person::CivilianInit;
use crate::world::{ChildList, Class, ObjData, ObjId, World};

/// The templates: the scenario's police object (data and child-list names) and its first pool policeman.
#[derive(Debug, Clone)]
pub struct PoliceProto {
    pub police: formats::save::objects::person::Type21,
    pub fields: Vec<&'static str>,
    pub policeman: Type11,
}

pub fn proto(w: &World) -> Option<PoliceProto> {
    let p = w.lists.t21?;
    let o = w.obj(p);
    let ObjData::T21(t) = &o.data else { return None };
    let policeman = o.child_list("type11").iter().find_map(|&c| match &w.obj(c).data {
        ObjData::T11(x) => Some((**x).clone()),
        _ => None,
    })?;
    Some(PoliceProto { police: (**t).clone(), fields: o.children.iter().map(|c| c.field).collect(), policeman })
}

/// Writes a `Civilian_init` record into a civilian (as `World::spawn_informer` does), at `pos` (sub 0x30/0x30).
pub fn apply_civilian(c: &mut Civilian, ci: &CivilianInit, kind: u8, pos: (i32, i32)) {
    c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
    c.f_60 = ci.facing;
    let a = &mut c.base.base;
    a.base.kind = kind;
    a.base.f_0c = ci.sprite as u16;
    a.base.f_0e = 0;
    a.base.f_0f = 0;
    a.base.pos.x = pos.0 as i16;
    a.base.pos.y = pos.1 as i16;
    a.base.pos.f_4 = 0x30;
    a.base.pos.f_5 = 0x30;
    a.tick_counter = ci.actor.b44;
    a.hostility = crate::gang_slots::GangBytes::from_le_bytes(ci.hostility);
    a.fear = crate::gang_slots::GangBytes::from_le_bytes(ci.fear);
    a.attitude = crate::gang_slots::GangBytes::from_le_bytes(ci.attitude);
    a.face = ci.actor.face.0;
    a.face_part = ci.actor.face.1;
    a.game_id = ci.actor.id as u32;
    let (hx, hy) = ci.home.unwrap_or((-1, -1));
    a.f_3e = crate::map_size::coord_of(hx);
    a.f_3f = crate::map_size::coord_of(hy);
    a.bits_24b = 0;
}

/// Puts the police object and its policemen into `w` at the police HQ tile `hq`; returns the police object.
pub fn place_police(w: &mut World, proto: &PoliceProto, policemen: &[super::steps::PolicemanInit], chief: &super::steps::PoliceChiefInit, hq: (i32, i32)) -> ObjId {
    let mut t = proto.police.clone();
    t.events.clear();
    t.type12.iter_mut().for_each(|l| l.clear());
    t.type11.clear();
    t.vehicles.clear();
    t.items.iter_mut().for_each(|l| l.clear());
    t.garage.f_4 = chief.garage_b4;
    // run 79 j (play-test: new police cars far from the station): 0x56D040 copies the police HQ Pos game `+0x23F0`
    // into the station `+0xEE8` (6 bytes, decompile: `this + 0x48` adjusted, `+0x3A8` dwords) and moves the chief and
    // his policemen there (vt `+4`). The port kept the scenario prototype's `+0xEE8` (Scene1: (96, 52)), so every police
    // car (`Vehicle_place_at` at `+0xEE8`), prisoner and new policeman of a new game went to that tile, a building
    // wherever the new city put it. As the FBI head's `+0x158` (`populate::place_fbi`).
    t.pos = formats::save::objects::Pos { x: hq.0 as i16, y: hq.1 as i16, f_4: 0x30, f_5: 0x30 };
    apply_civilian(&mut t.base, &chief.civilian, 0x21, hq);
    let (sex_i, group_i) = crate::new_game::sex_group_index(w.layout);
    crate::new_city::populate::set_body_flags(&mut t.base.base.base, (sex_i, group_i), chief.civilian.body, chief.civilian.actor.flags);
    {
        let a = &mut t.base.base.base;
        a.f_3e = crate::map_size::coord_of(hq.0);
        a.f_3f = crate::map_size::coord_of(hq.1);
        // run 19: the chief's hostility / fear from the end of 0x56D040; run 20: the stored attitude `+0x20` =
        // virtual `+0x78` 0x5789D0 of them (`steps::police_chief_attitude`).
        a.hostility = crate::gang_slots::GangBytes::from_le_bytes(chief.hostility);
        a.fear = crate::gang_slots::GangBytes::from_le_bytes(chief.fear);
        let squeal = w.tables.constants.police_chief_squeal_base;
        a.attitude = crate::gang_slots::GangBytes::from_le_bytes(super::steps::police_chief_attitude(chief.hostility, chief.fear, squeal));
    }
    // the police object's own route: `Type21_ctor` 0x56BCD0 runs the person init (`Person_init` 0x4A4380 -> one order
    // serial) as the object is made; the port kept the prototype's (serial 37 of Scene1, which also left the city's
    // counter one short - measured: the emulated seed-1 city's police object holds 2 061, the port's 37, and the whole
    // counter ended at 2 936 against 2 941 with the four gang objects sharing 543)
    {
        let base = &mut t.base.base;
        base.route = Some(formats::save::objects::person::Route {
            head: crate::tick::people::new_order(&mut w.order_serial),
            steps: Vec::new(),
        });
    }
    let police = w.add_object(Class::T21, ObjData::T21(Box::new(t)), None);
    w.obj_mut(police).children = proto.fields.iter().map(|&field| ChildList { field, ids: vec![] }).collect();
    // run 35 K: each policeman as `Person11_ctor` + `Policeman_init` 0x516240 leave him (the same builder as the
    // police weekly's new policemen, `police_week::build_policeman`), moved to the HQ (vt `+4`), a route of his own
    // (one order serial each)
    let pos = formats::save::objects::Pos { x: hq.0 as i16, y: hq.1 as i16, f_4: 0x30, f_5: 0x30 };
    let street = match crate::map::Map::from_world(w).tile(hq.0, hq.1) {
        None => 0x36,
        Some(t) if t.kind != 0 => 0x29,
        Some(t) => t.street_kind,
    };
    let squeal = w.tables.constants.police_squeal_base as u8;
    let mut serial = w.order_serial;
    for pi in policemen {
        let p = crate::police_week::build_policeman(&proto.policeman, pi, &pos, street, squeal, &mut serial, w.layout);
        let id = w.add_object(Class::T11, ObjData::T11(Box::new(p)), Some((police, "type11")));
        w.obj_mut(id).links.push(crate::world::Link { field: "+0x8C", at: [0; 3], target: crate::world::Ref::To(police) });
    }
    w.order_serial = serial;
    w.lists.t21 = Some(police);
    w.reindex();
    police
}
