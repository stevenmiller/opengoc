// SPDX-License-Identifier: GPL-3.0-or-later
//! New police cars: `Police_new_car` 0x5737D0(dest) = Car ctor 0x5FA0D0 + model 0x5FA220(2) + placement at the
//! police station (vtable `+0x3C` = `Vehicle_place_at` 0x614E10, `+0xEE8` = the station position) + destination
//! `Vehicle_go_to` 0x617010 (→ 0x617090: stop near `dest`, a kind-2 way-point on the spot, a drive plan of kind 0) +
//! `+0x54 |= 4` (owned). Docs: docs/systems/vehicles.md "Police cars"; the oracle cases: `tools/routecase.py`
//! functions `place` / `goto` (tests/route_cases/police_car_cases.txt).
//!
//! The tile flags the functions change (the map is read-only in the people tick) are queued in
//! [`World::tile_marks`] and applied by `run_tick` at the end of the tick.

use crate::behaviour::Pos;
use crate::map::Map;
use crate::path::Waypoint;
use crate::tick::vehicle_run::{pack_54, pack_60, unpack_54, unpack_60};
use crate::vehicle_route::{self, StopVehicle};
use crate::world::{Class, ObjData, ObjId, World};
use formats::save::objects::vehicle::{self as sv, Car};

/// One tile-flag change (`+0x2C`): `set` bits are ORed in after the `clear` bits are removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct TileMark {
    pub x: i16,
    pub y: i16,
    pub clear: u32,
    pub set: u32,
}

fn sv_pos(p: Pos) -> formats::save::objects::Pos {
    formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 }
}

/// What `Vehicle_place_at` 0x614E10 decides (no world needed): the stop, the heading `+0x4A` and the placed
/// sub-tile by the street kind of the stop tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// `+0x12C`: the stop `Vehicle_find_stop` 0x6161E0 found (with its sub-tile).
    pub stop: Pos,
    /// The position the car is put at (vtable `+4`): the stop's tile, the lane position by street kind.
    pub at: Pos,
    pub heading: u8,
}

/// The heading and lane position by the street kind of the stop tile (0x614E10 switch): kinds 0 / 8 face
/// `dirs / 2` at sub (0x34, 0x30), 1 / 9 face 0 at (0x2C, 0x30), 2 / 10 face `3 dirs / 4` at (0x30, 0x34),
/// 3 / 11 face `dirs / 4` at (0x30, 0x2C); other kinds keep heading 0 and the sub-tile `find_stop` gave.
pub fn lane_by_street_kind(kind: u8, dirs: u8, keep: (i8, i8)) -> (u8, (i8, i8)) {
    match kind {
        0 | 8 => (dirs >> 1, (0x34, 0x30)),
        1 | 9 => (0, (0x2C, 0x30)),
        2 | 10 => (((u32::from(dirs) * 3) >> 2) as u8, (0x30, 0x34)),
        3 | 11 => (dirs >> 2, (0x30, 0x2C)),
        _ => (0, keep),
    }
}

/// The stop of `Vehicle_place_at` 0x614E10 for a new car (`+0x12C` = (-1, -1), no tile, heading 0): the spiral
/// search around the station (`Vehicle_find_stop` with the avenue stop), then [`lane_by_street_kind`].
pub fn place_stop(map: &Map, rng: &mut crate::rng::GameRng, dirs: u8, station: Pos) -> Placed {
    let v = StopVehicle { pos: Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 }, heading: 0, dirs, tile: None, flags158: 0 };
    let s = vehicle_route::find_stop(map, rng, &mut Vec::new(), &v, station, true);
    let kind = map.tile(s.pos.x.into(), s.pos.y.into()).map_or(0xFF, |t| t.street_kind);
    let (heading, (sx, sy)) = lane_by_street_kind(kind, dirs, (s.pos.sx, s.pos.sy));
    Placed { stop: s.pos, at: Pos { sx, sy, ..s.pos }, heading }
}

/// The stop of `Vehicle_go_to` 0x617090 for a car at `at` (heading `heading`, no way-points): `Vehicle_find_stop`
/// with the avenue stop towards `dest`, then the road door 0x60C0D0 and the lane spot 0x607B10 on the result.
pub fn go_to_stop(map: &Map, rng: &mut crate::rng::GameRng, at: Pos, heading: u8, dirs: u8, dest: Pos) -> Pos {
    let tile = map.tile(at.x.into(), at.y.into());
    let v = StopVehicle { pos: at, heading, dirs, tile, flags158: 0 };
    let mut q: Vec<Waypoint> = Vec::new();
    let mut d = vehicle_route::find_stop(map, rng, &mut q, &v, dest, true).pos;
    crate::path::road_door(map, rng, &mut d);
    crate::path::lane_spot(map, rng, &mut d);
    d
}

/// The street kinds a car may stand on for 0x617090 (`+0x60` bit 6 cleared); others leave the car without a plan.
pub fn is_drive_tile(street_kind: u8) -> bool {
    matches!(street_kind, 0..=3 | 8..=11 | 0x36)
}

/// Creates the police car of `owner` (a squad leader; list `vehicle`) at the station and sends it towards `dest`:
/// `Police_new_car` 0x5737D0. Random numbers: the vehicle constructor 1, the placement 0 / 2 (spiral) + 1
/// (bit 7 of `+0x60`), the destination 0 / 2 (spiral) + the road door (1, 2 with a door) + the lane spot (2, 3 on
/// kind 0x14). `None` only when the World has no model templates (chunk 14). The new car's fields are the
/// constructors' (run 50 b3, no longer copied from a car of the world).
pub fn new_police_car(w: &mut World, map: &Map, owner: ObjId, station: Pos, dest: Pos) -> Option<ObjId> {
    new_car(w, map, owner, "vehicle", station, Some(dest), 2)
}

/// A police car made at the station without a destination (`Car0D_ctor` 0x5FA0D0, model 2, vtable `+0x3C`
/// `Vehicle_place_at` 0x614E10 at `station`, `+0x54 |= 4`): the cars of `Police_assign_detectives` 0x576B30 and of the
/// sweep squads 0x576F50, into `owner`'s child list `vehicle` (`+0xB8`). Random numbers: the constructor 1, the
/// placement 0 / 2 + 1. Run 35 M3: the saved cars after `Week_end` (ids, positions, axis) equal the emulated
/// original's (tests/run35_week_fields.rs).
pub fn new_station_car(w: &mut World, map: &Map, owner: ObjId, station: Pos) -> Option<ObjId> {
    new_car(w, map, owner, "vehicle", station, None, 2)
}

/// A car bought by a computer gang (Buy Vehicles 0x4B79B0): Car ctor 0x5FA0D0 + model 0x5FA220(`model`) +
/// `Vehicle_place_at` at the HQ tile (vtable `+0x3C`, gang `+0x2D0`) + `+0x54 |= 4`, no destination; the car goes into
/// the gang's vehicles (`+0x19C`, 0x42C4B0 or inlined, unique). Random numbers: the constructor 1, the placement
/// 0 / 2 (spiral) + 1. `None` only without model templates (as for police cars).
pub fn new_gang_car(w: &mut World, map: &Map, gang: ObjId, hq: Pos, model: u8) -> Option<ObjId> {
    new_car(w, map, gang, "vehicles", hq, None, model)
}

/// The FBI headquarters (FBI object `+0x158`, the saved position after the civilian part like the police's
/// `+0xEE8`): where `Fbi_new_car` places its cars and where an FBI leader takes his prisoner (0x583DC0).
pub fn fbi_hq(w: &World) -> Option<Pos> {
    match &w.obj(w.lists.t22?).data {
        ObjData::T22(f) => Some(Pos { x: f.pos.x, y: f.pos.y, sx: f.pos.f_4 as i8, sy: f.pos.f_5 as i8 }),
        _ => None,
    }
}

/// `Fbi_new_car` 0x4F73D0(dest) (this = the FBI object, from the leader's escort 0x583DC0 phase 0): like
/// [`new_police_car`] but **model 0** (the sedan, sprite 9: an unmarked car) placed at the FBI headquarters
/// ([`fbi_hq`]). The original allocates only 0x164 bytes and calls the base `Vehicle_ctor` 0x60FCA0 (vtable
/// 0x780780), not the car's: `Car0D_set_model` then writes the model byte one past the block (BUGS.md GB9), the
/// class byte `+0xA` is not 0x0D, and the base slots run — `Vehicle_place_at` / `Vehicle_tick` without the car's
/// facing update (`Car0D_place_at` 0x5FA380 / `Car0D_tick` 0x5FA320: `+0x0E` / `+0x10` from the heading, `+0x0F`
/// = 0), so the sprite keeps the facing of the constructor while it drives. Here: a `Car` of kind 0 listed in
/// [`World::bare_vehicles`] (no facing update in the tick hook). The same random draws as a police car.
/// Saving (decided, run 49 b5, BUGS.md GB10): the original writes the class byte 3 and the base record
/// (`Person14_save` 0x5855B0, `Vehicle_save` 0x610060), which `Person14_load` 0x585170 rejects (only 0x0C / 0x0D):
/// such a save does not load. The port saves the car as a type-0x0D car (loads in both); after loading it is an
/// ordinary car ([`World::bare_vehicles`] is not saved). Test `run49_b5_fbi_car_save`.
pub fn new_fbi_car(w: &mut World, map: &Map, leader: ObjId, dest: Pos) -> Option<ObjId> {
    let hq = fbi_hq(w)?;
    let id = new_car(w, map, leader, "vehicle", hq, Some(dest), 0)?;
    w.bare_vehicles.insert(id);
    Some(id)
}

/// The animated-part count of vehicle sprite type `sprite` (byte `+8` of its record in the vehicle sprite table,
/// [`crate::world::GameAssets::vehicle_parts`]; `Vehicle_ctor` sizes the part arrays `+0x1C` / `+0x20` with it).
/// `None` when the table is not loaded.
pub(crate) fn sprite_parts(w: &World, sprite: u8) -> Option<usize> {
    w.assets.as_ref()?.vehicle_parts.as_ref()?.get(usize::from(sprite)).map(|&n| usize::from(n))
}

/// The car constructor + model `model` (0x5FA220: sprite 9 / 14 / 13 for 0 / 1 / 2) + `Vehicle_place_at` at `at` +
/// `Vehicle_go_to(dest)` (when `dest` is given) + `+0x54 |= 4`: the common part of [`new_police_car`], [`new_fbi_car`]
/// and [`new_gang_car`]; the car goes into `owner`'s child list `field`.
fn new_car(w: &mut World, map: &Map, owner: ObjId, field: &'static str, at: Pos, dest: Option<Pos>, model: u8) -> Option<ObjId> {
    if std::env::var_os("NG_TRACE_CARS").is_some() {
        eprintln!("NEWCAR field={field} model={model} owner={:?} class={:?} at=({},{}) dest={:?} counter={}",
            w.obj(owner).game_id, w.obj(owner).class, at.x, at.y, dest.is_some(), w.game.city.g_16f4);
    }
    let station = at;
    let t = &w.values.vehicle_templates;
    let mut tb = [0u8; 11];
    let k = usize::from(model) * 11;
    tb.copy_from_slice(t.get(k..k + 11)?);
    // run 43 n: the part count is the sprite type's (table byte +8: sprite 13 has 2 doors, hum2 week 5 tick 20338,
    // an escort's walk to the door of a car made in the tick); a World without the sprite table (tests) takes the
    // same data from a car of that sprite (its part list length), else 0
    let sprite: u16 = match model {
        0 => 9,
        1 => 14,
        _ => 13,
    };
    let parts = sprite_parts(w, sprite as u8).unwrap_or_else(|| {
        w.objects
            .iter()
            .find_map(|o| match &o.data {
                ObjData::Car(c) if c.base.base.f_0c == sprite => Some(c.base.list_a.len()),
                _ => None,
            })
            .unwrap_or(0)
    });
    // ---- constructors 0x60FCA0 / 0x5FA0D0 / 0x5FA220(model) ----
    // run 50 b3: every field is the constructors' (was: copied from a car of the world, which also carried its
    // `+0x11` and `+0x60` bits): `Vehicle_ctor` 0x60FCA0 leaves the same state as the truck's (`TileSub_ctor`
    // `+0x11` = 0, `+0x60` bits 0-7 = 0, `+0x128` = -1, no parts, `+0x144` = 0x0C, `+0x12C` / `+4` from `Pos_ctor`;
    // [`crate::goods_delivery::new_truck`]), `Car0D_ctor` 0x5FA0D0 then sets type `+0xA` = 0x0D and `+0x48` = 3.
    let f54 = ((w.rng.next() & 0xF) as u32) << 3;
    let mut car = Car { kind: model, base: crate::goods_delivery::new_truck(0, sprite).base };
    let v = &mut car.base;
    v.base.kind = 0x0D;
    v.f_48[0] = 3;
    let (f54, f60, marks) = place_new_vehicle(w, map, v, f54, tb, parts, station, dest);
    // the car's vtable +0x3C is `Car0D_place_at` 0x5FA380: after 0x614E10 the facing `+0x0E` = heading `+0x4A` mod
    // facings, `+0x10` = `+0x0E` + facings / 2 mod facings, `+0x0F` = 0 (decompiled; run 35 M3: the police cars of
    // the week end, tests/run35_week_fields.rs)
    let n = tb[0].max(1);
    v.base.f_0e = v.f_48[2] % n;
    v.base.f_10 = (v.base.f_0e + n / 2) % n;
    v.base.f_0f = 0;
    // Police_new_car: +0x54 |= 4 (owned)
    v.b_0 = pack_54(f54 | 4);
    v.b_1 = pack_60(f60);
    debug_assert_eq!(unpack_54(v.b_0), f54 | 4);
    w.tile_marks.extend(marks);
    let id = w.add_object(Class::Car, ObjData::Car(Box::new(car)), Some((owner, field)));
    // `Vehicle_place_at` puts the car on its tile's list (run 42 E: emulated `Week_end` of Week 25.011 / sadasd.01,
    // tile-list dump: the 17 new police cars of `Police_assign_detectives` / `Police_sweep_squads` are listed on
    // their tiles around the station)
    w.place_on_map(id);
    Some(id)
}

/// `Vehicle_place_at` 0x614E10 at `station` for a vehicle fresh from its constructor (`+0x12C` = (-1, -1), no
/// tile, heading 0; `f54` = its `+0x54` so far, `tb` = its model template `+0x120`, `parts` = the animated parts
/// of its sprite) and, when `dest` is given, `Vehicle_go_to` 0x617010 (no drive plan yet). Returns `+0x54`,
/// `+0x60` and the tile-flag changes; `v`'s other fields are written. Random numbers: the spiral (0 / 2) and
/// `+0x60` bit 7, then those of the destination.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_new_vehicle(
    w: &mut World,
    map: &Map,
    v: &mut sv::Vehicle,
    mut f54: u32,
    tb: [u8; 11],
    parts: usize,
    station: Pos,
    dest: Option<Pos>,
) -> (u32, u32, Vec<TileMark>) {
    let (dirs, top, shift) = (tb[0], tb[4], tb[7]);
    // ---- placement 0x614E10 ----
    let pl = place_stop(&marked_map(map, &w.tile_marks), &mut w.rng, dirs, station);
    let mut marks = Vec::new();
    v.pos = sv_pos(pl.stop);
    v.f_48[2] = pl.heading;
    if map.tile(pl.stop.x.into(), pl.stop.y.into()).is_some() {
        marks.push(TileMark { x: pl.stop.x, y: pl.stop.y, clear: 0, set: 0x80 });
    }
    v.f_48[0] = top; // (+0x54 bit 2 is clear here)
    v.f_64.0[7] = w.game.city.g_16f4;
    w.game.city.g_16f4 = w.game.city.g_16f4.wrapping_add(1);
    // vtable +4 = 0x615E80: +0x54 bit 0 by the block type, the position
    if let Some(b) = map.block_of(pl.at.x, pl.at.y) {
        if (0x22..=0x25).contains(&b.kind) {
            f54 |= 1;
        }
    }
    v.base.pos = sv_pos(pl.at);
    v.list_a = vec![0xFF; parts];
    v.list_b = vec![0; parts];
    v.f_48[1] = 4;
    v.f_48[7] = 0;
    v.f_128 = u32::MAX;
    v.bits_158 &= !0x07;
    let mut f60 = unpack_60(v.b_1) & !0x40;
    f60 = (f60 & !0x80) | (((w.rng.next() & 1) as u32) << 7);
    // Vehicle_set_axis 0x613680
    let mut m = crate::tick::vehicle_move::Mover {
        heading: pl.heading,
        facing_off: 0,
        current: 4,
        effective: 4,
        flags_54: f54,
        flags_158: 0,
        wait: 0,
        maneuver: 0,
        step: 0,
        item: 0,
        axis_x: 0,
        axis_y: 0,
        dir_x: 0,
        dir_y: 0,
        acc: 0,
        minor: 0,
        rest: 0,
        dirs,
        top: [tb[4], tb[5]],
        shift,
        queue: vec![],
    };
    m.set_axis(&crate::trig::Tables::build().tan);
    for (i, x) in [m.axis_x, m.axis_y, m.dir_x, m.dir_y, m.acc, m.minor, m.rest].iter().enumerate() {
        v.f_64.0[i] = *x as u32;
    }
    v.f_48[8] = m.effective;
    // ---- destination 0x617010 / 0x617090 (no drive plan yet) ----
    if let Some(dest) = dest {
    let tile_kind = map.tile(pl.at.x.into(), pl.at.y.into()).map_or(0, |t| t.street_kind);
    f60 = if is_drive_tile(tile_kind) { f60 & !0x40 } else { f60 | 0x40 };
    if f60 & 0x40 == 0 {
        // the old destination's marks (0x60) are cleared, a new stop is searched from the car's position. The
        // search sees the placement's own 0x80, so the car does not choose the tile it stands on (native Scenario 3
        // week 20 tick 23250: an escort's new car)
        let pending: Vec<TileMark> = w.tile_marks.iter().chain(&marks).copied().collect();
        let view = go_to_map(map, &pending, pl.stop);
        marks.push(TileMark { x: pl.stop.x, y: pl.stop.y, clear: 0x60, set: 0 });
        let d = go_to_stop(&view, &mut w.rng, pl.at, pl.heading, dirs, dest);
        v.pos = sv_pos(d);
        marks.push(TileMark { x: d.x, y: d.y, clear: 0, set: 0x40 });
        v.waypoints.push(sv::Waypoint {
            head: sv::WaypointHead { pos: sv_pos(pl.at), kind: 2, f_0a: 0, f_0b: 0, f_0c: 0 },
            f_08: Some([1, 1]),
        });
        v.drive_plan = Some(sv::DrivePlan { kind: 0, data: None });
    }
    }
    (f54, f60, marks)
}



/// The arrest team's truck of `Fbi_start_arrest_team` 0x4F6ED0: `Truck0C_ctor` 0x605EB0 (colour and sprite draws,
/// [`crate::goods_delivery::truck_ctor_draws`]), the sprite `+0xC` overwritten with 0x11, the truck's vtable `+0x3C`
/// 0x6060B0 = `Vehicle_place_at` 0x614E10 at the FBI headquarters ([`fbi_hq`], FBI `+0x158`) followed by the facing
/// bytes (`+0xE` = heading mod facings, `+0x10` = `+0xE` + facings / 2 mod facings, `+0xF` = 0), `+0x54 |= 4`; the
/// truck becomes the leader's car (`+0xB4`, child list `vehicle`). No destination. Random numbers: 2 + the
/// placement's 0 / 2 + 1. The animated-part count of sprite 0x11 is the sprite table's (2 parts, as the original
/// reads it); only a World without the sprite table (tests) takes it from a truck of the world with that sprite.
pub fn new_fbi_truck(w: &mut World, map: &Map, leader: ObjId) -> Option<ObjId> {
    let hq = fbi_hq(w)?;
    let (colour, _sprite) = crate::goods_delivery::truck_ctor_draws(&mut w.rng);
    let mut t = crate::goods_delivery::new_truck(colour, 0x11);
    let mut tb = [0u8; 11];
    tb.copy_from_slice(w.values.vehicle_templates.get(3 * 11..4 * 11)?);
    let parts = sprite_parts(w, 0x11).unwrap_or_else(|| {
        w.objects
            .iter()
            .find_map(|o| match &o.data {
                ObjData::Truck(x) if x.base.base.f_0c == 0x11 => Some(x.base.list_a.len()),
                _ => None,
            })
            .unwrap_or(0)
    });
    let f54 = unpack_54(t.base.b_0);
    let (f54, f60, marks) = place_new_vehicle(w, map, &mut t.base, f54, tb, parts, hq, None);
    let v = &mut t.base;
    let dirs = tb[0];
    let mut e = v.f_48[2];
    if dirs <= e {
        e -= dirs;
    }
    let mut o = (dirs >> 1).wrapping_add(e);
    if dirs <= o {
        o -= dirs;
    }
    (v.base.f_0e, v.base.f_10, v.base.f_0f) = (e, o, 0);
    v.b_0 = pack_54(f54 | 4);
    v.b_1 = pack_60(f60);
    w.tile_marks.extend(marks);
    Some(w.add_object(Class::Truck, ObjData::Truck(Box::new(t)), Some((leader, "vehicle"))))
}

/// What `Vehicle_go_to` 0x617010 / `Vehicle_go_to_plan` 0x617090 read and change of a vehicle.
#[derive(Debug, Clone)]
pub struct GoToVehicle<'a> {
    /// `+4` (the kind-2 way-point is put here) and the heading `+0x4A` / facing count (template byte 0).
    pub at: Pos,
    pub heading: u8,
    pub dirs: u8,
    /// `+0x124`: the tile it stands on (its street kind decides `+0x60` bit 6).
    pub tile: Option<&'a crate::map::Tile>,
    pub f54: u32,
    pub f60: u32,
    pub f158: u32,
    /// The drive plan's kind (`+0x13C`, `None` = no plan).
    pub plan: Option<u8>,
    /// `+0x12C`: the stop (destination) it drives to.
    pub stop: Pos,
    /// `+0x15C`: the place it was sent to (not saved; 0x617090 reads it).
    pub target: Pos,
    /// `+0x4F`: the drive state.
    pub state_4f: u8,
    /// `+0x114`: the way-point queue.
    pub queue: Vec<Waypoint>,
}

/// `Vehicle_go_to` 0x617010(&dest). Returns the tile-flag changes (in the original's order).
///
/// - Drive plan of kind 4 (the tram's loop): the first way-point is dropped and **`dest` is overwritten** with the
///   stop `+0x12C` (the callers pass a pointer into their goal / object, so their place becomes the car's stop).
/// - Else `+0x15C` = `dest` and `Vehicle_go_to_plan` 0x617090: nothing when `+0x158` bit 1 or `+0x54` bit 1 is set
///   or the first way-point is of kind 1 / 3 / 4. Else `+0x158` bit 0 cleared; `+0x60` bit 6 = the tile `+0x124`
///   is no drive tile ([`is_drive_tile`]; no tile: unchanged); with bit 6 nothing more. Else the old stop's tile loses
///   0x60 (before the search: `map` must already have it cleared, see [`go_to_world`]), `Vehicle_find_stop` 0x6161E0
///   (`+0x15C`, avenue stop) along the queue (the walk cuts the queue at the spot) or by the spiral,
///   `Building_road_door` 0x60C0D0 and `Pos_lane_spot` 0x607B10 on the result = the new stop `+0x12C`, its tile
///   `|= 0x40` (0x60 when owned). Then by the first way-point as it was before the search: none → a kind-2 way-point
///   (`+8` = `+9` = 1) at `+4`; kind 2 → its `+8` = `+9` = 1; kind 0 and the stop not found along the queue → the
///   queue is cleared and `+0x4F` = 1 (the branch for `+0x54` bit 1 there is dead: bit 1 was tested clear on entry).
///   A drive plan of kind 0 when none, and `+0x15C` = (-1, -1, 0x30, 0x30) (`Pos_ctor` 0x606340: done).
///
/// Random numbers: those of the spiral (0 / 2), the road door and the lane spot (as [`go_to_stop`]).
pub fn go_to(map: &Map, rng: &mut crate::rng::GameRng, v: &mut GoToVehicle, dest: &mut Pos) -> Vec<TileMark> {
    let mut marks = Vec::new();
    if v.plan == Some(4) {
        if !v.queue.is_empty() {
            v.queue.remove(0);
        }
        *dest = v.stop;
        return marks;
    }
    v.target = *dest;
    go_to_plan(map, rng, v)
}

/// `Vehicle_go_to_plan` 0x617090 on `v.target` (`+0x15C`): the part of [`go_to`] after the place is stored, also
/// run by `Vehicle_move` 0x6121F0 at the top of every round while `+0x60` bit 6 is set (run 49 e5, emulator: hum2
/// week 7 tick 23341, car 0x1843 sent while standing on no drive tile searched its stop when it reached one, with
/// the lane spot's two draws).
pub fn go_to_plan(map: &Map, rng: &mut crate::rng::GameRng, v: &mut GoToVehicle) -> Vec<TileMark> {
    let mut marks = Vec::new();
    let first = v.queue.first().map(|w| w.kind);
    if v.f158 & 2 != 0 || v.f54 & 2 != 0 || !matches!(first, None | Some(0) | Some(2)) {
        return marks;
    }
    v.f158 &= !1;
    if let Some(t) = v.tile {
        v.f60 = if is_drive_tile(t.street_kind) { v.f60 & !0x40 } else { v.f60 | 0x40 };
    }
    if v.f60 & 0x40 != 0 {
        return marks;
    }
    marks.push(TileMark { x: v.stop.x, y: v.stop.y, clear: 0x60, set: 0 });
    let sv = StopVehicle { pos: v.at, heading: v.heading, dirs: v.dirs, tile: v.tile, flags158: v.f158 };
    let s = vehicle_route::find_stop(map, rng, &mut v.queue, &sv, v.target, true);
    let mut d = s.pos;
    crate::path::road_door(map, rng, &mut d);
    crate::path::lane_spot(map, rng, &mut d);
    v.stop = d;
    marks.push(TileMark { x: d.x, y: d.y, clear: 0, set: if v.f54 & 4 != 0 { 0x60 } else { 0x40 } });
    match first {
        None => v.queue.push(Waypoint { kind: 2, pos: v.at, b8: 1, b9: 1, dx: 0, dy: 0 }),
        Some(2) => {
            v.queue[0].b8 = 1;
            v.queue[0].b9 = 1;
        }
        _ => {
            if !s.along_route {
                v.queue.clear();
                v.state_4f = 1;
            }
        }
    }
    if v.plan.is_none() {
        v.plan = Some(0);
    }
    // Pos_ctor 0x606340 on +0x15C: the place is taken (the retry of Vehicle_move while +0x60 bit 6 is set uses it)
    v.target = crate::path::NONE;
    marks
}

/// `map` with the tile marks `pending` applied in order (the original writes them as it goes). Borrowed when there
/// are none.
fn marked_map<'m>(map: &'m Map, pending: &[TileMark]) -> std::borrow::Cow<'m, Map> {
    if pending.is_empty() {
        return std::borrow::Cow::Borrowed(map);
    }
    let mut m = map.clone();
    for k in pending {
        if let Some(mut t) = m.tile_mut(k.x.into(), k.y.into()) {
            t.flags2c = (t.flags2c & !k.clear) | k.set;
        }
    }
    std::borrow::Cow::Owned(m)
}

/// The map as `Vehicle_go_to` sees it: the tile marks queued so far in this tick applied and the old stop's 0x60
/// cleared (the original clears it before its search). Borrowed when nothing changes.
pub fn go_to_map<'m>(map: &'m Map, pending: &[TileMark], old_stop: Pos) -> std::borrow::Cow<'m, Map> {
    let old_marked = map.tile(old_stop.x.into(), old_stop.y.into()).is_some_and(|t| t.flags2c & 0x60 != 0);
    if pending.is_empty() && !old_marked {
        return std::borrow::Cow::Borrowed(map);
    }
    let mut m = map.clone();
    for k in pending.iter().chain([&TileMark { x: old_stop.x, y: old_stop.y, clear: 0x60, set: 0 }]) {
        if let Some(mut t) = m.tile_mut(k.x.into(), k.y.into()) {
            t.flags2c = (t.flags2c & !k.clear) | k.set;
        }
    }
    std::borrow::Cow::Owned(m)
}

/// `f` on the map [`go_to_map`] gives, made in place: the marks are written into `map`, `f` reads it, then every
/// touched flag word gets its old value back (last mark first, so a tile marked twice ends as it began). The same
/// map contents as [`go_to_map`] without copying every tile (the copy was most of a late week's tick time when
/// many cars wait on no drive tile). `f` only reads the map, so nothing else can see the marks.
pub fn with_go_to_map<R>(map: &mut Map, pending: &[TileMark], old_stop: Pos, f: impl FnOnce(&Map) -> R) -> R {
    let old = [TileMark { x: old_stop.x, y: old_stop.y, clear: 0x60, set: 0 }];
    let mut undo: Vec<(i32, i32, u32)> = Vec::new();
    for k in pending.iter().chain(&old) {
        let (x, y) = (i32::from(k.x), i32::from(k.y));
        if let Some(mut t) = map.tile_mut(x, y) {
            let was = t.flags2c;
            let now = (was & !k.clear) | k.set;
            if now != was {
                undo.push((x, y, was));
                t.flags2c = now;
            }
        }
    }
    let r = f(map);
    for &(x, y, was) in undo.iter().rev() {
        if let Some(mut t) = map.tile_mut(x, y) {
            t.flags2c = was;
        }
    }
    r
}

/// [`go_to`] on a car / truck / tram of the world (`Vehicle_go_to` 0x617010; `dest` may be overwritten, see there).
/// The tile marks are queued in [`World::tile_marks`]; the way-points keep their unsaved `+0xC` words by position.
/// `+0x15C` is kept in [`World::vehicle_targets`] (not saved); `Vehicle_move` re-runs 0x617090 with it while `+0x60`
/// bit 6 is set (a car sent while standing on no drive tile; run 49 e5).
pub fn go_to_world(w: &mut World, map: &Map, car: ObjId, dest: &mut Pos) {
    let model = match &w.obj(car).data {
        ObjData::Car(c) => usize::from(c.kind),
        ObjData::Truck(_) => 3,
        _ => 4,
    };
    let dirs = w.values.vehicle_templates.get(model * 11).copied().unwrap_or(16);
    let Some(v) = vehicle_of(&w.obj(car).data) else { return };
    let e = &v.base;
    let at = Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 };
    let stop = Pos { x: v.pos.x, y: v.pos.y, sx: v.pos.f_4 as i8, sy: v.pos.f_5 as i8 };
    let old_c: Vec<u32> = v.waypoints.iter().map(|x| x.head.f_0c).collect();
    let view = go_to_map(map, &w.tile_marks, stop);
    let mut g = GoToVehicle {
        at,
        heading: v.f_48[2],
        dirs,
        tile: view.tile(at.x.into(), at.y.into()),
        f54: unpack_54(v.b_0),
        f60: unpack_60(v.b_1),
        f158: crate::tick::vehicle_run::unpack_158(v.bits_158),
        plan: v.drive_plan.as_ref().map(|p| p.kind),
        stop,
        target: *dest,
        state_4f: v.f_48[7],
        queue: v.waypoints.iter().map(crate::tick::vehicle_run::to_wp).collect(),
    };
    let had_plan = g.plan.is_some();
    let marks = go_to(&view, &mut w.rng, &mut g, dest);
    let (f60, f158, plan, stop, state_4f, queue) = (g.f60, g.f158, g.plan, g.stop, g.state_4f, g.queue);
    let target = g.target;
    drop(view);
    if target == crate::path::NONE {
        w.vehicle_targets.remove(&car);
    } else {
        w.vehicle_targets.insert(car, target);
    }
    let Some(v) = vehicle_of_mut(&mut w.obj_mut(car).data) else { return };
    v.waypoints = queue
        .iter()
        .enumerate()
        .map(|(i, q)| sv::Waypoint {
            head: sv::WaypointHead { pos: sv_pos(q.pos), kind: q.kind, f_0a: q.dx as u8, f_0b: q.dy as u8, f_0c: old_c.get(i).copied().unwrap_or(0) },
            f_08: if q.kind <= 2 { Some([q.b8, q.b9]) } else { None },
        })
        .collect();
    v.pos = sv_pos(stop);
    v.f_48[7] = state_4f;
    if !had_plan && plan.is_some() {
        v.drive_plan = Some(sv::DrivePlan { kind: 0, data: None });
    }
    v.bits_158 = crate::tick::vehicle_run::pack_158(f158);
    v.b_1 = pack_60(f60);
    w.tile_marks.extend(marks);
}

/// [`go_to_world`] with the place passed by value (a kind-4 plan's overwrite of it is dropped). Always true now (the
/// result once meant "branch not ported"); kept for the callers.
pub fn send_car(w: &mut World, map: &Map, car: ObjId, dest: Pos) -> bool {
    let mut d = dest;
    go_to_world(w, map, car, &mut d);
    true
}

fn vehicle_of(d: &ObjData) -> Option<&sv::Vehicle> {
    match d {
        ObjData::Car(c) => Some(&c.base),
        ObjData::Truck(t) => Some(&t.base),
        ObjData::Tram(t) => Some(&t.base),
        _ => None,
    }
}

fn vehicle_of_mut(d: &mut ObjData) -> Option<&mut sv::Vehicle> {
    match d {
        ObjData::Car(c) => Some(&mut c.base),
        ObjData::Truck(t) => Some(&mut t.base),
        ObjData::Tram(t) => Some(&mut t.base),
        _ => None,
    }
}

/// Phase 0 of the escort (`0x746950`; the FBI leader's 0x583DC0 makes his car with [`new_fbi_car`]): the escorter's car (list `vehicle`) is created at the station when he has
/// none, then sent to the prisoner. Returns the car, `None` when it could not be done (see [`send_car`]).
pub fn escort_car(w: &mut World, map: &Map, who: ObjId, prisoner: Pos, station: Pos) -> Option<ObjId> {
    let fbi_leader = w.obj(who).class.type_id() == Some(0x14);
    match w.obj(who).child_list("vehicle").first().copied() {
        // the FBI leader's escort 0x583DC0: Fbi_new_car 0x4F73D0 at the FBI headquarters (`station` unused)
        None if fbi_leader => new_fbi_car(w, map, who, prisoner),
        None => new_police_car(w, map, who, station, prisoner),
        Some(c) => send_car(w, map, c, prisoner).then_some(c),
    }
}

#[cfg(test)]
mod new_car_tests {
    use super::*;

    /// Run 82 (Scenario 8 week 20 tick 21710): `Vehicle_place_at` has taken its stop tile (0x80) before the new car
    /// searches its destination stop, so the car's own stop is never the destination stop. Skipped without the
    /// install.
    #[test]
    fn a_new_car_does_not_pick_its_own_stop_tile() {
        let Some(dir) = std::env::var_os("GANGSTERS_DIR").or_else(|| std::env::var_os("OPENGOC_GAME_DIR")) else { return };
        let game = formats::GameDir::new(std::path::PathBuf::from(dir));
        let Ok(tables) = formats::tables::Tables::load(&game) else { return };
        let Ok(bytes) = std::fs::read(game.path("Saved Games/Week 11.011")) else { return };
        let Ok(save) = formats::save::parse(&bytes) else { return };
        let mut w = World::from_save(save, tables).after_game_load();
        let map = Map::from_game(&w.game);
        let station = crate::patrol::squad::station(&w);
        let Some(owner) = w.lists.t21 else { return };
        for (dx, dy) in [(0i16, 0i16), (1, 0), (-1, 0), (0, 1), (0, -1), (2, 2), (-2, -2), (3, 0), (0, 3), (-3, 0), (0, -3), (4, 4), (-4, 4)] {
            let target = Pos { x: station.x + dx, y: station.y + dy, ..station };
            let Some(car) = new_police_car(&mut w, &map, owner, station, target) else { return };
            let Some(v) = vehicle_of(&w.obj(car).data) else { return };
            let at = v.waypoints.first().map(|x| (x.head.pos.x, x.head.pos.y));
            assert!(at.is_some());
            assert_ne!(at, Some((v.pos.x, v.pos.y)), "the destination stop of a car sent to {target:?} is not its own tile");
        }
    }
}

#[cfg(test)]
mod go_to_map_tests {
    use super::*;

    /// The in-place view (`with_go_to_map`) shows the same map as the copied one (`go_to_map`), including a tile
    /// marked twice and a mark off the map, and leaves the map as it was.
    #[test]
    fn in_place_marks_match_the_copy_and_are_undone() {
        let mut map = Map::from_spec("size 2 2");
        for (i, t) in map.tiles.iter_mut().enumerate() {
            t.flags2c = (i as u32).wrapping_mul(0x9E37_79B9) & 0xFFFF;
        }
        map.tile_mut(3, 4).unwrap().flags2c |= 0x60;
        let before = map.clone();
        let pending = [
            TileMark { x: 1, y: 1, clear: 0, set: 0x40 },
            TileMark { x: 3, y: 4, clear: 0, set: 0x80 },
            TileMark { x: 1, y: 1, clear: 0x40, set: 0x20 },
            TileMark { x: -1, y: 0, clear: 0, set: 0x40 },
            TileMark { x: 2, y: 2, clear: 0xFFFF, set: 0 },
        ];
        for old_stop in [Pos { x: 3, y: 4, sx: 0, sy: 0 }, Pos { x: 99, y: 99, sx: 0, sy: 0 }] {
            for pend in [&pending[..], &[]] {
                let copied = go_to_map(&before, pend, old_stop).into_owned();
                let seen = with_go_to_map(&mut map, pend, old_stop, |m| m.clone());
                assert_eq!(seen, copied);
                assert_eq!(map, before);
            }
        }
    }
}
