// SPDX-License-Identifier: GPL-3.0-or-later
//! The finishing actions of the lieutenant's plan walk (0x49B700 over `+0x258`, see
//! [`super::order_report`]); helper run12 "planwalk", names in `re/names_run12_planwalk.csv`.
//!
//! Twelve of the 17 are empty (`RET 4`, checked in the disassembly): [`EMPTY`]. The plan's result is then decided
//! only by the walk itself. The other five:
//! - 0x4D0010 `Order_raise_wage_demand` (order 0xF): [`raise_wage_demand`].
//! - 0x4CE3A0 `Order_bribe_finish` (order 8, phase 0xC): [`bribe_pay`] (the cash part) and [`bribe_attitudes`] (run13).
//! - 0x4D7AA0 (order 0x14): `Person_set_attitude_hit` 0x6DF6E0 on the target's gang (`+0x74`) with our gang id
//!   and 0x10, when order flag bit 0 is set and the target has a gang ([`attitude_hit_due`], [`attitude_hit`]).
//! - 0x4D7AD0 (order 0x18) and 0x4D79E0 (order 0x1A), byte-identical: a copy of the plan order is put into the
//!   lieutenant's `+0x54` for the call, then `Order_hit_effects` 0x4DE430(50, target) when the target is living
//!   (`+0x24 & 0x38000000 == 0`), then the copy is deleted and `+0x54` restored ([`hit_due`], [`hit_finish`]).
//!
//! Hostility virtuals (run13, `VtSlot` on the vtables of types 0x0F, 0x10, 0x18, 0x19, 0x23, 0x1E): `+0x6C` =
//! `Actor_hostility_add` 0x5A2B10 for all (gang `g` 0..3 only, `i16` amount, clamped 0..255); `+0x68` =
//! `Actor_set_hostility` 0x5A2C50 (no clamp), except the gang boss 0x1E: `Gang_set_hostility` 0x6DF6C0 (at least
//! 0x6A). Both, on a type-0x0F actor, also refresh the block's hostility overlay `Block_hostility` 0x555C10 (block
//! `+0x72`, not saved and not kept by the World, so nothing to do here).
use super::people::{Person, Stubs};
use crate::world::{ObjData, ObjId, World};
use formats::save::objects::person::RouteHead;

/// The empty finish functions (`RET 4`): 0x4CBCF0 (order 0), 0x4CC060 (1), 0x4CEB40 (0xC), 0x4CED50 (0xD),
/// 0x4CF090 (0xE), 0x4CEF60 (0x10), 0x4D0B00 (0x11), 0x4D2940 (0x17), 0x4D3280 (0x19), 0x4D3AA0 (0x1B),
/// 0x4D4450 (0x1C), 0x4CB780 (0x1F).
pub const EMPTY: [u32; 12] =
    [0x4CBCF0, 0x4CC060, 0x4CEB40, 0x4CED50, 0x4CF090, 0x4CEF60, 0x4D0B00, 0x4D2940, 0x4D3280, 0x4D3AA0, 0x4D4450, 0x4CB780];

fn living(w: &World, t: ObjId) -> bool {
    !w.is_removed(t) && w.obj(t).data.life_state().unwrap_or(0) == 0
}

/// `Order_raise_wage_demand` 0x4D0010(order): the target `+0x18` (living, hood class, with a gang `+0x74`) gets
/// `+0x9A` (wage demanded) += 50 when the order flags `f` have bit 0 and phase `(f >> 8) & 0x7C == 8`.
/// Returns whether it was raised.
pub fn raise_wage_demand(w: &mut World, f: u32, target: Option<ObjId>) -> bool {
    let Some(t) = target else { return false };
    if !living(w, t) || f & 1 == 0 || (f >> 8) & 0x7C != 8 {
        return false;
    }
    let cls = w.obj(t).data.entity().map_or(0, |e| e.kind);
    let has_gang = crate::patrol::officer::link_obj(w, t, "+0x74").is_some();
    if !crate::election_shares::is_hood_class(cls) || !has_gang {
        return false;
    }
    match super::people::hood_base_mut(&mut w.obj_mut(t).data) {
        Some(h) => {
            h.wage_demanded = h.wage_demanded.wrapping_add(0x32);
            true
        }
        None => false,
    }
}

/// The cash part of 0x4CE3A0 (order 8 in phase 0xC): the person's gang (`+0x74`) cash `+0x514` -= `amount`
/// (order `+0x1C`, route `+0x20`) and `+0x504` += `amount`.
pub fn bribe_pay(w: &mut World, gang_slot: usize, amount: u32) {
    let d = crate::week::gang_data_mut(w, gang_slot);
    d.cash = d.cash.wrapping_sub(amount as _);
    d.f_504 = d.f_504.wrapping_add(amount as _);
}

/// 0x4D7AA0: the attitude hit runs when flag bit 0 is set and the target has a gang.
pub fn attitude_hit_due(w: &World, f: u32, target: Option<ObjId>) -> bool {
    f & 1 != 0 && target.is_some_and(|t| crate::patrol::officer::link_obj(w, t, "+0x74").is_some())
}

/// 0x4D7AD0 / 0x4D79E0: the hit effects run when the target is living.
pub fn hit_due(w: &World, target: Option<ObjId>) -> bool {
    target.is_some_and(|t| living(w, t))
}

/// `Actor_hostility_add` 0x5A2B10 (vt `+0x6C`): byte `+0x18 + g` += `amount` (an `i16`), clamped to 0..255;
/// gangs 0..3 only.
pub fn hostility_add(d: &mut ObjData, g: u8, amount: i16) {
    if let Some(a) = d.actor_mut().filter(|a| gang_column(a, g)) {
        let b = &mut a.hostility[usize::from(g)];
        *b = (i32::from(*b) + i32::from(amount)).clamp(0, 255) as u8;
    }
}

/// Whether the actor's per-gang bytes have a column for gang `g` (run 82 y): gangs 0..3 always (the original's
/// four); a Fan gang past the fourth when the actor's bytes hold it ([`crate::gang_slots::GangBytes::used`]: never
/// in a game of up to four gangs, where the original's "gangs 0..3 only" stays exact).
pub fn gang_column(a: &formats::save::objects::person::Actor, g: u8) -> bool {
    usize::from(g) < crate::gang_slots::GangBytes::used(&[a.hostility, a.fear, a.attitude])
}

/// `Actor_hostility` 0x5A2AB0 (0 for gangs above 3 or a non-actor; disassembly run 47 V: any gang byte other than
/// 0..3 returns `XOR AL,AL` = 0).
pub fn hostility(d: &ObjData, g: u8) -> u8 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 0;
    }
    d.actor().map_or(0, |a| a.hostility[usize::from(g)])
}

/// vt `+0x68`: `Actor_set_hostility` 0x5A2C50 (byte `+0x18 + g` = `v`, gangs 0..3), on a gang boss (type 0x1E)
/// `Gang_set_hostility` 0x6DF6C0 = the same with `v` raised to at least 0x6A.
pub fn set_hostility(d: &mut ObjData, g: u8, v: u8) {
    let v = if matches!(d, ObjData::Gang(_)) { v.max(0x6A) } else { v };
    if let Some(a) = d.actor_mut().filter(|a| gang_column(a, g)) {
        a.hostility[usize::from(g)] = v;
    }
}

/// `Person_set_attitude_hit` 0x6DF6E0 (ECX = a gang boss, `g`, `amount`): `Actor_hostility_add(g, amount)`, then
/// when the hostility is below 0x6A vt `+0x68(g, 0x6A)`. So the boss's hostility to `g` ends at least 0x6A.
pub fn attitude_hit(w: &mut World, gang: ObjId, g: u8, amount: i16) {
    let d = &mut w.obj_mut(gang).data;
    hostility_add(d, g, amount);
    if hostility(d, g) < 0x6A {
        set_hostility(d, g, 0x6A);
    }
}

/// 0x4D7AA0 (order 0x14): with flag bit 0 and a target gang, [`attitude_hit`](target gang, our id, 0x10).
/// Returns whether it ran.
pub fn order14_finish(w: &mut World, lp: &Person, f: u32, target: Option<ObjId>) -> bool {
    if !attitude_hit_due(w, f, target) {
        return false;
    }
    let Some(gang) = target.and_then(|t| crate::patrol::officer::link_obj(w, t, "+0x74")) else { return false };
    attitude_hit(w, gang, (lp.body.f_84 & 0x1F) as u8, 0x10);
    true
}

/// The attitude part of 0x4CE3A0 (after [`bribe_pay`]), `g` = our gang id (`+0x84 & 0x1F`), `pos` = the order
/// position (order `+0x10` = route `+0x14`, from the disassembly at 0x4CE5CA):
/// 1. vt `+0x68(g, h x 0x5F / 100)` (h = its own hostility to g) on the police chief (game `+0x29C`, part `+0x48`;
///    the original does not check for NULL) and the mayor (game `+0x2A4`, part `+0x48`, when there is one);
/// 2. the same with `h x 0x5A / 100` on each object of game list `+0x44` (type 0x23) and then each of its `+0x7C`
///    members (type 0x19), in list order;
/// 3. the blocks within 5 of `pos / 5` (C division) on the map: block `+0x68` += 16 (at most 255), and the
///    controller (vt `+0xA8`; a linked kind-3 / 9 part or a kind-6 / 7 / 8 part asks its anchor) of each inner
///    3 x 3 tile of kind 1..10: class 0x0F vt `+0x6C(g, -30)`, class 0x18 vt `+0x6C(g, -40)`.
///
/// Slot `+0x68` of the police chief's part `+0x48` (vtable 0x77FC20), the mayor's (0x77EE00) and type 0x23's
/// (0x781748) is `Actor_set_hostility` 0x5A2C50 (run 49 a VtDump; run 14 bribe golden).
pub fn bribe_attitudes(w: &mut World, g: u8, pos: (i16, i16)) {
    let scale = |d: &mut ObjData, pct: u32| {
        let v = (u32::from(hostility(d, g)) * pct / 100) as u8;
        set_hostility(d, g, v);
    };
    for o in [w.lists.t21, w.lists.t20].into_iter().flatten() {
        scale(&mut w.obj_mut(o).data, 0x5F);
    }
    for o in w.lists.t23.clone() {
        if w.is_removed(o) {
            continue;
        }
        let d = &mut w.obj_mut(o).data;
        scale(d, 0x5A);
        if let ObjData::T23(t) = d {
            for m in &mut t.members {
                let a = &mut m.base.base.base;
                if gang_column(a, g) {
                    let b = &mut a.hostility[usize::from(g)];
                    *b = (u32::from(*b) * 0x5A / 100) as u8;
                }
            }
        }
    }
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    let (bx, by) = (i32::from(pos.0 / 5), i32::from(pos.1 / 5));
    let mut anchors = super::tile_virtuals::LazyAnchors::new(None);
    for y in by - 5..=by + 5 {
        if y < 0 || y >= bh {
            continue;
        }
        for x in bx - 5..=bx + 5 {
            if x < 0 || x >= bw {
                continue;
            }
            let bi = (y * bw + x) as usize;
            let b = &mut w.game.city.blocks[bi];
            b.b_68 = b.b_68.saturating_add(0x10);
            for row in 1..4usize {
                for col in 1..4usize {
                    let k = row * 5 + col;
                    if !(1..11).contains(&super::order_business::kind(w, bi, k)) {
                        continue;
                    }
                    let Some(c) = anchors.controller(w, (x * 5) as i16 + (k % 5) as i16, (y * 5) as i16 + (k / 5) as i16) else { continue };
                    let delta = match w.obj(c).data.entity().map_or(0, |e| e.kind) {
                        0x0F => -30,
                        0x18 => -40,
                        _ => continue,
                    };
                    hostility_add(&mut w.obj_mut(c).data, g, delta);
                }
            }
        }
    }
}

/// 0x4D7AD0 / 0x4D79E0: when the target is living, `Order_hit_effects` 0x4DE430(50, target) with the lieutenant
/// as the person and the plan order as his order `+0x54` (copied in and restored afterwards: one order serial for
/// the copy, always). Returns whether it ran.
pub fn hit_finish(w: &mut World, stubs: &mut Stubs, lp: &Person, head: &RouteHead, target: Option<ObjId>) -> bool {
    // the copy is `Order_ctor` 0x568670 (one order serial, global 0x79D59C) whatever the target (run 35 K3: emulator
    // serial trace of `Week_end` on the fourth played week of sds.02, gang 1's report walk: 0x4D7A23)
    w.order_serial = w.order_serial.wrapping_add(1);
    if !hit_due(w, target) {
        return false;
    }
    let mut p = lp.clone();
    p.order = Some(head.clone());
    super::order_business::hit_effects_stubs(&p, w, stubs, 50, target);
    true
}
