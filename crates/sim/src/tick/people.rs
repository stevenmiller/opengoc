// SPDX-License-Identifier: GPL-3.0-or-later
//! The people of a [`World`] in the per-tick simulation: reading a person's tick state out of the saved
//! structures ([`Person`]), writing it back, the [`GoalCtx`] of the world ([`WorldCtx`]) and the class tick
//! methods (slot `+0x4C`) as far as they are decoded (docs/systems/behaviour.md, object_update.md):
//! `Actor_tick`, `Civilian_tick` / `Civilian_behave` (stop, walk, the goal kinds of [`super::goals`], the
//! residents' idle machine), `HoodBase_tick`, `Hood_tick`, `Hood1C_tick` (gangsters: orders through
//! [`super::order_steps`]), `Hood1F_tick` (lieutenants) and `Gang_tick`. Parts that are not decoded yet are
//! **named stubs**: they do nothing and count themselves in the tick report ([`Stubs`]).

use super::goals::{self, Body, Goal, GoalCtx, GoalQueue, Other};

/// The walk goal's quarter rules (kerb wait, step aside, idle acts).
#[path = "walk_rules.rs"]
pub mod walk_rules;
use crate::behaviour::{self, Pos};
use crate::map::Map;
use crate::rng::GameRng;
use crate::world::{Class, Link, Lookup, ObjData, ObjId, Ref, World};
use formats::save::objects::person::{Civilian, HoodBase, Route, RouteHead, Step, StepArgs};
use std::collections::{BTreeMap, VecDeque};

// ------------------------------------------------------------------------------------------------------------
// Stub counters
// ------------------------------------------------------------------------------------------------------------

/// How often each named stub (an original function not reproduced yet) was reached.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stubs(pub BTreeMap<&'static str, u64>);

impl Stubs {
    pub fn hit(&mut self, name: &'static str) {
        *self.0.entry(name).or_default() += 1;
    }
}

/// Counter name of a person virtual call that is not dispatched yet, per vtable slot.
pub fn virtual_call_stub(slot: u16) -> &'static str {
    match slot {
        0x48 => "person virtual call slot +0x48",
        0x58 => "person virtual call slot +0x58",
        0xA0 => "person virtual call slot +0xA0",
        0xB8 => "person virtual call slot +0xB8",
        0xBC => "person virtual call slot +0xBC",
        0xF8 => "person virtual call slot +0xF8",
        0x138 => "person virtual call slot +0x138",
        _ => "person virtual call (other slot)",
    }
}

// ------------------------------------------------------------------------------------------------------------
// Animation tables
// ------------------------------------------------------------------------------------------------------------

/// The people animation table (game `+0x858`, built from `PeopleSprites*.dat`): per animation, per direction,
/// the frames' movement steps (the per-frame byte of the file, the walking step the walk goal reads at
/// `dir·0x10 + 0xC`). The frame count is the number of frames. Run 51 a, decided: every walker of the draw-exact week
/// goldens (`run30_tick_draws`, `run34_busy_week`, `run35_chain`; the emulator builds `+0x858` from
/// `PeopleSprites.dat` with the original's own loader) changes tiles on the original's tick, which a wrong step
/// would move (tile changes draw), so the byte is the step.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct PeopleAnims {
    pub anims: Vec<Vec<Vec<i8>>>,
}

impl PeopleAnims {
    pub fn from_sprites(s: &formats::people::PeopleSprites) -> PeopleAnims {
        Self::from_description(&formats::actor_desc::PeopleAnim::from_install(&s.anims))
    }

    pub fn from_description(anims: &[formats::actor_desc::PeopleAnim]) -> PeopleAnims {
        PeopleAnims { anims: anims.iter().map(|a| a.dirs.iter().map(|d| d.iter().map(|f| f.tag as i8).collect()).collect()).collect() }
    }

    /// Without the sprite file: 64 animations of 8 directions × 8 frames, step 2 (a port-only stand-in so that the
    /// tick can run without the graphics data; not reachable in play, the game always loads the file).
    pub fn fallback() -> PeopleAnims {
        PeopleAnims { anims: vec![vec![vec![2; 8]; 8]; 64] }
    }

    pub fn dirs(&self, anim: u8) -> u8 {
        self.anims.get(usize::from(anim)).map_or(8, |a| a.len().clamp(1, 255) as u8)
    }

    /// Frame count (never 0: the original would divide by zero; 1 is used instead).
    pub fn frames(&self, anim: u8, dir: u8) -> u8 {
        self.anims
            .get(usize::from(anim))
            .and_then(|a| a.get(usize::from(dir)))
            .map_or(1, |d| d.len().clamp(1, 255) as u8)
    }

    pub fn step(&self, anim: u8, dir: u8, frame: u8) -> i8 {
        self.anims
            .get(usize::from(anim))
            .and_then(|a| a.get(usize::from(dir)))
            .and_then(|d| d.get(usize::from(frame)))
            .copied()
            .unwrap_or(0)
    }
}

/// `Sprite_anim_index` 0x48A750 on `graphics\actions.txt` (13 body sets × 51 actions): the animation of (body,
/// action); −1 → the first body set that has the action (only the low byte of that entry is returned); none → 0.
pub fn anim_index(actions: &formats::tables::combat::Actions, body: u8, action: u8) -> u8 {
    let a = usize::from(action);
    if a >= formats::tables::combat::Actions::COLS {
        return 0;
    }
    match actions.rows.get(usize::from(body)) {
        Some(r) if r[a] != -1 => r[a] as u16 as u8,
        _ => actions.rows.iter().find(|r| r[a] != -1).map_or(0, |r| r[a] as u8),
    }
}

// ------------------------------------------------------------------------------------------------------------
// Saved structures <-> tick state
// ------------------------------------------------------------------------------------------------------------

/// The civilian part of any person class (mutable mirror of [`ObjData::civilian`]).
pub fn civ_mut(d: &mut ObjData) -> Option<&mut Civilian> {
    use ObjData::*;
    Some(match d {
        Civilian(p) => p,
        T11(p) => &mut p.base,
        T12(p) => &mut p.base.base,
        T13(p) => &mut p.base,
        T14(p) => &mut p.base.base,
        T15(p) => &mut p.base,
        T16(p) => &mut p.base,
        T18(p) => &mut p.base,
        T19(p) => &mut p.base,
        T23(p) => &mut p.base.base,
        T24(p) => &mut p.base,
        T1A(p) => &mut p.base.base,
        T1B(p) => &mut p.base.base,
        T1C(p) => &mut p.base.base.base,
        Hood(p) => &mut p.base.base,
        Gang(p) => &mut p.base.base,
        T1F(p) => &mut p.base.base.base.base,
        T20(p) => &mut p.base,
        T21(p) => &mut p.base,
        T22(p) => &mut p.base,
        _ => return None,
    })
}

/// The hood-base part (types 0x1A–0x1F), mutable.
pub fn hood_base_mut(d: &mut ObjData) -> Option<&mut HoodBase> {
    use ObjData::*;
    Some(match d {
        T1A(p) => &mut p.base,
        T1B(p) => &mut p.base,
        T1C(p) => &mut p.base.base,
        Hood(p) => &mut p.base,
        Gang(p) => &mut p.base,
        T1F(p) => &mut p.base.base.base,
        _ => return None,
    })
}

/// The 12 saved bytes of the civilian's `+0x64` (loader 0x5D20C0) → the flag word: bit 0, bit 1, bits 2–6, bits
/// 8–10, bit 11, bit 12, bits 13–15, bit 16, bit 17, bit 18, bit 19, bits 20–21 (bit 7 and bits 22+ are not
/// saved).
const FLAGS64: [(u32, u32); 12] =
    [(0, 1), (1, 1), (2, 5), (8, 3), (11, 1), (12, 1), (13, 3), (16, 1), (17, 1), (18, 1), (19, 1), (20, 2)];

pub fn flags64_from_saved(b: &[u8; 12]) -> u32 {
    FLAGS64.iter().zip(b).fold(0, |v, (&(at, n), &x)| v | ((u32::from(x) & ((1 << n) - 1)) << at))
}

pub fn flags64_to_saved(v: u32) -> [u8; 12] {
    let mut b = [0u8; 12];
    for (k, &(at, n)) in FLAGS64.iter().enumerate() {
        b[k] = ((v >> at) & ((1 << n) - 1)) as u8;
    }
    b
}

/// The order flag word back into the two saved bytes (inverse of `orders::OrderFlags::from_saved`).
pub fn order_flags_to_saved(v: u16) -> [u8; 2] {
    let bit = |from: u16, to: u16| (((v >> from) & 1) << to) as u8;
    let b0 = bit(4, 7) | bit(0, 6) | bit(1, 5) | bit(2, 4) | bit(5, 3) | bit(3, 2) | bit(6, 1) | bit(7, 0);
    let b1 = bit(8, 0) | bit(9, 1) | ((((v >> 10) & 0x1F) as u8) << 2) | bit(15, 7);
    [b0, b1]
}

fn pos_of(p: &formats::save::objects::Pos) -> Pos {
    Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 }
}

fn pos_to(p: Pos) -> formats::save::objects::Pos {
    formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 }
}

/// Offset of the pointer field a goal kind keeps in the save's references pass (0x562490): kinds 3, 5, 6, 10,
/// 11, 13 → `+8`; 12, 15 → `+0xC`.
pub fn goal_ref_offset(kind: u8) -> Option<usize> {
    match kind {
        3 | 5 | 6 | 10 | 11 | 13 => Some(8),
        12 | 15 => Some(0xC),
        _ => None,
    }
}

/// A saved route step (`0x562020`) as a goal record (fields at the offsets the loader writes them to).
pub fn goal_from_step(s: &Step) -> Goal {
    let mut g = Goal { b: [0; 0x28], sub: VecDeque::new() };
    goal_from_step_into(s, &mut g);
    g
}

/// `*g = goal_from_step(s)` reusing the allocations of `g`'s own list (run 63 a: the people tick loads thousands of
/// goals per tick; a tail goal's list was allocated on every load and freed again).
pub fn goal_from_step_into(s: &Step, g: &mut Goal) {
    // run 68 e: the bytes of `Goal::new(kind)` from a table (one copy; was a new goal built and the old one dropped
    // on every decoded goal); the goal's own list stays in place (cleared below unless a tail goal)
    g.b = goal_template(s.kind);
    g.b[4] = s.f_4;
    match &s.args {
        StepArgs::None => {}
        StepArgs::A { f_08, f_0a } => {
            g.set_i16(8, *f_08 as i16);
            g.b[0xA] = *f_0a;
        }
        StepArgs::B { f_08, f_09, f_10, f_11, pos } => {
            (g.b[8], g.b[9], g.b[0x10], g.b[0x11]) = (*f_08, *f_09, *f_10, *f_11);
            g.set_pos(0xA, pos_of(pos));
        }
        StepArgs::C { f_0c, f_0d, pos } => {
            (g.b[0xC], g.b[0xD]) = (*f_0c, *f_0d);
            g.set_pos(0xE, pos_of(pos));
        }
        StepArgs::D { f_08, f_09, f_0a } => (g.b[8], g.b[9], g.b[0xA]) = (*f_08, *f_09, *f_0a),
        StepArgs::E { f_0c, f_0d, f_0e } => (g.b[0xC], g.b[0xD], g.b[0xE]) = (*f_0c, *f_0d, *f_0e),
        StepArgs::F { bits_18, f_1c, pos, steps } => {
            let b = u32::from(*bits_18);
            g.set_u32(0x18, (b & 7) | ((b >> 3) & 7) << 3 | ((b >> 7) & 1) << 6);
            g.b[0x1C] = *f_1c;
            g.set_pos(0x10, pos_of(pos));
            let sub = &mut g.sub;
            // run 68 i: VecDeque::truncate / clear are calls even with nothing to drop (one per decoded goal)
            if sub.len() > steps.len() {
                sub.truncate(steps.len());
            }
            for (k, st) in steps.iter().enumerate() {
                match sub.get_mut(k) {
                    Some(q) => goal_from_step_into(st, q),
                    None => sub.push_back(goal_from_step(st)),
                }
            }
        }
        StepArgs::G { f_08, f_09 } => (g.b[8], g.b[9]) = (*f_08, *f_09),
        StepArgs::H { pos, f_0e, f_0f, f_10 } => {
            g.set_pos(8, pos_of(pos));
            (g.b[0xE], g.b[0xF], g.b[0x10]) = (*f_0e, *f_0f, *f_10);
        }
        StepArgs::I { f_0c, f_0d } => (g.b[0xC], g.b[0xD]) = (*f_0c, *f_0d),
        StepArgs::J { f_0c, f_0d, f_0e, f_16, pos } => {
            (g.b[0xC], g.b[0xD], g.b[0xE], g.b[0x16]) = (*f_0c, *f_0d, *f_0e, *f_16);
            g.set_pos(0x10, pos_of(pos));
        }
        StepArgs::K { f_0c, f_0d, f_0e, f_0f } => (g.b[0xC], g.b[0xD], g.b[0xE], g.b[0xF]) = (*f_0c, *f_0d, *f_0e, *f_0f),
        StepArgs::M { f_0c, f_0d, bits_a, f_0e, bits_b, bits_c, f_0f, bits_d } => {
            (g.b[0xC], g.b[0xD], g.b[0xE], g.b[0xF]) = (*f_0c, *f_0d, *f_0e, *f_0f);
            let mut fl = g.u32(0x10) & !0xC7FF_u32 & !0x3C00;
            fl |= (u32::from(*bits_a) & 0xF) << 10;
            fl |= (u32::from(*bits_b) & 1) << 9;
            let c = u32::from(*bits_c);
            fl |= ((c >> 3) & 0x1F) << 3 | ((c >> 1) & 1) << 1 | (c & 1);
            let d = u32::from(*bits_d);
            fl |= (d & 1) << 8 | ((d >> 1) & 3) << 14;
            g.set_u32(0x10, fl);
        }
    }
    // the list (empty unless a tail goal) keeps its old allocation
    if !matches!(s.args, StepArgs::F { .. }) && !g.sub.is_empty() {
        g.sub.clear();
    }
    if load_verify() {
        assert!(*g == goal_from_step_ref(s), "GX_PERSON_VERIFY: goal_from_step_into differs from the reference decoder ({s:?})");
    }
}

/// The decoder before run 68 e (`*g = Goal::new(kind)`, then the step's fields): `GX_PERSON_VERIFY=1` checks
/// [`goal_from_step_into`] against it.
fn goal_from_step_ref(s: &Step) -> Goal {
    let mut g = Goal { b: [0; 0x28], sub: VecDeque::new() };
    goal_from_step_ref_into(s, &mut g);
    g
}

fn goal_from_step_ref_into(s: &Step, g: &mut Goal) {
    let mut sub = std::mem::take(&mut g.sub);
    *g = Goal::new(s.kind);
    g.b[4] = s.f_4;
    match &s.args {
        StepArgs::None => {}
        StepArgs::A { f_08, f_0a } => {
            g.set_i16(8, *f_08 as i16);
            g.b[0xA] = *f_0a;
        }
        StepArgs::B { f_08, f_09, f_10, f_11, pos } => {
            (g.b[8], g.b[9], g.b[0x10], g.b[0x11]) = (*f_08, *f_09, *f_10, *f_11);
            g.set_pos(0xA, pos_of(pos));
        }
        StepArgs::C { f_0c, f_0d, pos } => {
            (g.b[0xC], g.b[0xD]) = (*f_0c, *f_0d);
            g.set_pos(0xE, pos_of(pos));
        }
        StepArgs::D { f_08, f_09, f_0a } => (g.b[8], g.b[9], g.b[0xA]) = (*f_08, *f_09, *f_0a),
        StepArgs::E { f_0c, f_0d, f_0e } => (g.b[0xC], g.b[0xD], g.b[0xE]) = (*f_0c, *f_0d, *f_0e),
        StepArgs::F { bits_18, f_1c, pos, steps } => {
            let b = u32::from(*bits_18);
            g.set_u32(0x18, (b & 7) | ((b >> 3) & 7) << 3 | ((b >> 7) & 1) << 6);
            g.b[0x1C] = *f_1c;
            g.set_pos(0x10, pos_of(pos));
            sub.truncate(steps.len());
            for (k, st) in steps.iter().enumerate() {
                match sub.get_mut(k) {
                    Some(q) => goal_from_step_ref_into(st, q),
                    None => sub.push_back(goal_from_step_ref(st)),
                }
            }
        }
        StepArgs::G { f_08, f_09 } => (g.b[8], g.b[9]) = (*f_08, *f_09),
        StepArgs::H { pos, f_0e, f_0f, f_10 } => {
            g.set_pos(8, pos_of(pos));
            (g.b[0xE], g.b[0xF], g.b[0x10]) = (*f_0e, *f_0f, *f_10);
        }
        StepArgs::I { f_0c, f_0d } => (g.b[0xC], g.b[0xD]) = (*f_0c, *f_0d),
        StepArgs::J { f_0c, f_0d, f_0e, f_16, pos } => {
            (g.b[0xC], g.b[0xD], g.b[0xE], g.b[0x16]) = (*f_0c, *f_0d, *f_0e, *f_16);
            g.set_pos(0x10, pos_of(pos));
        }
        StepArgs::K { f_0c, f_0d, f_0e, f_0f } => (g.b[0xC], g.b[0xD], g.b[0xE], g.b[0xF]) = (*f_0c, *f_0d, *f_0e, *f_0f),
        StepArgs::M { f_0c, f_0d, bits_a, f_0e, bits_b, bits_c, f_0f, bits_d } => {
            (g.b[0xC], g.b[0xD], g.b[0xE], g.b[0xF]) = (*f_0c, *f_0d, *f_0e, *f_0f);
            let mut fl = g.u32(0x10) & !0xC7FF_u32 & !0x3C00;
            fl |= (u32::from(*bits_a) & 0xF) << 10;
            fl |= (u32::from(*bits_b) & 1) << 9;
            let c = u32::from(*bits_c);
            fl |= ((c >> 3) & 0x1F) << 3 | ((c >> 1) & 1) << 1 | (c & 1);
            let d = u32::from(*bits_d);
            fl |= (d & 1) << 8 | ((d >> 1) & 3) << 14;
            g.set_u32(0x10, fl);
        }
    }
    // the list (empty unless a tail goal; Goal::new left it empty) with the old allocation
    if !matches!(s.args, StepArgs::F { .. }) {
        sub.clear();
    }
    g.sub = sub;
}


/// `Goal::new(kind).b` for every kind (run 68 e; built once).
fn goal_template(kind: u8) -> [u8; 0x28] {
    static T: std::sync::OnceLock<Box<[[u8; 0x28]; 256]>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = Box::new([[0u8; 0x28]; 256]);
        for (k, b) in t.iter_mut().enumerate() {
            *b = Goal::new(k as u8).b;
        }
        t
    })[usize::from(kind)]
}

/// `GX_PERSON_VERIFY=1` (read once): [`Person::load_into`] also loads the person into a new [`Person`] and
/// [`step_eq_goal`] also builds the step, and both panic when the fast path differs (run 63 a).
fn load_verify() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_PERSON_VERIFY").is_ok_and(|v| v != "0" && !v.is_empty()))
}

/// `step_from_goal(g) == *s` without building the step's own list (run 63 a: [`Person::store`] compares every goal
/// with its saved step; a tail goal's step allocated its list for the compare).
pub fn step_eq_goal(s: &Step, g: &Goal) -> bool {
    let eq = step_eq_goal_fast(s, g);
    if load_verify() {
        assert_eq!(eq, step_from_goal(g) == *s, "GX_PERSON_VERIFY: step_eq_goal differs from step_from_goal ==");
    }
    eq
}

fn step_eq_goal_fast(s: &Step, g: &Goal) -> bool {
    // run 68 e: every kind compared field by field (was `step_from_goal(g) == *s` for all kinds but 6: a Step built
    // and dropped per compared goal); the fields of step_from_goal's arms (Step's derived PartialEq: kind, args, f_4)
    let k = g.kind();
    if s.kind != k || s.f_4 != g.b[4] {
        return false;
    }
    let b = &g.b;
    let p = |o: usize| pos_to(g.pos(o));
    match (k, &s.args) {
        (1 | 0x0C | 0x0F, StepArgs::A { f_08, f_0a }) => *f_08 == g.i16(8) as u16 && *f_0a == b[0xA],
        (2, StepArgs::B { f_08, f_09, f_10, f_11, pos }) => {
            (*f_08, *f_09, *f_10, *f_11) == (b[8], b[9], b[0x10], b[0x11]) && *pos == p(0xA)
        }
        (3, StepArgs::C { f_0c, f_0d, pos }) => (*f_0c, *f_0d) == (b[0xC], b[0xD]) && *pos == p(0xE),
        (4 | 0x0E, StepArgs::D { f_08, f_09, f_0a }) => (*f_08, *f_09, *f_0a) == (b[8], b[9], b[0xA]),
        (5, StepArgs::E { f_0c, f_0d, f_0e }) => (*f_0c, *f_0d, *f_0e) == (b[0xC], b[0xD], b[0xE]),
        (6, StepArgs::F { bits_18, f_1c, pos, steps }) => {
            let v = g.u32(0x18);
            *bits_18 == ((v & 7) | ((v >> 3) & 7) << 3 | ((v >> 6) & 1) << 7) as u8
                && *f_1c == b[0x1C]
                && *pos == p(0x10)
                && steps.len() == g.sub.len()
                && steps.iter().zip(&g.sub).all(|(s, q)| step_eq_goal_fast(s, q))
        }
        (7, StepArgs::G { f_08, f_09 }) => (*f_08, *f_09) == (b[8], b[9]),
        (8, StepArgs::H { pos, f_0e, f_0f, f_10 }) => (*f_0e, *f_0f, *f_10) == (b[0xE], b[0xF], b[0x10]) && *pos == p(8),
        (9, StepArgs::I { f_0c, f_0d }) => (*f_0c, *f_0d) == (b[0xC], b[0xD]),
        (10, StepArgs::J { f_0c, f_0d, f_0e, f_16, pos }) => {
            (*f_0c, *f_0d, *f_0e, *f_16) == (b[0xC], b[0xD], b[0xE], b[0x16]) && *pos == p(0x10)
        }
        (0x0B, StepArgs::K { f_0c, f_0d, f_0e, f_0f }) => (*f_0c, *f_0d, *f_0e, *f_0f) == (b[0xC], b[0xD], b[0xE], b[0xF]),
        (0x0D, StepArgs::M { f_0c, f_0d, bits_a, f_0e, bits_b, bits_c, f_0f, bits_d }) => {
            let fl = g.u32(0x10);
            (*f_0c, *f_0d, *f_0e, *f_0f) == (b[0xC], b[0xD], b[0xE], b[0xF])
                && *bits_a == ((fl >> 10) & 0xF) as u8
                && *bits_b == ((fl >> 9) & 1) as u8
                && *bits_c == ((fl & 0xF8) | ((fl >> 1) & 1) << 2 | ((fl >> 1) & 1) << 1 | (fl & 1)) as u8
                && *bits_d == ((fl >> 8) & 1 | ((fl >> 14) & 3) << 1) as u8
        }
        (0 | 0x10..=0xFF, StepArgs::None) => true,
        _ => false,
    }
}

/// The inverse of [`goal_from_step`] (only the saved fields).
pub fn step_from_goal(g: &Goal) -> Step {
    let p = |o| pos_to(g.pos(o));
    let args = match g.kind() {
        1 | 0x0C | 0x0F => StepArgs::A { f_08: g.i16(8) as u16, f_0a: g.b[0xA] },
        2 => StepArgs::B { f_08: g.b[8], f_09: g.b[9], f_10: g.b[0x10], f_11: g.b[0x11], pos: p(0xA) },
        3 => StepArgs::C { f_0c: g.b[0xC], f_0d: g.b[0xD], pos: p(0xE) },
        4 | 0x0E => StepArgs::D { f_08: g.b[8], f_09: g.b[9], f_0a: g.b[0xA] },
        5 => StepArgs::E { f_0c: g.b[0xC], f_0d: g.b[0xD], f_0e: g.b[0xE] },
        6 => {
            let v = g.u32(0x18);
            StepArgs::F {
                bits_18: ((v & 7) | ((v >> 3) & 7) << 3 | ((v >> 6) & 1) << 7) as u8,
                f_1c: g.b[0x1C],
                pos: p(0x10),
                steps: g.sub.iter().map(step_from_goal).collect(),
            }
        }
        7 => StepArgs::G { f_08: g.b[8], f_09: g.b[9] },
        8 => StepArgs::H { pos: p(8), f_0e: g.b[0xE], f_0f: g.b[0xF], f_10: g.b[0x10] },
        9 => StepArgs::I { f_0c: g.b[0xC], f_0d: g.b[0xD] },
        10 => StepArgs::J { f_0c: g.b[0xC], f_0d: g.b[0xD], f_0e: g.b[0xE], f_16: g.b[0x16], pos: p(0x10) },
        0x0B => StepArgs::K { f_0c: g.b[0xC], f_0d: g.b[0xD], f_0e: g.b[0xE], f_0f: g.b[0xF] },
        0x0D => {
            let fl = g.u32(0x10);
            StepArgs::M {
                f_0c: g.b[0xC],
                f_0d: g.b[0xD],
                bits_a: ((fl >> 10) & 0xF) as u8,
                f_0e: g.b[0xE],
                bits_b: ((fl >> 9) & 1) as u8,
                bits_c: ((fl & 0xF8) | ((fl >> 1) & 1) << 2 | ((fl >> 1) & 1) << 1 | (fl & 1)) as u8,
                f_0f: g.b[0xF],
                bits_d: ((fl >> 8) & 1 | ((fl >> 14) & 3) << 1) as u8,
            }
        }
        _ => StepArgs::None,
    };
    Step { kind: g.kind(), args, f_4: g.b[4] }
}

/// Handle of an object in goal pointer fields (`0` = none).
pub fn handle(id: ObjId) -> u32 {
    id.0 + 1
}

pub fn obj_of(h: u32) -> Option<ObjId> {
    (h != 0).then(|| ObjId(h - 1))
}

/// A person's tick state: the fields of the person object and its current order (`+0x54`) with its goals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: ObjId,
    pub body: Body,
    /// The order head (`None`: no order object).
    pub order: Option<RouteHead>,
    pub goals: GoalQueue,
}

/// The order's flag word `+0x0C` (saved as two bytes).
pub fn order_flags(h: &RouteHead) -> u16 {
    crate::orders::OrderFlags::from_saved(h.bits_0c).0
}

pub fn set_order_flags(h: &mut RouteHead, v: u16) {
    h.bits_0c = order_flags_to_saved(v);
}

/// A new order object (`Order_ctor` 0x568670 / head 0x566900(0, 1)): type 0, flags 0, `+0x24` = 0x10, `+0x48` =
/// 0xD, positions off the map, the next order id (global 0x79D59C, incremented).
pub fn new_order(next_id: &mut i16) -> RouteHead {
    let id = *next_id;
    *next_id = next_id.wrapping_add(1);
    let none = pos_to(crate::path::NONE);
    let grid = || formats::save::objects::BitGrid { w: 0, h: 0, data: vec![].into() };
    RouteHead {
        bits_0c: [0, 0],
        f_04: id,
        f_06: id,
        g_79d59c: *next_id,
        f_08: 0,
        f_10: 0,
        f_11: 0,
        f_20: formats::save::objects::Wide(0),
        f_24: 0x10,
        f_49: 0,
        f_48: 0xD,
        f_12: 0,
        grid_28: grid(),
        grid_38: grid(),
        pos_14: none.clone(),
        pos_4a: none,
    }
}

/// The `+0x24` bit-field of a person copy: `Actor_copy` 0x5A18C0 copies the masks 0x3f, 0xc0, 0x700, 0x800,
/// 0x7000, 0x8000, 0xf0000, 0x7000000 and 0x38000000 (the life state); the tipped flags (bits 20-23) and the
/// age bits (30-31) keep the constructor's values (0 in a new person). The port's copies clone the whole field,
/// so a copy of a person who had tipped the police / aged in list `+0x24` differed in saved actor bit byte 2 / 3
/// (a shipped save's eighth week: `objects.chunk10.t21.type11[#9867]`, original 0 port 1).
pub fn actor_copy_bits_24(bits: &mut [u8]) {
    // the bits in the *saved* actor bit bytes: byte 8 bit g = `+0x24` bit 20+g (tipped flags), byte 9 bits 0-1 =
    // `+0x24` bits 30-31 (age); every other saved byte field is copied by 0x5A18C0
    if let Some(b) = bits.get_mut(8) {
        *b &= 0xF0;
    }
    if let Some(b) = bits.get_mut(9) {
        *b &= 0xFC;
    }
}

impl Person {
    /// Reads a person (any class with a civilian part).
    pub fn load(w: &World, id: ObjId) -> Option<Person> {
        let mut order = None;
        let mut goals = VecDeque::new();
        let body = Self::load_parts(w, id, &mut order, &mut goals)?;
        Some(Person { id, body, order, goals })
    }

    /// [`Person::load`] into `p` (run 61 b): the same person, reusing the allocations of `p`'s goal list and order
    /// head (the people tick loads thousands of people per tick). False (and `p` unspecified) for no person.
    pub fn load_into(w: &World, id: ObjId, p: &mut Person) -> bool {
        let Some(body) = Self::load_parts(w, id, &mut p.order, &mut p.goals) else { return false };
        p.id = id;
        p.body = body;
        if load_verify() {
            // the goals written over another person's goals (run 63 a) against a load into a new person
            assert!(Person::load(w, id).as_ref() == Some(&*p), "GX_PERSON_VERIFY: load_into differs from Person::load ({id:?})");
        }
        true
    }

/// The body; `order` and `goals` overwritten with the person's order head and goals.
    fn load_parts(w: &World, id: ObjId, order: &mut Option<RouteHead>, goals: &mut GoalQueue) -> Option<Body> {
        let o = w.obj(id);
        let c = o.data.civilian()?;
        let a = &c.base.base;
        let e = &a.base;
        let hb = o.data.hood_base();
        let body = Body {
            me: handle(id),
            class: e.kind,
            pos: pos_of(&e.pos),
            dir: e.f_0e,
            frame: e.f_0f,
            dir2: e.f_10,
            action: e.f_11,
            life: a.bits_24b,
            id: a.game_id,
            counter: a.tick_counter,
            body: c.base.f_58,
            anim: c.base.anim,
            seen: c.seen_by_gang.bytes(),
            flags: flags64_from_saved(&c.bits_64),
            tile_kind: c.street_kind,
            variant: c.f_60,
            f_84: hb.map_or(0, |h| h.flags),
            // +0xC5 (shot / throw counter) is not saved and nothing reads it back; it was loaded from the weapon
            // +0xC4 here before (and written back over the weapon).
            f_c5: 0,
        };
        match &c.base.route {
            None => {
                if !goals.is_empty() {
                    goals.clear();
                }
                *order = None
            }
            Some(r) => {
                match w.objects.live().get(id.index(), w.objects.version(id.index())) {
                    // run 73 d: the resident's goals in their tick form (his steps and goal links may be older)
                    Some(live) => {
                        goals_assign(goals, live);
                        if load_verify() {
                            w.objects.live().verify(id, o);
                        }
                    }
                    None => decode_goals(o, r, goals),
                }
                match order {
                    Some(h) => head_assign(h, &r.head),
                    None => *order = Some(r.head.clone()),
                }
            }
        }
        Some(body)
    }
}

/// The goals of the route `r` of object `o` (its steps and goal links), written over `goals`.
fn decode_goals(o: &crate::world::Object, r: &Route, goals: &mut GoalQueue) {
    if r.steps.first().is_some_and(|s| s.kind == POISON_KIND) {
        poisoned("Person::load");
    }
    // run 63 a: the goals written over the list's old goals (their own lists keep their allocations)
    // run 68 i: popped (inline), not truncated (an out-of-line call per load)
    while goals.len() > r.steps.len() {
        goals.pop_back();
    }
    for (k, s) in r.steps.iter().enumerate() {
        match goals.get_mut(k) {
            Some(g) => goal_from_step_into(s, g),
            None => goals.push_back(goal_from_step(s)),
        }
    }
    // run 62 b: one pass over the links (was one per field): the three kinds write disjoint fields (a
    // goal's reference `+8` / `+0xC` of kinds 3, 5, 6, 10–13, 15; the burn counter `+0xE` of kind 9; the
    // references of a tail goal's own list), and each keeps its links' order
    for l in &o.links {
        match l.field {
            "route.step" if l.at[0] == 0 => {
                if let (Some(g), Some(t)) = (goals.get_mut(l.at[1] as usize), l.target.obj()) {
                    if let Some(off) = goal_ref_offset(g.kind()) {
                        g.set_u32(off, handle(t));
                    }
                }
            }
            // run 35 B: the fire goal's (kind 9) burn counter `+0xE` is not saved (StepArgs I keeps
            // `+0xC` / `+0xD`) but lives on between ticks: kept as a self link "route.e" [goal, value, 0]
            "route.e" => {
                if let Some(g) = goals.get_mut(l.at[0] as usize).filter(|g| g.kind() == 9) {
                    g.b[0xE] = l.at[1] as u8;
                }
            }
            // run 34 AE: the object references of a tail goal's own list (`+0xC`) live on between ticks
            "route.sub" if l.at[0] == 0 => {
                let g = goals.get_mut(l.at[1] as usize).and_then(|g| g.sub.get_mut(l.at[2] as usize));
                if let (Some(g), Some(t)) = (g, l.target.obj()) {
                    if let Some(off) = goal_ref_offset(g.kind()) {
                        g.set_u32(off, handle(t));
                    }
                }
            }
            _ => {}
        }
    }
}

impl Person {
    /// Writes the person back (position, facing, frame, action, counters, flags, order, goals and the goals'
    /// object references).
    pub fn store(&self, w: &mut World) {
        // run 67 b: the tile sync at the end is skipped when the object was in place before and this write keeps
        // what the sync reads ([`World::sync_tile_kept`])
        let clean = w.sync_clean(self.id);
        // run 73 d: a resident with an order keeps his goals in the live table (his steps and links written later)
        let live = self.order.is_some() && live_on() && live_eligible(w.obj(self.id));
        w.tile_people.dirty.mark_obj(self.id);
        let kept = if live {
            let (o, table) = w.objects.at_mut_live(self.id);
            let kept = self.store_body(o);
            table.set(self.id.index(), &self.goals);
            table.stats.live_stores += 1;
            if live_poison() {
                poison_goals(o, self.goals.len());
            }
            w.objects.live_set_ver(self.id.index());
            kept
        } else {
            let o = w.objects.at_mut(self.id);
            let kept = self.store_body(o);
            write_goals(o, self.id, &self.goals);
            w.objects.live_stats_mut().other_stores += 1;
            kept
        };
        w.sync_tile_kept(self.id, clean && kept);
    }

    /// The body and the order head of [`Person::store`] written into `o` (the goals: [`write_goals`] or the live
    /// table); true when the position and life state stayed.
    fn store_body(&self, o: &mut crate::world::Object) -> bool {
        let mut kept = true;
        let b = &self.body;
        if let Some(c) = civ_mut(&mut o.data) {
            let e = &mut c.base.base.base;
            kept = e.pos.x == b.pos.x && e.pos.y == b.pos.y;
            e.pos = pos_to(b.pos);
            (e.f_0e, e.f_0f, e.f_10, e.f_11) = (b.dir, b.frame, b.dir2, b.action);
            let a = &mut c.base.base;
            kept &= a.bits_24b == b.life;
            a.bits_24b = b.life;
            a.tick_counter = b.counter;
            c.base.f_58 = b.body;
            c.base.anim = b.anim;
            c.seen_by_gang = crate::gang_slots::GangBytes(b.seen);
            c.bits_64 = flags64_to_saved(b.flags);
            c.street_kind = b.tile_kind;
            // run 58 d: written in place, only what changed (the same value as a new route, without its allocations)
            match (&mut c.base.route, &self.order) {
                (Some(r), Some(h)) => {
                    if !head_eq(&r.head, h) {
                        head_assign(&mut r.head, h);
                    }
                    // the steps: [`write_goals`] (now or when the live entry is written)
                }
                (r, h) => *r = h.as_ref().map(|h| Route { head: h.clone(), steps: self.goals.iter().map(step_from_goal).collect() }),
            }
        }
        if let Some(h) = hood_base_mut(&mut o.data) {
            h.flags = b.f_84;
        }
        let _ = Lookup::ById;
        kept
    }

    pub fn has_order(&self) -> bool {
        self.order.is_some()
    }
}

/// The goal part of [`Person::store`] (run 73 d: also the write of a live entry): the route steps (when the object has
/// a route; written only when they differ) and the goal links (the other links in their order, then the goal links of
/// [`goal_links`]; one pass: run 49 g, the people store was a third of a tick; run 58 d: left alone when they are that
/// already).
/// True when it changed the steps or the links (run 73 f: the flush counter).
pub(crate) fn write_goals(o: &mut crate::world::Object, id: ObjId, goals: &GoalQueue) -> bool {
    let mut changed = false;
    if let Some(r) = civ_mut(&mut o.data).and_then(|c| c.base.route.as_mut()) {
        let same = r.steps.len() == goals.len() && r.steps.iter().zip(goals).all(|(s, g)| step_eq_goal(s, g));
        if !same {
            r.steps.clear();
            r.steps.extend(goals.iter().map(step_from_goal));
            changed = true;
        }
    }
    let first = o.links.iter().position(is_goal_link).unwrap_or(o.links.len());
    let tail = &o.links[first..];
    if !goal_links_eq(id, goals, tail) {
        o.links.retain(|l| !is_goal_link(l));
        o.links.extend(goal_links(id, goals));
        changed = true;
    }
    changed
}

/// Run 73 f: the kind of the poisoned steps ([`poison_goals`]); no saved route has it.
const POISON_KIND: u8 = 0xEE;

/// `GX_LIVE_POISON=1` (run 73 f): every store into the live table also replaces the person's route steps by steps of
/// kind [`POISON_KIND`] (one more than he had) and removes his goal links, so a reader of a live person's steps /
/// goal links through `&World` that does not take the entry sees garbage (a decode of a poisoned step panics; any
/// other read diverges from the goldens). The flush ([`write_goals`]) writes over it.
fn live_poison() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_LIVE_POISON").is_ok_and(|v| v == "1"))
}

/// Run 74 c: `n` = one more than his goals, not than his steps: the steps are already poisoned when no flush came
/// between two stores, and `steps.len() + 1` grew them by one per store (run54_scen_ticks: 30 min instead of 19 s).
fn poison_goals(o: &mut crate::world::Object, goals: usize) {
    if let Some(r) = civ_mut(&mut o.data).and_then(|c| c.base.route.as_mut()) {
        let n = goals + 1;
        r.steps.clear();
        r.steps.resize(n, Step { kind: POISON_KIND, args: StepArgs::None, f_4: POISON_KIND });
    }
    o.links.retain(|l| !is_goal_link(l));
}

/// Run 73 f: a poisoned step read as a goal ([`live_poison`]).
#[cold]
fn poisoned(what: &str) -> ! {
    panic!("GX_LIVE_POISON: {what} read the poisoned route steps of a live person (take the live entry or flush)")
}

fn is_goal_link(l: &Link) -> bool {
    ((l.field == "route.step" || l.field == "route.sub") && l.at[0] == 0) || l.field == "route.e"
}

/// The head goal of person `id` as another person sees it: its kind, its object `+8` (kinds with the reference at
/// `+8`, else 0) and its word `+0x10` (`None`: no route or no goal). Run 73 d: from the live entry when it holds.
pub fn head_goal(w: &World, id: ObjId) -> Option<(u8, u32, u32)> {
    let o = w.obj(id);
    let r = o.data.civilian()?.base.route.as_ref()?;
    if let Some(goals) = w.objects.live().get(id.index(), w.objects.version(id.index())) {
        let g = goals.front()?;
        return Some((g.kind(), if goal_ref_offset(g.kind()) == Some(8) { g.u32(8) } else { 0 }, g.u32(0x10)));
    }
    r.steps.first().map(|s| {
        if s.kind == POISON_KIND {
            poisoned("head_goal");
        }
        let g = goal_from_step(s);
        let t = o.links.iter().find(|l| l.field == "route.step" && l.at == [0, 0, 0]).and_then(|l| l.target.obj()).map_or(0, handle);
        (g.kind(), if goal_ref_offset(g.kind()) == Some(8) { t } else { 0 }, g.u32(0x10))
    })
}

/// The kind of person `id`'s head goal and, for a goal with its own list (kind 6), the kind of that list's first goal
/// (`None`: no route or no goal). Run 73 f: from the live entry when it holds (the street drawing's order marker).
pub fn head_kinds(w: &World, id: ObjId) -> Option<(u8, Option<u8>)> {
    let r = w.obj(id).data.civilian()?.base.route.as_ref()?;
    if let Some(goals) = w.objects.live().get(id.index(), w.objects.version(id.index())) {
        let g = goals.front()?;
        return Some((g.kind(), g.sub.front().map(|q| q.kind())));
    }
    let s = r.steps.first()?;
    if s.kind == POISON_KIND {
        poisoned("head_kinds");
    }
    Some((s.kind, if let StepArgs::F { steps, .. } = &s.args { steps.first().map(|h| h.kind) } else { None }))
}

/// `GX_LIVE=0` turns the live table off (run 73 d; on by default).
fn live_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("GX_LIVE").map_or(true, |v| v != "0"))
}

/// The people whose goals [`Person::store`] keeps in the live table: run 73 d the residents (classes 0x10, 0x15,
/// 0x16, 0x20 without a gang part) with an order; run 73 f (step 2) every person with an order.
fn live_eligible(o: &crate::world::Object) -> bool {
    o.data.civilian().is_some_and(|c| c.base.route.is_some())
}

/// `goals` = `src` reusing the allocations of `goals` (and of its goals' own lists).
fn goals_assign(goals: &mut GoalQueue, src: &GoalQueue) {
    while goals.len() > src.len() {
        goals.pop_back();
    }
    let n = goals.len();
    // run 76 h: both lists in one piece (the usual case): the common part as two slices (was `get_mut(k)` per goal)
    let (s0, s1) = src.as_slices();
    let (d0, d1) = goals.as_mut_slices();
    if d1.is_empty() && s1.is_empty() {
        for (g, s) in d0.iter_mut().zip(s0) {
            goal_assign(g, s);
        }
    } else {
        for (g, s) in goals.iter_mut().zip(src.iter()) {
            goal_assign(g, s);
        }
    }
    for s in src.iter().skip(n) {
        goals.push_back(s.clone());
    }
}

/// `*g = s.clone()` reusing the allocation of `g`'s own list.
#[inline]
fn goal_assign(g: &mut Goal, s: &Goal) {
    g.b = s.b;
    if s.sub.is_empty() {
        if !g.sub.is_empty() {
            g.sub.clear();
        }
    } else {
        goals_assign(&mut g.sub, &s.sub);
    }
}

/// `a == b` (run 76 h: both lists in one piece, the usual case, compared as two slices).
#[inline]
fn goals_eq(a: &GoalQueue, b: &GoalQueue) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let ((a0, a1), (b0, b1)) = (a.as_slices(), b.as_slices());
    if a1.is_empty() && b1.is_empty() {
        a0 == b0
    } else {
        a == b
    }
}

/// A goal as a store and the next load give it back: `goal_from_step(step_from_goal(g))` plus what the goal links
/// keep (the object `+8` / `+0xC` when set, a fire goal's counter `+0xE` when set, the objects of its own list).
fn canon_goal(g: &mut Goal) {
    let r = goal_ref_offset(g.kind()).map(|off| g.u32(off));
    let e = (g.kind() == 9).then(|| g.b[0xE]);
    let subs: Vec<Option<u32>> = g.sub.iter().map(|q| goal_ref_offset(q.kind()).map(|off| q.u32(off))).collect();
    let s = step_from_goal(g);
    goal_from_step_into(&s, g);
    if let (Some(off), Some(v)) = (goal_ref_offset(g.kind()), r) {
        if v != 0 {
            g.set_u32(off, v);
        }
    }
    if let Some(e) = e.filter(|&e| e != 0) {
        g.b[0xE] = e;
    }
    for (q, v) in g.sub.iter_mut().zip(subs) {
        if let (Some(off), Some(v)) = (goal_ref_offset(q.kind()), v) {
            if v != 0 {
                q.set_u32(off, v);
            }
        }
    }
}

/// Run 73 d: one resident's live entry.
#[derive(Clone, Default)]
pub struct LiveSlot {
    /// The object's version when the entry was written ([`crate::world::ObjectStore::version`]; 0 = none).
    ver: u64,
    /// Newer than the object's route steps and goal links.
    dirty: bool,
    /// The goals as the next load gives them (canonical: [`canon_goal`]).
    goals: GoalQueue,
}

/// Run 73 d: per object index, the goals of the residents in their tick form (inside [`crate::world::ObjectStore`]).
/// [`Person::store`] of a resident with an order writes his body and order head into the object as before but his
/// goals only here (dirty: the route steps and goal links are older); the next [`Person::load`] takes them from here
/// while the object's version is the one the store left. Every other write to the object (`ObjectStore::at_mut` and
/// every other write path) writes a dirty entry into the object's steps and links first ([`write_goals`], what the old
/// per-tick store did), and so do a clone, a world compare / Debug and `ObjectStore::flush_all` (the save, the week).
/// Readers of a resident's steps / goal links through `&World` must take the entry ([`LiveTable::get`]) or flush.
#[derive(Clone, Default)]
pub struct LiveTable {
    slots: Vec<LiveSlot>,
    /// Number of dirty slots.
    dirty: usize,
    /// Run 73 f: counters (`GX_LIVE_STATS=1` prints them after `--bench-week`).
    pub(crate) stats: LiveStats,
}

/// Run 73 f: how the live table was used (plain counters; a clone of the objects starts at 0).
#[derive(Clone, Copy, Default, Debug)]
pub struct LiveStats {
    /// Stores into the live table ([`Person::store`] of an eligible person).
    pub live_stores: u64,
    /// Other stores of a person (not eligible, or no order): steps and links written at once.
    pub other_stores: u64,
    /// Dirty entries written into their object because a write path took the object (`ObjectStore::at_mut` ...).
    pub flush_one: u64,
    /// ... of them, the ones whose steps or goal links really changed.
    pub flush_one_changed: u64,
    /// Dirty entries written by `ObjectStore::flush_all` (the week, saves, `all_mut`).
    pub flush_all: u64,
    /// ... of them, the ones whose steps or goal links really changed.
    pub flush_all_changed: u64,
}

impl LiveTable {
    /// The goals of object index `i` when its entry was written at version `ver`.
    #[inline]
    pub fn get(&self, i: usize, ver: u64) -> Option<&GoalQueue> {
        self.slots.get(i).filter(|s| s.ver == ver && ver != 0).map(|s| &s.goals)
    }

    #[inline]
    pub(crate) fn is_dirty(&self, i: usize) -> bool {
        self.dirty != 0 && self.slots.get(i).is_some_and(|s| s.dirty)
    }

    pub(crate) fn any_dirty(&self) -> bool {
        self.dirty != 0
    }

    /// Entry `i` = `goals` (made canonical), dirty; its version is set by [`LiveTable::set_ver`].
    fn set(&mut self, i: usize, goals: &GoalQueue) {
        if i >= self.slots.len() {
            self.slots.resize_with(i + 1, LiveSlot::default);
        }
        let s = &mut self.slots[i];
        // the loaded goals unchanged (the usual case): canonical already
        if !goals_eq(&s.goals, goals) {
            goals_assign(&mut s.goals, goals);
            s.goals.iter_mut().for_each(canon_goal);
        }
        if !s.dirty {
            s.dirty = true;
            self.dirty += 1;
        }
    }

    pub(crate) fn set_ver(&mut self, i: usize, ver: u64) {
        if let Some(s) = self.slots.get_mut(i) {
            s.ver = ver;
        }
    }

    /// The dirty entry `i` written into `v[i]` (its steps and goal links).
    pub(crate) fn flush_one(&mut self, i: usize, v: &mut [crate::world::Object]) {
        let Some(s) = self.slots.get_mut(i).filter(|s| s.dirty) else { return };
        s.dirty = false;
        self.dirty -= 1;
        self.stats.flush_one += 1;
        if let Some(o) = v.get_mut(i) {
            if write_goals(o, ObjId(i as u32), &s.goals) {
                self.stats.flush_one_changed += 1;
            }
        }
    }

    /// Every dirty entry written into `v` (the objects of this table) and marked clean (`ObjectStore::flush_all`).
    pub(crate) fn flush_all(&mut self, v: &mut [crate::world::Object]) {
        if self.dirty == 0 {
            return;
        }
        for (i, s) in self.slots.iter_mut().enumerate() {
            if s.dirty {
                s.dirty = false;
                self.stats.flush_all += 1;
                if let Some(o) = v.get_mut(i) {
                    if write_goals(o, ObjId(i as u32), &s.goals) {
                        self.stats.flush_all_changed += 1;
                    }
                }
            }
        }
        self.dirty = 0;
    }

    /// Every dirty entry written into `v` (the entries stay dirty: `v` may be a copy).
    pub(crate) fn flush_into(&self, v: &mut [crate::world::Object]) {
        if self.dirty == 0 {
            return;
        }
        for (i, s) in self.slots.iter().enumerate() {
            if s.dirty {
                if let Some(o) = v.get_mut(i) {
                    write_goals(o, ObjId(i as u32), &s.goals);
                }
            }
        }
    }

    /// `GX_PERSON_VERIFY=1`: the valid entry of `id` against a load of the object with the entry written into it.
    fn verify(&self, id: ObjId, o: &crate::world::Object) {
        let Some(s) = self.slots.get(id.index()) else { return };
        let mut t = o.clone();
        write_goals(&mut t, id, &s.goals);
        let r = t.data.civilian().and_then(|c| c.base.route.as_ref()).expect("GX_PERSON_VERIFY: a live entry without a route");
        let mut goals = VecDeque::new();
        decode_goals(&t, r, &mut goals);
        assert!(goals == s.goals, "GX_PERSON_VERIFY: the live goals of {id:?} differ from a store and load of them");
    }
}

impl std::fmt::Debug for LiveTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LiveTable({} dirty)", self.dirty)
    }
}

/// `*dst = src.clone()` reusing the allocations of `dst`'s grids (run 61 b; the derived `clone_from` does not).
fn head_assign(dst: &mut RouteHead, src: &RouteHead) {
    let RouteHead { bits_0c, f_04, f_06, g_79d59c, f_08, f_10, f_11, f_20, f_24, f_49, f_48, f_12, grid_28, grid_38, pos_14, pos_4a } = src;
    dst.bits_0c = *bits_0c;
    dst.f_04 = *f_04;
    dst.f_06 = *f_06;
    dst.g_79d59c = *g_79d59c;
    dst.f_08 = *f_08;
    dst.f_10 = *f_10;
    dst.f_11 = *f_11;
    dst.f_20.clone_from(f_20);
    dst.f_24 = *f_24;
    dst.f_49 = *f_49;
    dst.f_48 = *f_48;
    dst.f_12 = *f_12;
    for (d, s) in [(&mut dst.grid_28, grid_28), (&mut dst.grid_38, grid_38)] {
        d.w = s.w;
        d.h = s.h;
        // run 68 i: no memcpy call for two empty grids
        if !(d.data.is_empty() && s.data.is_empty()) {
            d.data.clone_from(&s.data);
        }
    }
    dst.pos_14.clone_from(pos_14);
    dst.pos_4a.clone_from(pos_4a);
}

/// `a == b` for two order heads, inline and field by field (run 68 i: the store compares the saved head with the
/// ticked one on every store, equal in 99 %; the derived `==` was a call plus a `memcmp` call per grid, also for
/// empty grids). `GX_PERSON_VERIFY=1` checks it against the derived `==`.
#[inline]
fn head_eq(a: &RouteHead, b: &RouteHead) -> bool {
    let grid = |x: &formats::save::objects::BitGrid, y: &formats::save::objects::BitGrid| {
        x.w == y.w && x.h == y.h && x.data.len() == y.data.len() && (x.data.is_empty() || x.data == y.data)
    };
    let pos = |x: &formats::save::objects::Pos, y: &formats::save::objects::Pos| (x.x, x.y, x.f_4, x.f_5) == (y.x, y.y, y.f_4, y.f_5);
    // every field (a new field of RouteHead breaks the build here)
    let RouteHead { bits_0c: _, f_04: _, f_06: _, g_79d59c: _, f_08: _, f_10: _, f_11: _, f_20: _, f_24: _, f_49: _, f_48: _, f_12: _, grid_28: _, grid_38: _, pos_14: _, pos_4a: _ } = a;
    let eq = a.bits_0c == b.bits_0c
        && (a.f_04, a.f_06, a.g_79d59c, a.f_08) == (b.f_04, b.f_06, b.g_79d59c, b.f_08)
        && (a.f_10, a.f_11, a.f_24, a.f_49, a.f_48, a.f_12) == (b.f_10, b.f_11, b.f_24, b.f_49, b.f_48, b.f_12)
        && a.f_20 == b.f_20
        && pos(&a.pos_14, &b.pos_14)
        && pos(&a.pos_4a, &b.pos_4a)
        && grid(&a.grid_28, &b.grid_28)
        && grid(&a.grid_38, &b.grid_38);
    if load_verify() {
        assert_eq!(eq, a == b, "GX_PERSON_VERIFY: head_eq differs from RouteHead ==");
    }
    eq
}

/// `links == goal_links(p)` without the iterator chain (run 62 b: the people store compared through it on every
/// store): the same links in the same order, checked in place.
fn goal_links_eq(id: ObjId, goals: &GoalQueue, links: &[Link]) -> bool {
    let mut it = links.iter();
    let mut next = |field: &'static str, at: [u32; 3], t: ObjId| it.next().is_some_and(|l| l.field == field && l.at == at && l.target == Ref::To(t));
    for (k, g) in goals.iter().enumerate() {
        let k = k as u32;
        if g.kind() == 9 && g.b[0xE] != 0 && !next("route.e", [k, u32::from(g.b[0xE]), 0], id) {
            return false;
        }
        if let Some(t) = goal_ref_offset(g.kind()).and_then(|off| obj_of(g.u32(off))) {
            if !next("route.step", [0, k, 0], t) {
                return false;
            }
        }
        for (j, q) in g.sub.iter().enumerate() {
            if let Some(t) = goal_ref_offset(q.kind()).and_then(|off| obj_of(q.u32(off))) {
                if !next("route.sub", [0, k, j as u32], t) {
                    return false;
                }
            }
        }
    }
    it.next().is_none()
}

/// The goal links of a person as [`Person::store`] writes them, in order: per goal its burn counter (`route.e`, a fire
/// goal), its object (`route.step`), the objects of its own list (`route.sub`).
fn goal_links(me: ObjId, goals: &GoalQueue) -> impl Iterator<Item = Link> + '_ {
    goals.iter().enumerate().flat_map(move |(k, g)| {
        let e = (g.kind() == 9 && g.b[0xE] != 0).then(|| Link { field: "route.e", at: [k as u32, u32::from(g.b[0xE]), 0], target: Ref::To(me) });
        let step = goal_ref_offset(g.kind()).and_then(|off| obj_of(g.u32(off))).map(|t| Link { field: "route.step", at: [0, k as u32, 0], target: Ref::To(t) });
        // a tail goal's own list (not saved: the save keeps only the steps' own references)
        let sub = g.sub.iter().enumerate().filter_map(move |(j, q)| {
            goal_ref_offset(q.kind()).and_then(|off| obj_of(q.u32(off))).map(|t| Link { field: "route.sub", at: [0, k as u32, j as u32], target: Ref::To(t) })
        });
        e.into_iter().chain(step).chain(sub)
    })
}

// ------------------------------------------------------------------------------------------------------------
// The world as a goal context
// ------------------------------------------------------------------------------------------------------------

/// Read-only data of one tick (built once per run).
pub struct TickData<'a> {
    pub map: &'a Map,
    pub anims: &'a PeopleAnims,
    pub actions: &'a formats::tables::combat::Actions,
    pub sin: &'a [i32],
    /// The vehicle sprite table's parts (car doors, `patrol::car_doors`).
    pub vehicle_anims: &'a super::run::VehicleAnims,
}

/// [`GoalCtx`] on the world. People other than the one being ticked are read from the world as stored (the one
/// being ticked is a copy until it is written back).
pub struct WorldCtx<'a, 'b> {
    pub w: &'a mut World,
    pub d: &'a TickData<'b>,
    pub stubs: &'a mut Stubs,
    pub speed: u8,
    /// [`PeopleRun::unsaved`].
    pub unsaved: &'a mut crate::world::IdMap<u32>,
    /// The person being ticked has an order (`+0x54`), when the goal code runs on him: his own slot `+0x80`
    /// ([`goals::slot_80`], [`GoalCtx::own_order`]); `None` elsewhere.
    pub own: Option<bool>,
    /// [`PeopleRun::markers`] (run 35 B2: a walker who finds a marked body joins its marker, 0x5DD910).
    pub markers: &'a mut super::arrest_marker::Markers,
    /// [`PeopleRun::next_order_id`] (global 0x79D59C; run 74 f: the walk / idle slots `+0x84` take one serial each
    /// for their local order head).
    pub next_order_id: &'a mut i16,
}

impl WorldCtx<'_, '_> {
    pub(crate) fn load(&self, id: ObjId) -> Option<Person> {
        let mut p = Person::load(self.w, id)?;
        p.body.flags |= self.unsaved.get(&id).copied().unwrap_or(0);
        Some(p)
    }
    pub(crate) fn store(&mut self, p: &Person) {
        p.store(self.w);
        let v = p.body.flags & UNSAVED_FLAGS;
        if v == 0 {
            self.unsaved.remove(&p.id);
        } else {
            self.unsaved.insert(p.id, v);
        }
    }
}

impl GoalCtx for WorldCtx<'_, '_> {
    fn rng(&mut self) -> &mut GameRng {
        &mut self.w.rng
    }
    fn tile_marks(&self) -> &[crate::police_car::TileMark] {
        &self.w.tile_marks
    }
    fn hood_melee(&self, h: u32) -> Option<goals::HoodMelee> {
        let id = obj_of(h)?;
        if id.index() >= self.w.objects.len() || self.w.is_removed(id) {
            return None;
        }
        let o = self.w.obj(id);
        let hood = match &o.data {
            ObjData::Hood(p) => p,
            ObjData::T1C(p) => &p.base,
            ObjData::T1F(p) => &p.base.base,
            _ => return None,
        };
        let woman = o.data.actor().and_then(|a| crate::new_game::sex_and_group(self.w.layout, a)).is_some_and(|(s, _)| s == 1);
        Some(goals::HoodMelee { b8_bit1: hood.b_2 & 1 != 0, fists: hood.skills[1], knives: hood.skills[8], woman })
    }
    fn law_weapon(&self, h: u32) -> Option<u8> {
        let id = obj_of(h)?;
        if id.index() >= self.w.objects.len() || self.w.is_removed(id) {
            return None;
        }
        matches!(self.w.obj(id).data, ObjData::T11(_) | ObjData::T12(_) | ObjData::T13(_) | ObjData::T14(_))
            .then(|| crate::patrol::officer::law_bytes(self.w, id)[3])
    }
    fn speed(&self) -> u8 {
        self.speed
    }
    fn sin(&self) -> &[i32] {
        self.d.sin
    }
    fn dir_count(&self, anim: u8) -> u8 {
        self.d.anims.dirs(anim)
    }
    fn frame_count(&self, anim: u8, dir: u8) -> u8 {
        self.d.anims.frames(anim, dir)
    }
    fn anim_index(&self, body: u8, action: u8) -> u8 {
        anim_index(self.d.actions, body, action)
    }
    fn other(&self, h: u32) -> Option<Other> {
        let id = obj_of(h)?;
        if id.index() >= self.w.objects.len() || self.w.is_removed(id) {
            return None;
        }
        let o = self.w.obj(id);
        let e = o.data.entity()?;
        let c = o.data.civilian();
        let head = head_goal(self.w, id);
        Some(Other {
            pos: pos_of(&e.pos),
            class: e.kind,
            life: o.data.life_state().unwrap_or(0),
            dir: e.f_0e,
            has_order: c.is_some_and(|c| c.base.route.is_some()),
            head,
        })
    }
    fn with_other_head(&mut self, h: u32, f: &mut dyn FnMut(&mut Goal)) {
        let Some(id) = obj_of(h) else { return };
        let Some(mut p) = self.load(id) else { return };
        if let Some(g) = p.goals.front_mut() {
            f(g);
            self.store(&p);
        }
    }
    fn other_face(&mut self, h: u32, to: Pos) {
        let Some(id) = obj_of(h) else { return };
        let Some(mut p) = self.load(id) else { return };
        let (d, d2) = goals::face_dirs(self.d.anims.dirs(p.body.anim), p.body.pos, to);
        p.body.dir = d;
        p.body.dir2 = d2;
        self.store(&p);
    }
    fn other_start_goal(&mut self, h: u32) {
        let Some(id) = obj_of(h) else { return };
        let Some(mut p) = self.load(id) else { return };
        let has = p.has_order();
        goals::start_goal(&mut p.body, &mut p.goals, has, self);
        self.store(&p);
    }
    fn message(&mut self, to: u32, from: u32, code: u32) {
        super::messages::ctx_message(self, to, from, code);
    }
    fn call(&mut self, _on: u32, slot: u16, _arg: u32) {
        self.stubs.hit(virtual_call_stub(slot));
    }
    fn tile(&self, x: i16, y: i16) -> Option<(u8, u8, u8)> {
        self.d.map.tile(x.into(), y.into()).map(|t| (t.kind, t.street_kind, t.flags28))
    }
    fn change_tile(&mut self, me: u32, from: (i16, i16), to: (i16, i16)) {
        // The tiles' person lists (slots +0x34 / +0x30) follow the stored position ([`World::sync_tile`] when the
        // person is stored); an entity taken off the map is listed again by this move.
        if from != to {
            if let Some(id) = obj_of(me) {
                self.w.walk_onto_tile(id);
            }
        }
    }
    fn on_network(&self, x: i16, y: i16) -> bool {
        crate::path::on_network(self.d.map, x, y)
    }
    fn spiral_to_street(&mut self, p: &mut Pos) {
        crate::path::spiral_to_street(self.d.map, &mut self.w.rng, p);
    }
    fn random_street_pos(&mut self) -> Pos {
        random_street_pos(self.d.map, &mut self.w.rng)
    }
    fn plan_path(&mut self, goals: &mut GoalQueue, from: Pos, to: Pos, run: u8, look: u8) {
        plan_path(self.d.map, &mut self.w.rng, goals, from, to, run, look);
    }
    fn melee_attack(&mut self, _me: &mut Body, _goal: &mut Goal) {
        self.stubs.hit("Melee_attack 0x465330 without the goal list");
    }
    fn melee_attack_list(&mut self, me: &mut Body, goals: &mut GoalQueue) {
        super::melee::attack(self, me, goals);
    }
    fn melee_message(&mut self, to: u32, from: u32, code: u32, sender: &mut Goal) {
        super::messages::ctx_message_with(self, to, from, code, Some(sender));
    }
    /// The end of a civilian's watch goal (`Civilian_behave` 0x5D2740 kind 12, 0x5D5330..): his marker `+0x68`, when
    /// it is a body marker (mode `+0x24` = 3), loses him (slot `+4`) and `+0x68` = 0. Run 36 A2: the port kept the
    /// onlookers of a body on its marker, so the marker's dead-person reset (0x521E10: count <= n(n-1)/2) never came
    /// (busy Week 25.011 tick 6238: 7 people instead of the original's 2).
    fn release_held(&mut self, me: u32) {
        let Some(id) = obj_of(me) else { return };
        if let Some(k) = self.markers.at_68.get(&id).copied() {
            if self.markers.list[k].mode == 3 {
                self.markers.slot_remove(self.w, self.stubs, k, id);
                self.markers.at_68.remove(&id);
            }
        }
    }
    fn step_back(&mut self, me: &mut Body, goals: &mut GoalQueue) {
        super::melee::step_back(self, me, goals);
    }
    fn own_order(&self) -> Option<bool> {
        self.own
    }
    fn weapon_of(&self, me: u32) -> u8 {
        obj_of(me).map_or(0, |id| super::hood_goals::weapon(self.w, id))
    }
    fn shoot_body_of(&self, me: u32) -> u8 {
        obj_of(me).map_or(0, |id| crate::patrol::officer::law_bytes(self.w, id)[3])
    }
}

/// `Path_plan` 0x564060 into a goal queue: the planned walk goals go in front of the existing ones, in walking
/// order. Returns the planner's result. Every original call site plans into the list it pushes to (the person's
/// `+0x54`, a tail goal's own list: ECX at the 73 calls), so the goals already there count towards the search's
/// 300-goal cap (`GoalList::extra`; emulator cases `*_pre*` in path_maps/cases.txt).
pub fn plan_path(map: &Map, rng: &mut GameRng, goals: &mut GoalQueue, from: Pos, to: Pos, run: u8, look: u8) -> bool {
    let mut l = crate::path::GoalList { extra: i16::try_from(goals.len()).unwrap_or(i16::MAX), ..Default::default() };
    let ok = crate::path::plan(&mut l, map, rng, from, to, run, look);
    for w in l.goals.into_iter().rev() {
        let mut g = Goal::new(2);
        g.b[4] = w.flag;
        g.b[8] = w.dx as u8;
        g.b[9] = w.dy as u8;
        g.set_pos(0xA, w.pos);
        g.b[0x10] = w.run;
        g.b[0x11] = w.look;
        goals.push_front(g);
    }
    ok
}

/// `0x606760`: a random street position: `x = rand() % (w·5)`, `y = rand() % (h·5)` until `Pos_on_network` and
/// `rand() & 0xFF` < the block's density; then the pavement sub-tile (0x607E80, from (−1, −1) sub-tile bytes).
/// Gives up after 100 000 tries (the original loops for ever, e.g. on a map without dense blocks).
pub fn random_street_pos(map: &Map, rng: &mut GameRng) -> Pos {
    let mut p = Pos { x: 0, y: 0, sx: -1, sy: -1 };
    for _ in 0..100_000 {
        p.x = (rng.next() % (map.blocks_w * 5).max(1)) as i16;
        p.y = (rng.next() % (map.blocks_h * 5).max(1)) as i16;
        if crate::path::on_network(map, p.x, p.y) {
            let density = map.block_of(p.x, p.y).map_or(0, |b| b.density);
            if (rng.next() & 0xFF) < i32::from(density) {
                crate::path::pavement_sub(map, rng, &mut p);
                return p;
            }
        }
    }
    p
}

/// `Pos_random_destination` 0x606840 on the world's map, with its real tile test: kind 2..=11 (slot `+0x20`),
/// flags (slot `+0x88`) without 0x4C0, not busy (slot `+0xC8`) and `Building_street_door` 0x6071E0 on a copy of
/// the position (1–2 draws, `crate::path::street_door`) — then the city sides and the density draw as
/// `behaviour::pick_destination` (whose map trait cannot draw random numbers). Linked kind-3 / 9 parts read these
/// three virtuals from their anchor (`Map::virtual_tile`). Gives up after `max` attempts.
pub fn pick_destination(map: &Map, rng: &mut GameRng, from: Pos, max: u32) -> Option<Pos> {
    let (threshold, cross) = behaviour::destination_threshold(rng.next() % 10);
    let (w, h) = (map.blocks_w, map.blocks_h);
    let mut found = None;
    let mut attempts: u8 = 0;
    for _ in 0..max {
        if attempts >= 100 && found.is_some() {
            return found;
        }
        let x = (rng.next() % (w * 5).max(1)) as i16;
        let y = (rng.next() % (h * 5).max(1)) as i16;
        let mut accept = false;
        let ok = map.virtual_tile(x.into(), y.into()).is_some_and(|t| {
            (2..12).contains(&(t.kind as i8)) && ((t.bits38 >> 3) & 0xFFFF_07FF) & 0x4C0 == 0 && t.bits38 & 7 == 0
        }) && {
            let mut p = Pos { x, y, sx: 0x30, sy: 0x30 };
            crate::path::street_door(map, rng, &mut p)
        };
        if ok {
            let side_ok = cross || {
                let d = map.side(x, y);
                let f = map.side(from.x, from.y);
                d == 0 || f == 0 || d == f
            };
            if side_ok {
                let density = map.block_of(x, y).map_or(0, |b| b.density);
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
    found
}

// ------------------------------------------------------------------------------------------------------------
// Civilian_tick / Civilian_behave
// ------------------------------------------------------------------------------------------------------------

/// Options of the people tick (original bugs reproduced by default).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct PeopleOptions {
    /// BUGS.md GK1: a fourth used way-point is kept instead of replaced by a random destination.
    pub fix_gk1: bool,
    /// BUGS.md GS1: the scan goal's target test (see [`goals::scan_due`]).
    pub fix_gs1: bool,
    /// BUGS.md GT1: `Gang_tick` updates the hoods of its lists `+0x13C` / `+0x15C` only in life state 1 (dying); with
    /// the fix also in 4 (burning).
    pub fix_gt1: bool,
    /// BUGS.md GB2: the seen lists' "full" test can never fail (the 4th person wraps the count to 0).
    pub fix_gb2: bool,
    /// BUGS.md GB3: a hood dropping a person from his seen list un-counts him for gang 0 (tag `+0x51`), not
    /// for his own gang.
    pub fix_gb3: bool,
    /// BUGS.md GB4: do not append a person already linked in a hood's seen list.
    pub fix_gb4: bool,
    /// BUGS.md GB7: a gangster spotted by another gang uses the sender as his opponent.
    pub fix_gb7: bool,
    /// BUGS.md GB8: a gangster whose hood died fights the officer he found, not the dead sender.
    pub fix_gb8: bool,
    /// BUGS.md GO5: intimidating a witness looks his crime event up with the gangster instead of the witness.
    pub fix_go5: bool,
    /// BUGS.md GP6: a dead FBI leader's car goes to his successor and also into the FBI car pool `+0x118`.
    pub fix_gp6: bool,
    /// BUGS.md GP10: the kill act already registered the shopkeeper's murder.
    pub fix_gp10: bool,
    /// BUGS.md GP4: the police re-acquire a lone plain hood with the FBI's test (`OfficerOptions::fix_gp4`).
    pub fix_gp4: bool,
    /// BUGS.md OD1: a finished protection / raid order adds the lieutenant's own `+0x134` to the gang's week
    /// counter instead of the amount moved (`order_steps2::order_done_world_with`).
    pub fix_od1: bool,
    /// BUGS.md GY1: `Group23_tick`'s member search ends at the list end once an event was handed out, instead of
    /// giving the next event to the last member (busy or not).
    pub fix_gy1: bool,
    /// BUGS.md GQ10: nested squad walks cannot move the outer squad tick's iterator.
    pub fix_gq10: bool,
    /// BUGS.md GQ4: generic arrest/body markers include every member of a squad leader.
    pub fix_gq4: bool,
    /// BUGS.md GU39: accepting a neutral recruit is not a death or desertion.
    pub fix_gu39: bool,
    /// BUGS.md GC5: a squad beaten in a street Assault returns to headquarters.
    pub fix_gc5: bool,
    /// BUGS.md GL9 (a gameplay improvement, not a confirmed original defect): a civilian in sight of a crime becomes
    /// a witness when his hostility minus fear toward the criminal's gang is above this value; `None` = the
    /// original's 64 (`crime_commit::WITNESS_MIN`) unless `witness_by_rule`. Set only by test tools.
    pub witness_min: Option<i32>,
    /// The witness bar follows the game's rule (`World::city_rules.witnesses`, the Game Rules page) instead of the
    /// original's 64. The game binary sets it unless `--keep-bug GL9` asks for the original bar; the sim harnesses
    /// leave it off.
    pub witness_by_rule: bool,
}

/// Everything the class ticks need besides the world.
pub struct PeopleRun<'a, 'b> {
    pub d: &'a TickData<'b>,
    pub stubs: &'a mut Stubs,
    pub opts: PeopleOptions,
    /// Global 0x79D59C (next order id).
    pub next_order_id: &'a mut i16,
    /// Game `+0x16F0` (enables `Civilian_tick_periodic`).
    pub g_16f0: bool,
    /// The bits of the people's `+0x64` that the save does not keep ([`UNSAVED_FLAGS`]), per object, kept
    /// between ticks (0 after a load).
    pub unsaved: &'a mut crate::world::IdMap<u32>,
    /// Game list `+0x2A8` (`tick::arrest_marker`).
    pub markers: &'a mut super::arrest_marker::Markers,
}

/// The bits of `+0x64` that the save does not keep: bit 7 ("acting", set by the act goals, step aside and idle
/// acts) and bits 22–31.
pub const UNSAVED_FLAGS: u32 = 0xFFC0_0080;

impl PeopleRun<'_, '_> {
    /// [`Person::load`] plus the person's unsaved `+0x64` bits.
    pub fn load(&self, w: &World, id: ObjId) -> Option<Person> {
        let mut p = Person::load(w, id)?;
        p.body.flags |= self.unsaved.get(&id).copied().unwrap_or(0);
        Some(p)
    }

    /// [`PeopleRun::load`] into `p` ([`Person::load_into`]).
    pub fn load_into(&self, w: &World, id: ObjId, p: &mut Person) -> bool {
        if !Person::load_into(w, id, p) {
            return false;
        }
        p.body.flags |= self.unsaved.get(&id).copied().unwrap_or(0);
        true
    }

    /// [`Person::store`] plus the person's unsaved `+0x64` bits.
    pub fn store(&mut self, w: &mut World, p: &Person) {
        p.store(w);
        let v = p.body.flags & UNSAVED_FLAGS;
        if v == 0 {
            self.unsaved.remove(&p.id);
        } else {
            self.unsaved.insert(p.id, v);
        }
    }
}

impl<'a, 'b> PeopleRun<'a, 'b> {
    pub fn ctx<'c>(&'c mut self, w: &'c mut World) -> WorldCtx<'c, 'b> {
        let speed = w.game.city.g_16d8.max(1);
        WorldCtx { w, d: self.d, stubs: self.stubs, speed, unsaved: self.unsaved, own: None, markers: &mut *self.markers, next_order_id: &mut *self.next_order_id }
    }
}

fn wrap_frames(b: &mut Body, d: &TickData) {
    let n = d.anims.dirs(b.anim);
    super::civilian_wrap_frames(&mut b.dir, &mut b.dir2, n);
}

/// `Civilian_tick` 0x5D26C0 on a loaded person: the facing wrap, then (unless killed) the periodic check and
/// `Civilian_behave`.
pub fn civilian_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    wrap_frames(&mut p.body, r.d);
    if p.body.life == 2 {
        return;
    }
    if r.g_16f0 && super::civilian_periodic_due(p.body.counter) {
        r.stubs.hit("Civilian_tick_periodic 0x5D8160");
    }
    civilian_behave(p, w, r);
}

/// `Civilian_behave` 0x5D2740.
pub fn civilian_behave(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    for s in &mut p.body.seen {
        *s = s.saturating_sub(1);
    }
    if p.order.is_none() && p.body.class == 0x10 {
        p.order = Some(new_order(r.next_order_id));
    }
    if p.goals.is_empty() && p.body.class == 0x10 {
        resident_idle(p, w, r);
        return;
    }
    // run 35 B: every other class counts on without goals too (0x5D2740's `else` branch: only a resident with an
    // empty list takes the idle path; busy week sds.02 tick 1912: a group 0x23 leader's +0x44 never reached the
    // event hand-out of `Group23_tick` 0x6EFCE0)
    p.body.counter = p.body.counter.wrapping_add(1);
    if p.body.counter & 0xF == 0 {
        slot_a0(p, w, r);
        slot_58(p, w, r);
        if p.order.is_none() {
            return;
        }
    }
    if p.goals.is_empty() {
        return;
    }
    let kind = p.goals.front().map_or(0, Goal::kind);
    if kind == 13 && r.opts.fix_gc5 && super::melee::assault_tick(p, w, r) {
        return;
    }
    let has = p.has_order();
    let mut ctx = r.ctx(w);
    ctx.own = Some(has);
    match kind {
        1 => stop_tick(p, &mut ctx),
        2 => walk_tick(p, &mut ctx),
        4 => {
            drop(ctx);
            super::hood_goals::civilian_die_tick(p, w, r);
        }
        9 => {
            drop(ctx);
            super::hood_goals::fire_tick(p, w, r);
        }
        10 => {
            drop(ctx);
            super::hood_goals::civilian_vehicle_tick(p, w, r);
        }
        _ => {
            // Kinds 3 / 6 / 7 / 8 and 0 / >= 15 have no case: the jump table 0x5D6A64 (`kind - 1 > 0xD` → 0x5D6A36)
            // sends them to the end, where only the walk's flag (false here) would call 0x5DDDC0: nothing happens.
            if kind == 11 && ctx.speed > super::lod::MAX_SPEED {
                // Fan large city (run 82 g, docs/fan_large_city_step6.md "P5"): a far resident's fast tick of the level
                // of detail (`tick::lod`, k × the game speed) runs his move-to-target goal in parts of at most the
                // original's top speed: in one part of k × 10 its 15-step leg (steps −= speed) ran on far past the
                // target (up to 3 tiles at 80, through walls) and back again, tick after tick
                let speed = ctx.speed;
                for part in super::lod::speed_parts(speed) {
                    ctx.speed = part;
                    goals::civilian_goal_tick(&mut p.body, &mut p.goals, &mut ctx);
                    if p.goals.front().is_none_or(|g| g.kind() != 11) {
                        break;
                    }
                }
                ctx.speed = speed;
            } else {
                goals::civilian_goal_tick(&mut p.body, &mut p.goals, &mut ctx);
            }
        }
    }
    let _ = has;
}

/// Slot `+0xA0` of a person, by class: plain hoods 0x6F9A20, police officers 0x51B280 and FBI agents
/// 0x429870 (empty); gangsters / lieutenants
/// `Gangster_check_release` 0x4DCC30; detectives / FBI leaders their done-marker cleanup (0x74A960 / 0x587400);
/// every other class [`drop_done_marker`]. The markers are not on the saved links (a held object of a save is counted
/// as a stub).
fn slot_a0(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    match w.obj(p.id).class {
        Class::Hood | Class::T11 | Class::T13 => {}
        Class::T1C | Class::T1F => gangster_check_release(p, w, r),
        Class::T12 | Class::T14 => crate::patrol::squad::drop_done_marker(p, w, r),
        _ => {
            if w.obj(p.id).link("+0x68").and_then(Ref::obj).is_some() {
                r.stubs.hit("0x5DD790 held object +0x68 (chunk-20 object)");
            }
            drop_done_marker(p, r);
        }
    }
}

/// 0x5DD790: when his marker `+0x68` is done (`+0x1C`), `+0x68` = 0 and his goals are cleared: someone who stands
/// watching a body, or still walks up to it, gives up. He stays on the marker's own people list (no slot `+4` call).
/// No random numbers; the idle machine sends him on from the next tick.
fn drop_done_marker(p: &mut Person, r: &mut PeopleRun) {
    if r.markers.at_68.get(&p.id).is_some_and(|&k| r.markers.list.get(k).is_some_and(|m| m.done)) {
        r.markers.at_68.remove(&p.id);
        p.goals.clear();
    }
}

/// `Gangster_check_release` (slot `+0xA0`), both branches with bit 7 of `+0x84` set. The markerless branch (0x4DCF55):
/// with `+0x84` bit 7 set and no `+0xA4`, unless he is in the police's list `+0xB8` (its civilian part's
/// `+0x70`) or the FBI's `+0xF8` (`+0xB0`): bit 7 is cleared on him and his squad, his orders are dropped and he
/// returns to the gang's nearest base with a fresh order (0x10, slots `+0xC8` and `+0x80`).
/// Bit 7 of `+0x84` = taken (arrested or kidnapped), `+0xA4` = the taker: run 50 a raw scan for `OR 0x80` stored
/// to `+0x84`: its setters are `Hood_give_up_to` 0x462DB0 (`+0xA4` = the kidnapper), `Gangster_kidnap_taken`
/// 0x4E1790, `Gangster_answer_arrest` 0x4D9FB0, `Lieutenant_answer_arrest` 0x49A530 and `Hood_arrest` 0x6F8F90; so
/// this is the release of a captive whose taker is gone and who is not in custody.
/// 0x4DCC30 with a marker and bit 7 set: the captive is let go when the marker is done, or when he has a taker
/// (`+0xA4`) that is not on the marker's list (`on_list`: `None` without a taker).
fn marker_lets_go(done: bool, on_list: Option<bool>) -> bool {
    done || on_list == Some(false)
}

fn gangster_check_release(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.f_84 & 0x80 == 0 {
        // 0x4DCF15: even a gangster who is not captive stops following a finished scene.
        // Keep the marker reference. The street-order state (+0x150 bits 2..3) decides
        // whether the order itself goes too. Neither branch advances the queue.
        if let Some(order) = &p.order {
            if r.markers.at_68.get(&p.id).is_some_and(|&k| r.markers.list.get(k).is_some_and(|m| m.done)) {
                super::goal_pool::free_list(p.id, &p.goals);
                p.goals.clear();
                if crate::street_order::b150(&mut w.obj_mut(p.id).data).is_some_and(|b| *b & 0xC != 0) {
                    r.markers.set_planned(p.id, order, false);
                    p.order = None;
                    crate::actions::clear_links(w, p.id, &["route.+0x1C"]);
                }
            }
        }
        return;
    }
    if let Some(k) = r.markers.at_68.get(&p.id).copied() {
        // The branch with a marker `+0x68` (0x4DCC30 from 0x4DCCD7, bit 7 set): a marker that is done lets him go
        // at once; one that is not lets him go when his taker `+0xA4` is not on its list (slot `+0x14` 0x521F30)
        // and keeps him when there is no taker or the taker is on it. Releasing: bit 7 and `+0xA4` cleared, he
        // leaves the marker (slot `+4`; `Marker_set_done` 0x521E00 on the not-done one), `+0x68` = 0, then the same
        // return order as the markerless branch. (Seed 31, week 15 tick 15042: lieutenant 0x1957 held by a marker his
        // taker is not on any more; the original lets him go and he does not walk, the port walked on.)
        let taker = w.obj(p.id).link("+0xA4").and_then(Ref::obj);
        let on_list = taker.map(|t| r.markers.list[k].people.contains(&t));
        if !marker_lets_go(r.markers.list[k].done, on_list) {
            return;
        }
        r.markers.list[k].done = true;
        r.markers.slot_remove(w, r.stubs, k, p.id);
        r.markers.at_68.remove(&p.id);
    } else {
        if w.obj(p.id).link("+0xA4").and_then(Ref::obj).is_some() {
            return;
        }
        let held = |l: Option<ObjId>, field: &str| {
            l.is_some_and(|o| w.obj(o).links.iter().any(|k| k.field == field && k.target.obj() == Some(p.id)))
        };
        if held(w.lists.t21, "+0x70") || held(w.lists.t22, "+0xB0") {
            return;
        }
    }
    // This path deletes both queues and the current order before the squad receives its return order.
    crate::patrol::answer::clear_queue(w, p.id);
    crate::patrol::answer::clear_queue_140(w, p.id);
    if let Some(old) = &p.order {
        r.markers.set_planned(p.id, old, false);
        super::goal_pool::free_list(p.id, &p.goals);
    }
    for &m in w.obj(p.id).child_list("hoods") {
        r.markers.at_68.remove(&m);
    }
    crate::actions::clear_links(w, p.id, &["route.+0x1C", "route.step"]);
    p.order = Some(new_order(r.next_order_id));
    super::pace::release(p, w, r);
}

#[cfg(test)]
mod release_tests {
    use super::*;

    #[test]
    fn a_marker_lets_a_captive_go_when_done_or_when_the_taker_left_it() {
        assert!(marker_lets_go(true, None));
        assert!(marker_lets_go(true, Some(true)));
        assert!(marker_lets_go(false, Some(false)));
        assert!(!marker_lets_go(false, Some(true)));
        assert!(!marker_lets_go(false, None));
    }

    // #255, 0x4DCF15. The lieutenant still points at the scene after taking someone captive.
    #[test]
    fn a_finished_scene_stops_a_free_lieutenants_walk() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped: needs the game's files");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.obj(w.gangs[0].boss).child_list("t1f_a")[0];
        for (done, state, keep_steps, keep_order) in [
            (false, 0, true, true),
            (false, 1, true, true),
            (true, 0, false, true),
            (true, 1, false, false),
            (true, 2, false, false),
            (true, 3, false, false),
        ] {
            let mut p = Person::load(&w, id).unwrap();
            p.body.f_84 &= !0x80;
            *crate::street_order::b150(&mut w.obj_mut(id).data).unwrap() = state << 2;
            let order = new_order(&mut 73);
            p.order = Some(order.clone());
            p.goals.clear();
            p.goals.push_back(Goal::new(2));
            let mut st = super::super::TickState::new(&w);
            st.markers.list.push(super::super::arrest_marker::Marker { done, ..Default::default() });
            st.markers.at_68.insert(id, 0);
            st.markers.set_planned(id, &order, true);
            let super::super::TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, opts, unsaved, markers, .. } = &mut st;
            let d = TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = PeopleRun { d: &d, opts: opts.people, stubs, next_order_id, g_16f0: false, unsaved, markers };
            slot_a0(&mut p, &mut w, &mut r);
            assert_eq!(!p.goals.is_empty(), keep_steps, "done {done}, street state {state}");
            assert_eq!(p.order.is_some(), keep_order);
            assert_eq!(r.markers.planned(id, &order), keep_order);
            assert_eq!(r.markers.at_68.get(&id), Some(&0));
        }
    }

    /// 0x5DD790, every 16th count of a passer-by who joined the onlookers of a body: nothing while its marker goes on;
    /// when the marker is done he drops his way there and his marker, but stays on the marker's list. Found in a
    /// recorded campaign (week 26), where he walked on in the port and stood still in the original.
    #[test]
    fn an_onlooker_gives_up_when_the_marker_is_done() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.lists.residents.iter().copied().find(|&o| w.obj(o).class == Class::Civilian).unwrap();
        for done in [false, true] {
            let mut p = Person::load(&w, id).unwrap();
            p.order = Some(new_order(&mut 73));
            p.goals.clear();
            crate::patrol::officer::push_watch(&mut p, 0, 200, id);
            let mut st = super::super::TickState::new(&w);
            st.markers.list.push(super::super::arrest_marker::Marker { done, people: vec![id], ..Default::default() });
            st.markers.at_68.insert(id, 0);
            let seed = w.rng.seed;
            let super::super::TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, opts, unsaved, markers, .. } = &mut st;
            let d = TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = PeopleRun { d: &d, opts: opts.people, stubs, next_order_id, g_16f0: false, unsaved, markers };
            if done {
                // Isolate virtual dispatch on the same synthetic marker. Neither squad member slot does anything.
                for class in [Class::T11, Class::T13] {
                    w.obj_mut(id).class = class;
                    slot_a0(&mut p, &mut w, &mut r);
                    assert!(!p.goals.is_empty() && r.markers.at_68.contains_key(&id), "{class:?}");
                }
                w.obj_mut(id).class = Class::Civilian;
            }
            p.body.counter = 15;
            civilian_behave(&mut p, &mut w, &mut r);
            assert_eq!((p.goals.is_empty(), r.markers.at_68.contains_key(&id)), (done, !done));
            assert_eq!(r.markers.list[0].people, [id]);
            assert!(p.order.is_some());
            if done {
                assert_eq!(w.rng.seed, seed, "no random numbers");
            }
        }
    }

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn civilian_periodic_slot_drops_a_detectives_done_escort_marker() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let id = w.objects.iter().enumerate().find(|(_, o)| o.class == Class::T12).map(|(i, _)| ObjId(i as u32)).unwrap();
        let mut p = Person::load(&w, id).unwrap();
        let mut serial = 73;
        let mut order = new_order(&mut serial);
        order.f_10 = 0x20;
        p.order = Some(order);
        crate::patrol::officer::push_stop(&mut p, 0, 12000);
        let mut st = super::super::TickState::new(&w);
        st.markers.list.push(Default::default());
        st.markers.list[0].done = true;
        st.markers.list[0].people.push(id);
        st.markers.at_68.insert(id, 0);
        let super::super::TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, opts, unsaved, markers, .. } = &mut st;
        let d = TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, opts: opts.people, stubs, next_order_id, g_16f0: false, unsaved, markers };
        slot_a0(&mut p, &mut w, &mut r);
        assert!(p.order.is_none());
        assert!(p.goals.is_empty());
        assert!(!r.markers.at_68.contains_key(&id));
        assert!(!r.markers.list[0].people.contains(&id));
    }

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn unclaimed_captive_returns_with_his_squad() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let gang = w.gangs[0].boss;
        let leader = w.obj(gang).child_list("t1f_a")[0];
        let data = w.objects.iter().find(|o| o.class == Class::Hood).unwrap().data.clone();
        let member = w.add_object(Class::Hood, data, Some((leader, "hoods")));
        let mut p = Person::load(&w, leader).unwrap();
        let mut member_p = Person::load(&w, member).unwrap();
        member_p.body.life = 0;
        member_p.body.f_84 |= 0x80;
        member_p.store(&mut w);
        p.body.f_84 |= 0x80;
        crate::patrol::officer::set_link(&mut w, leader, "+0x74", Some(gang));
        crate::patrol::officer::set_link(&mut w, leader, "+0xA4", None);
        let mut old_serial = 73;
        let mut old = new_order(&mut old_serial);
        old.f_10 = 7;
        p.order = Some(old.clone());
        let route = Route { head: old, steps: vec![] };
        let ObjData::T1F(lt) = &mut w.obj_mut(leader).data else { unreachable!() };
        lt.base.base.base.routes.push(route.clone());
        lt.base.routes.push(route);
        crate::patrol::officer::set_link(&mut w, leader, "route.+0x1C", Some(member));

        let mut st = super::super::TickState::new(&w);
        let super::super::TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, opts, unsaved, markers, .. } = &mut st;
        let d = TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, opts: opts.people, stubs, next_order_id, g_16f0: false, unsaved, markers };
        let base = super::super::pace::gang_nearest_base(&w, gang, p.body.pos).unwrap();
        let police = w.lists.t21.unwrap();
        let fbi = w.lists.t22.unwrap();
        crate::patrol::officer::set_link(&mut w, leader, "+0xA4", Some(police));
        slot_a0(&mut p, &mut w, &mut r);
        assert_ne!(p.body.f_84 & 0x80, 0);
        crate::patrol::officer::set_link(&mut w, leader, "+0xA4", None);
        let marker = r.markers.list.len();
        r.markers.list.push(Default::default());
        r.markers.at_68.insert(leader, marker);
        slot_a0(&mut p, &mut w, &mut r);
        assert_ne!(p.body.f_84 & 0x80, 0);
        r.markers.at_68.remove(&leader);
        for (agency, field) in [(police, "+0x70"), (fbi, "+0xB0")] {
            w.obj_mut(agency).links.push(crate::world::Link {
                field, at: [0; 3], target: Ref::To(leader),
            });
            slot_a0(&mut p, &mut w, &mut r);
            assert_ne!(p.body.f_84 & 0x80, 0);
            assert_eq!(p.order.as_ref().unwrap().f_10, 7);
            w.obj_mut(agency).links.retain(|l| !(l.field == field && l.target == Ref::To(leader)));
        }
        slot_a0(&mut p, &mut w, &mut r);
        assert_eq!(p.body.f_84 & 0x80, 0);
        let new = p.order.as_ref().unwrap();
        assert_eq!((new.f_10, &new.pos_14), (0x10, &pos_to(base)));
        assert_ne!(new.f_04, 73);
        let member_p = r.load(&w, member).unwrap();
        assert_eq!(member_p.body.f_84 & 0x80, 0);
        assert_eq!(member_p.order.unwrap().f_04, new.f_04);
        assert!(w.obj(leader).link("route.+0x1C").and_then(Ref::obj).is_none());
        let ObjData::T1F(lt) = &w.obj(leader).data else { unreachable!() };
        assert!(lt.base.base.base.routes.is_empty());
        assert!(lt.base.routes.is_empty());
    }
}

/// Slot `+0x58` of a person (the pending message): civilians and most classes `Actor_deliver_pending` 0x5A3C70
/// (a message `+0x48` / `+0x4C` is handed to slot `+0x5C` and `+0x48` cleared); plain hoods 0x6F7680 the same
/// when alive; gangsters / lieutenants 0x4C99D0 their message stack `+0x158` (not saved: empty after a load;
/// `Markers::gangster_msgs`). The message handlers (slot `+0x5C`): [`super::messages`]. Run 35 B2: detectives /
/// F.B.I. leaders (0x745DE0 / 0x583370) empty their message stack `+0xC4` here too
/// ([`crate::patrol::officer::deliver`]): `Civilian_behave` calls the slot after its own `+0x44` count, so a walking
/// detective answers a queued alarm in the tick the count reaches a multiple of 16 (busy week 0 tick 2550).
fn slot_58(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if matches!(p.body.class, 0x12 | 0x14) {
        let st = crate::patrol::officer::Street::build(w);
        let o = crate::patrol::officer::OfficerOptions { fix_gb2: r.opts.fix_gb2, fix_gp4: r.opts.fix_gp4, fix_gq10: r.opts.fix_gq10 };
        crate::patrol::officer::deliver(p, w, r, &st, o);
        return;
    }
    super::messages::deliver_pending(p, w, r);
}

/// Run 35 M: slot `+0x58` in a goal's tick ([`slot_58`]) and the original's test after it: false when the person
/// has no order any more or the head is no longer the goal of kind `kind` read before (the original compares the
/// goal pointer; here the list length and the head's kind, as the tail goal of `Hood1C_tick`).
fn slot_58_keeps_head(p: &mut Person, w: &mut World, r: &mut PeopleRun, kind: u8) -> bool {
    let n0 = p.goals.len();
    slot_58(p, w, r);
    !(p.order.is_none() || p.goals.len() != n0 || p.goals.front().is_none_or(|g| g.kind() != kind))
}

/// Run 35 M: the scan goal's (kind 7) slot `+0x48` = `Actor_drop_dead_links` 0x5A3F10 and `Hood_look` 0x6F6E20
/// ([`super::hood_goals::prune_and_look`]) and slot `+0x58` on the schedule of [`goals::scan_looks_due`]
/// (`Hood_tick` 0x6F22D0 / `Hood1C_tick` 0x4C3DD0 case 7; before: counted stubs "person virtual call slot
/// +0x48", which also stood for the slot `+0x58` calls). False: slot `+0x58` took the scan goal away, the tick
/// ends there (`Hood1C_tick` without the squad tick).
fn scan_looks(p: &mut Person, w: &mut World, r: &mut PeopleRun, gangster: bool) -> bool {
    let (due48, due58) = goals::scan_looks_due(p.body.counter, w.game.city.g_16d8.max(1), gangster);
    if due48 {
        super::hood_goals::prune_and_look(p, w, r);
    }
    !due58 || slot_58_keeps_head(p, w, r, 7)
}

/// The scan goal's search, slot `+0xBC(+8, +9, 0)` = `Hood_search` 0x6F7230 of the hood classes: the scan passes no
/// wanted person, so nothing can match: never found, no draws (BUGS.md GB5, [`super::hood_goals::search`]).
fn scan_search(_: &mut dyn GoalCtx, _a: u8, _b: u8) -> Option<(u32, u8)> {
    None
}

/// Slot `+0x80` (start the head goal) of the classes that run [`civilian_behave`]: [`goals::slot_80`] by class (the
/// officers' 0x519470 / 0x4279C0 do nothing without an order or without goals; hoods `Hood_start_goal` 0x6F65C0;
/// the others `Person_start_goal` 0x5D7110, one draw with an order, also when the list is empty).
fn slot_80(p: &mut Person, ctx: &mut WorldCtx) {
    ctx.own = Some(p.order.is_some());
    goals::slot_80(&mut p.body, &mut p.goals, ctx);
}

/// `Person_stop_finished` 0x5E0670 (body set 8 and action not 0x13 / 0x14: action 10 is played first; checked
/// against the decompile, run 49 a). Its start of
/// the next goal is the virtual slot `+0x80` ([`slot_80`]; run 30 J: a detective whose stop ends with an empty list
/// draws nothing, tick 4).
fn stop_finished(p: &mut Person, ctx: &mut WorldCtx) {
    let b = &mut p.body;
    if b.body == 8 && b.action != 0x13 && b.action != 0x14 {
        if b.action == 10 {
            b.frame = 0;
            b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
            p.goals.pop_front();
            slot_80(p, ctx);
        } else {
            b.action = 10;
            b.frame = 0;
        }
    } else {
        p.goals.pop_front();
        b.frame = 0;
        b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
        slot_80(p, ctx);
    }
    let b = &mut p.body;
    b.anim = ctx.anim_index(b.body, b.action);
    if ctx.frame_count(b.anim, b.dir) <= b.frame {
        b.frame = 0;
    }
}

/// Stop goal in `Civilian_behave` (kind 1): `behaviour::stop_goal_tick` (verified) with the idle animation
/// (`Person_idle_anim` 0x5E0560 = `behaviour::stop_idle_action` + animation) and the frame advance (actions
/// 0x13 / 0x14 play once and return to standing).
fn stop_tick(p: &mut Person, ctx: &mut WorldCtx) {
    let speed = ctx.speed;
    let g = p.goals.front().unwrap().clone();
    let (mode, mut t) = (g.b[0xA], g.i16(8));
    if p.body.frame == 0 {
        if (mode == 0 && t < 1) || (mode == 1 && t == 1) {
            let head = p.goals.front().cloned();
            stop_finished(p, ctx);
            if p.goals.front() != head.as_ref() {
                return;
            }
        } else {
            let b = &mut p.body;
            let (a, body) = behaviour::stop_idle_action(b.action, b.body, b.variant, b.id, b.flags & 1 != 0, ctx.rng());
            if !(b.action == 0x13 || b.action == 0x14) {
                b.action = a;
                b.body = body;
                b.anim = ctx.anim_index(b.body, b.action);
                if ctx.frame_count(b.anim, b.dir) <= b.frame {
                    b.frame = 0;
                }
            }
        }
    }
    if mode == 0 {
        t = (t - i16::from(speed)).max(0);
        if let Some(g) = p.goals.front_mut() {
            g.set_i16(8, t);
        }
    }
    let b = &mut p.body;
    let n = ctx.frame_count(b.anim, b.dir);
    if !(b.action == 0x14 || b.action == 0x13) || i32::from(t) <= i32::from(n) {
        b.frame = b.frame.wrapping_add(speed);
        if n <= b.frame {
            if b.action == 0x14 || b.action == 0x13 {
                b.action = 2;
                b.anim = ctx.anim_index(b.body, 2);
            }
            b.frame = 0;
        }
    }
}

/// `Walk_find_stop_object` 0x5DD9D0(pos, 1) on the world: the three direction draws of
/// [`walk_rules::search_order`], then the 3 x 3 tiles around `pos` in that order; the first existing street tile (slot
/// `+0x20` = 0) whose body list `+0x24` (0x61F250) is not empty gives its head. Run 35 B2: with its marker `+0x68`
/// (the body marker of a civilian, [`super::arrest_marker::Markers::body`]) the walker joins it ([`join_body_marker`]).
fn find_marked_body(pos: crate::behaviour::Pos, ctx: &mut WorldCtx) -> Option<(ObjId, usize)> {
    let order = walk_rules::search_order_1(ctx, i32::from(pos.x), i32::from(pos.y));
    let tiles = super::tile_virtuals::WorldTiles { w: ctx.w, map: ctx.d.map };
    // run 61 b: the (usually empty) body list first, then the tile's kind (both pure: the same first match, without
    // the tile lookups of `kind_20` for the tiles without a body)
    let found = order.into_iter().find_map(|(x, y)| {
        let b = ctx.w.tile_people.bodies_at(x as i16, y as i16).first().copied()?;
        (super::tile_virtuals::kind_20(&tiles, x, y) == Some(0)).then_some(b)
    })?;
    let k = ctx.markers.at_68.get(&found).copied()?;
    Some((found, k))
}

/// `Civilian_board_object` 0x5DD910 (this = the walker, the marker, the body; disassembly 0x5DD910..0x5DD9BF, emulator
/// busy week 0 tick 3108): only when his `+0x68` is empty: `+0x68` = the marker, its slot `+8` adds him, the next spot
/// of its iterator (`Pos_spiral_spot` 0x60BAB0 on marker `+4`), his goal list cleared, the order's phase bits
/// `0x7C00` cleared, a watch goal (0x565790: mode 0, `rand() & 0x7F` + 0x7F ticks, the body), in front of it the path
/// from his position to the spot (`Path_plan`, run when `rand() & 7 == 0`), slot `+0x80`.
fn join_body_marker(p: &mut Person, ctx: &mut WorldCtx, body: ObjId, k: usize) {
    if ctx.markers.at_68.contains_key(&p.id) {
        return;
    }
    ctx.markers.at_68.insert(p.id, k);
    ctx.markers.slot_add(ctx.w, ctx.stubs, k, p.id);
    let spot = crate::spot::next_spot(&mut ctx.markers.list[k].spot, ctx.d.map, &mut ctx.w.rng);
    p.goals.clear();
    if let Some(o) = p.order.as_mut() {
        let f = order_flags(o);
        set_order_flags(o, f & !0x7C00);
    }
    let ticks = (ctx.w.rng.next() & 0x7F) as i16 + 0x7F;
    crate::patrol::officer::push_watch(p, 0, ticks, body);
    let run = u8::from(ctx.w.rng.next() & 7 == 0);
    let from = p.body.pos;
    plan_path(ctx.d.map, &mut ctx.w.rng, &mut p.goals, from, spot, run, 0);
    slot_80(p, ctx);
}

/// Walk goal in `Civilian_behave` (kind 2). The move inside a tile and across tiles is the verified
/// `behaviour::walk_step` / `walk_move`; inside a tile the quarter rules of [`walk_rules`] (kerb wait, step
/// aside, idle acts), on entering a road tile the stop-object search ([`find_marked_body`], run 35 B2: a walker
/// joins a body's marker, 0x5DD910). The walkers' look-around 0x5DCDF0 is a stub ("nothing
/// seen"). Its goal starts are the virtual slot `+0x80` ([`slot_80`]; run 32 A: a detective arriving with no
/// further goal draws nothing, tick 20).
fn walk_tick(p: &mut Person, ctx: &mut WorldCtx) {
    let speed = ctx.speed;
    let g = p.goals.front().unwrap().clone();
    let b = &mut p.body;
    if b.flags & 1 != 0 {
        b.action = g.b[0x10];
        b.anim = ctx.anim_index(b.body, b.action);
        goals::face_goal(b, &g, ctx);
        let n = ctx.frame_count(b.anim, b.dir);
        if n <= b.frame {
            b.frame %= n;
        }
    }
    let dest = g.pos(0xA);
    if b.pos == dest {
        p.goals.pop_front();
        slot_80(p, ctx);
        return;
    }
    if g.b[0x11] != 0 && b.counter.wrapping_add(0xC) & 0x3F == 0 {
        ctx.stubs.hit("walker look-around 0x5DCDF0");
    }
    if b.action == 2 {
        b.frame = b.frame.wrapping_add(speed);
        let n = ctx.frame_count(b.anim, b.dir);
        if n <= b.frame {
            b.frame %= n;
        }
        return;
    }
    let step = behaviour::walk_step(ctx.d.anims.step(b.anim, b.dir, b.frame), speed, ctx.rng());
    let np = behaviour::walk_move(b.pos, dest, (g.i8(8), g.i8(9)), step);
    let map: &Map = ctx.d.map;
    let mut act = false;
    if np.x == b.pos.x && np.y == b.pos.y {
        let (ot, of) = p.order.as_ref().map_or((0, 0), |o| (o.f_10, order_flags(o)));
        match walk_rules::quarter_rules(&mut p.body, &mut p.goals, map, ot, of, np, ctx) {
            walk_rules::QuarterRule::Wait => return,
            walk_rules::QuarterRule::MaybeAct => act = true,
            walk_rules::QuarterRule::None => {}
        }
    } else {
        // the inlined tile change (slots +0x34 / +0x30) lists him on the new tile, also when he was off the map
        ctx.w.walk_onto_tile(p.id);
        match ctx.tile(np.x, np.y) {
            Some((0, sk, _)) => {
                b.tile_kind = sk;
                if matches!(sk, 0x36 | 0x25 | 0x26) {
                    if p.goals.front().map_or(0, |g| g.b[0x10]) != 1 {
                        if let Some(g) = p.goals.front_mut() {
                            g.b[0x10] = 1;
                        }
                        p.body.flags |= 2;
                        slot_80(p, ctx);
                    }
                } else {
                    if p.body.flags & 2 != 0 {
                        if let Some(g) = p.goals.front_mut() {
                            g.b[0x10] = 0;
                        }
                        p.body.flags &= !2;
                        slot_80(p, ctx);
                    }
                    let f = p.body.flags;
                    if f & 0x700 == 0 {
                        if p.body.class == 0x10 {
                            if let Some((body, k)) = find_marked_body(p.body.pos, ctx) {
                                join_body_marker(p, ctx, body, k);
                                p.body.flags |= 0x700;
                            }
                        }
                    } else {
                        p.body.flags = (f.wrapping_sub(0x100) ^ f) & 0x700 ^ f;
                    }
                }
            }
            _ => p.body.tile_kind = 0x29,
        }
    }
    let b = &mut p.body;
    b.pos = np;
    b.flags &= !1;
    b.frame = b.frame.wrapping_add(speed);
    let n = ctx.frame_count(b.anim, b.dir);
    if n <= b.frame {
        b.frame %= n;
    }
    if act {
        let has = p.order.is_some();
        walk_rules::maybe_act(&mut p.body, &mut p.goals, has, map, ctx);
    }
}

/// The resident's idle machine (`Civilian_behave`, type 0x10 with an empty goal list; `behaviour::resident_idle_step`).
fn resident_idle(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(order) = p.order.as_ref() else { return };
    let (otype, flags, target) = (order.f_10, order_flags(order), pos_of(&order.pos_14));
    let mut ctx = r.ctx(w);
    if otype != 0 {
        new_walk(p, &mut ctx);
        return;
    }
    let phase = ((flags >> 10) & 0x1F) as u8;
    match behaviour::resident_idle_step(phase, ctx.rng()) {
        behaviour::IdleStep::NewWalk => new_walk(p, &mut ctx),
        behaviour::IdleStep::StayOutside => {
            if let Some(o) = p.order.as_mut() {
                set_order_flags(o, flags & 0x8BFF | 0x800);
            }
        }
        behaviour::IdleStep::TryEnter => {
            let ok = {
                let m = Streets(ctx.d.map);
                behaviour::building_enterable(ctx.rng(), &m, target.x, target.y)
            };
            if ok {
                let from = p.body.pos;
                let run = ((flags >> 4) & 1) as u8;
                let look = ((flags >> 3) & 1) as u8;
                ctx.plan_path(&mut p.goals, from, target, run, look);
                if let Some(o) = p.order.as_mut() {
                    let f = order_flags(o);
                    set_order_flags(o, f & 0x8BFF | 0x800);
                }
                goals::start_goal(&mut p.body, &mut p.goals, true, &mut ctx);
            } else {
                new_walk(p, &mut ctx);
            }
        }
        behaviour::IdleStep::Stand { ticks } => {
            let mut g = Goal::new(1);
            g.set_i16(8, ticks);
            p.goals.push_front(g);
            if let Some(o) = p.order.as_mut() {
                set_order_flags(o, flags & 0x83FF);
            }
            goals::start_goal(&mut p.body, &mut p.goals, true, &mut ctx);
        }
        behaviour::IdleStep::Reappear => {
            // Place_building 0x606DC0 on a local position (left uninitialised when nothing is found: the
            // original loops for ever then; here the person stays), phase 0, slot +4 = Civilian_set_pos 0x5D1E50
            let d = ctx.d;
            let found = crate::person::place_random(d.map, crate::person::Want::Building, ctx.rng());
            if let Some(o) = p.order.as_mut() {
                set_order_flags(o, flags & 0x83FF);
            }
            if let Some((x, y)) = found {
                civilian_set_pos(&mut p.body, d.map, Pos { x, y, sx: 0x30, sy: 0x30 });
                // run 70 d: `Entity_set_pos` 0x7125C0 leaves his tile and joins the head of the new one, also when
                // the building picked is the tile he stands on (emulator: Scene1 week 4 from seed 1, tick 2,
                // resident 0x44F5 on (153, 26) before 0x4425 who had just joined it; tests/run70d_setpos_order.rs)
                if p.body.life != 3 {
                    r.store(w, p);
                    w.place_on_map(p.id);
                }
            }
        }
    }
}

/// `Civilian_set_pos` 0x5D1E50 (civilian virtual `+4`, no RNG): unless replaced (life state 3), on a map tile the
/// tile kind byte `+0x6C` = the street kind `+0x29` of a street tile (slot `+0x20` = 0) or 0x29 on any other tile,
/// and the position is set (`Entity_set_pos` 0x7125C0; the tile lists follow when the person is stored); off the
/// map only `+0x6C` = 0x36.
pub fn civilian_set_pos(b: &mut Body, map: &Map, to: Pos) {
    if b.life == 3 {
        return;
    }
    match map.tile(to.x.into(), to.y.into()) {
        Some(t) => {
            b.tile_kind = if t.kind == 0 { t.street_kind } else { 0x29 };
            b.pos = to;
        }
        None => b.tile_kind = 0x36,
    }
}

/// `Civilian_new_walk` 0x5D25A0: goals cleared, a random destination ([`pick_destination`]), phase 1, run flag
/// 1 in 64, target = the building's street door, a path there (its result is not used: the slot `+0x30` branch is
/// dead code, see below); the corner
/// smoothing `GoalList_smooth` 0x563670 from the walker's position ([`goals::list::smooth`]); slot `+0x80`.
fn new_walk(p: &mut Person, ctx: &mut WorldCtx) {
    // run 74 f: the local order head `ReportObject_ctor(0, 1)` 0x566900 (first thing, before the goals are
    // cleared) takes one order serial (emulator: 2000 of these on Week 25.011 tick 4)
    let fresh = new_order(ctx.next_order_id);
    p.goals.clear();
    let from = p.body.pos;
    let dest = pick_destination(ctx.d.map, &mut ctx.w.rng, from, 20_000);
    let run = behaviour::walks_run(ctx.rng());
    let Some(dest) = dest else {
        ctx.stubs.hit("Pos_random_destination found nothing (BUGS.md GB1: the original never returns)");
        return;
    };
    let mut door = dest;
    let _ = crate::path::street_door(ctx.d.map, &mut ctx.w.rng, &mut door);
    if let Some(o) = p.order.as_mut() {
        walk_order_reset(o, fresh, run, dest);
    }
    // the slot +0x30 call (Person_die 0x5DB940 for civilians) tests the result of Order_reset 0x568810, which is
    // always 1 (disassembly 0x5D263F..0x5D2668): never reached; Order_plan's own result is ignored
    let _ = plan_path(ctx.d.map, &mut ctx.w.rng, &mut p.goals, from, door, run as u8, 0);
    let rep = goals::list::smooth(&mut p.goals, from);
    for _ in 0..rep.gs2 {
        ctx.stubs.hit("bug GS2 in GoalList_merge_walks 0x5633F0 (list corrupted in the original)");
    }
    // A hood for hire can pick the door he already stands at. His +0x80 (0x6F65C0)
    // stops on the empty route before the random draw in 0x5D7110.
    slot_80(p, ctx);
}

/// The person's order after `Civilian_new_walk` 0x5D25A0: the walk fills its local head (`fresh`, just made by
/// 0x566900 with the next order id): flags `& 0x87FF | 0x400`, the run bit, `+0x10` = 0, the destination; then
/// `Order_reset` 0x568810 copies that head into the person's order (0x567220: every saved head field, the two ids
/// `+0x04` / `+0x06` and all 16 flag bits included) and empties its goal list; 0x5D25A0 then stores the destination
/// at `+0x14` again. So the order carries the fresh ids (docs/tick-compare.md A: field compare, 2,010 heads of a shipped
/// save at tick 2; before, the port edited the old head and kept its ids).
fn walk_order_reset(order: &mut RouteHead, mut fresh: RouteHead, run: bool, dest: crate::behaviour::Pos) {
    let f = (order_flags(&fresh) & 0x87FF | 0x400) & !0x10 | if run { 0x10 } else { 0 };
    set_order_flags(&mut fresh, f);
    fresh.f_10 = 0;
    fresh.pos_14 = pos_to(dest);
    head_assign(order, &fresh);
}

/// `StreetMap` on the world's map (as `population_week`).
struct Streets<'a>(&'a Map);

impl behaviour::StreetMap for Streets<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<behaviour::TileView> {
        let t = self.0.tile(i32::from(x), i32::from(y))?;
        // run 56 a: a linked kind-3 / 9 part answers +0x20 / +0x88 / +0xC8 from its anchor (`Map::virtual_tile`)
        let a = self.0.virtual_tile(i32::from(x), i32::from(y))?;
        Some(behaviour::TileView {
            kind: a.kind as i8,
            flags: (a.bits38 >> 3) & 0xFFFF_07FF,
            busy: (a.bits38 & 7) as u8,
            building_type: t.building_type as i16,
            main: t.main,
            street_ok: t.flags28 & 1 != 0,
            street_kind: t.street_kind,
        })
    }
    fn door_on_side(&self, building_type: i16, side: u8) -> bool {
        self.0.doors.get(building_type as usize).is_some_and(|d| d[usize::from(side)] != -1)
    }
    fn street_kind_used(&self, kind: u8) -> bool {
        self.0.kind_has_pavement(kind)
    }
}

// ------------------------------------------------------------------------------------------------------------
// Hoods
// ------------------------------------------------------------------------------------------------------------

/// `HoodBase_tick` 0x460AE0: unless killed: every 64 ticks the territory index; then only with an order object: a
/// vehicle goal (kind 10) ([`super::hood_goals::hoodbase_vehicle_tick`]), otherwise `Civilian_tick` ([`hoodbase_step`]).
pub fn hoodbase_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.life == 2 {
        return;
    }
    if p.body.counter & 0x3F == 0 {
        update_territory_of(p, w);
    }
    match hoodbase_step(p.order.is_some(), p.goals.front().map(Goal::kind)) {
        HoodBaseStep::Nothing => {}
        HoodBaseStep::Vehicle => super::hood_goals::hoodbase_vehicle_tick(p, w, r),
        HoodBaseStep::Civilian => civilian_tick(p, w, r),
    }
}

/// What `HoodBase_tick` 0x460AE0 runs after the territory step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoodBaseStep {
    Nothing,
    Vehicle,
    Civilian,
}

/// 0x460B04: without an order object (`+0x54` = 0) nothing more (no `Civilian_tick`, so the counter `+0x44` stays:
/// docs/tick-compare.md D, a gang boss of a shipped save without an order); an order whose head goal is a car goal
/// (kind 10): the vehicle part; otherwise (also an empty goal list, 0x460BC4) `Civilian_tick` 0x5D26C0.
fn hoodbase_step(has_order: bool, head: Option<u8>) -> HoodBaseStep {
    match (has_order, head) {
        (false, _) => HoodBaseStep::Nothing,
        (true, Some(10)) => HoodBaseStep::Vehicle,
        _ => HoodBaseStep::Civilian,
    }
}

/// `HoodBase_update_territory` 0x462820: `+0x98` = the last of the four gangs whose territory grid (gang
/// `+0x54C`, bit (x / 5, y / 5), C division) holds the hood's position (unchanged when none does). When it
/// changes, the old gang's `+0x524` is decremented if that gang has seen him (`+0x5C + g` ≠ 0) and the new gang's
/// incremented likewise. **Verified** (40 emulator cases, `tools/territorycases.py`).
pub fn update_territory(x: i16, y: i16, f98: &mut u8, seen: [u8; crate::gang_slots::MAX_GANGS], in_area: impl Fn(usize, i16, i16) -> bool, counts: &mut [u32]) {
    let old = *f98;
    for g in 0..counts.len() {
        if in_area(g, x, y) {
            *f98 = g as u8;
        }
    }
    if old == *f98 {
        return;
    }
    if let Some(&s) = seen.get(usize::from(old)).filter(|_| usize::from(old) < counts.len()) {
        if s != 0 {
            counts[usize::from(old)] = counts[usize::from(old)].wrapping_sub(1);
        }
    }
    if let Some(&s) = seen.get(usize::from(*f98)).filter(|_| usize::from(*f98) < counts.len()) {
        if s != 0 {
            counts[usize::from(*f98)] = counts[usize::from(*f98)].wrapping_add(1);
        }
    }
}

/// `BitGrid_get` 0x411D30: the bit (x, y), false outside the grid.
pub fn grid_bit(g: &formats::save::objects::BitGrid, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= g.w as i32 || y >= g.h as i32 {
        return false;
    }
    let i = (y * g.w as i32 + x) as usize;
    g.data.get(i >> 3).is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
}

/// [`update_territory`] on the world (the gangs' `grid_b` = `+0x54C`, `f_524`).
fn update_territory_of(p: &Person, w: &mut World) {
    let gangs: Vec<ObjId> = w.gangs.iter().map(|g| g.boss).take(w.gang_bytes()).collect();
    let mut counts = vec![0u32; gangs.len().max(4)];
    for (g, &id) in gangs.iter().enumerate() {
        if let ObjData::Gang(d) = &w.obj(id).data {
            counts[g] = d.f_524;
        }
    }
    let Some(mut f98) = w.obj(p.id).data.hood_base().map(|h| h.f_98) else { return };
    {
        let grid = |g: usize, x: i16, y: i16| {
            let Some(&id) = gangs.get(g) else { return false };
            let ObjData::Gang(d) = &w.obj(id).data else { return false };
            grid_bit(&d.grid_b, i32::from(x) / 5, i32::from(y) / 5)
        };
        update_territory(p.body.pos.x, p.body.pos.y, &mut f98, p.body.seen, grid, &mut counts);
    }
    if let Some(h) = hood_base_mut(&mut w.obj_mut(p.id).data) {
        h.f_98 = f98;
    }
    for (g, &id) in gangs.iter().enumerate() {
        if let ObjData::Gang(d) = &mut w.obj_mut(id).data {
            d.f_524 = counts[g];
        }
    }
}

fn for_hire(b: &Body) -> bool {
    b.f_84 & 0x1F == 0xF
}

/// The owner fields of a hood (`+0x74` gang, `+0xBC` gangster, `+0xC0` lieutenant): any set.
fn has_owner(w: &World, id: ObjId) -> bool {
    let o = w.obj(id);
    ["+0x74", "+0xBC", "+0xC0"].iter().any(|f| o.link(f).and_then(Ref::obj).is_some())
}

fn stop_head_keeps_tick(has_order: bool, head: Option<u8>, reused: bool) -> bool {
    head == Some(1) || has_order && reused && head.is_some()
}

/// `Hood_tick` 0x6F22D0 (plain hoods 0x1D; the base of the gangster's tick).
pub fn hood_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    wrap_frames(&mut p.body, r.d);
    // run 35 B2 (0x6F22D0, `+0x24 & 0x38000000 == 0x10000000`): a killed hood (life state 2) does nothing more; one
    // still in his gangster's squad began dying again in Rust (busy week 1 tick 1380)
    if p.body.life == 2 {
        return;
    }
    if p.order.is_none() {
        if p.body.life == 1 {
            super::hood_goals::begin_dying(p, w, r);
            return;
        }
        // 0x6F6268: vtable slot +0x80 by class; a hood's `Hood_start_goal` 0x6F65C0 returns at once without an order
        // (no facing fold, no frame wrap: docs/tick-compare.md C, 143 hoods of a shipped save kept a frame above
        // their animation's count, the port wrapped it to 0)
        let mut ctx = r.ctx(w);
        slot_80(p, &mut ctx);
        return;
    }
    let Some(kind) = p.goals.front().map(Goal::kind) else {
        if p.body.life != 0 {
            super::hood_goals::begin_dying(p, w, r);
        } else if !has_owner(w, p.id) {
            // a hood for hire on the game list +0x64: slot +0x84 of 0x1D (vtable 0x781878) = Civilian_new_walk 0x5D25A0
            if w.lists.hoods.contains(&p.id) {
                let mut ctx = r.ctx(w);
                new_walk(p, &mut ctx);
            }
            hoodbase_tick(p, w, r);
        } else {
            let mut g = Goal::new(1);
            g.b[0xA] = 1;
            p.goals.push_front(g);
            if let Some(o) = p.order.as_mut() {
                o.f_10 = 4;
            }
            // slot +0x80 = `Hood_start_goal` 0x6F65C0, which also puts a drawn weapon's body set away (native
            // Scenario 2 week 19 tick 23440)
            super::hood_goals::start_goal(p, w, r);
        }
        return;
    };
    let speed = w.game.city.g_16d8.max(1);
    match kind {
        1 | 2 => {
            if for_hire(&p.body) {
                civilian_tick(p, w, r);
                return;
            }
            // run 41 a: the head goal pointer is read before slot +0x48, the enemy message and slot +0x58 (0x6F2380
            // `GoalList_head` right after the order test), so a flight started by the enemy message (class 0x1C:
            // `Gangster_fight_officers` -> `Gangster_flee_group` -> `Person_flee_from`) whose flee goal gets the
            // freed head's block passes the compare as well (busy week sadasd.01 tick 20202, gangster 0x1487)
            let before = super::goal_pool::watch(p.id);
            if kind == 1 {
                p.body.counter = p.body.counter.wrapping_add(1);
                if p.body.counter & 0x1F == 0 {
                    super::hood_goals::prune_and_look(p, w, r);
                }
            } else {
                if p.body.counter.wrapping_add(0x10) & 0x1F == 0 {
                    super::hood_goals::prune_and_look(p, w, r);
                }
                if u32::from(p.body.counter) % (20 / u32::from(speed)).max(1) == 0 {
                    super::pace::slot_138(p, w, r);
                }
            }
            if p.body.counter & 0x3F == 0 {
                if let Some(enemy) = super::hood_goals::find_enemy(p, w, r, None) {
                    // slot +0x5C(enemy, 0) of his gangster (a 0x1D; the original does not test for one) or his
                    // own: the start of a fight. Without a gangster the original calls through NULL at 0x6F2546
                    // (BUGS.md GQ5, emulator run 49 a6, test `run49_a6_saves`)
                    if p.body.class == 0x1D {
                        match w.obj(p.id).link("+0xBC").and_then(Ref::obj) {
                            Some(g) => {
                                // run 35 B: the gangster's handler can change this hood (`Gangster_flee_group`
                                // 0x4CB790 makes his squad flee): written back first, read again after (busy
                                // week Week 25.011 tick 2252: the hood's own copy undid his flight)
                                r.store(w, p);
                                super::messages::send(w, r, g, Some(enemy), 0);
                                // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
                                r.load_into(w, p.id, p);
                            }
                            None => r.stubs.hit("Hood_tick: enemy found without a gangster +0xBC (the original crashes)"),
                        }
                    } else {
                        super::messages::on_message(p, w, r, Some(enemy), 0);
                    }
                }
            }
            if p.body.counter.wrapping_add(8) & 0xF == 0 {
                slot_58(p, w, r);
            }
            let reused = super::goal_pool::finish(before);
            let head = p.goals.front().map(Goal::kind);
            // run 40 E: kind 1 compares the head goal pointer read before slot +0x58 (0x6F2400..: an order and the
            // same block -> HoodBase_tick); a flight in slot +0x58 whose flee goal got the old head's freed block
            // (tick::goal_pool) passes, and he walks off in the same tick (busy week Week 25.011 tick 21244,
            // gangster 0x1A74 of lieutenant 0x1470: `Gangster_fight_officers` -> `Gangster_flee_group`).
            // The compare is identity, not kind: a shooting goal can reuse that block too.
            if kind == 2 {
                // 0x6F2560..0x6F2597: HoodBase_tick, then on a tile change slot +0x88(1, 1, 9, 0) =
                // Person_alarm_area 0x5DD630 (code 9 on the 3 x 3 tiles round him)
                let before = (p.body.pos.x, p.body.pos.y);
                hoodbase_tick(p, w, r);
                if (p.body.pos.x, p.body.pos.y) != before {
                    super::squad_enter::alarm_area(w, r, p.id, p.body.pos, 1, 1, 9);
                }
            } else if stop_head_keeps_tick(p.order.is_some(), head, reused) {
                hoodbase_tick(p, w, r);
            }
        }
        3 => super::hood_goals::shoot_tick(p, w, r),
        4 => super::hood_goals::hood_die_tick(p, w, r),
        6 => {
            if p.body.counter % 12 == 0 {
                super::hood_goals::prune_and_look(p, w, r);
            }
            let speed = w.game.city.g_16d8.max(1);
            if u32::from(p.body.counter) % (20 / u32::from(speed)).max(1) == 0 {
                super::pace::slot_138(p, w, r);
            }
            if p.body.counter.wrapping_add(8) & 0xF == 0 {
                slot_58(p, w, r);
            }
            if p.goals.front().is_some_and(|g| g.kind() == 6) {
                super::hood_goals::hood_tail_tick(p, w, r);
            }
        }
        7 => {
            // run 35 M: slot +0x48 + Hood_look and slot +0x58 (Hood_tick 0x6F22D0 scan case), then the search
            if !scan_looks(p, w, r, false) {
                return;
            }
            let fix = r.opts.fix_gs1;
            let mut ctx = r.ctx(w);
            ctx.own = Some(p.order.is_some());
            goals::scan_rest(&mut p.body, &mut p.goals, &mut ctx, false, fix, &mut scan_search);
        }
        8 => {
            let mut thrown = Vec::new();
            {
                let mut ctx = r.ctx(w);
                ctx.own = Some(p.order.is_some());
                let mut spawn = |k: u8, from: Pos, to: Pos, b: u8| thrown.push((k, from, to, b));
                goals::throw_tick(&mut p.body, &mut p.goals, &mut ctx, &mut spawn);
            }
            // Projectile_spawn 0x6651D0 (the sprite frame counts of the impact are not needed by the set-up of a
            // targeted projectile)
            for (k, from, to, b) in thrown {
                let pr = super::projectile::setup(k, from, Some(to), Some(p.id), b, r.d.sin, &|_, _, _| 8, &mut w.rng);
                super::projectile::spawn(w, pr);
            }
        }
        12 => {
            // run 35 M: the watch goal's counter step, slot +0x48 + Hood_look, slot +0x58 (Hood_tick 0x6F22D0,
            // 0x6F5E9x..): no order any more or another head after slot +0x58 -> the end of Hood_tick
            p.body.counter = p.body.counter.wrapping_add(1);
            if p.body.counter & 0x1F == 0 {
                super::hood_goals::prune_and_look(p, w, r);
            }
            if p.body.counter.wrapping_add(8) & 0xF == 0 && !slot_58_keeps_head(p, w, r, 12) {
                return;
            }
            let next = {
                let mut ctx = r.ctx(w);
                ctx.own = Some(p.order.is_some());
                goals::hood_watch_rest(&mut p.body, &mut p.goals, &mut ctx)
            };
            if next == goals::HoodNext::HoodBase {
                hoodbase_tick(p, w, r);
            }
        }
        13 => super::melee::hood_phase7(p, w, r),
        10 => {
            for s in &mut p.body.seen {
                *s = s.saturating_sub(1);
            }
            super::hood_goals::hood_vehicle_tick(p, w, r);
        }
        15 => {
            let mut ctx = r.ctx(w);
            ctx.own = Some(p.order.is_some());
            goals::hood_kind15_tick(&mut p.body, &mut p.goals, &mut ctx);
        }
        _ => hoodbase_tick(p, w, r),
    }
}

/// `Hood1C_tick` 0x4C3DD0 (gangsters; the order engine is in [`super::order_steps`]).
pub fn gangster_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    wrap_frames(&mut p.body, r.d);
    if p.body.life != 0 && p.body.life != 4 {
        hood_tick(p, w, r);
        return;
    }
    // +0x150 bit 0 (Hood1C_tick 0x4C3DD0, not in life state 4): `Actor_drop_dead_links` 0x5A3F10 on himself, slot +0x58, then
    // only the squad tick (run 30 J: tick 4, gangsters with this bit got return-to-base orders in Rust)
    // run 35 D2: lieutenants (type 0x1F, `Type1F.base` = the 0x1C layout) too: a hum2 lieutenant running his own
    // business (`Order_own_business_step` 0x4CC070 phase 2 sets the bit) pushed a stop goal and drew in Rust (week 2
    // tick 952)
    let b150 = match &w.obj(p.id).data {
        ObjData::T1C(t) => t.b_0,
        ObjData::T1F(t) => t.base.b_0,
        _ => 0,
    };
    if b150 & 1 != 0 && p.body.life != 4 {
        super::actor_message::drop_dead_links_world(w, p.id);
        slot_58(p, w, r);
        if p.body.flags & 0x80000 != 0 {
            squad_tick(p, w, r);
        }
        return;
    }
    if p.body.counter & 0x1F == 0 {
        slot_a0(p, w, r);
    }
    if p.body.counter.wrapping_add(0x10) & 0x3F == 0 {
        // Hood_week_fix_refs 0x6F9680 on himself + slot +0x54 of each squad hood (0x4C3EBC): he is written back
        // first and reloaded after, so the repairs of his own fields (sender, current route) are kept
        r.store(w, p);
        let _ = super::hood_fix_refs::gangster_tick_fix(w, p.id);
        // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
        r.load_into(w, p.id, p);
    }
    if p.order.is_some() && super::arrest_marker::street_done_with_order(p, w, r) {
        return;
    }
    if p.order.is_none() {
        // the street-order states (+0x150 bits 2..3); then, as every path of 0x4C4BCD.., the squad tick 0x4C3E45
        super::arrest_marker::street_no_order(p, w, r);
        if p.body.flags & 0x80000 != 0 {
            squad_tick(p, w, r);
        }
        return;
    }
    let Some(kind) = p.goals.front().map(Goal::kind) else {
        // the order's step function, then (`goto` 0x4C4C0E's default, run 34 AE: a busy week's lieutenant with a
        // finished stand order skipped his squad) the squad tick like every other path
        super::order_steps::step(p, w, r);
        if p.body.flags & 0x80000 != 0 {
            squad_tick(p, w, r);
        }
        return;
    };
    let speed = w.game.city.g_16d8.max(1);
    match kind {
        1 => {
            let g = p.goals.front().unwrap();
            if g.b[0xA] != 0 && p.order.as_ref().is_some_and(|o| o.f_10 != 4) && super::order_steps::squad_ready(w, p.id) {
                p.goals.front_mut().unwrap().set_i16(8, 1);
            }
            hood_tick(p, w, r);
        }
        6 => {
            let n0 = p.goals.len();
            if p.body.counter % 12 == 0 {
                // slot +0x48 (prune the seen list) and the look by the head goal 0x6F6E20 (run 35 B: was a stub;
                // busy week Week 25.011 tick 5028 / sadasd.01 tick 4736: a tailing lieutenant spots enemies)
                super::hood_goals::prune_and_look(p, w, r);
            }
            let mut reused = false;
            if p.body.counter.wrapping_add(8) & 0xF == 0 {
                let before = super::goal_pool::watch(p.id);
                slot_58(p, w, r);
                reused = super::goal_pool::finish(before);
            }
            // run 35 B: no order any more, or the head is no longer the tail goal read before (the original compares
            // the goal pointer; here: the list length and the head's kind) -> return at once (`goto` 0x4C3FA9):
            // neither `Gangster_tail_tick` 0x5DE910 nor the squad tick
            if p.order.is_none() {
                return;
            }
            // run 37 A: the same pointer can also be a new goal in the freed block of the old head (tick::goal_pool:
            // a flight in slot +0x58 whose flee goal got the tail goal's block): `Gangster_tail_tick` then runs on
            // that goal (busy week sadasd.01 tick 8686, lieutenant 0x1846: the flee goal is popped)
            let new_in_old_block = reused && p.goals.front().is_some_and(|g| g.kind() == 5);
            if new_in_old_block {
                super::tail::gangster_tail_tick_other(p, w, r);
                return;
            }
            if p.goals.len() != n0 || p.goals.front().is_none_or(|g| g.kind() != 6) {
                return;
            }
            super::tail::gangster_tail_tick(p, w, r);
        }
        7 => {
            // run 35 M: slot +0x48 + Hood_look and slot +0x58 (Hood1C_tick 0x4C3DD0 case 7; another head or no
            // order after slot +0x58 -> `goto` 0x4C3FA9: no squad tick), then the search
            if !scan_looks(p, w, r, true) {
                return;
            }
            let fix = r.opts.fix_gs1;
            let mut ctx = r.ctx(w);
            ctx.own = Some(p.order.is_some());
            goals::scan_rest(&mut p.body, &mut p.goals, &mut ctx, true, fix, &mut scan_search);
            let _ = speed;
        }
        10 => super::hood_goals::gangster_vehicle_tick(p, w, r),
        13 => super::melee::gangster_phase7(p, w, r),
        _ => hood_tick(p, w, r),
    }
    if p.body.flags & 0x80000 != 0 {
        squad_tick(p, w, r);
    }
}

/// The end of `Hood1C_tick` 0x4C3DD0 when `+0x64` bit 19 is set (a gangster runs his own squad): for each hood
/// of his list `+0x114` (removal-safe walk): a killed one (life state 2) is taken out of the squad and added to
/// the game list `+0x24` (unique); the others get their slot `+0x4C`. The gangster is written back first and
/// re-read afterwards (the hoods see and change the stored gangster).
fn squad_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    r.store(w, p);
    let mut squad: Vec<ObjId> = w.obj(p.id).child_list("hoods").to_vec();
    squad_cursor_take(p.id);
    let mut i = 0;
    while i < squad.len() {
        let h = squad[i];
        i += 1;
        if w.is_removed(h) || !w.obj(p.id).child_list("hoods").contains(&h) {
            continue;
        }
        if w.obj(h).data.life_state() == Some(2) {
            if let Some(c) = w.obj_mut(p.id).children.iter_mut().find(|c| c.field == "hoods") {
                c.ids.retain(|&x| x != h);
            }
            w.list_add_unique(crate::world::GameList::Objects, h);
        } else {
            tick_object(w, h, r);
            // the squad's list cursor `+0x11C` / `+0x130` is shared: a loop over the same list inside the member's
            // tick (Hood_commit_crime 0x4DB700 on this leader, Gangster_attack 0x4C8520 on his group) leaves it at
            // the end, and the squad tick stops; left on a member, the squad tick goes on after that member
            match squad_tick_cursor_action(r.opts.fix_gq10, squad_cursor_take(p.id)) {
                SquadTickCursorAction::Keep => {}
                SquadTickCursorAction::End => break,
                SquadTickCursorAction::After(x) => {
                    let now = w.obj(p.id).child_list("hoods");
                    let Some(k) = now.iter().position(|&m| m == x) else { break };
                    squad = now[k + 1..].to_vec();
                    i = 0;
                }
            }
        }
    }
    // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
    r.load_into(w, p.id, p);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SquadTickCursorAction {
    Keep,
    End,
    After(ObjId),
}

pub(crate) fn squad_tick_cursor_action(fix_gq10: bool, cursor: Option<Option<ObjId>>) -> SquadTickCursorAction {
    if fix_gq10 {
        return SquadTickCursorAction::Keep;
    }
    match cursor {
        None => SquadTickCursorAction::Keep,
        Some(None) => SquadTickCursorAction::End,
        Some(Some(id)) => SquadTickCursorAction::After(id),
    }
}

thread_local! {
    /// Leaders whose squad cursor a nested walk moved: `None` = at the end, `Some(m)` = on member `m`.
    static SQUAD_CURSOR: std::cell::RefCell<Vec<(ObjId, Option<ObjId>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A gangster's / lieutenant's squad list `+0x114` has one shared iterator (cursor `+0x11C`, started flag `+0x130`);
/// a function that walks the whole list with it (`Hood_commit_crime` 0x4DB700: the cop-killer bump, the suspicion
/// and the perpetrators loops; `Gangster_attack` 0x4C8520: the target group's members and the attacker's own hoods)
/// leaves it at the end (`+0x11C` = 0, `+0x130` = 1). The squad tick of
/// `Hood1C_tick` 0x4C3DD0 (loop 0x4C53F3) then finds no next member and ends: busy week sadasd.01 tick 8834, hood
/// 0x1333 of lieutenant 0x1330 kills a detective, `Hood_report_kill` -> `Hood_commit_crime` on the lieutenant,
/// and the emulator ticks none of the lieutenant's four other squad hoods (0x1315 0x1332 0x131C 0x1331).
pub fn squad_cursor_to_end(leader: ObjId) {
    squad_cursor_set(leader, None);
}

/// A nested walk that stopped with `leader`'s cursor on member `m` (`Gangster_attack` 0x4C8520 with its 10 targets
/// found before the end of the list): the squad tick's step then goes on with the member after `m`.
pub fn squad_cursor_at(leader: ObjId, m: ObjId) {
    squad_cursor_set(leader, Some(m));
}

fn squad_cursor_set(leader: ObjId, at: Option<ObjId>) {
    SQUAD_CURSOR.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|&(l, _)| l != leader);
        s.push((leader, at));
    });
}

/// Where a nested walk left `leader`'s squad cursor since the last call (and forgets it); `None` = not moved.
/// Public for the emulator golden of `Gangster_attack` (tests/run53b_goldens.rs).
pub fn squad_cursor_take(leader: ObjId) -> Option<Option<ObjId>> {
    SQUAD_CURSOR.with(|s| {
        let mut s = s.borrow_mut();
        let i = s.iter().position(|&(l, _)| l == leader)?;
        Some(s.remove(i).1)
    })
}

/// Runs a class's tick method (slot `+0x4C`) on one object of the world. Returns false for classes without a
/// person part.
pub fn tick_object(w: &mut World, id: ObjId, r: &mut PeopleRun) -> bool {
    if w.is_removed(id) {
        return false;
    }
    // run 62 b: the classes whose tick does not use the loaded person ([`tick_loaded`]) are not loaded (the load
    // only reads; it fails exactly when the object has no civilian part)
    let o = w.obj(id);
    if matches!(o.class, Class::T18 | Class::T11 | Class::T12 | Class::T13 | Class::T14 | Class::T21 | Class::T22) {
        if o.data.civilian().is_none() {
            return false;
        }
        if o.class != Class::T18 {
            r.stubs.hit("police / FBI person tick (helper patrol)");
        }
        return true;
    }
    // run 61 b: the person is loaded into a pooled `Person` (its goal list and order head keep their allocations
    // from one tick object to the next; the nested ticks of a lieutenant's people take their own)
    let mut p = match w.person_pool.0.pop() {
        Some(mut p) => {
            if !r.load_into(w, id, &mut p) {
                w.person_pool.0.push(p);
                return false;
            }
            p
        }
        None => match r.load(w, id) {
            Some(p) => Box::new(p),
            None => return false,
        },
    };
    let ran = tick_loaded(w, id, r, &mut p);
    w.person_pool.0.push(p);
    ran
}

/// A walk over the people `ids` is at `ids[k]`: asks the CPU for the memory [`Person::load_into`] will read for the
/// next ones (run 63 a: the load was mostly waiting for the object, its data box, its links and its route steps, one
/// after the other). Only a hint: it reads through `&World` and changes nothing; stages, each reading what the one
/// before fetched (the object of `ids[k + 4]`; the data box and links of `ids[k + 3]`; the route steps of
/// `ids[k + 2]`). Run 69 b: the fourth stage (the own lists of the tail steps of `ids[k + 1]`) is gone: it walked
/// the steps of every person, which were often not in yet (it stalled the walk; the bench week 1-5 % faster
/// without it, paired runs on a busy machine).
pub fn prefetch_people(w: &World, ids: &[ObjId], k: usize) {
    let obj = |j: usize| ids.get(j).and_then(|id| w.objects.get(id.index()));
    let lines = |p: *const u8, n: usize| (0..n).step_by(64).for_each(|o| prefetch(p.wrapping_add(o)));
    if let Some(o) = obj(k + 4) {
        prefetch(o);
    }
    // run 73 d: a resident whose live entry holds: its goals instead of the links and steps
    let live = |j: usize| ids.get(j).and_then(|id| w.objects.live().get(id.index(), w.objects.version(id.index())));
    if let Some(o) = obj(k + 3) {
        if let Some(c) = o.data.civilian() {
            lines((c as *const Civilian).cast(), std::mem::size_of::<Civilian>());
        }
        match live(k + 3) {
            Some(g) => {
                let (a, _) = g.as_slices();
                lines(a.as_ptr().cast(), std::mem::size_of_val(a));
            }
            // run 70 c: every line of the links (was the first only: `load_parts`' links loop missed on the rest)
            None => lines(o.links.as_ptr().cast(), std::mem::size_of_val(o.links.as_slice())),
        }
    }
    if let Some(c) = obj(k + 2).and_then(|o| o.data.civilian()) {
        if let Some(r) = &c.base.route {
            if live(k + 2).is_none() {
                lines(r.steps.as_ptr().cast(), std::mem::size_of_val(r.steps.as_slice()));
            }
            prefetch(r.head.grid_28.data.as_ptr());
            prefetch(r.head.grid_38.data.as_ptr());
        }
    }
}

/// Run 82 an: a walk over the actors `ids` (the business owners of [`actor_tick`]) is at `ids[k]`: asks the CPU for
/// the object of `ids[k + 4]` and the data box of `ids[k + 2]` (the tick counter). Only a hint: reads through
/// `&World`, changes nothing.
#[inline]
pub fn prefetch_actors(w: &World, ids: &[ObjId], k: usize) {
    if let Some(o) = ids.get(k + 4).and_then(|id| w.objects.get(id.index())) {
        prefetch(o);
    }
    if let Some(ObjData::Actor(a)) = ids.get(k + 2).and_then(|id| w.objects.get(id.index())).map(|o| &o.data) {
        prefetch(&**a);
    }
}

/// Run 69 f: a walk over the people `ids` is at `ids[k]`: for `ids[k + 1]` near a tile edge (its sub-tile position
/// within [`WALK_EDGE`] of the edge its facing points to), asks the CPU for what a tile change reads: the new map
/// tile (`walk_tick`'s `ctx.tile`) and the grid cells of the old and new tile lists (the leave / join of the tile
/// sync). Reads only the data box (asked for two people ahead by [`prefetch_people`]): the position and facing, not
/// the route (its steps were often not in yet). Only a hint: reads through `&World`, changes nothing.
pub fn prefetch_walk(w: &World, map: &Map, ids: &[ObjId], k: usize) {
    let Some(c) = ids.get(k + 1).and_then(|id| w.objects.get(id.index())).and_then(|o| o.data.civilian()) else { return };
    let e = &c.base.base.base;
    let Some(&(dx, dy)) = walk_dirs().get(usize::from(e.f_0e)) else { return };
    let p = &e.pos;
    let near = |d: i8, sub: u8| {
        if d > 0 && sub >= 0x60 - WALK_EDGE {
            1
        } else if d < 0 && sub < WALK_EDGE {
            -1
        } else {
            0
        }
    };
    let (nx, ny) = (p.x.wrapping_add(near(dx, p.f_4)), p.y.wrapping_add(near(dy, p.f_5)));
    if (nx, ny) == (p.x, p.y) {
        return;
    }
    if let Some(t) = map.tile(nx.into(), ny.into()) {
        prefetch(t);
    }
    w.tile_people.prefetch_cell(p.x, p.y);
    w.tile_people.prefetch_cell(nx, ny);
}

/// [`prefetch_walk`]: how close (sub-tile units of 0x60) to the edge a walker's next tile is asked for.
const WALK_EDGE: u8 = 0x18;

/// [`prefetch_walk`]: the unit direction of each 8-way facing byte (the inverse of [`goals::facing8`]).
fn walk_dirs() -> &'static [(i8, i8); 8] {
    static D: std::sync::OnceLock<[(i8, i8); 8]> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let mut d = [(0, 0); 8];
        for vx in -1..=1 {
            for vy in -1..=1 {
                if let Some(e) = d.get_mut(usize::from(goals::facing8(vx, vy).0)) {
                    if (vx, vy) != (0, 0) {
                        *e = (vx as i8, vy as i8);
                    }
                }
            }
        }
        d
    })
}

#[inline(always)]
pub(crate) fn prefetch<T>(p: *const T) {
    #[cfg(target_arch = "x86_64")]
    #[allow(unused_unsafe)]
    // SAFETY: a prefetch is a hint that never faults, whatever the address
    unsafe {
        std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p as *const i8)
    };
    #[cfg(not(target_arch = "x86_64"))]
    let _ = p;
}

/// [`World::person_pool`]: [`tick_object`]'s spare people (run 61 b; boxed since run 64 a, so taking one out and
/// putting it back moves a pointer, not the person).
#[derive(Default)]
pub struct PersonPool(Vec<Box<Person>>);

impl PersonPool {
    /// Run 65 a: [`Person::load`] of `id` into a spare person of [`World::person_pool`] ([`Person::load_into`]: the
    /// same person in reused allocations; `GX_PERSON_VERIFY=1` checks it). `None` for no person (the spare goes
    /// back). Hand it back with [`PersonPool::put`] (a person not handed back is only dropped).
    pub fn load(w: &mut World, id: ObjId) -> Option<Box<Person>> {
        match w.person_pool.0.pop() {
            Some(mut p) => {
                if Person::load_into(w, id, &mut p) {
                    Some(p)
                } else {
                    w.person_pool.0.push(p);
                    None
                }
            }
            None => Person::load(w, id).map(Box::new),
        }
    }

    /// A person of [`PersonPool::load`] back to the pool.
    pub fn put(w: &mut World, p: Box<Person>) {
        w.person_pool.0.push(p);
    }
}

impl Clone for PersonPool {
    fn clone(&self) -> Self {
        PersonPool::default()
    }
}

impl std::fmt::Debug for PersonPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("..")
    }
}

/// [`tick_object`] on the loaded person `p` (= object `id`).
fn tick_loaded(w: &mut World, id: ObjId, r: &mut PeopleRun, p: &mut Person) -> bool {
    let class = w.obj(id).class;
    match class {
        Class::T18 => return true,
        Class::Civilian | Class::T15 | Class::T16 | Class::T20 => civilian_tick(p, w, r),
        Class::Hood => hood_tick(p, w, r),
        Class::T1C => gangster_tick(p, w, r),
        Class::T1A => super::accountant_orders::tick(p, w, r),
        Class::T1B => super::lawyer_orders::tick(p, w, r),
        Class::T1F => {
            lieutenant_tick(p, w, r);
        }
        Class::Gang => hoodbase_tick(p, w, r),
        Class::T19 => {
            let leader = w.obj(id).link("+0x70").and_then(Ref::obj);
            super::groups::person19_tick(p, w, r, leader)
        }
        Class::T23 => super::groups::group23_tick(p, w, r),
        Class::T24 => super::groups::walker24_tick(p, w, r),
        Class::T11 | Class::T12 | Class::T13 | Class::T14 | Class::T21 | Class::T22 => {
            r.stubs.hit("police / FBI person tick (helper patrol)");
            return true;
        }
        _ => return false,
    }
    r.store(w, p);
    true
}

/// `Hood1F_tick` 0x496DF0: the schedule hour (`+0x244`, verified), the reschedule stub, `+0x178` = 1 while he
/// ticks; unless killed: his own gangster tick when he leads his group himself (`+0xC0` = self), else `Hood_tick`
/// when his leader `+0xC0` is ticking (`+0x178`); then his people: the hoods of `+0x1A0`, the gangsters of
/// `+0x1C0` (their `+0xC0` set to him first) and every schedule slot person (`+0x248`, `+0x240` slots) that is a
/// plain hood (0x1D) without a gangster (`+0xBC`).
pub(crate) fn lieutenant_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let c = &w.game.city;
    let hour = behaviour::lieutenant_hour(c.g_16dc, c.g_944, 500);
    let mut resched = false;
    if let ObjData::T1F(l) = &mut w.obj_mut(p.id).data {
        l.f_244 = hour;
        if l.f_179 != 0 {
            resched = true;
            l.f_179 = 0;
        }
        l.f_178 = 1;
    }
    if resched {
        // Lieutenant_reschedule 0x496310 may queue orders on the lieutenant himself: write him back first
        r.store(w, p);
        let mut out = crate::order_run::Started::default();
        // run 30 M: a plain hood made a squad's gangster there (0x495C00) hands his marker +0x68 to the copy
        let marks = r.markers.week_before(w);
        crate::order_run::reschedule(w, p.id, r.next_order_id, &mut out);
        // in a tick the replaced hoods reach game list `+0x24` as the squads are made (the member-link fix is the
        // weekly turn's)
        crate::actions::flush_retired(w);
        r.markers.week_after(w, marks);
        if let Some(q) = r.load(w, p.id) {
            *p = q;
        }
    }
    if p.body.life != 2 {
        let leader = w.obj(p.id).link("+0xC0").and_then(Ref::obj);
        if leader == Some(p.id) {
            gangster_tick(p, w, r);
        } else if leader.is_some_and(|l| matches!(&w.obj(l).data, ObjData::T1F(t) if t.f_178 != 0)) {
            hood_tick(p, w, r);
        }
    }
    r.store(w, p);
    // 0x496EBA keeps the current +0x1A0 node across the call. Removing the head restarts at the
    // new head. Removing a later hood clears that node's next link (0x6F4037) and ends this walk.
    let mut i = 0;
    while let Some(&h) = w.obj(p.id).child_list("hoods_a").get(i) {
        prefetch_people(w, w.obj(p.id).child_list("hoods_a"), i);
        tick_object(w, h, r);
        let Some(next) = next_lieutenant_hood(w.obj(p.id).child_list("hoods_a"), i, h) else { break };
        i = next;
    }
    // run 30 L: the +0x1C0 walk follows the list's cursor, so a gangster appended during it (a meeting of one of
    // them makes his squad hood a gangster) is ticked in the same walk (emulator: `run25_marker` case lt_tick_m);
    // after one taken out of the list the walk goes on with the one after him
    let mut i = 0;
    while let Some(&g) = w.obj(p.id).child_list("type1c").get(i) {
        prefetch_people(w, w.obj(p.id).child_list("type1c"), i);
        if !w.is_removed(g) {
            let o = w.obj_mut(g);
            o.links.retain(|l| l.field != "+0xC0");
            o.links.push(Link { field: "+0xC0", at: [0; 3], target: Ref::To(p.id) });
            tick_object(w, g, r);
        }
        i = w.obj(p.id).child_list("type1c").iter().position(|&x| x == g).map_or(i, |j| j + 1);
    }
    let mut slots: Vec<(u32, ObjId)> =
        w.obj(p.id).links.iter().filter(|l| l.field == "slots.+0").filter_map(|l| Some((l.at[0], l.target.obj()?))).collect();
    slots.sort();
    for (_, h) in slots {
        if !w.is_removed(h) && w.obj(h).class == Class::Hood && w.obj(h).link("+0xBC").and_then(Ref::obj).is_none() {
            tick_object(w, h, r);
        }
    }
    if let ObjData::T1F(l) = &mut w.obj_mut(p.id).data {
        l.f_178 = 0;
    }
    // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
    r.load_into(w, p.id, p);
}

fn next_lieutenant_hood(list: &[ObjId], i: usize, h: ObjId) -> Option<usize> {
    match list.iter().position(|&x| x == h) {
        Some(j) => Some(j + 1),
        None if i == 0 => Some(0),
        None => None,
    }
}

/// What the gang's reserve-hood walk does after a hood's tick: `place` is his index in the list before the tick,
/// `listed` whether he is still in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WalkStep {
    Next,
    NewHead,
    Stop,
}

fn walk_after_tick(place: Option<usize>, listed: bool) -> WalkStep {
    match (listed, place) {
        (true, _) => WalkStep::Next,
        (false, Some(0)) => WalkStep::NewHead,
        (false, _) => WalkStep::Stop,
    }
}

/// `Gang_tick` 0x6D7C80: `HoodBase_tick` on the boss, slot `+0x4C` of the accountant / lawyer, of the hoods of
/// `+0x13C` / `+0x15C` only in life state 1, dying (BUGS.md GT1; option `fix_gt1`: also 4, burning), of the lieutenants
/// (`+0xFC`, `+0x11C`) and gangsters (`+0x1BC`).
pub fn gang_tick(w: &mut World, gang: ObjId, r: &mut PeopleRun) {
    if let Some(mut p) = r.load(w, gang) {
        hoodbase_tick(&mut p, w, r);
        r.store(w, &p);
    }
    // (draw_probe: the call sites of Gang_tick 0x6D7C80)
    for (f, pc) in [("t1a", 0x6D7C9A), ("t1b", 0x6D7CA9)] {
        let ids: Vec<ObjId> = w.obj(gang).child_list(f).to_vec();
        for (k, &id) in ids.iter().enumerate() {
            prefetch_people(w, &ids, k);
            crate::draw_probe::mark_obj(pc, w, id);
            tick_object(w, id, r);
        }
    }
    for (f, pc) in [("hoods_a", 0x6D7D0C), ("hoods_b", 0x6D7DAC)] {
        let mut ids: Vec<ObjId> = w.obj(gang).child_list(f).to_vec();
        let mut k = 0;
        while k < ids.len() {
            let id = ids[k];
            prefetch_people(w, &ids, k);
            let life = w.obj(id).data.life_state().unwrap_or(0);
            // the original compares with 0x08000000 (dying) and 0x60000000, which the mask can never give (0x6D7CF4 /
            // 0x6D7CFB): GT1 reads the second as 0x20000000 (burning). The dying ones must go on, or they never leave.
            let go = life == 1 || (r.opts.fix_gt1 && life == 4);
            if go {
                crate::draw_probe::mark_obj(pc, w, id);
                let place = w.obj(gang).child_list(f).iter().position(|&x| x == id);
                tick_object(w, id, r);
                // 0x6D7D0C / 0x6D7DAC walk the list with an inline cursor (`+0x164` / `+0x104`), the list cursor of
                // the weekly walks (GW6): a hood that dies in his tick leaves the list. A removed first entry is
                // followed by the new head (the walk goes on in the same tick: seed 11 week 6, seven reserve hoods
                // dying together left in one tick, in list order); a removed entry further down clears the flag
                // `+0x178` / `+0x118` and the walk stops there (a gang's reserve hoods killed together behind a
                // living one died one by one, a slow tick apart, 16177 first). Measured both ways.
                match walk_after_tick(place, w.obj(gang).child_list(f).contains(&id)) {
                    WalkStep::Next => {}
                    WalkStep::NewHead => {
                        ids = w.obj(gang).child_list(f).to_vec();
                        k = 0;
                        continue;
                    }
                    WalkStep::Stop => break,
                }
            }
            k += 1;
        }
    }
    for (f, pc) in [("t1f_a", 0x6D7E2E), ("t1f_b", 0x6D7EAE), ("t1c", 0x6D7EFC)] {
        let ids: Vec<ObjId> = w.obj(gang).child_list(f).to_vec();
        for (k, &id) in ids.iter().enumerate() {
            prefetch_people(w, &ids, k);
            crate::draw_probe::mark_obj(pc, w, id);
            tick_object(w, id, r);
        }
    }
}

/// `Actor_tick` 0x5A40A0 (type 0x0F): the counter; every 64th call slot `+0x48` (`Actor_drop_dead_links`
/// 0x5A3F10 on its seen list `+0x2C..` with the tags `World::actor_tags`: `actor_message::drop_dead_links_world`)
/// and slot `+0x58` (`Actor_deliver_pending` 0x5A3C70: a pending
/// message `+0x48` goes to the actor's handler `Actor_on_message` 0x5A3C90 ([`super::actor_message`]) and is
/// cleared).
pub fn actor_tick(w: &mut World, id: ObjId, r: &mut PeopleRun) {
    // run 82 an: only the counter `+0x44` is written here, which the tile sync does not read
    let o = w.obj_mut_tile_kept(id);
    let due = match &mut o.data {
        ObjData::Actor(a) => super::actor_counter_step(&mut a.tick_counter),
        _ => false,
    };
    if !due {
        return;
    }
    super::actor_message::drop_dead_links_world(w, id);
    let o = w.obj_mut(id);
    if let Some(from) = o.link("+0x48").and_then(Ref::obj) {
        let code = match &o.data {
            ObjData::Actor(a) => a.f_4c,
            _ => 0,
        };
        o.links.retain(|l| l.field != "+0x48");
        super::actor_message::on_message_world(w, r, id, from, code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A free hood and a civilian can both pick the door they are already standing at.
    /// Only the civilian starts an empty route (0x5D25A0, 0x6F65C0).
    #[test]
    fn a_hood_at_the_chosen_door_skips_the_empty_walk() {
        use crate::tick::TickState;
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let hood = w.lists.hoods.iter().copied().find(|&id| w.obj(id).class == Class::Hood).unwrap();
        let resident = w.lists.residents.iter().copied().find(|&id| w.obj(id).class == Class::Civilian).unwrap();

        // One shop, one door. Find the exact spot with a copy of the random state.
        let mut map = Map::from_spec("size 1 1");
        for t in &mut map.tiles {
            t.kind = 0;
        }
        map.blocks[0].density = 255;
        map.quarters[0] = 1;
        map.doors = vec![[32, -1, -1, -1]];
        map.tile_mut(1, 1).unwrap().kind = 3;
        map.tile_mut(1, 1).unwrap().building_type = 0;
        map.tile_mut(0, 1).unwrap().flags28 = 1;
        let start = GameRng::new(1);
        let mut expected = start;
        let mut door = pick_destination(&map, &mut expected, Pos { x: 0, y: 1, sx: 0, sy: 0 }, 20000).unwrap();
        behaviour::walks_run(&mut expected);
        assert!(crate::path::street_door(&map, &mut expected, &mut door));

        let mut st = TickState::new(&w);
        let TickState { anims, actions, sin, vehicle_anims, stubs, next_order_id, opts, unsaved, markers, .. } = &mut st;
        let d = TickData { map: &map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, opts: opts.people, stubs, next_order_id, g_16f0: false, unsaved, markers };
        for id in [hood, resident] {
            let mut p = Person::load(&w, id).unwrap();
            p.order = Some(new_order(r.next_order_id));
            p.body.pos = door;
            w.rng = start;
            new_walk(&mut p, &mut r.ctx(&mut w));
            assert!(p.goals.is_empty());
            if id == resident {
                expected.next();
            }
            assert_eq!(w.rng.seed, expected.seed, "{:?}", w.obj(id).class);
        }
    }

    #[test]
    fn reused_shooting_head_keeps_the_stop_tick() {
        assert!(stop_head_keeps_tick(true, Some(3), true));
        assert!(stop_head_keeps_tick(true, Some(5), true));
        assert!(stop_head_keeps_tick(true, Some(1), false));
        assert!(!stop_head_keeps_tick(true, Some(3), false));
        assert!(!stop_head_keeps_tick(true, None, true));
        assert!(!stop_head_keeps_tick(false, Some(3), true));
    }

    /// `Pos_random_destination` calls the tile virtuals, so a linked kind-3 / 9 part tests its anchor's flags and
    /// busy count. The part's own flags pass, but its anchor has rejected flag 0x40; the first candidate must be
    /// rejected before Building_street_door consumes a random draw.
    #[test]
    fn random_destination_uses_linked_part_anchor_virtuals() {
        let mut map = crate::map::Map::from_spec("size 1 1");
        {
            let mut anchor = map.tile_mut(1, 1).unwrap();
            anchor.kind = 3;
            anchor.bits38 = 0x200;
        }
        {
            let mut part = map.tile_mut(2, 1).unwrap();
            part.kind = 3;
            part.bits38 = 0x800;
            part.anchor = Some((1, 1));
        }
        assert_eq!(map.tile(2, 1).unwrap().bits38, 0x800);
        assert_eq!(map.virtual_tile(2, 1).unwrap().bits38, 0x200);

        // The first two position draws are (2, 1); threshold + x + y consume exactly three draws.
        let mut rng = crate::rng::GameRng::new(65);
        assert_eq!(pick_destination(&map, &mut rng, Pos { x: 0, y: 0, sx: 0, sy: 0 }, 1), None);
        assert_eq!(rng.seed, 0x8AC9_807A, "a rejected anchor flag must skip the door RNG draws");
    }

    #[test]
    fn lieutenant_hood_walk_stops_only_after_removing_a_later_member() {
        let [a, b, c] = [ObjId(1), ObjId(2), ObjId(3)];
        assert_eq!(next_lieutenant_hood(&[b, c], 0, a), Some(0));
        assert_eq!(next_lieutenant_hood(&[a, c], 1, b), None);
        assert_eq!(next_lieutenant_hood(&[a, b, c], 1, b), Some(2));
        assert_eq!(next_lieutenant_hood(&[b, c], 1, b), Some(1));
    }

    /// The reserve-hood walk of `gang_tick` follows a removed first entry and stops after any other removed one.
    #[test]
    fn reserve_walk_follows_only_a_removed_head() {
        assert_eq!(walk_after_tick(Some(0), false), WalkStep::NewHead);
        assert_eq!(walk_after_tick(Some(3), false), WalkStep::Stop);
        assert_eq!(walk_after_tick(None, false), WalkStep::Stop);
        assert_eq!(walk_after_tick(Some(0), true), WalkStep::Next);
        assert_eq!(walk_after_tick(Some(2), true), WalkStep::Next);
    }

    /// GQ10's correction prevents a nested list walk from hijacking the outer squad tick iterator.
    #[test]
    fn gq10_nested_squad_walk_only_overrides_original_iterator_when_unfixed() {
        let member = ObjId(42);
        assert_eq!(squad_tick_cursor_action(false, None), SquadTickCursorAction::Keep);
        assert_eq!(squad_tick_cursor_action(false, Some(None)), SquadTickCursorAction::End);
        assert_eq!(squad_tick_cursor_action(false, Some(Some(member))), SquadTickCursorAction::After(member));
        assert_eq!(squad_tick_cursor_action(true, None), SquadTickCursorAction::Keep);
        assert_eq!(squad_tick_cursor_action(true, Some(None)), SquadTickCursorAction::Keep);
        assert_eq!(squad_tick_cursor_action(true, Some(Some(member))), SquadTickCursorAction::Keep);
    }

    /// `Actor_copy` 0x5A18C0's `+0x24` mask: bits 20-23 (tipped flags) and 30-31 (age) are not copied; the life
    /// state (27-29), bits 24-26, the lower fields and bit 15 are.
    #[test]
    fn actor_copy_keeps_only_the_copied_bit_fields() {
        let mut b = [0xFFu8; 13];
        actor_copy_bits_24(&mut b);
        let mut want = [0xFFu8; 13];
        want[8] = 0xF0;
        want[9] = 0xFC;
        assert_eq!(b, want);
        // a person whose source had only the tipped flag / age set comes out with nothing there
        let mut b = [0u8; 13];
        b[8] = 0x0F;
        b[9] = 0x03;
        actor_copy_bits_24(&mut b);
        assert_eq!(b, [0u8; 13]);
        // short / scenario layouts do not panic
        let mut b = vec![0xFF, 0xFF];
        actor_copy_bits_24(&mut b);
        assert_eq!(b, vec![0xFF, 0xFF]);
    }

    /// `HoodBase_tick` 0x460AE0: no order, nothing; a car goal, the vehicle part; else `Civilian_tick`.
    #[test]
    fn hoodbase_tick_needs_an_order() {
        assert_eq!(hoodbase_step(false, None), HoodBaseStep::Nothing);
        assert_eq!(hoodbase_step(false, Some(10)), HoodBaseStep::Nothing);
        assert_eq!(hoodbase_step(false, Some(1)), HoodBaseStep::Nothing);
        assert_eq!(hoodbase_step(true, Some(10)), HoodBaseStep::Vehicle);
        assert_eq!(hoodbase_step(true, Some(1)), HoodBaseStep::Civilian);
        assert_eq!(hoodbase_step(true, None), HoodBaseStep::Civilian);
    }

    /// 0x5D25A0 + `Order_reset` 0x568810: the person's order takes the walk's fresh head whole (ids, flags, the
    /// constructor's defaults), not only the walk's fields.
    #[test]
    fn new_walk_order_takes_the_fresh_head() {
        let mut serial = 100i16;
        let mut old = new_order(&mut serial);
        set_order_flags(&mut old, 0xFFFF);
        (old.f_10, old.f_24, old.f_48, old.f_08) = (7, 3, 1, 9);
        let mut next = 500i16;
        let fresh = new_order(&mut next);
        assert_eq!(next, 501);
        let dest = crate::behaviour::Pos { x: 10, y: 20, sx: 0x18, sy: 0x48 };
        walk_order_reset(&mut old, fresh.clone(), true, dest);
        assert_eq!((old.f_04, old.f_06), (500, 500));
        assert_eq!(order_flags(&old), 0x410);
        assert_eq!((old.f_10, old.f_24, old.f_48, old.f_08), (0, fresh.f_24, fresh.f_48, fresh.f_08));
        assert_eq!(old.pos_14, pos_to(dest));
        assert_eq!(old.pos_4a, fresh.pos_4a);
        let mut walk = new_order(&mut next);
        walk_order_reset(&mut walk, new_order(&mut next), false, dest);
        assert_eq!((order_flags(&walk), walk.f_04), (0x400, 502));
    }

    /// `tick/territory_gold.txt` (tools/territorycases.py: the original 0x462820 in the emulator).
    #[test]
    fn territory_matches_the_original() {
        let text = include_str!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/territory_gold.txt"));
        if text.trim().is_empty() {
            eprintln!("skipped: no territory goldens here (tools/territorycases.py)");
            return;
        }
        let mut n = 0;
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let p: Vec<&str> = line.split_whitespace().collect();
            let (gw, gh): (i32, i32) = (p[1].parse().unwrap(), p[2].parse().unwrap());
            let grids: Vec<Vec<bool>> = p[3].split(',').map(|g| g.bytes().map(|b| b == b'1').collect()).collect();
            let (x, y): (i16, i16) = (p[4].parse().unwrap(), p[5].parse().unwrap());
            let seen: Vec<u8> = p[6].split(',').map(|v| v.parse().unwrap()).collect();
            let mut f98: u8 = p[7].parse().unwrap();
            let c: Vec<u32> = p[8].split(',').map(|v| v.parse().unwrap()).collect();
            let mut counts = [c[0], c[1], c[2], c[3]];
            let in_area = |g: usize, x: i16, y: i16| {
                let (bx, by) = (i32::from(x) / 5, i32::from(y) / 5);
                bx >= 0 && by >= 0 && bx < gw && by < gh && grids[g][(by * gw + bx) as usize]
            };
            update_territory(x, y, &mut f98, [seen[0], seen[1], seen[2], seen[3], 0, 0, 0, 0], in_area, &mut counts);
            assert_eq!(f98, p[9].parse::<u8>().unwrap(), "{}", p[0]);
            let want: Vec<u32> = p[10].split(',').map(|v| v.parse::<i64>().unwrap() as u32).collect();
            assert_eq!(counts.to_vec(), want, "{}", p[0]);
            n += 1;
        }
        assert_eq!(n, 40);
    }

    #[test]
    fn saved_bit_fields_round_trip() {
        let b = [1, 0, 0x15, 5, 1, 0, 6, 1, 0, 1, 1, 3];
        let v = flags64_from_saved(&b);
        assert_eq!(v, 1 | 0x15 << 2 | 5 << 8 | 1 << 11 | 6 << 13 | 1 << 16 | 1 << 18 | 1 << 19 | 3 << 20);
        assert_eq!(flags64_to_saved(v), b);
        for v in [0u16, 0x8000, 0x7C00, 0x0FFF, 0xFFFF, 0x1234] {
            assert_eq!(crate::orders::OrderFlags::from_saved(order_flags_to_saved(v)).0, v);
        }
    }

    #[test]
    fn goal_template_is_goal_new() {
        for k in 0..=255u8 {
            assert_eq!(goal_template(k), Goal::new(k).b, "kind {k}");
        }
    }

    #[test]
    fn steps_round_trip() {
        use formats::save::objects::Pos as SPos;
        let p = SPos { x: 3, y: 4, f_4: 5, f_5: 6 };
        let steps = vec![
            Step { kind: 1, args: StepArgs::A { f_08: 300, f_0a: 1 }, f_4: 0 },
            Step { kind: 2, args: StepArgs::B { f_08: 1, f_09: 0xFF, f_10: 1, f_11: 0, pos: p.clone() }, f_4: 1 },
            Step { kind: 3, args: StepArgs::C { f_0c: 2, f_0d: 3, pos: p.clone() }, f_4: 0 },
            Step { kind: 8, args: StepArgs::H { pos: p.clone(), f_0e: 1, f_0f: 2, f_10: 3 }, f_4: 0 },
            Step { kind: 13, args: StepArgs::M { f_0c: 7, f_0d: 1, bits_a: 9, f_0e: 4, bits_b: 1, bits_c: 0xFB, f_0f: 2, bits_d: 5 }, f_4: 0 },
            Step { kind: 6, args: StepArgs::F { bits_18: 0x9D, f_1c: 2, pos: p, steps: vec![Step { kind: 7, args: StepArgs::G { f_08: 1, f_09: 2 }, f_4: 0 }] }, f_4: 0 },
        ];
        for s in &steps {
            let back = step_from_goal(&goal_from_step(s));
            if let (StepArgs::M { bits_c, .. }, StepArgs::M { bits_c: c2, .. }) = (&s.args, &back.args) {
                // bit 2 of the saved byte is overwritten by bit 1 when loading
                assert_eq!(c2 & !4, bits_c & !4);
                assert_eq!(goal_from_step(&back), goal_from_step(s));
                continue;
            }
            if let StepArgs::F { bits_18, .. } = &s.args {
                let StepArgs::F { bits_18: b2, .. } = &back.args else { panic!() };
                // bit 6 of the saved byte is not loaded
                assert_eq!(b2 & !0x40, bits_18 & !0x40);
                continue;
            }
            assert_eq!(&back, s);
        }
        assert_eq!(goal_from_step(&steps[2]).pos(0xE), Pos { x: 3, y: 4, sx: 5, sy: 6 });
    }
}

#[cfg(test)]
mod flag_pack_tests {
    use super::*;

    /// The order head's flag word and its two saved bytes (`OrderFlags::from_saved`, `Order_read` 0x566C60): the
    /// permutation is not a byte swap, so a transposed bit silently changes what a step reads. The round trip must
    /// hold for every word.
    #[test]
    fn order_flags_round_trip_every_word() {
        for v in 0u32..=0xFFFF {
            let v = v as u16;
            let bytes = order_flags_to_saved(v);
            assert_eq!(crate::orders::OrderFlags::from_saved(bytes).0, v, "flags {v:#06x}");
        }
        // the two saved bytes of a few words, from the bit table in `OrderFlags::from_saved`
        assert_eq!(order_flags_to_saved(0), [0, 0]);
        assert_eq!(order_flags_to_saved(0x8000), [0, 0x80]);
        assert_eq!(order_flags_to_saved(0x0001), [0x40, 0]);
        assert_eq!(order_flags_to_saved(0x0020), [0x08, 0]);
    }

    /// The person flag word and its 12 saved bytes (`FLAGS64`): every field's bits land in its own byte and the
    /// round trip holds for every value.
    #[test]
    fn person_flags_round_trip() {
        for v in [0u32, 1, 3, 0x1F, 0xFFFF, 0x12_3456, u32::MAX] {
            let b = flags64_to_saved(v);
            // the masked bits survive; bits the 12 bytes cannot hold are dropped
            let mask: u32 = FLAGS64.iter().fold(0, |m, &(at, n)| m | (((1u32 << n) - 1) << at));
            assert_eq!(flags64_from_saved(&b), v & mask, "flags {v:#x}");
        }
        assert_eq!(flags64_to_saved(u32::MAX), [1, 1, 0x1F, 7, 1, 1, 7, 1, 1, 1, 1, 3]);
    }
}
