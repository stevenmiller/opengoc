// SPDX-License-Identifier: GPL-3.0-or-later
//! The police's station squads back into the pool for "Export as scenario" (`crate::scenario::to_scenario_layout`):
//! the reverse of `Police_allocate_stations` 0x574DF0 / `Detective_from_policeman` 0x748A60 on the World. Depends
//! only on `formats` / `sim` / `std` (the tests include this file by path).

use sim::world::{ObjData, World};

/// What [`restore_station_squads`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StationRestore {
    /// Station detectives (list `+0x198`) turned back into the pool policemen they were made from.
    pub detectives: usize,
    /// Squad members (`+0x98`) put back into the pool.
    pub members: usize,
}

/// The reverse of `Police_allocate_stations` 0x574DF0 (docs/systems/police_stations.md): the police's fifth
/// type-0x12 list `+0x198` (`type12.4`), which the scenario layout has no place for (`Type21_load_scen` 0x44D4F0
/// reads `+0x120`, `+0x140`, `+0x158`, `+0x178` only) and which every weekly fills again from the pool `+0x1B8`, goes
/// back into the pool as it was before the allocation:
///
/// - 0x574DF0 took each squad from the head of the pool (the first policeman the detective, the next ones his squad
///   `+0x98`), building by building; here the squads go back to the head of the pool in list order (leader, then his
///   members), so the pool is in its order from before the allocation.
/// - The detective is a copy (`Detective_from_policeman` 0x748A60 = 0x519900: the civilian part 0x5DC3C0 and
///   `+0x70`, `+0x73`, the queue, `+0x88`, `+0x8C`; then type 0x12, `+0x88` = 0, the attitudes `+0x9C`, an empty
///   route dropped) of a policeman that 0x574DF0 then took out with his vt `+8` 0x51B5F0 (`sim::actions::retire`:
///   life state 3, his route freed, off his tile, appended to game list `+0x24`, not freed). That retired policeman
///   is still in the file (chunk 15, until the next weekly) with every field the copy changed (`+0x71`, `+0x72`, the
///   `+0x90` bits, the `+0x64` bits, the attitudes, the position the copy had before 0x574DF0's vt `+4` moved him):
///   found by the copied game id `+0x40`, he is put back (out of list `+0x24`, the detective's life state
///   `+0x24 & 0x38000000` again, as `Actor_copy` 0x5A18C0 copied it, `+0x68` from the copy as 0x5DC3C0 copied it,
///   on his tile) and the detective is removed with his gather order (kind 0x1E).
/// - The members are the pool's policemen themselves (not copied): `+0x88` (= the detective) is cleared and they
///   go back to where their leader stood before 0x574DF0 moved them (vt `+4` `Civilian_set_pos`: position, street
///   kind `+0x6C`, tile) and faced (`Person_face_tile` 0x5D7E30: `+0x0E` / `+0x10`). In a generated city every pool
///   policeman stands on the same spot with the same facing, so this is their old place; in a saved game the
///   members' place before the allocation is not in the file (a squad member of last week stood at last week's
///   squad spot): they go to the station spot of their leader.
///
/// Not restored (nothing in the file holds it): a policeman's empty current order (kind 0, place -1: a generated
/// city's pool policemen hold one; 0x748A60 drops the copy's and the retirement freed his), the order serials and
/// random numbers the allocation took. Refused (nothing changed): a detective with a car, a prisoner `+0xBC`, an
/// event `+0xC0`, other members than pool policemen, a reference from outside his squad, or no retired policeman
/// of his game id with the copied fields (`+0x70`, `+0x73`, hostility, fear).
pub fn restore_station_squads(w: &mut World) -> Result<StationRestore, String> {
    use sim::world::{Class, GameList, ObjId, Ref};
    let mut rep = StationRestore::default();
    let Some(police) = w.lists.t21 else { return Ok(rep) };
    let dets = w.obj(police).child_list("type12.4").to_vec();
    if dets.is_empty() {
        return Ok(rep);
    }
    let refuse = |why: String| Err(format!("the police's station squads cannot go back to the pool: {why}"));
    // checks first: nothing is changed unless every squad can be restored
    let mut plan: Vec<(ObjId, ObjId, Vec<ObjId>)> = Vec::new();
    for &d in &dets {
        let o = w.obj(d);
        let ObjData::T12(t) = &o.data else { return refuse(format!("list entry {} is not a detective", d.0)) };
        if t.vehicle.is_some() || !o.child_list("vehicle").is_empty() {
            return refuse(format!("detective {:?} has a car", o.game_id));
        }
        if o.links.iter().any(|l| (l.field == "+0xBC" || l.field == "+0xC0") && l.target != Ref::Null) {
            return refuse(format!("detective {:?} holds a prisoner or an event", o.game_id));
        }
        let members = o.child_list("members").to_vec();
        if members.iter().any(|&m| !matches!(w.obj(m).data, ObjData::T11(_))) {
            return refuse(format!("detective {:?} has a member that is not a policeman", o.game_id));
        }
        for (i, x) in w.objects.iter().enumerate() {
            let id = ObjId(i as u32);
            if w.is_removed(id) {
                continue;
            }
            for l in x.links.iter().filter(|l| l.target == Ref::To(d)) {
                if !(l.field == "+0x88" && members.contains(&id)) {
                    return refuse(format!("detective {:?} is named by object {:?} ({})", o.game_id, x.game_id, l.field));
                }
            }
        }
        let gid = o.game_id;
        let src = w.lists.objects.iter().rev().copied().find(|&s| {
            let so = w.obj(s);
            so.class == Class::T11
                && so.game_id == gid
                && !w.is_removed(s)
                && so.data.life_state() == Some(3)
                && match &so.data {
                    ObjData::T11(p) => {
                        p.f_70 == t.base.f_70
                            && p.f_73 == t.base.f_73
                            && p.base.base.base.hostility == t.base.base.base.base.hostility
                            && p.base.base.base.fear == t.base.base.base.base.fear
                    }
                    _ => false,
                }
        });
        let Some(src) = src else {
            return refuse(format!("the policeman detective {gid:?} was made from is not in the file (game list +0x24)"));
        };
        plan.push((d, src, members));
    }
    let mut head: Vec<ObjId> = Vec::new();
    for (d, src, members) in plan {
        let (life, l68) = {
            let o = w.obj(d);
            let life = o.data.life_state().unwrap_or(0);
            (life, o.links.iter().find(|l| l.field == "+0x68").map(|l| l.target))
        };
        // the retired policeman again
        w.list_remove(GameList::Objects, src);
        if let Some(a) = w.obj_mut(src).data.actor_mut() {
            a.bits_24b = life;
        }
        if let Some(t) = l68 {
            let o = w.obj_mut(src);
            match o.links.iter_mut().find(|l| l.field == "+0x68") {
                Some(l) => l.target = t,
                None => o.links.push(sim::world::Link { field: "+0x68", at: [0; 3], target: t }),
            }
        }
        w.obj_mut(src).owner = Some((police, "type11"));
        w.place_on_map(src);
        let (pos, kind, dir) = match &w.obj(src).data {
            ObjData::T11(p) => {
                let e = &p.base.base.base.base;
                (e.pos.clone(), p.base.street_kind, (e.f_0e, e.f_10))
            }
            _ => unreachable!("checked above"),
        };
        // the members leave the squad (they keep the rest of what they are)
        if let Some(c) = w.obj_mut(d).children.iter_mut().find(|c| c.field == "members") {
            c.ids.clear();
        }
        head.push(src);
        for m in members {
            let o = w.obj_mut(m);
            for l in o.links.iter_mut().filter(|l| l.field == "+0x88") {
                l.target = Ref::Null;
            }
            o.owner = Some((police, "type11"));
            if let ObjData::T11(p) = &mut o.data {
                p.base.street_kind = kind;
                let e = &mut p.base.base.base.base;
                e.pos = pos.clone();
                (e.f_0e, e.f_10) = dir;
            }
            w.place_on_map(m);
            head.push(m);
            rep.members += 1;
        }
        // the detective goes (with his gather order); he was never in game list +0x24 or the actor list
        w.tile_people.leave(d);
        w.remove_object(d);
        rep.detectives += 1;
    }
    let pool = w.obj_mut(police).children.iter_mut().find(|c| c.field == "type11");
    match pool {
        Some(c) => {
            let rest: Vec<ObjId> = c.ids.iter().copied().filter(|x| !head.contains(x)).collect();
            head.extend(rest);
            c.ids = head;
        }
        None => w.obj_mut(police).children.push(sim::world::ChildList { field: "type11", ids: head }),
    }
    w.mark_index_stale();
    w.refresh_index();
    Ok(rep)
}
