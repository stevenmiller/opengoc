// SPDX-License-Identifier: GPL-3.0-or-later
//! Case 2 of `Vehicle_move` 0x6121F0: a kind-2 way-point (stop on the tile and take it), helper waypt2.
//!
//! The vehicle stands on its tile (the position is not changed here, so the tile-list update of the original's
//! "position changed" branch does not run):
//! 1. tile not yet taken (`+0x2C` bit 0x80 clear): slot 0 off its tile (0x614040), lane counters down (0x614400);
//!    the tile gets 0x80 and loses 0x40 (an owned vehicle: 0x60); `+0x4F` = 0; an owned vehicle whose `+0x60` bit 6
//!    is clear lets its passengers out (people of the types 0x12, 0x14, 0x1A-0x1C, 0x1E, 0x1F: vtable `+0x5C(0, 6)`;
//!    reported in [`StopOut::riders_out`], delivered by `car_riders::deliver_out`); drive plan of kind 4: a kind-3 way-point (stop for ever) at the vehicle's position is appended;
//! 2. way-point byte `+8` == 1: the wait `+9` counts down by the game speed; when it is below the speed: slot 0 is
//!    set up from the tile when it has none (x, y, lanes by street kind), and when the lane counters of the tile
//!    (the lanes of slot 0) sum to 0 the way-point is dropped, the tile loses 0x80, slot 0 is taken (0x614340), the
//!    lane counters go up (0x6144D0), wait `+0x5E` = 0x20 and `+0x158` bit 1 is cleared; else the stride is used up.
//!    `+0x54` bit 1 is cleared. Any other `+8`: stride used up, `+0x158` bit 1 cleared.
//!
//! The passengers are ported (run 51 a: the old "stub" note was stale): [`StopOut::riders_out`] goes to
//! `World::riders_out`, delivered at the end of the vehicle tick by `car_riders::deliver_out`. The original's
//! tile-list update for a changed position is not reached: the position was normalised when the loop started.

use super::people::Stubs;
use super::vehicle::slots::{count_slots, slot0_release, slot0_take, Slot, SlotState};
use super::vehicle_move::Mover;
use crate::behaviour::Pos;
use crate::map::{kind, Map};
use crate::path::Waypoint;

/// What the step did to the queue / stride.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StopOut {
    /// The stride left (`param_2`).
    pub d: i32,
    /// A way-point was appended at the back (plan kind 4).
    pub pushed: bool,
    /// The head was dropped.
    pub popped: bool,
    /// An owned vehicle took its tile: its passengers get out (`car_riders::deliver_out`).
    pub riders_out: bool,
    /// The way-point's `+8` is 1: the car waits here and drives on (else it stays for good).
    pub drives_on: bool,
}

/// The lane counters (`+0x2C` bits 8-11 / 12-15 / 16-19 / 20-23) of the lanes in `bits` (lane 4, 1, 2, 8).
fn lane_sum(f: u32, bits: u32) -> u32 {
    let mut n = 0;
    if bits & 4 != 0 {
        n += (f & 0xF00) >> 8;
    }
    if bits & 1 != 0 {
        n += (f & 0xF000) >> 12;
    }
    if bits & 8 != 0 {
        n += (f & 0xF0_0000) >> 20;
    }
    if bits & 2 != 0 {
        n += (f & 0xF_0000) >> 16;
    }
    n
}

/// Slot 0's lane bits by the street kind of its tile (original `+0x88`: clear and set, other kinds unchanged).
fn lanes_for(street_kind: u8, bits: u32) -> u32 {
    match street_kind {
        0 | 8 => bits & !9 | 6,
        1 | 9 => bits & !6 | 9,
        2 | 10 => bits & !0xA | 5,
        3 | 11 => bits & !5 | 0xA,
        _ => bits,
    }
}

/// One round of case 2 (`m.queue[0]` is the kind-2 way-point). `state` = `+0x4F`, `flags_60` = `+0x60`, `plan` = the
/// drive plan's kind, `speed` = game `+0x16D8`, `d` = the stride.
#[allow(clippy::too_many_arguments)]
pub fn stop_step(
    m: &mut Mover,
    pos: Pos,
    s: &mut SlotState,
    map: &mut Map,
    flags_60: u32,
    state: &mut u8,
    plan: Option<u8>,
    speed: u8,
    d: i32,
    _stubs: &mut Stubs,
) -> StopOut {
    let mut out = StopOut { d, pushed: false, popped: false, riders_out: false, drives_on: false };
    let (px, py) = (i32::from(pos.x), i32::from(pos.y));
    let tile_f = |map: &Map| map.tile(px, py).map_or(0, |t| t.flags2c);
    let owned = m.flags_54 & 4 != 0;
    if tile_f(map) & 0x80 == 0 {
        slot0_release(s, pos, &m.queue, map);
        count_slots(s, map, false);
        if let Some(mut t) = map.tile_mut(px, py) {
            t.flags2c = if owned { t.flags2c & !0x60 | 0x80 } else { t.flags2c & !0x40 | 0x80 };
        }
        *state = 0;
        if owned && flags_60 & 0x40 == 0 {
            out.riders_out = true;
        }
        if plan == Some(4) {
            m.queue.push(Waypoint { kind: 3, pos, b8: 0, b9: 0, dx: 0, dy: 0 });
            out.pushed = true;
        }
    }
    let Some(head) = m.queue.first().copied() else { return out };
    out.drives_on = head.b8 == 1;
    if head.b8 != 1 {
        out.d = 0;
        m.flags_158 &= !2;
        return out;
    }
    if head.b9 < speed {
        if !s.slots[0].tile {
            let t = map.tile(px, py);
            s.slots[0] = Slot {
                x: pos.x as u16,
                y: pos.y as u16,
                bits: lanes_for(t.map_or(0, |t| t.street_kind), s.slots[0].bits),
                tile: t.is_some_and(|t| t.kind == kind::STREET),
            };
        }
        if lane_sum(tile_f(map), s.slots[0].bits) == 0 {
            m.queue.remove(0);
            out.popped = true;
            if let Some(mut t) = map.tile_mut(px, py) {
                t.flags2c &= !0x80;
            }
            slot0_take(s, pos, &m.queue, map);
            count_slots(s, map, true);
            m.wait = 0x20;
            m.flags_158 &= !2;
        } else {
            out.d = 0;
        }
    } else {
        m.queue[0].b9 = head.b9 - speed;
        out.d = 0;
    }
    m.flags_54 &= !2;
    out
}

#[cfg(test)]
mod lane_tests {
    use super::*;

    /// The four lane counters of a street tile's `+0x2C` (bits 8-11 / 12-15 / 16-19 / 20-23 for the lanes 4, 1, 2, 8)
    /// as `Vehicle_slots_count_down` 0x614400 and `Vehicle_slots_count_up` 0x614340 read them. A swapped offset
    /// would move a whole lane's count, which the tile comparisons cannot see tile by tile.
    #[test]
    fn lane_sum_reads_the_four_counter_nibbles() {
        let f = (3 << 8) | (5 << 12) | (7 << 16) | (9 << 20);
        assert_eq!(lane_sum(f, 4), 3);
        assert_eq!(lane_sum(f, 1), 5);
        assert_eq!(lane_sum(f, 2), 7);
        assert_eq!(lane_sum(f, 8), 9);
        assert_eq!(lane_sum(f, 0xF), 24);
        assert_eq!(lane_sum(f, 0), 0);
        assert_eq!(lane_sum(0, 0xF), 0);
        // the lane bits 0-3 (a tile's lane masks) are not counters
        assert_eq!(lane_sum(0xF, 0xF), 0);
    }

    /// BUGS.md GX7: a sent car takes the tile it stands on, waits and drives on; one that parks takes its tile for good,
    /// perhaps beside its stop (seen in the original: a police car on (79, 85), sent to (79, 84)). Both let the
    /// passengers out; with the fix only the first keeps them on board.
    #[test]
    fn gx7_only_a_car_that_drives_on_keeps_its_passengers() {
        let at = Pos { x: 79, y: 85, sx: 48, sy: 48 };
        let near = Pos { x: 79, y: 84, sx: 72, sy: 72 };
        let far = Pos { x: 135, y: 60, sx: 48, sy: 48 };
        for (b8, stop, kept) in [(1, far, true), (0, near, false), (0, far, false), (1, at, false)] {
            let mut map = Map::from_spec("");
            let mut m = Mover { flags_54: 4, queue: vec![Waypoint { kind: 2, pos: at, b8, b9: b8, dx: 0, dy: 0 }], ..Default::default() };
            let mut state = 3;
            let o = stop_step(&mut m, at, &mut SlotState::default(), &mut map, 0, &mut state, Some(0), 1, 10, &mut Stubs::default());
            assert!(o.riders_out, "the original lets them out ({b8})");
            assert_eq!(o.drives_on, b8 == 1);
            assert!(!crate::car_riders::stays_on_board(false, o.drives_on, at, stop), "without the fix");
            assert_eq!(crate::car_riders::stays_on_board(true, o.drives_on, at, stop), kept, "way-point +8 {b8}, stop {stop:?}");
        }
    }

    /// `+0x88`'s lane bits by the tile's street kind (the original clears some lanes and sets others; the other
    /// kinds keep the bits): kinds 0 / 8 → 1 and 2, 1 / 9 → 4 and 8, 2 / 10 → 4 and 1, 3 / 11 → 2 and 8.
    #[test]
    fn lanes_for_maps_the_street_kind() {
        assert_eq!(lanes_for(0, 0), 6);
        assert_eq!(lanes_for(8, 0xF), 6);
        assert_eq!(lanes_for(1, 0), 9);
        assert_eq!(lanes_for(9, 0xF), 9);
        assert_eq!(lanes_for(2, 0), 5);
        assert_eq!(lanes_for(10, 0xF), 5);
        assert_eq!(lanes_for(3, 0), 0xA);
        assert_eq!(lanes_for(11, 0xF), 0xA);
        assert_eq!(lanes_for(4, 5), 5, "other kinds keep the bits");
        assert_eq!(lanes_for(0xFF, 3), 3);
    }
}
