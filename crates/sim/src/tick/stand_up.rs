// SPDX-License-Identifier: GPL-3.0-or-later
//! Vtable slot `+0xB8`, the stand-up after a close fight (run 50 a2, decompiles 0x5DE580 / 0x4E1C90; the slot of
//! every person class read from the vtables in the exe: 0x11..0x14, 0x19, 0x1A, 0x1B and 0x1D hold
//! `Person_stand_up` 0x5DE580, the gangster 0x1C and the lieutenant 0x1F `Gangster_stand_up` 0x4E1C90).
//!
//! `Person_stand_up` 0x5DE580: when the stance bits 20–21 of `+0x64` are 0 they are set from the action `+0x11`
//! (0x11 / 0x14 / 0x15 → 1, 0x12 / 0x13 / 0x16 / 0x17 / 0x1C → 2, any other leaves 0). Stance 1: an order if he has
//! none (`Order_ctor` 0x568670), action 0x14 and its animation, a stop goal (`GoalList_push_stop` 0x565C30, mode 0)
//! of (frames of the animation in his facing `+0xE`) + `rand() & 0x1F` + 0x20 ticks, slot `+0x80`; then action 0x14
//! again, its animation, frame 0 and stance 3. Stance 2: the same with action 0x13 and `rand() & 0x3F` + 0x40.
//! Stance 3 (stood up already): nothing.
//!
//! `Gangster_stand_up` 0x4E1C90: `Person_stand_up` on himself, then slot `+0xB8` of every hood of his squad
//! `+0x114` in list order (the walk through `+0x11C` / `+0x130`; a member call that clears `+0x130` restarts
//! the walk at `+0x120`, which no `Person_stand_up` does).

use super::goals::{Body, GoalCtx, GoalQueue};
use super::people::{PeopleRun, Person};
use crate::world::World;

/// The first half of 0x5DE580 (up to the stop goal): the stance from the action when it is 0, then for stance 1 / 2
/// the action, its animation and the stop goal. Returns the action for [`finish`] (`None`: stance 0 or 3,
/// nothing happens). The caller makes sure there is an order before (`Order_ctor`) and runs slot `+0x80` between.
pub fn begin(b: &mut Body, goals: &mut GoalQueue, ctx: &mut dyn GoalCtx) -> Option<u8> {
    if b.flags & 0x30_0000 == 0 {
        match b.action {
            0x14 | 0x11 | 0x15 => b.flags = b.flags & !0x20_0000 | 0x10_0000,
            0x13 | 0x16 | 0x17 | 0x1C | 0x12 => b.flags = b.flags & !0x10_0000 | 0x20_0000,
            _ => {}
        }
    }
    let (action, mask, base) = match (b.flags & 0x30_0000) >> 20 {
        1 => (0x14u8, 0x1F, 0x20),
        2 => (0x13u8, 0x3F, 0x40),
        _ => return None,
    };
    b.action = action;
    b.anim = ctx.anim_index(b.body, action);
    let n = i32::from(ctx.frame_count(b.anim, b.dir));
    let ticks = n + (ctx.rng().next() & mask) + base;
    let mut g = super::goals::Goal::new(1);
    g.b[0xA] = 0;
    g.set_i16(8, ticks as i16);
    goals.push_front(g);
    Some(action)
}

/// The end of 0x5DE580 after slot `+0x80`: the action again, its animation, frame 0, stance 3.
pub fn finish(b: &mut Body, action: u8, ctx: &dyn GoalCtx) {
    b.action = action;
    b.anim = ctx.anim_index(b.body, action);
    b.frame = 0;
    b.flags |= 0x30_0000;
}

/// Will [`begin`] act (stance 1 or 2 after the stance-from-action step)? No change, no draw.
pub fn acts(b: &Body) -> bool {
    let s = if b.flags & 0x30_0000 != 0 {
        (b.flags & 0x30_0000) >> 20
    } else {
        match b.action {
            0x14 | 0x11 | 0x15 => 1,
            0x13 | 0x16 | 0x17 | 0x1C | 0x12 => 2,
            _ => 0,
        }
    };
    s == 1 || s == 2
}

/// `Person_stand_up` 0x5DE580 on a loaded person (slot `+0x80` = [`super::messages::start_goal`]).
pub fn person_stand_up(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if !acts(&p.body) {
        // stance 3, or 0 with an action that sets none: nothing changes
        return;
    }
    if p.order.is_none() {
        p.order = Some(super::people::new_order(r.next_order_id));
    }
    let action = {
        let mut ctx = r.ctx(w);
        begin(&mut p.body, &mut p.goals, &mut ctx)
    };
    let Some(action) = action else { return };
    super::messages::start_goal(p, w, r);
    let ctx = r.ctx(w);
    finish(&mut p.body, action, &ctx);
}

/// [`person_stand_up`] for the message path on a [`super::people::WorldCtx`] (`messages::ctx_message_with`, a
/// fight ended by a close-combat code): slot `+0x80` = `goals::start_goal` as that path runs it. The context does
/// not hold the order serial 0x79D59C: a person without an order is a counted stub (no stand-up).
pub fn person_in_ctx(ctx: &mut super::people::WorldCtx, p: &mut Person) {
    if !acts(&p.body) {
        return;
    }
    if p.order.is_none() {
        ctx.stubs.hit("stand-up (0x5DE580) without an order in the message path (Order_ctor serial not here)");
        return;
    }
    if let Some(action) = begin(&mut p.body, &mut p.goals, ctx) {
        super::goals::start_goal(&mut p.body, &mut p.goals, true, ctx);
        finish(&mut p.body, action, ctx);
    }
}

/// Slot `+0xB8` on a [`super::people::WorldCtx`]: [`person_in_ctx`] on `p`, and for 0x1C / 0x1F on every hood of
/// his squad `+0x114` (`p` is written back first, each member loaded with his unsaved `+0x64` bits, stood up and
/// written back, `p` read again).
pub fn in_ctx(ctx: &mut super::people::WorldCtx, p: &mut Person) {
    person_in_ctx(ctx, p);
    if !matches!(p.body.class, 0x1C | 0x1F) {
        return;
    }
    let squad = ctx.w.obj(p.id).child_list("hoods").to_vec();
    if squad.iter().all(|&h| ctx.w.is_removed(h)) {
        return;
    }
    store_ctx(ctx, p);
    for h in squad {
        if ctx.w.is_removed(h) {
            continue;
        }
        let Some(mut mp) = Person::load(ctx.w, h) else { continue };
        mp.body.flags |= ctx.unsaved.get(&h).copied().unwrap_or(0);
        person_in_ctx(ctx, &mut mp);
        store_ctx(ctx, &mp);
    }
    if let Some(mut np) = Person::load(ctx.w, p.id) {
        np.body.flags |= ctx.unsaved.get(&p.id).copied().unwrap_or(0);
        *p = np;
    }
}

fn store_ctx(ctx: &mut super::people::WorldCtx, p: &Person) {
    p.store(ctx.w);
    let v = p.body.flags & super::people::UNSAVED_FLAGS;
    if v == 0 {
        ctx.unsaved.remove(&p.id);
    } else {
        ctx.unsaved.insert(p.id, v);
    }
}

/// Slot `+0xB8` of a loaded person by class: 0x1C / 0x1F `Gangster_stand_up` 0x4E1C90 (himself, then every hood of
/// his squad `+0x114`, each loaded, stood up and written back), every other class `Person_stand_up`. `p` itself is
/// written back by the caller.
pub fn slot_b8(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    person_stand_up(p, w, r);
    if !matches!(p.body.class, 0x1C | 0x1F) {
        return;
    }
    r.store(w, p);
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        if w.is_removed(h) {
            continue;
        }
        let Some(mut mp) = r.load(w, h) else { continue };
        person_stand_up(&mut mp, w, r);
        r.store(w, &mp);
    }
    // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
    r.load_into(w, p.id, p);
}
