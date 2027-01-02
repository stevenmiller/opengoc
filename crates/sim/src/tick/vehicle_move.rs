// SPDX-License-Identifier: GPL-3.0-or-later
//! The drive of a road vehicle along its way-points: the helpers of `Vehicle_move` 0x6121F0
//! (docs/systems/vehicles.md, vehicle_router.md):
//! - `Vehicle_drive_straight` 0x613350: along a straight (kind 0 / 4) way-point;
//! - `Vehicle_drive_script` 0x6138A0 with `Vehicle_script_start` 0x6137D0, `Vehicle_set_axis` 0x613680,
//!   `Vehicle_script_step` 0x613B60 and `Vehicle_script_items` 0x613DC0: a kind-1 way-point, driven as a maneuver of
//!   `VehicleScript.vs` (game `+0x2590`);
//! - `Pos_carry` 0x609A00: sub-tile overflow into the tile coordinates;
//! - [`move_waypoints`]: the way-point branch of `Vehicle_move` itself (kinds 0–4).
//!
//! No random numbers in the helpers. Positions while moving are the original's 4-short form (0x609A90): tile x, y
//! and sub-tile x, y as 16-bit values, so that a step may leave the tile before [`carry`] normalises it.

use crate::behaviour::Pos;
use crate::path::Waypoint;

/// The 4-short moving position (0x609A90 / 0x606390 convert to and from [`Pos`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PosW {
    pub x: i16,
    pub y: i16,
    pub sx: i16,
    pub sy: i16,
}

impl PosW {
    pub fn from_pos(p: Pos) -> PosW {
        PosW { x: p.x, y: p.y, sx: p.sx.into(), sy: p.sy.into() }
    }
    /// 0x606390: back to a [`Pos`] (the low bytes of the sub-tile shorts).
    pub fn to_pos(self) -> Pos {
        Pos { x: self.x, y: self.y, sx: self.sx as i8, sy: self.sy as i8 }
    }
}

/// `Pos_carry` 0x609A00: a sub-tile coordinate outside 0..=0x5F moves into the tile coordinate (96 sub-units per
/// tile; computed as `((t + 200) · 0x60 + s)` divided / remaindered by 0x60, then − 200).
pub fn carry(p: &mut PosW) {
    let f = |t: &mut i16, s: &mut i16| {
        if *s > 0x5F || *s < 0 {
            let v = (i32::from(*t) + 200) * 0x60 + i32::from(*s);
            *t = ((v / 0x60) as i16).wrapping_sub(200);
            *s = (v % 0x60) as i16;
        }
    };
    f(&mut p.x, &mut p.sx);
    f(&mut p.y, &mut p.sy);
}

/// One step of a maneuver (game `+0x2590` script entry `+4` → 0xC-byte steps): heading change, length in
/// sub-units, and items `(op, value, at)` that fire when the rest of the step drops to `at` or below.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct ScriptStep {
    pub delta: i8,
    pub len: u16,
    pub items: Vec<(u8, u8, u16)>,
}

/// The maneuvers of `VehicleScript.vs` (0 TURN_RIGHT_SLOW, 1 TURN_LEFT_SLOW, 2 PARK, 3 PULL_OUT, 4 U_TURN, 5
/// DRIVE_AROUND, 6 SKID_RIGHT_1, 7 SKID_LEFT_1, 8 PULL_IN_2, 9 PULL_OUT_2, 10 CHANGE_TO_LEFT_LANE, 11
/// CHANGE_TO_RIGHT_LANE, 12 PULL_OUT_FROM_PARKED, 13 PULL_IN_FROM_PARKED). Step mapping from the file
/// (`formats::vehscript::Step`): `a` = heading change, `b` = length. The loader 0x6A4620 reads a step as the item
/// count (u16, to `+4`), `a` (byte, `+0`), `b` (u16, `+2`), then the items {u8, u8, u16} (run 49 a, as the parser);
/// the emulator `move_golden` start / script cases run the real file's steps through the original.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct Maneuvers(pub Vec<Vec<ScriptStep>>);

impl Maneuvers {
    pub fn from_file(scripts: &[formats::vehscript::Script]) -> Maneuvers {
        Self::from_description(&formats::actor_desc::ScriptStep::from_install(scripts))
    }
    pub fn from_description(scripts: &[Vec<formats::actor_desc::ScriptStep>]) -> Maneuvers {
        Maneuvers(scripts.iter().map(|s| s.iter().map(|st| ScriptStep { delta: st.a as i8, len: st.b, items: st.items.clone() }).collect()).collect())
    }
    // Only our generated geometry needs these corrections. Compare the complete
    // set on pull-out or a taken tile, never infer it from a sprite or city.
    pub(super) fn generated_v2(&self) -> bool {
        static GENERATED: std::sync::OnceLock<Maneuvers> = std::sync::OnceLock::new();
        self == GENERATED.get_or_init(|| Self::from_description(&formats::actor_desc::maneuvers_v2()))
    }

    fn steps(&self, m: u16) -> &[ScriptStep] {
        self.0.get(usize::from(m)).map_or(&[], |v| v.as_slice())
    }
}

/// The vehicle fields the drive reads and writes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mover {
    /// `+0x4A` heading (0 .. dirs − 1; 0 north, dirs/4 east, dirs/2 south, 3·dirs/4 west), `+0x4B` facing offset.
    pub heading: u8,
    pub facing_off: i8,
    /// `+0x49` current speed, `+0x50` stride speed.
    pub current: u8,
    pub effective: u8,
    /// `+0x54` (bit 0 top speed byte 5, bit 1 = a maneuver runs, bit 2 owned), `+0x158` (bits 3–4 / 5–6 lane
    /// offsets, bit 2 +1 speed, bit 7 the outer lane offset 0x0C / 0x54).
    pub flags_54: u32,
    pub flags_158: u32,
    /// `+0x5E` wait counter.
    pub wait: u8,
    /// `+0x58` maneuver, `+0x5A` step, `+0x5C` next item of the step.
    pub maneuver: u16,
    pub step: u16,
    pub item: u16,
    /// `+0x64`, `+0x68` heading as 16.16 fractions, `+0x6C`, `+0x70` signs, `+0x74` fraction accumulator, `+0x78`
    /// sign of the minor axis, `+0x7C` rest of the current step.
    pub axis_x: i32,
    pub axis_y: i32,
    pub dir_x: i32,
    pub dir_y: i32,
    pub acc: i32,
    pub minor: i32,
    pub rest: i32,
    /// Template (`+0x120`) byte 0 (facing count), bytes 4 / 5 (top speeds), byte 7 (heading shift to 256 steps).
    pub dirs: u8,
    pub top: [u8; 2],
    pub shift: u8,
    /// The way-point queue `+0x114`.
    pub queue: Vec<Waypoint>,
}

/// What [`Mover::drive_straight`] needs of tile slot 1 (`+0x98`): its `+0x2C` flags when it is a street tile.
pub type Slot1 = Option<u32>;

impl Mover {
    fn wrap_heading(&self, v: i32) -> u8 {
        let n = i32::from(self.dirs).max(1);
        v.rem_euclid(n) as u8
    }

    /// `Vehicle_set_axis` 0x613680: the 16.16 heading vector, signs and stride speed from `+0x4A` (on a 256-step
    /// circle: `heading << template[7]`; tangents from the table 0x8FCD70).
    pub fn set_axis(&mut self, tan: &[i32; 33]) {
        let u = (u32::from(self.heading) << (self.shift & 31)) as i32;
        let sx = if u == 0 || u > 0x7F { i32::from(u < 0x81) - 1 } else { 1 };
        let sy = if (0x41..=0xBF).contains(&u) { 1 } else if u < 0x40 || u > 0xC0 { -1 } else { 0 };
        if (0x20..0x60).contains(&u) || (0xA0..0xE0).contains(&u) {
            self.axis_x = 0x10000;
            let i = if !(0x20..0x60).contains(&u) {
                if u < 0xC0 { 0x20 - (u & 0x1F) } else { u & 0x1F }
            } else if u < 0x40 {
                0x20 - (u & 0x1F)
            } else {
                u & 0x1F
            };
            self.axis_y = tan[i as usize];
        } else {
            self.axis_y = 0x10000;
            let i = if u < 0x20 || (0x80..0xE0).contains(&u) { u & 0x1F } else { 0x20 - (u & 0x1F) };
            self.axis_x = tan[i as usize];
        }
        self.dir_x = sx;
        self.dir_y = sy;
        self.minor = sy;
        self.acc = 0;
        if self.axis_x < self.axis_y {
            self.minor = sx;
        }
        self.effective = if self.axis_y != self.axis_x { self.current } else { ((u32::from(self.current) * 2 + 2) / 3) as u8 };
    }

    /// `Vehicle_drive_straight` 0x613350(d, pos): towards the first way-point along its axis (`+0xA` x, else y).
    /// When the rest to it is more than `d` and lies in the way-point's direction: move `d` (heading n/4, 3n/4 or
    /// n/2, 0), return 0. Else arrive: the position becomes the way-point's (the rest counts as 0 when the
    /// direction is wrong), the way-point is dropped, `+0x54` bit 1 cleared; when the next way-point is straight
    /// with `+9` bit 0, its bit 1 = tile slot 1 is not a free taken tile (`+0x2C` 0x80 without lane bits);
    /// returns `d − rest`, or −1 when `d` was used up exactly.
    pub fn drive_straight(&mut self, d: i32, p: &mut PosW, slot1: Slot1) -> i32 {
        let Some(w) = self.queue.first().copied() else { return 0 };
        let n = u32::from(self.dirs);
        let (diff, wd) = if w.dx == 0 {
            ((i32::from(w.pos.y) - i32::from(p.y)) * 0x60 + i32::from(w.pos.sy) - i32::from(p.sy), w.dy)
        } else {
            ((i32::from(w.pos.x) - i32::from(p.x)) * 0x60 + i32::from(w.pos.sx) - i32::from(p.sx), w.dx)
        };
        let mut dist = diff.abs();
        let sgn = diff.signum();
        if d < dist && i32::from(wd) == sgn {
            if w.dx == 0 {
                if w.dy < 1 {
                    self.heading = 0;
                    p.sy = p.sy.wrapping_sub(d as i16);
                } else {
                    self.heading = (n >> 1) as u8;
                    p.sy = p.sy.wrapping_add(d as i16);
                }
            } else if w.dx > 0 {
                p.sx = p.sx.wrapping_add(d as i16);
                self.heading = (n >> 2) as u8;
            } else {
                p.sx = p.sx.wrapping_sub(d as i16);
                self.heading = ((n * 3) >> 2) as u8;
            }
            carry(p);
            return 0;
        }
        self.heading = if w.dx == 0 {
            if w.dy < 1 { 0 } else { (n >> 1) as u8 }
        } else if w.dx < 1 {
            ((n * 3) >> 2) as u8
        } else {
            (n >> 2) as u8
        };
        if i32::from(wd) != sgn {
            dist = 0;
        }
        *p = PosW::from_pos(w.pos);
        self.queue.remove(0);
        self.flags_54 &= !2;
        if let (Some(nw), Some(f)) = (self.queue.first_mut(), slot1) {
            if nw.kind == 0 && nw.b9 & 1 != 0 {
                if f & 0x80 == 0 || f & 0xF != 0 {
                    nw.b9 |= 2;
                } else {
                    nw.b9 &= !2;
                }
            }
        }
        if dist == d { -1 } else { d - dist }
    }

    /// `Vehicle_script_start` 0x6137D0(m): maneuver `m` (an owned fast vehicle — `+0x158` bit 2 and the current
    /// speed above the top speed — skids instead of turning: 0 → 6, 1 → 7); step 0, `+0x54` bit 1 set, the facing
    /// offset 0, the step's heading change applied, then [`Mover::set_axis`] and the items at the full length.
    pub fn script_start(&mut self, m: u16, scripts: &Maneuvers, tan: &[i32; 33]) {
        let top = if self.flags_54 & 1 == 0 { self.top[0] } else { self.top[1] };
        let mut m = m;
        if self.flags_158 & 4 != 0 && top < self.current {
            m = match m {
                0 => 6,
                1 => 7,
                m => m,
            };
        }
        // A two-stage approach can leave the car facing across the new
        // street. The short generated pull-out is relative to the departing
        // lane. Using the old heading drives over the pavement before the
        // lane adjustment at the end of the script.
        if m == 3 && self.dirs == 16 && scripts.generated_v2() {
            if let Some(w) = self.queue.get(1).filter(|w| w.kind == 0) {
                let left = matches!((self.heading, w.dx, w.dy),
                    (0, -1, 0) | (4, 0, -1) | (8, 1, 0) | (12, 0, 1));
                if left {
                    self.heading = self.wrap_heading(i32::from(self.heading) - 4);
                }
            }
        }
        self.maneuver = m;
        self.step = 0;
        self.item = 0;
        self.flags_54 |= 2;
        self.facing_off = 0;
        let (delta, len) = scripts.steps(m).first().map_or((0, 0), |s| (s.delta, s.len));
        self.rest = i32::from(len);
        self.heading = self.wrap_heading(i32::from(delta) + i32::from(self.heading));
        self.set_axis(tan);
        self.script_items(self.rest, scripts, tan);
    }

    /// `Vehicle_script_items` 0x613DC0(rest): the items of the current step from `+0x5C` on whose `at` is not
    /// below `rest`: 0 speed = v, 1 speed += v (1..=5), 2 facing offset = v, 3 facing offset += v (wrapped), 5 wait
    /// = v, 7 heading += v and [`Mover::set_axis`]; the stride speed follows the speed (2/3 on a diagonal).
    pub fn script_items(&mut self, rest: i32, scripts: &Maneuvers, tan: &[i32; 33]) {
        let Some(st) = scripts.steps(self.maneuver).get(usize::from(self.step)) else { return };
        let n = st.items.len() as u16;
        while self.item < n {
            let (op, v, at) = st.items[usize::from(self.item)];
            if i32::from(at) < rest {
                return;
            }
            let diag = self.axis_x == self.axis_y;
            let eff = |c: u8| if diag { ((u32::from(c) * 2 + 2) / 3) as u8 } else { c };
            match op {
                0 => {
                    self.current = v;
                    self.effective = eff(v);
                }
                1 => {
                    let c = v.wrapping_add(self.current);
                    self.current = if c == 0 { 1 } else if c > 5 { 5 } else { c };
                    self.effective = eff(self.current);
                }
                2 => self.facing_off = v as i8,
                3 => {
                    let n = self.dirs as i8;
                    let mut f = (v as i8).wrapping_add(self.facing_off);
                    while f < 0 {
                        f = f.wrapping_add(n);
                    }
                    while i32::from(self.dirs) <= i32::from(f) {
                        f -= n;
                    }
                    self.facing_off = f;
                }
                5 => self.wait = v,
                7 => {
                    let mut h = u32::from(v) + u32::from(self.heading);
                    let n = u32::from(self.dirs);
                    while n <= h {
                        h -= n;
                    }
                    self.heading = h as u8;
                    self.set_axis(tan);
                }
                _ => {}
            }
            self.item += 1;
        }
    }

    /// One move of `m` sub-units along the heading vector (inner part of 0x613B60).
    fn advance(&mut self, m: i32, p: &mut PosW) {
        let sgn = |d: i32, v: i16| if d < 1 { -v } else { v };
        if self.axis_x == 0 {
            p.sy = p.sy.wrapping_add(sgn(self.dir_y, m as i16));
        } else if self.axis_x == 0x10000 {
            p.sx = p.sx.wrapping_add(sgn(self.dir_x, m as i16));
            let ay = self.axis_y;
            if ay != 0 {
                if ay == 0x10000 {
                    p.sy = p.sy.wrapping_add(sgn(self.dir_y, m as i16));
                } else {
                    let prod = m.wrapping_mul(ay);
                    p.sy = p.sy.wrapping_add(sgn(self.dir_y, ((prod as u32) >> 16) as i16));
                    self.acc += prod & 0xFFFF;
                    while self.acc > 0xFFFF {
                        p.sy = p.sy.wrapping_add(self.minor as i16);
                        self.acc -= 0x10000;
                    }
                }
            }
        } else {
            let prod = m.wrapping_mul(self.axis_x);
            p.sx = p.sx.wrapping_add(sgn(self.dir_x, ((prod as u32) >> 16) as i16));
            self.acc += prod & 0xFFFF;
            while self.axis_y <= self.acc {
                p.sx = p.sx.wrapping_add(self.minor as i16);
                self.acc -= self.axis_y;
            }
            p.sy = p.sy.wrapping_add(sgn(self.dir_y, m as i16));
        }
    }

    /// `Vehicle_script_step` 0x613B60(d, pos): move `d` along the step (return 0) or to its end (return `d` − rest,
    /// −1 when used up exactly); then the step's items at the new rest and [`carry`].
    pub fn script_step(&mut self, d: i32, p: &mut PosW, scripts: &Maneuvers, tan: &[i32; 33]) -> i32 {
        let rest = self.rest;
        let ret = if d < rest {
            self.rest = rest - d;
            self.advance(d, p);
            0
        } else {
            let mut r = d - rest;
            if r == 0 {
                r = -1;
            }
            self.advance(rest, p);
            self.rest = 0;
            r
        };
        self.script_items(self.rest, scripts, tan);
        carry(p);
        ret
    }

    /// `Vehicle_drive_script` 0x6138A0(d, pos, speed): drive the running maneuver. No way-point: `+0x54` bit 1
    /// cleared, 0. A wait counter above the game speed counts down (return 0). Steps run while `d` lasts; at the end
    /// of the last one: stride speed = speed, facing offset 0, `+0x54` bit 1 cleared, the way-point dropped, and the
    /// lane set (next straight way-point: its lane on the cross axis; none: 0x18 / 0x48 by half, or 0x0C / 0x54
    /// with `+0x158` bit 7). Returns the rest of `d`.
    pub fn drive_script(&mut self, d: i32, p: &mut PosW, game_speed: u8, scripts: &Maneuvers, tan: &[i32; 33]) -> i32 {
        let mut d = d;
        if self.queue.is_empty() {
            self.flags_54 &= !2;
            return 0;
        }
        if self.wait != 0 {
            if game_speed < self.wait {
                self.wait -= game_speed;
                return 0;
            }
            self.wait = 0;
        }
        let nsteps = scripts.steps(self.maneuver).len() as u16;
        while self.step < nsteps {
            if d < 1 {
                break;
            }
            d = self.script_step(d, p, scripts, tan);
            if d != 0 {
                if d < 0 {
                    d = 0;
                }
                self.facing_off = 0;
                self.step += 1;
                if nsteps <= self.step {
                    break;
                }
                self.item = 0;
                let st = &scripts.steps(self.maneuver)[usize::from(self.step)];
                let (delta, len) = (st.delta, st.len);
                self.rest = i32::from(len);
                self.heading = self.wrap_heading(i32::from(delta) + i32::from(self.heading));
                self.set_axis(tan);
                self.script_items(self.rest, scripts, tan);
            }
        }
        if self.step == nsteps {
            self.effective = self.current;
            self.facing_off = 0;
            self.flags_54 &= !2;
            self.queue.remove(0);
            let outer = self.flags_158 & 0x80 != 0;
            match self.queue.first() {
                None => {
                    let lane = |s: i16| match (s > 0x2F, outer) {
                        (true, false) => 0x48,
                        (true, true) => 0x54,
                        (false, false) => 0x18,
                        (false, true) => 0x0C,
                    };
                    if self.heading != 0 && u32::from(self.dirs) >> 1 != u32::from(self.heading) {
                        p.sy = lane(p.sy);
                    } else {
                        p.sx = lane(p.sx);
                    }
                }
                Some(w) if w.kind == 0 => {
                    let off = |s: i16| if !outer { s } else if s > 0x2F { s + 0xC } else { s - 0xC };
                    if w.dx == 0 {
                        p.sx = off(w.pos.sx.into());
                    } else {
                        p.sy = off(w.pos.sy.into());
                    }
                }
                _ => {}
            }
        }
        d
    }
}

/// What [`move_waypoints`] asks its caller (run 33 A).
pub enum MoveCb<'q> {
    /// After a step that ends on another tile: the new position and the mover (the original then updates the tile
    /// slots: `Vehicle_slot0_release` 0x614040, vtable `+4` `Vehicle_set_pos` 0x615E80 — which runs the park again
    /// when `+0x158` bit 0 is set, as [`MoveCb::DeferredPark`] — and `Vehicle_fill_slots` 0x6145C0 with the queue
    /// the park left; moves the vehicle in the map's lists and, for an ownerless vehicle that is no tram, draws
    /// `rand() & 0x3F`). Answer ignored. The flag: whether the two slot calls are made. The original makes them
    /// only while the round has a current way-point that is not a stop (`Vehicle_move`, end of the round), so the
    /// arrival that empties the queue and crosses a tile leaves the slots and the junction as they were.
    TileChange(Pos, &'q mut Mover, bool),
    /// Tile slot 1 (`+0x98`) for [`Mover::drive_straight`]: its `+0x2C` flags when it is a street tile.
    Slot1,
    /// Tile slot 1 for the edge check at the top of every round (run 34 O): its x | y << 8 when it is a street tile
    /// whose `+0x2C` has 0x80 (taken), else `None`.
    Slot1Edge,
    /// The park at the end of a straight run (`owned` = `+0x54` bit 2): drive state `+0x4F` = 6; an ownerless
    /// vehicle answers the wait byte `(rand() & 0x7F) + 0x40`. Two way-points are appended to the queue.
    Park { owned: bool },
    /// The top of every round (after the edge check), `+0x158` bit 0 set: a park request left for later. Owned
    /// (`+0x54` bit 2): vtable slot `+0x40` (`Vehicle_park` 0x615730, call at 0x612370); else 0x615970. The caller
    /// runs it on the mover at the given working position (run 36 A, sds.02 tick 5000 of the busy goldens) and
    /// writes what the old head way-point's block holds after the park ([`crate::vehicle_route::PoolLog::head_after`];
    /// `None`: unchanged).
    DeferredPark(&'q mut Mover, Pos, &'q mut Option<Waypoint>),
    /// The top of every round, after the head way-point is read and before the deferred park: when `+0x60` bit 6 is
    /// set the caller runs `Vehicle_go_to_plan` 0x617090 on the mover at the working position (run 49 e5).
    GoToPlan(&'q mut Mover, Pos),
}

/// What [`move_waypoints`] did in the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveEnd {
    /// The stride is used up (or the vehicle stopped).
    Done,
    /// A wait counter is still running.
    Waiting,
    /// The queue is empty: the drive plan decides (0x6121F0 plan branch, not modelled here).
    NoWaypoint,
    /// A kind-2 way-point (stop on the tile and take it) is first: not modelled here.
    Stop,
}

/// The way-point branch of `Vehicle_move` 0x6121F0 for the kinds 0, 1, 3 and 4, until the stride is used up or
/// the queue holds something else. `on_tile_change(pos, queue)` runs after each step that ends on another tile (the original
/// then updates the tile slots, moves the vehicle in the map's lists and, for an ownerless vehicle that is no
/// tram, draws `rand() & 0x3F`). Kind 0 / 4: when the straight drive arrives (`Vehicle_drive_straight` returns
/// non-zero) and the next way-point is a kind-0 one with `+9` bits 0 and 1 (the park marker; bit 1 from tile slot 1,
/// [`MoveCb::Slot1`]), it is dropped and `Vehicle_add_stop` 0x5F6410(here, wait = not owned, ownerless: a random
/// wait byte, cur = here) appended, the head way-point's `+8` = 8, `+9` = 0, drive state 6 ([`MoveCb::Park`];
/// run 33 A, tick 414 of the real-set-up golden). `+0x158` bit 0 (a park request left for later): the park again
/// at the top of every round ([`MoveCb::DeferredPark`], run 36 A); `+0x60` bit 6: 0x617090 again
/// ([`MoveCb::GoToPlan`], run 49 e5). Not modelled: the drive plan kind-2 flags, kind 2.
///
/// The top of every round (run 34 O, sds.02 tick 7885 of the real-set-up golden): when tile slot 1 is a taken
/// street tile ([`MoveCb::Slot1Edge`]) and the stride reaches the edge of the tile in the direction of travel
/// (0x617490 on `+8` / `+9`, as [`super::vehicle::VehicleCore::cross_edge`]), the stride loses the rest to the
/// edge, and a kind-0 head way-point for another tile than slot 1's gets a kind-1 one in front (maneuver 5, the
/// head's `+0xA` / `+0xB`, at the edge position; `fresh` counts these front way-points while they are in the queue).
/// The edge is written to `+8` / `+9` only: the end of the round puts the working position back (same tile), so the
/// vehicle keeps its place unless the round ends early on a running wait counter.
///
/// `d_io`: the stride in, the stride left out (run 34 A: the original's `param_2` is one variable through the whole
/// loop, so a kind-2 stop or the drive plan that follows gets only what the way-points before it left; tick 901 of
/// the real-set-up golden: a car that parked in mid-stride drove its PULL_IN maneuver with a fresh stride, ended it
/// a tick early and left its stop one tick early).
/// [`move_waypoints`]: the most a round drives above the original's top speed (one tile, 0x60 sub-units).
const STRIDE_ROUND: i32 = 0x60;

#[allow(clippy::too_many_arguments)]
pub fn move_waypoints(
    v: &mut Mover,
    pos: &mut Pos,
    d_io: &mut i32,
    fresh: &mut usize,
    game_speed: u8,
    scripts: &Maneuvers,
    tan: &[i32; 33],
    mut cb: impl FnMut(MoveCb) -> Option<u32>,
) -> MoveEnd {
    let mut d = *d_io;
    loop {
        *d_io = d;
        if d < 1 {
            return MoveEnd::Done;
        }
        let mut edge = None;
        if let Some(s1) = cb(MoveCb::Slot1Edge) {
            let along_x = v.axis_x == 0x10000;
            let (sub, dir) = if along_x { (pos.sx, v.dir_x) } else { (pos.sy, v.dir_y) };
            let (rest, at) = if dir < 1 { (i32::from(sub), 0i8) } else { (0x5F - i32::from(sub), 0x5F) };
            if rest <= d {
                d -= rest;
                *d_io = d;
                let mut e = *pos;
                if along_x {
                    e.sx = at;
                } else {
                    e.sy = at;
                }
                edge = Some(e);
                // (without the maneuver table — VehicleScript.vs not loaded, test set-ups only — the kind-1 way-point
                // would end at once and a vehicle on the edge push it again every round for ever: no push then)
                if let Some(h) = v.queue.first().copied().filter(|_| !scripts.steps(5).is_empty()) {
                    let (x1, y1) = ((s1 & 0xFF) as u16, ((s1 >> 8) & 0xFF) as u16);
                    if (x1 != h.pos.x as u16 || y1 != h.pos.y as u16) && h.kind == 0 {
                        v.queue.insert(0, Waypoint { kind: 1, pos: e, b8: 5, b9: 0, dx: h.dx, dy: h.dy });
                        *fresh += 1;
                    }
                }
            }
        }
        // the head is read before the deferred park (the original keeps that pointer for the switch below, even when
        // the park re-routed the queue and freed it: BUGS.md GV2; the old bytes, as the emulator's allocator, which
        // never reuses a block, keeps them and the goldens with such parks agree)
        let mut head = v.queue.first().copied();
        cb(MoveCb::GoToPlan(v, edge.unwrap_or(*pos)));
        if v.flags_158 & 1 != 0 {
            let at = edge.unwrap_or(*pos);
            // the switch below reads the head pointer taken before the park (BUGS.md GV2): when the park freed that
            // way-point's block (the game's LIFO pool 0x7A5920) and a re-route took it again, the block now holds
            // another way-point (run 56 b tick 6642, run 57 a tick 6997: a corner one, whose maneuver the switch
            // starts and which then runs on over the real head, `+0x54` bit 1); not taken again: its old bytes
            let mut after = None;
            cb(MoveCb::DeferredPark(v, at, &mut after));
            if head.is_some() {
                if let Some(w) = after {
                    head = Some(w);
                }
            }
        }
        let Some(w) = head else { return MoveEnd::NoWaypoint };
        if v.wait != 0 {
            if game_speed < v.wait {
                v.wait -= game_speed;
                // the round ends before its end: `+8` / `+9` keep the edge
                if let Some(e) = edge {
                    *pos = e;
                }
                return MoveEnd::Waiting;
            }
            v.wait = 0;
        }
        let mut p = PosW::from_pos(*pos);
        // Fan large city (run 82 g): above the original's top speed (only the level of detail's fast ticks,
        // `tick::lod`) a round drives at most one tile; the rest of the stride goes on in the next round, so the
        // tile changes, the tile slots and the edge test above come tile by tile as at the original's speeds
        let full = d;
        if game_speed > super::lod::MAX_SPEED {
            d = d.min(STRIDE_ROUND);
        }
        let rest = full - d;
        // the round's current way-point (the original's local pointer): read again after a straight run arrives
        let mut current = Some(w.kind);
        match w.kind {
            0 | 4 => {
                v.flags_158 = (v.flags_158 & !0x18) | ((i32::from(w.dx) << 3) as u32 & 0x18);
                v.flags_158 = (v.flags_158 & !0x60) | ((i32::from(w.dy) << 5) as u32 & 0x60);
                let slot1 = cb(MoveCb::Slot1);
                d = v.drive_straight(d, &mut p, slot1);
                if d != 0 {
                    *fresh = fresh.saturating_sub(1);
                    if d < 0 {
                        d = 0;
                    }
                    if v.queue.first().is_some_and(|w| w.kind == 0 && w.b9 & 3 == 3) {
                        v.queue.remove(0);
                        *fresh = fresh.saturating_sub(1);
                        let here = p.to_pos();
                        let owned = v.flags_54 & 4 != 0;
                        let b9 = cb(MoveCb::Park { owned }).unwrap_or(0) as u8;
                        crate::path::add_stop(&mut v.queue, here, u8::from(!owned), if owned { 0 } else { b9 }, here);
                        if let Some(h) = v.queue.first_mut() {
                            h.b8 = 8;
                            h.b9 = 0;
                        }
                    }
                    current = v.queue.first().map(|w| w.kind);
                }
                d += rest;
            }
            1 => {
                let script = u16::from(w.b8) | u16::from(w.b9) << 8;
                // A new straight route can replace a running turn. Its
                // generated pass must not resume the discarded corner.
                if v.flags_54 & 2 == 0 || (script == 5 && v.maneuver != 5 && scripts.generated_v2()) {
                    v.script_start(script, scripts, tan);
                }
                let n = v.queue.len();
                d = v.drive_script(d, &mut p, game_speed, scripts, tan);
                if v.queue.len() < n {
                    *fresh = fresh.saturating_sub(1);
                }
                if v.wait == 0 {
                    d += rest;
                }
            }
            3 => d = 0,
            _ => return MoveEnd::Stop,
        }
        if p.x == pos.x && p.y == pos.y {
            pos.sx = p.sx as i8;
            pos.sy = p.sy as i8;
        } else {
            *pos = p.to_pos();
            cb(MoveCb::TileChange(*pos, v, current.is_some_and(|k| k != 2)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_turns_and_stops_reach_their_lanes_before_the_snap() {
        let desc = formats::actor_desc::ActorDescription::parse(r#"{"generated":"procedural-v2"}"#).unwrap();
        let scripts = Maneuvers::from_description(&desc.scripts);
        let tan = crate::trig::Tables::build().tan;
        for (m, side, forward) in [
            (0, 48, 48), (1, -48, 48), (6, 48, 48), (7, -48, 48),
            (2, 20, 24), (3, -20, 48), (4, -48, 48), (5, 0, 97),
            (8, 20, 119), (9, -20, 120), (10, -48, 96), (11, 48, 96),
            (12, -12, 48), (13, 12, 48),
        ] {
            let mut v = Mover { dirs: 16, shift: 4, current: 3, ..Default::default() };
            // A second script prevents drive_script from correcting either coordinate.
            let turn = Waypoint { kind: 1, pos: PosW::default().to_pos(), b8: m, b9: 0, dx: 0, dy: 0 };
            v.queue = vec![turn, turn];
            let mut p = PosW::default();
            v.script_start(m.into(), &scripts, &tan);
            for _ in 0..192 {
                v.drive_script(1, &mut p, 1, &scripts, &tan);
                if m == 5 && 96 * p.y + p.sy == -48 {
                    assert!(96 * p.x + p.sx <= -16, "clear the parked car");
                }
                if v.queue.len() == 1 { break; }
            }
            assert_eq!(v.queue.len(), 1);
            assert_eq!((96 * p.x + p.sx, -96 * p.y - p.sy), (side, forward), "script {m}");
        }
    }

    #[test]
    fn generated_pass_replaces_a_superseded_turn() {
        let scripts = Maneuvers::from_description(&formats::actor_desc::maneuvers_v2());
        let tan = crate::trig::Tables::build().tan;
        let mut v = Mover { dirs: 16, shift: 4, current: 2, ..Default::default() };
        let mut pos = Pos { x: 5, y: 5, sx: 24, sy: 0 };
        let road = Waypoint { kind: 0, pos: Pos { y: 1, ..pos }, b8: 0, b9: 0, dx: 0, dy: -1 };
        v.queue = vec![Waypoint { kind: 1, b8: 5, ..road }, road];
        v.script_start(0, &scripts, &tan);
        let mut fresh = 1;
        for _ in 0..48 {
            let mut d = 2;
            move_waypoints(&mut v, &mut pos, &mut d, &mut fresh, 1, &scripts, &tan, |_| None);
            assert!(pos.sx < 48);
        }
        assert_eq!((v.maneuver, pos.sx, pos.sy), (5, 24, 0));
    }

    #[test]
    fn generated_short_exit_stays_on_the_road_through_a_left_turn() {
        let scripts = Maneuvers::from_description(&formats::actor_desc::maneuvers_v2());
        let tan = crate::trig::Tables::build().tan;
        for (heading, dx, dy, sx, sy, lane) in [
            (0, -1, 0, 92, 49, 72), (4, 0, -1, 47, 92, 24),
            (8, 1, 0, 4, 47, 24), (12, 0, 1, 49, 4, 72),
        ] {
            let mut v = Mover { dirs: 16, shift: 4, current: 6, heading, ..Default::default() };
            let mut p = PosW { x: 5, y: 5, sx, sy };
            let straight = Waypoint { kind: 0, pos: Pos { x: 5, y: 5, sx: lane, sy: lane }, b8: 0, b9: 0, dx, dy };
            v.queue = vec![Waypoint { kind: 1, b8: 3, ..straight }, straight];
            v.script_start(3, &scripts, &tan);
            for _ in 0..64 {
                v.drive_script(1, &mut p, 1, &scripts, &tan);
                let (tile, cross) = if dx == 0 { (p.x, p.sx) } else { (p.y, p.sy) };
                assert_eq!((tile, cross >= 48), (5, lane >= 48));
                if v.queue.len() == 1 { break; }
            }
            assert_eq!(v.queue.len(), 1);
        }
    }

    #[test]
    fn generated_pull_out_keeps_the_turn_on_the_stop_row() {
        let desc = formats::actor_desc::ActorDescription::parse(r#"{"generated":"procedural-v2"}"#).unwrap();
        let scripts = Maneuvers::from_description(&desc.scripts);
        let tan = crate::trig::Tables::build().tan;
        let mut v = Mover { dirs: 16, shift: 4, current: 6, heading: 8, ..Default::default() };
        let mut p = PosW { x: 5, y: 5, sx: 24, sy: 24 };
        let east = Waypoint { kind: 0, pos: Pos { x: 9, y: 6, sx: 72, sy: 24 }, b8: 0, b9: 0, dx: 1, dy: 0 };
        // Southbound two-stage stop, followed by a short pull-out straight into an eastbound route.
        for (m, next) in [(8, Waypoint { kind: 2, ..east }), (3, east)] {
            v.queue = vec![Waypoint { kind: 1, b8: m, ..east }, next];
            v.script_start(m.into(), &scripts, &tan);
            for _ in 0..128 {
                v.drive_script(1, &mut p, 1, &scripts, &tan);
                if v.queue.len() == 1 { break; }
            }
            assert_eq!(v.queue.len(), 1);
            assert_eq!(p.y, east.pos.y);
            if m == 8 { assert!(p.sy < 48, "stop on the road half"); }
        }
        assert_eq!(p.sy, i16::from(east.pos.sy));
    }

    /// A straight run of 5 tiles east and a stride of 8 tiles: (tile changes, end position, stride left, end).
    fn run(game_speed: u8) -> (Vec<(i16, i16)>, Pos, i32, MoveEnd) {
        let mut v = Mover { dirs: 4, ..Default::default() };
        v.queue.push(Waypoint { kind: 0, pos: Pos { x: 10, y: 5, sx: 0x30, sy: 0x18 }, b8: 0, b9: 0, dx: 1, dy: 0 });
        let mut pos = Pos { x: 5, y: 5, sx: 0x30, sy: 0x18 };
        let mut d = 8 * 0x60;
        let mut fresh = 0;
        let mut tiles = Vec::new();
        let mut updates = Vec::new();
        let end = move_waypoints(&mut v, &mut pos, &mut d, &mut fresh, game_speed, &Maneuvers(Vec::new()), &[0; 33], |c| {
            if let MoveCb::TileChange(p, _, slots) = c {
                tiles.push((p.x, p.y));
                updates.push(slots);
            }
            None
        });
        // every tile change before the arrival refills the slots; the arriving one does not
        assert_eq!(updates.pop(), Some(false));
        assert!(updates.iter().all(|&u| u));
        (tiles, pos, d, end)
    }

    /// Run 82 g: above the original's top speed (the level of detail's fast ticks) a round drives at most a tile, so
    /// the tile changes come tile by tile; the end and the stride left are the same as in one round.
    #[test]
    fn fast_stride_goes_tile_by_tile() {
        let (t10, p10, d10, e10) = run(10);
        let (t80, p80, d80, e80) = run(80);
        assert_eq!(t10, [(10, 5)]);
        assert_eq!(t80, [(6, 5), (7, 5), (8, 5), (9, 5), (10, 5)]);
        assert_eq!((p10, d10, e10), (p80, d80, e80));
        assert_eq!(p80, Pos { x: 10, y: 5, sx: 0x30, sy: 0x18 });
        assert_eq!((d80, e80), (3 * 0x60, MoveEnd::NoWaypoint));
    }
}
