// SPDX-License-Identifier: GPL-3.0-or-later
//! The tile slots of a vehicle (`+0x84 + 12·i`, i < 12; docs/systems/vehicles.md "Tile slots"): the tiles of the
//! path ahead with their lane masks, the lane counters of the street tiles, and the vehicle ahead.
//!
//! - `Vehicle_slot_lanes` 0x614100 ([`slot_lanes`]): the lane mask (bits 0–3) of one slot tile.
//! - `Vehicle_fill_slots` 0x6145C0 ([`fill_slots`]): rebuild the 12 slots from the position along the way-point
//!   queue; lane counters down (0x614400) for the old slots and up (0x6144D0) for the new ones, slot 0's lane bits
//!   set on its tile (0x614340), the vehicle ahead `+0x148` (else one `rand()` for the stopping gap, bits 3–6 of
//!   `+0x54`), and leaving the junction when slot 0 is no junction tile any more (0x47C910 — the caller's part).
//!
//! Verified in the emulator on saved maps (`tools/slotcase.py`, test `tests/vehicle_slots_saves.rs`).

use crate::behaviour::Pos;
use crate::map::{flag2c, kind, Map};
use crate::path::Waypoint;
use crate::rng::GameRng;

/// One tile slot (12 bytes): `+0` x, `+1` y (bytes; 0xFF = no slot: u16 and [`NO_SLOT`] here since run 82 b, the
/// Fan large city's V2 layout, `formats::save::objects::CoordOr`), `+4` bits (0–3 lane mask, 9–10 turn: 0 straight
/// on, 1 / 2 the two turns), `+8` the tile when it is a street tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub x: u16,
    pub y: u16,
    pub bits: u32,
    pub tile: bool,
}

/// A free tile slot's x / y (the original's byte 0xFF).
pub const NO_SLOT: u16 = formats::save::POS_NONE;

impl Default for Slot {
    fn default() -> Slot {
        Slot { x: NO_SLOT, y: NO_SLOT, bits: 0, tile: false }
    }
}

impl Slot {
    pub fn lanes(&self) -> u32 {
        self.bits & 0xF
    }
    pub fn turn(&self) -> u32 {
        (self.bits >> 9) & 3
    }
}

/// The vehicle fields the slot code reads and writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotState {
    pub slots: [Slot; 12],
    /// `+0x144`: how many slots count (5, or 9 when a slot lies on a junction of kind 0–6).
    pub count: u8,
    pub flags_54: u32,
    pub flags_140: u32,
    pub flags_158: u32,
    /// `+0x128`: the junction the vehicle is queued at, −1 none.
    pub junction: i32,
    /// `+0x148`: the vehicle ahead (caller's id).
    pub ahead: Option<u32>,
}

impl Default for SlotState {
    fn default() -> SlotState {
        SlotState { slots: [Slot::default(); 12], count: 0, flags_54: 0, flags_140: 0, flags_158: 0, junction: -1, ahead: None }
    }
}

/// An object in a tile's object list (tile `+0x20`, next `+0x14`), in list order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileObj {
    /// `+0x0A` class type (vehicles: 8 tram, 0x0C truck, 0x0D car).
    pub class: u8,
    /// `+0x4F` drive state (0 = standing).
    pub state_4f: u8,
    pub id: u32,
}

/// `(v ≥ 0x30) ? base : base + mask` (bytes) — the `CMP v,0x30; SETGE; DEC; AND mask; ADD base` of 0x614100.
fn ge(v: i8, base: u8, mask: u8) -> u8 {
    if v >= 0x30 {
        base
    } else {
        base.wrapping_add(mask)
    }
}

/// `Vehicle_slot_lanes` 0x614100(pos, dx, dy, wp): the lane mask of a slot tile at `p` driven along (dx, dy), with
/// `wp` the next kind-0 way-point (its direction and sub-tile pick the lane after a turn).
pub fn slot_lanes(p: Pos, dx: i8, dy: i8, wp: Option<&Waypoint>) -> u8 {
    let Some(w) = wp else {
        return if dx != 0 { ge(p.sy, 10, 0xFB) } else { ge(p.sx, 6, 3) };
    };
    let (wsx, wsy) = (w.pos.sx, w.pos.sy);
    if dx != 0 {
        if w.dx != 0 {
            return ge(wsy, 10, 0xFB);
        }
        if dx < 0 {
            if p.sy < 0x30 {
                if w.dy < 0 {
                    4 + u8::from(wsx < 0x30)
                } else {
                    ge(wsx, 6, 7)
                }
            } else if w.dy > 0 {
                ge(wsx, 2, 8)
            } else {
                ge(wsx, 6, 5)
            }
        } else if p.sy < 0x30 {
            if w.dy < 0 {
                ge(wsx, 5, 0xFC)
            } else {
                ge(wsx, 7, 2)
            }
        } else if w.dy > 0 {
            ge(wsx, 10, 0xFE)
        } else {
            ge(wsx, 14, 0xFB)
        }
    } else {
        if w.dy != 0 {
            return ge(wsx, 6, 3);
        }
        if dy < 0 {
            if p.sx < 0x30 {
                if w.dx < 0 {
                    8 + u8::from(wsy < 0x30)
                } else {
                    ge(wsy, 10, 3)
                }
            } else if w.dx > 0 {
                ge(wsy, 2, 4)
            } else {
                ge(wsy, 10, 0xFD)
            }
        } else if p.sx < 0x30 {
            if w.dx < 0 {
                ge(wsy, 9, 0xF8)
            } else {
                ge(wsy, 11, 0xFA)
            }
        } else if w.dx > 0 {
            ge(wsy, 6, 0xFE)
        } else {
            ge(wsy, 14, 0xF7)
        }
    }
}

/// The turn (bits 9–10 of a slot) from the run (dx, dy) into the next way-point `w`: 0 straight on, else 1 / 2.
fn turn_of(dx: i8, dy: i8, w: &Waypoint) -> u32 {
    if dx == 0 {
        if w.dy != 0 {
            0
        } else if dy < 1 {
            u32::from(0 < w.dx) + 1
        } else {
            u32::from(w.dx < 0) + 1
        }
    } else if w.dx == 0 {
        if dx < 1 {
            u32::from(w.dy < 0) + 1
        } else {
            u32::from(0 < w.dy) + 1
        }
    } else {
        0
    }
}

/// The street tile at (x, y) (`Map_tile_at` 0x664D50 and the tile's slot `+0x20` = its kind, 0 for streets).
fn road(map: &Map, x: i32, y: i32) -> bool {
    map.kind_at(x, y) == Some(kind::STREET)
}

/// The four 4-bit lane counters of `+0x2C`: lane bit 4 → bits 8–11, 1 → 12–15, 2 → 16–19, 8 → 20–23.
const COUNTERS: [(u32, u32); 4] = [(4, 8), (1, 12), (8, 20), (2, 16)];

/// `Vehicle_slots_count_down` 0x614400 (`up` = false) / `_count_up` 0x6144D0 (`up` = true): for the slots before
/// `count` (at least slot 0; stop at a slot with x = [`NO_SLOT`]), the counters of the slot's street tile by its lane mask
/// (down not below 0, up not above 15).
pub fn count_slots(s: &SlotState, map: &mut Map, up: bool) {
    for (i, sl) in s.slots.iter().enumerate() {
        if i > 0 && i >= usize::from(s.count) {
            break;
        }
        if sl.x == NO_SLOT {
            return;
        }
        if !sl.tile {
            continue;
        }
        let mut t = map.tile_mut(i32::from(sl.x), i32::from(sl.y)).expect("slot tile");
        for (bit, sh) in COUNTERS {
            if sl.bits & bit == 0 {
                continue;
            }
            let c = (t.flags2c >> sh) & 0xF;
            let n = if up { if c == 0xF { continue } else { c + 1 } } else if c == 0 { continue } else { c - 1 };
            t.flags2c = (t.flags2c & !(0xF << sh)) | (n << sh);
        }
    }
}

/// `Vehicle_slot0_take` 0x614340: slot 0's lane bits onto its tile's `+0x2C`; when the first way-point is a lane
/// change (kind 1, maneuver 10 / 11) to another column / row, the vehicle's own tile (`pos`) gets the other lane
/// bits (`~lanes & 0xF`).
pub fn slot0_take(s: &SlotState, pos: Pos, queue: &[Waypoint], map: &mut Map) {
    let s0 = s.slots[0];
    if !s0.tile {
        return;
    }
    map.tile_mut(i32::from(s0.x), i32::from(s0.y)).unwrap().flags2c |= s0.lanes();
    let Some(w) = queue.first() else { return };
    if w.kind != 1 || w.b9 != 0 || (w.b8 != 10 && w.b8 != 11) {
        return;
    }
    let same = if w.dx == 0 { w.pos.x == pos.x } else { w.pos.y == pos.y };
    if same || !road(map, i32::from(pos.x), i32::from(pos.y)) {
        return;
    }
    map.tile_mut(i32::from(pos.x), i32::from(pos.y)).unwrap().flags2c |= !s0.bits & 0xF;
}

/// `Vehicle_slot0_release` 0x614040 (the inverse of [`slot0_take`]): slot 0's lane bits off its tile's `+0x2C`;
/// with a leading lane change to another column / row, the vehicle's own tile keeps only slot 0's lane bits.
pub fn slot0_release(s: &SlotState, pos: Pos, queue: &[Waypoint], map: &mut Map) {
    let s0 = s.slots[0];
    if !s0.tile {
        return;
    }
    map.tile_mut(i32::from(s0.x), i32::from(s0.y)).unwrap().flags2c &= !s0.lanes();
    let Some(w) = queue.first() else { return };
    if w.kind != 1 || w.b9 != 0 || (w.b8 != 10 && w.b8 != 11) {
        return;
    }
    let same = if w.dx == 0 { w.pos.x == pos.x } else { w.pos.y == pos.y };
    if same || !road(map, i32::from(pos.x), i32::from(pos.y)) {
        return;
    }
    map.tile_mut(i32::from(pos.x), i32::from(pos.y)).unwrap().flags2c &= s0.bits | 0xFFFF_FFF0;
}

/// `Vehicle_fill_slots` 0x6145C0 (this = vehicle at `pos` with way-point queue `queue`). `junction_kind(i)` = byte 0
/// of junction `i` of the game table `+0x6F78`; `objects(x, y)` = the objects on a tile in list order. Returns the
/// junction the vehicle leaves (`Junction_leave` 0x47C910 on game `+0x6F78[i]`, to be run by the caller; `+0x128`
/// is set to −1 here).
pub fn fill_slots(
    s: &mut SlotState,
    pos: Pos,
    queue: &[Waypoint],
    map: &mut Map,
    junction_kind: &dyn Fn(u16) -> Option<u8>,
    objects: &mut dyn FnMut(i32, i32) -> Vec<TileObj>,
    rng: &mut GameRng,
) -> Option<i32> {
    let on_junction = |map: &Map, sl: &Slot| {
        sl.tile && map.tile(i32::from(sl.x), i32::from(sl.y)).is_some_and(|t| t.flags2c & flag2c::JUNCTION != 0)
    };
    // Measured, not read: the original's `Vehicle_fill_slots` also lets a queued vehicle go (`Junction_leave`) when
    // slot 0 was no junction tile before the call either (a vehicle that joined the queue of the junction ahead from
    // the tile next to it and then drove on beside it; Scenario 1 with a set-up business, week tick 11,218: the
    // original's junction queue loses it, the old condition (slot 0 on a junction tile) kept it for good). One such
    // event in a week of 22,000 queued fills; every other measured week is unchanged.
    let was_queued = s.flags_140 & 0x40 != 0;
    count_slots(s, map, false);
    s.count = 5;
    let nth = |i: usize| queue.get(i);
    let next0 = |i: usize| {
        let mut i = i;
        loop {
            i += 1;
            match nth(i) {
                None => return (i, None),
                Some(w) if w.kind == 0 => return (i, Some(w)),
                _ => {}
            }
        }
    };
    let mut p = pos;
    let mut idx = 0usize;
    let mut wp = nth(0);
    if let Some(w0) = wp {
        if w0.kind == 1 && w0.b9 == 0 && (w0.b8 == 10 || w0.b8 == 11) {
            if w0.dx == 0 {
                p.x = w0.pos.x;
                p.sx = w0.pos.sx;
            } else {
                p.y = w0.pos.y;
                p.sy = w0.pos.sy;
            }
        }
        while let Some(w) = wp {
            if w.kind == 0 {
                break;
            }
            idx += 1;
            wp = nth(idx);
        }
    }
    let mut n = 0usize;
    if let Some(w) = wp {
        let (mut dx, mut dy) = (w.dx, w.dy);
        let mut wt = w.pos;
        let mut turn = 0u32;
        loop {
            n += 1;
            let lanes;
            if wt.x == p.x && wt.y == p.y {
                p = wt;
                let (i2, nw) = next0(idx);
                let corner = nw.is_some_and(|nw| {
                    nw.dx != dx && nw.dy != dy && ((dx != 0 && nw.pos.x != wt.x) || (dy != 0 && nw.pos.y != wt.y))
                });
                if corner {
                    // The run goes on one tile past the way-point's end before the turn.
                    wt.x += i16::from(dx);
                    wt.y += i16::from(dy);
                    wp = nth(idx);
                    lanes = slot_lanes(p, dx, dy, wp);
                    if n == 1 {
                        turn = 0;
                    } // else: the turn of the previous slot stays (as the original)
                } else {
                    idx = i2;
                    wp = nw;
                    lanes = slot_lanes(p, dx, dy, wp);
                    match nw {
                        None => {
                            turn = 0;
                            dx = 0;
                            dy = 0;
                        }
                        Some(nw) => {
                            wt = nw.pos;
                            turn = turn_of(dx, dy, nw);
                            dx = nw.dx;
                            dy = nw.dy;
                        }
                    }
                }
            } else {
                turn = 0;
                lanes = slot_lanes(p, dx, dy, wp);
            }
            let sl = &mut s.slots[n - 1];
            sl.x = p.x as u16;
            sl.y = p.y as u16;
            sl.bits = (sl.bits & !0xF) | u32::from(lanes & 0xF);
            sl.bits = (sl.bits & !0x600) | ((turn << 9) & 0x600);
            sl.tile = road(map, i32::from(p.x), i32::from(p.y));
            if sl.tile {
                let t = map.tile(i32::from(p.x), i32::from(p.y)).unwrap();
                if t.flags2c & flag2c::JUNCTION != 0 {
                    // a missing junction object would crash the original (null read): not reachable (run 48 a): every
                    // tile with the junction flag gets the object of its `+0x30` index when the map is made (0x673970
                    // makes it when missing; a save stores that table and the loader sets the flag only with the stored
                    // index), and nothing deletes junction objects in play.
                    if junction_kind((t.bits30 >> 5) as u16).is_some_and(|k| k <= 6) && s.count < 9 {
                        s.count = 9;
                    }
                }
            }
            p.x = p.x.wrapping_add(i16::from(dx));
            p.y = p.y.wrapping_add(i16::from(dy));
            if n > 11 || wp.is_none() {
                break;
            }
        }
    }
    for sl in s.slots.iter_mut().skip(n) {
        sl.x = NO_SLOT;
        sl.y = NO_SLOT;
        sl.tile = false;
        sl.bits &= !0xF;
    }
    count_slots(s, map, true);
    slot0_take(s, pos, queue, map);
    // The vehicle ahead: on slots 1 and 2 whose lanes meet the tile's lane bits, the first tram / truck / car of
    // the tile's list (dropped again when it stands, +0x4F == 0). The walk goes on over the slots before `count`
    // until one is found (and to the end with +0x158 bit 2).
    s.ahead = None;
    let cnt = usize::from(s.count);
    let mut k = 1usize;
    'walk: loop {
        let sl = loop {
            if k >= cnt {
                break 'walk;
            }
            k += 1;
            let sl = s.slots[k - 1];
            if sl.x == NO_SLOT || !sl.tile {
                continue;
            }
            let f = map.tile(i32::from(sl.x), i32::from(sl.y)).unwrap().flags2c;
            if sl.bits & f & 0xF != 0 {
                break sl;
            }
        };
        for o in objects(i32::from(sl.x), i32::from(sl.y)) {
            if matches!(o.class, 8 | 0x0C | 0x0D) && s.ahead.is_none() && k < 4 {
                s.ahead = (o.state_4f != 0).then_some(o.id);
            }
        }
        if s.ahead.is_some() && s.flags_158 & 4 == 0 {
            break;
        }
    }
    if s.ahead.is_none() {
        let r = rng.next() as u32;
        s.flags_54 = (s.flags_54 & !0x78) | ((r << 3) & 0x78);
    }
    if was_queued && s.junction >= 0 && !on_junction(map, &s.slots[0]) {
        let j = s.junction;
        s.junction = -1;
        return Some(j);
    }
    None
}

/// The tile part of 0x618CD0 (vehicle vtable slot `+8`, "remove from the world", in all 7 vehicle vtables
/// 0x77EAA0 .. 0x7821F0; only when `*g_game != 0`): after `Entity_unlink_from_map` 0x712810,
/// `Vehicle_slot0_release` 0x614040 ([`slot0_release`]), `Vehicle_slots_count_down` 0x614400 ([`count_slots`]),
/// the destination tile `+0x12C / +0x12E` loses its marks: `+0x2C &= ~0xE0` (three stores from the old value, the
/// last clearing 0x20 | 0x40 | 0x80 counts). Then `Entity_leave_tile_list` 0x7127B0 (the vehicle off its tile
/// list, virtual `+0x34`, and `Tile_remove_body`; then `List_append_unique` 0x45ED70 with `ECX` = game + 0x24, the
/// list of retired objects that `World_cleanup_week` deletes: raw bytes at 0x7127EE, re/names_vehicle15.csv).
/// Code-read; the slot functions have their own emulator goldens. Not called in the tick: every caller of the
/// vehicle slot `+8` is weekly or planning (run 50 a2, [`super::super::vehicle_leave`]); those paths delete
/// vehicles with `World::remove_object` without their slots (docs/systems/unlink_callers.md).
pub fn leave_world(s: &SlotState, pos: Pos, queue: &[Waypoint], dest: (i32, i32), map: &mut Map) {
    slot0_release(s, pos, queue, map);
    count_slots(s, map, false);
    if let Some(mut t) = map.tile_mut(dest.0, dest.1) {
        t.flags2c &= !0xE0;
    }
}

#[cfg(test)]
mod fill_tests {
    use super::*;
    use crate::map::{Block, Tile};

    fn street_map() -> Map {
        Map {
            blocks_w: 1,
            blocks_h: 1,
            blocks: vec![Block::default()],
            tiles: vec![Tile::default(); 25],
            quarters: vec![],
            bands: vec![],
            g_2dc: 0,
            doors: vec![],
            sync: Default::default(),
            kinds: Default::default(),
            moved_xy: Default::default(),
        }
    }

    /// A vehicle queued at a junction whose slot 0 never was a junction tile leaves the queue when it drives on
    /// (the junction is returned for `Junction_leave`, `+0x128` is cleared).
    #[test]
    fn queued_vehicle_beside_the_junction_leaves_when_it_drives_on() {
        let mut map = street_map();
        let mut s = SlotState::default();
        s.junction = 3;
        s.flags_140 = 0xC0;
        s.slots[0] = Slot { x: 1, y: 2, bits: 5, tile: true };
        let pos = Pos { x: 2, y: 2, sx: 20, sy: 24 };
        let wp = Waypoint { kind: 0, pos: Pos { x: 4, y: 2, sx: 20, sy: 24 }, b8: 0, b9: 0, dx: 1, dy: 0 };
        let mut rng = GameRng::new(1);
        let left = fill_slots(&mut s, pos, &[wp], &mut map, &|_| Some(0), &mut |_, _| vec![], &mut rng);
        assert_eq!(left, Some(3));
        assert_eq!(s.junction, -1);
    }

    /// Not queued (bit 6 clear): nothing to leave.
    #[test]
    fn unqueued_vehicle_keeps_its_junction_field() {
        let mut map = street_map();
        let mut s = SlotState::default();
        s.junction = 3;
        s.flags_140 = 0x80;
        s.slots[0] = Slot { x: 1, y: 2, bits: 5, tile: true };
        let pos = Pos { x: 2, y: 2, sx: 20, sy: 24 };
        let wp = Waypoint { kind: 0, pos: Pos { x: 4, y: 2, sx: 20, sy: 24 }, b8: 0, b9: 0, dx: 1, dy: 0 };
        let mut rng = GameRng::new(1);
        assert_eq!(fill_slots(&mut s, pos, &[wp], &mut map, &|_| Some(0), &mut |_, _| vec![], &mut rng), None);
    }
}
