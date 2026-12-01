// SPDX-License-Identifier: GPL-3.0-or-later
//! The tile slots (`+0x84`) and junction queues (game `+0x6F78`) of trucks, cars and trams in
//! [`super::run::run_tick`] (docs/systems/vehicles.md "Tile slots", "Junctions", `Vehicle_tick` step 10):
//!
//! - the saved state is the truth: the slots, `+0x128`, `+0x140`, `+0x144` in the vehicle's save record, the vehicle
//!   ahead `+0x148` and the queue links `+0x134` / `+0x138` in its links, the junctions' kind and go masks in chunk 2
//!   (`city.slots`), their queue head / tail in the game links (`slots.+0x18` / `slots.+0x1C`). Only the turn bits
//!   9–10 of the slots are not saved (the loader 0x610430 drops them; kept in `TickState::slot_turns`).
//! - [`step10`]: the road-ahead step of `Vehicle_tick` 0x611300 (approach with / without gap, the junction step:
//!   lane bits, `Junction_enter`, give up the turn).
//! - [`on_tile_change`]: `Vehicle_move` after a tile change: `Vehicle_slot0_release` 0x614040, the tile lists (vtable
//!   `+4`), `Vehicle_fill_slots` 0x6145C0, `Junction_leave` 0x47C910 when told.

use super::vehicle::junction::{Junction, LaneBits};
use super::vehicle::slots::{self, Slot, SlotState, TileObj};
use super::vehicle::{Ahead, Edge, VehicleCore};
use crate::behaviour::Pos;
use crate::map::{flag2c, kind, Map, Tile};
use crate::path::Waypoint;
use crate::rng::GameRng;
use crate::world::{GameLinks, Link, ObjData, ObjId, Object, Ref, TilePeople};
use formats::save::game::GameState;
use formats::save::objects::vehicle::{self as sv, Vehicle};

/// `+0x140` from its saved byte (0x610430): bits 0–1 ← 6–7, 2–3 ← 4–5, 4–5 ← 2–3, 6 ← 1, 7 ← 0.
pub fn unpack_140(b: u8) -> u32 {
    let b = u32::from(b);
    (b >> 6) & 3 | ((b >> 4) & 3) << 2 | ((b >> 2) & 3) << 4 | ((b >> 1) & 1) << 6 | (b & 1) << 7
}
pub fn pack_140(v: u32) -> u8 {
    ((v & 3) << 6 | ((v >> 2) & 3) << 4 | ((v >> 4) & 3) << 2 | ((v >> 6) & 1) << 1 | (v >> 7) & 1) as u8
}
/// A slot's bit field `+0x88` from its two saved bytes (0x610430): byte 0 → bits 0–7, byte 1 bit 0 → bit 8,
/// bits 1–5 → bits 11–15 (the turn bits 9–10 are not saved).
pub fn unpack_slot_bits(b: [u8; 2]) -> u32 {
    u32::from(b[0]) | (u32::from(b[1]) & 1) << 8 | ((u32::from(b[1]) >> 1) & 0x1F) << 11
}
/// The inverse of [`unpack_slot_bits`]; bits 6–7 of byte 1 (unread by the loader) are kept from `old`.
pub fn pack_slot_bits(v: u32, old: [u8; 2]) -> [u8; 2] {
    [v as u8, ((v >> 8) & 1 | ((v >> 11) & 0x1F) << 1) as u8 | (old[1] & 0xC0)]
}

fn veh(o: &Object) -> Option<&Vehicle> {
    match &o.data {
        ObjData::Tram(b) => Some(&b.base),
        ObjData::Truck(b) => Some(&b.base),
        ObjData::Car(b) => Some(&b.base),
        _ => None,
    }
}
fn veh_mut(o: &mut Object) -> Option<&mut Vehicle> {
    match &mut o.data {
        ObjData::Tram(b) => Some(&mut b.base),
        ObjData::Truck(b) => Some(&mut b.base),
        ObjData::Car(b) => Some(&mut b.base),
        _ => None,
    }
}

/// The object a link points to (`None`: NULL or no such link).
pub fn link_obj(links: &[Link], field: &str, at: [u32; 3]) -> Option<ObjId> {
    links.iter().find(|l| l.field == field && l.at == at).and_then(|l| l.target.obj())
}

/// Replaces the link (or adds it); `None` = NULL.
pub fn set_link(links: &mut Vec<Link>, field: &'static str, at: [u32; 3], to: Option<ObjId>) {
    let target = to.map_or(Ref::Null, Ref::To);
    match links.iter_mut().find(|l| l.field == field && l.at == at) {
        Some(l) => l.target = target,
        None if to.is_some() => links.push(Link { field, at, target }),
        None => {}
    }
}

/// The street tile of a slot (the slot's tile pointer `+0x8C + 12 i`: set by the loader only for street tiles).
fn slot_tile<'m>(map: &'m Map, sl: &Slot) -> Option<&'m Tile> {
    if !sl.tile {
        return None;
    }
    map.tile(i32::from(sl.x), i32::from(sl.y))
}

/// The slot fields of a vehicle (its save record, its links, the unsaved turn bits).
pub fn load_slots(v: &Vehicle, links: &[Link], map: &Map, turns: [u8; 12]) -> SlotState {
    let mut s = SlotState::default();
    for (i, t) in v.tiles.0.iter().enumerate() {
        let tile = map.kind_at(i32::from(t.x), i32::from(t.y)) == Some(kind::STREET);
        s.slots[i] = Slot { x: t.x.0, y: t.y.0, bits: unpack_slot_bits(t.bits) | u32::from(turns[i] & 3) << 9, tile };
    }
    s.count = v.f_144;
    s.flags_54 = super::vehicle_run::unpack_54(v.b_0);
    s.flags_140 = unpack_140(v.bits_140);
    s.flags_158 = super::vehicle_run::unpack_158(v.bits_158);
    s.junction = v.f_128 as i32;
    s.ahead = link_obj(links, "+0x148", [0; 3]).map(|o| o.0);
    s
}

/// Writes the slot fields back (not `+0x54` / `+0x158`, which the caller owns); returns the turn bits.
pub fn store_slots(v: &mut Vehicle, links: &mut Vec<Link>, s: &SlotState) -> [u8; 12] {
    let mut turns = [0u8; 12];
    for (i, sl) in s.slots.iter().enumerate() {
        let t = &mut v.tiles.0[i];
        t.x = formats::save::objects::CoordOr(sl.x);
        t.y = formats::save::objects::CoordOr(sl.y);
        t.bits = pack_slot_bits(sl.bits, t.bits);
        turns[i] = sl.turn() as u8;
    }
    v.f_144 = s.count;
    v.bits_140 = pack_140(s.flags_140);
    v.f_128 = s.junction as u32;
    set_link(links, "+0x148", [0; 3], s.ahead.map(ObjId));
    turns
}

/// The `+0x140` bits of the vehicles by object index; `me` (whose record is out of `objects` while it drives)
/// reads and writes `mine`.
struct Lanes<'a> {
    objects: &'a mut crate::world::ObjectStore,
    me: u32,
    mine: &'a mut u32,
}

impl LaneBits for Lanes<'_> {
    fn get(&self, v: u32) -> u32 {
        if v == self.me {
            return *self.mine;
        }
        self.objects.get(v as usize).and_then(veh).map_or(0, |x| unpack_140(x.bits_140))
    }
    fn set(&mut self, v: u32, bits: u32) {
        if v == self.me {
            *self.mine = bits;
        } else if let Some(x) = self.objects.get_mut(v as usize).and_then(veh_mut) {
            x.bits_140 = pack_140(bits);
        }
    }
}

/// Junction `i` (game `+0x6F78[i]`) from the save: kind = byte 0, go mask `+8 + 4·side` = the chunk-2 pair
/// (`p0 << 8 | p1`; the upper half 0 here), queue from the head `slots.+0x18` along `+0x134`. Run 50 a,
/// disassembly: the ctor 0x47C390 and the reader 0x47C500 touch only bits 0–15 of each mask (the upper half is the
/// heap block's old bytes in the game, 0 in the emulator), and `Junction_may_go` 0x47CE20 tests only nibbles 0–3
/// (`AND 0xF` after the nibble pick), so the upper half is never read there.
pub fn load_junction(game: &GameState, glinks: &GameLinks, objects: &[Object], i: usize) -> Option<Junction> {
    let s = game.city.slots.get(i)?.as_ref()?;
    let masks = s.pairs.map(|p| u32::from(p[0]) << 8 | u32::from(p[1]));
    let mut queue = Vec::new();
    let mut cur = glinks.junction_get(false, i as u32);
    while let Some(o) = cur {
        if queue.contains(&o.0) || queue.len() > objects.len() {
            break; // a broken chain in the save
        }
        queue.push(o.0);
        cur = objects.get(o.index()).and_then(|x| link_obj(&x.links, "+0x134", [0; 3]));
    }
    Some(Junction { kind: s.kind, masks, queue })
}

/// Writes junction `i` back: masks into the chunk-2 pairs, head / tail, the queue links of its vehicles; the
/// vehicles that left the queue get NULL links (as `Junction_leave` 0x47C910: the leaver's `+0x134` / `+0x138` = 0
/// and `+0x140` bit 6 cleared; the vehicles it grants are only moved inside the queue; run 48 a, decompile).
fn store_junction(game: &mut GameState, glinks: &mut GameLinks, objects: &mut crate::world::ObjectStore, i: usize, old: &[u32], j: &Junction) {
    if let Some(Some(s)) = game.city.slots.get_mut(i) {
        for (p, m) in s.pairs.iter_mut().zip(j.masks) {
            *p = [(m >> 8) as u8, m as u8];
        }
    }
    glinks.junction_set(false, i as u32, j.queue.first().map(|&v| ObjId(v)));
    glinks.junction_set(true, i as u32, j.queue.last().map(|&v| ObjId(v)));
    for &v in old.iter().filter(|v| !j.queue.contains(v)) {
        if let Some(o) = objects.get_mut(v as usize) {
            set_link(&mut o.links, "+0x134", [0; 3], None);
            set_link(&mut o.links, "+0x138", [0; 3], None);
        }
    }
    for (k, &v) in j.queue.iter().enumerate() {
        if let Some(o) = objects.get_mut(v as usize) {
            let next = j.queue[..].get(k + 1).map(|&n| ObjId(n));
            let prev = k.checked_sub(1).map(|p| ObjId(j.queue[p]));
            set_link(&mut o.links, "+0x134", [0; 3], next);
            set_link(&mut o.links, "+0x138", [0; 3], prev);
        }
    }
}

/// A junction call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JOp {
    /// `Junction_enter` 0x47CB50 (returns may cross).
    Enter,
    /// `Junction_leave` 0x47C910.
    Leave,
    /// `Junction_requeue` 0x47EF00.
    Requeue,
}

/// The world parts the junction calls touch.
pub struct JWorld<'a> {
    pub game: &'a mut GameState,
    pub glinks: &'a mut GameLinks,
    pub objects: &'a mut crate::world::ObjectStore,
}

impl JWorld<'_> {
    /// Runs `op` for vehicle `me` (lane bits `mine`) on junction `i`. A missing junction object: `false`, nothing
    /// done (the original would read through a null pointer; not reachable, run 48 a: every tile with the junction flag
    /// gets the object of its `+0x30` index when the map is made (0x673970 makes it when missing; a save stores that
    /// table and the loader sets the flag only with the stored index), and nothing deletes junction objects in play).
    pub fn call(&mut self, op: JOp, i: i32, me: ObjId, mine: &mut u32) -> bool {
        let Ok(i) = usize::try_from(i) else { return false };
        let Some(mut j) = load_junction(self.game, self.glinks, self.objects, i) else { return false };
        let old = j.queue.clone();
        let mut lanes = Lanes { objects: self.objects, me: me.0, mine };
        let r = match op {
            JOp::Enter => j.enter(me.0, &mut lanes),
            JOp::Leave => {
                j.leave(me.0, &mut lanes);
                false
            }
            JOp::Requeue => {
                j.requeue(me.0, &mut lanes);
                false
            }
        };
        store_junction(self.game, self.glinks, self.objects, i, &old, &j);
        r
    }
}

/// The objects on tile (x, y) in list order (tile `+0x20`, head first); `me` (out of `objects` while it drives)
/// with its own drive state.
pub fn tile_objects(tiles: &TilePeople, objects: &[Object], me: ObjId, me_class: u8, me_state: u8, x: i32, y: i32) -> Vec<TileObj> {
    tiles
        .at(x as i16, y as i16)
        .iter()
        .filter_map(|&o| {
            if o == me {
                return Some(TileObj { class: me_class, state_4f: me_state, id: o.0 });
            }
            let ob = objects.get(o.index())?;
            let class = ob.data.entity()?.kind;
            Some(TileObj { class, state_4f: veh(ob).map_or(0, |v| v.f_48[7]), id: o.0 })
        })
        .collect()
}

/// The lane (bits 4–5 of `+0x140`) by the position in the 5-tile block: "a" for the near sides, "b" for the far.
fn lane_a(f: u32, c: i16, sub: i8) -> u32 {
    match c % 5 {
        0 => f & !0x30,
        1 if sub < 0x30 => (f & !0x30) | 0x10,
        1 => (f & !0x30) | 0x20,
        2 => f | 0x30,
        _ => f,
    }
}
fn lane_b(f: u32, c: i16, sub: i8) -> u32 {
    match c % 5 {
        2 => f | 0x30,
        3 if sub < 0x30 => (f & !0x30) | 0x20,
        3 => (f & !0x30) | 0x10,
        4 => f & !0x30,
        _ => f,
    }
}

/// The lane bits of 0x611300 by junction kind and approach side (bits 2–3): kind 0 all sides by position, 1–3
/// sides 0 / 2 by x, 4–6 sides 1 / 3 by y, 7–15 lane 0; other kinds unchanged.
pub fn junction_lane(jkind: u8, f: u32, p: Pos) -> u32 {
    let side = (f >> 2) & 3;
    match (jkind, side) {
        (0 | 1..=3, 0) => lane_a(f, p.x, p.sx),
        (0 | 1..=3, 2) => lane_b(f, p.x, p.sx),
        (0 | 4..=6, 1) => lane_a(f, p.y, p.sy),
        (0 | 4..=6, 3) => lane_b(f, p.y, p.sy),
        (0..=15, _) => f & !0x30,
        _ => f,
    }
}

/// Step 10 of `Vehicle_tick` 0x611300 (docs/systems/vehicles.md): `v` the vehicle (sub-tile position in it), `d` the
/// stride, `b` the braking distance, `pos` its tile, `queue` its way-points (a kind-1 way-point may be pushed in
/// front), `s` its slots / lane bits / junction. No random numbers.
#[allow(clippy::too_many_arguments)]
pub fn step10(
    v: &mut VehicleCore,
    d: &mut i32,
    b: i32,
    top: u8,
    ahead: Option<u8>,
    s: &mut SlotState,
    map: &Map,
    pos: (i16, i16),
    queue: &mut Vec<sv::Waypoint>,
    jw: &mut JWorld,
    me: ObjId,
) -> Ahead {
    let s0 = s.slots[0];
    let s1 = s.slots[1];
    let t0 = slot_tile(map, &s0).map(|t| t.flags2c);
    let t1 = slot_tile(map, &s1).map(|t| (t.flags2c, t.bits30));
    let tram = v.kind == 8;
    // 0x611F37: tile slot 1 taken (0x80), the vehicle crosses the edge, the first way-point is a kind-0 one for
    // another tile than slot 1's → a kind-1 way-point (+8 = 5, its +0xA / +0xB) for the position in front
    let push = |v: &mut VehicleCore, d: &mut i32, queue: &mut Vec<sv::Waypoint>, t1f: u32| {
        if t1f & flag2c::TAKEN == 0 || !v.cross_edge(d) {
            return;
        }
        let Some(w) = queue.first() else { return };
        if (w.head.pos.x as u16 == u16::from(s1.x) && w.head.pos.y as u16 == u16::from(s1.y)) || w.head.kind != 0 {
            return;
        }
        let n = sv::Waypoint {
            head: sv::WaypointHead {
                pos: formats::save::objects::Pos { x: pos.0, y: pos.1, f_4: v.sub_x as u8, f_5: v.sub_y as u8 },
                kind: 1,
                f_0a: w.head.f_0a,
                f_0b: w.head.f_0b,
                f_0c: 0, // `Waypoint_alloc` 0x406154 zeroes the 0x18 bytes, `Waypoint_ctor` 0x4090ED sets +0xC = 0 (0x611FA7)
            },
            f_08: Some([5, 0]),
        };
        queue.insert(0, n);
    };
    let open = |v: &mut VehicleCore, d: &mut i32, queue: &mut Vec<sv::Waypoint>| -> Ahead {
        let Some((f1, _)) = t1 else { return Ahead::Open };
        if f1 & s1.bits & 0xF == 0 {
            push(v, d, queue, f1);
            return Ahead::Open;
        }
        let g = v.gap();
        match v.approach_edge(*d, b, g) {
            Edge::Brake => Ahead::Done(false), // + the empty stub 0x618D50
            Edge::Stop => {
                if tram {
                    v.state_4f = 0;
                }
                Ahead::Stop
            }
            Edge::Clear => {
                v.cruise_target(top, ahead);
                Ahead::Done(!tram)
            }
        }
    };
    if t0.is_none_or(|f| f & flag2c::JUNCTION != 0) {
        return open(v, d, queue);
    }
    let Some((f1, b30)) = t1 else { return Ahead::Open };
    if f1 & flag2c::JUNCTION == 0 {
        return open(v, d, queue);
    }
    let mut acc = true;
    if s1.bits & f1 & 0xF != 0 {
        let g = v.gap();
        match v.approach_edge(*d, b, g) {
            Edge::Brake => acc = false,
            Edge::Stop => return Ahead::Stop,
            Edge::Clear => v.cruise_target(top, ahead),
        }
    }
    // the slots 1..11: junction tiles whose lanes are taken, then the ordinary tiles and how many are taken
    let (mut taken, mut ordinary, mut in_junction, mut turn) = (0, 0, true, 0u32);
    for sl in &s.slots[1..] {
        let Some(t) = slot_tile(map, sl) else { break };
        if turn == 0 {
            turn = sl.turn();
        }
        let f = t.flags2c;
        if in_junction && f & flag2c::JUNCTION != 0 {
            if sl.bits & f & 0xF != 0 {
                taken += 1;
            }
            continue;
        }
        if !in_junction && f & flag2c::JUNCTION != 0 {
            break;
        }
        in_junction = false;
        if sl.bits & f & 0xF != 0 {
            taken += 1;
        }
        ordinary += 1;
    }
    let edge_no_gap = |v: &mut VehicleCore, acc: &mut bool| -> Option<Ahead> {
        match v.approach_edge(*d, b, 0) {
            Edge::Brake => *acc = false,
            Edge::Stop => {
                if tram {
                    v.state_4f = 0;
                }
                return Some(Ahead::Stop);
            }
            Edge::Clear => {
                v.cruise_target(top, ahead);
                *acc = true;
            }
        }
        None
    };
    if ordinary <= taken && (taken != 0 || ordinary != 0) {
        // the road behind the junction is full: give up the turn (0x47EF00), stop at the edge without gap
        if s.flags_140 & 0xC0 == 0xC0 {
            s.flags_140 &= !0x80;
            if s.junction >= 0 {
                jw.call(JOp::Requeue, s.junction, me, &mut s.flags_140);
            }
        }
        if let Some(r) = edge_no_gap(v, &mut acc) {
            return r;
        }
    }
    if s.flags_140 & 0x40 == 0 {
        v.flags_54 &= !0x78;
        let mut f = (s.flags_140 & !0xC) | (b30 & 0xC);
        f = match turn {
            0 => (f & !2) | 1,
            1 => (f & !1) | 2,
            2 => f & !3,
            _ => f,
        };
        // `(b30 & 0xFFE0) >> 5` in the original (11 bits); a Fan large city's index has 14 (run 81 g)
        let idx = (b30 >> 5) & crate::map_size::MapSize::of_city(&jw.game.city).junction_index_mask();
        if let Some(Some(j)) = jw.game.city.slots.get(idx as usize) {
            f = junction_lane(j.kind, f, Pos { x: pos.0, y: pos.1, sx: v.sub_x, sy: v.sub_y });
        }
        s.flags_140 = f;
        s.junction = idx as i32;
    }
    if s.junction >= 0 && !jw.call(JOp::Enter, s.junction, me, &mut s.flags_140) {
        if let Some(r) = edge_no_gap(v, &mut acc) {
            return r;
        }
    }
    Ahead::Done(acc)
}

/// `Vehicle_move` 0x6121F0 after a step that ends on another tile: slot 0 off its tile (0x614040), the tile lists
/// (vtable `+4`: leave, join at the head of the new tile), `Vehicle_fill_slots` 0x6145C0 (one `rand()` when there
/// is no vehicle ahead), `Junction_leave` 0x47C910 when it says so. `+0x124` follows from the position.
#[allow(clippy::too_many_arguments)]
pub fn on_tile_change(
    s: &mut SlotState,
    p: Pos,
    queue: &[Waypoint],
    map: &mut Map,
    tiles: &mut TilePeople,
    jw: &mut JWorld,
    rng: &mut GameRng,
    me: ObjId,
    me_class: u8,
    me_state: u8,
) {
    slots::slot0_release(s, p, queue, map);
    tiles.leave(me);
    tiles.join(me, p.x, p.y);
    refill(s, p, queue, map, tiles, jw, rng, me, me_class, me_state);
}

/// The slot calls of `Vehicle_set_destination` 0x618360 (none when start and target share a tile, see
/// `vehicle_run::plan_step`): 0x614040 with the
/// queue before the route (`old`), 0x6145C0 with the new one at the end (after the destination marks).
#[allow(clippy::too_many_arguments)]
pub fn set_destination_slots(
    s: &mut SlotState,
    p: Pos,
    old: &[Waypoint],
    queue: &[Waypoint],
    map: &mut Map,
    tiles: &TilePeople,
    jw: &mut JWorld,
    rng: &mut GameRng,
    me: ObjId,
    me_class: u8,
    me_state: u8,
) {
    slots::slot0_release(s, p, old, map);
    refill(s, p, queue, map, tiles, jw, rng, me, me_class, me_state);
}

/// `Vehicle_fill_slots` 0x6145C0 and `Junction_leave` 0x47C910 when it says so.
#[allow(clippy::too_many_arguments)]
pub fn refill(
    s: &mut SlotState,
    p: Pos,
    queue: &[Waypoint],
    map: &mut Map,
    tiles: &TilePeople,
    jw: &mut JWorld,
    rng: &mut GameRng,
    me: ObjId,
    me_class: u8,
    me_state: u8,
) {
    let leave = {
        let slots_tbl = &jw.game.city.slots;
        let jkind = |i: u16| slots_tbl.get(usize::from(i)).and_then(|s| s.as_ref()).map(|s| s.kind);
        let objects: &[Object] = jw.objects;
        let mut objs = |x: i32, y: i32| tile_objects(tiles, objects, me, me_class, me_state, x, y);
        slots::fill_slots(s, p, queue, map, &jkind, &mut objs, rng)
    };
    if let Some(j) = leave {
        let mut f = s.flags_140;
        jw.call(JOp::Leave, j, me, &mut f);
        s.flags_140 = f;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_round_trips() {
        for b in 0..=255u8 {
            assert_eq!(pack_140(unpack_140(b)), b);
            for c in 0..=255u8 {
                assert_eq!(pack_slot_bits(unpack_slot_bits([b, c]), [b, c]), [b, c]);
            }
        }
        // loader 0x610430: +0x140 bits 0–1 from the saved bits 6–7, bit 7 from bit 0
        assert_eq!(unpack_140(0xC1), 0x83);
        assert_eq!(unpack_slot_bits([0x5A, 0x3F]), 0x5A | 0x100 | 0x1F << 11);
    }

    #[test]
    fn lanes_by_kind_and_side() {
        let p = |x, y, sx, sy| Pos { x, y, sx, sy };
        // kind 0, side 0, x % 5 == 1, sub x below / above 0x30
        assert_eq!(junction_lane(0, 0, p(6, 0, 0x10, 0)), 0x10);
        assert_eq!(junction_lane(0, 0, p(6, 0, 0x40, 0)), 0x20);
        // side 2 (bits 2–3 = 2), x % 5 == 3
        assert_eq!(junction_lane(0, 8, p(8, 0, 0x10, 0)), 8 | 0x20);
        // kinds 1–3 side 1: lane 0; kinds 4–6 side 1 by y
        assert_eq!(junction_lane(2, 4 | 0x30, p(0, 7, 0, 0)), 4);
        assert_eq!(junction_lane(5, 4, p(0, 7, 0, 0)), 4 | 0x30);
        assert_eq!(junction_lane(9, 0x30, p(7, 7, 0, 0)), 0);
        assert_eq!(junction_lane(16, 0x30, p(7, 7, 0, 0)), 0x30);
    }
}

#[cfg(test)]
mod slot_pack_tests {
    use super::*;

    /// A slot's `+0x88` word and its two saved bytes (0x610430, `Vehicle_slots_save`): byte 0 holds bits 0-7, byte 1
    /// bit 0 holds bit 8 and bits 1-5 hold bits 11-15; the turn bits 9-10 are not saved and bits 6-7 of byte 1 are not
    /// read, so they survive from the old byte. A transposed bit moves a lane mask to another lane.
    #[test]
    fn slot_bits_round_trip_and_keep_the_unread_bits() {
        for v in [0u32, 0xF, 1 << 8, 0x1F << 11, 0xFFFF, 0x0F | 1 << 8 | 0x1F << 11] {
            let bytes = pack_slot_bits(v, [0, 0]);
            assert_eq!(unpack_slot_bits(bytes), v & (0xFF | 1 << 8 | 0x1F << 11), "bits {v:#x}");
        }
        // byte 0 is bits 0-7 as they are; bit 8 is byte 1 bit 0; bits 11-15 are byte 1 bits 1-5
        assert_eq!(pack_slot_bits(0xFF, [0, 0]), [0xFF, 0]);
        assert_eq!(pack_slot_bits(1 << 8, [0, 0]), [0, 1]);
        assert_eq!(pack_slot_bits(1 << 11, [0, 0]), [0, 2]);
        assert_eq!(pack_slot_bits(0x1F << 11, [0, 0]), [0, 0x3E]);
        // the unread high bits of byte 1 come from the old byte, everything else from the word
        assert_eq!(pack_slot_bits(0x0101, [0xAA, 0xC0]), [0x01, 0xC1]);
        // the turn bits 9-10 are dropped by the round trip
        assert_eq!(unpack_slot_bits(pack_slot_bits(3 << 9, [0, 0])), 0);
    }
}
