// SPDX-License-Identifier: GPL-3.0-or-later
//! The goal kinds of people that `sim::behaviour` does not have yet (docs/systems/behaviour.md, "Goal kinds"):
//! flee (5), tail (6), scan (7), throw (8), move to target (11), watch (12), close combat (13), act (14) and the
//! hoods' "fall" goal (15), plus the goal start (slot `+0x80`, `Person_start_goal` 0x5D7110) for every kind and the
//! facing / direction helpers they use.
//!
//! A goal is kept as its original 0x28-byte record ([`Goal`]): the byte offsets in the code below are the
//! original's. Pointer fields (`+8` / `+0xC` of some kinds) hold a **handle** (`0` = none) that the caller's
//! [`GoalCtx`] resolves; the person running the goal is a [`Body`] (the fields of the person object the goal code
//! reads and writes). Everything the goal code does to other objects, the map or the path finder goes through
//! [`GoalCtx`], in the original's order, so the random numbers are drawn in the same order.
//!
//! Functions marked **verified** were run in the emulator (EmuMap oracle on fabricated objects; golden values in
//! the tests at the bottom).

use crate::behaviour::{self, action, Pos};
use crate::rng::GameRng;
use std::collections::VecDeque;

/// Goal-list edits (`GoalList_smooth` 0x563670 and its passes).
#[path = "goal_list.rs"]
pub mod list;

// ------------------------------------------------------------------------------------------------------------
// Facing tables and direction helpers
// ------------------------------------------------------------------------------------------------------------

/// The direction bytes of the game object `+0x948 ..= +0x979` (set by the game constructor 0x650EE0):
/// `+0x94C + 3·vx + vy` = facing `+0x0E`, `+0x955 + 3·vx + vy` = second facing `+0x10` for a unit vector
/// (vx, vy ∈ −1..1), and the 16-direction table `+0x969 + k` (k = −16..16) of [`face_dirs`].
pub const FACING: [u8; 0x32] = [
    2, 1, 0, 3, 0, 7, 4, 5, 6, // +0x948..+0x950
    6, 5, 4, 7, 4, 3, 0, 1, 2, // +0x951..+0x959
    10, 9, 9, 8, 7, 7, 6, 6, 6, 5, 5, 4, 3, 3, 2, 2, // +0x95A..+0x969
    2, 1, 1, 0, 15, 15, 14, 14, 14, 13, 13, 12, 11, 11, 10, 10, // +0x96A..+0x979
];

fn facing_byte(off: i32) -> u8 {
    FACING[(off - 0x948) as usize]
}

/// `(+0x94C, +0x955)[3·vx + vy]`: the two facing bytes of a unit direction.
pub fn facing8(vx: i32, vy: i32) -> (u8, u8) {
    let k = vx * 3 + vy;
    (facing_byte(0x94C + k), facing_byte(0x955 + k))
}

/// `Pos_dx_sub` 0x60AC90: x distance in sub-units, `(to.x − from.x)·96 − from.sx + to.sx`.
pub fn sub_dx(from: Pos, to: Pos) -> i32 {
    (i32::from(to.x) - i32::from(from.x)) * 0x60 - i32::from(from.sx) + i32::from(to.sx)
}

/// `Pos_dy_sub`: y distance in sub-units.
pub fn sub_dy(from: Pos, to: Pos) -> i32 {
    (i32::from(to.y) - i32::from(from.y)) * 0x60 - i32::from(from.sy) + i32::from(to.sy)
}

/// `0x60A970` (`this` = from, argument = to): the direction from `from` to `to` as an angle byte (0 = north,
/// 0x40 = east, 0x80 = south, 0xC0 = west), by a binary search on the sine table (global 0x8FCE7C → the n = 256
/// row of `sim::trig`, `sin[i] = sin(i·π/128)·65536`). The result can be 0x100 (callers keep the low byte).
/// **Verified**.
pub fn angle_to(sin: &[i32], from: Pos, to: Pos) -> u32 {
    let dx = sub_dx(from, to);
    let dy = sub_dy(from, to);
    if dx == 0 {
        return if dy == 0 { 0 } else if dy < 0 { 0 } else { 0x80 };
    }
    if dy == 0 {
        return if dx >= 0 { 0x40 } else { 0xC0 };
    }
    let (ady, adx) = (dy.abs(), dx.abs());
    if ady == adx {
        return match (dx < 0, dy >= 0) {
            (true, true) => 0xA0,
            (true, false) => 0xE0,
            (false, true) => 0x60,
            (false, false) => 0x20,
        };
    }
    // v(i) = cos(i)·|dx| − sin(i)·|dy| (cos(i) = sin[64 − i]); 32-bit wrapping arithmetic as the original
    let search = || {
        let mut step: i32 = 0x10;
        let mut i: i32 = if ady <= adx { 0x30 } else { 0x10 };
        loop {
            step >>= 1;
            let v = sin[(0x40 - i) as usize].wrapping_mul(adx).wrapping_sub(sin[i as usize].wrapping_mul(ady));
            if v < 0 {
                if step == 0 {
                    return i;
                }
                i -= step;
            } else {
                if v == 0 || step == 0 {
                    return i;
                }
                i += step;
            }
        }
    };
    let i = search();
    match (dx < 0, dy < 0) {
        (true, true) => (0x100 - i) as u32,
        (true, false) => (i + 0x80) as u32,
        (false, false) => (0x80 - i) as u32,
        (false, true) => i as u32,
    }
}

/// `0x60AC10`(angle, len): the x part of a vector of length `len` in direction `angle` (`sin·len >> 16`).
/// **Verified**.
pub fn vec_x(sin: &[i32], a: u8, len: i32) -> i32 {
    if a > 0x80 {
        -(sin[usize::from(a.wrapping_add(0x80))].wrapping_mul(len) >> 16)
    } else {
        sin[usize::from(a)].wrapping_mul(len) >> 16
    }
}

/// `0x60AC50`(angle, len): the y part (`−cos·len >> 16`; north is −y). **Verified**.
pub fn vec_y(sin: &[i32], a: u8, len: i32) -> i32 {
    if a.wrapping_add(0x40) > 0x80 {
        sin[usize::from(a.wrapping_sub(0x40))].wrapping_mul(len) >> 16
    } else {
        -(sin[usize::from(a.wrapping_add(0x40))].wrapping_mul(len) >> 16)
    }
}

/// 0x5D7E30 (`this` = a person, argument = a position): the facing bytes (`+0x0E`, `+0x10`) from the *tile* signs of
/// `person − target` only (no sub-units). 8-direction animations: [`facing8`]; others the 16-direction table
/// `+0x969 + k`, k = (v + 8)·(sy < 0 ? −1 : 1) with v = 0 when only y differs, 8·sx when only x differs, else 4·sx;
/// second byte = (first + 8) & 15 (disassembly 0x5D7E30..0x5D7F93).
pub fn face_tile(dirs: u8, from: (i16, i16), to: (i16, i16)) -> (u8, u8) {
    let sx = (i32::from(from.0) - i32::from(to.0)).signum();
    let sy = (i32::from(from.1) - i32::from(to.1)).signum();
    if dirs == 8 {
        return facing8(sx, sy);
    }
    let v = if sy.abs() > sx.abs() {
        0
    } else if sy == 0 {
        8 * sx
    } else {
        4 * sx
    };
    let b = facing_byte(0x969 + (v + 8) * if sy < 0 { -1 } else { 1 });
    (b, b.wrapping_add(8) & 0xF)
}

/// `Person_face` 0x5D7FA0: the facing bytes (`+0x0E`, `+0x10`) of a person at `from` turned towards `to`.
/// `dirs` = the direction count of the person's animation (game `+0x858` → animation `+4`): animations with 8
/// directions use [`facing8`] of the rounded direction; all others the 16-direction table `+0x969` (second byte =
/// first + 8 mod 16). **Verified**.
pub fn face_dirs(dirs: u8, from: Pos, to: Pos) -> (u8, u8) {
    let dx = sub_dx(from, to);
    let dy = sub_dy(from, to);
    if dirs != 8 {
        let sx: i32 = if dx < 0 { -1 } else { (dx != 0) as i32 };
        let sy: i32 = if dy >= 0 { 1 } else { -1 };
        let (ady, adx) = (dy.abs(), dx.abs());
        let (u, i8_) = if adx < ady {
            let u = if dx == 0 {
                0
            } else {
                let q = ady >> 2;
                if adx < q * 3 {
                    if q * 2 - adx == 0 || q * 2 < adx {
                        sx * 3
                    } else if q <= adx {
                        sx * 2
                    } else {
                        sx
                    }
                } else {
                    sx * 4
                }
            };
            (u, 0)
        } else {
            let w = if dy == 0 {
                sx * 4
            } else {
                let q = adx >> 2;
                if ady < q * 3 {
                    if q * 2 - ady != 0 && ady <= q * 2 {
                        if ady < q {
                            sx * 3
                        } else {
                            sx * 2
                        }
                    } else {
                        sx
                    }
                } else {
                    0
                }
            };
            (0, w + sx * 4)
        };
        let c = facing_byte(0x969 + (u + i8_ + 8) * sy);
        return (c, c.wrapping_add(8) & 0xF);
    }
    let (mut dx, mut dy) = (dx, dy);
    if dx.abs() < dy.abs() / 2 {
        dx = 0;
    }
    if dy.abs() < dx.abs() / 2 {
        dy = 0;
    }
    let ix = if dx != 0 { dx / dx.abs() } else { 0 };
    let iy = if dy != 0 { dy / dy.abs() } else { 0 };
    facing8(ix, iy)
}

/// `0x609A00` on the widened position: sub-tile coordinates outside 0..0x5F carry into the tile.
fn carry(t: &mut i16, s: &mut i16) {
    if *s > 0x5F || *s < 0 {
        let v = (i32::from(*t) + 200) * 0x60 + i32::from(*s);
        *t = ((v / 0x60) as i16).wrapping_sub(200);
        *s = (v % 0x60) as i16;
    }
}

/// `Pos_widen` 0x609A90 + add + `Pos_carry` 0x609A00 + `Pos_narrow`: `p` moved by (`ddx`, `ddy`) sub-units (i16
/// arithmetic).
pub fn pos_add(p: Pos, ddx: i16, ddy: i16) -> Pos {
    let (mut x, mut y) = (p.x, p.y);
    let mut sx = i16::from(p.sx).wrapping_add(ddx);
    let mut sy = i16::from(p.sy).wrapping_add(ddy);
    carry(&mut x, &mut sx);
    carry(&mut y, &mut sy);
    Pos { x, y, sx: sx as i8, sy: sy as i8 }
}

// ------------------------------------------------------------------------------------------------------------
// Goal record, person, context
// ------------------------------------------------------------------------------------------------------------

/// A goal: the original 0x28-byte record (`Goal_ctor` 0x5614D0; `+4` flag, `+5` kind, `+8..+0x1F` per kind;
/// the list links `+0x20` / `+0x24` are not used here) and, for kind 6, its own goal list (`+0xC`).
#[derive(Debug, Eq)]
pub struct Goal {
    pub b: [u8; 0x28],
    /// Kind 6 (tail): the goal list at `+0xC` (head first).
    pub sub: VecDeque<Goal>,
}

/// The derived compare (record bytes, then the own list), with the 0x28 bytes compared as five words inline (run 76 h:
/// the derived one called msvcrt `memcmp` per goal; the live table's store compares every resident's goals per tick).
impl PartialEq for Goal {
    #[inline]
    fn eq(&self, o: &Goal) -> bool {
        let w = |b: &[u8; 0x28], k: usize| u64::from_ne_bytes(b[k * 8..k * 8 + 8].try_into().unwrap());
        let d = (w(&self.b, 0) ^ w(&o.b, 0))
            | (w(&self.b, 1) ^ w(&o.b, 1))
            | (w(&self.b, 2) ^ w(&o.b, 2))
            | (w(&self.b, 3) ^ w(&o.b, 3))
            | (w(&self.b, 4) ^ w(&o.b, 4));
        d == 0 && self.sub.len() == o.sub.len() && (self.sub.is_empty() || self.sub == o.sub)
    }
}

/// The derived clone, without the out-of-line `VecDeque::clone` call for the empty list every goal but a tail goal has
/// (run 68 i: the walk and stop ticks clone their head goal on every tick). The same value (`==`) by construction.
impl Clone for Goal {
    #[inline]
    fn clone(&self) -> Goal {
        Goal { b: self.b, sub: if self.sub.is_empty() { VecDeque::new() } else { self.sub.clone() } }
    }
}

pub type GoalQueue = VecDeque<Goal>;

/// The list the drives (`Gangster_drive` 0x4C5940, `Detective_drive` 0x744B60 / 0x582290) clear and fill: a tail
/// goal's (kind 6) own list `+0xC` when it is the head, else the person's list (disassembly 0x744BBA..0x744BD6,
/// run 31 B: under a tail the door walk and the vehicle goal go into the tail goal).
pub fn drive_list(goals: &mut GoalQueue) -> &mut GoalQueue {
    if goals.front().is_some_and(|g| g.kind() == 6) {
        return &mut goals[0].sub;
    }
    goals
}

impl Goal {
    /// `Goal_ctor` 0x5614D0: `+8..+0x1F` zero, then the kind's defaults (positions = `Pos_ctor` (−1, −1, 0x30,
    /// 0x30); kind 6 flags `+0x18` = 0x19; kind 7 `+8` = 0x10; kind 10 `+0xC` = 1; kind 13 phase `+0xC` = 6 and
    /// health bits 10–13 of `+0x10` = 15).
    pub fn new(kind: u8) -> Goal {
        let mut g = Goal { b: [0; 0x28], sub: VecDeque::new() };
        g.b[5] = kind;
        let none = |g: &mut Goal, off: usize| g.set_pos(off, crate::path::NONE);
        match kind {
            2 => none(&mut g, 0xA),
            3 => none(&mut g, 0xE), // verified in the emulator (tools/attackcases.py hood): the shoot goal's position field is +0xE
            // kinds 6 / 10: `Pos_ctor` (thunk 0x40253B) on `+0x10` (0x5615BD / 0x56161E; kind 6 also its sub list `+0xC`
            // and `+0x1C` = 0, kind 10 `+8`, `+0xD`, `+0xE`, `+0x16` = 0; run 48 a, disassembly of 0x5614D0)
            6 => {
                g.set_u32(0x18, 0x19);
                none(&mut g, 0x10);
            }
            7 => g.b[8] = 0x10,
            8 => none(&mut g, 8),
            10 => {
                g.b[0xC] = 1;
                none(&mut g, 0x10);
            }
            13 => {
                g.b[0xC] = 6;
                g.set_u32(0x10, 0x3C00);
            }
            _ => {}
        }
        g
    }
    /// One goal of `Order_copy_goals` 0x568CF0 (also the tail goal's own list, case 6 of 0x5617B0): a block from the
    /// goal pool, zeroed and set up as a kind-2 goal inline (`Pos_ctor` 0x606340 on `+0xA`: bytes `+0xA..+0xF` =
    /// FF FF FF FF 30 30), then `Goal_copy` 0x5617B0 copies `+4`, the kind `+5` and only the kind's own fields;
    /// whatever a kind does not copy keeps those defaults. Run 51 l (busy week Week 25.011 tick 6018, emulator
    /// reads): a burning gangster's successor (`Gangster_die` 0x4C7700) gets the fire goal (kind 9) with its
    /// direction `+0xC`, `+0xD` but the counter `+0xE` = 0x30 (48), not the dead one's.
    pub fn order_copy(&self) -> Goal {
        let mut g = Goal::new(2);
        let s = &self.b;
        g.b[4] = s[4];
        g.b[5] = s[5];
        let mut copy = |r: std::ops::Range<usize>| g.b[r.clone()].copy_from_slice(&s[r]);
        match s[5] {
            1 | 4 | 0xE => copy(8..0xB),
            2 => copy(8..0x12),
            3 => copy(8..0x14),
            5 => copy(8..0xF),
            6 => {
                copy(8..0xC);
                copy(0x10..0x16);
                copy(0x1C..0x1D);
            }
            7 => copy(8..0xA),
            8 => copy(8..0x11),
            9 => copy(0xC..0xE),
            // `+0xF` is not copied (it keeps the kind-2 default 0x30; emulator golden run 53 b,
            // tests/run53b_goldens.rs `order_copy_goals_golden`)
            10 => {
                copy(8..0xF);
                copy(0x10..0x17);
            }
            0xB => copy(8..0x10),
            0xC | 0xF => {
                copy(8..0xB);
                copy(0xC..0x10);
            }
            0xD => copy(8..0x12),
            _ => {}
        }
        if s[5] == 6 {
            // +0xC is the new sub list (not kept in the bytes here); +0x18 bits 0-6 copied onto the zeroed word
            g.b[0xC..0x10].fill(0);
            g.set_u32(0x18, self.u32(0x18) & 0x7F);
            g.sub = self.sub.iter().map(Goal::order_copy).collect();
        }
        g
    }
    pub fn kind(&self) -> u8 {
        self.b[5]
    }
    pub fn i8(&self, o: usize) -> i8 {
        self.b[o] as i8
    }
    pub fn i16(&self, o: usize) -> i16 {
        i16::from_le_bytes([self.b[o], self.b[o + 1]])
    }
    pub fn set_i16(&mut self, o: usize, v: i16) {
        self.b[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&self, o: usize) -> u32 {
        u32::from_le_bytes(self.b[o..o + 4].try_into().unwrap())
    }
    pub fn set_u32(&mut self, o: usize, v: u32) {
        self.b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn pos(&self, o: usize) -> Pos {
        Pos { x: self.i16(o), y: self.i16(o + 2), sx: self.b[o + 4] as i8, sy: self.b[o + 5] as i8 }
    }
    pub fn set_pos(&mut self, o: usize, p: Pos) {
        self.set_i16(o, p.x);
        self.set_i16(o + 2, p.y);
        self.b[o + 4] = p.sx as u8;
        self.b[o + 5] = p.sy as u8;
    }
}

/// The fields of the person object that the goal code uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    /// Handle of this person (passed as "from" in messages).
    pub me: u32,
    /// `+0x0A` class type.
    pub class: u8,
    /// `+0x04` position.
    pub pos: Pos,
    /// `+0x0E`, `+0x0F`, `+0x10`, `+0x11`: facing, frame, second facing, action.
    pub dir: u8,
    pub frame: u8,
    pub dir2: u8,
    pub action: u8,
    /// `+0x24` bits 27–29 (life state, object_lifecycle.md): 0 alive, 1 dying, 2 killed, 3 replaced, 4 burning.
    pub life: u8,
    /// `+0x40` object id.
    pub id: u32,
    /// `+0x44` tick counter (byte).
    pub counter: u8,
    /// `+0x58` body set, `+0x59` animation index.
    pub body: u8,
    pub anim: u8,
    /// `+0x5C..+0x5F` "seen" countdowns (one per gang slot, [`crate::gang_slots::MAX_GANGS`] wide since run 82 y).
    pub seen: [u8; crate::gang_slots::MAX_GANGS],
    /// `+0x64` flag word.
    pub flags: u32,
    /// `+0x6C` kind of the tile the person stands on (street kind, or 0x29 for a building tile).
    pub tile_kind: u8,
    /// `+0x60` idle variant (stop goal).
    pub variant: u8,
    /// `+0x84` (hoods): bits 0–4 = 0xF for a hood for hire.
    pub f_84: u32,
    /// `+0xC5` (hoods): the pending combat-sound count, incremented per throw / per close-combat blow. Run 50 a2 raw
    /// scan of the exe (every disp32 0xC5 operand): writers are the ctor 0x6F1B40, 0x6F2B66 / 0x6F5BC6 / 0x6F604F
    /// (`INC`) and `Hood_set_shoot_phase` 0x6F6422 (0); the only reader is the audio's `Sound_object_sample`
    /// 0x6A89D0 (0x6A93D9..0x6A96BD: per action / phase a sample, then `DEC`). No sim reader: the game crate's
    /// `ambient.rs` counts the shots itself.
    pub f_c5: u8,
}

/// What a goal of another person looks like from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Other {
    pub pos: Pos,
    pub class: u8,
    /// Life state (bits 27–29 of `+0x24`).
    pub life: u8,
    pub dir: u8,
    /// The other person has an order (`+0x54` ≠ 0).
    pub has_order: bool,
    /// Its head goal: kind, the handle at `+8`, the word `+0x10`.
    pub head: Option<(u8, u32, u32)>,
}

/// The world as the goal code sees it. `GoalCtx` implementations: the tick runner on a `World`
/// ([`super::run`]) and the test contexts (fabricated tables, recorded calls).
/// Run 35 M: a hood's fields for the close-fight body set of `Person_start_goal` 0x5D7110 (kind 13, phase 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoodMelee {
    /// `+0xB8` bit 1 ([`crate::tick::order_steps`] `set_b8_bit1`; saved as `Hood::b_2`).
    pub b8_bit1: bool,
    /// `+0xAD` fists, `+0xB4` knives (skills 1 and 8 of `+0xAC`).
    pub fists: u8,
    pub knives: u8,
    /// `+0x28` bit 0.
    pub woman: bool,
}

pub trait GoalCtx {
    fn rng(&mut self) -> &mut GameRng;
    /// Game speed (`+0x16D8`).
    fn speed(&self) -> u8;
    /// The n = 256 sine row (global 0x8FCE7C).
    fn sin(&self) -> &[i32];
    /// Animation table game `+0x858`: direction count of an animation (`anim·0xC + 4`).
    fn dir_count(&self, anim: u8) -> u8;
    /// Animation table: frame count of (animation, direction) (`→ +8 → dir·0x10 + 4`).
    fn frame_count(&self, anim: u8, dir: u8) -> u8;
    /// `Sprite_anim_index` 0x48A750 (game `+0x1E98`): the animation index of (body set, action).
    fn anim_index(&self, body: u8, action: u8) -> u8;
    fn other(&self, h: u32) -> Option<Other>;
    /// Run 35 M: the hood fields of person `h` that `Person_start_goal` 0x5D7110 reads for a close fight's run
    /// (None: not a hood 0x1C / 0x1D / 0x1F, or a test context without a World).
    fn hood_melee(&self, _h: u32) -> Option<HoodMelee> {
        None
    }
    /// Run 49 a: the weapon byte `+0x73` of a police / FBI person `h` (types 0x11..0x14), None elsewhere.
    fn law_weapon(&self, _h: u32) -> Option<u8> {
        None
    }
    /// Edits the head goal of another person.
    fn with_other_head(&mut self, h: u32, f: &mut dyn FnMut(&mut Goal));
    /// `Person_face` on another person.
    fn other_face(&mut self, h: u32, to: Pos);
    /// Slot `+0x80` (start the head goal) of another person.
    fn other_start_goal(&mut self, h: u32);
    /// `to`'s slot `+0x5C(from, code)` (the message / event handler of people).
    fn message(&mut self, to: u32, from: u32, code: u32);
    /// A virtual call without arguments (or with the caller as the only one) on a person: `0xF8`, `0xB8`, `0x48`,
    /// `0x58`, `0x138`, …
    fn call(&mut self, on: u32, slot: u16, arg: u32);
    /// Map tile at (x, y): (slot `+0x20` kind, `+0x29` street kind, `+0x28` flags), `None` off the map.
    fn tile(&self, x: i16, y: i16) -> Option<(u8, u8, u8)>;
    /// The person leaves the tile `from` (slot `+0x34`) and joins `to` (slot `+0x30`); either may be off the map.
    fn change_tile(&mut self, me: u32, from: (i16, i16), to: (i16, i16));
    /// `Pos_on_network` 0x609060.
    fn on_network(&self, x: i16, y: i16) -> bool;
    /// `Pos_spiral_to_street` 0x608B00 (draws random numbers).
    fn spiral_to_street(&mut self, p: &mut Pos);
    /// `0x606760`: a random street position (draws random numbers).
    fn random_street_pos(&mut self) -> Pos;
    /// `Path_plan` 0x564060 into the person's own goal list (walk goals pushed at the front).
    fn plan_path(&mut self, goals: &mut GoalQueue, from: Pos, to: Pos, run: u8, look: u8);
    /// `Melee_attack` 0x465330 (cart game `+0x6F70`) on one goal (contexts without a goal list).
    fn melee_attack(&mut self, me: &mut Body, goal: &mut Goal);
    /// `Melee_attack` 0x465330 with the fight goal at the head of `goals` (its step-aside branch plans walk goals in
    /// front of it); the world: `tick::melee::attack`. Default: [`GoalCtx::melee_attack`] on the head.
    fn melee_attack_list(&mut self, me: &mut Body, goals: &mut GoalQueue) {
        if let Some(mut g) = goals.pop_front() {
            self.melee_attack(me, &mut g);
            goals.push_front(g);
        }
    }
    /// A close-combat message (0xD / 0x11) to `to`'s slot `+0x5C`, whose handler reads (and for 0x11 changes) the
    /// sender's head fight goal `sender`. Default: [`GoalCtx::message`].
    fn melee_message(&mut self, to: u32, from: u32, code: u32, _sender: &mut Goal) {
        self.message(to, from, code);
    }
    /// The object `+0x68` held by the person: when its byte `+0x24` is 3, its slot `+4(person)` and `+0x68` = 0.
    fn release_held(&mut self, me: u32);
    /// `Melee_step_back` 0x466240: the step back of a fighter after a blow (paths around the opponent); on the world
    /// [`super::melee::step_back`] (emulator golden `tests/melee_golden.rs`).
    fn step_back(&mut self, me: &mut Body, goals: &mut GoalQueue);
    /// The person being ticked, for his own slot `+0x80` ([`slot_80`]): `Some(has an order object +0x54)` when the
    /// context knows him (the world tick); `None` (test contexts): `Person_start_goal` with an order, as before.
    fn own_order(&self) -> Option<bool> {
        None
    }
    /// The tile-flag (`+0x2C`) changes made earlier in this tick that the read-only map does not show yet
    /// ([`crate::world::World::tile_marks`]: parks in the people tick, the goods deliveries); none in test contexts.
    fn tile_marks(&self) -> &[crate::police_car::TileMark] {
        &[]
    }
    /// The hood's weapon `+0xC4` (`Hood_start_goal` 0x6F65C0) of the person with handle `me`.
    fn weapon_of(&self, _me: u32) -> u8 {
        0
    }
    /// The officer's shoot-goal body set (law byte 3, `patrol::officer::start_goal`) of the person with handle `me`.
    fn shoot_body_of(&self, _me: u32) -> u8 {
        0
    }
}

/// Slot `+0x80` (start the head goal) of the person being ticked, by class, as every goal start of
/// `Civilian_behave` 0x5D2740 and `Hood_tick` 0x6F22D0 makes it (run 33 A): hoods 0x1C / 0x1D / 0x1F
/// `Hood_start_goal` 0x6F65C0 (nothing without an order; a shoot goal without a gun is dropped; nothing with an
/// empty list; a non-shoot goal with weapon = body set → body 7 / 0); officers 0x11..0x14 (0x519470 / 0x4279C0:
/// nothing without an order or goals; a shoot goal sets the body set); the others `Person_start_goal` 0x5D7110 (one
/// draw with an order). Contexts that do not know the person ([`GoalCtx::own_order`] `None`) start with an order.
pub fn slot_80(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    let Some(has) = ctx.own_order() else {
        start_goal(b, goals, true, ctx);
        return;
    };
    match b.class {
        0x1C | 0x1D | 0x1F => {
            if !has {
                return;
            }
            let weapon = ctx.weapon_of(b.me);
            if goals.front().is_some_and(|g| g.kind() == 3) && !matches!(weapon, 1 | 2 | 3 | 9 | 10) {
                goals.pop_front();
            }
            if goals.is_empty() {
                return;
            }
            if goals.front().is_some_and(|g| g.kind() != 3) && weapon == b.body {
                b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
            }
            start_goal(b, goals, true, ctx);
        }
        0x11..=0x14 => {
            if !has || goals.is_empty() {
                return;
            }
            if goals.front().map(Goal::kind) == Some(3) {
                b.body = ctx.shoot_body_of(b.me);
            }
            start_goal(b, goals, true, ctx);
        }
        _ => start_goal(b, goals, has, ctx),
    }
}

/// `Person_turn_towards` 0x5D7BE0: one facing step of `b` towards `to` (16 directions, or 8 when the animation has 8:
/// the facing tables at game `+0x969` / `+0x94C`); true when already facing it. Also the shoot goal's start in
/// `Person_start_goal` 0x5D7110 (one step towards the target; run 35 B).
pub fn turn_step(b: &mut Body, dirs: u8, to: Pos) -> bool {
    let ux = sub_dx(b.pos, to);
    let uy = sub_dy(b.pos, to);
    if dirs != 8 {
        let sx: i32 = if ux < 0 { -1 } else { i32::from(ux != 0) };
        let sy: i32 = if uy < 0 { -1 } else { 1 };
        let (ay, ax) = (uy.abs(), ux.abs());
        if ax < ay {
            let k = if ux == 0 {
                0
            } else {
                let q = ay >> 2;
                if ax < q * 3 {
                    if q * 2 - ax == 0 || q * 2 < ax {
                        sx * 3
                    } else if q <= ax {
                        sx * 2
                    } else {
                        sx
                    }
                } else {
                    sx * 4
                }
            };
            let want = FACING[((k + 8) * sy + 0x969 - 0x948) as usize];
            return step_facing(b, want, 16);
        }
        let v = if uy == 0 {
            sx * 4
        } else {
            let q = ax >> 2;
            if ay < q * 3 {
                if q * 2 - ay != 0 && ay <= q * 2 {
                    if ay < q {
                        sx * 3
                    } else {
                        sx * 2
                    }
                } else {
                    sx
                }
            } else {
                0
            }
        };
        let want = FACING[((v + sx * 4 + 8) * sy + 0x969 - 0x948) as usize];
        return step_facing(b, want, 16);
    }
    let ay = uy.abs();
    let (mut x, mut y) = (ux, uy);
    if x.abs() < ay / 2 {
        x = 0;
    }
    if ay < x.abs() / 2 {
        y = 0;
    }
    let vx = if x != 0 { x / x.abs() } else { 0 };
    let vy = if y != 0 { y / y.abs() } else { 0 };
    let want = FACING[((vx * 3 + vy) + 0x94C - 0x948) as usize];
    step_facing(b, want, 8)
}

fn step_facing(b: &mut Body, want: u8, n: u8) -> bool {
    if want == b.dir {
        return true;
    }
    let d = i32::from(b.dir) - i32::from(want);
    let half = i32::from(n / 2);
    let up = if d < 0 { d.abs() < half + 1 } else { d.abs() > half };
    let nd = if up { b.dir.wrapping_add(1) } else { b.dir.wrapping_sub(1) } & (n - 1);
    b.dir = nd;
    b.dir2 = nd.wrapping_add(n / 2) & (n - 1);
    false
}

fn frame_wrap_mod(b: &mut Body, ctx: &dyn GoalCtx) {
    let n = ctx.frame_count(b.anim, b.dir);
    if n <= b.frame {
        b.frame %= n;
    }
}

/// `frame += speed`; returns the frame count of the current animation / direction.
fn advance(b: &mut Body, ctx: &dyn GoalCtx) -> u8 {
    b.frame = b.frame.wrapping_add(ctx.speed());
    ctx.frame_count(b.anim, b.dir)
}

fn set_action(b: &mut Body, ctx: &dyn GoalCtx, a: u8) {
    b.action = a;
    b.anim = ctx.anim_index(b.body, a);
}

fn face(b: &mut Body, ctx: &dyn GoalCtx, to: Pos) {
    let (d, d2) = face_dirs(ctx.dir_count(b.anim), b.pos, to);
    b.dir = d;
    b.dir2 = d2;
}

/// Moving onto another tile: leave / join, and `+0x6C` = the new tile's street kind (0x29 on a non-street tile).
/// The original does not check the new tile for null here (it would crash).
fn enter_tile(b: &mut Body, ctx: &mut dyn GoalCtx, to: Pos) {
    ctx.change_tile(b.me, (b.pos.x, b.pos.y), (to.x, to.y));
    if let Some((k, sk, _)) = ctx.tile(to.x, to.y) {
        b.tile_kind = if k == 0 { sk } else { 0x29 };
    }
}

/// `Person_face_goal` 0x5D7A50: turn by the goal (walk: its direction; die: its fall direction if any; flee: away
/// from the scary object; throw: towards the target; fire (9): its direction; watch (12): towards `+0xC`; close
/// combat: towards the opponent); other kinds only fold a 16-direction facing (> 7) back to 8 directions.
pub fn face_goal(b: &mut Body, g: &Goal, ctx: &dyn GoalCtx) {
    let fold = |b: &mut Body| {
        if b.dir > 7 || b.dir2 > 7 {
            b.dir >>= 2;
            b.dir2 >>= 2;
        }
    };
    match g.kind() {
        2 => (b.dir, b.dir2) = facing8(g.i8(8).into(), g.i8(9).into()),
        4 => {
            if g.b[8] != 0 || g.b[9] != 0 {
                (b.dir, b.dir2) = facing8(g.i8(8).into(), g.i8(9).into());
            } else {
                fold(b)
            }
        }
        5 => {
            if let Some(o) = ctx.other(g.u32(8)) {
                face(b, ctx, o.pos);
            }
            b.dir = b.dir.wrapping_add(4) & 7;
            b.dir2 = b.dir2.wrapping_add(4) & 7;
        }
        8 => face(b, ctx, g.pos(8)),
        9 => (b.dir, b.dir2) = facing8(g.i8(0xC).into(), g.i8(0xD).into()),
        12 => {
            if let Some(o) = ctx.other(g.u32(0xC)) {
                face(b, ctx, o.pos);
            }
        }
        13 => {
            if let Some(o) = ctx.other(g.u32(8)) {
                face(b, ctx, o.pos);
            }
        }
        _ => fold(b),
    }
}

// ------------------------------------------------------------------------------------------------------------
// Goal start (slot +0x80)
// ------------------------------------------------------------------------------------------------------------

/// `Person_start_goal` 0x5D7110 (slot `+0x80` of people; hoods 0x6F65C0 first handle the shoot goal, then call
/// it): with an order, `rand() & 7 == 0` clears bit 7 of `+0x64`; then the action / animation / facing for the
/// head goal; at the end the facings are folded into the animation's direction count and the frame into its
/// frame count. `has_order` = the person has an order object (`+0x54` ≠ 0).
pub fn start_goal(b: &mut Body, goals: &mut GoalQueue, has_order: bool, ctx: &mut dyn GoalCtx) {
    if has_order {
        if ctx.rng().next() & 7 == 0 {
            b.flags &= !0x80;
        }
        if let Some(g) = goals.front_mut() {
            start_kind(b, g, ctx);
        }
    }
    let dirs = ctx.dir_count(b.anim);
    if dirs <= b.dir {
        b.dir >>= 1;
        b.dir2 = b.dir.wrapping_add(4) & 7;
    }
    if dirs <= b.dir2 {
        b.dir2 >>= 1;
        b.dir = b.dir2.wrapping_add(4) & 7;
    }
    frame_wrap_mod(b, ctx);
}

fn start_kind(b: &mut Body, g: &mut Goal, ctx: &mut dyn GoalCtx) {
    match g.kind() {
        1 | 12 => {
            set_action(b, ctx, action::STAND);
            face_goal(b, g, ctx);
            frame_wrap_mod(b, ctx);
        }
        2 => {
            if matches!(b.tile_kind, 0x36 | 0x25 | 0x26) {
                if g.b[0x10] != 1 {
                    g.b[0x10] = 1;
                    b.flags |= 2;
                }
            } else if b.flags & 2 != 0 {
                g.b[0x10] = 0;
                b.flags &= !2;
            }
            if b.flags & 1 == 0 {
                set_action(b, ctx, g.b[0x10]);
                face_goal(b, g, ctx);
            }
            if ctx.dir_count(b.anim) <= b.dir {
                b.dir >>= 1;
                b.dir2 = b.dir.wrapping_add(4) & 7;
            }
            frame_wrap_mod(b, ctx);
        }
        3 => {
            let a = match g.b[0xC] {
                0 => 1,
                1 => 6,
                2 | 3 => 7,
                4 => 1,
                5 => 10,
                _ => 0,
            };
            set_action(b, ctx, a);
            b.frame = 0;
            // one step of `Person_turn_towards` 0x5D7BE0 towards the target (run 35 B, busy week sds.02 tick 1854:
            // a detective's shot came one tick early with the plain facing)
            if let Some(o) = ctx.other(g.u32(8)) {
                let dirs = ctx.dir_count(b.anim);
                turn_step(b, dirs, o.pos);
            }
        }
        4 => {
            b.action = behaviour::death_action(b.body, ctx.rng());
            b.anim = ctx.anim_index(b.body, b.action);
            b.frame = 0;
            face_goal(b, g, ctx);
        }
        5 => {
            set_action(b, ctx, action::FLEE);
            face_goal(b, g, ctx);
            frame_wrap_mod(b, ctx);
        }
        6 => {
            if let Some(w) = g.sub.front().filter(|w| w.kind() == 2).cloned() {
                set_action(b, ctx, w.b[0x10]);
                face_goal(b, &w, ctx);
                frame_wrap_mod(b, ctx);
            }
        }
        7 => {
            set_action(b, ctx, action::STAND);
            b.frame = 0;
            face_goal(b, g, ctx);
        }
        8 => {
            set_action(b, ctx, 0x0B);
            face_goal(b, g, ctx);
            b.frame = 0;
        }
        9 => {
            b.body = 0xC;
            set_action(b, ctx, action::RUN);
            face_goal(b, g, ctx);
            frame_wrap_mod(b, ctx);
        }
        11 => {
            set_action(b, ctx, g.b[0xE]);
            if let Some(o) = ctx.other(g.u32(8)) {
                face(b, ctx, o.pos);
            }
            frame_wrap_mod(b, ctx);
        }
        13 => {
            b.frame = 0;
            if g.b[0xC] == 7 {
                if g.u32(8) == 0 {
                    set_action(b, ctx, action::STAND);
                } else {
                    b.action = action::RUN;
                    b.body = melee_run_body(b, ctx);
                    b.anim = ctx.anim_index(b.body, action::RUN);
                    face_goal(b, g, ctx);
                }
            } else {
                set_action(b, ctx, action::STAND);
                face_goal(b, g, ctx);
            }
        }
        14 => act_start(b, g, ctx),
        15 => {
            set_action(b, ctx, action::GET_OUT);
            b.frame = 0;
            if let Some(o) = ctx.other(g.u32(0xC)) {
                face(b, ctx, o.pos);
            }
        }
        _ => {
            b.frame = 0;
            set_action(b, ctx, action::STAND);
        }
    }
}

/// The body set of a person running into a close fight (kind 13, phase 7). Police / FBI (0x11..0x14): their
/// weapon byte `+0x73` (0x5D7679 / 0x5D7683 via the class table 0x5D79DC, run 49 a; was kept as is); hoods 0x1C / 0x1D / 0x1F without `+0xB8` bit 1: a draw `rand() & 1`
/// picks 5 (even) / 4 (odd) when fists `+0xAD` > knives `+0xB4` and `+0x28` bit 0 is clear, else 0xB (run 35 M: the
/// hood fields through [`GoalCtx::hood_melee`]; before, the default rule was used for every hood); everyone else
/// (and a hood with the bit set) `+0x64` bit 18 ? 7 : 0.
fn melee_run_body(b: &Body, ctx: &mut dyn GoalCtx) -> u8 {
    let plain = if b.flags & 0x40000 != 0 { 7 } else { 0 };
    match b.class {
        0x11..=0x14 => ctx.law_weapon(b.me).unwrap_or(b.body),
        // run 35 M (`Person_start_goal` 0x5D7110, 0x5D7A0x): the hood fields come from the World (emulator, run 35
        // M2: tests/melee_golden.rs melee_start_golden, 35 cases)
        0x1C | 0x1D | 0x1F => match ctx.hood_melee(b.me) {
            Some(HoodMelee { b8_bit1: false, fists, knives, woman }) => {
                if knives < fists && !woman {
                    if ctx.rng().next() & 1 == 0 {
                        5
                    } else {
                        4
                    }
                } else {
                    0xB
                }
            }
            _ => plain,
        },
        _ => plain,
    }
}

/// Kind 14 start (0x5D775F): frame 0, `+0x64` bit 7 set; by the sub-kind `+8` the action and the timers `+9`
/// (ticks) / `+0xA` (repeats), with 1 or 2 draws. Sub-kind 7 then switches to action 5 (its first tick picks a
/// spot to look at).
fn act_start(b: &mut Body, g: &mut Goal, ctx: &mut dyn GoalCtx) {
    b.frame = 0;
    b.flags |= 0x80;
    let sub = g.b[8];
    let r = |ctx: &mut dyn GoalCtx| ctx.rng().next() as u8;
    match sub {
        0 | 1 => {
            b.action = if sub == 0 { 0x1C } else { 0x11 };
            let v = r(ctx);
            g.b[0xA] = 0;
            g.b[9] = (v & 7) + 8;
        }
        2 | 4 => {
            b.action = if sub == 2 { 0x21 } else { 0x24 };
            let v = r(ctx);
            g.b[0xA] = 0;
            g.b[9] = (v & 0xF) + 0x10;
        }
        3 => {
            b.action = action::STAND;
            b.body = 8;
            g.b[9] = (r(ctx) & 7) + 8;
            g.b[0xA] = (r(ctx) & 3) + 8;
        }
        5 => {
            b.action = action::LOOK;
            g.b[9] = (r(ctx) & 7) + 8;
            g.b[0xA] = (r(ctx) & 3) + 4;
        }
        6 | 7 => {
            b.action = if sub == 6 { action::SMOKE } else { action::STAND };
            g.b[9] = (r(ctx) & 0xF) + 0x10;
            g.b[0xA] = (r(ctx) & 7) + 4;
        }
        _ => {}
    }
    b.anim = ctx.anim_index(b.body, b.action);
    if sub == 7 {
        b.action = action::LOOK;
    }
}

// ------------------------------------------------------------------------------------------------------------
// The goal kinds in Civilian_behave 0x5D2740
// ------------------------------------------------------------------------------------------------------------

fn pop_and_start(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    goals.pop_front();
    slot_80(b, goals, ctx);
}

/// One tick of the head goal of kinds 5, 11, 12, 13 and 14 as `Civilian_behave` 0x5D2740 runs it (for every class
/// whose tick ends in `Civilian_tick`: civilians, and hoods through `HoodBase_tick`). The caller has already done
/// the method's common head (the "seen" countdowns, `+0x44` += 1 and the every-16th virtual calls). Returns false
/// for any other kind (not handled here).
pub fn civilian_goal_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) -> bool {
    let Some(kind) = goals.front().map(Goal::kind) else { return false };
    match kind {
        5 => flee_tick(b, goals, ctx),
        11 => move_to_tick(b, goals, ctx),
        12 => watch_tick(b, goals, ctx),
        13 => melee_tick(b, goals, ctx),
        14 => act_tick(b, goals, ctx),
        _ => return false,
    }
    true
}

/// `0x5D6EF0`: where a fleeing person runs to when the way ahead is blocked: the first street tile (`Pos_on_network`)
/// up to 30 tiles away in the flight direction (sign of dx `sx` / of dy `sy`, rows −5..5 across it; tiles further
/// away first); found → `0x60B470(7)` (a random point up to 7 tiles around it, then the nearest street), else a
/// random street position (0x606760).
pub fn flee_destination(from: Pos, sx: i32, sy: i32, ctx: &mut dyn GoalCtx) -> Pos {
    let mut p = crate::path::NONE;
    let mut found = false;
    let sy = if sx == 0 && sy == 0 { 1 } else { sy };
    'outer: for i in -5..6i32 {
        for j in (1..=30i32).rev() {
            let (x, y) = if sx == 0 {
                (from.x.wrapping_add(i as i16), (sy * j) as i16 + from.y)
            } else {
                ((sx * j) as i16 + from.x, from.y.wrapping_add(i as i16))
            };
            p.x = x;
            p.y = y;
            if ctx.on_network(x, y) {
                found = true;
                break 'outer;
            }
        }
    }
    if found {
        jitter(&mut p, 7, ctx);
        p
    } else {
        ctx.random_street_pos()
    }
}

/// `0x60B470`(r): one draw for an angle byte; the position's sub-tile coordinates become the vector of length
/// `r` tiles in that direction (`sin·r·0x60 >> 16`, not added to the old ones), carried into the tile; then
/// `Pos_spiral_to_street`.
pub fn jitter(p: &mut Pos, r: i32, ctx: &mut dyn GoalCtx) {
    let a = ctx.rng().next() as u8;
    let sin = ctx.sin().to_vec();
    let x = if a < 0x81 {
        (sin[usize::from(a)].wrapping_mul(r).wrapping_mul(0x60) >> 16) as i16
    } else {
        -((sin[usize::from(a.wrapping_add(0x80))].wrapping_mul(r).wrapping_mul(0x60) as u32 >> 16) as i16)
    };
    let y = if a.wrapping_add(0x40) < 0x81 {
        -((sin[usize::from(a.wrapping_add(0x40))].wrapping_mul(r).wrapping_mul(0x60) as u32 >> 16) as i16)
    } else {
        (sin[usize::from(a.wrapping_sub(0x40))].wrapping_mul(r).wrapping_mul(0x60) >> 16) as i16
    };
    let (mut tx, mut ty) = (p.x, p.y);
    let (mut sx, mut sy) = (x, y);
    carry(&mut tx, &mut sx);
    carry(&mut ty, &mut sy);
    *p = Pos { x: tx, y: ty, sx: sx as i8, sy: sy as i8 };
    ctx.spiral_to_street(p);
}

/// Flee goal (kind 5; `+8` the scary object, `+0xE` "still fleeing"): frame advance (wrap to 0); `+0x64` bit 17
/// set while fleeing. Fleeing ends (goal dropped, slot `+0x80`) when `+0xE` is 0 or the person is more than 10
/// tiles (0x3C0 sub-units) from the scary object on an axis. Otherwise he runs 4 sub-units straight away from it
/// (`0x60A970` from the object to him); when the next tile is off the map or not a pavement street (kind 0, street
/// kind < 0x37) he plans a path (running) to [`flee_destination`] instead, and `+0xE` = 0.
pub fn flee_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    let n = advance(b, ctx);
    if n <= b.frame {
        b.frame = 0;
    }
    let old = b.flags;
    b.flags |= 0x20000;
    let g = goals.front().unwrap().clone();
    if g.b[0xE] == 0 {
        b.flags = old & !0x20000;
        pop_and_start(b, goals, ctx);
        return;
    }
    let Some(scary) = ctx.other(g.u32(8)) else {
        pop_and_start(b, goals, ctx);
        return;
    };
    if sub_dx(b.pos, scary.pos).abs() > 0x3C0 || sub_dy(b.pos, scary.pos).abs() > 0x3C0 {
        pop_and_start(b, goals, ctx);
        return;
    }
    let a = angle_to(ctx.sin(), scary.pos, b.pos) as u8;
    let vx = vec_x(ctx.sin(), a, 4);
    let vy = vec_y(ctx.sin(), a, 4);
    face_goal(b, &g, ctx);
    let p = pos_add(b.pos, vx as i16, vy as i16);
    if p.x == b.pos.x && p.y == b.pos.y {
        b.pos = p;
        return;
    }
    let blocked = match ctx.tile(p.x, p.y) {
        None => true,
        Some((k, sk, _)) => !(k == 0 && sk < 0x37),
    };
    if blocked {
        let sy = (sub_dy(scary.pos, b.pos)).signum();
        let sx = (sub_dx(scary.pos, b.pos)).signum();
        let dest = flee_destination(b.pos, sx, sy, ctx);
        let from = b.pos;
        ctx.plan_path(goals, from, dest, 1, 0);
        slot_80(b, goals, ctx);
        // the flee goal is found again by pointer: after the path's walk goals were pushed at the front
        if let Some(f) = goals.iter_mut().find(|x| x.kind() == 5 && x.u32(8) == g.u32(8)) {
            f.b[0xE] = 0;
        }
    } else {
        ctx.change_tile(b.me, (b.pos.x, b.pos.y), (p.x, p.y));
        b.pos = p;
    }
}

/// Move-to-target goal (kind 11; `+8` target, `+0xC`/`+0xD` step per speed unit, `+0xE` run flag, `+0xF` steps
/// left): with no steps left, he is put on the target when within 2 sub-units (4 when running) on both axes (goal
/// done), the goal is dropped without line of sight (0x609200), else a new leg: the step vector of length 2 / 4
/// towards the target, steps = 15, or fewer when 15 steps would overshoot (distance / step on the longer axis), and
/// he turns to the target. While steps are left: steps −= speed, position += step × speed, tile change, frame
/// advance (mod count). **Verified** (EmuMap: legs, arrival, overshoot).
pub fn move_to_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    let speed = ctx.speed();
    let g = goals.front_mut().unwrap();
    if g.i8(0xF) < 1 {
        let Some(t) = ctx.other(g.u32(8)) else {
            pop_and_start(b, goals, ctx);
            return;
        };
        let adx = sub_dx(b.pos, t.pos).abs();
        let ady = sub_dy(b.pos, t.pos).abs();
        let lim = if g.b[0xE] == 0 { 2 } else { 4 };
        if adx < lim && ady < lim {
            if t.pos.x != b.pos.x || t.pos.y != b.pos.y {
                enter_tile(b, ctx, t.pos);
            }
            b.pos = t.pos;
            pop_and_start(b, goals, ctx);
        } else if !line_of_sight(&*ctx, b.pos, t.pos, false) {
            pop_and_start(b, goals, ctx);
        } else {
            let a = angle_to(ctx.sin(), b.pos, t.pos) as u8;
            let vx = vec_x(ctx.sin(), a, lim) as i8;
            let vy = vec_y(ctx.sin(), a, lim) as i8;
            let g = goals.front_mut().unwrap();
            g.b[0xC] = vx as u8;
            g.b[0xD] = vy as u8;
            let (vx, vy) = (i32::from(vx), i32::from(vy));
            let steps = if adx < (vx * 15).abs() || ady < (vy * 15).abs() {
                if vy.abs() < vx.abs() {
                    adx / vx.abs()
                } else {
                    ady / vy.abs()
                }
            } else {
                15
            };
            g.b[0xF] = steps as u8;
            face(b, ctx, t.pos);
        }
    } else {
        g.b[0xF] = g.b[0xF].wrapping_sub(speed);
        let ddx = i16::from(g.i8(0xC)).wrapping_mul(i16::from(speed));
        let ddy = i16::from(g.i8(0xD)).wrapping_mul(i16::from(speed));
        let p = pos_add(b.pos, ddx, ddy);
        if p.x != b.pos.x || p.y != b.pos.y {
            enter_tile(b, ctx, p);
        }
        b.pos = p;
        let n = advance(b, ctx);
        if n <= b.frame {
            b.frame %= n;
        }
    }
}

/// Watch goal (kind 12; `+8` i16 timer, `+0xA` mode, `+0xC` the watched object) as civilians run it: timer < 1 →
/// done (frame 0, the held object `+0x68` released, slot `+0x80`); else at frame 0 he turns to the object and
/// draws `r = rand() % 100`: 0 → smoke (id & 3 = 0) or look, < 10 → look, else stand; frame advance (mod count);
/// timer −= speed. (Hoods with mode ≠ 0 run [`hood_watch_tick`] instead.) **Verified**.
pub fn watch_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    let t = goals.front().unwrap().i16(8);
    if t < 1 {
        goals.pop_front();
        b.frame = 0;
        ctx.release_held(b.me);
        slot_80(b, goals, ctx);
        return;
    }
    if b.frame == 0 {
        watch_look(b, goals.front().unwrap().u32(0xC), ctx);
    }
    let n = advance(b, ctx);
    if n <= b.frame {
        b.frame %= n;
    }
    let speed = ctx.speed();
    let g = goals.front_mut().unwrap();
    g.set_i16(8, t.wrapping_sub(i16::from(speed)));
}

fn watch_look(b: &mut Body, target: u32, ctx: &mut dyn GoalCtx) {
    if let Some(o) = ctx.other(target) {
        face(b, ctx, o.pos);
    }
    let r = ctx.rng().next() % 100;
    let a = if r == 0 {
        if b.id & 3 == 0 {
            action::SMOKE
        } else {
            action::LOOK
        }
    } else if r < 10 {
        action::LOOK
    } else {
        action::STAND
    };
    set_action(b, ctx, a);
}

/// Close-combat goal (kind 13; `+8` opponent, `+0xC` phase, `+0xE` timer, `+0x10` flags: bit 1 step back, bits
/// 3–7 a facing, bit 8 hit, bit 9 knock-down, bits 10–13 health, bits 14–15 stance) as `Civilian_behave` runs it.
/// `+0x44` += 1. The fight is over (goal dropped) when the opponent is dying / dead / replaced; when the opponent
/// no longer fights him (no order, or its head goal is not a close fight against him) he forgets it and runs
/// (phase 7). Phases: 0 attack (`Melee_attack`, the opponent gets message 0xD), 1 wind-up (timer), 2 the blow
/// lands (message 0x11; at the end of the animation: a miss against a civilian / actor ends the fight (messages
/// 0x13 + slot 0xF8, stance → `+0x64` bits 20–21) unless knocked down (then attack again); a miss against
/// anyone else → phase 3 (message 0x12); a hit with health < 1 ends it (0x13, slot 0xB8); else attack again
/// (stepping back first with bit 1)), 4 the opponent fell (stance animation), 5 lying (ends when health < 1), 7 run
/// to the opponent (meet within 11 sub-units: the civilian lets the opponent attack first — his phase 6, the
/// other's 0 — anyone else attacks first), 8 → phase 1. Phases 3 and 6 wait for messages.
pub fn melee_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    b.counter = b.counter.wrapping_add(1);
    let speed = ctx.speed();
    let tgt = goals.front().unwrap().u32(8);
    let other = if tgt != 0 { ctx.other(tgt) } else { None };
    if tgt != 0 {
        let o = other.unwrap_or(Other { pos: b.pos, class: 0, life: 2, dir: 0, has_order: false, head: None });
        if matches!(o.life, 1..=3) {
            goals.pop_front();
            slot_80(b, goals, ctx);
            return;
        }
        let fights_me = o.has_order && matches!(o.head, Some((13, h, _)) if h == b.me);
        if !fights_me {
            let g = goals.front_mut().unwrap();
            g.set_u32(8, 0);
            g.b[0xC] = 7;
            return;
        }
    } else {
        goals.front_mut().unwrap().b[0xC] = 7;
    }
    let phase = goals.front().unwrap().b[0xC];
    let done_fight = |b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx, fl: u32| {
        b.flags = ((fl << 6) ^ b.flags) & 0x300000 ^ b.flags;
        goals.pop_front();
        slot_80(b, goals, ctx);
    };
    match phase {
        0 => {
            goals.front_mut().unwrap().b[0xC] = 1;
            ctx.melee_attack_list(b, goals);
            if let Some(g) = goals.front_mut().filter(|g| g.kind() == 13) {
                ctx.melee_message(tgt, b.me, 0xD, g);
            }
            b.frame = 0;
        }
        1 | 2 => {
            if phase == 1 {
                let g = goals.front_mut().unwrap();
                if g.b[0xE] > speed {
                    g.b[0xE] -= speed;
                    let n = advance(b, ctx);
                    if n <= b.frame {
                        b.frame = n - 1;
                    }
                    return;
                }
                g.b[0xE] = 0;
                g.b[0xC] = 2;
                ctx.melee_message(tgt, b.me, 0x11, g);
            }
            let n = advance(b, ctx);
            let g = goals.front_mut().unwrap();
            if b.frame < n {
                g.b[0xE] = g.b[0xE].saturating_sub(speed);
                return;
            }
            b.frame = n - 1;
            if speed < g.b[0xE] {
                g.b[0xE] -= speed;
                return;
            }
            let fl = g.u32(0x10);
            let health_gone = ((fl >> 8) & 0x3C) < 4;
            if fl & 0x100 == 0 {
                let cls = other.map(|o| o.class).unwrap_or(0);
                if cls == 0x10 || cls == 0x0F {
                    if fl & 0x200 == 0 {
                        ctx.message(tgt, b.me, 0x13);
                        ctx.call(tgt, 0xF8, b.me);
                        done_fight(b, goals, ctx, fl);
                    } else {
                        g.b[0xC] = 0;
                        if fl & 2 != 0 {
                            ctx.step_back(b, goals);
                        }
                    }
                } else {
                    g.b[0xC] = 3;
                    ctx.message(tgt, b.me, 0x12);
                    b.frame = 0;
                }
            } else if health_gone {
                ctx.message(tgt, b.me, 0x13);
                ctx.call(tgt, 0xB8, 0);
                done_fight(b, goals, ctx, fl);
            } else {
                g.b[0xC] = 0;
                if fl & 2 != 0 {
                    ctx.step_back(b, goals);
                }
            }
        }
        4 => {
            let n = advance(b, ctx);
            if n <= b.frame {
                let g = goals.front_mut().unwrap();
                g.b[0xC] = 5;
                let mut fl = g.u32(0x10);
                let st = (fl & 0xC000) >> 14;
                if st == 0 || st == 1 {
                    fl = ((u32::from(b.dir) << 3) ^ fl) & 0xF8 ^ fl;
                    g.set_u32(0x10, fl);
                    b.action = if st == 0 { action::STAND } else { 0x2D };
                }
                b.anim = ctx.anim_index(b.body, b.action);
                b.frame = ctx.frame_count(b.anim, b.dir).wrapping_sub(1);
            }
        }
        5 => {
            let fl = goals.front().unwrap().u32(0x10);
            if ((fl >> 8) & 0x3C) < 4 {
                ctx.message(tgt, b.me, 0x13);
                done_fight(b, goals, ctx, fl);
            }
        }
        7 => {
            b.frame = b.frame.wrapping_add(speed);
            let n = ctx.frame_count(b.anim, b.dir);
            let tgt = goals.front().unwrap().u32(8);
            let Some(o) = (if tgt != 0 { ctx.other(tgt) } else { None }) else {
                if n <= b.frame {
                    b.frame = n - 1;
                }
                if b.class == 0x10 {
                    goals.pop_front();
                    slot_80(b, goals, ctx);
                    ctx.call(b.me, 0xB8, 0);
                }
                return;
            };
            if n <= b.frame {
                b.frame %= n;
            }
            let adx = sub_dx(b.pos, o.pos).abs();
            let ady = sub_dy(b.pos, o.pos).abs();
            if adx < 0xB && ady < 0xB {
                let (mine, theirs) = if b.class == 0x10 { (6, 0) } else { (0, 6) };
                goals.front_mut().unwrap().b[0xC] = mine;
                face(b, ctx, o.pos);
                slot_80(b, goals, ctx);
                if !matches!(o.head, Some((13, _, _))) {
                    goals.pop_front();
                    slot_80(b, goals, ctx);
                    return;
                }
                ctx.with_other_head(tgt, &mut |h| h.b[0xC] = theirs);
                ctx.other_face(tgt, b.pos);
                ctx.other_start_goal(tgt);
                // the opponent's flags bits 3–7 = the facing of the opponent's own opponent (= this person)
                let my_dir = b.dir;
                ctx.with_other_head(tgt, &mut |h| {
                    let fl = h.u32(0x10);
                    h.set_u32(0x10, ((u32::from(my_dir) << 3) ^ fl) & 0xF8 ^ fl);
                });
                let g = goals.front_mut().unwrap();
                let fl = g.u32(0x10);
                g.set_u32(0x10, fl | 0x3C00);
                b.frame = 0;
            } else {
                let a = angle_to(ctx.sin(), b.pos, o.pos) as u8;
                let vx = vec_x(ctx.sin(), a, 4);
                let vy = vec_y(ctx.sin(), a, 4);
                let (ddx, ddy) = if adx < vx || ady < vy {
                    (if vx < 1 { 10 - adx } else { adx - 10 }, if vy < 1 { 10 - ady } else { ady - 10 })
                } else {
                    (vx, vy)
                };
                let p = pos_add(b.pos, ddx as i16, ddy as i16);
                if p.x != b.pos.x || p.y != b.pos.y {
                    ctx.change_tile(b.me, (b.pos.x, b.pos.y), (p.x, p.y));
                }
                b.pos = p;
            }
        }
        8 => {
            b.frame = 0;
            goals.front_mut().unwrap().b[0xC] = 1;
        }
        _ => {}
    }
}

/// The spot a person doing kind 14 sub-kind 3 (`away` = true) / 7 looks at: a neighbouring tile towards the
/// inside of the block when he stands on its edge (x % 5 or y % 5 = 0 / 4; sub-kind 3 the other way round),
/// else his own tile moved by ±1 with two coin flips per axis (`rand() & 1`, then `(rand() & 2) − 1`).
fn act_look_spot(b: &Body, away: bool, ctx: &mut dyn GoalCtx) -> Pos {
    let mx = b.pos.x % 5;
    let my = b.pos.y % 5;
    let s: i16 = if away { 1 } else { -1 };
    let mut p = b.pos;
    let dy = |my: i16| if my == 0 { -s } else if my == 4 { s } else { 0 };
    if mx == 0 {
        p.x += -s;
        p.y += dy(my);
    } else if mx == 4 {
        p.x += s;
        p.y += dy(my);
    } else if my == 0 {
        p.y += -s;
    } else if my == 4 {
        p.y += s;
    } else {
        if ctx.rng().next() & 1 != 0 {
            p.x += ((ctx.rng().next() & 2) - 1) as i16;
        }
        if ctx.rng().next() & 1 != 0 {
            p.y += ((ctx.rng().next() & 2) - 1) as i16;
        }
    }
    p
}

/// Act goal (kind 14; `+8` sub-kind, `+9` ticks, `+0xA` repeats): short animation sequences of people standing
/// about (sub-kinds 0 / 1: action 0x1C / 0x11 then 0x13 / 0x14; 2: 0x21 → 0x22 (wait) → 0x23; 3: look at a spot
/// (body set 8, actions 6 → 7 → 10, repeated); 4: 0x24 → 0x25 (wait) → 0x26; 5: look for `+9` ticks; 6: smoke,
/// repeated; 7: stand / 0x27 → 0x2B / 0x28 → 0x2C → 0x29 / 0x2A, repeated, a random pick each time). At the end
/// of the sequence the goal is dropped, slot `+0x80`, `+0x64` bit 7 set. **Verified** (EmuMap, sub-kinds 3, 6, 7).
pub fn act_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    let speed = ctx.speed();
    let finish = |b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx| {
        b.frame = 0;
        goals.pop_front();
        slot_80(b, goals, ctx);
        b.flags |= 0x80;
    };
    let sub = goals.front().unwrap().b[8];
    // a "frame advance; at the end" step: Some(count) when the animation ended
    let ended = |b: &mut Body, ctx: &dyn GoalCtx| -> Option<u8> {
        let n = advance(b, ctx);
        (n <= b.frame).then_some(n)
    };
    match sub {
        0 | 1 => {
            let (a0, a1) = if sub == 0 { (0x1C, 0x13) } else { (0x11, 0x14) };
            if b.action == a0 {
                if let Some(n) = ended(b, ctx) {
                    b.frame = n - 1;
                    let g = goals.front_mut().unwrap();
                    if speed < g.b[9] {
                        g.b[9] -= speed;
                    } else {
                        g.b[9] = 0;
                        set_action(b, ctx, a1);
                        b.frame = 0;
                    }
                }
            } else if ended(b, ctx).is_some() {
                finish(b, goals, ctx);
            }
        }
        2 => {
            if b.action == 0x21 {
                if ended(b, ctx).is_some() {
                    set_action(b, ctx, 0x22);
                    b.frame = 0;
                }
            } else if b.action == 0x22 {
                let g = goals.front_mut().unwrap();
                if speed < g.b[9] {
                    g.b[9] -= speed;
                } else {
                    g.b[9] = 0;
                    set_action(b, ctx, 0x23);
                    b.frame = 0;
                }
            } else if ended(b, ctx).is_some() {
                finish(b, goals, ctx);
            }
        }
        3 => match b.action {
            action::STAND => {
                let p = act_look_spot(b, true, ctx);
                face(b, ctx, p);
                b.action = action::GET_OUT;
                b.body = 8;
                b.anim = ctx.anim_index(8, action::GET_OUT);
                b.frame = 0;
            }
            action::GET_OUT => {
                if ended(b, ctx).is_some() {
                    set_action(b, ctx, action::USE);
                    b.frame = 0;
                }
            }
            action::USE => {
                if ended(b, ctx).is_some() {
                    let g = goals.front_mut().unwrap();
                    if speed < g.b[9] {
                        g.b[9] -= speed;
                    } else {
                        set_action(b, ctx, 10);
                        b.frame = 0;
                    }
                    frame_wrap_mod_exact(b, ctx);
                }
            }
            _ => {
                if ended(b, ctx).is_some() {
                    let g = goals.front_mut().unwrap();
                    if g.b[0xA] == 0 {
                        b.frame = 0;
                        goals.pop_front();
                        b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
                        slot_80(b, goals, ctx);
                        b.flags |= 0x80;
                    } else {
                        g.b[0xA] -= 1;
                        g.b[9] = (ctx.rng().next() as u8 & 7) + 8;
                        set_action(b, ctx, action::GET_OUT);
                        b.frame = 0;
                    }
                }
            }
        },
        4 => {
            if b.action == 0x24 {
                if ended(b, ctx).is_some() {
                    set_action(b, ctx, 0x25);
                    b.frame = 0;
                }
            } else if b.action == 0x25 {
                if let Some(n) = ended(b, ctx) {
                    b.frame %= n;
                    let g = goals.front_mut().unwrap();
                    if speed < g.b[9] {
                        g.b[9] -= speed;
                    } else {
                        g.b[9] = 0;
                        set_action(b, ctx, 0x26);
                        b.frame = 0;
                    }
                }
            } else if ended(b, ctx).is_some() {
                finish(b, goals, ctx);
            }
        }
        5 => {
            if b.action == action::LOOK {
                if let Some(n) = ended(b, ctx) {
                    b.frame %= n;
                    let g = goals.front_mut().unwrap();
                    if speed < g.b[9] {
                        g.b[9] -= speed;
                    } else {
                        finish(b, goals, ctx);
                    }
                }
            }
        }
        6 => {
            if b.action == action::SMOKE {
                let g = goals.front_mut().unwrap();
                if speed < g.b[9] {
                    g.b[9] -= speed;
                } else {
                    g.b[9] = 0;
                    if ended(b, ctx).is_some() {
                        b.frame = 0;
                        let g = goals.front_mut().unwrap();
                        if g.b[0xA] == 0 {
                            finish(b, goals, ctx);
                        } else {
                            g.b[0xA] -= 1;
                            g.b[9] = (ctx.rng().next() as u8 & 0xF) + 0x10;
                        }
                    }
                }
            }
        }
        7 => act7_tick(b, goals, ctx),
        _ => {}
    }
}

/// `frame %= count` with the count of the (possibly new) animation, without the `<=` test (0x5D61xx).
fn frame_wrap_mod_exact(b: &mut Body, ctx: &dyn GoalCtx) {
    let n = ctx.frame_count(b.anim, b.dir);
    b.frame %= n;
}

fn act7_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) {
    let speed = ctx.speed();
    let pick = |b: &mut Body, ctx: &mut dyn GoalCtx, cur: u8, keep_frame: bool| {
        let r = ctx.rng().next() % 3;
        match r {
            1 => {
                set_action(b, ctx, 0x27);
                b.frame = 0;
            }
            2 => {
                set_action(b, ctx, 0x28);
                b.frame = 0;
            }
            _ => {
                if keep_frame {
                    b.frame = cur % ctx.frame_count(b.anim, b.dir);
                }
            }
        }
    };
    match b.action {
        action::STAND => {
            let n = advance(b, ctx);
            if n <= b.frame {
                b.frame = n - 1;
                let g = goals.front_mut().unwrap();
                if speed < g.b[9] {
                    g.b[9] -= speed;
                } else if g.b[0xA] == 0 {
                    b.frame = 0;
                    goals.pop_front();
                    slot_80(b, goals, ctx);
                    b.flags |= 0x80;
                } else {
                    g.b[0xA] -= 1;
                    g.b[9] = (ctx.rng().next() as u8 & 0xF) + 0x10;
                    pick(b, ctx, 0, false);
                }
            }
        }
        action::LOOK => {
            let p = act_look_spot(b, false, ctx);
            face(b, ctx, p);
            set_action(b, ctx, action::STAND);
            b.frame = 0;
        }
        0x27 | 0x28 => {
            let n = advance(b, ctx);
            if n <= b.frame {
                set_action(b, ctx, if b.action == 0x27 { 0x2B } else { 0x2C });
                b.frame = 0;
            }
        }
        0x29 | 0x2A => {
            let n = advance(b, ctx);
            let cur = b.frame;
            if n <= b.frame {
                let g = goals.front_mut().unwrap();
                if g.b[0xA] == 0 {
                    b.frame = 0;
                    goals.pop_front();
                    slot_80(b, goals, ctx);
                    b.flags |= 0x80;
                } else {
                    g.b[0xA] -= 1;
                    g.b[9] = (ctx.rng().next() as u8 & 0xF) + 0x10;
                    pick(b, ctx, cur, true);
                }
            }
        }
        0x2B | 0x2C => {
            let n = advance(b, ctx);
            if n <= b.frame {
                b.frame = n - 1;
                let g = goals.front_mut().unwrap();
                if g.b[9] <= speed {
                    g.b[9] = 0;
                    set_action(b, ctx, if b.action == 0x2B { 0x29 } else { 0x2A });
                    b.frame = 0;
                } else {
                    g.b[9] -= speed;
                }
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------------------
// The hood versions (Hood_tick 0x6F22D0, Hood1C_tick 0x4C3DD0)
// ------------------------------------------------------------------------------------------------------------

static FIX_GM3: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GM3 fix of [`line_of_sight`] (the target's row cell from its sub-tile y, not x).
pub fn set_fix_gm3(on: bool) {
    FIX_GM3.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `Pos_line_of_sight` 0x609200 (`flag` = the third argument): Bresenham over 1/8-tile cells (sub-tile / 12)
/// from `from` to `to` (drawn from the end with the smaller y); every cell's tile must exist and have kind ≤ 0
/// (slot `+0x20` as a signed byte: streets), and with `flag` also `+0x28` bit 0 and street kind ≤ 0x36. The same
/// tile → true. Bug GM3 (disassembly 0x609243 / 0x609262, run 35 B): the row cell of `to` adds `to`'s sub-tile
/// **x** / 12 (the register of its column cell is reused), not its sub-tile y (busy week sds.02 tick 1956: a
/// detective lost sight of the man he shot at); [`set_fix_gm3`] uses the sub-tile y.
pub fn line_of_sight(ctx: &dyn GoalCtx, from: Pos, to: Pos, flag: bool) -> bool {
    if from.x == to.x && from.y == to.y {
        return true;
    }
    let x0 = i32::from(from.sx / 12) + i32::from(from.x) * 8;
    let y0 = i32::from(from.sy / 12) + i32::from(from.y) * 8;
    let x1 = i32::from(to.sx / 12) + i32::from(to.x) * 8;
    let row_sub = if FIX_GM3.load(std::sync::atomic::Ordering::Relaxed) { to.sy } else { to.sx };
    let y1 = i32::from(row_sub / 12) + i32::from(to.y) * 8;
    let ((sx, sy), (ex, ey)) = if y1 < y0 { ((x1, y1), (x0, y0)) } else { ((x0, y0), (x1, y1)) };
    let dy = ey - sy;
    let dx = ex - sx;
    let (adx, step) = if dx > 0 { (dx, 1) } else { (-dx, -1) };
    let ok = |x: i32, y: i32| -> bool {
        match ctx.tile((x >> 3) as i16, (y >> 3) as i16) {
            None => false,
            Some((k, sk, f28)) => (k as i8) <= 0 && !(flag && (f28 & 1 == 0 || sk > 0x36)),
        }
    };
    let (mut x, mut y) = (sx, sy);
    let (tx, ty) = (x >> 3, y >> 3);
    if !ok(x, y) {
        return false;
    }
    if dy < adx {
        // 0x6092D0: x-major
        let (mut n, d2, m) = (adx, dy * 2, adx * -2);
        let mut err = d2 - adx;
        loop {
            loop {
                if n == 0 {
                    return true;
                }
                n -= 1;
                let mut inc = d2;
                if err >= 0 {
                    y += 1;
                    inc = d2 + m;
                }
                err += inc;
                x += step;
                if !(x >> 3 == tx && y >> 3 == ty) {
                    break;
                }
            }
            if !ok(x, y) {
                return false;
            }
        }
    } else {
        // 0x609410: y-major
        let (mut n, d2, m) = (dy, adx * 2, dy * -2);
        let mut err = d2 - dy;
        loop {
            loop {
                if n == 0 {
                    return true;
                }
                n -= 1;
                let mut inc = d2;
                if err >= 0 {
                    x += step;
                    inc = d2 + m;
                }
                err += inc;
                y += 1;
                if !(x >> 3 == tx && y >> 3 == ty) {
                    break;
                }
            }
            if !ok(x, y) {
                return false;
            }
        }
    }
}

/// What a hood-only goal tick asks its caller to do after it (the method's common tails).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoodNext {
    /// Nothing more this tick.
    Done,
    /// Continue with `HoodBase_tick` (which ends in `Civilian_tick` / [`civilian_goal_tick`]).
    HoodBase,
    /// The goal was dropped: slot `+0x80` (start the next goal) — already done by the function.
    Started,
}

/// Throw goal (kind 8; `+8` target position, `+0xE` thrown, `+0xF` projectile kind, `+0x10` its byte) in
/// `Hood_tick` 0x6F22D0: frame += speed; once the frame reaches 8 the projectile is thrown (`+0xE` = 1, `+0xC5`
/// += 1; `Projectile_spawn` 0x721xxx only when the target is more than 0x1E sub-units away on an axis — `spawn`
/// is called then); the goal ends when the animation has run (last frame kept), then slot `+0x80`.
pub fn throw_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx, spawn: &mut dyn FnMut(u8, Pos, Pos, u8)) -> HoodNext {
    b.frame = b.frame.wrapping_add(ctx.speed());
    let g = goals.front_mut().unwrap();
    if g.b[0xE] == 0 {
        if b.frame < 8 {
            return HoodNext::Done;
        }
        g.b[0xE] = 1;
        b.f_c5 = b.f_c5.wrapping_add(1);
        let to = g.pos(8);
        if sub_dx(b.pos, to).abs() > 0x1E || sub_dy(b.pos, to).abs() > 0x1E {
            spawn(g.b[0xF], b.pos, to, g.b[0x10]);
        }
    }
    let n = ctx.frame_count(b.anim, b.dir);
    if b.frame < n {
        return HoodNext::Done;
    }
    b.frame = n - 1;
    goals.pop_front();
    slot_80(b, goals, ctx);
    HoodNext::Started
}

/// Watch goal (kind 12) in `Hood_tick`: `+0x44` += 1; every 32nd tick slot `+0x48` and a look around; every 16th
/// (offset 8) slot `+0x58` (stops if the goal changed). Mode `+0xA` = 0 → `HoodBase_tick` (the civilian rule,
/// [`watch_tick`]). Otherwise the seen countdowns; the goal lasts until its timer is set to 1 from outside
/// (then dropped, slot `+0x80`); meanwhile the civilian's look / idle choice at frame 0 and the frame advance,
/// without a countdown. `look` = the look-around (0x6F6E20 / 0x6F6B10) and the virtual calls, done by the caller.
pub fn hood_watch_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx, look: &mut dyn FnMut(&mut dyn GoalCtx, u16)) -> HoodNext {
    b.counter = b.counter.wrapping_add(1);
    if b.counter & 0x1F == 0 {
        look(ctx, 0x48);
    }
    if b.counter.wrapping_add(8) & 0xF == 0 {
        look(ctx, 0x58);
        if goals.front().map(Goal::kind) != Some(12) {
            return HoodNext::Done;
        }
    }
    hood_watch_rest(b, goals, ctx)
}

/// [`hood_watch_tick`] after its counter step and its slot `+0x48` / `+0x58` calls (run 35 M: `Hood_tick` makes
/// those calls itself, they need the whole person, [`super::people`]).
pub fn hood_watch_rest(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) -> HoodNext {
    let g = goals.front().unwrap();
    if g.b[0xA] == 0 {
        return HoodNext::HoodBase;
    }
    for s in &mut b.seen {
        *s = s.saturating_sub(1);
    }
    if g.i16(8) != 1 {
        if b.frame == 0 {
            watch_look(b, g.u32(0xC), ctx);
        }
        let n = advance(b, ctx);
        if n <= b.frame {
            b.frame %= n;
        }
        return HoodNext::Done;
    }
    goals.pop_front();
    slot_80(b, goals, ctx);
    HoodNext::Started
}

/// Kind 15 in `Hood_tick` (the kidnapper's "get in" goal, `+0xC` = the victim: its only maker is
/// `GoalList_push_getin` 0x5666C0, whose one caller (via the thunk 0x407B94) is kidnap phase 4 at 0x4D54C3, raw
/// xref scan run 50 a; `+8` i16 counter): 0 → play the animation once
/// (counter 1, last frame kept); 1..0x20 → counter += speed, past 0x20 action 10 from frame 0; then the
/// animation once more and the goal ends (frame 0, slot `+0x80`).
pub fn hood_kind15_tick(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) -> HoodNext {
    let speed = ctx.speed();
    let t = goals.front().unwrap().i16(8);
    if t == 0 {
        let n = advance(b, ctx);
        if n <= b.frame {
            goals.front_mut().unwrap().set_i16(8, 1);
            b.frame = n - 1;
        }
        return HoodNext::Done;
    }
    if t < 0x21 {
        let t = t.wrapping_add(i16::from(speed));
        goals.front_mut().unwrap().set_i16(8, t);
        if t > 0x20 {
            b.frame = 0;
            set_action(b, ctx, 10);
        }
        return HoodNext::Done;
    }
    let n = advance(b, ctx);
    if b.frame < n {
        return HoodNext::Done;
    }
    b.frame = 0;
    goals.pop_front();
    slot_80(b, goals, ctx);
    HoodNext::Started
}

/// The "look for a target" test of the scan goal (kind 7) in `Hood_tick` / `Hood1C_tick`: the original computes
/// `counter + 16 % (32 / speed) == 0` (BUGS.md GS1: the intended `(counter + 16) % (32 / speed)` lost its
/// parentheses), true only when the counter is 0 and 16 is a multiple of `32 / speed` (speeds 2 and 4); and the
/// scan goal does not advance the counter. `fix_gs1` gives the intended test.
pub fn scan_due(counter: u8, speed: u8, fix_gs1: bool) -> bool {
    let q = 32 / i32::from(speed.max(1));
    if fix_gs1 {
        (i32::from(counter) + 16) % q == 0
    } else {
        i32::from(counter) + 16 % q == 0
    }
}

/// Scan goal (kind 7; `+8`, `+9` what to look for, passed to slot `+0xBC`) of hoods: every `32 / speed` ticks
/// slot `+0x48` and a look around; every 16th (offset `8 / speed` in `Hood1C_tick`, 8 in `Hood_tick`) slot
/// `+0x58`; when [`scan_due`], `find` (= slot `+0xBC(+8, +9, 0)`) — a found person of class ≥ 0x10 ends the goal
/// (gangsters store him as the order's target `+0x1C`, plain hoods tell their gangster (slot `+0x5C(found, 2)`));
/// frame advance (`Hood1C_tick`: always `%=`).
pub fn scan_tick(
    b: &mut Body,
    goals: &mut GoalQueue,
    ctx: &mut dyn GoalCtx,
    gangster: bool,
    fix_gs1: bool,
    look: &mut dyn FnMut(&mut dyn GoalCtx, u16),
    find: &mut dyn FnMut(&mut dyn GoalCtx, u8, u8) -> Option<(u32, u8)>,
) -> Option<u32> {
    let (due48, due58) = scan_looks_due(b.counter, ctx.speed(), gangster);
    if due48 {
        look(ctx, 0x48);
    }
    if due58 {
        look(ctx, 0x58);
        if goals.front().map(Goal::kind) != Some(7) {
            return None;
        }
    }
    scan_rest(b, goals, ctx, gangster, fix_gs1, find)
}

/// The scan goal's schedule of slot `+0x48` (+ the look) and slot `+0x58` in [`scan_tick`]: every `32 / speed`
/// ticks, and every 16th (`Hood1C_tick`: `(8 / speed + counter) & 0xF`, `Hood_tick`: `(counter + 8) % (16 /
/// speed)`); the scan goal does not advance the counter.
pub fn scan_looks_due(counter: u8, speed: u8, gangster: bool) -> (bool, bool) {
    let speed = i32::from(speed.max(1));
    let c = i32::from(counter);
    let due58 = if gangster { (8 / speed + c) & 0xF == 0 } else { (c + 8) % (16 / speed) == 0 };
    (c % (32 / speed) == 0, due58)
}

/// [`scan_tick`] after its slot `+0x48` / `+0x58` calls (run 35 M: `Hood_tick` / `Hood1C_tick` make those calls
/// themselves, they need the whole person, [`super::people`]): the search when [`scan_due`], the frame advance.
pub fn scan_rest(
    b: &mut Body,
    goals: &mut GoalQueue,
    ctx: &mut dyn GoalCtx,
    gangster: bool,
    fix_gs1: bool,
    find: &mut dyn FnMut(&mut dyn GoalCtx, u8, u8) -> Option<(u32, u8)>,
) -> Option<u32> {
    let speed = ctx.speed();
    let mut found = None;
    if scan_due(b.counter, speed, fix_gs1) {
        let g = goals.front().unwrap();
        if let Some((who, class)) = find(ctx, g.b[8], g.b[9]) {
            if class >= 0x10 {
                found = Some(who);
                goals.pop_front();
                slot_80(b, goals, ctx);
            }
        }
    }
    let n = advance(b, ctx);
    if gangster || n <= b.frame {
        b.frame %= n;
    }
    found
}

// ------------------------------------------------------------------------------------------------------------
// Tests
// ------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn sin() -> Vec<i32> {
        crate::trig::Tables::build().sine_rows[7].to_vec()
    }

    /// Run 68 i: the hand-written `Goal::clone` equals the goal (empty list, a tail goal's list, a nested list).
    #[test]
    fn goal_clone_is_equal() {
        for k in 0..=255u8 {
            let g = Goal::new(k);
            assert_eq!(g.clone(), g);
        }
        let mut t = Goal::new(6);
        t.b[0x1C] = 3;
        t.sub.push_back(Goal::new(2));
        let mut inner = Goal::new(6);
        inner.sub.push_back(Goal::new(9));
        t.sub.push_back(inner);
        let c = t.clone();
        assert_eq!(c, t);
        assert_eq!(c.sub.len(), 2);
        assert_eq!(c.sub[1].sub.len(), 1);
    }

    fn p(x: i16, y: i16, sx: i8, sy: i8) -> Pos {
        Pos { x, y, sx, sy }
    }

    /// 0x60A970 / 0x60AC10 / 0x60AC50 in the emulator (EmuMap, `tick_goals_math.txt` cases: angle from (10, 10,
    /// 48, 48) to the listed positions; vectors of length 4 and 2 for the listed angles).
    #[test]
    fn angle_and_vectors_match_the_original() {
        if GOLD_ANGLES.is_empty() {
            eprintln!("skipped: no goal-maths goldens here (tools/goalcases.py)");
            return;
        }
        let s = sin();
        let from = p(10, 10, 48, 48);
        // (to, angle) — golden values from the emulator
        let cases: &[(Pos, u32)] = &GOLD_ANGLES;
        for &(to, a) in cases {
            assert_eq!(angle_to(&s, from, to), a, "angle to {to:?}");
        }
        for &(a, len, x, y) in GOLD_VECS.iter() {
            assert_eq!((vec_x(&s, a, len), vec_y(&s, a, len)), (x, y), "vector {a:#x} × {len}");
        }
    }

    /// 0x5D7FA0 in the emulator with 16- and 8-direction animations.
    #[test]
    fn facing_matches_the_original() {
        let from = p(10, 10, 48, 48);
        for &(dirs, to, d, d2) in GOLD_FACE.iter() {
            assert_eq!(face_dirs(dirs, from, to), (d, d2), "face {dirs} → {to:?}");
        }
    }

    #[test]
    fn scan_test_bug_gs1() {
        assert!(!scan_due(0, 1, false));
        assert!(scan_due(0, 2, false));
        assert!(!scan_due(16, 2, false));
        assert!(scan_due(16, 2, true));
        assert!(scan_due(16, 1, true));
        assert!(!scan_due(0, 3, false));
    }

    #[test]
    fn goal_defaults() {
        let g = Goal::new(13);
        assert_eq!(g.b[0xC], 6);
        assert_eq!(g.u32(0x10), 0x3C00);
        let g = Goal::new(2);
        assert_eq!(g.pos(0xA), crate::path::NONE);
        assert_eq!(Goal::new(7).b[8], 0x10);
    }

    /// One emulator case of `Civilian_behave` 0x5D2740 (tools/goalcases.py): inputs and the original's results.
    struct GoldGoal {
        name: &'static str,
        seed: u32,
        speed: u8,
        dirs: u8,
        frames: u8,
        /// x, y, sx, sy, frame, action, body, dir, counter, flags, id
        person: (i16, i16, i8, i8, u8, u8, u8, u8, u8, u32, u32),
        /// goal records: (offset, value, size)
        goals: &'static [&'static [(usize, u32, usize)]],
        target: Option<((i16, i16, i8, i8), u8)>,
        tgoal: Option<&'static [(usize, u32, usize)]>,
        draws: &'static [i32],
        out_person: [u8; 112],
        out_goals: [[u8; 40]; 2],
        out_list: [u8; 16],
        out_tgoal: Option<[u8; 40]>,
    }

    const PERSON: u32 = 0x2300_0000;
    const TARGET: u32 = 0x2330_0000;
    const GOALS: u32 = 0x2320_0000;
    const ANIM: u8 = 3;

    fn record(fields: &[(usize, u32, usize)], tag: u8) -> Goal {
        let mut g = Goal { b: [0; 0x28], sub: VecDeque::new() };
        for &(o, v, n) in fields {
            g.b[o..o + n].copy_from_slice(&v.to_le_bytes()[..n]);
        }
        g.b[0] = tag;
        g
    }

    struct TestCtx {
        rng: GameRng,
        speed: u8,
        dirs: u8,
        frames: u8,
        sin: Vec<i32>,
        target: Option<(Pos, u8)>,
        tgoal: Option<Goal>,
        own: Option<bool>,
    }

    impl GoalCtx for TestCtx {
        fn rng(&mut self) -> &mut GameRng {
            &mut self.rng
        }
        fn own_order(&self) -> Option<bool> {
            self.own
        }
        fn speed(&self) -> u8 {
            self.speed
        }
        fn sin(&self) -> &[i32] {
            &self.sin
        }
        fn dir_count(&self, _anim: u8) -> u8 {
            self.dirs
        }
        fn frame_count(&self, _anim: u8, _dir: u8) -> u8 {
            self.frames
        }
        fn anim_index(&self, _body: u8, _action: u8) -> u8 {
            ANIM
        }
        fn other(&self, h: u32) -> Option<Other> {
            let (pos, class) = self.target.filter(|_| h == TARGET)?;
            Some(Other {
                pos,
                class,
                life: 0,
                dir: 3,
                has_order: self.tgoal.is_some(),
                head: self.tgoal.as_ref().map(|g| (g.kind(), g.u32(8), g.u32(0x10))),
            })
        }
        fn with_other_head(&mut self, h: u32, f: &mut dyn FnMut(&mut Goal)) {
            assert_eq!(h, TARGET);
            f(self.tgoal.as_mut().unwrap());
        }
        fn other_face(&mut self, _h: u32, _to: Pos) {}
        fn other_start_goal(&mut self, _h: u32) {}
        fn message(&mut self, _to: u32, _from: u32, _code: u32) {}
        fn call(&mut self, _on: u32, _slot: u16, _arg: u32) {}
        fn tile(&self, _x: i16, _y: i16) -> Option<(u8, u8, u8)> {
            Some((0, 5, 1))
        }
        fn change_tile(&mut self, _me: u32, _from: (i16, i16), _to: (i16, i16)) {}
        fn on_network(&self, _x: i16, _y: i16) -> bool {
            false
        }
        fn spiral_to_street(&mut self, _p: &mut Pos) {
            unreachable!()
        }
        fn random_street_pos(&mut self) -> Pos {
            unreachable!()
        }
        fn plan_path(&mut self, _g: &mut GoalQueue, _from: Pos, _to: Pos, _run: u8, _look: u8) {
            unreachable!()
        }
        fn melee_attack(&mut self, _me: &mut Body, _goal: &mut Goal) {
            unreachable!()
        }
        fn release_held(&mut self, _me: u32) {}
        fn step_back(&mut self, _me: &mut Body, _goals: &mut GoalQueue) {
            unreachable!()
        }
    }

    /// Slot `+0x80` without an order: a hood's `Hood_start_goal` 0x6F65C0 returns at once (frame and facings stay,
    /// no draw); `Person_start_goal` 0x5D7110 (a civilian) still folds the facings and wraps the frame.
    #[test]
    fn hood_slot_80_without_an_order_does_nothing() {
        let mk = |class: u8| Body {
            me: PERSON,
            class,
            pos: p(87, 117, 0x30, 0x30),
            dir: 0,
            frame: 6,
            dir2: 0,
            action: 2,
            life: 0,
            id: 1,
            counter: 0,
            body: 0,
            anim: ANIM,
            seen: [0; 8],
            flags: 0,
            tile_kind: 0,
            variant: 0,
            f_84: 0,
            f_c5: 0,
        };
        let mut ctx = TestCtx { rng: GameRng::new(5), speed: 1, dirs: 8, frames: 1, sin: sin(), target: None, tgoal: None, own: Some(false) };
        for class in [0x1C, 0x1D, 0x1F] {
            let mut b = mk(class);
            slot_80(&mut b, &mut GoalQueue::new(), &mut ctx);
            assert_eq!(b.frame, 6, "class {class:#x}");
        }
        let mut b = mk(0x10);
        slot_80(&mut b, &mut GoalQueue::new(), &mut ctx);
        assert_eq!(b.frame, 0);
        assert_eq!(ctx.rng.seed, GameRng::new(5).seed, "no draw without an order");
    }

    /// `Civilian_behave` 0x5D2740 in the emulator on a fabricated civilian (tools/goalcases.py: fake game with
    /// facing tables and one animation of `dirs` directions × `frames` frames, the real `Person_start_goal`,
    /// stubbed tile / virtual calls): move to target (legs, run, arrival, stepping), watch (look choice, end),
    /// flee (open street, too far, over), act (all 8 starts; sub-kinds 0, 2–7 ticks), close combat (running,
    /// meeting a civilian / a hood, wind-up, blow, opponent gone).
    #[test]
    fn civilian_goals_match_the_original() {
        for c in GOLD_GOALS {
            let (x, y, sx, sy, frame, act, body, dir, counter, flags, id) = c.person;
            let mut b = Body {
                me: PERSON,
                class: 0x10,
                pos: p(x, y, sx, sy),
                dir,
                frame,
                dir2: dir.wrapping_add(8) & 0xF,
                action: act,
                life: 0,
                id,
                counter,
                body,
                anim: ANIM,
                seen: [0; 8],
                flags,
                tile_kind: 0,
                variant: 0,
                f_84: 0,
                f_c5: 0,
            };
            let mut goals: GoalQueue = c.goals.iter().enumerate().map(|(k, f)| record(f, k as u8)).collect();
            let mut ctx = TestCtx {
                rng: GameRng::new(c.seed),
                speed: c.speed,
                dirs: c.dirs,
                frames: c.frames,
                sin: sin(),
                target: c.target.map(|((x, y, sx, sy), cl)| (p(x, y, sx, sy), cl)),
                tgoal: c.tgoal.map(|f| record(f, 9)),
                own: None,
            };
            // the method's common head (counter, every-16th calls: none in these cases)
            b.counter = b.counter.wrapping_add(1);
            assert!(civilian_goal_tick(&mut b, &mut goals, &mut ctx), "{}", c.name);
            let mut want = GameRng::new(c.seed);
            for &d in c.draws {
                assert_eq!(want.next(), d);
            }
            assert_eq!(ctx.rng.seed, want.seed, "{}: random draws", c.name);
            let o = &c.out_person;
            let i16at = |k: usize| i16::from_le_bytes([o[k], o[k + 1]]);
            assert_eq!(b.pos, p(i16at(4), i16at(6), o[8] as i8, o[9] as i8), "{}: position", c.name);
            assert_eq!((b.dir, b.frame, b.dir2, b.action), (o[0xE], o[0xF], o[0x10], o[0x11]), "{}: facing/frame/action", c.name);
            assert_eq!((b.counter, b.body, b.anim), (o[0x44], o[0x58], o[0x59]), "{}: counter/body/anim", c.name);
            assert_eq!(b.flags, u32::from_le_bytes(o[0x64..0x68].try_into().unwrap()), "{}: flags", c.name);
            assert_eq!(b.tile_kind, o[0x6C], "{}: tile kind", c.name);
            let count = i16::from_le_bytes([c.out_list[4], c.out_list[5]]);
            assert_eq!(goals.len() as i16, count, "{}: goal count", c.name);
            let head = u32::from_le_bytes(c.out_list[8..12].try_into().unwrap());
            if let Some(g) = goals.front() {
                assert_eq!(head, GOALS + 0x40 * u32::from(g.b[0]), "{}: head goal", c.name);
            }
            for g in &goals {
                assert_eq!(g.b[4..0x20], c.out_goals[usize::from(g.b[0])][4..0x20], "{}: goal {}", c.name, g.b[0]);
            }
            if let Some(t) = c.out_tgoal {
                assert_eq!(ctx.tgoal.unwrap().b[4..0x20], t[4..0x20], "{}: opponent's goal", c.name);
            }
        }
    }

    include!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/goals_gold.rs"));
}

#[cfg(test)]
mod order_copy_tests {
    use super::Goal;

    /// `Goal_copy` 0x5617B0 onto 0x568CF0's kind-2 block (run 51 l emulator read, run 52 c: every whole-order copy
    /// site uses it): a fire goal keeps its direction `+0xC` / `+0xD`, its counter `+0xE` restarts at 0x30.
    #[test]
    fn fire_goal_counter_restarts() {
        let mut g = Goal::new(9);
        g.b[4] = 7;
        g.b[0xC] = 3;
        g.b[0xD] = 1;
        g.b[0xE] = 58;
        g.b[0x20] = 0xAA;
        let c = g.order_copy();
        assert_eq!((c.b[4], c.kind(), c.b[0xC], c.b[0xD], c.b[0xE], c.b[0xF]), (7, 9, 3, 1, 0x30, 0x30));
        assert_eq!(c.b[0x20], 0, "not a field of kind 9");
    }

    /// A walk (kind 2) copies `+8..+0x12` (its place and sub-tile bytes), nothing past them.
    #[test]
    fn walk_goal_fields() {
        let mut g = Goal::new(2);
        for (i, v) in g.b[8..0x12].iter_mut().enumerate() {
            *v = i as u8 + 1;
        }
        g.b[0x12] = 0x55;
        let c = g.order_copy();
        assert_eq!(c.b[8..0x12], g.b[8..0x12]);
        assert_eq!(c.b[0x12], 0);
    }
}
