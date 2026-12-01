// SPDX-License-Identifier: GPL-3.0-or-later
//! `City_spawn_vehicles` 0x53B0A0, the per-vehicle part (Game_new_city step 11, run 10;
//! docs/systems/new_city_steps.md). The count is [`super::steps::start_vehicle_count`]; this module places the
//! vehicles on a [`Map`] of the new city. Draw-exact against the emulated `Game_new_city` of seed 1
//! (`tests/newcity_steps/seed1.txt`, test `new_city_vehicles`).
//!
//! Per vehicle (seed 1: 74 trucks, 76 cars, 17 955 draws):
//! 1. `rand()`: even → truck, odd → car (the decompile tests the parity of `abs`; same thing).
//! 2. `Pos_ctor`, `Pos_random_vehicle_destination(0)` 0x606AF0 ([`path::random_vehicle_destination`]),
//!    `Building_street_door` 0x6071E0 ([`path::street_door`]), `Pos_lane_spot` 0x607B10 ([`path::lane_spot`]),
//!    all on the same position.
//! 3. Truck: `Truck0C_ctor` 0x605EB0 = `Vehicle_ctor` 0x60FCA0 (colour `rand() & 0xF`) + sprite by `rand() & 3`
//!    (8, 0x10, 0x11, 0x12; template game `+0x2507`), appended to list `+0x23C`, then vtable `+0x30` = 0x605FE0(pos).
//!    Car: `Car0D_ctor` 0x5FA0D0 (colour), appended to list `+0x25C` (0x421E00), then
//!    `Car0D_set_model_place` 0x5FA280(`rand() % 10 == 0`, pos): model 0 (sprite 9) or 1 (sprite 14), template
//!    `+0x24E6 + 11·model`.
//! 4. Both place with `Vehicle_place_new` 0x610F50(pos): `Vehicle_find_stop` 0x6161E0(pos, avenue stop 1) (a new
//!    vehicle has no way-points: the spiral, heading 0 → north first, no draws), heading / lane sub-tile by the
//!    stop tile's street kind (as 0x614E10, [`crate::police_car::lane_by_street_kind`]), the stop tile's `+0x2C`
//!    gets 0x80 (taken), `+0x80` = game `+0x16F4`++, then `rand() % 7 == 0` and `+0x54 & 4` clear → `+0x60`
//!    bit 7 (parked: the vehicle tick returns before moving while it is set and `+0x54` bit 2 is clear,
//!    docs/systems/vehicles.md step 5) else cleared. Truck 0x605FE0 then sets `+0x50` = `+0x49` = 3.

use crate::behaviour::Pos;
use crate::map::Map;
use crate::path;
use crate::police_car::place_stop;
use crate::rng::GameRng;

/// One start vehicle as 0x53B0A0 makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VehicleStart {
    /// Truck (type 0x0C, list `+0x23C`) or car (type 0x0D, list `+0x25C`).
    pub truck: bool,
    /// `+0xC` sprite category: truck 8 / 0x10 / 0x11 / 0x12, car 9 (model 0) / 14 (model 1).
    pub sprite: u16,
    /// Car model `+0x164` (0 sedan, 1 convertible when `rand() % 10 == 0`); trucks 0 (template `+0x2507`).
    pub model: u8,
    /// `Vehicle_ctor` 0x60FCA0: `rand() & 0xF` → bits 3–6 of `+0x54`.
    pub colour: u8,
    /// The building `Pos_random_vehicle_destination` picked (`None`: no building found within the attempt cap,
    /// the original would loop on: BUGS.md GB1).
    pub building: Option<Pos>,
    /// The street spot in front of it after `Building_street_door` + `Pos_lane_spot` (0x610F50's argument).
    pub spot: Pos,
    /// `Vehicle_find_stop`'s stop (`+0x12C`-like, with the sub-tile it found).
    pub stop: Pos,
    /// The position the vehicle is put at (vtable `+4`): the stop tile with the lane sub-tile by street kind.
    pub at: Pos,
    /// `+0x4A` heading.
    pub heading: u8,
    /// `+0x60` bit 7 (`rand() % 7 == 0`).
    pub bit60_7: bool,
}

/// The vehicle templates' facing counts (byte 0 of the 11-byte records): truck (game `+0x2507`) and car models 0 / 1
/// (`+0x24E6`, `+0x24F1`). Only the heading uses them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dirs {
    pub truck: u8,
    pub car: [u8; 2],
}

impl Dirs {
    /// From the 7 saved templates (chunk 14, game `+0x24E6`, 11 bytes each; truck = record 3).
    pub fn from_templates(t: &[u8; 0x4D]) -> Dirs {
        Dirs { truck: t[33], car: [t[0], t[11]] }
    }
}

/// Attempt cap for `random_vehicle_destination` (the original loops until it finds a building).
const MAX_ATTEMPTS: u32 = 1_000_000;

/// 0x53B0A0's loop: `n` vehicles on `map` (its `+0x2C` taken bits are updated as the original does).
pub fn spawn_vehicles(rng: &mut GameRng, map: &mut Map, n: usize, dirs: Dirs) -> Vec<VehicleStart> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let truck = rng.next() & 1 == 0;
        let mut spot = path::NONE;
        let building = path::random_vehicle_destination(map, rng, None, MAX_ATTEMPTS);
        if let Some(b) = building {
            spot = b;
        }
        path::street_door(map, rng, &mut spot);
        path::lane_spot(map, rng, &mut spot);
        let colour = (rng.next() & 0xF) as u8;
        let (sprite, model, d) = if truck {
            let sprite = [8, 0x10, 0x11, 0x12][(rng.next() & 3) as usize];
            (sprite, 0, dirs.truck)
        } else {
            let model = u8::from(rng.next() % 10 == 0);
            ([9, 14][model as usize], model, dirs.car[model as usize])
        };
        let pl = place_stop(map, rng, d, spot);
        if let Some(mut t) = map.tile_mut(pl.stop.x.into(), pl.stop.y.into()) {
            t.flags2c |= crate::map::flag2c::TAKEN;
        }
        let bit60_7 = rng.next() % 7 == 0;
        out.push(VehicleStart {
            truck,
            sprite,
            model,
            colour,
            building,
            spot,
            stop: pl.stop,
            at: pl.at,
            heading: pl.heading,
            bit60_7,
        });
    }
    out
}
