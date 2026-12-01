// SPDX-License-Identifier: GPL-3.0-or-later
//! Police and FBI on the street, per tick (docs/systems/patrols.md): where patrols go ([`point`], [`alloc`]),
//! how officers notice hoods ([`notice`]), arrests on the street ([`arrest`]) and the detectives' order steps
//! ([`orders`]). The weekly side (investigations, custody, courts) is in [`crate::crime_events`] and
//! [`crate::police`].
//!
//! The per-tick update order of the original: `Police_tick` 0x56CDE0 (slow half, slot `+0x4C` of the police's
//! civilian part) runs virtual `+0x4C` (`Person12_tick` 0x743CE0) of every detective of the police lists
//! `+0x118`, `+0x138` (patrols), `+0x158` (investigators), `+0x178`, `+0x198`; each detective runs his own goal
//! engine (`Person11_tick` 0x516A70), then his order step ([`orders`]), then — when `+0x64` bit 0x80000 is set —
//! virtual `+0x4C` of every member of his squad `+0x98` (killed members are taken out of the squad first).
//! `Fbi_tick` 0x4F3CC0 does the same for the FBI leaders (list `+0xB8`, `Person14_tick` 0x5815C0, squad `+0x94`).
//! Pool policemen (`+0x1B8`) and agents (`+0xD8`) are not on the map and not ticked.

pub mod alloc;
pub mod answer;
pub mod arrest;
pub mod business;
pub mod car_doors;
pub mod engine;
pub mod escort_wait;
pub mod fbi;
pub mod messages;
pub mod notice;
pub mod officer;
pub mod orders;
pub mod point;
pub mod squad;
pub mod steps;

use crate::world::{ObjId, World};

/// The police lists of detectives in the order `Police_tick` walks them (the world's child lists of the police
/// object, `type12.0` … `type12.4` = `+0x118` … `+0x198`).
pub const DETECTIVE_LISTS: [&str; 5] = ["type12.0", "type12.1", "type12.2", "type12.3", "type12.4"];

/// The people `Police_tick` / `Fbi_tick` update this slow tick, in order: each detective (police lists
/// [`DETECTIVE_LISTS`]), followed by his squad members, then each FBI leader followed by his squad. The squads are
/// listed whatever the boss's `+0x64` bit 0x80000; the tick itself tests that bit in [`squad::boss_tick`] (0x743CE0's
/// end), and only tests use this list to find people (run 49 b), so the difference has no effect on play.
///
/// This is the hook for the tick: `run_tick` (sim::tick, slow half step B19) calls the police's and the FBI's
/// update here. The per-person goal engines are not modelled yet (patrols.md lists what is decoded); this
/// function fixes the order so the decoded steps can be called person by person.
pub fn patrol_tick(world: &World) -> Vec<ObjId> {
    let mut order = Vec::new();
    if let Some(police) = world.lists.t21 {
        let p = world.obj(police);
        for list in DETECTIVE_LISTS {
            for &d in p.child_list(list) {
                order.push(d);
                order.extend_from_slice(world.obj(d).child_list("members"));
            }
        }
    }
    if let Some(fbi) = world.lists.t22 {
        for &l in world.obj(fbi).child_list("type14") {
            order.push(l);
            order.extend_from_slice(world.obj(l).child_list("members"));
        }
    }
    order
}

/// The cars `Police_tick_vehicles` 0x56CD30 and `Fbi_tick_vehicles` 0x4F3C80 run (slot `+0x38`, fast half), in
/// order: the police's car list `+0xD8`, the car `+0xB8` of every detective of [`DETECTIVE_LISTS`]
/// (`Person12_tick_vehicle` 0x743CD0), then the FBI's car list `+0x118` and the car `+0xB4` of every leader
/// (`Person14_tick_vehicle` 0x5815B0).
pub fn patrol_cars(world: &World) -> Vec<ObjId> {
    let mut cars = Vec::new();
    if let Some(police) = world.lists.t21 {
        let p = world.obj(police);
        cars.extend_from_slice(p.child_list("vehicles"));
        for list in DETECTIVE_LISTS {
            for &d in p.child_list(list) {
                cars.extend_from_slice(world.obj(d).child_list("vehicle"));
            }
        }
    }
    if let Some(fbi) = world.lists.t22 {
        let f = world.obj(fbi);
        cars.extend_from_slice(f.child_list("vehicles"));
        for &l in f.child_list("type14") {
            cars.extend_from_slice(world.obj(l).child_list("vehicle"));
        }
    }
    cars
}
