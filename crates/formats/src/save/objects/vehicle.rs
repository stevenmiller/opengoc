// SPDX-License-Identifier: GPL-3.0-or-later
//! Vehicles (docs/systems/vehicles.md). These classes were first read as "buildings"; their per-tick method,
//! sprite types and creators show they are the vehicles of the map. Class tree (constructor → load method):
//!
//! ```text
//! Entity 0x712580 → 0x7126D0
//! └ Vehicle base 0x60FCA0 → 0x610430
//!   ├ type 0x08 Tram           0x620D80 → 0x620F30   (sprite type 7, template game +0x2512)
//!   ├ type 0x09 Train          0x52B230 → 0x52B570   (elevated train, sprite 15, owns four type 0x0A)
//!   ├ type 0x0A TrainCarriage  0x725C50 → 0x725D40   (sprite 6, template game +0x2528)
//!   ├ type 0x0B Vehicle0B      0x4A5050 → 0x4A5130   (unused: only the loaders construct it)
//!   ├ type 0x0C Truck          0x605EB0 → 0x606030   (sprite 8/16/17/18, template game +0x2507)
//!   └ type 0x0D Car            0x5FA0D0 → 0x5FA1D0   (sprite 9/14/13 by kind, template game +0x24E6 + 11 × kind)
//! ```

use super::{bad, record, Entity, Fixed, Pos, Rd};
use crate::cur::Cur;
use crate::Result;

record! {
    /// One of the 12 map-tile slots a vehicle covers (`+0x84`, 0x0C bytes each; tile pointer at `+0x8C + 12 i`).
    #[derive(canonical::Encode)]
    pub struct VehicleTile {
        /// `+0x84 + 12 i` tile column.
        x: super::CoordOr,
        /// `+0x85 + 12 i` tile row.
        y: super::CoordOr,
        /// Two bytes split into the bit field `+0x88 + 12 i`.
        bits: [u8; 2],
    }
}

record! {
    /// Element of the vehicle's way-point queue `+0x114` (`Vehicle_load` 0x610430 calls the list loader 0x5F5EF0
    /// with ECX = vehicle + 0x114 at 0x610936; nodes 0x18 bytes): position (`+2`) first, then the kind byte `+0`.
    /// Kinds as `Vehicle_move` 0x6121F0 treats them (docs/systems/vehicle_router.md, `sim::tick::vehicle_move`,
    /// emulator goldens `move_golden`): 0 / 4 drive straight (lane offsets from dx / dy), 1 run maneuver `u16 +8` of
    /// `VehicleScript.vs`, 2 stop and take the tile, 3 stop.
    #[derive(canonical::Encode)]
    pub struct WaypointHead {
        pos: Pos,
        kind: u8,
        f_0a: u8,
        f_0b: u8,
        f_0c: u32,
    }
}

/// `0x5F2340`: a [`WaypointHead`] and, by kind, `+8`/`+9` bytes (kinds 0, 2) or a `u16` at `+8` (kind 1).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Waypoint {
    pub head: WaypointHead,
    pub f_08: Option<[u8; 2]>,
}
impl Rd for Waypoint {
    fn rd(c: &mut Cur) -> Result<Self> {
        let head = WaypointHead::rd(c)?;
        let f_08 = match head.kind {
            0..=2 => Some(Rd::rd(c)?),
            _ => None,
        };
        Ok(Waypoint { head, f_08 })
    }
}

/// Optional sub-object `+0x13C` (0x14 bytes, ctor `0x5F7AC0`), load `0x5F7BD0`. The vehicle only drives while it
/// has one (`Vehicle_tick` 0x611300); a delivery clears it on arrival. It says what the vehicle does when its way-point
/// queue is empty (`Vehicle_move` 0x6121F0, docs/systems/vehicle_router.md): kind 0 cruise to random destinations
/// (0x612B7B), 4 loop, 2 follow to the stored position, 3 follow a vehicle ("drive plan" is our name).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct DrivePlan {
    pub kind: u8,
    /// Kind 2 only: position and two bytes for the bit field `+0x10`.
    pub data: Option<(Pos, [u8; 2])>,
}
impl Rd for DrivePlan {
    fn rd(c: &mut Cur) -> Result<Self> {
        let kind = c.u8()?;
        let data = if kind == 2 { Some((Pos::rd(c)?, Rd::rd(c)?)) } else { None };
        Ok(DrivePlan { kind, data })
    }
}

/// Vehicle base (ctor `0x60FCA0`, vtable `0x780780`), load `0x610430`. The constructor draws one random number
/// (bits 3–6 of `+0x54`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Vehicle {
    pub base: Entity,
    pub f_48: [u8; 9],
    pub b_0: u8,
    pub f_58: i16,
    pub f_5a: i16,
    pub f_5c: i16,
    pub f_5e: u8,
    pub b_1: u8,
    pub f_64: Fixed<u32, 8>,
    pub tiles: Fixed<VehicleTile, 12>,
    pub f_128: u32,
    /// `+0x1C` / `+0x20` two arrays of `+0x18` bytes each.
    pub list_a: Vec<u8>,
    pub list_b: Vec<u8>,
    pub f_24: u8,
    pub pos: Pos,
    /// `u8` present flag, then the object.
    pub drive_plan: Option<DrivePlan>,
    /// Bit field `+0x140`.
    pub bits_140: u8,
    pub f_144: u8,
    pub waypoints: Vec<Waypoint>,
    /// Bit field `+0x158`.
    pub bits_158: u8,
}
impl Rd for Vehicle {
    fn rd(c: &mut Cur) -> Result<Self> {
        let base = Rd::rd(c)?;
        let f_48 = Rd::rd(c)?;
        let b_0 = c.u8()?;
        let (f_58, f_5a, f_5c) = (c.i16()?, c.i16()?, c.i16()?);
        let f_5e = c.u8()?;
        let b_1 = c.u8()?;
        let f_64 = Rd::rd(c)?;
        let tiles = Rd::rd(c)?;
        let f_128 = c.u32()?;
        let n = c.u8()? as usize;
        let list_a = c.take(n)?.to_vec();
        let list_b = c.take(n)?.to_vec();
        let f_24 = c.u8()?;
        let pos = Pos::rd(c)?;
        let drive_plan = if c.u8()? != 0 { Some(DrivePlan::rd(c)?) } else { None };
        Ok(Vehicle {
            base,
            f_48,
            b_0,
            f_58,
            f_5a,
            f_5c,
            f_5e,
            b_1,
            f_64,
            tiles,
            f_128,
            list_a,
            list_b,
            f_24,
            pos,
            drive_plan,
            bits_140: c.u8()?,
            f_144: c.u8()?,
            waypoints: Rd::rd(c)?,
            bits_158: c.u8()?,
        })
    }
}

record! {
    /// Type 0x08, the **tram** (street car; ctor `0x620D80`, vtable `0x780930`, 0x188 bytes), load `0x620F30`. Sprite
    /// type 7 is a street car; it shuttles between two map edges and lets passengers (list `+0x164`) off at their
    /// row / column. `+0x184` = index 0..3 of its avenue among the four of its direction (`City_spawn_trams`
    /// 0x53A520, new-city goldens): the line queue is game `+0x2E0 + 0x44 × i` for a column avenue, `+0x3F0 +
    /// 0x44 × i` for a row avenue (`sim::new_city::populate`). Scan run 50 h: 33 088 trams in 517 files, values 0..3
    /// only (8 272 each).
    #[derive(canonical::Encode)]
    pub struct Tram {
        base: Vehicle,
        f_184: u8,
    }
}

record! {
    /// Type 0x0A, a **carriage of the elevated train** (ctor `0x725C50`, vtable `0x7821F0`, 0x168 bytes), load `0x725D40`;
    /// only inside type 0x09.
    #[derive(canonical::Encode)]
    pub struct TrainCarriage {
        base: Vehicle,
    }
}

record! {
    /// Type 0x09, the **elevated train** (ctor `0x52B230`, vtable `0x77F858`, 0x194 bytes), load `0x52B570`. Chunk 14;
    /// game `+0x218`. Fields: docs/systems/object_update.md (`Train09_move`).
    #[derive(canonical::Encode)]
    pub struct Train {
        base: Vehicle,
        f_164: u32,
        f_168: u32,
        f_16c: u32,
        f_170: u16,
        f_172: u16,
        f_174: u8,
        f_175: u8,
        f_176: u8,
        f_178: u32,
        f_17c: u32,
        f_190: u8,
        /// `+0x180` the four carriages created by the constructor.
        carriages: Fixed<TrainCarriage, 4>,
    }
}

record! {
    /// Type 0x0B (ctor `0x4A5050`, vtable `0x77EAA0`, 0x164 bytes), load `0x4A5130` (base only). An **unused** vehicle
    /// class: only the two save loaders construct it, its tick method is empty, and its constructor writes through the
    /// still-null template pointer (docs/BUGS.md GV1). No shipped file contains one.
    #[derive(canonical::Encode)]
    pub struct Vehicle0B {
        base: Vehicle,
    }
}

record! {
    /// Type 0x0C, a **truck** (ctor `0x605EB0`, vtable `0x780728`, 0x164 bytes), load `0x606030` (base only; template
    /// `+0x120` = game `+0x2507`). The constructor picks sprite type 8, 16, 17 or 18 (pickup trucks / van) with
    /// `rand() & 3`; goods deliveries (`0x41DB30`) and the FBI (`0x4F6ED0`, sprite 17) create them.
    #[derive(canonical::Encode)]
    pub struct Truck {
        base: Vehicle,
    }
}

record! {
    /// Type 0x0D, a **car** (ctor `0x5FA0D0`, vtable `0x780560`, 0x168 bytes), load `0x5FA1D0`. `0x5FA220(kind)` sets
    /// the model: kind 0 sprite 9 (sedan; gang cars), 1 sprite 14 (convertible), 2 sprite 13 (police car).
    #[derive(canonical::Encode)]
    pub struct Car {
        /// `+0x164` kind: selects the template `+0x120` = game `+0x24E6 + 11 × kind` (the 0x4D bytes of chunk 14).
        kind: u8,
        base: Vehicle,
    }
}

/// A truck or car stored with its type byte, 0x0C or 0x0D (`u8 type; object`): the vehicles that people, gangs,
/// the police and the FBI drive (called "Office" in older notes).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum RoadVehicle {
    Truck(Box<Truck>),
    Car(Box<Car>),
}
impl Rd for RoadVehicle {
    fn rd(c: &mut Cur) -> Result<Self> {
        match c.u8()? {
            0x0C => Ok(RoadVehicle::Truck(Rd::rd(c)?)),
            0x0D => Ok(RoadVehicle::Car(Rd::rd(c)?)),
            t => Err(bad(c, "vehicle type", t as u32)),
        }
    }
}

record! {
    /// Base `0x5F1960` of types 0x1C, 0x1E, 0x20–0x22 (load `0x5F1AF0`; called "Properties" in older notes): two lists
    /// of vehicles kept by their owner, apart from the vehicles in use (the owner's own vehicle list, which the tick
    /// drives). Both lists are empty in every file (121 774 Garage parts in 517 shipped / saved files, week-25 saves
    /// included; run 50 h scan) and the port never fills them; while the trucks list is empty its tail pointer
    /// (`+0x2C`) reads as 0, which `Gang_votes` relies on (BUGS.md GX13, `sim::election_shares`).
    #[derive(canonical::Encode)]
    pub struct Garage {
        /// `+4`.
        f_4: u8,
        /// `+8` cars (type 0x0D).
        cars: Vec<Car>,
        /// trucks (type 0x0C).
        trucks: Vec<Truck>,
    }
}
