// SPDX-License-Identifier: GPL-3.0-or-later
//! The random draws of the original loader's constructors (docs/systems/rng.md "Loading").
//!
//! The loader (`Game_load` 0x657D90 for saved games, 0x450F80 for the shipped scenarios) first calls `srand` with the
//! value stored in chunk 2, then builds every object with its class constructor, and some constructors draw from the
//! game generator (`rand` 0x712500). Every value they draw lands in a field the loader then reads from the file (or in
//! a cosmetic animation frame), so only the number of draws matters: the generator after a load is the stored value
//! advanced by [`loader_draws`] draws. Found by logging every draw of the emulated loader (`EmuLoadDraws.java`, run 34
//! R) on Week 25.011 (1799 draws), sds.02 (1800), sadasd.01 (1798) and Scene1.dat; the count here equals the
//! emulator's on all four.
//!
//! The constructors that draw, in load order (each draws once unless noted):
//! - chunk 2: `Block_ctor` 0x545890 per city block (`rand() & 3` picks `+0x69`), `TileKind2_ctor` 0x6EC160 per tile of
//!   kind 2 or 4 (`+0x5C = rand() % 41 + 80`; the kind-4 class 0x6FDDB0 is built on it);
//! - chunk 5: `Junction_ctor` 0x6240C0 per junction and the 0x24-byte marker constructor (inlined in the junction /
//!   marker reader, the shared tail at 0x62499F) per marker of its chains (`+0x0F = rand() % frames`);
//! - chunks 6-9: `Gang_ctor` 0x6CAB20 (the profile draw) per gang;
//! - every road vehicle built: `Vehicle_ctor` 0x60FCA0 (colour, `rand() & 0xF`) for cars (`Car0D_ctor` 0x5FA0D0),
//!   trams (`Tram08_ctor` 0x620D80) and type 0x0B; trucks (`Truck0C_ctor` 0x605EB0) draw a second time for the sprite
//!   (`rand() & 3`);
//! - chunk 14: `Train09_ctor` 0x52B230: 8 draws (its own and its four carriages' `Vehicle_ctor`, `Train09_reenter`
//!   0x52B680 twice, the start row once); the saved carriages are read into those four, not constructed again.
//! - chunks 15 and 19: the type-7 animation ctor 0x43E100 (`+0x11 = rand() % 3`) per type-7 object of chunk 15
//!   (`Class::T07`) and per entry of chunk 19's third list (game list `+0x164`, `game.chunk19.t07`); none in any
//!   shipped file (code-read, run 34 X). The chunk-19 markers (ctor 0x51CC50) and effects (0x51D8F0) draw nothing.
//!
//! The scenario loader 0x450F80 draws more: `Gang_load_scen` 0x4474A0 places every vehicle of the gang's vehicle list
//! (`+0x2xx`, World child list "vehicles") at the gang's HQ `+0x2D0` (vt `+0x3C`: car 0x5FA380, truck 0x6060B0, both
//! end in `Vehicle_place_at` 0x614E10, one draw), and after chunk 14 the loader calls `Train_place_at_row` 0x52B820
//! (one draw on either branch). Scene1.dat: 15 cars + 12 trucks placed, 1789 draws in all. `Gang_load_scen` also
//! places, with the same vt `+0x3C` call (run 34 V, [`scenario_placed_vehicles`]):
//! - the car of the gang's accountant `+0x488` (type 0x1A, its `+0xAC`) and lawyer `+0x48C` (type 0x1B, `+0xEC`),
//!   and of every 0x1A / 0x1B in the gang's mixed list ("any"): their scenario loaders (0x444C30 / 0x44A790) read an
//!   optional truck / car into that field; the 0x1D hoods of that list have none;
//! - the `+0x154` vehicle of each lieutenant (0x1F, two lists) and gangster (0x1C) it reads: never in practice,
//!   since `Hood1C_ctor` 0x4C3760 clears `+0x154` and the scenario loaders 0x449040 / 0x44AFB0 do not write it (it
//!   is filled later from chunk-12 references in saved games only), so that test is always false.
//!
//! None of the 21 shipped scenario files has an accountant / lawyer car (checked on all 11 single- and multiplayer
//! scenarios in run 34 R); `tests/run34_scenstart.rs` checks the count on a scenario given such cars.

use crate::world::{Class, ObjData, ObjId, World};
use formats::save::city::TileBody;
use formats::save::header::Layout;
use formats::save::objects::chunks::Marker;

/// `Train09_ctor` 0x52B230's draws.
pub const TRAIN_DRAWS: u32 = 8;

/// `Train_place_at_row` 0x52B820's draw (scenario loader only).
pub const SCENARIO_TRAIN_PLACE_DRAWS: u32 = 1;

fn markers(m: &Option<Box<Marker>>) -> u32 {
    let mut n = 0;
    let mut at = m.as_deref();
    while let Some(x) = at {
        n += 1;
        at = x.next.as_deref();
    }
    n
}

/// How many game random numbers the original loader's constructors draw for this world (as loaded, before any
/// simulation step).
pub fn loader_draws(w: &World) -> u32 {
    let city = &w.game.city;
    let mut n = city.blocks.len() as u32;
    for b in &city.blocks {
        n += b.tiles.iter().filter(|t| matches!(t.body, TileBody::Kind2 { .. } | TileBody::Kind4 { .. })).count() as u32;
    }
    for (i, o) in w.objects.iter().enumerate() {
        if w.removed.contains(&crate::world::ObjId(i as u32)) {
            continue;
        }
        n += match o.class {
            Class::Junction => match &o.data {
                ObjData::Junction(j) => 1 + markers(&j.a) + markers(&j.b) + markers(&j.c),
                _ => 1,
            },
            Class::Gang => 1,
            Class::T07 => 1,
            // the vehicle constructors' counts, the same rule the scenario placement replays
            c => crate::new_game::ctor_draws_of(c),
        };
    }
    // chunk 19, list +0x164: ctor 0x43E100 per type-7 animation (run 34 X)
    n += w.game.chunk19.t07.len() as u32;
    if w.layout == Layout::Scenario {
        n += SCENARIO_TRAIN_PLACE_DRAWS;
        for g in &w.gangs {
            n += scenario_placed_vehicles(w, g.boss);
        }
    }
    n
}

/// Draw index (zero-based from the scenario loader's stored-seed `srand`) consumed by `Train_place_at_row` 0x52B820.
/// PC traps on Scene 4 / Scene 10 / Multiplayer 8 recorded counts 1510 / 1489 / 1474 at the call. In each log, the
/// remaining draws are exactly one per free car and tram, two per free truck; the row's own draw is included in the
/// total loader count, hence the subtraction.
pub fn scenario_train_place_draw_index(w: &World) -> Option<u32> {
    if w.layout != Layout::Scenario {
        return None;
    }
    let after_call = w.lists.cars.len() as u32 + 2 * w.lists.trucks.len() as u32 + w.lists.trams.len() as u32;
    loader_draws(w).checked_sub(after_call + SCENARIO_TRAIN_PLACE_DRAWS)
}

/// How many vehicles the scenario gang loader `Gang_load_scen` 0x4474A0 places at the gang's HQ `+0x2D0` (vt `+0x3C`:
/// `Car0D_place_at` 0x5FA380 / `Truck0C_place_at` 0x6060B0, each ending in `Vehicle_place_at` 0x614E10 with one game
/// draw): the gang's vehicle list, the car of its accountant (`+0x488`, type 0x1A `+0xAC`) and lawyer (`+0x48C`, 0x1B
/// `+0xEC`) and of each 0x1A / 0x1B of its mixed list. The lieutenants' and gangsters' `+0x154` test is never true in a
/// scenario load (module doc). Their constructors' draws are counted with the other objects in [`loader_draws`].
pub fn scenario_placed_vehicles(w: &World, gang: ObjId) -> u32 {
    let o = w.obj(gang);
    let car = |id: &ObjId| w.obj(*id).child_list("vehicle").len() as u32;
    let mut n = o.child_list("vehicles").len() as u32;
    n += o.child_list("t1a").iter().chain(o.child_list("t1b")).map(car).sum::<u32>();
    n += o.child_list("any").iter().filter(|id| matches!(w.obj(**id).class, Class::T1A | Class::T1B)).map(car).sum::<u32>();
    n
}
