// SPDX-License-Identifier: GPL-3.0-or-later
//! Close combat (run 20, piece M; docs/systems/combat.md "Melee"): `Melee_attack` 0x465330 (the attacker's set-up
//! of one blow), `Melee_receive` 0x465C20 (the defender's reaction, run from the 0x11 message), `Melee_step_back`
//! 0x466240, `Gangster_find_fight_partner` 0x4E1260 and the two squad tests of the gangsters' phase 7 (0x4E1AC0,
//! 0x4E2630). The goal engine (`goals::melee_tick`) calls them through [`goals::GoalCtx`]; the hood / gangster ticks call
//! [`hood_phase7`] / [`gangster_phase7`].
//!
//! Fight-goal layout (kind 13, `+8` opponent): `+0xC` phase, `+0xD` attack type (CART row; after a reaction the
//! result id), `+0xE` timer (trigger frame / frame count), `+0xF` result index, `+0x10` flags: bit 0 from the
//! front, bit 1 step back, bits 3-7 facing, bit 8 the attack's own `miss turns` bit, bit 9 hit, bits 10-13
//! health, bits 14-15 stance (0 standing, 1 / 2 hit / down, 3).
//!
//! Golden: `crates/sim/tests/melee_golden.rs` (EmuSteps on "Week 25.011", `tools/meleecases.py`).

use super::goals::{self, Body, Goal, GoalQueue};
use super::people::{self, handle, obj_of, Person, PeopleRun, TickData, WorldCtx};
use crate::behaviour::Pos;
use crate::combat::{self, Defender};
use crate::world::{ObjId, Ref, World};

fn face5(fl: u32) -> u8 {
    ((fl >> 3) & 0x1F) as u8
}

fn set_face(fl: u32, d: u8) -> u32 {
    ((u32::from(d) << 3) ^ fl) & 0xF8 ^ fl
}

fn stance(fl: u32) -> u32 {
    (fl & 0xC000) >> 14
}

fn diff(a: u8, b: u8) -> u8 {
    if a < b {
        b - a
    } else {
        a - b
    }
}

/// The offset table of the step-aside around a downed opponent (by his facing 0..7; others none).
fn around(face: u8) -> (i8, i8) {
    match face {
        0 => (-1, 1),
        1 => (-1, 0),
        2 => (-1, -1),
        3 => (0, -1),
        4 => (1, -1),
        5 => (1, 0),
        6 => (1, 1),
        7 => (0, 1),
        _ => (0, 0),
    }
}

fn add_sub(p: &mut Pos, dx: i8, dy: i8, k: i8) {
    p.sx = p.sx.wrapping_add(dx.wrapping_mul(k));
    p.sy = p.sy.wrapping_add(dy.wrapping_mul(k));
}

/// The attacker's bytes weapon `+0xC4`, fists `+0xAD`, knives `+0xB4` (`Melee_hit_check` 0x465150 and the pistol
/// special of `Melee_attack` read these offsets of any person). Hoods / gangsters: their hood record. Accountants
/// (0x1A, 0x110 bytes): `+0xAC` is the car pointer and `+0xB0..+0xF0` the tax-cut history (16 x i32), so `+0xB4` =
/// history byte 4 and `+0xC4` = history byte 0x14; `+0xAD` is byte 1 of the car's heap address: 0 without a car,
/// with one the original's value depends on where its heap put the car (not game state, not saved: it differs between
/// runs of the original itself), taken as 0 (run 51 a: decided, nothing to verify). Everyone else 0: a civilian (0x10, 0x70 bytes) or actor
/// reads past the end of its heap block (garbage in the original), type 0x1B's layout there is not known.
fn fighter(w: &World, id: ObjId) -> (u8, u8, u8) {
    if let crate::world::ObjData::T1A(a) = &w.obj(id).data {
        return (a.tax_cut_history[0x14], 0, a.tax_cut_history[4]);
    }
    super::hood_goals::hood(&w.obj(id).data).map_or((0, 0, 0), |h| (h.weapon, h.skills[1], h.skills[8]))
}

fn defender(w: &World, id: ObjId, class: u8) -> Defender {
    match class {
        0x11 | 0x13 => {
            let lb = crate::patrol::officer::law_bytes(w, id);
            Defender::Law { f70: lb[0], dodge: lb[2] }
        }
        0x1C | 0x1D | 0x1F => Defender::Hood { stealth: super::hood_goals::hood(&w.obj(id).data).map_or(0, |h| h.skills[4]) },
        _ => Defender::Other,
    }
}

fn link(w: &World, id: ObjId, f: &str) -> Option<ObjId> {
    w.obj(id).link(f).and_then(Ref::obj)
}

/// Slot `+0x80` of the fighter himself inside the goal code: hoods `Hood_start_goal` 0x6F65C0 (a shoot goal of a
/// hood without a gun is dropped; a non-shoot head with weapon = body set puts the body set back to 7 / 0), then
/// `Person_start_goal` 0x5D7110.
fn start_own(ctx: &mut WorldCtx, b: &mut Body, q: &mut GoalQueue) {
    if matches!(b.class, 0x1C | 0x1D | 0x1F) {
        let wpn = obj_of(b.me).map_or(0, |id| fighter(ctx.w, id).0);
        if q.front().is_some_and(|g| g.kind() == 3) && !matches!(wpn, 1 | 2 | 3 | 9 | 10) {
            q.pop_front();
        }
        if q.is_empty() {
            return;
        }
        if q.front().is_some_and(|g| g.kind() != 3) && wpn == b.body {
            b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
        }
    } else if matches!(b.class, 0x11..=0x14) {
        ctx.stubs.hit("melee: officer slot +0x80 inside the goal code (Person_start_goal used)");
    }
    goals::start_goal(b, q, true, ctx);
}

fn face_to(ctx: &WorldCtx, b: &mut Body, to: Pos) {
    let (d, d2) = goals::face_dirs(ctx.d.anims.dirs(b.anim), b.pos, to);
    b.dir = d;
    b.dir2 = d2;
}

// ------------------------------------------------------------------------------------------------------------
// Melee_attack 0x465330
// ------------------------------------------------------------------------------------------------------------

/// The attack type (CART row, goal `+0xD`) by the attacker's carry kind `+0x58` and the opponent's stance `s`
/// (0..3, drawn from his stance bits); `special` = pistol owner (`+0xC4` 9 / 10), opponent's health 1 and a hit.
fn attack_type(carry: u8, s: u8, special: bool, rng: &mut crate::rng::GameRng) -> u8 {
    let mut odd = || rng.next() & 1 != 0;
    match carry {
        0 => match s {
            0 => 1 + u8::from(odd()),
            1 => 5,
            2 => {
                if !odd() || !special {
                    9
                } else {
                    0xC
                }
            }
            _ => {
                if odd() && special {
                    0xF
                } else {
                    0xE
                }
            }
        },
        4 | 5 => match s {
            0 => {
                if odd() {
                    3
                } else {
                    0
                }
            }
            1 => 6,
            2 => match rng.next() % 3 {
                0 => 8,
                1 => 10,
                _ => {
                    if special {
                        0xC
                    } else if rng.next() & 1 == 0 {
                        10
                    } else {
                        8
                    }
                }
            },
            _ => match rng.next() % 3 {
                0 => 0xD,
                1 => {
                    if special {
                        0xF
                    } else if rng.next() & 1 == 0 {
                        0xE
                    } else {
                        0xD
                    }
                }
                _ => 0xE,
            },
        },
        11 => match s {
            0 => 4,
            1 => 7,
            2 => {
                if !odd() || !special {
                    0xB
                } else {
                    0xC
                }
            }
            _ => {
                if odd() && special {
                    0xF
                } else {
                    0xE
                }
            }
        },
        _ => 0,
    }
}

/// `Melee_attack` 0x465330 (`this` = CART game `+0x6F70`; attacker, his fight goal `+8`), the fight goal at the head
/// of `q`. Facing bits 3-7 of the flags = his facing. Facing even (a straight direction) and the opponent not down
/// (his head goal not a fight in stance 2): he steps aside (`rand() & 1` picks a turn of -1 / +1, he faces the
/// opponent, walks 5 sub-units sideways (`Path_plan` in front of the fight goal), slot `+0x80`, phase 0).
/// Otherwise the hit check (`Melee_hit_check` 0x465150, bit 9); a standing opponent's flags get his facing; a blow
/// from the front (facings 2..6 apart) sets bit 0, else he faces the opponent (a downed one lying on action
/// 0x16 / 0x1C: 0x1B sub-units further along his facing, 0x17: 0x13) and bit 0 / the facing bits are re-set. Then the
/// opponent's stance (0: `rand() & 1` → 0 / 1, 1: → 1 / 2, 2: 3, 3: 0), the attack type ([`attack_type`]), the
/// action, and the attacker's own result: `rand() % count` of the attack's miss-from-behind / miss-from-front list
/// (by bit 0) or, on a hit (bit 0 cleared), its hit-from-front list: `+0xF` = index, `+0xE` = trigger frame, bit 8
/// = the result's miss-turns bit 0; `+0x59` = the animation.
pub fn attack(ctx: &mut WorldCtx, b: &mut Body, q: &mut GoalQueue) {
    let Some(g) = q.front_mut() else { return };
    let mut fl = set_face(g.u32(0x10), b.dir);
    g.set_u32(0x10, fl);
    let mine = face5(fl);
    let Some(oid) = obj_of(g.u32(8)) else { return };
    let Some(mut opp) = ctx.load(oid) else { return };
    let Some(oh) = opp.goals.front().filter(|_| opp.order.is_some()).map(|h| (h.kind(), h.u32(0x10))) else {
        ctx.stubs.hit("Melee_attack: opponent without a head goal (the original reads through NULL)");
        return;
    };
    let down = oh.0 == 13 && stance(oh.1) == 2;
    if mine & 1 == 0 && !down {
        let d: u8 = if ctx.w.rng.next() & 1 == 0 { 0xFF } else { 1 };
        face_to(ctx, b, opp.body.pos);
        let mut c = b.dir.wrapping_add(d);
        if c > 7 {
            c = c.wrapping_sub(8);
        }
        let (ox, oy) = match c >> 1 {
            0 => (-1, 0),
            1 => (0, -1),
            2 => (1, 0),
            3 => (0, 1),
            _ => (0, 0),
        };
        let mut to = b.pos;
        add_sub(&mut to, ox, oy, 5);
        crate::spot::normalise(&mut to);
        let n0 = q.len();
        let from = b.pos;
        people::plan_path(ctx.d.map, &mut ctx.w.rng, q, from, to, 0, 0);
        let at = q.len() - n0;
        q[at].b[0xC] = 0;
        start_own(ctx, b, q);
        return;
    }
    let (weapon, fists, knives) = fighter(ctx.w, obj_of(b.me).unwrap_or(oid));
    let hit = {
        let range = crate::patrol::point::distance(b.pos, opp.body.pos) / 0x60;
        let def = defender(ctx.w, oid, opp.body.class);
        let table = &ctx.w.tables.hit_table;
        combat::melee_hit(table, b.body, fists, knives, def, range, &mut ctx.w.rng)
    };
    fl = if hit { fl | 0x200 } else { fl & !0x200 };
    let g = q.front_mut().unwrap();
    g.set_u32(0x10, fl);
    let mut of = oh.1;
    if of & 0xC000 == 0 {
        of = set_face(of, opp.body.dir);
        opp.goals.front_mut().unwrap().set_u32(0x10, of);
        ctx.store(&opp);
    }
    let theirs = face5(of);
    let dd = diff(theirs, mine);
    if (2..=6).contains(&dd) {
        let g = q.front_mut().unwrap();
        g.set_u32(0x10, g.u32(0x10) | 1);
    } else {
        let mut at = opp.body.pos;
        if down {
            let k = match opp.body.action {
                0x16 | 0x1C => 0x1B,
                0x17 => 0x13,
                _ => 0,
            };
            let (dx, dy) = around(theirs);
            add_sub(&mut at, dx, dy, k);
            crate::spot::normalise(&mut at);
        }
        face_to(ctx, b, at);
        let g = q.front_mut().unwrap();
        let mut f = g.u32(0x10);
        f = if (2..=6).contains(&diff(theirs, b.dir)) { f | 1 } else { f & !1 };
        g.set_u32(0x10, set_face(f, b.dir));
    }
    let s = match stance(of) {
        0 => u8::from(ctx.w.rng.next() & 1 != 0),
        1 => 1 + u8::from(ctx.w.rng.next() & 1 != 0),
        2 => 3,
        _ => 0,
    };
    let special = matches!(weapon, 9 | 10) && ((of >> 8) & 0x3C) == 4 && hit;
    let t = attack_type(b.body, s, special, &mut ctx.w.rng);
    let g = q.front_mut().unwrap();
    g.b[0xD] = t;
    match t {
        0 | 8 | 0xD => b.action = 7,
        1 => b.action = 0xB,
        2 | 4 => b.action = 0xF,
        3 => b.action = 8,
        5 | 7 | 9 | 0xB => b.action = 0x10,
        6 | 10 => b.action = 9,
        0xC | 0xF => b.action = 0xE,
        0xE => {
            b.action = 0xC;
            if b.dir & 1 == 0 {
                b.dir = if b.dir == 0 { 7 } else { b.dir - 1 };
            }
        }
        _ => {}
    }
    let Some(a) = ctx.w.tables.cart.attacks.get(usize::from(t)) else {
        ctx.stubs.hit("Melee_attack: attack type beyond CART (no tables)");
        return;
    };
    let mut f = g.u32(0x10);
    let list = if !hit {
        if f & 1 == 0 {
            &a.miss_behind
        } else {
            &a.miss_front
        }
    } else {
        f &= !1;
        &a.hit_front
    };
    if list.is_empty() {
        ctx.stubs.hit("Melee_attack: empty CART list (the original divides by zero)");
        return;
    }
    let i = (ctx.w.rng.next() % list.len() as i32) as u8;
    let e = list[usize::from(i)];
    g.b[0xF] = i;
    g.b[0xE] = e.trigger_frame;
    g.set_u32(0x10, (f & !0x100) | (u32::from(e.miss_turns & 1) << 8));
    b.anim = people::anim_index(ctx.d.actions, b.body, b.action);
}

// ------------------------------------------------------------------------------------------------------------
// Melee_receive 0x465C20
// ------------------------------------------------------------------------------------------------------------

/// `Melee_receive` 0x465C20 (`this` = CART; the receiver, his fight goal `+8`) with the attacker's head fight goal
/// `att` (the receiver's `+8` person's head goal; `None` = no order / no head / not a fight: nothing more happens).
/// Action 0x17 (lying) first clears `+0xF`. The attacker's flag bit 1 is cleared; bit 0 (front) of the receiver =
/// the two flag facings 2..6 apart; the reaction ([`combat::melee_result`]: index `+0xF`, damage, health on a hit);
/// `+0xD` = the result id, which sets the action, the stance bits, facing fixes and maybe the attacker's bit 1 (step
/// back); then `+0x59` = the animation, `+0xE` = its frame count in his facing, and (unless result 7) frame 0.
pub fn receive(d: &TickData, cart: &formats::tables::combat::Cart, rng: &mut crate::rng::GameRng, rb: &mut Body, rg: &mut Goal, att: Option<&mut Goal>) {
    let act0 = rb.action;
    let rf = face5(rg.u32(0x10));
    if act0 == 0x17 {
        rg.b[0xF] = 0;
    }
    let Some(ag) = att.filter(|g| g.kind() == 13) else { return };
    let af = ag.u32(0x10) & !2;
    ag.set_u32(0x10, af);
    let dd = diff(face5(af), rf);
    let mut fl = rg.u32(0x10);
    fl = if (2..=6).contains(&dd) { fl | 1 } else { fl & !1 };
    rg.set_u32(0x10, fl);
    let Some(a) = cart.attacks.get(usize::from(rg.b[0xD])) else { return };
    let hit = fl & 0x200 != 0;
    let health = ((fl & 0x3C00) >> 10) as u8;
    let lens = [a.miss_behind.len(), a.miss_front.len(), a.hit_behind.len(), a.hit_front.len()];
    if lens[usize::from(hit) * 2 + usize::from(fl & 1 != 0)] == 0 {
        return;
    }
    let m = combat::melee_result(cart, usize::from(rg.b[0xD]), hit, fl & 1 != 0, health, rng);
    rg.b[0xF] = m.index;
    if hit {
        fl = (fl & !0x3C00) | (u32::from(m.health) << 10);
        rg.set_u32(0x10, fl);
    }
    let id = m.result.id;
    rg.b[0xD] = id;
    let step_back = |ag: &mut Goal| ag.set_u32(0x10, af | 2);
    match id {
        0 => {
            rb.action = 2;
            fl &= !0xC000;
        }
        1 => {
            rb.action = if fl & 8 != 0 { 0x20 } else { 0x1B };
            fl &= !0xC000;
        }
        2 => {
            rb.action = 0x21;
            fl = fl & !0x8000 | 0x4000;
        }
        3 | 4 => {
            if (3..=5).contains(&dd) && fl & 1 != 0 {
                let k = 6 - dd;
                let bl = rb.dir.wrapping_add(k);
                let dl = rb.dir2.wrapping_add(k);
                rb.dir = bl;
                rb.dir2 = dl;
                fl = (fl.wrapping_add(u32::from(k) * 8) ^ fl) & 0xF8 ^ fl;
                let n = d.anims.dirs(rb.anim);
                if bl >= n {
                    rb.dir = bl - n;
                }
                if dl >= n {
                    rb.dir2 = dl - n;
                }
                if (fl & 0xF8) >> 3 >= u32::from(n) {
                    fl = (fl.wrapping_sub(u32::from(n) * 8) ^ fl) & 0xF8 ^ fl;
                }
            }
            if id == 3 {
                rb.action = 0x11;
                fl = fl & !0x8000 | 0x4000;
            } else {
                rb.action = 0x1C;
                if stance(fl) != 2 {
                    step_back(ag);
                }
                fl = fl & !0x4000 | 0x8000;
            }
        }
        5 => {
            rb.action = 0x17;
            if stance(fl) != 2 {
                step_back(ag);
            }
            fl = fl & !0x4000 | 0x8000;
            fl = (fl & !0xF8) | ((u32::from(rb.dir) + 4) & 6) << 3;
        }
        6 | 9 => {
            if id == 6 && act0 == 0x17 {
                rg.set_u32(0x10, fl);
                return;
            }
            rb.action = if id == 6 { 0x16 } else { 0x12 };
            if stance(fl) != 2 {
                step_back(ag);
            }
            fl = fl & !0x4000 | 0x8000;
        }
        8 => {
            rb.action = 0x15;
            fl = fl & !0x8000 | 0x4000;
        }
        10 => {
            rb.action = 0x14;
            fl &= !0xC000;
        }
        11 | 12 => {
            if act0 == 0x17 {
                let (bl, dl) = (rb.dir, rb.dir2);
                rb.dir = dl;
                fl = set_face(fl, bl);
                rb.dir2 = face5(fl);
                fl = set_face(fl, dl);
            }
            rb.action = if id == 11 { 0x30 } else { 0x13 };
            if stance(fl) == 2 {
                step_back(ag);
            }
            fl = if id == 11 { fl & !0x8000 | 0x4000 } else { fl & !0xC000 };
        }
        _ => {}
    }
    rg.set_u32(0x10, fl);
    rb.anim = people::anim_index(d.actions, rb.body, rb.action);
    rg.b[0xE] = d.anims.frames(rb.anim, rb.dir);
    if id != 7 {
        rb.frame = 0;
    }
}

// ------------------------------------------------------------------------------------------------------------
// Melee_step_back 0x466240
// ------------------------------------------------------------------------------------------------------------

/// `Melee_step_back` 0x466240 (fighter, his fight goal `+8`; the goal at the head of `q`): bit 1 cleared; nothing
/// more unless the opponent has an order whose head is a fight. Opponent stance 0 / 1: a walk goal 10 sub-units
/// sideways (`rand() & 1` turns his flag facing by -1 / +1; the walk's `+8` / `+9` direction bytes), a watch goal
/// (mode 0, 1 tick) on the opponent, both in front. Stance 2: around the downed opponent (by his facing: diagonal
/// 0x13 sub-units, else one draw and 0x1B along one axis, the other axis of the return point copied): the fight goal
/// is taken off, a path back is planned, the fight goal put back and a path out planned in front. Stance 3:
/// nothing. Then slot `+0x80` and phase 0.
pub fn step_back(ctx: &mut WorldCtx, b: &mut Body, q: &mut GoalQueue) {
    let Some(g) = q.front_mut() else { return };
    let fl = g.u32(0x10) & !2;
    g.set_u32(0x10, fl);
    let Some(oid) = obj_of(g.u32(8)) else { return };
    let Some(opp) = ctx.load(oid) else { return };
    let Some(of) = opp.goals.front().filter(|h| opp.order.is_some() && h.kind() == 13).map(|h| h.u32(0x10)) else { return };
    let melee_at;
    match stance(of) {
        0 | 1 => {
            let d: u8 = if ctx.w.rng.next() & 1 == 0 { 0xFF } else { 1 };
            let mut walk = Goal::new(2);
            let mut c = face5(fl).wrapping_add(d);
            if c > 7 {
                c = c.wrapping_sub(8);
            }
            match c >> 1 {
                0 => walk.b[8] = 0xFF,
                1 => walk.b[9] = 0xFF,
                2 => walk.b[8] = 1,
                3 => walk.b[9] = 1,
                _ => {}
            }
            let mut p = b.pos;
            add_sub(&mut p, walk.b[8] as i8, walk.b[9] as i8, 10);
            crate::spot::normalise(&mut p);
            walk.set_pos(0xA, p);
            walk.b[0x10] = 0;
            let mut watch = Goal::new(12);
            watch.b[0xA] = 0;
            watch.set_i16(8, 1);
            watch.set_u32(0xC, handle(oid));
            q.push_front(watch);
            q.push_front(walk);
            melee_at = 2;
        }
        2 => {
            let (dx, dy) = around(face5(of));
            let mut a = b.pos;
            let mut r = b.pos;
            if dx != 0 && dy != 0 {
                add_sub(&mut a, dx, dy, 0x13);
                crate::spot::normalise(&mut a);
            } else if dx != 0 {
                ctx.w.rng.next();
                add_sub(&mut a, dx, 0, 0x1B);
                crate::spot::normalise(&mut a);
                r.sy = a.sy;
            } else {
                ctx.w.rng.next();
                add_sub(&mut a, 0, dy, 0x1B);
                crate::spot::normalise(&mut a);
                r.sx = a.sx;
            }
            let h = q.pop_front().unwrap();
            people::plan_path(ctx.d.map, &mut ctx.w.rng, q, a, r, 0, 0);
            q.push_front(h);
            let n0 = q.len();
            people::plan_path(ctx.d.map, &mut ctx.w.rng, q, r, a, 0, 0);
            melee_at = q.len() - n0;
        }
        _ => return,
    }
    q[melee_at].b[0xC] = 0;
    start_own(ctx, b, q);
}

// ------------------------------------------------------------------------------------------------------------
// The close-combat messages from the goal code (0xD / 0x11 with the sender's fight goal)
// ------------------------------------------------------------------------------------------------------------

/// Code 0x11 on the receiver `p` (whose head fight goal is in phase 4 now): `Melee_receive` with the attacker = the
/// receiver's `+8` (normally the sender, whose head goal `sender` is in the ticked copy); then the sender's head
/// `+0xE` = the receiver's `+0xE` (`Person_on_message` 0x5D6B70).
pub fn receive_in_ctx(ctx: &mut WorldCtx, p: &mut Person, from: u32, sender: &mut Goal) {
    let Some(rg) = p.goals.front_mut() else { return };
    let att = rg.u32(8);
    let d = ctx.d;
    if att == from {
        let w = &mut *ctx.w;
        receive(d, &w.tables.cart, &mut w.rng, &mut p.body, rg, Some(&mut *sender));
    } else if let Some(mut other) = obj_of(att).and_then(|id| ctx.load(id)) {
        let has = other.order.is_some();
        let w = &mut *ctx.w;
        receive(d, &w.tables.cart, &mut w.rng, &mut p.body, rg, other.goals.front_mut().filter(|_| has));
        ctx.store(&other);
    } else {
        let w = &mut *ctx.w;
        receive(d, &w.tables.cart, &mut w.rng, &mut p.body, rg, None);
    }
    sender.b[0xE] = p.goals.front().map_or(0, |g| g.b[0xE]);
}

// ------------------------------------------------------------------------------------------------------------
// Gangster_find_fight_partner 0x4E1260 and the phase-7 branches of Hood_tick / Hood1C_tick
// ------------------------------------------------------------------------------------------------------------

fn head(w: &World, r: &PeopleRun, id: ObjId) -> Option<(u8, u32, u32)> {
    let p = r.load(w, id)?;
    p.order.as_ref()?;
    p.goals.front().map(|g| (g.kind(), g.u32(8), g.u32(0x10)))
}

fn in_melee(w: &World, r: &PeopleRun, id: ObjId) -> bool {
    r.load(w, id).is_some_and(|p| super::messages::in_melee(&p, w))
}

/// An alive opponent of `id`'s head fight goal.
fn opponent(w: &World, r: &PeopleRun, id: ObjId) -> Option<ObjId> {
    let (k, t, _) = head(w, r, id)?;
    let t = obj_of(t).filter(|_| k == 13)?;
    (w.obj(t).data.life_state() == Some(0)).then_some(t)
}

fn squad(w: &World, id: ObjId) -> Vec<ObjId> {
    w.obj(id).child_list("hoods").to_vec()
}

/// `Gangster_find_fight_partner` 0x4E1260 (`this` = a squad leader): the first alive opponent of the leader (when he
/// is in a fight, slot `+0xB0`) or of one of his squad `+0x114` (each in a fight), then that opponent's leader (a
/// gangster himself, a lieutenant who is his own `+0xC0`, else `+0xBC`; other classes none): when the leader is in
/// a fight (`+0xB0`) with a fight at the head: himself if that fight has no opponent, else the first member of his
/// squad whose head is a fight without opponent.
pub fn find_partner(w: &World, r: &PeopleRun, leader: ObjId) -> Option<ObjId> {
    let mut found = None;
    if in_melee(w, r, leader) {
        found = opponent(w, r, leader);
    }
    if found.is_none() {
        for m in squad(w, leader) {
            if in_melee(w, r, m) {
                found = opponent(w, r, m);
                if found.is_some() {
                    break;
                }
            }
        }
    }
    let o = found?;
    let class = w.obj(o).data.entity().map_or(0, |e| e.kind);
    let l = match class {
        0x1C => Some(o),
        0x1F if link(w, o, "+0xC0") == Some(o) => Some(o),
        0x1D | 0x1F => link(w, o, "+0xBC"),
        _ => None,
    }?;
    if !in_melee(w, r, l) {
        return None;
    }
    let (k, t, _) = head(w, r, l)?;
    if k != 13 {
        return None;
    }
    if t == 0 {
        return Some(l);
    }
    squad(w, l).into_iter().find(|&m| head(w, r, m).is_some_and(|(k, t, _)| k == 13 && t == 0))
}

fn health(flags: u32) -> u32 {
    (flags >> 10) & 15
}

/// `0x4E1AC0`: the gangster and every squad member fight with health ≤ 2 (flag bits 10-13), and his own action
/// is a hit / down one (0xD, 0x12, 0x16..0x1A, 0x1C..0x1F; the original tests his action again for each member,
/// not the member's). The iterator fields `+0x11C` / `+0x120` / `+0x130` it uses are not kept.
pub fn squad_beaten(w: &World, r: &PeopleRun, p: &Person) -> bool {
    let weak = |h: Option<(u8, u32, u32)>| h.is_some_and(|(k, _, f)| k == 13 && health(f) <= 2);
    let own = p.order.as_ref().and_then(|_| p.goals.front()).map(|g| (g.kind(), g.u32(8), g.u32(0x10)));
    if !weak(own) || !matches!(p.body.action, 0xD | 0x12 | 0x16..=0x1A | 0x1C..=0x1F) {
        return false;
    }
    squad(w, p.id).into_iter().all(|m| weak(head(w, r, m)))
}

/// Only the street branch of Assault is in phase 2 with a hood target. Kidnap also stages
/// close fights, and a member can still be carrying the order copied before his leader arrived.
fn assaulting(w: &World, attacker: ObjId, defender: ObjId) -> bool {
    let Some(route) = w.obj(attacker).data.civilian().and_then(|c| c.base.route.as_ref()) else { return false };
    let flags = people::order_flags(&route.head);
    route.head.f_10 == super::order_fight::ASSAULT
        && flags & 1 == 0
        && super::order_steps::phase(flags) == 2
        && crate::patrol::officer::link_obj(w, attacker, "route.+0x1C").and_then(|t| super::order_fight::leader(w, t)) == Some(defender)
}

/// A fighter moving into position still has the same opponent behind his walk/watch.
fn fight_goal(p: &Person) -> Option<&Goal> {
    // Step back can add a one-tick watch. A watch waiting for a message can last indefinitely.
    p.goals.iter().find(|g| g.kind() != 2 && !(g.kind() == 12 && g.b[0xA] == 0 && g.i16(8) == 1)).filter(|g| g.kind() == 13)
}

fn knocked_out(g: &Goal) -> bool {
    g.b[0xC] == 5 && health(g.u32(0x10)) == 0
}

fn paired_opponent(w: &World, r: &PeopleRun, id: ObjId, fight: &Goal) -> Option<Person> {
    let other = obj_of(fight.u32(8)).filter(|&t| t.index() < w.objects.len() && !w.is_removed(t))?;
    let them = r.load(w, other)?;
    (them.body.life == 0 && them.order.is_some() && fight_goal(&them)?.u32(8) == handle(id)).then_some(them)
}

/// GC5. When one duel ends before the others, keep the result until the squad
/// meets the original health test. A different job or a broken pairing releases it.
fn squad_ready_to_retreat(w: &World, r: &PeopleRun, leader: ObjId, loser: ObjId, enemy: ObjId) -> Option<bool> {
    let mut ready = true;
    for id in std::iter::once(leader).chain(w.obj(leader).child_list("hoods").iter().copied()) {
        if id == loser {
            continue;
        }
        let member = r.load(w, id)?;
        let fight = fight_goal(&member)?;
        let opponent = paired_opponent(w, r, id, fight)?;
        if member.body.life != 0 || super::order_fight::leader(w, opponent.id) != Some(enemy) {
            return None;
        }
        ready &= health(fight.u32(0x10)) <= 2;
    }
    Some(ready)
}

/// GC5. Only handle a reciprocal street Assault. A true result consumes this
/// tick. All blows, hit rolls and knockdown animations still use the ordinary tick.
pub(super) fn assault_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) -> bool {
    let fight = &p.goals[0];
    if p.body.life != 0 || p.order.is_none() { return false }
    let Some(them) = paired_opponent(w, r, p.id, fight) else { return false };
    let lost = knocked_out(fight);
    let turning = fight.b[0xC] == 0 && p.body.dir & 1 == 0;
    let reply = &them.goals[0];
    // The step aside (0x465330) and step back (0x466240) put a short walk or watch
    // ahead of the very same fight. Losing sight of the head goal here breaks the pair.
    let moving = reply.kind() != 13;
    if !moving && !lost && !turning && !knocked_out(reply) {
        return false;
    }
    let Some(ours) = super::order_fight::leader(w, p.id) else { return false };
    let Some(theirs) = super::order_fight::leader(w, them.id) else { return false };
    if ours == theirs {
        return false;
    }
    let defending = assaulting(w, theirs, ours);
    if !defending && !assaulting(w, ours, theirs) {
        return false;
    }
    if moving || (!defending && knocked_out(reply)) {
        p.body.counter = p.body.counter.wrapping_add(1);
        return true;
    }
    if turning && stance(reply.u32(0x10)) != 2 {
        // A five-unit step can overshoot a close opponent again and again. When
        // already within that step, face along the nearer striking axis instead.
        let dx = goals::sub_dx(p.body.pos, them.body.pos);
        let dy = goals::sub_dy(p.body.pos, them.body.pos);
        if dx.abs().min(dy.abs()) < 5 {
            (p.body.dir, p.body.dir2) = if dx.abs() > dy.abs() {
                goals::facing8(dx.signum(), 0)
            } else {
                goals::facing8(0, if dy < 0 { -1 } else { 1 })
            };
        }
    }
    if !lost || !defending || crate::actions::gang_of(w, ours).is_none() {
        return false;
    }
    match squad_ready_to_retreat(w, r, ours, p.id, theirs) {
        None => return false,
        Some(false) => {
            p.body.counter = p.body.counter.wrapping_add(1);
            return true;
        }
        Some(true) => {}
    }
    // Let the opponent receive the normal end-of-fight message before replacing our
    // orders. Stand-down copies the walk home to every member, including the caller.
    let mut ctx = r.ctx(w);
    ctx.own = Some(true);
    goals::melee_tick(&mut p.body, &mut p.goals, &mut ctx);
    r.store(w, p);
    super::order_fight::assault_retreat(w, r, ours);
    r.load_into(w, p.id, p);
    true
}

/// `0x4E2630`: neither the gangster nor any squad member has a fight with an opponent at the head.
pub fn all_unpaired(w: &World, r: &PeopleRun, p: &Person) -> bool {
    let paired = |h: Option<(u8, u32, u32)>| h.is_some_and(|(k, t, _)| k == 13 && t != 0);
    let own = p.order.as_ref().and_then(|_| p.goals.front()).map(|g| (g.kind(), g.u32(8), g.u32(0x10)));
    !paired(own) && !squad(w, p.id).into_iter().any(|m| paired(head(w, r, m)))
}

fn set_target(p: &mut Person, t: Option<ObjId>) {
    if let Some(g) = p.goals.front_mut() {
        g.set_u32(8, t.map_or(0, handle));
    }
}

/// `Hood_tick` 0x6F22D0, head goal kind 13 (plain hoods; gangsters reach it outside phase 7): the shot-frame check
/// 0x6AC6D0 counts `+0xC5` (not saved); outside phase 7, or with an opponent, or for hire: `HoodBase_tick`. Else the
/// opponent = [`find_partner`] of his leader `+0xBC`, slot `+0x80`; still none and the leader not in a fight: the
/// fight goal is dropped and slot `+0x80` again, else `HoodBase_tick`.
pub fn hood_phase7(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if crate::patrol::engine::fire_frame(p.body.body, p.body.action, p.body.frame) {
        p.body.f_c5 = p.body.f_c5.wrapping_add(1);
        w.count_shot(p.id);
    }
    let (phase, tgt) = p.goals.front().map_or((0, 0), |g| (g.b[0xC], g.u32(8)));
    if phase != 7 || tgt != 0 || p.body.f_84 & 0x1F == 0xF {
        people::hoodbase_tick(p, w, r);
        return;
    }
    let leader = link(w, p.id, "+0xBC");
    r.store(w, p);
    let partner = leader.and_then(|l| find_partner(w, r, l));
    set_target(p, partner);
    super::messages::start_goal(p, w, r);
    // Without a leader the original calls through NULL (0x6F60A2: `[[+0xBC]] + 0xB0`); run 49 a3: not reachable.
    // Fight goals of a plain hood come from `Gangster_melee_goals` 0x4E0C90 (his leader's squad) and the assault
    // reaction 0x4E0620 (a target in a squad); the in-tick writers of +0xBC = 0 either set gang 0xF (Hood_release
    // 0x6F9300, caught by the test above) or relink every member in the same call (street order 0x6DA6D0 step 5);
    // Gangster_die / Lieutenant_die hand only non-living members to the pool; the week-turn writers (0x491415,
    // lieutenant dissolution, gang AI) run when no street fight is kept (no gang hood in the 4 saves has one).
    // Taken as "not in a fight".
    if partner.is_none() && !leader.is_some_and(|l| in_melee(w, r, l)) {
        p.goals.pop_front();
        super::messages::start_goal(p, w, r);
        return;
    }
    people::hoodbase_tick(p, w, r);
}

/// `Hood1C_tick` 0x4C3DD0, head goal kind 13: outside phase 7 the whole `Hood_tick`; with an opponent
/// `HoodBase_tick`; when the squad is beaten ([`squad_beaten`]) `Gangster_stand_down` 0x4E0AB0 then
/// `HoodBase_tick`; else the opponent = [`find_partner`] of his leader (himself as gangster or as his own
/// lieutenant, else `+0xBC`); none and (`Gangster_squad_ready` slot `+0xD0` or [`all_unpaired`]): the goal list is
/// cleared and slot `+0x80` (no base tick); otherwise slot `+0x80` and `HoodBase_tick`.
pub fn gangster_phase7(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let (phase, tgt) = p.goals.front().map_or((0, 0), |g| (g.b[0xC], g.u32(8)));
    if phase != 7 {
        people::hood_tick(p, w, r);
        return;
    }
    if tgt != 0 {
        people::hoodbase_tick(p, w, r);
        return;
    }
    r.store(w, p);
    if squad_beaten(w, r, p) {
        super::order_fight::unarmed_switch(p, w, r);
        people::hoodbase_tick(p, w, r);
        return;
    }
    let leader = match p.body.class {
        0x1C => Some(p.id),
        0x1F if link(w, p.id, "+0xC0") == Some(p.id) => Some(p.id),
        _ => link(w, p.id, "+0xBC"),
    };
    let partner = leader.and_then(|l| find_partner(w, r, l));
    set_target(p, partner);
    if partner.is_none() && (super::order_steps::squad_ready(w, p.id) || all_unpaired(w, r, p)) {
        // A spare leader must not finish the Assault while his last duelling
        // squad member is stepping back. The ordinary checks see only the walk.
        if r.opts.fix_gc5 && w.obj(p.id).child_list("hoods").iter().any(|&id| {
            let Some(member) = r.load(w, id) else { return false };
            let other = fight_goal(&member).and_then(|g| paired_opponent(w, r, id, g));
            other.and_then(|o| super::order_fight::leader(w, o.id)).is_some_and(|enemy| assaulting(w, p.id, enemy))
        }) {
            people::hoodbase_tick(p, w, r);
            return;
        }
        p.goals.clear();
        super::messages::start_goal(p, w, r);
        return;
    }
    super::messages::start_goal(p, w, r);
    people::hoodbase_tick(p, w, r);
}

/// The weapon / skill bytes of the class records, for tests.
pub fn fighter_of(w: &World, id: ObjId) -> (u8, u8, u8) {
    fighter(w, id)
}
