// SPDX-License-Identifier: GPL-3.0-or-later
//! The elevated train (save type 0x09, game `+0x218`) and its carriages (type 0x0A): `Train09_tick` 0x52B8C0,
//! `Train09_move` 0x52B940, `Train09_reenter` 0x52B680 (docs/systems/object_update.md). **Verified** in the
//! emulator (tests below).
//!
//! Positions are in sub-units of 1/96 tile along y: `pos = y * 96 + sub`, `sub` = the signed byte `+9`.

use super::{carriage_tick, spark_flicker};
use crate::rng::GameRng;

/// The position block at `+4` of every map object (`Pos`): tile x, tile y, sub-tile x and y (signed bytes,
/// normally 0..95).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub x: i16,
    pub y: i16,
    pub sub_x: i8,
    pub sub_y: i8,
}

impl Pos {
    /// `0x609170`: carry sub-tile overflow (< 0 or > 95) into the tile coordinates.
    pub fn normalize(&mut self) {
        if self.sub_x > 0x5F || self.sub_x < 0 {
            let v = (i32::from(self.x) + 200) * 0x60 + i32::from(self.sub_x);
            self.x = ((v / 0x60) as i16).wrapping_sub(200);
            self.sub_x = (v % 0x60) as i8;
        }
        if self.sub_y > 0x5F || self.sub_y < 0 {
            let v = (i32::from(self.y) + 200) * 0x60 + i32::from(self.sub_y);
            self.y = ((v / 0x60) as i16).wrapping_sub(200);
            self.sub_y = (v % 0x60) as i8;
        }
    }

    /// Position along y in sub-units.
    pub fn along_y(&self) -> i32 {
        i32::from(self.y) * 0x60 + i32::from(self.sub_y)
    }
}

/// A train carriage (type 0x0A); only the fields the train code touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Carriage {
    pub pos: Pos,
    /// `+0x0E` facing, `+0x0F` frame.
    pub facing: u8,
    pub frame: u8,
    /// `+0x54` (bit 7, bit 0: flicker).
    pub flags: u32,
    /// `+0x80` object id, `+0x48` (copied from the model template byte 4 on re-entry).
    pub id: u32,
    pub f48: u8,
}

/// The train (type 0x09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Train {
    pub pos: Pos,
    /// `+0x0E` facing (0 or 5), `+0x0F` frame, `+0x10` second facing.
    pub facing: u8,
    pub frame: u8,
    pub facing2: u8,
    /// `+0x54` flicker bits.
    pub flags: u32,
    pub id: u32,
    pub f48: u8,
    /// `+0x164`: braking starts when the train passes this position (unless it has already stopped this run).
    pub stop_at: i32,
    /// `+0x168`: a stopped train creeps (speed 2, state 4) until it reaches this position.
    pub creep_to: i32,
    /// `+0x16C`: the station's block row (`stop_at` / `creep_to` are set from it on re-entry).
    pub station_row: i32,
    /// `+0x170`: ticks left standing (set to 100 when the train stops).
    pub dwell: i16,
    /// `+0x172`: sub-units per tick (0..8).
    pub speed: i16,
    /// `+0x174`: 0 standing, 1 accelerating, 2 running, 3 braking, 4 creeping.
    pub state: u8,
    /// `+0x175` / `+0x176`: ticks to the next speed step while accelerating / braking (steps every 60 ticks).
    pub accel_wait: u8,
    pub brake_wait: u8,
    /// `+0x178`: 0 = towards smaller y, else towards larger y.
    pub dir: u32,
    /// `+0x17C`: has stopped at the station on this run (allows leaving the map and re-entering).
    pub stopped: u32,
    /// `+0x190`: carriages in use (2..4).
    pub carriages: u8,
}

/// What the train code needs from the rest of the world.
pub struct TrainEnv<'a> {
    /// Game `+0x2CC`: map height in 5×5 blocks.
    pub blocks_h: i32,
    /// Game `+0x2DC`: the block column the rails run in (x = column × 5 + 2). `Game_tick` runs the train only
    /// when this differs from the map width in blocks (game `+0x2C8`), i.e. when the map has rails.
    pub column: i32,
    /// Game `+0x16F4`: the next object id.
    pub next_id: &'a mut u32,
    /// `Map_tile_at(x, y) != null`: `Entity_set_pos` 0x7125C0 returns this.
    pub on_map: &'a dyn Fn(i16, i16) -> bool,
    /// Frame count of the train's sprite for a facing (sprite table game `+0x940`).
    pub train_frames: &'a dyn Fn(u8) -> u8,
    /// Frame count of a carriage's sprite for a facing.
    pub carriage_frames: &'a dyn Fn(u8) -> u8,
    /// Byte 4 of the train's / carriage's model template (`+0x120`).
    pub train_template4: u8,
    pub carriage_template4: u8,
}

/// `Train09_tick` 0x52B8C0: move, then the flicker bits while moving.
pub fn train_tick(t: &mut Train, cars: &mut [Carriage; 4], env: &mut TrainEnv, rng: &mut GameRng) {
    train_move(t, cars, env, rng);
    if t.state != 0 && t.speed != 0 {
        crate::rng::draw_trace_set_object(t.id);
        t.flags = spark_flicker(t.flags, rng);
    }
}

/// `Train09_move` 0x52B940.
pub fn train_move(t: &mut Train, cars: &mut [Carriage; 4], env: &mut TrainEnv, rng: &mut GameRng) {
    let p0 = t.pos.along_y();
    if t.stopped == 0 && t.state == 2 {
        let passed = if t.dir != 0 { p0 > t.stop_at } else { p0 < t.stop_at };
        if passed {
            t.state = 3;
            t.brake_wait = 60;
        }
    }
    match t.state {
        1 => {
            if t.accel_wait <= 1 {
                t.accel_wait = 60;
                t.speed = t.speed.wrapping_add(2);
                if t.speed > 8 {
                    t.state = 2;
                    t.speed = 8;
                }
            } else {
                t.accel_wait -= 1;
            }
        }
        3 => {
            if t.brake_wait <= 1 {
                t.brake_wait = 60;
                t.speed = t.speed.wrapping_sub(2);
                if t.speed <= 0 {
                    t.state = 0;
                    t.stopped = 1;
                    t.speed = 0;
                    t.dwell = 100;
                }
            } else {
                t.brake_wait -= 1;
            }
        }
        _ => {}
    }
    let s = t.state;
    let mut p = t.pos;
    let mut any_on_map = false;
    let n = usize::from(t.carriages).min(4);
    if t.dir != 0 {
        if s == 0 {
            if p0 < t.creep_to {
                t.state = 4;
                t.speed = 2;
            }
        } else if s == 4 && p0 >= t.creep_to {
            t.state = 0;
            t.speed = 0;
        }
        p.sub_y = (p.sub_y as u8).wrapping_add(t.speed as u8) as i8;
        p.normalize();
        let mut q = p.along_y() - 0x84;
        for car in cars.iter_mut().take(n) {
            let cy = if q >= 0 { (q / 0x60, q % 0x60) } else { (-1, 0x30) };
            any_on_map |= place_carriage(car, p, cy, env);
            if t.state != 0 && t.speed != 0 {
                crate::rng::draw_trace_set_object(car.id);
                carriage_tick(&mut car.frame, &mut car.flags, (env.carriage_frames)(car.facing), rng);
            }
            q -= 0x84;
        }
    } else {
        if s == 0 {
            if p0 > t.creep_to {
                t.state = 4;
                t.speed = 2;
            }
        } else if s == 4 && p0 <= t.creep_to {
            t.state = 0;
            t.speed = 0;
        }
        p.sub_y = (p.sub_y as u8).wrapping_sub(t.speed as u8) as i8;
        p.normalize();
        let mut q = p.along_y() + 0x74;
        for car in cars.iter_mut().take(n) {
            let cy = if env.blocks_h * 0x1E0 > q { (q / 0x60, q % 0x60) } else { (-1, 0x30) };
            any_on_map |= place_carriage(car, p, cy, env);
            if t.state != 0 && t.speed != 0 {
                crate::rng::draw_trace_set_object(car.id);
                carriage_tick(&mut car.frame, &mut car.flags, (env.carriage_frames)(car.facing), rng);
            }
            q += 0x84;
        }
    }
    if t.state == 0 {
        t.dwell = t.dwell.wrapping_sub(1);
        if t.dwell <= 0 {
            t.state = 1;
        }
    }
    if t.pos.y != p.y {
        // the train's own set_pos (slot +4 → Entity_set_pos) moves it on the map and reports whether it is on it
        t.pos = p;
        if !(env.on_map)(p.x, p.y) && t.stopped != 0 && !any_on_map {
            crate::rng::draw_trace_set_object(t.id);
            let dir = (rng.next() & 1) as u32;
            train_reenter(t, cars, dir, env, rng);
            p = t.pos;
        }
    }
    let count = i32::from((env.train_frames)(t.facing));
    let mut f = (p.along_y() / 6) % count;
    if t.dir == 0 {
        f = count - f - 1;
    }
    t.frame = f as u8;
    t.pos = p;
}

/// A carriage's slot `+4` (`0x615E80` → `Entity_set_pos` for types 9/10): the position is always stored; returns
/// whether it is on the map.
fn place_carriage(car: &mut Carriage, train: Pos, (y, sub): (i32, i32), env: &TrainEnv) -> bool {
    car.pos = Pos { x: train.x, y: y as i16, sub_x: train.sub_x, sub_y: sub as i8 };
    (env.on_map)(car.pos.x, car.pos.y)
}

/// `Train09_reenter` 0x52B680 (`dir` from `rand() & 1`): a new run from the map edge, at full speed, with 2–4
/// carriages; two more random numbers (carriage count, stop position jitter).
pub fn train_reenter(t: &mut Train, cars: &mut [Carriage; 4], dir: u32, env: &mut TrainEnv, rng: &mut GameRng) {
    t.state = 2;
    t.speed = 8;
    t.id = *env.next_id;
    *env.next_id = env.next_id.wrapping_add(1);
    t.dir = dir;
    t.accel_wait = 60;
    t.brake_wait = 60;
    t.frame = 0;
    t.stopped = 0;
    crate::rng::draw_trace_set_object(t.id);
    t.carriages = (rng.next() % 3 + 2) as u8;
    t.f48 = env.train_template4;
    for car in cars.iter_mut() {
        // 0x725D60
        car.f48 = env.carriage_template4;
        car.id = *env.next_id;
        *env.next_id = env.next_id.wrapping_add(1);
        car.frame = 0;
        car.facing = 0;
    }
    let x = (env.column as i16).wrapping_mul(5).wrapping_add(2);
    if dir != 0 {
        t.facing = 0;
        t.facing2 = 5;
        t.pos = Pos { x, y: 0, sub_x: 0x30, sub_y: 0 };
    } else {
        t.facing = 5;
        t.facing2 = 0;
        t.pos = Pos { x, y: (env.blocks_h as i16).wrapping_mul(5).wrapping_sub(1), sub_x: 0x30, sub_y: 0x5E };
    }
    let base = t.station_row.wrapping_mul(0x1E0);
    let n = i32::from(t.carriages);
    if dir != 0 {
        t.creep_to = (n - 4) * 0x42 + base;
        t.stop_at = t.creep_to - (rng.next() & 0x1F) - 0x268;
    } else {
        t.creep_to = n * -0x42 + 0x2E8 + base;
        t.stop_at = (rng.next() & 0x1F) + t.creep_to + 0x268;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Golden values: the original `Train09_tick` 0x52B8C0 (with 0x52B940, 0x52B680, the carriages' 0x725DB0 and
    /// `Entity_set_pos`) run in the emulator on a fabricated train, four carriages and game object; `Map_tile_at`
    /// stubbed to "always a tile" (on_map 1) or "never" (0). Map 20 blocks high, rail column 7, frame counts 7
    /// (facing 0) and 9 (facing 5), template bytes 0x11 / 0x22. Scenarios: running; passing the stop point; braking
    /// to a stop then creeping; dwell over; accelerating to full speed; leaving the map and re-entering (three
    /// seeds, both ends); leaving the map before having stopped (no re-entry); creep reaching its point.
    #[test]
    #[rustfmt::skip]
    fn train_matches_the_original() {
        let cases: [(Train, [Carriage; 4], u8, u32, Train, [Carriage; 4], u32, i32); 10] = [
        // scenario 0
        (Train { pos: Pos { x: 37, y: 10, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1, 12345, Train { pos: Pos { x: 37, y: 11, sub_x: (48i64 as i8), sub_y: (2i64 as i8) }, facing: 0, frame: 1, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 37, y: 9, sub_x: (48i64 as i8), sub_y: (62i64 as i8) }, facing: 0, frame: 1, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 8, sub_x: (48i64 as i8), sub_y: (26i64 as i8) }, facing: 0, frame: 2, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 6, sub_x: (48i64 as i8), sub_y: (86i64 as i8) }, facing: 0, frame: 3, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 5, sub_x: (48i64 as i8), sub_y: (50i64 as i8) }, facing: 0, frame: 4, flags: 1, id: 0, f48: 0 }], 1000, -613572689),
        // scenario 1
        (Train { pos: Pos { x: 37, y: 31, sub_x: (48i64 as i8), sub_y: (20i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 2990, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1, 12345, Train { pos: Pos { x: 37, y: 31, sub_x: (48i64 as i8), sub_y: (28i64 as i8) }, facing: 0, frame: 3, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 2990, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 3, accel_wait: 60, brake_wait: 59, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 37, y: 29, sub_x: (48i64 as i8), sub_y: (88i64 as i8) }, facing: 0, frame: 1, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 28, sub_x: (48i64 as i8), sub_y: (52i64 as i8) }, facing: 0, frame: 2, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 27, sub_x: (48i64 as i8), sub_y: (16i64 as i8) }, facing: 0, frame: 3, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 25, sub_x: (48i64 as i8), sub_y: (76i64 as i8) }, facing: 0, frame: 4, flags: 1, id: 0, f48: 0 }], 1000, -613572689),
        // scenario 2
        (Train { pos: Pos { x: 37, y: 50, sub_x: (48i64 as i8), sub_y: (10i64 as i8) }, facing: 5, frame: 0, facing2: 0, flags: 0, id: 500, f48: 0, stop_at: 5000, creep_to: 4000, station_row: 10, dwell: 0, speed: 2, state: 3, accel_wait: 60, brake_wait: 1, dir: 0, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1, 12345, Train { pos: Pos { x: 37, y: 50, sub_x: (48i64 as i8), sub_y: (8i64 as i8) }, facing: 5, frame: 8, facing2: 0, flags: 0, id: 500, f48: 0, stop_at: 5000, creep_to: 4000, station_row: 10, dwell: 100, speed: 2, state: 4, accel_wait: 60, brake_wait: 60, dir: 0, stopped: 1, carriages: 4 }, [Carriage { pos: Pos { x: 37, y: 51, sub_x: (48i64 as i8), sub_y: (28i64 as i8) }, facing: 0, frame: 1, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 52, sub_x: (48i64 as i8), sub_y: (64i64 as i8) }, facing: 0, frame: 2, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 54, sub_x: (48i64 as i8), sub_y: (4i64 as i8) }, facing: 0, frame: 3, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 55, sub_x: (48i64 as i8), sub_y: (40i64 as i8) }, facing: 0, frame: 4, flags: 1, id: 0, f48: 0 }], 1000, -613572689),
        // scenario 3
        (Train { pos: Pos { x: 37, y: 10, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 900, station_row: 10, dwell: 1, speed: 0, state: 0, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1, 12345, Train { pos: Pos { x: 37, y: 10, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 900, station_row: 10, dwell: 0, speed: 0, state: 1, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 37, y: 9, sub_x: (48i64 as i8), sub_y: (54i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 8, sub_x: (48i64 as i8), sub_y: (18i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 6, sub_x: (48i64 as i8), sub_y: (78i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 5, sub_x: (48i64 as i8), sub_y: (42i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1000, 12345),
        // scenario 4
        (Train { pos: Pos { x: 37, y: 10, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 1, accel_wait: 1, brake_wait: 60, dir: 1, stopped: 0, carriages: 3 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1, 12345, Train { pos: Pos { x: 37, y: 11, sub_x: (48i64 as i8), sub_y: (2i64 as i8) }, facing: 0, frame: 1, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 3 }, [Carriage { pos: Pos { x: 37, y: 9, sub_x: (48i64 as i8), sub_y: (62i64 as i8) }, facing: 0, frame: 1, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 8, sub_x: (48i64 as i8), sub_y: (26i64 as i8) }, facing: 0, frame: 2, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 6, sub_x: (48i64 as i8), sub_y: (86i64 as i8) }, facing: 0, frame: 3, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1000, -613572689),
        // scenario 5
        (Train { pos: Pos { x: 37, y: 99, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 1, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 0, 777, Train { pos: Pos { x: 37, y: 0, sub_x: (48i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 128, id: 1000, f48: 17, stop_at: 4098, creep_to: 4734, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 3 }, [Carriage { pos: Pos { x: 37, y: 98, sub_x: (48i64 as i8), sub_y: (62i64 as i8) }, facing: 0, frame: 0, flags: 128, id: 1001, f48: 34 }, Carriage { pos: Pos { x: 37, y: 97, sub_x: (48i64 as i8), sub_y: (26i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 1002, f48: 34 }, Carriage { pos: Pos { x: 37, y: 95, sub_x: (48i64 as i8), sub_y: (86i64 as i8) }, facing: 0, frame: 0, flags: 128, id: 1003, f48: 34 }, Carriage { pos: Pos { x: 37, y: 94, sub_x: (48i64 as i8), sub_y: (50i64 as i8) }, facing: 0, frame: 0, flags: 1, id: 1004, f48: 34 }], 1005, -334222992),
        // scenario 6
        (Train { pos: Pos { x: 37, y: 0, sub_x: (48i64 as i8), sub_y: (3i64 as i8) }, facing: 5, frame: 0, facing2: 0, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 0, stopped: 1, carriages: 2 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 0, 778, Train { pos: Pos { x: 37, y: 0, sub_x: (48i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 128, id: 1000, f48: 17, stop_at: 4026, creep_to: 4668, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 2 }, [Carriage { pos: Pos { x: 37, y: 1, sub_x: (48i64 as i8), sub_y: (15i64 as i8) }, facing: 0, frame: 0, flags: 128, id: 1001, f48: 34 }, Carriage { pos: Pos { x: 37, y: 2, sub_x: (48i64 as i8), sub_y: (51i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 1002, f48: 34 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 1, id: 1003, f48: 34 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 129, id: 1004, f48: 34 }], 1005, 329021499),
        // scenario 7
        (Train { pos: Pos { x: 37, y: 99, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 0, 777, Train { pos: Pos { x: 37, y: 100, sub_x: (48i64 as i8), sub_y: (2i64 as i8) }, facing: 0, frame: 4, facing2: 5, flags: 128, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 3, accel_wait: 60, brake_wait: 59, dir: 1, stopped: 0, carriages: 4 }, [Carriage { pos: Pos { x: 37, y: 98, sub_x: (48i64 as i8), sub_y: (62i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 97, sub_x: (48i64 as i8), sub_y: (26i64 as i8) }, facing: 0, frame: 2, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 95, sub_x: (48i64 as i8), sub_y: (86i64 as i8) }, facing: 0, frame: 3, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 94, sub_x: (48i64 as i8), sub_y: (50i64 as i8) }, facing: 0, frame: 4, flags: 1, id: 0, f48: 0 }], 1000, -1135447553),
        // scenario 8
        (Train { pos: Pos { x: 37, y: 40, sub_x: (48i64 as i8), sub_y: (0i64 as i8) }, facing: 5, frame: 0, facing2: 0, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 3840, station_row: 10, dwell: 50, speed: 2, state: 4, accel_wait: 60, brake_wait: 60, dir: 0, stopped: 1, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1, 12345, Train { pos: Pos { x: 37, y: 40, sub_x: (48i64 as i8), sub_y: (0i64 as i8) }, facing: 5, frame: 7, facing2: 0, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 3840, station_row: 10, dwell: 49, speed: 0, state: 0, accel_wait: 60, brake_wait: 60, dir: 0, stopped: 1, carriages: 4 }, [Carriage { pos: Pos { x: 37, y: 41, sub_x: (48i64 as i8), sub_y: (20i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 42, sub_x: (48i64 as i8), sub_y: (56i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 43, sub_x: (48i64 as i8), sub_y: (92i64 as i8) }, facing: 0, frame: 2, flags: 1, id: 0, f48: 0 }, Carriage { pos: Pos { x: 37, y: 45, sub_x: (48i64 as i8), sub_y: (32i64 as i8) }, facing: 0, frame: 3, flags: 129, id: 0, f48: 0 }], 1000, 12345),
        // scenario 9
        (Train { pos: Pos { x: 37, y: 99, sub_x: (48i64 as i8), sub_y: (90i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 0, id: 500, f48: 0, stop_at: 3000, creep_to: 2900, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 1, carriages: 4 }, [Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 1, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 2, flags: 128, id: 0, f48: 0 }, Carriage { pos: Pos { x: 0, y: 0, sub_x: (0i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 3, flags: 128, id: 0, f48: 0 }], 0, 4242, Train { pos: Pos { x: 37, y: 0, sub_x: (48i64 as i8), sub_y: (0i64 as i8) }, facing: 0, frame: 0, facing2: 5, flags: 128, id: 1000, f48: 17, stop_at: 4089, creep_to: 4734, station_row: 10, dwell: 0, speed: 8, state: 2, accel_wait: 60, brake_wait: 60, dir: 1, stopped: 0, carriages: 3 }, [Carriage { pos: Pos { x: 37, y: 98, sub_x: (48i64 as i8), sub_y: (62i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 1001, f48: 34 }, Carriage { pos: Pos { x: 37, y: 97, sub_x: (48i64 as i8), sub_y: (26i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 1002, f48: 34 }, Carriage { pos: Pos { x: 37, y: 95, sub_x: (48i64 as i8), sub_y: (86i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 1003, f48: 34 }, Carriage { pos: Pos { x: 37, y: 94, sub_x: (48i64 as i8), sub_y: (50i64 as i8) }, facing: 0, frame: 0, flags: 0, id: 1004, f48: 34 }], 1005, 1179646433),
        ];
        for (i, (t0, c0, on_map, seed, t1, c1, next_id, seed1)) in cases.into_iter().enumerate() {
            let mut rng = GameRng::new(seed);
            let (mut t, mut c) = (t0, c0);
            let mut id = 1000;
            let on = move |_x: i16, _y: i16| on_map != 0;
            let frames = |facing: u8| if facing == 5 { 9 } else { 7 };
            let mut env = TrainEnv {
                blocks_h: 20,
                column: 7,
                next_id: &mut id,
                on_map: &on,
                train_frames: &frames,
                carriage_frames: &frames,
                train_template4: 0x11,
                carriage_template4: 0x22,
            };
            train_tick(&mut t, &mut c, &mut env, &mut rng);
            assert_eq!(t, t1, "scenario {i}: train");
            assert_eq!(c, c1, "scenario {i}: carriages");
            assert_eq!((id, rng.seed as i32), (next_id, seed1), "scenario {i}: ids / rng");
        }
    }
}
