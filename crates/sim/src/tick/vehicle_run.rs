// SPDX-License-Identifier: GPL-3.0-or-later
//! The drive of trucks, cars and trams in [`super::run::run_tick`]: `Vehicle_tick` 0x611300 ([`super::vehicle`],
//! the open-road form) and the way-point branch of `Vehicle_move` 0x6121F0 ([`super::vehicle_move`]) on the saved
//! vehicle fields (load 0x610430: the packed bytes of `+0x54`, `+0x60`, `+0x158` are unpacked and packed back).
//!
//! The tile slots `+0x84..` and the junction queues: [`super::vehicle_slots_run`].
//!
//! Also here (run 51 a: the old "not modelled" list was stale): the drive-plan branch of `Vehicle_move` for plan
//! kinds 0 / 4 (`plan_step`; kinds 2 / 3 are written by no code, a counted stub), kind-2 way-points
//! ([`super::vehicle_stop`]) and the tram's own tick 0x621020 ([`super::tram`]).

use super::run::{TickState, VehicleAnims};
use super::vehicle::{tick_road, OpenRoad, SpriteFrames, Template, VehicleCore, WaypointHead};
use super::vehicle_slots_run::{self as vs, JWorld};
use super::vehicle_move::{move_waypoints, MoveCb, MoveEnd, Mover};
use crate::map::{kind, Map};
use crate::rng::GameRng;
use crate::vehicle_route::{self, DestVehicle, RoadMap};
use formats::save::game::GameState;
use crate::behaviour::Pos;
use crate::path::Waypoint;
use crate::world::{Class, ObjData, ObjId, World};
use formats::save::objects::vehicle::{self as sv, Vehicle};

impl SpriteFrames for VehicleAnims {
    /// The part table always has the entry with the shipped sprites (run 51 g probe over 496 saves, shipped and
    /// kept: every saved vehicle's door list `+0x1C` is as long as its sprite type's part count, its facing within
    /// the part's directions); the animation fallback is for tests without the sprite file.
    fn part_frames(&self, sprite: i16, part: usize, facing: u8) -> u8 {
        // the part table (type `+0xC` -> part `*8 + 4` -> direction `*8 + 2`); the old stand-in without it
        if let Some(d) = self.parts.get(sprite as usize).and_then(|p| p.get(part)).and_then(|p| p.get(usize::from(facing))) {
            return d.2;
        }
        self.frames(sprite as u16, part as u8, facing)
    }
    fn anim_frames(&self, sprite: i16, anim: usize, facing: u8) -> u8 {
        self.frames(sprite as u16, anim as u8, facing)
    }
}

/// `+0x54` from its saved byte (0x610430): bit 0 ← 7, 1 ← 6, 2 ← 5, 3–6 ← 1–4, 7 ← 0.
pub fn unpack_54(b: u8) -> u32 {
    let b = u32::from(b);
    (b >> 7) & 1 | ((b >> 6) & 1) << 1 | ((b >> 5) & 1) << 2 | ((b >> 1) & 0xF) << 3 | (b & 1) << 7
}
pub fn pack_54(v: u32) -> u8 {
    ((v & 1) << 7 | ((v >> 1) & 1) << 6 | ((v >> 2) & 1) << 5 | ((v >> 3) & 0xF) << 1 | (v >> 7) & 1) as u8
}
/// `+0x60`: bits 0–5 ← 2–7, 6 ← 1, 7 ← 0.
pub fn unpack_60(b: u8) -> u32 {
    let b = u32::from(b);
    (b >> 2) & 0x3F | ((b >> 1) & 1) << 6 | (b & 1) << 7
}
pub fn pack_60(v: u32) -> u8 {
    ((v & 0x3F) << 2 | ((v >> 6) & 1) << 1 | (v >> 7) & 1) as u8
}
/// `+0x158`: bit 0 ← 7, 1 ← 6, 2 ← 5, 3–4 ← 3–4, 5–6 ← 1–2, 7 ← 0.
pub fn unpack_158(b: u8) -> u32 {
    let b = u32::from(b);
    (b >> 7) & 1 | ((b >> 6) & 1) << 1 | ((b >> 5) & 1) << 2 | (b & 0x18) | ((b >> 1) & 3) << 5 | (b & 1) << 7
}
pub fn pack_158(v: u32) -> u8 {
    ((v & 1) << 7 | ((v >> 1) & 1) << 6 | ((v >> 2) & 1) << 5 | (v & 0x18) | ((v >> 5) & 3) << 1 | (v >> 7) & 1) as u8
}

pub(crate) fn vehicle_mut(d: &mut ObjData) -> Option<&mut Vehicle> {
    match d {
        ObjData::Tram(b) => Some(&mut b.base),
        ObjData::Truck(b) => Some(&mut b.base),
        ObjData::Car(b) => Some(&mut b.base),
        _ => None,
    }
}

pub fn to_wp(w: &sv::Waypoint) -> Waypoint {
    let h = &w.head;
    let [b8, b9] = w.f_08.unwrap_or([0, 0]);
    Waypoint { kind: h.kind, pos: Pos { x: h.pos.x, y: h.pos.y, sx: h.pos.f_4 as i8, sy: h.pos.f_5 as i8 }, b8, b9, dx: h.f_0a as i8, dy: h.f_0b as i8 }
}

/// `+0x54` after `Vehicle_set_pos` 0x615E80 (vtable `+4`) moved a vehicle of type `kind` onto a tile of block type
/// `block`: bit 0 (top speed = template byte 5) = the block type is 0x22..0x25 (as vehicle_week.rs). A tram (type 8)
/// is placed by `Entity_set_pos` 0x7125C0 and returns at 0x615F07 before that test, so its bit stays as it was
/// (docs/tick-compare.md B: field compare of 24,000 ticks, the trams' saved bit).
pub(crate) fn set_pos_flags_54(kind: u8, flags_54: u32, block: Option<u32>) -> u32 {
    if kind == 8 {
        return flags_54;
    }
    let fast = block.is_some_and(|b| (0x22..=0x25).contains(&b));
    if fast { flags_54 | 1 } else { flags_54 & !1 }
}

/// The model template (`+0x120`) of a truck / car / tram: trucks game `+0x2507` (model 3), cars `+0x24E6 + 11 ×
/// kind`, trams `+0x2512` (model 4).
fn template(w: &World, data: &ObjData) -> Template {
    let model = match data {
        ObjData::Car(c) => usize::from(c.kind),
        ObjData::Truck(_) => 3,
        _ => 4,
    };
    let t = &w.values.vehicle_templates;
    let mut b = [0u8; 11];
    if let Some(s) = t.get(model * 11..model * 11 + 11) {
        b.copy_from_slice(s);
    }
    Template(b)
}

/// The top of `Vehicle_set_pos` 0x615E80 (vtable `+4`, at each tile change of `Vehicle_move`, before its park and plan
/// calls): a vehicle that holds a junction claim (`+0x128` set, `+0x140` bit 7 = granted) and is placed on a tile that
/// is no junction tile (or none) leaves the junction (`Junction_leave` 0x47C910, `+0x128` = -1), whatever `Vehicle_fill_slots`
/// finds later. Not for the classes 9 / 10. Run 82 (Scenario 6 week 19 tick 18708, a police car turning on a street
/// tile with a granted claim: `Vehicle_fill_slots` saw slot 0 on no junction tile and so left the claim in place).
#[allow(clippy::too_many_arguments)]
fn set_pos_leave_junction(
    s: &mut super::vehicle::slots::SlotState,
    map: &crate::map::Map,
    game: &mut formats::save::game::GameState,
    glinks: &mut crate::world::GameLinks,
    objects: &mut crate::world::ObjectStore,
    id: ObjId,
    p: crate::behaviour::Pos,
    me_class: u8,
) {
    if me_class == 9 || me_class == 10 || s.junction < 0 || s.flags_140 & 0x80 == 0 {
        return;
    }
    if map.tile(i32::from(p.x), i32::from(p.y)).is_some_and(|t| t.flags2c & crate::map::flag2c::JUNCTION != 0) {
        return;
    }
    let mut f = s.flags_140;
    let mut jw = JWorld { game, glinks, objects };
    jw.call(vs::JOp::Leave, s.junction, id, &mut f);
    s.flags_140 = f;
    s.junction = -1;
}

/// One truck / car / tram: `Vehicle_tick` (step 10 with the tile slots and junctions: [`vs::step10`]) and the
/// way-point drive (tile changes: [`vs::on_tile_change`]). Random numbers: the stride draw of `Vehicle_tick`, per
/// tile change one in `Vehicle_fill_slots` when no vehicle is ahead and `rand() & 0x3F` for an ownerless vehicle
/// that is no tram. The vehicle's record is taken out of `w.objects` while it drives.
pub fn drive(w: &mut World, st: &mut TickState, id: ObjId) {
    let mut cx = DriveCtx {
        speed: st.clock.speed,
        maneuvers: &st.maneuvers,
        tan: &st.tan,
        map: &mut st.map,
        stubs: &mut st.stubs,
        slot_turns: &mut st.slot_turns,
        vehicle_anims: &st.vehicle_anims,
        ghost: st.lod.drive_mode,
        far_river: st.lod.far_river(),
    };
    drive_with(w, &mut cx, id);
}

/// Run 69 f: a walk over the vehicles `ids` is at `ids[k]`: asks the CPU for the memory [`drive_with`] reads of
/// the next ones, in stages, each reading what the one before fetched (as `people::prefetch_people`): the object
/// of `ids[k + 3]`; the data box and links of `ids[k + 2]`; the slot tiles (their own allocation) and the
/// `+0x64` words of `ids[k + 1]` and the map tiles of its first two slots. Only a hint: changes nothing.
pub fn prefetch_vehicles(w: &World, map: &Map, ids: &[ObjId], k: usize) {
    use crate::tick::people::prefetch;
    let obj = |j: usize| ids.get(j).and_then(|id| w.objects.get(id.index()));
    let lines = |p: *const u8, n: usize| (0..n).step_by(64).for_each(|o| prefetch(p.wrapping_add(o)));
    if let Some(o) = obj(k + 3) {
        lines((o as *const crate::world::Object).cast(), std::mem::size_of_val(o));
    }
    if let Some(o) = obj(k + 2) {
        fn span<T>(b: &T) -> (*const u8, usize) {
            ((b as *const T).cast(), std::mem::size_of::<T>())
        }
        let (p, n) = match &o.data {
            ObjData::Car(b) => span(&**b),
            ObjData::Truck(b) => span(&**b),
            ObjData::Tram(b) => span(&**b),
            _ => (std::ptr::null(), 0),
        };
        lines(p, n);
        lines(o.links.as_ptr().cast(), std::mem::size_of_val(o.links.as_slice()));
    }
    if let Some(v) = obj(k + 1).and_then(|o| o.data.vehicle()) {
        prefetch(v.tiles.0.as_ptr());
        prefetch(v.f_64.0.as_ptr());
        for t in v.tiles.0.iter().take(2) {
            map.prefetch_tile(i32::from(t.x), i32::from(t.y));
        }
    }
}

/// The parts of the [`TickState`] the drive of one vehicle uses, so that code without the tick state (the export
/// step in the people tick: [`DriveKit`]) can drive a vehicle too.
pub struct DriveCtx<'a> {
    /// The game speed (`TickState::clock.speed`).
    pub speed: u8,
    pub maneuvers: &'a super::vehicle_move::Maneuvers,
    pub tan: &'a [i32; 33],
    pub map: &'a mut Map,
    pub stubs: &'a mut super::people::Stubs,
    /// `TickState::slot_turns`.
    pub slot_turns: &'a mut crate::world::IdMap<[u8; 12]>,
    pub vehicle_anims: &'a VehicleAnims,
    /// Run 82 s: the Fan large city's far drive ([`super::lod::Ghost`]; `Off` everywhere else).
    pub ghost: super::lod::Ghost,
    /// Run 82 u: a far vehicle's new cruise from outside the river rows stays out of them
    /// ([`super::lod::LodSwitches::river`]; Fan large city only).
    pub far_river: bool,
}

/// The tick state's drive parts that the people tick has no access to (`TickData` holds the map only), lent to the
/// World (`World::drive_kit`) while the people run: `tick::run` puts them there around the people pass and takes
/// them back after. The export step (`goods_delivery::export_unload`) drives the other delivery vehicles with them.
#[derive(Debug, Clone)]
pub struct DriveKit {
    pub maneuvers: std::sync::Arc<super::vehicle_move::Maneuvers>,
    pub tan: [i32; 33],
    pub slot_turns: crate::world::IdMap<[u8; 12]>,
}

/// [`drive`] with its parts given one by one.
pub fn drive_with(w: &mut World, cx: &mut DriveCtx, id: ObjId) {
    let class = w.obj(id).class;
    if !matches!(class, Class::Truck | Class::Car | Class::Tram) {
        return;
    }
    let t = template(w, &w.obj(id).data);
    let Some(ent) = w.objects[id.index()].data.entity() else { return };
    // the stand-in record (the vehicle's entity) reuses one box (run 63 b: no allocation per vehicle)
    let stand_in = match w.drive_spare.plain.take() {
        Some(mut bx) => {
            (*bx).clone_from(ent);
            bx
        }
        None => Box::new(ent.clone()),
    };
    let mut data = std::mem::replace(&mut w.objects[id.index()].data, ObjData::Plain(stand_in));
    if let Some(v) = vehicle_mut(&mut data) {
        drive_vehicle(w, cx, id, v, t);
    }
    if let ObjData::Plain(bx) = std::mem::replace(&mut w.obj_mut(id).data, data) {
        w.drive_spare.plain = Some(bx);
    }
}

/// [`World::drive_spare`] (run 63 b): buffers [`drive_with`] reuses between vehicles (the stand-in record, the
/// mover's way-points, the saved way-points). Only allocations: their contents are always written before use. Not
/// saved; a clone starts empty.
#[derive(Default)]
pub struct DriveSpare {
    plain: Option<Box<formats::save::objects::Entity>>,
    mover: Vec<Waypoint>,
    saved: Vec<sv::Waypoint>,
    /// Run 65 a: `VehicleCore::parts` (the vehicle's part list, built for every vehicle every tick).
    parts: Vec<(u8, u8)>,
}

impl Clone for DriveSpare {
    fn clone(&self) -> Self {
        DriveSpare::default()
    }
}

impl std::fmt::Debug for DriveSpare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("..")
    }
}

// The generated pass returns to the lane at the far edge of the taken
// tile. A braking car can reach the near edge exactly, while step10 is
// still waiting for the lane. Do not queue a pass into that traffic.
fn can_pass(flags: u32, lane: u32, scripts: &super::vehicle_move::Maneuvers) -> bool {
    flags & crate::map::flag2c::TAKEN != 0 && (flags & lane & 0xF == 0 || !scripts.generated_v2())
}

#[test]
fn generated_pass_needs_a_free_lane_at_the_edge() {
    use super::vehicle_move::Maneuvers;
    let scripts = Maneuvers::from_description(&formats::actor_desc::maneuvers_v2());
    let taken = crate::map::flag2c::TAKEN;
    for lane in 1..16 {
        for traffic in 0..16 {
            assert_eq!(can_pass(taken | traffic, lane, &scripts), lane & traffic == 0);
            assert!(!can_pass(traffic, lane, &scripts));
            assert!(can_pass(taken | traffic, lane, &Maneuvers::default()));
        }
    }
}

// A car already crossing the kerb tile goes first. Break ties between
// two departures by object id so neither can hold the other forever.
fn yield_on_exit(lanes: u32, id: ObjId, peer_lanes: u32, peer: ObjId, also_leaving: bool) -> bool {
    lanes & peer_lanes & 0xF != 0 && (!also_leaving || peer.0 < id.0)
}

fn waiting_to_pull_out(v: &Vehicle) -> bool {
    v.f_5e != 0 && v.waypoints.first().is_some_and(|w| w.head.kind == 1 && matches!(w.f_08, Some([3 | 9, 0])))
}

#[test]
fn departures_yield_to_through_traffic_and_one_another() {
    for a in 1..16 {
        for b in 1..16 {
            let conflict = a & b != 0;
            assert_eq!(yield_on_exit(a, ObjId(1), b, ObjId(2), false), conflict);
            assert_eq!(yield_on_exit(a, ObjId(2), b, ObjId(1), true), conflict);
            assert!(!yield_on_exit(b, ObjId(1), a, ObjId(2), true));
        }
    }
}

// The last diagonal of our pass can finish and enter the following
// tile in one stride. The normal edge test uses the diagonal's major
// axis, which can be across the street. Limit travel along the road.
fn pass_stride(d: i32, p: Pos, dx: i8, dy: i8) -> i32 {
    let remaining = match (dx, dy) {
        (1, 0) => 95 - i32::from(p.sx),
        (-1, 0) => i32::from(p.sx),
        (0, 1) => 95 - i32::from(p.sy),
        (0, -1) => i32::from(p.sy),
        _ => return d,
    };
    d.min(remaining.max(0))
}

#[test]
fn generated_pass_cannot_overshoot_a_blocked_exit() {
    for offset in 0..=95 {
        for d in 1..=12 {
            let p = Pos { x: 1, y: 1, sx: offset, sy: 95 - offset };
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let room = if dx == 1 || dy == -1 { 95 - offset } else { offset };
                assert_eq!(pass_stride(d, p, dx, dy), d.min(i32::from(room)));
            }
        }
    }
}

fn drive_vehicle(w: &mut World, st: &mut DriveCtx, id: ObjId, v: &mut Vehicle, t: Template) {
    let speed = st.speed;
    let scripts = st.maneuvers;
    let tan = *st.tan;
    let map = &mut *st.map;
    let stubs = &mut *st.stubs;
    let World { rng, objects, game, game_links, tile_people, riders_out, vehicle_targets, tile_marks, drive_spare, .. } = w;
    let mut s = vs::load_slots(v, &objects[id.index()].links, map, st.slot_turns.get(&id).copied().unwrap_or([0; 12]));
    // run 82 s (Fan large city, `lod::Ghost`): a ghost gives up its tile slots (as `leave_world` without the
    // destination marks); a woken one takes them at its position (as at a tile change)
    let ghost = st.ghost == super::lod::Ghost::Drive;
    if st.ghost != super::lod::Ghost::Off {
        let e = &v.base;
        let at = Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 };
        let q: Vec<Waypoint> = v.waypoints.iter().map(to_wp).collect();
        if ghost {
            if s.slots[0].x != super::vehicle::slots::NO_SLOT {
                super::vehicle::slots::slot0_release(&s, at, &q, map);
                super::vehicle::slots::count_slots(&s, map, false);
                s.slots = Default::default();
                s.count = 0;
                s.ahead = None;
            }
        } else if s.slots[0].x == super::vehicle::slots::NO_SLOT {
            let mut jw = JWorld { game: &mut *game, glinks: &mut *game_links, objects: &mut *objects };
            vs::refill(&mut s, at, &q, map, tile_people, &mut jw, rng, id, e.kind, v.f_48[7]);
        }
    }
    if !ghost && waiting_to_pull_out(v) && scripts.generated_v2() {
        let sl = s.slots[0];
        let p = &v.base.pos;
        if sl.tile && (sl.x, sl.y) == (p.x as u16, p.y as u16) {
            // Slot zero is a bit mask. When through traffic leaves it
            // clears the shared bits, so reclaim them before merging.
            if let Some(mut tile) = map.tile_mut(p.x.into(), p.y.into()) {
                tile.flags2c |= sl.lanes();
            }
            for &peer in tile_people.at(p.x, p.y) {
                let Some(other) = objects[peer.index()].data.vehicle() else { continue };
                let slot = &other.tiles.0[0];
                if (slot.x.0, slot.y.0) == (sl.x, sl.y) && other.f_48[7] != 0
                    && yield_on_exit(sl.lanes(), id, vs::unpack_slot_bits(slot.bits), peer, waiting_to_pull_out(other))
                {
                    v.f_5e = v.f_5e.max(speed.saturating_add(1));
                    break;
                }
            }
        }
    }
    let ahead_target = if ghost { None } else { s.ahead.and_then(|a| objects.get(a as usize)).and_then(|o| o.data.vehicle()).map(|x| x.f_48[0]) };
    let e = &mut v.base;
    let mut core = VehicleCore {
        kind: e.kind,
        sprite: e.f_0c as i16,
        facing: e.f_0e,
        sub_x: e.pos.f_4 as i8,
        sub_y: e.pos.f_5 as i8,
        target: v.f_48[0],
        current: v.f_48[1],
        effective: v.f_48[8],
        state_4f: v.f_48[7],
        flags_54: unpack_54(v.b_0),
        flags_60: unpack_60(v.b_1),
        flags_158: unpack_158(v.bits_158),
        axis_x: v.f_64.0[0] as i32,
        axis_y: v.f_64.0[1] as i32,
        dir_x: v.f_64.0[2] as i32,
        dir_y: v.f_64.0[3] as i32,
        parts: {
            let mut q = std::mem::take(&mut drive_spare.parts);
            q.clear();
            q.extend(v.list_a.iter().copied().zip(v.list_b.iter().copied()));
            q
        },
        effects: [vec![], vec![]],
        has_drive_plan: v.drive_plan.is_some(),
    };
    let mut head = v.waypoints.first().map(|w| WaypointHead { kind: w.head.kind, b8: w.f_08.map_or(0, |b| b[0]) });
    let tile_flags = map.tile(e.pos.x.into(), e.pos.y.into()).map(|t| t.flags2c);
    let at = (e.pos.x, e.pos.y);
    let n_wps = v.waypoints.len();
    let r = {
        let mut jw = JWorld { game: &mut *game, glinks: &mut *game_links, objects: &mut *objects };
        let (map, wps, s) = (&*map, &mut v.waypoints, &mut s);
        tick_road(&mut core, &t, st.vehicle_anims, speed, ahead_target, head.as_mut(), tile_flags, rng, |c, d, b, top| {
            if ghost {
                return super::vehicle::Ahead::Open;
            }
            vs::step10(c, d, b, top, ahead_target, s, map, at, wps, &mut jw, id)
        })
    };
    // a way-point pushed by step 10 is a kind-1 one in front of a kind-0 one: the head's byte +8 is unchanged
    let pushed = v.waypoints.len() != n_wps;
    if let (Some(h), Some(w0), false) = (head, v.waypoints.first_mut(), pushed) {
        if let Some(b) = w0.f_08.as_mut() {
            b[0] = h.b8;
        }
    }
    s.flags_54 = core.flags_54;
    let mut m = Mover {
        heading: v.f_48[2],
        facing_off: v.f_48[3] as i8,
        current: core.current,
        effective: core.effective,
        flags_54: core.flags_54,
        flags_158: core.flags_158,
        wait: v.f_5e,
        maneuver: v.f_58 as u16,
        step: v.f_5a as u16,
        item: v.f_5c as u16,
        axis_x: core.axis_x,
        axis_y: core.axis_y,
        dir_x: core.dir_x,
        dir_y: core.dir_y,
        acc: v.f_64.0[4] as i32,
        minor: v.f_64.0[5] as i32,
        rest: v.f_64.0[6] as i32,
        dirs: t.0[0],
        top: [t.0[4], t.0[5]],
        shift: t.0[7],
        queue: {
            let mut q = std::mem::take(&mut drive_spare.mover);
            q.clear();
            q.extend(v.waypoints.iter().map(to_wp));
            q
        },
    };
    let mut pos = Pos { x: e.pos.x, y: e.pos.y, sx: core.sub_x, sy: core.sub_y };
    if let OpenRoad::Move(d) = r {
        if core.state_4f == 1 {
            core.state_4f = 4;
        }
        let ownerless = m.flags_54 & 4 == 0 && core.kind != 8;
        let mut n0 = m.queue.len();
        // kind-1 way-points Vehicle_move put in front (edge check) that are still there
        let mut fresh = 0usize;
        let mut planned = false;
        // the deferred park replaced the queue (its +0xC words are gone, as after a plan step)
        let mut requeued = false;
        let mut dest = Pos { x: v.pos.x, y: v.pos.y, sx: v.pos.f_4 as i8, sy: v.pos.f_5 as i8 };
        let mut plan = v.drive_plan.as_ref().map(|p| p.kind);
        s.flags_158 = m.flags_158;
        let (me_class, me_state) = (core.kind, core.state_4f);
        if m.dirs != 0 {
            let mut d = d;
            if m.maneuver == 5 && m.flags_54 & 2 != 0 {
                let sl = s.slots[1];
                if sl.tile && map.tile(sl.x.into(), sl.y.into()).is_some_and(|t| t.flags2c & sl.lanes() != 0)
                    && scripts.generated_v2()
                {
                    if let Some(w) = m.queue.first().filter(|w| w.kind == 1 && w.b8 == 5) {
                        d = pass_stride(d, pos, w.dx, w.dy);
                    }
                }
            }
            // the original loops until the stride is used up; a plan step that adds no way-point would loop for
            // ever there, here at most 8 rounds. Run 51 g: no vehicle took an 8th round in the whole sim suite (333
            // test binaries' results, the draw-exact week goldens included); an 8th round is counted as a stub
            for round in 0..8 {
                if round == 7 {
                    stubs.hit("Vehicle_move: an 8th round in one tick (the original has no cap)");
                }
                let mut moved = false;
                let state_4f = &mut core.state_4f;
                let end = move_waypoints(&mut m, &mut pos, &mut d, &mut fresh, speed, &scripts, &tan, |c| match c {
                    MoveCb::TileChange(p, mv, update_slots) => {
                        moved = true;
                        // (run 82 s: a ghost holds no slots: no release, no refill)
                        // Vehicle_slot0_release, the map lists, Vehicle_set_pos (the deferred park when +0x158
                        // bit 0 is set; run 36 A, emulator: sds.02 tick 4978 of the busy goldens, the park cut the
                        // queue before Vehicle_fill_slots counted the old slots down), Vehicle_fill_slots
                        if !ghost && update_slots {
                            super::vehicle::slots::slot0_release(&s, p, &mv.queue, map);
                        }
                        tile_people.leave(id);
                        tile_people.join(id, p.x, p.y);
                        if !ghost {
                            set_pos_leave_junction(&mut s, map, &mut *game, &mut *game_links, &mut *objects, id, p, me_class);
                        }
                        // Vehicle_set_pos 0x615E80: +0x60 bit 6 -> Vehicle_go_to_plan 0x617090 on the new tile (run 49
                        // e5, emulator: hum2 week 7 tick 23341, car 0x1843 reached a drive tile; its 2 lane-spot draws
                        // come before Vehicle_fill_slots')
                        go_to_plan_retry(map, tile_marks, rng, vehicle_targets, id, mv, p, &mut core.flags_60, state_4f, &mut dest, &mut plan, &mut requeued, &mut n0);
                        if mv.flags_158 & 1 != 0 {
                            let mut k = ParkKit { s: &mut s, map: &mut *map, game: &mut *game, game_links: &mut *game_links, objects: &mut *objects, tiles: &*tile_people, rng: &mut *rng, stubs: &mut *stubs, id, me_class };
                            deferred_park(&mut k, mv, p, &mut core.flags_60, state_4f, &mut dest, &mut n0, &mut requeued);
                        }
                        if !ghost && update_slots {
                            let mut jw = JWorld { game: &mut *game, glinks: &mut *game_links, objects: &mut *objects };
                            vs::refill(&mut s, p, &mv.queue, map, tile_people, &mut jw, rng, id, me_class, me_state);
                        }
                        if ownerless {
                            rng.next(); // rand() & 0x3F == 0 -> the empty stub 0x618D50
                        }
                        None
                    }
                    // tile slot 1 (+0x98) when it is a street tile (its vt +0x20 kind 0): its +0x2C flags
                    MoveCb::Slot1 => {
                        let sl = s.slots[1];
                        if !sl.tile {
                            return None;
                        }
                        map.tile(i32::from(sl.x), i32::from(sl.y)).filter(|t| t.kind == kind::STREET).map(|t| u32::from(t.flags2c))
                    }
                    // the edge check at the top of every round: slot 1 a street tile with +0x2C 0x80 (taken)
                    MoveCb::Slot1Edge => {
                        let sl = s.slots[1];
                        if !sl.tile {
                            return None;
                        }
                        map.tile(i32::from(sl.x), i32::from(sl.y))
                            .filter(|t| t.kind == kind::STREET && can_pass(t.flags2c, sl.bits, scripts))
                            .map(|_| u32::from(sl.x) | u32::from(sl.y) << 8)
                    }
                    // the park marker dropped (a front way-point gone), 2 appended
                    MoveCb::Park { owned } => {
                        *state_4f = 6;
                        n0 += 2;
                        (!owned).then(|| ((rng.next() & 0x7F) + 0x40) as u32)
                    }
                    // +0x158 bit 0: the park again (owned: slot +0x40 = Vehicle_park 0x615730)
                    // +0x60 bit 6 (sent while standing on no drive tile): Vehicle_go_to_plan 0x617090 on +0x15C
                    MoveCb::GoToPlan(mv, at) => {
                        go_to_plan_retry(map, tile_marks, rng, vehicle_targets, id, mv, at, &mut core.flags_60, state_4f, &mut dest, &mut plan, &mut requeued, &mut n0);
                        None
                    }
                    MoveCb::DeferredPark(mv, at, head) => {
                        let mut k = ParkKit { s: &mut s, map: &mut *map, game: &mut *game, game_links: &mut *game_links, objects: &mut *objects, tiles: &*tile_people, rng: &mut *rng, stubs: &mut *stubs, id, me_class };
                        *head = deferred_park(&mut k, mv, at, &mut core.flags_60, state_4f, &mut dest, &mut n0, &mut requeued);
                        None
                    }
                });
                if moved {
                    // vtable +4 `Vehicle_set_pos` 0x615E80 at each tile change (emulator run 24m:
                    // export_ticks_golden tk_300 truck 4)
                    m.flags_54 = set_pos_flags_54(me_class, m.flags_54, map.block_of(pos.x, pos.y).map(|b| b.kind));
                }
                if end == MoveEnd::Stop && ghost {
                    // run 82 s: a ghost stops before a kind-2 way-point; it drives normally from there
                    // (`Lod::ghost_eligible`)
                    break;
                }
                if end == MoveEnd::Stop {
                    // kind-2 way-point: take the tile, wait, move on (vehicle_stop.rs)
                    let o = super::vehicle_stop::stop_step(&mut m, pos, &mut s, map, core.flags_60, &mut core.state_4f, plan, speed, d, stubs);
                    n0 += usize::from(o.pushed);
                    if o.riders_out && !crate::car_riders::stays_on_board(crate::car_riders::fix_gx7(), o.drives_on, pos, dest) {
                        riders_out.push(id);
                    }
                    if o.d > 0 {
                        d = o.d;
                        continue;
                    }
                    break;
                }
                if end != MoveEnd::NoWaypoint {
                    break;
                }
                planned = true;
                let mut routed = None;
                let mut arrived = false;
                let step = plan_step(map, &*game, rng, &mut m, &mut core.state_4f, plan, &mut dest, pos, stubs, &mut routed, &mut arrived, st.far_river);
                if arrived {
                    riders_out.push(id);
                }
                if let (Some(old), false) = (routed, ghost) {
                    // Vehicle_set_destination 0x618360: 0x614040 before the route, 0x6145C0 at its end
                    let mut jw = JWorld { game: &mut *game, glinks: &mut *game_links, objects: &mut *objects };
                    vs::set_destination_slots(&mut s, pos, &old, &m.queue, map, tile_people, &mut jw, rng, id, me_class, core.state_4f);
                }
                match step {
                    Some(nd) if nd > 0 => d = nd.min(d),
                    _ => break,
                }
            }
        }
        planned |= requeued;
        if v.drive_plan.is_none() && plan.is_some() {
            v.drive_plan = Some(sv::DrivePlan { kind: 0, data: None });
        }
        v.pos = formats::save::objects::Pos { x: dest.x, y: dest.y, f_4: dest.sx as u8, f_5: dest.sy as u8 };
        // the saved queue keeps its +0xC words for the way-points that are left (only the front was taken; the
        // fresh front ones of the edge check have none)
        let gone = if planned { n0 } else { n0.saturating_sub(m.queue.len().saturating_sub(fresh)) };
        // the old list stays as it is until the new one is built in a spare buffer (run 63 b: no allocation)
        let mut old: Vec<sv::Waypoint> = std::mem::take(&mut v.waypoints);
        let fresh = if planned { 0 } else { fresh };
        let mut new = std::mem::take(&mut drive_spare.saved);
        new.clear();
        new.extend(m
            .queue
            .iter()
            .zip(std::iter::repeat(None).take(fresh).chain(old.iter().skip(gone).map(Some)).chain(std::iter::repeat(None)))
            .map(|(q, o)| sv::Waypoint {
                head: sv::WaypointHead {
                    pos: formats::save::objects::Pos { x: q.pos.x, y: q.pos.y, f_4: q.pos.sx as u8, f_5: q.pos.sy as u8 },
                    kind: q.kind,
                    f_0a: q.dx as u8,
                    f_0b: q.dy as u8,
                    f_0c: o.map_or(0, |o| o.head.f_0c),
                },
                f_08: if q.kind <= 2 { Some([q.b8, q.b9]) } else { None },
            }));
        v.waypoints = new;
        old.clear();
        drive_spare.saved = old;
    }
    // the stopping gap of Vehicle_fill_slots (bits 3–6 of +0x54)
    m.flags_54 = (m.flags_54 & !0x78) | (s.flags_54 & 0x78);
    let turns = vs::store_slots(v, &mut objects[id.index()].links, &s);
    st.slot_turns.insert(id, turns);
    let e = &mut v.base;
    e.pos.x = pos.x;
    e.pos.y = pos.y;
    e.pos.f_4 = pos.sx as u8;
    e.pos.f_5 = pos.sy as u8;
    v.f_48[0] = core.target;
    v.f_48[1] = m.current;
    v.f_48[2] = m.heading;
    v.f_48[3] = m.facing_off as u8;
    v.f_48[7] = core.state_4f;
    v.f_48[8] = m.effective;
    v.b_0 = pack_54(m.flags_54);
    v.b_1 = pack_60(core.flags_60);
    v.bits_158 = pack_158(m.flags_158);
    v.f_5e = m.wait;
    v.f_58 = m.maneuver as i16;
    v.f_5a = m.step as i16;
    v.f_5c = m.item as i16;
    for (i, x) in [m.axis_x, m.axis_y, m.dir_x, m.dir_y, m.acc, m.minor, m.rest].iter().enumerate() {
        v.f_64.0[i] = *x as u32;
    }
    for (i, (f, s)) in core.parts.iter().enumerate() {
        v.list_a[i] = *f;
        v.list_b[i] = *s;
    }
    drive_spare.mover = std::mem::take(&mut m.queue);
    drive_spare.parts = std::mem::take(&mut core.parts);
}

/// `+0x60` bit 6 (a vehicle sent while standing on no drive tile): `Vehicle_go_to_plan` 0x617090 on `+0x15C`
/// ([`World::vehicle_targets`]) at `at`, as `Vehicle_move` 0x6121F0 (top of every round) and `Vehicle_set_pos`
/// 0x615E80 (every tile change) call it (run 49 e5). On a drive tile the stop is searched: the queue may be new (its
/// `+0xC` words are lost: `requeued`; a kind-2 head changed in place keeps them; a straight (kind-0) head whose stop
/// was found along the queue leaves the queue cut after that way-point (`Vehicle_find_stop`), the way-points left keep
/// theirs (`n0` shrinks, run 51 g, decompile of 0x617090); the `WaypointQueue_push_pull_out` branch there needs
/// `+0x54` bit 1, which was tested clear on entry and nothing in between writes: dead), the stop `dest`, `+0x4F`, a
/// drive plan of kind 0, `+0x15C` reset; the tile
/// marks go straight to the map. A vehicle loaded with bit 6 set uses `Pos_ctor`'s (-1, -1) place: the ctor
/// 0x60FCA0 runs `Pos_ctor` on `+0x15C` (0x60FEC7 / 0x60FEE7) and `Vehicle_load` 0x610430 restores bit 6 (saved
/// byte bit 1, 0x6105C7..0x6105D8) but never reads `+0x15C` (disassembly run 50 a; nor do the Car 0x5FA1D0 /
/// Truck 0x606030 loaders, decompiles).
#[allow(clippy::too_many_arguments)]
fn go_to_plan_retry(
    map: &mut Map,
    pending: &[crate::police_car::TileMark],
    rng: &mut GameRng,
    targets: &mut std::collections::BTreeMap<ObjId, Pos>,
    id: ObjId,
    mv: &mut Mover,
    at: Pos,
    flags_60: &mut u32,
    state_4f: &mut u8,
    dest: &mut Pos,
    plan: &mut Option<u8>,
    requeued: &mut bool,
    n0: &mut usize,
) {
    if *flags_60 & 0x40 == 0 {
        return;
    }
    let target = targets.get(&id).copied().unwrap_or(crate::path::NONE);
    let (marks, g) = crate::police_car::with_go_to_map(map, pending, *dest, |view| {
        let mut g = crate::police_car::GoToVehicle {
            at,
            heading: mv.heading,
            dirs: mv.dirs,
            tile: view.tile(at.x.into(), at.y.into()),
            f54: mv.flags_54,
            f60: *flags_60,
            f158: mv.flags_158,
            plan: *plan,
            stop: *dest,
            target,
            state_4f: *state_4f,
            queue: mv.queue.clone(),
        };
        let marks = crate::police_car::go_to_plan(view, rng, &mut g);
        let crate::police_car::GoToVehicle { f60, f158, queue, stop, state_4f: s4f, plan: gplan, .. } = g;
        (marks, (f60, f158, queue, stop, s4f, gplan))
    });
    let (f60, f158, queue, stop, s4f, gplan) = g;
    *flags_60 = f60;
    mv.flags_158 = f158;
    if marks.is_empty() {
        return;
    }
    // a kind-2 head way-point changed in place (b8 = b9 = 1) keeps the queue's +0xC words (run 50 e, code-read)
    let in_place = queue.len() == mv.queue.len() && queue.iter().zip(&mv.queue).all(|(a, b)| a.kind == b.kind && a.pos == b.pos && (a.dx, a.dy) == (b.dx, b.dy));
    // a kind-0 head: a queue left non-empty was cut by the stop search (not found: cleared), same way-point objects
    let cut = mv.queue.first().is_some_and(|w| w.kind == 0) && !queue.is_empty() && queue.len() <= mv.queue.len();
    if cut {
        *n0 = n0.saturating_sub(mv.queue.len() - queue.len());
    }
    let in_place = in_place || cut;
    mv.queue = queue;
    *dest = stop;
    *state_4f = s4f;
    *plan = gplan;
    *requeued |= !in_place;
    targets.remove(&id);
    for k in &marks {
        if let Some(mut t) = map.tile_mut(k.x.into(), k.y.into()) {
            t.flags2c = (t.flags2c & !k.clear) | k.set;
        }
    }
}

/// What [`deferred_park`] works on (the parts of the World and the tick the drive has split up).
struct ParkKit<'a> {
    s: &'a mut super::vehicle::slots::SlotState,
    map: &'a mut Map,
    game: &'a mut GameState,
    game_links: &'a mut crate::world::GameLinks,
    objects: &'a mut crate::world::ObjectStore,
    tiles: &'a crate::world::TilePeople,
    rng: &'a mut GameRng,
    stubs: &'a mut super::people::Stubs,
    id: ObjId,
    me_class: u8,
}

/// `+0x158` bit 0 (a park request left for later): `Vehicle_move` 0x6121F0 at the top of every round and
/// `Vehicle_set_pos` 0x615E80 at every tile change call the park again (owned `+0x54` bit 2: vtable slot `+0x40` =
/// `Vehicle_park` 0x615730, [`vehicle_route::park_with`]; else `Vehicle_park_ownerless` 0x615970,
/// [`vehicle_route::park_ownerless_with`], run 54 c). `at` = the
/// vehicle's position then. A queue the park cut at its end (no route made; its last way-point now ends at the stop)
/// keeps the `+0xC` words of the way-points left (`n0` shrinks); a re-routed one loses them (`requeued`).
#[allow(clippy::too_many_arguments)]
fn deferred_park(
    k: &mut ParkKit,
    mv: &mut Mover,
    at: Pos,
    flags_60: &mut u32,
    state_4f: &mut u8,
    dest: &mut Pos,
    n0: &mut usize,
    requeued: &mut bool,
) -> Option<Waypoint> {
    let owned = mv.flags_54 & 4 != 0;
    let mut pv = vehicle_route::ParkVehicle {
        pos: at,
        heading: mv.heading,
        dirs: mv.dirs,
        flags54: mv.flags_54,
        flags60: *flags_60,
        flags158: mv.flags_158,
        state4f: *state_4f,
        dest: *dest,
        queue: mv.queue.clone(),
    };
    let mut routed = 0;
    let mut head = None;
    // owned: `Vehicle_park` 0x615730 (its early part first); else `Vehicle_park_ownerless` 0x615970 (run 54 c)
    // (the early parts first: the router's copy of the game tables below is costly; run 54 c: ~100 ownerless calls a
    // tick in the scenarios, most of them ending there)
    let go = if owned { vehicle_route::park_early(k.map, &mut pv) } else { vehicle_route::park_ownerless_early(k.map, &mut pv, k.me_class) };
    if go {
        // the router reads the game tables (a copy: the slot calls' Junction_leave writes them)
        let g = k.game.clone();
        let mut hook = TickSlots {
            s: &mut *k.s,
            jw: JWorld { game: &mut *k.game, glinks: &mut *k.game_links, objects: &mut *k.objects },
            tiles: k.tiles,
            me: k.id,
            me_class: k.me_class,
        };
        let res = if owned {
            vehicle_route::park_with(k.map, &g, k.rng, &mut pv, &mut hook)
        } else {
            vehicle_route::park_ownerless_with(k.map, &g, k.rng, &mut pv, k.me_class, &mut hook)
        };
        if res.route_failed {
            k.stubs.hit("Vehicle_route: runaway search (GR1-GR3)");
        }
        routed = res.routed;
        head = res.pool.head_after();
    }
    if pv.queue != mv.queue {
        // not re-routed: the stop was found along the queue; `Vehicle_find_stop` 0x6161E0 cuts it after that
        // way-point by rotating the same node objects (pop front / push back up to it, then the ones behind it
        // freed) and writes the spot and `+9` = 0 into that kept node: every way-point left keeps its `+0xC` word,
        // the last one too (run 51 o, decompile)
        if routed == 0 && pv.queue.len() <= mv.queue.len() {
            *n0 = n0.saturating_sub(mv.queue.len() - pv.queue.len());
        } else {
            *requeued = true;
        }
        mv.queue = pv.queue;
    }
    mv.flags_158 = pv.flags158;
    *flags_60 = pv.flags60;
    *state_4f = pv.state4f;
    *dest = pv.dest;
    head
}

/// The vehicle's tile slots for the deferred park of `Vehicle_move` (the slot calls of `Vehicle_set_destination`,
/// as `tick::officer_die::park_car`).
struct TickSlots<'a, 'w> {
    s: &'a mut super::vehicle::slots::SlotState,
    jw: JWorld<'w>,
    tiles: &'a crate::world::TilePeople,
    me: ObjId,
    me_class: u8,
}

impl vehicle_route::SetDestSlots for TickSlots<'_, '_> {
    fn release(&mut self, map: &mut Map, pos: Pos, old: &[Waypoint]) {
        super::vehicle::slots::slot0_release(self.s, pos, old, map);
    }
    fn fill(&mut self, map: &mut Map, rng: &mut GameRng, pos: Pos, queue: &[Waypoint], state4f: u8) {
        vs::refill(self.s, pos, queue, map, self.tiles, &mut self.jw, rng, self.me, self.me_class, state4f);
    }
}

/// The ownerless cruise of `Vehicle_move` (0x612B7B): `d` = `Pos_random_vehicle_destination` 0x606AF0(from = the
/// vehicle's tile), `Building_road_door` 0x60C0D0(d) (result ignored), `Pos_lane_spot` 0x607B10(d),
/// `Vehicle_find_stop` 0x6161E0(d) (the queue holds no straight way-point here: the spiral from `d`, heading `+0x4A`,
/// the vehicle's tile); `d` = its result; again while `d` shares the vehicle's x or y or its tile has any of
/// `+0x2C` 0xE0. The original never gives up; here `None` after 1000 rounds.
fn cruise_destination(map: &Map, rng: &mut GameRng, m: &Mover, cur: Pos, river: Option<(i32, i32)>) -> Option<Pos> {
    let tile = map.tile(cur.x.into(), cur.y.into()).copied();
    // run 82 u (`LodSwitches::river`): the rows where `Vehicle_route` searches lane by lane (`route_slow`)
    let band = |y: i16| river.is_some_and(|(top, bottom)| top - 5 < i32::from(y) && i32::from(y) < bottom + 5);
    let avoid = band(cur.y) || river.is_none();
    for round in 0..1000 {
        let mut d = crate::path::random_vehicle_destination(map, rng, Some(cur), 100_000)?;
        if !avoid && band(d.y) && round < 999 {
            continue;
        }
        crate::path::road_door(map, rng, &mut d);
        crate::path::lane_spot(map, rng, &mut d);
        let (_, d) = crate::path::find_stop_spiral(map, rng, m.heading, m.dirs, tile.as_ref(), d);
        if d.x != cur.x && d.y != cur.y && map.tile(d.x.into(), d.y.into()).is_some_and(|t| t.flags2c & 0xE0 == 0) {
            return Some(d);
        }
    }
    None
}

/// The drive-plan branch of `Vehicle_move` 0x6121F0 (empty way-point queue) for plan kinds 0 (cruise) and 4 (drive
/// to the destination `+0x12C`; in the save the position after `+0x24`: `Vehicle_load` 0x610430 reads byte `+0x24`
/// at 0x610805, then `Rec6_read` into `+0x12C` at 0x610813, disassembly run 50 a).
/// Drive state `+0x4F`:
/// - 0: an owned vehicle at its destination (`Vehicle_at_dest`) stops (passengers get out: slot `+0x5C(0, 6)` of
///   types 0x12, 0x14, 0x1A–0x1C, 0x1E, 0x1F, not modelled); else a PULL_OUT maneuver (0x5F62E0) — PULL_OUT_2 when
///   the kerb tile ahead is free — state 1, the tile is no longer taken (`+0x2C` &= ~0x80); then as 1:
/// - 1: kind 0: an owned vehicle at its destination stops (its marks cleared), else it drives there; ownerless:
///   a random destination ([`cruise_destination`]);
///   kind 4: drives to the destination; `Vehicle_set_destination` (with its marks); a taken tile → state 4;
/// - 4: not taken and (no 0x20 mark or owned): at the destination → park (0x5F6410: kind-1 PULL_IN, kind-2 wait;
///   ownerless wait `(rand() & 0x7F) + 0x40` ticks), state 6; else state 1;
/// - 6: state 0.
/// Returns the stride left (`None` / 0: stop).
#[allow(clippy::too_many_arguments)]
fn plan_step(
    map: &mut Map,
    game: &GameState,
    rng: &mut GameRng,
    m: &mut Mover,
    state: &mut u8,
    plan: Option<u8>,
    dest: &mut Pos,
    cur: Pos,
    stubs: &mut super::people::Stubs,
    routed: &mut Option<Vec<Waypoint>>,
    arrived: &mut bool,
    far_river: bool,
) -> Option<i32> {
    let plan = plan?;
    // Kinds 2 (0x6177A0: follow the object at plan +4, a person's vehicle via vtable +0xE4) and 3 (follow the
    // vehicle at plan +4: lane offsets by road kind, Vehicle_route 0x5F2F60, kind-1 way-point +8 = 4, copy of its
    // queue 0x5F7E30) are unreachable: no code writes kind 2 / 3 into a plan and the save keeps no target (+4 is
    // NULL after a load; the original would crash). docs/systems/vehicle_plans.md
    if plan != 0 && plan != 4 {
        stubs.hit("Vehicle_move drive plan 2 / 3 (follow)");
        return None;
    }
    let owned = m.flags_54 & 4 != 0;
    let street = |map: &Map, p: Pos| map.tile(p.x.into(), p.y.into()).filter(|t| t.kind == kind::STREET).map(|t| (t.flags2c, t.street_kind));
    let clear = |map: &mut Map, p: Pos, bits: u32| {
        if let Some(mut t) = map.tile_mut(p.x.into(), p.y.into()).filter(|t| t.kind == kind::STREET) {
            t.flags2c &= !bits;
        }
    };
    let at_dest = |map: &Map, dest: &mut Pos| vehicle_route::at_dest(&RoadMap::new(map, game), dest, cur);
    match *state {
        0 | 1 => {
            if *state == 0 {
                if owned && at_dest(map, dest) {
                    // 0x6128A5: `+0x12C` = the vehicle's position `+4` (also when it stands on the neighbouring
                    // tile of the same road; the tile mark of the old destination stays - run 56 c)
                    *dest = cur;
                    *arrived = true;
                    return Some(0);
                }
                // 0x5F62E0: a kind-1 PULL_OUT (maneuver 3) way-point at the destination's position
                m.queue.push(Waypoint { kind: 1, pos: *dest, b8: 3, b9: 0, dx: 0, dy: 0 });
                let (h, n) = (u32::from(m.heading), u32::from(m.dirs));
                let mut a = cur;
                if h == 0 {
                    a.y -= 1;
                } else if h == n >> 2 {
                    a.x += 1;
                } else if h == n >> 1 {
                    a.y += 1;
                } else if h == (n * 3) >> 2 {
                    a.x -= 1;
                }
                if let Some((f, k)) = street(map, a) {
                    let free = if plan == 0 { f & 0x8F == 0 } else { f & 0xC0 == 0 && f & 0xF == 0 };
                    if matches!(k, 0..=3 | 8..=11) && free {
                        m.queue[0].b8 = 9; // PULL_OUT_2
                        m.queue[0].b9 = 0;
                    }
                }
                *state = 1;
                clear(map, cur, 0x80);
            }
            // run 45 n: the ownerless cruise keeps its new target in a local (0x612B7B..0x612C42) and passes it to
            // Vehicle_set_destination 0x618360, which clears the mark of the OLD destination `+0x12C` (not of the
            // cruise target) before it writes `+0x12C`.
            let mut cruise = None;
            if plan == 0 {
                if !owned {
                    let river = far_river.then(|| (i32::from(game.chunk0.g_14d8), i32::from(game.chunk0.g_14d9)));
                    match cruise_destination(map, rng, m, cur, river) {
                        Some(p) => cruise = Some(p),
                        None => {
                            stubs.hit("Vehicle_move cruise: no destination found (the original loops for ever)");
                            return None;
                        }
                    }
                } else if at_dest(map, dest) {
                    clear(map, cur, 0x60);
                    // 0x612A42: `+0x12C` = the vehicle's position (run 56 c)
                    *dest = cur;
                    *arrived = true;
                    return Some(0);
                }
                if owned && dest.x == -1 && dest.y == -1 {
                    return None;
                }
            }
            let target = cruise.unwrap_or(*dest);
            let tile_kind = map.tile(cur.x.into(), cur.y.into()).map_or(0, |t| t.street_kind);
            // run 35 M2: 0x618360 returns 1 at once when start and target share a tile (decompiled: the jump at
            // its top skips both tile-slot calls)
            if cur.x != target.x || cur.y != target.y {
                *routed = Some(m.queue.clone());
            }
            let mut dv = DestVehicle {
                queue: std::mem::take(&mut m.queue),
                heading: m.heading,
                dirs: m.dirs,
                tile_kind,
                flags158: m.flags_158,
                owned,
                dest: *dest,
                shape: Default::default(),
            };
            let mut to = target;
            let r = vehicle_route::set_destination(&RoadMap::new(map, game), rng, &mut dv, cur, &mut to);
            m.queue = dv.queue;
            if r.is_none() {
                stubs.hit("Vehicle_route: runaway search (GR1-GR3)");
                return None;
            }
            if cur.x != target.x || cur.y != target.y {
                vehicle_route::dest_marks(map, *dest, dv.dest, owned);
                *dest = dv.dest;
            }
            if street(map, cur).is_some_and(|(f, _)| f & 0x80 != 0) {
                *state = 4;
            }
            Some(i32::MAX)
        }
        4 => {
            let f = street(map, cur).map_or(0, |(f, _)| f);
            if f & 0x80 == 0 && (f & 0x20 == 0 || owned) {
                if !at_dest(map, dest) {
                    *state = 1;
                } else {
                    let (wait, b9) = if owned { (0, 0) } else { (1, ((rng.next() & 0x7F) + 0x40) as u8) };
                    crate::path::add_stop(&mut m.queue, *dest, wait, b9, cur);
                    *state = 6;
                }
            } else {
                *state = 1;
            }
            Some(i32::MAX)
        }
        6 => {
            *state = 0;
            Some(i32::MAX)
        }
        _ => None,
    }
}

#[cfg(test)]
mod set_pos_tests {
    use super::set_pos_flags_54;

    /// 0x615E80: trucks and cars take bit 0 from the block type; a tram (type 8) returns before the test.
    #[test]
    fn tram_keeps_its_top_speed_bit() {
        assert_eq!(set_pos_flags_54(0x0C, 0x10, Some(0x23)), 0x11);
        assert_eq!(set_pos_flags_54(0x0D, 0x11, Some(0x05)), 0x10);
        assert_eq!(set_pos_flags_54(0x0D, 0x11, None), 0x10);
        assert_eq!(set_pos_flags_54(8, 0x10, Some(0x23)), 0x10);
        assert_eq!(set_pos_flags_54(8, 0x11, Some(0x05)), 0x11);
    }

    /// `Vehicle_set_pos` 0x615E80 (run 82, Scenario 6 week 19 tick 18708): a granted claim is given up on a tile that is
    /// no junction tile; kept on a junction tile, without the grant bit, or without a junction. Skipped without the
    /// install.
    #[test]
    fn set_pos_gives_up_a_granted_claim_off_the_junction() {
        use crate::map::flag2c;
        let Some(dir) = std::env::var_os("GANGSTERS_DIR").or_else(|| std::env::var_os("OPENGOC_GAME_DIR")) else { return };
        let game = formats::GameDir::new(std::path::PathBuf::from(dir));
        let Ok(tables) = formats::tables::Tables::load(&game) else { return };
        let Ok(bytes) = std::fs::read(game.path("Saved Games/Week 11.011")) else { return };
        let Ok(save) = formats::save::parse(&bytes) else { return };
        let mut w = crate::world::World::from_save(save, tables).after_game_load();
        let map = crate::map::Map::from_game(&w.game);
        let at = |junction: bool| {
            (0..map.blocks_w * 5).flat_map(|x| (0..map.blocks_h * 5).map(move |y| (x as i16, y as i16))).find(|&(x, y)| {
                map.tile(x.into(), y.into()).is_some_and(|t| t.kind == crate::map::kind::STREET && (t.flags2c & flag2c::JUNCTION != 0) == junction)
            })
        };
        let (Some(off), Some(on)) = (at(false), at(true)) else { return };
        let pos = |(x, y): (i16, i16)| crate::behaviour::Pos { x, y, sx: 0, sy: 0 };
        let run = |w: &mut crate::world::World, junction: i32, f140: u32, p: (i16, i16), class: u8| {
            let mut s = crate::tick::vehicle::slots::SlotState { junction, flags_140: f140, ..Default::default() };
            super::super::vehicle_run::set_pos_leave_junction(&mut s, &map, &mut w.game, &mut w.game_links, &mut w.objects, crate::world::ObjId(0), pos(p), class);
            s.junction
        };
        assert_eq!(run(&mut w, 5, 0xC0, off, 0x0D), -1, "granted, off the junction: left");
        assert_eq!(run(&mut w, 5, 0xC0, on, 0x0D), 5, "on a junction tile: kept");
        assert_eq!(run(&mut w, 5, 0x40, off, 0x0D), 5, "queued but not granted: kept");
        assert_eq!(run(&mut w, 5, 0xC0, off, 9), 5, "class 9: untouched");
        assert_eq!(run(&mut w, -1, 0xC0, off, 0x0D), -1);
    }
}
