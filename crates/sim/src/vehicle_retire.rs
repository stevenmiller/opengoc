// SPDX-License-Identifier: GPL-3.0-or-later
//! `Vehicle_leave_world` 0x618CD0 = vtable slot `+8` of the vehicle classes ("taken out of the world"), helper
//! "vehicle15" (run 15). Decoded from decomp/all/0x00610000.c (0x618CD0) and its callees:
//! 1. only while the game runs (`*DAT_007c0024 != 0`);
//! 2. `Entity_unlink_from_map` 0x712810: off its map tile (tile slot `+0x34`, body list 0x61F200);
//! 3. `Vehicle_slot0_release` 0x614040 (slot-0 tile `+0x8C` loses the mask `+0x88`, and the tile of the first
//!    way-point when it differs) and `Vehicle_slots_release` 0x614400 (the lane counters of the counted slots
//!    `+0x84`, 12 bytes each, count `+0x144`, go down by one);
//! 4. the stop tile (`+0x12C` / `+0x12E`, 0x664D50) loses `+0x2C` bits 0xE0;
//! 5. `Entity_leave_world` 0x7127B0: 0x712810 again (a no-op now) and **`List_append_unique` 0x45ED70 into game
//!    list `+0x24`**. The object is **not freed**: pointers to it stay valid until `World_cleanup_week` 0x663A00
//!    takes every type < 0x0F out of list `+0x24`, 0x712810 and the scalar deleting destructor (vt `+0`).
//!
//! The same model as the people's [`crate::actions::retire`]: here the tile part (steps 3–4) is queued in
//! [`World::vehicle_leaves`] for the tick's map ([`crate::tick::vehicle_leave`]), the object goes to
//! `lists.objects` (saved in chunk 15 like a type ≤ 0x0E object, its own references not written: the chunk-12 walk
//! skips them), and [`crate::week_people::world_cleanup_week`] deletes it next week; `World::remove_object` does not
//! queue the tile part a second time for a vehicle already in `lists.objects`.
//!
//! Callers (each checked in the exe to call vt `+8` on the vehicle, after taking it out of their own list):
//! `Gang_end` 0x6E01B0 (list `+0x19C`, passengers `+0x28` freed first), `Detective_week` 0x7425E0 (car `+0xB8`,
//! passengers freed, `+0xB8` = 0), `Leader_week` 0x580360 (car), the vehicle sale 0x686080 (0x5320A0 / 0x5322F0:
//! List_remove then vt `+8`, passengers not freed), the police / FBI car-pool weekly (0x56D679 / 0x4F4340,
//! passengers freed), `GoodsWeek` 0x41E260 (the delivery list freed: each record's vehicle vt `+8`,
//! decomp/all/0x00410000.c l.7631).

use crate::world::{GameList, ObjId, World};

/// Vehicle vtable `+8` 0x618CD0 on `id` (a truck / car / tram): out of its owner's child list and the free-vehicle
/// lists, out of the gangs' delivery lists (only `GoodsWeek` frees delivery records; kept from the old
/// `remove_object` model so no record names a retired vehicle; a no-op in practice: all 532 delivery records in 517
/// saves name an unowned truck outside the free lists `+0x23C` / `+0x25C`, which none of the other callers reaches
/// (they retire owned vehicles or free-list ones); run 49 d6 probe), off the map, the tile part queued for the tick
/// map, appended to game list `+0x24`. `free_passengers`: the caller frees the passenger list `+0x28` first (nodes
/// only; the passengers keep their own car pointer). A listed vehicle can still have a
/// holder: the tile cleanup 0x61FD20 lists by place, not by owner.
pub fn retire_vehicle(w: &mut World, id: ObjId, free_passengers: bool) {
    // 0x7425E0 still calls 0x618CD0 for a car on the cleanup list. Only the append is unique.
    let listed = w.lists.objects.contains(&id);
    if w.is_removed(id) || (listed && w.obj(id).owner.is_none()) {
        return;
    }
    if free_passengers {
        w.obj_mut(id).links.retain(|l| l.field != "+0x28");
    }
    crate::actions::detach(w, id);
    for l in [GameList::Trucks, GameList::Cars, GameList::Trams] {
        w.list_remove(l, id);
    }
    for g in &mut w.gangs {
        g.deliveries.retain(|d| d.vehicle != id);
    }
    w.unlink_from_map(id);
    w.tile_people.leave(id);
    // Tile cleanup can already have queued the map work for a listed car.
    if !listed || !w.vehicle_leaves.contains(&id) {
        w.vehicle_leaves.push(id);
    }
    w.list_add_unique(GameList::Objects, id);
}

/// Whether `id` is a vehicle retired by [`retire_vehicle`] (in game list `+0x24`, not yet deleted).
pub fn is_retired_vehicle(w: &World, id: ObjId) -> bool {
    !w.is_removed(id)
        && w.lists.objects.contains(&id)
        && matches!(w.obj(id).class, crate::world::Class::Truck | crate::world::Class::Car | crate::world::Class::Tram)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Class;

    /// Whoever still holds the car: a detective or an FBI squad leader (their one car), the police or FBI car pool, a gang.
    /// The other holders lose their car before it is listed (`tick::order_steps4::car_to_game_list`).
    #[test]
    fn a_listed_car_still_leaves_its_stop_once() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped vehicle retirement test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let holders = [(Class::T12, "vehicle"), (Class::T14, "vehicle"), (Class::T21, "vehicles"), (Class::T22, "vehicles"), (Class::Gang, "vehicles")];
        for ((class, field), queued) in holders.into_iter().flat_map(|h| [(h, false), (h, true)]) {
            let mut w = World::from_save(save.clone(), tables.clone());
            if class == Class::T14 {
                // Scene 1 starts without an FBI squad leader
                let fbi = w.lists.t22.unwrap();
                crate::police_week::fbi_new_leader(&mut w, fbi).expect("an agent to promote");
            }
            let holder = ObjId(w.objects.iter().position(|o| o.class == class).unwrap_or_else(|| panic!("{class:?}")) as u32);
            let car = ObjId(w.objects.iter().position(|o| o.class == Class::Car).unwrap() as u32);
            crate::actions::attach(&mut w, car, holder, field);
            w.list_add_unique(GameList::Objects, car);
            let stop = &w.obj(car).data.vehicle().unwrap().pos;
            let (x, y) = (i32::from(stop.x), i32::from(stop.y));
            let mut tick = crate::tick::TickState::new(&w);
            tick.map.tile_mut(x, y).unwrap().flags2c |= 0x80;
            if queued {
                w.vehicle_leaves.push(car);
            }
            retire_vehicle(&mut w, car, true);
            retire_vehicle(&mut w, car, true);
            let leaves = w.vehicle_leaves.iter().filter(|&&id| id == car).count();
            crate::tick::vehicle_leave::apply(&mut w, &mut tick);
            assert_eq!(tick.map.tile(x, y).unwrap().flags2c & 0x80, 0, "{class:?}");
            assert_eq!(leaves, 1, "{class:?}");
            assert!(!w.obj(holder).child_list(field).contains(&car));
            assert_eq!(w.lists.objects.iter().filter(|&&id| id == car).count(), 1);
        }
    }
}
