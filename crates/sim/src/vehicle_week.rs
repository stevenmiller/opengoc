// SPDX-License-Identifier: GPL-3.0-or-later
//! The trucks' and cars' weekly (`Week_end` step 23: vtable `+0x34` on the free trucks, game list `+0x23C`, and the
//! free cars, `+0x25C`): 0x606100 (truck) / 0x5FA3D0 (car), both `Vehicle_week_reset` 0x615B90 then the facing.
//! Helper "run9_weekly", 2026-10-28. Golden: EmuWeek on `Week 25.011` (test `vehicle_week_golden.rs`).
//!
//! 0x615B90 on a truck / car (types 8–10 skip to the common tail; trams have their own weekly 0x622790):
//! 1. the vehicle ahead `+0x148` = 0; `Vehicle_slot0_release` 0x614040; `WaypointQueue_clear` on `+0x114`;
//! 2. when the stop `+0x12C` is set (x and y ≠ −1): `Pos_lane_spot` 0x607B10 on it (random draws), then by the
//!    street kind of its tile the heading `+0x4A` and the lane position (kinds 0 / 8: `dirs/2` at (0x34, 0x30);
//!    1 / 9: 0 at (0x2C, 0x30); 2 / 10: `3·dirs/4` at (0x30, 0x34); 3 / 11: `dirs/4` at (0x30, 0x2C); other kinds
//!    keep the heading and the lane spot's sub-tile); the tile's `+0x2C` loses 0x60 and gets 0x80; `+0x124` = the
//!    tile; vtable `+4` `Vehicle_set_pos` 0x615E80 on (stop tile, lane position): `+0x54` bit 0 = block type
//!    0x22..0x25, the entity position and its tile list; the part arrays `+0x1C` / `+0x20` (count `+0x18` from the
//!    sprite table, game `+0x940`) = 0xFF / 0; `+0x24` = 0;
//! 3. `Vehicle_fill_slots` 0x6145C0 (one draw when nothing is ahead); `+0x4F` = 0; one more draw: `rand() % 7 == 0`
//!    and not owned (`+0x54` bit 2) → `+0x60` bit 7 set, else cleared;
//! 4. the tail (also for types 8–10): `+0x134` / `+0x138` = 0, the speeds `+0x48` / `+0x49` / `+0x50` = template
//!    byte 4 + bit 2 of `+0x158`, `+0x140` low byte = 0, `+0x128` = −1, `+0x144` = 0x0C, `+0x158` bits 0–2 = 0,
//!    `+0x54` bit 1 = 0, `+0x4B` = 0, `+0x60` bit 6 = 0, `+0x4E` = 0 (the unsaved `+0x14C` / `+0x150` arrays and
//!    `+0x15C` position are not in the World);
//! 5. 0x606100 / 0x5FA3D0: facing `+0x0E` = (`+0x4A` + `+0x4B`) mod dirs, `+0x10` = (`+0x0E` + dirs/2) mod dirs.
//!
//! The way-point queue (run 30 B): its first way-point goes to 0x614040 (`slots::slot0_release`) before the queue is
//! cleared. Run 51 i (decompile of `Vehicle_set_pos` 0x615E80): a vehicle in a junction (`+0x128` ≥ 0, `+0x140`
//! bit 7; 30 of sds.02's chain week 52, common in played weeks) leaves it (`Junction_leave`), `+0x60` bit 6 runs
//! `Vehicle_go_to_plan` 0x617090 at the stop (a kind-2 way-point, a new stop near `+0x15C`, which
//! `Vehicle_fill_slots` then reads), and `+0x158` bit 0's park (vtable `+0x40` 0x615730 / 0x615970) finds the queue
//! empty (nothing but `+0x60` bit 6 cleared). The part arrays get the sprite type's count. The tile-flag changes
//! go to [`World::tile_marks`] (the week has no tick map); the turn bits of the slots (not saved) are taken as 0.
//! Emulator: `tests/run51i_week_cases.rs` (a played week, field by field).

use crate::behaviour::Pos;
use crate::map::Map;
use crate::police_car::TileMark;
use crate::tick::vehicle::slots::{self, SlotState};
use crate::tick::vehicle_run::{pack_158, pack_54, pack_60, unpack_158, unpack_54, unpack_60};
use crate::tick::vehicle_slots_run::{load_slots, store_slots, tile_objects, JOp, JWorld};
use crate::world::{ObjData, ObjId, Ref, World};
use formats::save::objects::vehicle::Vehicle;

/// What [`free_vehicles_week`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VehicleWeek {
    pub vehicles: u32,
    /// Vehicles with a branch that is not modelled (none left since run 51 i; kept for the callers).
    pub partial: u32,
    /// Tile-flag changes queued.
    pub marks: u32,
}

fn leave_junction_on_set_pos(
    junction: i32,
    mut flags_140: u32,
    new_tile: Option<u32>,
    mut leave: impl FnMut(i32, &mut u32),
) -> (i32, u32) {
    if junction >= 0 && flags_140 & 0x80 != 0 && new_tile.is_none_or(|f| f & 0x10 == 0) {
        leave(junction, &mut flags_140);
        (-1, flags_140)
    } else {
        (junction, flags_140)
    }
}

fn pos_of(p: &formats::save::objects::Pos) -> Pos {
    Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 }
}

fn sv_pos(p: Pos) -> formats::save::objects::Pos {
    formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 }
}

fn base_mut(d: &mut ObjData) -> Option<&mut Vehicle> {
    match d {
        ObjData::Truck(t) => Some(&mut t.base),
        ObjData::Car(c) => Some(&mut c.base),
        _ => None,
    }
}

/// The facing of 0x606100 / 0x5FA3D0 from the heading `+0x4A`, the turn `+0x4B` and the direction count.
pub fn facing(heading: u8, turn: i8, dirs: u8) -> (u8, u8) {
    let d = i32::from(dirs);
    if d == 0 {
        return (heading, heading);
    }
    let mut e = i32::from(heading) + i32::from(turn);
    while e < 0 {
        e += d;
    }
    while e >= d {
        e -= d;
    }
    let mut f0e = e as u8;
    if f0e >= dirs {
        f0e -= dirs;
    }
    let mut f10 = (dirs >> 1).wrapping_add(f0e);
    if f10 >= dirs {
        f10 -= dirs;
    }
    (f0e, f10)
}

/// The heading and lane position by the street kind of the stop tile (0x615B90 switch); other kinds keep both.
pub fn heading_by_street_kind(kind: u8, dirs: u8, heading: u8, sub: (i8, i8)) -> (u8, (i8, i8)) {
    match kind {
        0 | 8 | 1 | 9 | 2 | 10 | 3 | 11 => crate::police_car::lane_by_street_kind(kind, dirs, sub),
        _ => (heading, sub),
    }
}

/// The weekly of every free truck (list `+0x23C`) then every free car (`+0x25C`), in list order.
pub fn free_vehicles_week(w: &mut World) -> VehicleWeek {
    let mut r = VehicleWeek::default();
    // run 60 b: the base includes the tile part of the vehicles removed so far this week (`vehicle_leave::week_map`),
    // as the tick applies them before these marks; without it a mark computed over a removed vehicle's lane count
    // put that count back on the tick's map (counts no vehicle holds, walkers waiting at the kerb for ever)
    let mut map = crate::tick::vehicle_leave::week_map(w);
    let before = map.flags2c_copy();
    let ids: Vec<ObjId> = w.lists.trucks.iter().chain(w.lists.cars.iter()).copied().collect();
    for id in ids {
        if id.index() >= w.objects.len() || w.is_removed(id) {
            continue;
        }
        r.vehicles += 1;
        if !vehicle_week(w, &mut map, id) {
            r.partial += 1;
        }
    }
    // the flag changes, as marks for the tick's map
    let bw = before.blocks_w as i32 * 5;
    let bh = before.blocks_h as i32 * 5;
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(TileMark { x: x as i16, y: y as i16, clear: a.flags2c & !b.flags2c, set: b.flags2c & !a.flags2c });
                r.marks += 1;
            }
        }
    }
    r
}

/// 0x606100 / 0x5FA3D0 on one truck or car. Always true now (the result once meant "branch not modelled").
pub fn vehicle_week(w: &mut World, map: &mut Map, id: ObjId) -> bool {
    let (mut v, mut links, class, tpl_index) = match &w.obj(id).data {
        ObjData::Truck(t) => (t.base.clone(), w.obj(id).links.clone(), 0x0Cu8, 3usize),
        ObjData::Car(c) => (c.base.clone(), w.obj(id).links.clone(), 0x0D, usize::from(c.kind)),
        _ => return true,
    };
    let tpl = |k: usize| w.values.vehicle_templates.get(tpl_index * 11 + k).copied().unwrap_or(0);
    let (dirs, top) = (tpl(0), tpl(4));
    let mut f54 = unpack_54(v.b_0);
    let mut f60 = unpack_60(v.b_1);
    let mut f158 = unpack_158(v.bits_158);
    let me_state = v.f_48[7];
    // 1.
    let old_pos = pos_of(&v.base.pos);
    let mut s: SlotState = load_slots(&v, &links, map, [0; 12]);
    s.ahead = None;
    let first: Vec<_> = v.waypoints.first().map(crate::tick::vehicle_run::to_wp).into_iter().collect();
    slots::slot0_release(&s, old_pos, &first, map);
    v.waypoints.clear();
    // 2.
    let mut at = old_pos;
    if v.pos.x != -1 && v.pos.y != -1 {
        let mut stop = pos_of(&v.pos);
        crate::path::lane_spot(map, &mut w.rng, &mut stop);
        v.pos = sv_pos(stop);
        let kind = map.tile(stop.x.into(), stop.y.into()).map_or(0xFF, |t| t.street_kind);
        let (heading, (sx, sy)) = heading_by_street_kind(kind, dirs, v.f_48[2], (stop.sx, stop.sy));
        v.f_48[2] = heading;
        if let Some(mut t) = map.tile_mut(stop.x.into(), stop.y.into()) {
            t.flags2c = (t.flags2c & !0x60) | 0x80;
        }
        at = Pos { x: stop.x, y: stop.y, sx, sy };
        // vtable +4 = Vehicle_set_pos 0x615E80 (run 51 i, decompile): a vehicle standing in a junction (`+0x128` >= 0,
        // `+0x140` bit 7) whose new tile is no junction tile (none, or `+0x2C` bit 4 clear) leaves it
        // (`Junction_leave` 0x47C910 on the queue `Junction_clear_week` emptied in step 22), `+0x128` = -1
        let new_tile = map.tile(at.x.into(), at.y.into()).map(|t| t.flags2c);
        (s.junction, s.flags_140) = leave_junction_on_set_pos(s.junction, s.flags_140, new_tile, |j, flags| {
            let mut jw = JWorld { game: &mut w.game, glinks: &mut w.game_links, objects: &mut w.objects };
            jw.call(JOp::Leave, j, id, flags);
        });
        let bridge = map.block_of(at.x, at.y).is_some_and(|b| (0x22..=0x25).contains(&b.kind));
        f54 = if bridge { f54 | 1 } else { f54 & !1 };
        v.base.pos = sv_pos(at);
        w.tile_people.leave(id);
        w.tile_people.join(id, at.x, at.y);
        // `+0x60` bit 6 (sent while standing on no drive tile): `Vehicle_go_to_plan` 0x617090 at the new place,
        // with the queue just cleared (a kind-2 way-point at `at`, the stop searched near `+0x15C`)
        if f60 & 0x40 != 0 {
            go_to_plan_week(w, map, id, &mut v, at, dirs, f54, &mut f60, &mut f158);
        }
        // `+0x158` bit 0: owned (`+0x54` bit 2) vtable `+0x40` = `Vehicle_park` 0x615730, else 0x615970. Both start
        // with the first way-point (`WaypointQueue_nth(0)`): the queue is empty here (0x617090 clears bit 0 once it
        // is past its guards, and makes a way-point only after that), so the park only clears `+0x60` bit 6
        // (0x615730) or does nothing (0x615970); the tail below clears both bits anyway.
        if f158 & 1 != 0 && f54 & 4 != 0 {
            f60 &= !0x40;
        }
        // the part arrays get the sprite type's count (`+0x18` = sprite table byte `+8`; a truck saved with none
        // gets them here, run 51 i: sds.02 chain week 52, sprite 18 -> 3); without the table the count is kept
        match crate::police_car::sprite_parts(w, v.base.f_0c as u8) {
            Some(n) => {
                v.list_a = vec![0xFF; n];
                v.list_b = vec![0; n];
            }
            None => {
                v.list_a.iter_mut().for_each(|b| *b = 0xFF);
                v.list_b.iter_mut().for_each(|b| *b = 0);
            }
        }
        v.f_24 = 0;
    }
    // 3. Vehicle_fill_slots at the new position, empty queue
    s.flags_54 = f54;
    s.flags_158 = f158;
    let leave = {
        let slots_tbl = &w.game.city.slots;
        let jkind = |i: u16| slots_tbl.get(usize::from(i)).and_then(|s| s.as_ref()).map(|s| s.kind);
        let objects = &w.objects;
        let tiles = &w.tile_people;
        let mut objs = |x: i32, y: i32| tile_objects(tiles, objects, id, class, me_state, x, y);
        let queue: Vec<_> = v.waypoints.iter().map(crate::tick::vehicle_run::to_wp).collect();
        slots::fill_slots(&mut s, at, &queue, map, &jkind, &mut objs, &mut w.rng)
    };
    if let Some(j) = leave {
        let mut f = s.flags_140;
        let mut jw = JWorld { game: &mut w.game, glinks: &mut w.game_links, objects: &mut w.objects };
        jw.call(JOp::Leave, j, id, &mut f);
        s.flags_140 = f;
    }
    // the stopping gap fill_slots drew (no vehicle ahead: `rand() & 0xF` -> bits 3-6). Run 35 L: the port kept the
    // old gap (emulator: FBI car list golden, `tests/run35_fbi_cars.rs`, gap 4 -> 5)
    f54 = (f54 & !0x78) | (s.flags_54 & 0x78);
    v.f_48[7] = 0;
    let r = w.rng.next();
    f60 = if r % 7 == 0 && f54 & 4 == 0 { f60 | 0x80 } else { f60 & !0x80 };
    // 4. the tail
    let speed = top.wrapping_add(((f158 >> 2) & 1) as u8);
    v.f_48[0] = speed;
    v.f_48[1] = speed;
    v.f_48[8] = speed;
    s.flags_140 &= !0xFF;
    s.junction = -1;
    s.count = 0x0C;
    f158 &= !7;
    f54 &= !2;
    v.f_48[3] = 0;
    f60 &= !0x40;
    v.f_48[6] = 0;
    let _turns = store_slots(&mut v, &mut links, &s);
    for l in links.iter_mut().filter(|l| l.field == "+0x134" || l.field == "+0x138") {
        l.target = Ref::Null;
    }
    v.b_0 = pack_54(f54);
    v.b_1 = pack_60(f60);
    v.bits_158 = pack_158(f158);
    // 5. facing
    let (f0e, f10) = facing(v.f_48[2], v.f_48[3] as i8, dirs);
    v.base.f_0e = f0e;
    v.base.f_10 = f10;
    let o = w.obj_mut(id);
    o.links = links;
    if let Some(b) = base_mut(&mut o.data) {
        *b = v;
    }
    true
}

/// `Vehicle_go_to_plan` 0x617090 inside the weekly's `Vehicle_set_pos` (`+0x60` bit 6): [`police_car::go_to_plan`]
/// on the vehicle at `at` with its (cleared) queue, the stop `+0x12C`, the place `+0x15C` ([`World::vehicle_targets`],
/// (-1, -1) after a load) and the new tile `+0x124`; the tile marks go straight to the week map.
#[allow(clippy::too_many_arguments)]
fn go_to_plan_week(w: &mut World, map: &mut Map, id: ObjId, v: &mut Vehicle, at: Pos, dirs: u8, f54: u32, f60: &mut u32, f158: &mut u32) {
    let target = w.vehicle_targets.get(&id).copied().unwrap_or(crate::path::NONE);
    let mut g = crate::police_car::GoToVehicle {
        at,
        heading: v.f_48[2],
        dirs,
        tile: map.tile(at.x.into(), at.y.into()),
        f54,
        f60: *f60,
        f158: *f158,
        plan: v.drive_plan.as_ref().map(|p| p.kind),
        stop: pos_of(&v.pos),
        target,
        state_4f: v.f_48[7],
        queue: v.waypoints.iter().map(crate::tick::vehicle_run::to_wp).collect(),
    };
    let had_plan = g.plan.is_some();
    let marks = crate::police_car::go_to_plan(map, &mut w.rng, &mut g);
    let crate::police_car::GoToVehicle { f60: n60, f158: n158, plan, stop, state_4f, queue, target: t, .. } = g;
    *f60 = n60;
    *f158 = n158;
    for k in &marks {
        if let Some(mut t) = map.tile_mut(k.x.into(), k.y.into()) {
            t.flags2c = (t.flags2c & !k.clear) | k.set;
        }
    }
    if marks.is_empty() {
        return;
    }
    if t == crate::path::NONE {
        w.vehicle_targets.remove(&id);
    }
    use formats::save::objects::vehicle as sv;
    v.waypoints = queue
        .iter()
        .map(|q| sv::Waypoint {
            head: sv::WaypointHead { pos: sv_pos(q.pos), kind: q.kind, f_0a: q.dx as u8, f_0b: q.dy as u8, f_0c: 0 },
            f_08: if q.kind <= 2 { Some([q.b8, q.b9]) } else { None },
        })
        .collect();
    v.pos = sv_pos(stop);
    v.f_48[7] = state_4f;
    if !had_plan && plan.is_some() {
        v.drive_plan = Some(sv::DrivePlan { kind: 0, data: None });
    }
}

/// What [`pool_cars_week`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PoolCarsWeek {
    /// Cars placed, given the weekly and deleted.
    pub cars: u32,
    /// Cars on which a branch that is not modelled applied (see [`vehicle_week`]).
    pub partial: u32,
}

/// The car-pool loop of the police weekly (0x56D679, pool `+0xD8`, `at` = the station `+0xEE8`) and of the FBI
/// weekly `Fbi_week` 0x4F4340 (pool `+0x118`, `at` = the headquarters `+0x158`; helper run10_fbi), on every car of
/// `cars` in list order:
/// 1. vtable `+0x3C`: `Car0D_place_at` 0x5FA380 = `Vehicle_place_at` 0x614E10(at) + the facing (a base vehicle of
///    `Fbi_new_car`, [`World::bare_vehicles`], has 0x614E10 itself): the old stop tile `+0x12C` loses 0xE0;
///    `Vehicle_find_stop` 0x6161E0(at, avenue stop) (the spiral: 0 or 2 draws) → `+0x12C`; heading / lane by the
///    stop tile's street kind (other kinds keep both); the tile `|= 0x80`; `+0x4F` = 0, `+0x128` = −1, `+0x140` low
///    byte = 0, `+0x144` = 0x0C, `+0x158 &= ~7`, `+0x60` bit 6 cleared, **bit 7 = `rand() & 1`** (one draw);
/// 2. vtable `+0x34`: the vehicle weekly ([`vehicle_week`]: lane spot, fill slots, `rand() % 7`);
/// 3. the passenger list `+0x28` freed (nodes only), vtable `+8` 0x618CD0 (off the map, slot 0 released, the stop
///    tile `+0x12C` loses 0xE0) and the node unlinked: the car is removed from the World.
/// The FBI weekly first calls its civilian part's vtable `+4` (`Civilian_set_pos` 0x5D1E50) with the headquarters
/// (no draws; the street-kind byte `+0x6C` and the entity position: not modelled). Not modelled: the slot counters
/// 0x614400 of the removal (a car with way-points walks them first since run 30 B, [`place_pool_car`]).
/// Emulator golden (run 35 L, `tests/run35_fbi_cars.rs`): the FBI list with an arrest team's truck: draws, seed,
/// position, stop, heading, drive state, the stopping gap, `+0x128` / `+0x140` / `+0x144`, the list emptied. The
/// police pool `+0xD8` runs the same code (its own emulator golden: run 35 L2, `tests/run35_police_cars.rs`).
pub fn pool_cars_week(w: &mut World, cars: &[ObjId], at: Pos) -> PoolCarsWeek {
    let mut r = PoolCarsWeek::default();
    if cars.is_empty() {
        return r;
    }
    // run 60 b: the base includes the tile part of the vehicles removed so far this week (`vehicle_leave::week_map`),
    // as the tick applies them before these marks; without it a mark computed over a removed vehicle's lane count
    // put that count back on the tick's map (counts no vehicle holds, walkers waiting at the kerb for ever)
    let mut map = crate::tick::vehicle_leave::week_map(w);
    let before = map.flags2c_copy();
    for &id in cars {
        if id.index() >= w.objects.len() || w.is_removed(id) {
            continue;
        }
        r.cars += 1;
        let mut full = place_pool_car(w, &mut map, id, at);
        full &= vehicle_week(w, &mut map, id);
        if !full {
            r.partial += 1;
        }
        // 0x618CD0: the stop tile loses 0xE0, then the object goes.
        if let Some(v) = base_mut(&mut w.obj_mut(id).data) {
            let stop = pos_of(&v.pos);
            if let Some(mut t) = map.tile_mut(stop.x.into(), stop.y.into()) {
                t.flags2c &= !0xE0;
            }
        }
        w.tile_people.leave(id);
        w.bare_vehicles.remove(&id);
        // vtable +8 0x618CD0: retired into game list +0x24, deleted by World_cleanup_week (run 15 vehicle15, was
        // `remove_object`)
        crate::vehicle_retire::retire_vehicle(w, id, true);
    }
    let bw = before.blocks_w as i32 * 5;
    let bh = before.blocks_h as i32 * 5;
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(TileMark { x: x as i16, y: y as i16, clear: a.flags2c & !b.flags2c, set: b.flags2c & !a.flags2c });
            }
        }
    }
    r
}

/// `Vehicle_place_at` 0x614E10(at) on an existing car or truck (see [`pool_cars_week`] step 1). `Vehicle_find_stop`
/// walks the car's own way-point queue `+0x114` first (run 30 B): a stop found along it cuts the queue after that
/// way-point, which then ends at the stop (`+9` = 0), as [`crate::vehicle_route::find_stop`]; the cut queue is what
/// the vehicle weekly's 0x614040 reads next. Always true (kept for the callers' `partial` counts).
pub(crate) fn place_pool_car(w: &mut World, map: &mut Map, id: ObjId, at: Pos) -> bool {
    let (mut v, tpl_index) = match &w.obj(id).data {
        ObjData::Truck(t) => (t.base.clone(), 3usize),
        ObjData::Car(c) => (c.base.clone(), usize::from(c.kind)),
        _ => return true,
    };
    let dirs = w.values.vehicle_templates.get(tpl_index * 11).copied().unwrap_or(0);
    let old = pos_of(&v.pos);
    if let Some(mut t) = map.tile_mut(old.x.into(), old.y.into()) {
        t.flags2c &= !0xE0;
    }
    let me = pos_of(&v.base.pos);
    let stop = {
        let sv = crate::vehicle_route::StopVehicle {
            pos: me,
            heading: v.f_48[2],
            dirs,
            tile: map.tile(me.x.into(), me.y.into()),
            flags158: unpack_158(v.bits_158),
        };
        let mut q: Vec<_> = v.waypoints.iter().map(crate::tick::vehicle_run::to_wp).collect();
        let trace = std::env::var_os("WF_TRACE_VEHICLE").is_some();
        if trace { eprintln!("VEHICLE_STOP pre id={:?} at={at:?} pos={:?} old={old:?} flags158={:#X} q={q:?}", w.obj(id).game_id, me, unpack_158(v.bits_158)); }
        let r = crate::vehicle_route::find_stop(map, &mut w.rng, &mut q, &sv, at, true);
        if trace { eprintln!("VEHICLE_STOP post id={:?} stop={:?} route={} q={q:?}", w.obj(id).game_id, r.pos, r.along_route); }
        if r.along_route {
            // the cut: the queue ends with the way-point the stop was found on, now ending at the stop
            v.waypoints.truncate(q.len());
            if let (Some(last), Some(cut)) = (v.waypoints.last_mut(), q.last()) {
                last.head.pos = sv_pos(cut.pos);
                if let Some(b) = last.f_08.as_mut() {
                    b[1] = cut.b9;
                }
            }
        }
        r.pos
    };
    v.pos = sv_pos(stop);
    let kind = map.tile(stop.x.into(), stop.y.into()).map_or(0xFF, |t| t.street_kind);
    let (heading, sub) = match kind {
        0..=3 | 8..=11 => {
            let (h, s) = crate::police_car::lane_by_street_kind(kind, dirs, (stop.sx, stop.sy));
            (h, s)
        }
        _ => (v.f_48[2], (stop.sx, stop.sy)),
    };
    v.f_48[2] = heading;
    if let Some(mut t) = map.tile_mut(stop.x.into(), stop.y.into()) {
        t.flags2c |= 0x80;
    }
    // `+0x80` = game `+0x16F4`++ (a new object id, as `lt_week_start::place_vehicles`; run 35 M3: the saved ids of the
    // gang cars after `Week_end` in the emulated original, tests/run35_week_fields.rs)
    v.f_64.0[7] = w.game.city.g_16f4;
    w.game.city.g_16f4 = w.game.city.g_16f4.wrapping_add(1);
    let placed = Pos { x: stop.x, y: stop.y, sx: sub.0, sy: sub.1 };
    // `Car0D_place_at` reaches `Vehicle_set_pos` before its tail clears `+0x128` / `+0x140`.
    // Preserve that call's `Junction_leave`: doing the reset first loses the queued vehicle and leaves its lane masks claimed.
    let links = w.obj(id).links.clone();
    let s = load_slots(&v, &links, map, [0; 12]);
    let new_tile = map.tile(placed.x.into(), placed.y.into()).map(|t| t.flags2c);
    let _ = leave_junction_on_set_pos(s.junction, s.flags_140, new_tile, |j, flags| {
        let mut jw = JWorld { game: &mut w.game, glinks: &mut w.game_links, objects: &mut w.objects };
        jw.call(JOp::Leave, j, id, flags);
    });
    let mut f54 = unpack_54(v.b_0);
    let bridge = map.block_of(placed.x, placed.y).is_some_and(|b| (0x22..=0x25).contains(&b.kind));
    f54 = if bridge { f54 | 1 } else { f54 & !1 };
    v.b_0 = pack_54(f54);
    v.base.pos = sv_pos(placed);
    w.tile_people.leave(id);
    w.tile_people.join(id, placed.x, placed.y);
    v.f_48[7] = 0;
    // `+0x49` = `+0x50` = 4, then `Vehicle_set_axis` 0x613680 on the new heading (decomp 0x614E10; run 35 M3: the
    // saved axis words `+0x64..+0x78` of the gang cars after `Week_end`, tests/run35_week_fields.rs)
    v.f_48[1] = 4;
    let tb = |k: usize| w.values.vehicle_templates.get(tpl_index * 11 + k).copied().unwrap_or(0);
    let mut m = crate::tick::vehicle_move::Mover {
        heading: v.f_48[2],
        facing_off: 0,
        current: 4,
        effective: 4,
        flags_54: 0,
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
        top: [tb(4), tb(5)],
        shift: tb(7),
        queue: vec![],
    };
    m.set_axis(&crate::trig::Tables::build().tan);
    for (i, x) in [m.axis_x, m.axis_y, m.dir_x, m.dir_y, m.acc, m.minor].iter().enumerate() {
        v.f_64.0[i] = *x as u32;
    }
    v.f_48[8] = m.effective;
    v.f_128 = u32::MAX;
    v.bits_140 = 0;
    v.f_144 = 0x0C;
    v.bits_158 = pack_158(unpack_158(v.bits_158) & !7);
    let mut f60 = unpack_60(v.b_1) & !0x40;
    f60 = (f60 & !0x80) | (((w.rng.next() & 1) as u32) << 7);
    v.b_1 = pack_60(f60);
    if let Some(b) = base_mut(&mut w.obj_mut(id).data) {
        *b = v;
    }
    // the new id is what references to the car save from now on
    w.sync_game_id(id);
    true
}

#[cfg(test)]
mod tests {
    use super::leave_junction_on_set_pos;

    #[test]
    fn set_pos_calls_leave_before_clearing_an_active_junction() {
        let mut calls = Vec::new();
        let (junction, flags) = leave_junction_on_set_pos(3, 0xC0, Some(0), |j, f| {
            calls.push(j);
            *f &= !0x40;
        });
        assert_eq!(calls, vec![3]);
        assert_eq!(junction, -1);
        assert_eq!(flags, 0x80);

        let (junction, _) = leave_junction_on_set_pos(3, 0x80, Some(0x10), |j, _| calls.push(j));
        assert_eq!(junction, 3);
        let (junction, _) = leave_junction_on_set_pos(-1, 0x80, Some(0), |j, _| calls.push(j));
        assert_eq!(junction, -1);
        assert_eq!(calls, vec![3]);
    }
}
