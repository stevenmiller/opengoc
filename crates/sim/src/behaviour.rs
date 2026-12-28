// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-tick behaviour of people and hoods: the goal engine's small, fully decoded rules
//! (docs/systems/behaviour.md).
//!
//! A person carries one **order** (`+0x54`, the 0x70-byte "route" of orders.md) whose goal list (`+0x54` inside the
//! order: count `+0x58`, head `+0x5C`, tail `+0x60`) holds **goals** (0x28-byte records, kind byte `+5`). Every
//! slow tick the class's behaviour method runs the head goal; when the list is empty the order's own step
//! function (civilians: the resident idle machine below; gangsters: one handler per order type) plans the next
//! goals. Everything here was checked against the original in the p-code emulator (EmuTrace oracle); the golden
//! values are in the tests at the bottom.

use crate::rng::GameRng;

/// Goal kinds (byte `+5` of a goal; names from the debug panel 0x719F90).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GoalKind {
    /// "Stop Goal": stand; `+8` i16 timer, `+0xA` mode (0 = count down, 1 = until released).
    Stop = 1,
    /// "Walk Goal": `+8`/`+9` direction (i8 −1/0/1 each), `+0xA` destination `Pos`, `+0x10` action, `+0x11` flag.
    Walk = 2,
    /// "Shoot Goal": `+8` target, `+0xC` phase (split up, get gun out, face, shoot, move to target, put away).
    Shoot = 3,
    Die = 4,
    /// "Flee Goal": `+8` scary object, `+0xC`/`+0xD` direction, `+0xE` count.
    Flee = 5,
    /// "Tail Goal": `+0xC` sub-goal list, `+0x1C` phase (start, to a source, to last known position, patrol, tail).
    Tail = 6,
    Scan = 7,
    Throw = 8,
    /// "Fire Goal" — the person is burning ("They are burning").
    Fire = 9,
    /// The vehicle goal: `+0xC` phase 1 getting in, 2 travelling, 3 getting out.
    Vehicle = 10,
    /// Going straight to the target: `+8` target.
    MoveTo = 11,
    /// Watch goal (no debug name; `+8` timer, `+0xA` mode, `+0xC` watched object; run by `tick::goals::watch_tick`,
    /// pushed by `GoalList_push_watch` 0x565790, e.g. police patrols). Run 49 d5 (was a verify note).
    Kind12 = 12,
    /// Close combat: `+0xC` phase (attack first, attacking, attacked, defend, defending, defended, —, running).
    CloseCombat = 13,
    /// Act goal (no debug name; `+8` sub-kind, `+9` ticks, `+0xA` repeats: short idle animation sequences; run by
    /// `tick::goals::act_start` / `act_tick`, verified there). Run 49 d5 (was a verify note).
    Kind14 = 14,
}

/// Person action / animation byte `+0x11` (debug panel "Action = …").
pub mod action {
    pub const WALK: u8 = 0;
    pub const RUN: u8 = 1;
    pub const STAND: u8 = 2;
    pub const FLEE: u8 = 3;
    pub const SMOKE: u8 = 4;
    pub const LOOK: u8 = 5;
    pub const GET_OUT: u8 = 6;
    pub const USE: u8 = 7;
}

/// Hour of the lieutenant's schedule (`Hood1F_tick` 0x496DF0 stores it in `+0x244`):
/// `(time − week_start) / (hour_unit × 60)`, unsigned 32-bit (so a time before the week start gives a huge value).
/// `hour_unit` is the global 0x7C4754 (= hour length / 24 = 500), so the week has 24 schedule hours.
pub fn lieutenant_hour(time: u32, week_start: u32, hour_unit: u32) -> u32 {
    time.wrapping_sub(week_start) / hour_unit.wrapping_mul(60)
}

/// Frame advance used by every animated goal: `frame += speed` (byte), wrapped by `% count` when it reaches
/// the frame count of the current animation / direction.
pub fn advance_frame(frame: u8, speed: u8, count: u8) -> u8 {
    let f = frame.wrapping_add(speed);
    if count <= f {
        f % count
    } else {
        f
    }
}

// ------------------------------------------------------------------------------------------------------------
// Civilian destinations (0x606840)
// ------------------------------------------------------------------------------------------------------------

/// What the destination picker asks the map.
pub trait DestinationMap {
    /// Map size in blocks (game `+0x2C8`, `+0x2CC`); a block is 5 × 5 tiles.
    fn size_blocks(&self) -> (i32, i32);
    /// The tile is a possible destination: it exists, its kind (tile slot `+0x20`) is 2..=11, its flags (slot
    /// `+0x88`) have none of `0x4C0`, slot `+0xC8` is 0 and it has a street door (`Building_street_door`).
    fn tile_ok(&self, x: i16, y: i16) -> bool;
    /// Side of the city (0x606540: −1 / 0 / 1 from the per-column table game `+0x1398`); 0 = no side.
    fn district(&self, x: i16, y: i16) -> i8;
    /// Byte `+0x68` of the block object (game `+0` table, index `by × width + bx`): how busy the block is.
    fn block_density(&self, bx: i32, by: i32) -> u8;
}

/// The first draw of the picker: `rand() % 10` → (density threshold, may cross to the other side).
pub fn destination_threshold(r10: i32) -> (u8, bool) {
    match r10 {
        0 => (10, false),
        1 => (30, true),
        2 | 3 => (140, false),
        4 => (110, false),
        5 => (90, false),
        6 => (70, false),
        7 => (50, false),
        8 => (30, false),
        _ => (20, false),
    }
}

/// A position: tile and sub-tile (0..0x5F) coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Pos {
    pub x: i16,
    pub y: i16,
    pub sx: i8,
    pub sy: i8,
}

/// `0x606840` (`this` = the result, argument = the walker's position): a random destination for a civilian.
///
/// Draws `rand() % 10` once (threshold), then per attempt `x = rand() % (w × 5)`, `y = rand() % (h × 5)`; a
/// suitable tile (on the walker's side unless the threshold roll allowed crossing) becomes the result (sub-tile
/// 0x30, 0x30); if the block's density is above the threshold, one more draw `rand() & 0xFF < density` accepts it
/// at once. Otherwise the search goes on and the **last** suitable tile after 100 attempts wins. The attempt
/// counter is a byte and the loop only ends once a tile was found: on a map without any suitable tile the original
/// never returns (BUGS.md GB1); here `None` after `max_attempts`.
pub fn pick_destination<M: DestinationMap>(rng: &mut GameRng, map: &M, from: Pos, max_attempts: u32) -> Option<Pos> {
    let (threshold, cross) = destination_threshold(rng.next() % 10);
    let (w, h) = map.size_blocks();
    let mut found: Option<Pos> = None;
    let mut attempts: u8 = 0;
    let mut total = 0u32;
    loop {
        if attempts >= 100 && found.is_some() {
            return found;
        }
        if total >= max_attempts {
            return found;
        }
        total += 1;
        let x = (rng.next() % (w * 5)) as i16;
        let y = (rng.next() % (h * 5)) as i16;
        let mut accept = false;
        if map.tile_ok(x, y) {
            let side_ok = cross || {
                let d = map.district(x, y);
                let f = map.district(from.x, from.y);
                d == 0 || f == 0 || d == f
            };
            if side_ok {
                let density = map.block_density(i32::from(x / 5), i32::from(y / 5));
                if threshold < density && (rng.next() & 0xFF) < i32::from(density) {
                    accept = true;
                }
                found = Some(Pos { x, y, sx: 0x30, sy: 0x30 });
            }
        }
        attempts = attempts.wrapping_add(1);
        if accept {
            return found;
        }
    }
}

/// `Pos_city_side` 0x606540: on which side of the column's band a tile lies. `column` is the 8-byte record of
/// game `+0x1398 + (x / 5) × 8`: `flags` (bit 0: slanted band; bits 1–7: the band's first block row `b`) and the
/// signed byte at `+4` (`c`, the slant). Plain band: −1 above row `b·5 + 1`, 1 below `b·5 + 3`, else 0. Slanted:
/// the band runs from block row `b` to `b + c` (`c` ≥ 0) or `b + c` to `b` (`c` < 0) and the tile's column inside the
/// block (`x % 5`: 0 or 4) decides at the ends. The bands are the river (`map::Map::bands`, save chunk 0 river table;
/// `new_city::finish` draws the river blocks from it): −1 / 1 = north / south of the river.
pub fn city_side(x: i16, y: i16, flags: u32, c: i8) -> i8 {
    let y = i32::from(y);
    let b = ((flags & 0xFE) >> 1) as i32;
    let m = x % 5;
    if flags & 1 == 0 {
        let base = b * 5;
        if y < base + 1 {
            return -1;
        }
        return (base + 3 < y) as i8;
    }
    let c = i32::from(c);
    if c >= 0 {
        if y < b * 5 + 1 {
            return -1;
        }
        if (c + b) * 5 + 3 < y {
            return 1;
        }
        if m == 0 {
            1
        } else if m == 4 {
            -1
        } else {
            0
        }
    } else {
        if y < (c + b) * 5 + 1 {
            return -1;
        }
        if b * 5 + 3 < y {
            return 1;
        }
        if m == 0 {
            -1
        } else if m == 4 {
            1
        } else {
            0
        }
    }
}

/// A map tile as `Pos_building_enterable` sees it (tile object fields / virtual slots).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileView {
    /// Byte `+7` (slot `+0x20`).
    pub kind: i8,
    /// Slot `+0x88`: `(+0x38 >> 3) & 0xFFFF07FF`.
    pub flags: u32,
    /// Slot `+0xC8`: `+0x38 & 7` (buildings). Streets: not reachable, every reader of this field (0x609CF0 and the
    /// recruit searches of `gang_ai_recruit`) tests kind 1..=10 before it (run 47 V2; 0x7C0BD8 is the help-mode
    /// flag, docs/systems/ui.md, read only by front-end code).
    pub busy: u8,
    /// `+0x18` (i16 at slot `+0x1C` + 0xC): building type, row of the table at game `+0x7BC` (0x14 bytes).
    pub building_type: i16,
    /// `+0x56`, `+0x58`: the main tile of the building (read on the block's centre tile).
    pub main: (i16, i16),
    /// Streets: bit 0 of byte `+0x28` (walkable) and byte `+0x29` (street kind).
    pub street_ok: bool,
    pub street_kind: u8,
}

pub trait StreetMap {
    fn tile(&self, x: i16, y: i16) -> Option<TileView>;
    /// Byte `game[+0x7BC] + type × 0x14 + 10 + side` ≠ −1: the building type has a door on that side.
    fn door_on_side(&self, building_type: i16, side: u8) -> bool;
    /// Any of the 4 bytes `game + 0x1220 + kind × 4` is set.
    fn street_kind_used(&self, kind: u8) -> bool;
    /// The tile size of the rules (`MapSize::rule_size`): the exe's literal 200 × 160 (0x60B040's clamp) on every
    /// city that is not large; a Fan large city's own size (run 82 f, docs/fan_large_city_step6.md).
    fn rule_tiles(&self) -> (i16, i16) {
        (200, 160)
    }
}

/// `Pos_building_enterable` 0x609CF0: whether the building at `pos` (kind 1..10, flags without 0x480, not busy;
/// the block's centre tile stands for its kind-2 building's main tile) has a door side with a walkable street tile
/// next to it. One draw, `rand() % 4`, picks the side tried first (0 west, 1 south, 2 north, 3 east — dx, dy =
/// (−1, 0), (0, 1), (0, −1), (1, 0)); the others follow in order. Nothing is stored: the caller then walks into
/// the building.
pub fn building_enterable<M: StreetMap>(rng: &mut GameRng, map: &M, x: i16, y: i16) -> bool {
    // run 34 J: as the emulator's "X609cf0" probe (only while draw_probe notes are on)
    crate::draw_probe::note(|| format!("B {x},{y} seed={:x}", rng.seed));
    fn usable(t: &TileView) -> bool {
        t.kind > 0 && t.kind < 11 && t.flags & 0x480 == 0 && t.busy == 0
    }
    let (mut x, mut y) = (x, y);
    let mut t = match map.tile(x, y) {
        Some(t) if usable(&t) => t,
        _ => return false,
    };
    if x % 5 == 2 && y % 5 == 2 {
        if t.kind != 2 {
            return false;
        }
        (x, y) = t.main;
        t = match map.tile(x, y) {
            Some(t) if usable(&t) => t,
            _ => return false,
        };
    }
    door_scan(rng, map, &t, x, y)
}

/// The door scan of 0x609CF0 / `Pos_street_tile_near` 0x609F40 (its label 0x60A3A8) on the building tile `t` at
/// (x, y), with no test of the tile itself: one draw `rand() % 4` for the first side, then the doors of the
/// building type in side order, true at the first one with a walkable street tile in use next to it.
pub fn door_scan<M: StreetMap>(rng: &mut GameRng, map: &M, t: &TileView, x: i16, y: i16) -> bool {
    let mut side = (rng.next() % 4) as u8;
    for _ in 0..4 {
        if map.door_on_side(t.building_type, side) {
            let (dx, dy) = match side {
                0 => (-1, 0),
                1 => (0, 1),
                2 => (0, -1),
                _ => (1, 0),
            };
            if let Some(n) = map.tile(x + dx, y + dy) {
                if n.kind == 0 && n.street_ok && map.street_kind_used(n.street_kind) {
                    return true;
                }
            }
        }
        side = (side + 1) & 3;
    }
    false
}

// ------------------------------------------------------------------------------------------------------------
// The resident's idle machine (Civilian_behave 0x5D2740, type 0x10 with no goal left)
// ------------------------------------------------------------------------------------------------------------

/// What a resident (type 0x10) does when its goal list is empty. Its order (type 0, created on demand) uses the
/// phase bits 10–14 of `+0x0C` as a small state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleStep {
    /// Phase 0 (or any order type ≠ 0 / unknown phase): slot `+0x84` = `Civilian_new_walk` 0x5D25A0 (a random
    /// destination, phase 1, runs with chance 1/64, see [`walks_run`]).
    NewWalk,
    /// Phase 1, `rand() & 7 == 0`: phase 2 (nothing else this tick).
    StayOutside,
    /// Phase 1 otherwise: [`building_enterable`] (0x609CF0, one more draw when the building qualifies);
    /// enterable → path into the building (0x568870), phase 2, slot `+0x80`; else → [`IdleStep::NewWalk`].
    TryEnter,
    /// Phase 2: push a stop goal of `ticks` = `rand() % 32 + 16`, phase 0, slot `+0x80`.
    Stand { ticks: i16 },
    /// Phase 3: `Place_building`, phase 0, slot `+4` (move to the building's position).
    Reappear,
}

/// One step of the resident idle machine for the given phase (draws 0 or 1 random numbers).
pub fn resident_idle_step(phase: u8, rng: &mut GameRng) -> IdleStep {
    match phase {
        1 => {
            if rng.next() & 7 == 0 {
                IdleStep::StayOutside
            } else {
                IdleStep::TryEnter
            }
        }
        2 => IdleStep::Stand { ticks: (rng.next() % 32 + 16) as i16 },
        3 => IdleStep::Reappear,
        _ => IdleStep::NewWalk,
    }
}

/// `Civilian_new_walk` 0x5D25A0: after the destination draws, `rand() & 0x3F == 0` sets the order's run flag
/// (`+0x0C` bit 4) — one walk in 64 is run.
pub fn walks_run(rng: &mut GameRng) -> bool {
    rng.next() & 0x3F == 0
}

// ------------------------------------------------------------------------------------------------------------
// Stop goal (kind 1)
// ------------------------------------------------------------------------------------------------------------

/// Result of one tick of a stop goal for a civilian (`Civilian_behave` case 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopTick {
    /// The goal is over (`0x5E0670`: drop it, pick the standing animation, slot `+0x80`).
    Finished,
    /// Still standing; the animation was (re)chosen when the frame was 0.
    Standing,
}

/// One tick of a stop goal: only when the animation frame `+0x0F` is 0 is the goal checked — finished when
/// (mode 0 and timer < 1) or (mode 1 and timer == 1), otherwise the idle animation is re-chosen
/// ([`stop_idle_action`]); then, in mode 0, `timer −= speed` (not below 0). Mode 1 never counts down: something
/// else sets the timer to 1 to release the person.
pub fn stop_goal_tick(timer: &mut i16, mode: u8, frame: u8, speed: u8, choose_anim: impl FnOnce()) -> StopTick {
    if frame == 0 {
        if (mode == 0 && *timer < 1) || (mode == 1 && *timer == 1) {
            return StopTick::Finished;
        }
        choose_anim();
    }
    if mode == 0 {
        *timer = (*timer - i16::from(speed)).max(0);
    }
    StopTick::Standing
}

/// `Person_idle_anim` 0x5E0560: the idle animation of a standing person. Returns the new (action `+0x11`, body
/// set `+0x58`). `body` = `+0x58` (8: the body set of the act goal's look-at-a-spot sub-kind 3, `tick::goals::act_start`, with its own idle
/// actions 6 / 7 / 8), `variant` = `+0x60`,
/// `id` = object id `+0x40`, `flag` = bit 0 of `+0x64`. Actions 0x13 / 0x14 are left alone without a draw.
pub fn stop_idle_action(cur: u8, body: u8, variant: u8, id: u32, flag: bool, rng: &mut GameRng) -> (u8, u8) {
    if cur == 0x13 || cur == 0x14 {
        return (cur, body);
    }
    if body == 8 {
        if cur == 6 {
            return (7, body);
        }
        if rng.next() & 7 == 0 {
            return (cur, body);
        }
        return (if cur == 7 { 8 } else { 7 }, body);
    }
    match variant {
        0 => {
            let r = rng.next() & 0x3F;
            let a = if r == 0 {
                if id & 3 == 0 {
                    action::SMOKE
                } else {
                    action::LOOK
                }
            } else if r < 10 {
                action::LOOK
            } else {
                action::STAND
            };
            (a, body)
        }
        3 => {
            if flag {
                (action::STAND, body)
            } else {
                (action::GET_OUT, 8)
            }
        }
        _ => {
            if rng.next() & 0x3F == 0 {
                (action::LOOK, body)
            } else {
                (action::STAND, body)
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// Walk goal (kind 2)
// ------------------------------------------------------------------------------------------------------------

/// The distance a walker moves this tick: `step × speed` where `step` is the signed per-frame step of the
/// animation (table game `+0x858` → animation → direction `+0xC` → frame); then `rand() & 0x1F == 0` adds
/// `rand() % 3 − 1` (1 in 32 ticks the walker is one sub-unit faster or slower). Always 1 or 2 draws.
pub fn walk_step(frame_step: i8, speed: u8, rng: &mut GameRng) -> i32 {
    let mut d = i32::from(frame_step) * i32::from(speed);
    if rng.next() & 0x1F == 0 {
        d += rng.next() % 3 - 1;
    }
    d
}

/// Moves `pos` by `step` in direction `dir` (each −1/0/1) towards `dest` (`Civilian_behave` walk case):
/// sub-tile coordinates carry into the tile (`0x609A00`, 0x60 sub-units per tile), and an axis that passed the
/// destination (the sign of the remaining distance no longer equals the direction, `0x609B30` / `0x609B70`) is
/// set to the destination.
pub fn walk_move(pos: Pos, dest: Pos, dir: (i8, i8), step: i32) -> Pos {
    let step = step as i16;
    let mut x = pos.x;
    let mut y = pos.y;
    let mut sx = i16::from(pos.sx).wrapping_add(i16::from(dir.0).wrapping_mul(step));
    let mut sy = i16::from(pos.sy).wrapping_add(i16::from(dir.1).wrapping_mul(step));
    fn carry(t: &mut i16, s: &mut i16) {
        if *s > 0x5F || *s < 0 {
            let v = (i32::from(*t) + 200) * 0x60 + i32::from(*s);
            *t = ((v / 0x60) as i16).wrapping_sub(200);
            *s = (v % 0x60) as i16;
        }
    }
    carry(&mut x, &mut sx);
    carry(&mut y, &mut sy);
    fn sign(v: i32) -> i8 {
        (v > 0) as i8 - (v < 0) as i8
    }
    let rx = (i32::from(dest.x) - i32::from(x)) * 0x60 - i32::from(sx) + i32::from(dest.sx);
    if i32::from(dir.0) != i32::from(sign(rx)) {
        sx = i16::from(dest.sx);
        x = dest.x;
    }
    let ry = (i32::from(dest.y) - i32::from(y)) * 0x60 + i32::from(dest.sy) - i32::from(sy);
    if i32::from(dir.1) != i32::from(sign(ry)) {
        sy = i16::from(dest.sy);
        y = dest.y;
    }
    Pos { x, y, sx: sx as i8, sy: sy as i8 }
}

// ------------------------------------------------------------------------------------------------------------
// Goal start (slot +0x80: 0x5D7110, hoods 0x6F65C0 → 0x5D7110)
// ------------------------------------------------------------------------------------------------------------

/// `Person_start_goal` 0x5D7110 begins with `rand() & 7 == 0` → clear bit 7 of `+0x64` (one draw whenever the
/// person has an order, before looking at the goal).
pub fn start_goal_clears_flag(rng: &mut GameRng) -> bool {
    rng.next() & 7 == 0
}

/// Death animation chosen when a die goal starts (0x5D7110 kind 4): body set 12 always 0x17, otherwise
/// `rand() % 8` picks one of 0x17, 0x18, 0x19, 0x1A, 0x1C, 0x1D, 0x1E, 0x1F (0x1B is never chosen).
pub fn death_action(body: u8, rng: &mut GameRng) -> u8 {
    const TABLE: [u8; 8] = [0x17, 0x18, 0x19, 0x1A, 0x1C, 0x1D, 0x1E, 0x1F];
    if body == 12 {
        0x17
    } else {
        TABLE[(rng.next() % 8) as usize]
    }
}

// ------------------------------------------------------------------------------------------------------------
// Hoods noticing enemies (Hood_add_seen 0x6F66E0, Hood_find_enemy 0x6F76B0)
// ------------------------------------------------------------------------------------------------------------

/// `Hood_add_seen` 0x6F66E0: a gang hood (types 0x1C / 0x1D / 0x1F) of another gang whose `+0x84` bit `8 + g` is
/// set for the looker's gang g is spotted when `rand() % 63 + intelligence (+0x80) > stealth (+0xB0)` (one draw).
/// Without that bit there is no draw and he stays unseen (unless the debug switch game `+0x23EC` is on).
pub fn spots_enemy_hood(rng: &mut GameRng, stealth: u8, intelligence: u8) -> bool {
    rng.next() % 63 + i32::from(intelligence) > i32::from(stealth)
}

/// Adding a person to the seen / linked list of an actor (`+0x2C` four slots, count = bits 5–6 of `+0x28`):
/// returns the slot written and the new count. The original stores at slot `count` and increments the 2-bit count
/// with wrap-around, and its "list full" test (`(+0x28 & 0x60) < 0x80`, 0x6F69A0 / 0x6F6B10) can never fail — so
/// the 4th person makes the count 0 and the hood forgets everyone (BUGS.md GB2, verified in the emulator). With
/// `fix_gb2` a full list (count 3) takes no one more.
pub fn seen_list_add(count: u8, fix_gb2: bool) -> Option<(usize, u8)> {
    let count = count & 3;
    if fix_gb2 && count == 3 {
        return None;
    }
    Some((count as usize, (count + 1) & 3))
}

/// The tiles `Hood_look_around` 0x6F6B10 looks at, in order (offsets from the hood's tile): his own tile, then for
/// each ring r = 1..9 the left and right columns interleaved (`(−r, i)`, `(r, i)` for i = −r..=r), then the top and
/// bottom rows without the corners (`(i, −r)`, `(i, r)` for i = −r+1..r−1). Code-read (the order decides the order
/// of the spotting draws).
pub fn look_around_order() -> Vec<(i16, i16)> {
    let mut v = vec![(0, 0)];
    for r in 1i16..10 {
        for i in -r..=r {
            v.push((-r, i));
            v.push((r, i));
        }
        for i in (-r + 1)..r {
            v.push((i, -r));
            v.push((i, r));
        }
    }
    v
}

/// One person in a hood's seen list (`+0x2C`, count in `+0x28` bits 5–6), as `Hood_find_enemy` judges him.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeenPerson {
    /// Tile distance |dx| + |dy| from the looker.
    pub distance: i32,
    pub alive: bool,
    /// Slot `+0xB4`: the gang of the hood he is shooting at (0xF: shooting at a non-hood; −1: not shooting).
    pub shooting_at: i32,
    /// Type 0x1A..0x1F (0x712D30).
    pub is_hood: bool,
    /// `+0x84 & 0x1F` (0xF = no gang).
    pub gang: u8,
}

/// Whether a seen person is an enemy (0x6F76B0, second half): he is shooting at the looker's gang; or he is a
/// gang hood and `v = attitude(his gang) − (loyalty >> 3) + 16` (attitude = `Actor_attitude` 0x5A4400 =
/// `(hostility − fear + 256) >> 1` of the looker towards that gang, loyalty `+0x9C`) beats the looker's gang's
/// stance towards that gang (gang `+0x4BB + g`): cease fire (2) → v > 50 inside the own territory (gang bit grid at
/// his block), v > 200 elsewhere; aggression (3) → v > 50; war (4) → always; alliance / peace → never.
/// Own-gang hoods never get here with the stance (run 49 a5, code-read): the seen list takes a hood of the looker's
/// own gang only when he shoots at that gang (`tick::hood_goals::add_seen`, `tg == g` skipped), and such a man is
/// an enemy by the first test; so the own-gang byte of the stance word (2 = cease fire for the human gang in all 4
/// saves) is never read for own members.
pub fn is_enemy(my_gang: u8, p: &SeenPerson, attitude: i32, loyalty: u8, stance: u8, in_own_territory: bool) -> bool {
    if p.shooting_at == i32::from(my_gang) {
        return true;
    }
    if !p.is_hood || p.gang == 0xF {
        return false;
    }
    let v = (attitude & 0xFF) - i32::from(loyalty >> 3) + 16;
    match stance {
        2 => {
            if in_own_territory {
                v > 50
            } else {
                v > 200
            }
        }
        3 => v > 50,
        4 => true,
        _ => false,
    }
}

/// The enemy a hood goes for: the nearest (|dx| + |dy| < 10 tiles, the first one on ties) alive enemy of the list.
pub fn nearest_enemy(candidates: &[(SeenPerson, bool)]) -> Option<usize> {
    let mut best = 10;
    let mut pick = None;
    for (i, (p, enemy)) in candidates.iter().enumerate() {
        if *enemy && p.distance < best && p.alive {
            best = p.distance;
            pick = Some(i);
        }
    }
    pick
}

// ------------------------------------------------------------------------------------------------------------
// Group members (Person19_tick 0x702B40)
// ------------------------------------------------------------------------------------------------------------

/// Number of moves a group member (type 0x19) makes around its spot when its stop goal's counter is 0:
/// `(rand() & 6) + 8` = 8, 10, 12 or 14.
pub fn group_moves(rng: &mut GameRng) -> i16 {
    (rng.next() & 6) as i16 + 8
}

/// A new sub-tile coordinate for a group member's step (one axis): starting from the spot's own value `start`
/// (`+0x78` / `+0x79` after the street-door adjustment), draw `rand() % 6 × 16 + 8` (8, 24, …, 88) while the value
/// equals the spot's `home` value or the member's current one. x first, then y.
pub fn group_spot(rng: &mut GameRng, start: u8, home: u8, current: u8) -> u8 {
    let mut v = start;
    while v == home || v == current {
        v = (((rng.next() % 6) as u8) << 4).wrapping_add(8);
    }
    v
}

// ------------------------------------------------------------------------------------------------------------
// Orders of gangsters (Hood1C_tick 0x4C3DD0)
// ------------------------------------------------------------------------------------------------------------

/// Order types whose end makes the gangster say something (`Gangster_next_order` 0x4C5D70: slot
/// `+0x88(5, 3, 0x14, 1)` before the order is deleted).
pub fn order_end_speech(order_type: u8) -> bool {
    matches!(order_type, 1 | 2 | 6..=10 | 12 | 14 | 15 | 17..=21 | 23..=28 | 31)
}

/// What `Gangster_next_order` 0x4C5D70 does around the order that ends (flags = order `+0x0C`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderEnd {
    /// Crime report 0x481860(gangster, type): plan order (bit 5), not gathering (bit 7), in a gang, bit 1 and
    /// `Order_far_enough` 0x568380 true (the order's progress bits `+8` bits 10..14 past a per-type step; ported as
    /// `tick::accountant_orders::far_enough`, run 47 V2).
    pub report_crime: bool,
    /// `Lieutenant_order_done` 0x495770: plan order (bit 5), he has a lieutenant (`+0xC0`), and not gathering or
    /// already reported (bit 15).
    pub tell_lieutenant: bool,
    /// Slot `+0x88(5, 3, 0x14, 1)`: [`order_end_speech`].
    pub speech: bool,
}

pub fn order_end(flags: u32, order_type: u8, in_gang: bool, has_lieutenant: bool, check_568380: bool) -> OrderEnd {
    let plan = flags & 0x20 != 0;
    let gathering = flags & 0x80 != 0;
    OrderEnd {
        report_crime: plan && !gathering && in_gang && flags & 2 != 0 && check_568380,
        tell_lieutenant: plan && (!gathering || flags & 0x8000 != 0) && has_lieutenant,
        speech: order_end_speech(order_type),
    }
}

/// `Gangster_next_order` then takes the **first** order of the queue `+0x88` (FIFO, `OrderQueue_pop` 0x5691A0;
/// verified in the emulator: queue of 2 → the head becomes current, the second the new head, count 1; empty queue →
/// no current order). The new order starts a crime event (0x481670) when it is a plan order (bit 5, not 7) of a
/// gang member with bit 1 set.
pub fn order_start_crime(flags: u32, in_gang: bool) -> bool {
    flags & 0x80 == 0 && flags & 0x20 != 0 && in_gang && flags & 2 != 0
}

/// The step function `Hood1C_tick` runs for an order whose goals are used up (order type → handler address).
/// Types 3, 4, 5, 10, 11, 22 and ≥ 32 have none and go straight to `Gangster_next_order` 0x4C5D70; type 0 with
/// target x = −1 is deleted instead.
pub fn order_step_handler(order_type: u8) -> u32 {
    match order_type {
        0 => 0x4CB870,
        1 => 0x4CBD00,
        2 => 0x4CC070,
        6 => 0x4CC470,
        7 => 0x4CD730,
        8 => 0x4CE040,
        9 => 0x4CCEF0,
        12 => 0x4CE760,
        13 => 0x4CEB50,
        14 => 0x4CEF70,
        15 => 0x4CF0A0,
        16 => 0x4CED60,
        17 => 0x4D0060,
        18 => 0x4D0B10,
        19 => 0x4D1200,
        20 => 0x4D45B0,
        21 => 0x4D2250,
        23 => 0x4D2840,
        24 => 0x4D6060,
        25 => 0x4D2950,
        26 => 0x4D6E40,
        27 => 0x4D3290,
        28 => 0x4D3AB0,
        29 => 0x4D4460,
        30 => 0x4CB0C0,
        31 => 0x4CB340,
        _ => 0x4C5D70,
    }
}

/// What `Order_plan` 0x568870 builds as the first goals of an order (other types: nothing, returns 0 — their step
/// function builds the goals).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanKind {
    /// Type 0 (goto, also the civilians' walks): path-find to `+0x14` (0x564060; run = flag bit 4, bit 3 passed on).
    Path,
    /// Type 3: `+0x20` = 0, goals towards the target object `+0x1C` (0x5658B0).
    TowardsTarget,
    /// Type 4 (stand): one stop goal in mode 1 (until released), appended.
    StandUntilReleased,
    /// Type 0x17 (ambush): no goals, but the order counts as planned.
    Nothing,
    /// Types 0x1A (kill) / 0x1D (tail): a tail goal on the target object (flags 0x23 / 0x21), appended.
    Tail,
}

pub fn order_plan_kind(order_type: u8) -> Option<PlanKind> {
    match order_type {
        0 => Some(PlanKind::Path),
        3 => Some(PlanKind::TowardsTarget),
        4 => Some(PlanKind::StandUntilReleased),
        0x17 => Some(PlanKind::Nothing),
        0x1A | 0x1D => Some(PlanKind::Tail),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fake map of the emulator runs: every tile suitable, no sides, one density everywhere.
    struct Flat {
        w: i32,
        h: i32,
        density: u8,
    }
    impl DestinationMap for Flat {
        fn size_blocks(&self) -> (i32, i32) {
            (self.w, self.h)
        }
        fn tile_ok(&self, _: i16, _: i16) -> bool {
            true
        }
        fn district(&self, _: i16, _: i16) -> i8 {
            0
        }
        fn block_density(&self, _: i32, _: i32) -> u8 {
            self.density
        }
    }

    /// Number of `rand()` calls between two generator states (a test helper).
    fn draw_count(start: u32, rng: &GameRng) -> u32 {
        let mut probe = GameRng::new(start);
        let mut n = 0;
        while probe.seed != rng.seed {
            probe.next();
            n += 1;
            assert!(n < 10_000);
        }
        n
    }

    /// 0x606840 in the emulator (Map_tile_at → one fake tile of kind 5, street door found, sides stubbed to 0,
    /// fake block table): seed, w, h, density → result tile, number of draws, seed after.
    #[test]
    fn destination_matches_the_original() {
        let cases: [(u32, i32, i32, u8, (i16, i16), u32, i32); 10] = [
            (0x3039, 4, 4, 200, (4, 15), 4, 1449997005),
            (1, 4, 4, 0, (14, 9), 201, 937793608),
            (0xDEADBEEF, 6, 3, 90, (0, 12), 4, 1295661667),
            (0x777, 5, 5, 255, (13, 14), 4, 912633195),
            (0x1234, 4, 4, 60, (1, 5), 201, 1933671951),
            (0x99, 3, 7, 120, (10, 19), 4, -1222893267),
            (0xABCDE, 8, 8, 30, (2, 34), 4, 789725954),
            (0x42, 2, 9, 141, (6, 15), 4, 1163384230),
            (0x72, 4, 4, 40, (6, 8), 16, 1729076610),
            (0x72, 5, 3, 200, (21, 7), 4, -449387306),
        ];
        for (seed, w, h, density, tile, draws, after) in cases {
            let mut rng = GameRng::new(seed);
            let map = Flat { w, h, density };
            let from = Pos { x: 5, y: 5, sx: 0x30, sy: 0x30 };
            let p = pick_destination(&mut rng, &map, from, 100_000).unwrap();
            assert_eq!((p.x, p.y, p.sx, p.sy), (tile.0, tile.1, 0x30, 0x30), "seed {seed:#x}");
            assert_eq!(rng.seed as i32, after, "seed {seed:#x}");
            assert_eq!(draw_count(seed, &rng), draws, "seed {seed:#x}");
        }
    }

    /// Civilian_behave 0x5D2740 on a resident with an empty goal list (emulator): phase → draws, result.
    #[test]
    fn resident_idle_matches_the_original() {
        let mut r = GameRng::new(0x3039);
        assert_eq!(resident_idle_step(2, &mut r), IdleStep::Stand { ticks: 16 });
        let mut r = GameRng::new(1);
        assert_eq!(resident_idle_step(2, &mut r), IdleStep::Stand { ticks: 25 });
        let mut r = GameRng::new(0xBEEF);
        assert_eq!(resident_idle_step(1, &mut r), IdleStep::StayOutside);
        let mut r = GameRng::new(0x10);
        assert_eq!(resident_idle_step(1, &mut r), IdleStep::TryEnter);
        let mut r = GameRng::new(2);
        assert_eq!(resident_idle_step(1, &mut r), IdleStep::TryEnter);
        let mut r = GameRng::new(5);
        assert_eq!(resident_idle_step(0, &mut r), IdleStep::NewWalk);
        assert_eq!(draw_count(5, &r), 0);
    }

    /// Stop goal of a civilian (emulator): seed, timer, mode, speed → timer after, action, frame after.
    #[test]
    fn stop_goal_matches_the_original() {
        // (seed, timer, mode, speed, timer after, finished, action after, draws)
        let cases = [
            (0x3039u32, 10i16, 0u8, 2u8, 8i16, false, action::STAND, 1u32),
            (1, 1, 0, 3, 0, false, action::STAND, 1),
            (0x55, 0, 0, 1, 0, true, action::STAND, 0),
            (7, 5, 1, 1, 5, false, action::STAND, 1),
        ];
        for (seed, timer, mode, speed, after, finished, act, draws) in cases {
            let mut rng = GameRng::new(seed);
            let mut t = timer;
            let mut anim = action::STAND;
            let res = stop_goal_tick(&mut t, mode, 0, speed, || {
                anim = stop_idle_action(anim, 0, 0, 0x1234, false, &mut rng).0
            });
            assert_eq!(res == StopTick::Finished, finished, "seed {seed:#x}");
            assert_eq!(t, after, "seed {seed:#x}");
            assert_eq!(anim, act);
            assert_eq!(draw_count(seed, &rng), draws);
            if !finished {
                assert_eq!(advance_frame(0, speed, 4), speed);
            }
        }
    }

    /// Walk goal of a civilian (emulator; per-frame step 3, 4 frames, start sub-x 10 → destination sub-x 40 in the
    /// same tile, direction (1, 0)): seed, speed → sub-x after, draws.
    #[test]
    fn walk_matches_the_original() {
        let cases = [(0x3039u32, 2u8, 10i8, 40i8, 15i8, 2u32), (8, 2, 10, 40, 15, 2), (0x2F, 1, 10, 40, 14, 2), (0x99, 3, 30, 35, 35, 1)];
        for (seed, speed, sub, dsub, after, draws) in cases {
            let mut rng = GameRng::new(seed);
            let d = walk_step(3, speed, &mut rng);
            let pos = Pos { x: 5, y: 5, sx: sub, sy: 10 };
            let dest = Pos { x: 5, y: 5, sx: dsub, sy: 10 };
            let p = walk_move(pos, dest, (1, 0), d);
            assert_eq!((p.x, p.y, p.sx, p.sy), (5, 5, after, 10), "seed {seed:#x}");
            assert_eq!(draw_count(seed, &rng), draws);
            assert_eq!(advance_frame(0, speed, 4), speed);
        }
    }

    #[test]
    fn walk_carries_into_the_next_tile() {
        let p = walk_move(Pos { x: 5, y: 5, sx: 90, sy: 2 }, Pos { x: 7, y: 5, sx: 10, sy: 2 }, (1, 0), 12);
        assert_eq!(p, Pos { x: 6, y: 5, sx: 6, sy: 2 });
        let p = walk_move(Pos { x: 5, y: 5, sx: 4, sy: 2 }, Pos { x: 3, y: 5, sx: 10, sy: 2 }, (-1, 0), 12);
        assert_eq!(p, Pos { x: 4, y: 5, sx: 88, sy: 2 });
    }

    /// Run 82 g (Fan large city, the level of detail's fast ticks at 8 × speed 10): a step of 2.5 tiles stops on the
    /// way-point it passes (each axis), it does not run on past it; a step short of it carries over the tiles.
    #[test]
    fn walk_fast_step_stops_at_the_waypoint() {
        let step = 3 * 80;
        let dest = Pos { x: 7, y: 5, sx: 0x30, sy: 0x30 };
        assert_eq!(walk_move(Pos { x: 6, y: 5, sx: 0x30, sy: 0x30 }, dest, (1, 0), step), dest);
        assert_eq!(walk_move(Pos { x: 8, y: 6, sx: 0x10, sy: 0x10 }, dest, (-1, -1), step), dest);
        let far = Pos { x: 20, y: 5, sx: 0x30, sy: 0x30 };
        assert_eq!(walk_move(Pos { x: 6, y: 5, sx: 0x30, sy: 0x30 }, far, (1, 0), step), Pos { x: 9, y: 5, sx: 0, sy: 0x30 });
    }

    /// Hood1F_tick 0x496DF0 (emulator, dead lieutenant so only the hour is computed).
    #[test]
    fn lieutenant_hour_matches_the_original() {
        assert_eq!(lieutenant_hour(1_000_000, 10_000, 500), 33);
        assert_eq!(lieutenant_hour(39_999, 10_000, 500), 0);
        assert_eq!(lieutenant_hour(40_000, 10_000, 500), 1);
        assert_eq!(lieutenant_hour(5, 10, 500), 143_165);
        assert_eq!(lieutenant_hour(750_000, 30_000, 500), 24);
    }

    /// Pos_city_side 0x606540 (emulator, 14 runs): (x, y, column flags, slant) → side.
    #[test]
    fn city_side_matches_the_original() {
        let cases: [(i16, i16, u32, i8, i8); 14] = [
            (7, 20, 0x0A, 0, -1),
            (7, 27, 0x0A, 0, 0),
            (7, 29, 0x0A, 0, 1),
            (5, 27, 0x0B, 2, 1),
            (9, 27, 0x0B, 2, -1),
            (7, 27, 0x0B, 2, 0),
            (7, 40, 0x0B, 2, 1),
            (7, 10, 0x0B, 2, -1),
            (5, 20, 0x0B, -2, -1),
            (9, 20, 0x0B, -2, 1),
            (6, 20, 0x0B, -2, 0),
            (6, 15, 0x0B, -2, -1),
            (6, 29, 0x0B, -2, 1),
            (6, 26, 0x0B, 0, 0),
        ];
        for (x, y, f, c, want) in cases {
            assert_eq!(city_side(x, y, f, c), want, "{x},{y},{f:#x},{c}");
        }
    }

    /// The one-block map of the emulator runs of 0x609CF0: a kind-3 building of type 2 at (1, 1), streets on some
    /// sides (walkable flag, street kind), optionally a kind-2 centre tile at (2, 2) pointing at (1, 1).
    struct Block {
        doors: [bool; 4],
        streets: [Option<(bool, u8)>; 4],
        busy: u8,
        centre: bool,
        used_kind: u8,
    }
    impl StreetMap for Block {
        fn tile(&self, x: i16, y: i16) -> Option<TileView> {
            let side = match (x, y) {
                (1, 1) => return Some(TileView { kind: 3, busy: self.busy, building_type: 2, ..Default::default() }),
                (2, 2) if self.centre => return Some(TileView { kind: 2, main: (1, 1), ..Default::default() }),
                (0, 1) => 0,
                (1, 2) => 1,
                (1, 0) => 2,
                (2, 1) => 3,
                _ => return None,
            };
            self.streets[side].map(|(ok, k)| TileView { kind: 0, street_ok: ok, street_kind: k, ..Default::default() })
        }
        fn door_on_side(&self, t: i16, side: u8) -> bool {
            t == 2 && self.doors[side as usize]
        }
        fn street_kind_used(&self, kind: u8) -> bool {
            kind == self.used_kind
        }
    }

    /// Pos_building_enterable 0x609CF0 (emulator, 7 runs).
    #[test]
    fn building_enterable_matches_the_original() {
        let s5 = Some((true, 5));
        let cases: [(u32, (i16, i16), [bool; 4], [Option<(bool, u8)>; 4], u8, bool, bool, u32); 7] = [
            (0x3039, (1, 1), [true; 4], [s5; 4], 0, false, true, 1),
            (1, (1, 1), [false, false, false, true], [s5; 4], 0, false, true, 1),
            (2, (1, 1), [false, false, false, true], [s5, s5, s5, Some((false, 5))], 0, false, false, 1),
            (3, (1, 1), [true; 4], [s5, None, None, s5], 1, false, false, 0),
            (0x77, (2, 2), [false, true, false, false], [None, s5, None, None], 0, true, true, 1),
            (0x55, (1, 1), [true; 4], [Some((true, 6)); 4], 0, false, false, 1),
            (0x99, (1, 1), [true, false, true, false], [Some((true, 6)), None, s5, None], 0, false, true, 1),
        ];
        for (seed, pos, doors, streets, busy, centre, want, draws) in cases {
            let map = Block { doors, streets, busy, centre, used_kind: 5 };
            let mut rng = GameRng::new(seed);
            assert_eq!(building_enterable(&mut rng, &map, pos.0, pos.1), want, "seed {seed:#x}");
            assert_eq!(draw_count(seed, &rng), draws);
        }
    }

    /// Person_idle_anim 0x5E0560 (emulator, 10 runs plus the MP6 receiver's action/body/variant/id/flag inputs):
    /// (seed, action, body, variant, id, flag) → (action, body, draws).
    #[test]
    fn idle_anim_matches_the_original() {
        let cases: [(u32, u8, u8, u8, u32, bool, (u8, u8), u32); 11] = [
            (0x3039, 2, 8, 0, 0, false, (2, 8), 1),
            (1, 7, 8, 0, 0, false, (8, 8), 1),
            (5, 6, 8, 0, 0, false, (7, 8), 0),
            (0x100, 2, 8, 0, 0, false, (7, 8), 1),
            (7, 2, 0, 3, 0, false, (6, 8), 0),
            (7, 2, 0, 3, 0, true, (2, 0), 0),
            (0x99, 2, 0, 1, 0, false, (2, 0), 1),
            (0x14, 2, 0, 1, 0, false, (2, 0), 1),
            (0x14, 0x13, 0, 0, 0, false, (0x13, 0), 0),
            (9, 2, 0, 0, 0x1235, false, (5, 0), 1),
            // MP6 #2243's action/body/variant/id/flag inputs; a synthetic seed selects LOOK.
            (9, 2, 0, 0, 0x8C3, false, (5, 0), 1),
        ];
        for (seed, cur, body, var, id, flag, want, draws) in cases {
            let mut rng = GameRng::new(seed);
            assert_eq!(stop_idle_action(cur, body, var, id, flag, &mut rng), want, "seed {seed:#x}");
            assert_eq!(draw_count(seed, &rng), draws);
        }
    }

    /// Person_start_goal 0x5D7110 on a die goal (emulator, 4 runs): the flag draw, then the death animation.
    #[test]
    fn die_start_matches_the_original() {
        for (seed, body, clears, act) in [(0x3039u32, 0u8, true, 28u8), (1, 3, false, 26), (0x77, 12, false, 23), (0x99, 5, false, 24)] {
            let mut rng = GameRng::new(seed);
            assert_eq!(start_goal_clears_flag(&mut rng), clears);
            assert_eq!(death_action(body, &mut rng), act);
        }
    }

    /// Person19_tick 0x702B40 with a mode-1 stop goal (emulator, 5 runs; door / path helpers stubbed).
    #[test]
    fn group_member_matches_the_original() {
        let mut r = GameRng::new(0x3039);
        assert_eq!(group_moves(&mut r), 8);
        let mut r = GameRng::new(1);
        assert_eq!(group_moves(&mut r), 8);
        // (seed, home x, current x, home y, current y) -> (x, y, draws)
        for (seed, hx, cx, hy, cy, want, draws) in [
            (0x3039u32, 8u8, 24u8, 40u8, 40u8, (56u8, 88u8), 6u32),
            (1, 8, 8, 8, 24, (88, 88), 2),
            (0x777, 88, 72, 56, 8, (56, 88), 4),
        ] {
            let mut rng = GameRng::new(seed);
            let x = group_spot(&mut rng, hx, hx, cx);
            let y = group_spot(&mut rng, hy, hy, cy);
            assert_eq!((x, y), want, "seed {seed:#x}");
            assert_eq!(draw_count(seed, &rng), draws);
        }
    }

    /// Hood_add_seen 0x6F66E0 (emulator, 5 runs): stealth, intelligence, known bit → spotted, draws.
    #[test]
    fn spotting_matches_the_original() {
        for (seed, stealth, intel, spotted) in [(0x3039u32, 100u8, 60u8, false), (1, 100, 60, true), (0x99, 10, 0, true), (0x99, 200, 100, false)] {
            let mut rng = GameRng::new(seed);
            assert_eq!(spots_enemy_hood(&mut rng, stealth, intel), spotted, "seed {seed:#x}");
            assert_eq!(draw_count(seed, &rng), 1);
        }
    }

    /// Hood_find_enemy 0x6F76B0 with a prepared seen list (emulator, 11 runs; looker in gang 1 at (20, 20), seen
    /// hoods not shooting, bit grid stubbed).
    #[test]
    fn enemy_choice_matches_the_original() {
        let att = |h: i32, f: i32| (h - f + 256) >> 1;
        // (people: (dx, dy, gang, alive)), hostility / fear per gang, loyalty, stances, territory -> pick
        type Case = (Vec<(i32, i32, u8, bool)>, [i32; 4], [i32; 4], u8, [u8; 4], bool, Option<usize>);
        let cases: Vec<Case> = vec![
            (vec![(3, 0, 2, true), (1, 1, 2, true), (0, 5, 3, true)], [0, 0, 200, 100], [0; 4], 64, [0, 0, 3, 3], false, Some(1)),
            (vec![(3, 0, 2, true), (1, 1, 2, true), (0, 5, 3, true)], [0, 0, 0, 255], [0, 0, 255, 0], 64, [0, 0, 3, 3], false, Some(2)),
            (vec![(9, 0, 2, true), (5, 5, 2, true)], [0; 4], [0; 4], 255, [0, 0, 4, 0], false, Some(0)),
            (vec![(2, 0, 2, false), (4, 0, 2, true)], [0; 4], [0; 4], 0, [0, 0, 4, 0], false, Some(1)),
            (vec![(1, 0, 2, true)], [0, 0, 180, 0], [0; 4], 0, [0, 0, 2, 0], false, Some(0)),
            (vec![(1, 0, 2, true)], [0, 0, 180, 0], [0; 4], 0, [0, 0, 2, 0], true, Some(0)),
            (vec![(1, 0, 2, true)], [0, 0, 255, 0], [0; 4], 0, [0, 0, 2, 0], false, Some(0)),
            (vec![(1, 0, 2, true)], [0; 4], [0, 0, 88, 0], 0, [0, 0, 2, 0], false, None),
            (vec![(1, 0, 2, true)], [0; 4], [0, 0, 88, 0], 0, [0, 0, 2, 0], true, Some(0)),
            (vec![(1, 0, 2, true)], [0; 4], [0, 0, 88, 0], 0, [0, 0, 1, 0], true, None),
            (vec![(1, 0, 2, true)], [0; 4], [0; 4], 255, [0, 0, 3, 0], false, Some(0)),
        ];
        for (people, host, fear, loyalty, stances, territory, want) in cases {
            let list: Vec<(SeenPerson, bool)> = people
                .iter()
                .map(|&(dx, dy, g, alive)| {
                    let p = SeenPerson { distance: dx.abs() + dy.abs(), alive, shooting_at: -1, is_hood: true, gang: g };
                    let g = g as usize;
                    let e = is_enemy(1, &p, att(host[g], fear[g]), loyalty, stances[g], territory);
                    (p, e)
                })
                .collect();
            assert_eq!(nearest_enemy(&list), want, "{people:?}");
        }
    }

    #[test]
    fn small_tables() {
        assert_eq!(destination_threshold(1), (30, true));
        assert_eq!(destination_threshold(3), (140, false));
        assert_eq!(order_step_handler(15), 0x4CF0A0);
        assert_eq!(order_step_handler(22), 0x4C5D70);
        assert!(order_end_speech(18) && !order_end_speech(13));
        assert_eq!(order_plan_kind(0x1A), Some(PlanKind::Tail));
        let e = order_end(0x22, 7, true, true, true);
        assert!(e.report_crime && e.tell_lieutenant && e.speech);
        let e = order_end(0xA2, 13, true, true, true);
        assert!(!e.report_crime && !e.tell_lieutenant && !e.speech);
        assert!(order_end(0x80A2, 13, true, true, true).tell_lieutenant);
        assert!(order_start_crime(0x22, true) && !order_start_crime(0xA2, true));
        // GB2 (emulator: count 3 + a spotted hood -> slot 3 = +0x38 written, count 0)
        assert_eq!(seen_list_add(3, false), Some((3, 0)));
        assert_eq!(seen_list_add(3, true), None);
        assert_eq!(seen_list_add(1, false), Some((1, 2)));
        let o = look_around_order();
        assert_eq!(o.len(), 19 * 19);
        assert_eq!(&o[..9], &[(0, 0), (-1, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1), (0, -1), (0, 1)]);
    }
}
