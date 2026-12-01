// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 34 L: the new city's elevated train (game `+0x218`, save type 0x09) and its four carriages (type 0x0A) as
//! `Economy_new` makes them in the railway phase ([`super::rail`]):
//!
//! 1. `Train09_ctor` 0x52B230: `Vehicle_ctor` 0x60FCA0 for the train and `Carriage0A_ctor` 0x725C50 (a
//!    `Vehicle_ctor`) for each carriage, one draw each: the colour, bits 3-6 of `+0x54`. Train: sprite 15, model
//!    template `+0x120` = game `+0x251D` (`+0x48` = its byte 4), `+0x170` = 100, `+0x175` = `+0x176` = 0x3C;
//!    carriage: sprite 6, template game `+0x2528` (`+0x48` = its byte 4), `+0x164` = `+0x165` = 0 (not saved).
//!    Then `Train09_reenter(1)` 0x52B680 (two draws, five object ids of game `+0x16F4`), the start at the middle
//!    row (one draw), and the constructor clears `+0x164 / +0x168 / +0x16C / +0x172 / +0x174 / +0x178 / +0x17C /
//!    +0x190` again.
//! 2. `0x52B820(row)` (one draw): `+0x16C` = the station row (`h / 2` without a railway); skipped when the station
//!    search used all its `2·h` tries, so the row stays 0.
//! 3. After the railway blocks `Train09_reenter(1)` again: running (`+0x174` = 2, speed 8) southwards from the top
//!    edge of the rail column (`x` = game `+0x2DC` · 5 + 2, `y` = 0, sub-tile (0x30, 0)), 2-4 carriages, the stop
//!    point from the station row with `rand() & 0x1F` jitter, five new ids (train, then carriages 0..3).
//!
//! The re-entry is the verified tick port [`crate::tick::train::train_reenter`]. Fields the constructors leave
//! (entity position (−1, −1, 0x30, 0x30), tile slots, `+0x128` = −1, ...) as [`crate::goods_delivery::new_truck`].

use crate::rng::GameRng;
use crate::tick::train::{train_reenter, Carriage, Pos, Train, TrainEnv};
use formats::save::objects::vehicle::{Train as TrainRec, TrainCarriage, Vehicle};
use formats::save::objects::Fixed;

/// The train and carriages in the tick's terms (the colour draws are in their `flags`, `+0x54` bits 3-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NewTrain {
    pub train: Train,
    pub cars: [Carriage; 4],
    /// Run 34 L: `true` after the second `Train09_reenter(1)` ([`NewTrain::reenter`]).
    pub reentered: bool,
}

/// The re-entry's environment; only the ids and the template bytes are used for a train entering southwards (the
/// column is applied by [`NewTrain::records`]).
fn env<'a>(next_id: &'a mut u32, on_map: &'a dyn Fn(i16, i16) -> bool, frames: &'a dyn Fn(u8) -> u8) -> TrainEnv<'a> {
    TrainEnv {
        blocks_h: 0,
        column: 0,
        next_id,
        on_map,
        train_frames: frames,
        carriage_frames: frames,
        train_template4: 0,
        carriage_template4: 0,
    }
}

impl NewTrain {
    /// `Train09_ctor` 0x52B230 with its object ids from `next_id` (train, then carriages 0..3), then `0x52B820(row)`
    /// when `station_row` is given: 8 draws, 9 with the row.
    pub fn ctor(rng: &mut GameRng, station_row: Option<i32>, next_id: &mut u32) -> NewTrain {
        let mut t = Train::default();
        let mut cars = [Carriage::default(); 4];
        // Vehicle_ctor: (rand() << 3) & 0x78 into +0x54 (train, then carriages 0..3)
        t.flags = ((rng.next() << 3) & 0x78) as u32;
        for c in cars.iter_mut() {
            c.flags = ((rng.next() << 3) & 0x78) as u32;
        }
        t.dwell = 100;
        (t.accel_wait, t.brake_wait) = (0x3C, 0x3C);
        let (on_map, frames) = (|_: i16, _: i16| true, |_: u8| 1u8);
        train_reenter(&mut t, &mut cars, 1, &mut env(next_id, &on_map, &frames), rng);
        // the start at the middle row (`+0x178` = 1: `+0x164` = `+0x168` − jitter − 0x268), cleared right after
        rng.next();
        t.speed = 0;
        t.dir = 0;
        t.stopped = 0;
        t.carriages = 0;
        t.stop_at = 0;
        t.station_row = 0;
        t.creep_to = 0;
        t.state = 0;
        let mut nt = NewTrain { train: t, cars, reentered: false };
        if let Some(row) = station_row {
            nt.set_row(rng, row);
        }
        nt
    }

    /// `0x52B820(row)` 0x52B820: `+0x16C` = row and the stop points for the current direction (1 draw).
    pub fn set_row(&mut self, rng: &mut GameRng, row: i32) {
        let t = &mut self.train;
        t.station_row = row;
        let n = i32::from(t.carriages);
        if t.dir != 0 {
            t.creep_to = (n - 4) * 0x42 + row * 0x1E0;
            t.stop_at = t.creep_to - (rng.next() & 0x1F) - 0x268;
        } else {
            t.creep_to = n * -0x42 + 0x2E8 + row * 0x1E0;
            t.stop_at = (rng.next() & 0x1F) + t.creep_to + 0x268;
        }
    }

    /// `Train09_reenter(1)` 0x52B680 (2 draws), ids from `next_id`.
    pub fn reenter(&mut self, rng: &mut GameRng, next_id: &mut u32) {
        let (on_map, frames) = (|_: i16, _: i16| true, |_: u8| 1u8);
        train_reenter(&mut self.train, &mut self.cars, 1, &mut env(next_id, &on_map, &frames), rng);
        self.reentered = true;
    }

    /// The save records of the train and its carriages (the World keeps the carriages as the train's child
    /// objects: the train record's own `carriages` stay empty). `column` = game `+0x2DC` (the rail column, the map
    /// width without a railway); `templates` = the vehicle model templates of chunk 14 (11 bytes each; the train's
    /// is the sixth, the carriage's the seventh).
    pub fn records(&self, column: i32, templates: &[u8]) -> (TrainRec, [TrainCarriage; 4]) {
        let tpl4 = |k: usize| templates.get(k * 11 + 4).copied().unwrap_or(0);
        let mut t = self.train;
        // the entering train's column (`Train09_reenter` with `+0x178` ≠ 0: y = 0 from the top edge)
        t.pos.x = (column as i16).wrapping_mul(5).wrapping_add(2);
        t.f48 = tpl4(5);
        let vehicle = |kind: u8, sprite: u16, pos: Pos, f0e: u8, f0f: u8, f10: u8, flags: u32, f48: u8, id: u32| {
            let mut v: Vehicle = crate::goods_delivery::new_truck(0, sprite).base;
            v.base.kind = kind;
            if kind == 9 {
                v.base.pos = formats::save::objects::Pos { x: pos.x, y: pos.y, f_4: pos.sub_x as u8, f_5: pos.sub_y as u8 };
            }
            (v.base.f_0e, v.base.f_0f, v.base.f_10) = (f0e, f0f, f10);
            v.b_0 = crate::tick::vehicle_run::pack_54(flags);
            v.f_48[0] = f48;
            v.f_64.0[7] = id;
            v
        };
        let rec = TrainRec {
            base: vehicle(9, 15, t.pos, t.facing, t.frame, t.facing2, t.flags, t.f48, t.id),
            f_164: t.stop_at as u32,
            f_168: t.creep_to as u32,
            f_16c: t.station_row as u32,
            f_170: t.dwell as u16,
            f_172: t.speed as u16,
            f_174: t.state,
            f_175: t.accel_wait,
            f_176: t.brake_wait,
            f_178: t.dir,
            f_17c: t.stopped,
            f_190: t.carriages,
            carriages: Fixed(vec![]),
        };
        let cars = self.cars.map(|c| TrainCarriage { base: vehicle(0x0A, 6, c.pos, c.facing, c.frame, 0, c.flags, tpl4(6), c.id) });
        (rec, cars)
    }
}
