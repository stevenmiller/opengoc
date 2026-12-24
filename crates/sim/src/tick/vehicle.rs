// SPDX-License-Identifier: GPL-3.0-or-later
//! The common vehicle tick `Vehicle_tick` 0x611300 (docs/systems/vehicles.md): what every car, truck and tram runs
//! each tick before its own frame code (`Truck0C_tick` 0x606050, `Car0D_tick` 0x5FA320, `Tram08_tick` 0x621020).
//!
//! Done here (the parts that need no map): dropping dead passengers, the animated parts (`+0x18..+0x20`), the two
//! effect-slot arrays (`+0x14C` / `+0x150`), the stride and braking distance with their random draw, the edge
//! helpers that stop a vehicle at the end of its tile (0x617540, 0x616F50, 0x617490), the speed update, and the whole
//! tick for a vehicle with no tile ahead ([`tick_open_road`]). Not yet: the junction / lane logic that runs when the
//! tile slots `+0x8C` / `+0x98` are set, and the drive itself (`Vehicle_move` 0x6121F0, way-points, path finding).
//!
//! Positions inside a tile are signed bytes `+8` (x) and `+9` (y), 0..95 (`0x5F`) per tile.

pub mod junction;
pub mod slots;

use crate::rng::GameRng;

/// The fields of the vehicle base class (save `Vehicle`, ctor 0x60FCA0) that the tick reads or writes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VehicleCore {
    /// `+0x0A` class type (8 tram, 9 train, 0x0A carriage, 0x0C truck, 0x0D car).
    pub kind: u8,
    /// `+0x0C` sprite type (vehicle sprite file).
    pub sprite: i16,
    /// `+0x0E` facing.
    pub facing: u8,
    /// `+8`, `+9` position inside the tile.
    pub sub_x: i8,
    pub sub_y: i8,
    /// `+0x48` target speed, `+0x49` current speed, `+0x50` speed used for the stride (current, or 2/3 of it on
    /// diagonals), `+0x4F` drive state (the tram sets 4 every tick).
    pub target: u8,
    pub current: u8,
    pub effective: u8,
    pub state_4f: u8,
    /// `+0x54`: bit 0 = use template byte 5 as top speed (else byte 4), bit 2 = driven for an owner (gang, police,
    /// FBI — set by the creators), bits 3–6 = the stopping gap (random, drawn by the constructor), bit 7 = place on
    /// the map again (vtable slot `+4`).
    pub flags_54: u32,
    /// `+0x60`: bit 7 = parked (no tick unless bit 2 of `+0x54`). Run 50 a, raw scan for `OR 0x80` into `+0x60`:
    /// besides the loader its only setters are `Vehicle_place_new` 0x610F50 (0x61120C) and `Vehicle_park_ownerless` 0x615970
    /// (0x615D2B, [`crate::vehicle_week`]): set when `rand() % 7 == 0` and the vehicle has no owner (`+0x54` bit 2),
    /// else cleared — one ownerless car in seven stays parked.
    pub flags_60: u32,
    /// `+0x158`: bit 2 = one more than the top speed; cleared every tick unless bit 2 of `+0x54`.
    pub flags_158: u32,
    /// `+0x64`, `+0x68`: heading as 16.16 fractions (`+0x64 == 0x10000`: along x; equal values: diagonal).
    pub axis_x: i32,
    pub axis_y: i32,
    /// `+0x6C`, `+0x70`: direction signs along x and y.
    pub dir_x: i32,
    pub dir_y: i32,
    /// Animated parts: `+0x1C[i]` frame (0xFF = at rest) and `+0x20[i]` step, `+0x18` = count.
    pub parts: Vec<(u8, u8)>,
    /// The two effect-slot arrays `+0x14C`, `+0x150`, each `template[10]` slots of 12 bytes.
    pub effects: [Vec<EffectSlot>; 2],
    /// `+0x13C` is set (the vehicle has a drive plan; without one it does not move).
    pub has_drive_plan: bool,
}

/// The 11-byte model template (game `+0x24E6 + 11 × model`, pointer `+0x120`); only the bytes the tick uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template(pub [u8; 11]);

impl Template {
    /// Top speed: byte 5 when bit 0 of `+0x54` is set, else byte 4.
    pub fn top_speed(&self, flags_54: u32) -> u8 {
        if flags_54 & 1 != 0 { self.0[5] } else { self.0[4] }
    }
    /// Byte 10: the number of slots in each effect array.
    pub fn effect_slots(&self) -> u8 {
        self.0[10]
    }
}

/// One 12-byte effect slot (`+0` active, `+1` frame, `+2` i16 life, the rest untouched by the tick).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EffectSlot(pub [u8; 12]);

impl EffectSlot {
    pub fn life(&self) -> i16 {
        i16::from_le_bytes([self.0[2], self.0[3]])
    }
}

/// Frame counts from the vehicle sprite table (game `+0x940`, the layout of `VehicleAndStreetFurnitureSprites.dat`).
pub trait SpriteFrames {
    /// Part `part` of sprite type `sprite` in direction `facing` (type `+0xC` → part `·8 + 4` → dir `·8 + 2`).
    fn part_frames(&self, sprite: i16, part: usize, facing: u8) -> u8;
    /// Animation `anim` of sprite type `sprite` in direction `facing` (type `+4` → anim `·8 + 4` → dir `·0xC`).
    fn anim_frames(&self, sprite: i16, anim: usize, facing: u8) -> u8;
}

/// A passenger (list `+0x28`) is dropped when its class type is above 0x0F and its life state (bits 27–29 of
/// `+0x24`) is not 0.
pub fn passenger_dropped(class_type: u8, flags_24: u32) -> bool {
    class_type > 0x0F && flags_24 & 0x3800_0000 != 0
}

/// One animated part: frame += step (as a signed byte); below 0 → at rest (frame 0xFF, step 0); at or past the
/// frame count → frame = count − 1, step 0.
pub fn part_step(frame: &mut u8, step: &mut u8, count: u8) {
    let f = frame.wrapping_add(*step) as i8;
    *frame = f as u8;
    if f < 0 {
        *step = 0;
        *frame = 0xFF;
    } else if i32::from(count) <= i32::from(f) {
        *frame = count.wrapping_sub(1);
        *step = 0;
    }
}

/// The effect sprite type and animation of slot `slot` of effect array `array` (0 = `+0x14C`, 1 = `+0x150`) for a
/// vehicle of sprite type `sprite` (0x618D60 / 0x618ED0): trucks (8, 16, 17, 18) use type 0x22 with animation
/// `slot + array`; sprite types 9, 13 use type 0x24 and 14 uses 0x23, with animation `slot + 2·array`. Other sprite
/// types have no effect slots (template byte 10 = 0); the original would read animation −1 of type 0. The types are
/// gunfire from the windows; nothing in the original ever starts a slot (docs/systems/vehicles.md, "Effect slots").
pub fn effect_sprite(sprite: i16, array: usize, slot: usize) -> Option<(i16, usize)> {
    let (ty, step) = match sprite {
        8 | 0x10 | 0x11 | 0x12 => (0x22, 1),
        9 | 0x0D => (0x24, 2),
        0x0E => (0x23, 2),
        _ => return None,
    };
    let add = match array {
        0 => 0,
        1 => step,
        _ => return None,
    };
    Some((ty, slot + add))
}

/// One active effect slot: frame += game speed (byte), life −= game speed (i16); frame back to 0 at the frame
/// count; the slot is cleared (all 12 bytes) when the life is below 0.
pub fn effect_step(e: &mut EffectSlot, game_speed: u8, count: u8) {
    if e.0[0] == 0 {
        return;
    }
    e.0[1] = e.0[1].wrapping_add(game_speed);
    let life = e.life().wrapping_sub(i16::from(game_speed));
    e.0[2..4].copy_from_slice(&life.to_le_bytes());
    if count <= e.0[1] {
        e.0[1] = 0;
    }
    if life < 0 {
        e.0 = [0; 12];
    }
}

/// How far a vehicle moves this tick and how far it needs to stop (0x611300): `stride = game speed × +0x50`, plus 1
/// when `rand() & 0x1F == 0` (one random number); braking distance = `s(s + 1)/2 + s` with `s` = `+0x50`. Uses the
/// speed of the previous tick (`+0x50` is updated afterwards).
pub fn stride(effective: u8, game_speed: u8, rng: &mut GameRng) -> (i32, i32) {
    let s = i32::from(effective);
    let mut d = i32::from(game_speed) * s;
    if rng.next() & 0x1F == 0 {
        d += 1;
    }
    (d, ((s + 1) * s >> 1) + s)
}

/// Result of the edge helpers 0x617540 / 0x616F50 (the original returns 1, −1, 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// 1: the edge is farther than the stride plus the braking distance.
    Clear,
    /// −1: within braking distance: slow down.
    Brake,
    /// 0: the stride would pass the stop line: the vehicle is put on the line (and stops).
    Stop,
}

impl VehicleCore {
    fn along_x(&self) -> bool {
        self.axis_x == 0x10000
    }

    /// The stopping gap, bits 3–6 of `+0x54`.
    pub fn gap(&self) -> i32 {
        ((self.flags_54 & 0x78) >> 3) as i32
    }

    /// `0x617540` (`gap` = [`VehicleCore::gap`]) and `0x616F50` (`gap` = 0): approaching the end of the tile in the
    /// direction of travel, minus the gap. Along x the sign is `+0x6C` (0 counts as negative); along y `+0x70`
    /// (0: always [`Edge::Clear`]). Negative: `rest = sub − d`; `rest < brake + gap` → `rest < gap` ? sub = gap, Stop :
    /// Brake. Positive: `limit = 0x5F − gap`, `p = sub + d`; `p > limit − brake` → `p > limit` ? sub = limit, Stop :
    /// Brake.
    pub fn approach_edge(&mut self, d: i32, brake: i32, gap: i32) -> Edge {
        let (sub, dir) = if self.along_x() {
            (&mut self.sub_x, self.dir_x)
        } else {
            if self.dir_y == 0 {
                return Edge::Clear;
            }
            (&mut self.sub_y, self.dir_y)
        };
        if dir < 1 {
            let rest = i32::from(*sub) - d;
            if rest < brake + gap {
                if rest < gap {
                    *sub = gap as i8;
                    return Edge::Stop;
                }
                return Edge::Brake;
            }
        } else {
            let limit = 0x5F - gap;
            let p = i32::from(*sub) + d;
            if limit - brake < p {
                if limit < p {
                    *sub = limit as i8;
                    return Edge::Stop;
                }
                return Edge::Brake;
            }
        }
        Edge::Clear
    }

    /// `0x617490`: when the rest of the tile in the direction of travel (sign `+0x6C` / `+0x70`, 0 counts as
    /// negative on both axes) is at most `d`, the vehicle is put on the edge (0 or 0x5F), `d` is reduced by the rest
    /// and the result is true.
    pub fn cross_edge(&mut self, d: &mut i32) -> bool {
        let (sub, dir) = if self.along_x() { (&mut self.sub_x, self.dir_x) } else { (&mut self.sub_y, self.dir_y) };
        let (rest, edge) = if dir < 1 { (i32::from(*sub), 0) } else { (0x5F - i32::from(*sub), 0x5F) };
        if rest <= *d {
            *sub = edge;
            *d -= rest;
            return true;
        }
        false
    }

    /// The target speed when nothing blocks the way (0x611FFE): with a vehicle ahead (`+0x148`), lowered to its
    /// target speed (never raised); else the top speed plus bit 2 of `+0x158`.
    pub fn cruise_target(&mut self, top: u8, ahead_target: Option<u8>) {
        match ahead_target {
            Some(a) => {
                if a < self.target {
                    self.target = a;
                }
            }
            None => self.target = top.wrapping_add(((self.flags_158 >> 2) & 1) as u8),
        }
    }

    /// The speed update at the end of the tick (0x612045): accelerating, the current speed `+0x49` moves one step
    /// towards the target (clamped to it); braking, it drops by one, but not below 1 (trams: not below 0). Then
    /// `+0x50` = the current speed, or `(2·v + 2) / 3` when `+0x64 == +0x68` (diagonal).
    pub fn speed_step(&mut self, accelerate: bool) {
        if accelerate {
            if self.target < self.current {
                self.current -= 1;
                if self.target > self.current {
                    self.current = self.target;
                }
            } else {
                self.current = self.current.wrapping_add(1);
                if self.target < self.current {
                    self.current = self.target;
                }
            }
        } else if self.current > 1 {
            self.current -= 1;
        } else {
            self.current = if self.kind == 8 { 0 } else { 1 };
        }
        self.effective = if self.axis_x == self.axis_y {
            ((u32::from(self.current) * 2 + 2) / 3) as u8
        } else {
            self.current
        };
    }
}

/// The first queued way-point (queue `+0x114`) as far as [`tick_open_road`] needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaypointHead {
    /// Kind byte `+0`.
    pub kind: u8,
    /// Byte `+8` (set to 0xFF by the tick, see [`tick_open_road`]).
    pub b8: u8,
}

/// What [`tick_open_road`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenRoad {
    /// Returned before the movement step (train / carriage, parked, parts moving, no drive plan).
    Idle,
    /// `Vehicle_move` 0x6121F0 is called with this stride (not modelled here).
    Move(i32),
    /// Step 10 stopped the vehicle at a stop line (`+0x49` = `+0x50` = 0) and the tick returned.
    Stopped,
}

/// What the road-ahead step (step 10 of `Vehicle_tick`, given to [`tick_road`]) decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ahead {
    /// Nothing in the way: the target-speed rule of step 11 ([`VehicleCore::cruise_target`]), may accelerate.
    Open,
    /// The step set the target speed itself (or left it); `true` = may accelerate.
    Done(bool),
    /// Stop line reached: speed 0, return without `Vehicle_move`.
    Stop,
}

/// `Vehicle_tick` 0x611300 for a vehicle whose second tile slot (`+0x98`) is empty — then neither the junction
/// logic nor the edge helpers run. In order: passengers (done by the caller with [`passenger_dropped`]), `+0x54`
/// bit 7 (the caller re-places the vehicle; the bit is cleared here), bit 2 of `+0x158` cleared unless bit 2 of
/// `+0x54`; trains and carriages stop here; the top speed is read; parked vehicles (`+0x60` bit 7 without `+0x54`
/// bit 2) stop here; the parts (not for trams); the effect slots; a non-tram stops here unless every part is at rest
/// and it has a drive plan (a tram gets `+0x4F` = 4 and always goes on); the stride ([`stride`], one random
/// number); [`VehicleCore::cruise_target`]; when the first way-point has kind 4 and the vehicle stands on a tile
/// (`+0x124`): a tile without flag 0x10 makes it brake, else the way-point's byte `+8` becomes 0xFF; the speed
/// update. `wp_tile_flags` = flags `+0x2C` of the current tile, if any.
#[allow(clippy::too_many_arguments)]
pub fn tick_open_road(
    v: &mut VehicleCore,
    t: &Template,
    frames: &impl SpriteFrames,
    game_speed: u8,
    ahead_target: Option<u8>,
    waypoint: Option<&mut WaypointHead>,
    tile_flags: Option<u32>,
    rng: &mut GameRng,
) -> OpenRoad {
    tick_road(v, t, frames, game_speed, ahead_target, waypoint, tile_flags, rng, |_, _, _, _| Ahead::Open)
}

/// [`tick_open_road`] with the road-ahead step 10: `step10(v, &mut stride, braking distance, top speed)` runs after
/// the stride draw (the tile slots and junctions: `tick::vehicle_slots_run`).
#[allow(clippy::too_many_arguments)]
pub fn tick_road(
    v: &mut VehicleCore,
    t: &Template,
    frames: &impl SpriteFrames,
    game_speed: u8,
    ahead_target: Option<u8>,
    waypoint: Option<&mut WaypointHead>,
    tile_flags: Option<u32>,
    rng: &mut GameRng,
    step10: impl FnOnce(&mut VehicleCore, &mut i32, i32, u8) -> Ahead,
) -> OpenRoad {
    v.flags_54 &= !0x80;
    if v.flags_54 & 4 == 0 {
        v.flags_158 &= !4;
    }
    if v.kind == 9 || v.kind == 10 {
        return OpenRoad::Idle;
    }
    let top = t.top_speed(v.flags_54);
    if v.flags_60 & 0x80 != 0 && v.flags_54 & 4 == 0 {
        return OpenRoad::Idle;
    }
    if v.kind != 8 {
        let (sprite, facing) = (v.sprite, v.facing);
        for (i, (f, s)) in v.parts.iter_mut().enumerate() {
            part_step(f, s, frames.part_frames(sprite, i, facing));
        }
    }
    let n = usize::from(t.effect_slots());
    for k in 0..2 {
        for j in 0..n.min(v.effects[k].len()) {
            if v.effects[k][j].0[0] == 0 {
                continue;
            }
            let count = match effect_sprite(v.sprite, k, j) {
                Some((ty, anim)) => frames.anim_frames(ty, anim, v.facing),
                // the original reads animation −1 of type 0 here; run 49 a3: not reachable in the port (the live
                // tick builds `effects` empty, vehicle_run.rs; only the emulator golden fills them, sprites 9/13/14/16).
                // The original never starts a slot either (whole-program scan, docs/systems/vehicles.md).
                None => 0,
            };
            effect_step(&mut v.effects[k][j], game_speed, count);
        }
    }
    if v.kind == 8 {
        v.state_4f = 4;
    } else if !(v.parts.iter().all(|p| p.0 == 0xFF) && v.has_drive_plan) {
        return OpenRoad::Idle;
    }
    let (mut d, brake) = stride(v.effective, game_speed, rng);
    let mut accelerate = match step10(v, &mut d, brake, top) {
        Ahead::Open => {
            v.cruise_target(top, ahead_target);
            true
        }
        Ahead::Done(a) => a,
        Ahead::Stop => {
            v.current = 0;
            v.effective = 0;
            return OpenRoad::Stopped;
        }
    };
    if let (Some(w), Some(flags)) = (waypoint, tile_flags) {
        if w.kind == 4 {
            if flags & 0x10 == 0 {
                accelerate = false;
            } else {
                w.b8 = 0xFF;
            }
        }
    }
    v.speed_step(accelerate);
    OpenRoad::Move(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(axis_x: i32, dir_x: i32, dir_y: i32, sub_x: i8, sub_y: i8, flags_54: u32) -> VehicleCore {
        VehicleCore { axis_x, dir_x, dir_y, sub_x, sub_y, flags_54, ..VehicleCore::default() }
    }

    /// Golden values: 0x617540 (gap from `+0x54`) and 0x616F50 (no gap) in the emulator (EmuTrace oracle).
    #[test]
    fn edge_helpers_match_the_original() {
        const X: i32 = 0x10000;
        use Edge::*;
        // (gap helper?, axis, dx, dy, sub x, sub y, +0x54, d, brake) -> (result, sub x, sub y)
        let cases: [(bool, i32, i32, i32, i8, i8, u32, i32, i32, Edge, i8, i8); 14] = [
            (true, X, 1, 0, 0x40, 0, 5 << 3, 10, 6, Clear, 64, 0),
            (true, X, 1, 0, 0x50, 0, 5 << 3, 5, 6, Brake, 80, 0),
            (true, X, 1, 0, 0x58, 0, 5 << 3, 4, 6, Stop, 90, 0),
            (true, X, 0, 0, 20, 0, 3 << 3, 5, 13, Brake, 20, 0),
            (true, X, -1, 0, 4, 0, 6 << 3, 3, 0, Stop, 6, 0),
            (true, 0, 0, 0, 0, 2, 15 << 3, 50, 50, Clear, 0, 2),
            (true, 0, 0, 1, 0, 0x5E, 0, 9, 0, Stop, 0, 95),
            (true, 0, 0, -1, 0, 10, 2 << 3, 20, 0, Stop, 0, 2),
            (true, X, 1, 0, -112, 0, 0, 10, 0, Clear, -112, 0),
            (true, 0xB505, 1, 1, 0x30, 0x5A, 0x7F, 2, 3, Stop, 48, 80),
            (false, X, 1, 0, 0x5A, 0, 0x78, 2, 4, Brake, 90, 0),
            (false, X, -1, 0, 3, 0, 0x78, 5, 0, Stop, 0, 0),
            (false, 0, 1, 0, 0, 0x5F, 0, 3, 3, Clear, 0, 95),
            (false, 0, 0, 1, 0, 0x20, 0, 30, 40, Brake, 0, 32),
        ];
        for (i, (gap, ax, dx, dy, sx, sy, f54, d, brake, r, sx2, sy2)) in cases.into_iter().enumerate() {
            let mut v = core(ax, dx, dy, sx, sy, f54);
            let g = if gap { v.gap() } else { 0 };
            assert_eq!((v.approach_edge(d, brake, g), v.sub_x, v.sub_y), (r, sx2, sy2), "case {i}");
        }
    }

    /// Golden values: 0x617490 in the emulator.
    #[test]
    fn cross_edge_matches_the_original() {
        const X: i32 = 0x10000;
        // (axis, dx, dy, sub x, sub y, d) -> (crossed, sub x, sub y, d)
        let cases: [(i32, i32, i32, i8, i8, i32, bool, i8, i8, i32); 5] = [
            (X, 1, 0, 0x50, 0, 20, true, 95, 0, 5),
            (X, 0, 0, 10, 0, 9, false, 10, 0, 9),
            (X, -1, 0, 10, 0, 10, true, 0, 0, 0),
            (0, 1, 0, 0, 7, 30, true, 0, 0, 23),
            (0, 0, 1, 0, 0x5F, 0, true, 0, 95, 0),
        ];
        for (i, (ax, dx, dy, sx, sy, d, c, sx2, sy2, d2)) in cases.into_iter().enumerate() {
            let mut v = core(ax, dx, dy, sx, sy, 0);
            let mut dd = d;
            assert_eq!((v.cross_edge(&mut dd), v.sub_x, v.sub_y, dd), (c, sx2, sy2, d2), "case {i}");
        }
    }

    /// The fake sprite table of the emulator runs: part `i` has `parts[i]` frames, animation `a` of the effect sprite
    /// types has `3 + a` frames.
    struct Frames(Vec<u8>);
    impl SpriteFrames for Frames {
        fn part_frames(&self, _sprite: i16, part: usize, _facing: u8) -> u8 {
            self.0[part]
        }
        fn anim_frames(&self, _sprite: i16, anim: usize, _facing: u8) -> u8 {
            3 + anim as u8
        }
    }

    const MODELS: [[u8; 11]; 5] = [
        [0x10, 6, 4, 2, 3, 4, 2, 4, 0x18, 0x30, 2],
        [0x10, 6, 4, 2, 4, 4, 3, 4, 0x18, 0x30, 2],
        [0x10, 6, 4, 2, 3, 4, 2, 4, 0x18, 0x30, 2],
        [0x10, 0xC, 0xA, 0xC, 3, 3, 2, 4, 0x18, 0x30, 1],
        [4, 0x28, 0x28, 0, 3, 3, 2, 6, 0x20, 0x78, 0],
    ];

    /// An effect slot as the emulator runs set it up: active, frame, life, and 0x77 in byte 4.
    fn fx(active: u8, frame: u8, life: i16) -> EffectSlot {
        let mut e = EffectSlot::default();
        e.0[0] = active;
        e.0[1] = frame;
        e.0[2..4].copy_from_slice(&life.to_le_bytes());
        e.0[4] = 0x77;
        e
    }

    struct Case {
        kind: u8,
        sprite: i16,
        model: usize,
        speed: u8,
        /// (+0x48, +0x49, +0x50) before and after
        speeds: (u8, u8, u8),
        f54: u32,
        f60: u32,
        f158: u32,
        axes: (i32, i32),
        /// (frame, step, frame count)
        parts: Vec<(u8, u8, u8)>,
        effects: [Vec<EffectSlot>; 2],
        plan: bool,
        seed: u32,
        ahead: Option<u8>,
        wp: Option<(u8, u8)>,
        tile: Option<u32>,
        result: OpenRoad,
        speeds2: (u8, u8, u8),
        f4f: u8,
        f158_2: u32,
        parts2: Vec<(u8, u8)>,
        effects2: [Vec<EffectSlot>; 2],
        wp_b8: Option<u8>,
        seed2: u32,
    }

    /// Golden values: `Vehicle_tick` 0x611300 in the emulator (EmuTrace) on a fabricated vehicle with empty tile
    /// slots `+0x8C` / `+0x98` and no passengers; `Vehicle_move` 0x6121F0 is cut off (jump 0x612126 → 0x61212F) so
    /// the stride comes back in EAX; fake sprite table as in [`Frames`]; facing 3.
    #[test]
    fn open_road_tick_matches_the_original() {
        let z = EffectSlot::default;
        let cases = vec![
            // parts still moving: effects run, then no movement
            Case { kind: 0xD, sprite: 0xD, model: 2, speed: 2, speeds: (3, 2, 2), f54: 0x28, f60: 0, f158: 0, axes: (0x10000, 0),
                parts: vec![(0xFF, 0, 4), (2, 1, 3)], effects: [vec![fx(1, 2, 5), fx(0, 1, 1)], vec![fx(1, 4, 1), fx(1, 0, 100)]],
                plan: true, seed: 12345, ahead: None, wp: None, tile: None,
                result: OpenRoad::Idle, speeds2: (3, 2, 2), f4f: 0, f158_2: 0, parts2: vec![(0xFF, 0), (2, 0)],
                effects2: [vec![fx(1, 0, 3), fx(0, 1, 1)], vec![z(), fx(1, 2, 98)]], wp_b8: None, seed2: 12345 },
            // diagonal, owner flag keeps the +1 of +0x158, stride bonus
            Case { kind: 0xD, sprite: 0xD, model: 2, speed: 2, speeds: (3, 2, 2), f54: 0x2C, f60: 0, f158: 4, axes: (0xB505, 0xB505),
                parts: vec![(0xFF, 0, 4), (0xFF, 0, 3)], effects: [vec![fx(1, 2, 5), fx(0, 0, 0)], vec![fx(1, 5, 7), fx(1, 0, 100)]],
                plan: true, seed: 12345, ahead: None, wp: None, tile: None,
                result: OpenRoad::Move(5), speeds2: (4, 3, 2), f4f: 0, f158_2: 4, parts2: vec![(0xFF, 0), (0xFF, 0)],
                effects2: [vec![fx(1, 0, 3), fx(0, 0, 0)], vec![fx(1, 0, 5), fx(1, 2, 98)]], wp_b8: None, seed2: (-1_650_445_800i32) as u32 },
            // truck behind a slower vehicle
            Case { kind: 0xC, sprite: 0x10, model: 3, speed: 3, speeds: (5, 4, 4), f54: 1, f60: 0, f158: 4, axes: (0x10000, 0),
                parts: vec![], effects: [vec![fx(1, 2, 2)], vec![fx(1, 1, 3)]], plan: true, seed: 8, ahead: Some(2), wp: None, tile: None,
                result: OpenRoad::Move(13), speeds2: (2, 3, 3), f4f: 0, f158_2: 0, parts2: vec![],
                effects2: [vec![z()], vec![fx(1, 0, 0)]], wp_b8: None, seed2: 4_243_115 },
            // way-point kind 4 on a tile without flag 0x10: brake (not below 1)
            Case { kind: 0xD, sprite: 9, model: 0, speed: 1, speeds: (3, 1, 1), f54: 0, f60: 0, f158: 0, axes: (0, 0x10000),
                parts: vec![], effects: [vec![], vec![]], plan: true, seed: 99, ahead: None, wp: Some((4, 7)), tile: Some(0x20),
                result: OpenRoad::Move(1), speeds2: (3, 1, 1), f4f: 0, f158_2: 0, parts2: vec![],
                effects2: [vec![], vec![]], wp_b8: Some(7), seed2: 23_718_298 },
            // way-point kind 4 on a tile with flag 0x10: byte +8 = 0xFF, accelerate
            Case { kind: 0xD, sprite: 0xE, model: 1, speed: 4, speeds: (0, 0, 0), f54: 0x10, f60: 0, f158: 0, axes: (0, 0x10000),
                parts: vec![], effects: [vec![fx(1, 1, 50), fx(1, 3, 9)], vec![fx(0, 0, 0), fx(1, 6, 3)]], plan: true, seed: 1,
                ahead: None, wp: Some((4, 7)), tile: Some(0x10),
                result: OpenRoad::Move(0), speeds2: (4, 1, 1), f4f: 0, f158_2: 0, parts2: vec![],
                effects2: [vec![fx(1, 0, 46), fx(1, 0, 5)], vec![fx(0, 0, 0), z()]], wp_b8: Some(0xFF), seed2: 2_745_024 },
            // tram: parts and drive plan ignored, +0x4F = 4
            Case { kind: 8, sprite: 7, model: 4, speed: 2, speeds: (0, 0, 0), f54: 0, f60: 0, f158: 0, axes: (0x10000, 0),
                parts: vec![(2, 1, 9)], effects: [vec![], vec![]], plan: false, seed: 777, ahead: None, wp: None, tile: None,
                result: OpenRoad::Move(0), speeds2: (3, 1, 1), f4f: 4, f158_2: 0, parts2: vec![(2, 1)],
                effects2: [vec![], vec![]], wp_b8: None, seed2: 168_819_112 },
            // tram braking to 0
            Case { kind: 8, sprite: 7, model: 4, speed: 2, speeds: (3, 1, 1), f54: 0, f60: 0, f158: 0, axes: (0x10000, 0),
                parts: vec![], effects: [vec![], vec![]], plan: false, seed: 777, ahead: None, wp: Some((4, 0)), tile: Some(0),
                result: OpenRoad::Move(2), speeds2: (3, 0, 0), f4f: 4, f158_2: 0, parts2: vec![],
                effects2: [vec![], vec![]], wp_b8: Some(0), seed2: 168_819_112 },
            // parked: nothing but the +0x158 bit
            Case { kind: 0xD, sprite: 9, model: 0, speed: 2, speeds: (3, 2, 2), f54: 0, f60: 0x80, f158: 4, axes: (0x10000, 0),
                parts: vec![], effects: [vec![fx(1, 1, 5)], vec![]], plan: true, seed: 5, ahead: None, wp: None, tile: None,
                result: OpenRoad::Idle, speeds2: (3, 2, 2), f4f: 0, f158_2: 0, parts2: vec![],
                effects2: [vec![fx(1, 1, 5)], vec![]], wp_b8: None, seed2: 5 },
            // train: returns early
            Case { kind: 9, sprite: 15, model: 4, speed: 2, speeds: (3, 2, 2), f54: 0, f60: 0, f158: 4, axes: (0x10000, 0),
                parts: vec![], effects: [vec![], vec![]], plan: true, seed: 5, ahead: None, wp: None, tile: None,
                result: OpenRoad::Idle, speeds2: (3, 2, 2), f4f: 0, f158_2: 0, parts2: vec![],
                effects2: [vec![], vec![]], wp_b8: None, seed2: 5 },
            // owner vehicle with +0x60 bit 7 still ticks; no drive plan: no movement
            Case { kind: 0xC, sprite: 0x12, model: 3, speed: 2, speeds: (3, 2, 2), f54: 4, f60: 0x80, f158: 4, axes: (0x10000, 0),
                parts: vec![], effects: [vec![fx(1, 7, 2)], vec![fx(1, 0, 0)]], plan: false, seed: 5, ahead: None, wp: None, tile: None,
                result: OpenRoad::Idle, speeds2: (3, 2, 2), f4f: 0, f158_2: 4, parts2: vec![],
                effects2: [vec![fx(1, 0, 0)], vec![z()]], wp_b8: None, seed2: 5 },
        ];
        for (i, c) in cases.into_iter().enumerate() {
            let mut v = VehicleCore {
                kind: c.kind,
                sprite: c.sprite,
                facing: 3,
                target: c.speeds.0,
                current: c.speeds.1,
                effective: c.speeds.2,
                flags_54: c.f54,
                flags_60: c.f60,
                flags_158: c.f158,
                axis_x: c.axes.0,
                axis_y: c.axes.1,
                parts: c.parts.iter().map(|p| (p.0, p.1)).collect(),
                effects: c.effects.clone(),
                has_drive_plan: c.plan,
                ..VehicleCore::default()
            };
            let frames = Frames(c.parts.iter().map(|p| p.2).collect());
            let mut wp = c.wp.map(|(kind, b8)| WaypointHead { kind, b8 });
            let mut rng = GameRng::new(c.seed);
            let r = tick_open_road(&mut v, &Template(MODELS[c.model]), &frames, c.speed, c.ahead, wp.as_mut(), c.tile, &mut rng);
            assert_eq!(r, c.result, "case {i}");
            let got = (v.target, v.current, v.effective, v.state_4f, v.flags_158);
            assert_eq!(got, (c.speeds2.0, c.speeds2.1, c.speeds2.2, c.f4f, c.f158_2), "case {i}");
            assert_eq!(v.parts, c.parts2, "case {i}");
            assert_eq!(v.effects, c.effects2, "case {i}");
            assert_eq!(wp.map(|w| w.b8), c.wp_b8, "case {i}");
            assert_eq!(rng.seed, c.seed2, "case {i}");
        }
    }

    #[test]
    fn effect_sprites() {
        assert_eq!(effect_sprite(16, 1, 0), Some((0x22, 1)));
        assert_eq!(effect_sprite(13, 1, 1), Some((0x24, 3)));
        assert_eq!(effect_sprite(14, 0, 1), Some((0x23, 1)));
        assert_eq!(effect_sprite(7, 0, 0), None);
    }
}
