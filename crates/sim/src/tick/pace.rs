// SPDX-License-Identifier: GPL-3.0-or-later
//! Slot `+0x138` of the hoods (run 9 helper "run9_tick2"): `Hood_tick` 0x6F22D0 calls it every `20 / speed` ticks
//! while the head goal is a walk (kind 2, 0x6F24B1..) or a tail (kind 6). By class (VtSlot):
//!
//! - **0x1D** `Hood_keep_pace` 0x6F8050 (1112 bytes): a squad hood (alive, with a gangster `+0xBC` and an order)
//!   keeps level with his gangster — the same rule as the officers' `Officer_keep_pace` 0x51AB90
//!   ([`engine::keep_pace`]) with `+0xBC` in place of `+0x88`; the stop is `GoalList_push_stop(0, 0x14)` and his
//!   slot `+0x80` (`Hood_start_goal` 0x6F65C0).
//! - **0x1C / 0x1F** `Gangster_pace` 0x4DA9D0 (2446 bytes), two modes by `+0x84` bit 7 (arrested):
//!   - free ([`squad_lag`]): walking (head walk goal, a tail's own head), he waits 16 ticks
//!     (`GoalList_push_stop(0, 0x10)`, slot `+0x80`) when one of his squad (`+0x114`, with an order whose walking
//!     goal is a walk with run byte 0 / 1) is more than 100 sub-units behind him along his walking direction and
//!     he stands on pavement.
//!   - arrested: when his escort `+0xA4` is gone or not alive he is let go ([`release`]); else he keeps level
//!     with the escort like [`engine::keep_pace`] on the plain head goals (no tail look-through), and the new
//!     action goes to him **and his squad** (0x4DB360); the stop is `Gangster_squad_stop` 0x4DB3D0(0, 0x14)
//!     (him and every squad hood: a new order when he has none, `GoalList_push_stop`, slot `+0x80`).
//! - 0x1A / 0x1B (0x462F30) never run `Hood_tick`: a counted stub.
//!
//! Emulator golden: `tools/tick2cases.py` (families hood, wait, escort, release),
//! `crates/sim/tests/pace_golden.rs`.

use super::hood_goals;
use super::people::{self, Person, PeopleRun};
use crate::behaviour::Pos;
use crate::patrol::engine::{self, Pace, PaceInput, WalkView};
use crate::patrol::officer;
use crate::patrol::point::{distance, dx_sub, dy_sub};
use crate::world::{ObjData, ObjId, Ref, World};

/// Slot `+0x138` of the person `p` (see the module documentation).
pub fn slot_138(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    match p.body.class {
        0x1D => hood_keep_pace(p, w, r),
        0x1C | 0x1F => gangster_pace(p, w, r),
        _ => r.stubs.hit(people::virtual_call_stub(0x138)),
    }
}

fn set_action(p: &mut Person, r: &PeopleRun, a: u8) {
    p.body.action = a;
    p.body.anim = people::anim_index(r.d.actions, p.body.body, a);
}

/// `Hood_keep_pace` 0x6F8050 on the World.
pub fn hood_keep_pace(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(g) = w.obj(p.id).link("+0xBC").and_then(Ref::obj) else { return };
    if w.is_removed(g) {
        return;
    }
    let Some(bp) = r.load(w, g) else { return };
    let i = PaceInput {
        active: p.body.life == 0 && p.order.is_some(),
        action: p.body.action,
        me: p.body.pos,
        mine: engine::walking_goal(&p.goals).filter(|g| g.kind() == 2).map(WalkView::of),
        boss: bp.body.pos,
        boss_has_order: bp.order.is_some(),
        boss_goal: engine::walking_goal(&bp.goals).map(|g| (g.kind(), WalkView::of(g))),
        on_pavement: r.d.map.on_pavement(p.body.pos),
    };
    match engine::keep_pace(&i) {
        Pace::Nothing => {}
        Pace::Action(a) => set_action(p, r, a),
        Pace::Stop => {
            officer::push_stop(p, 0, 0x14);
            hood_goals::start_goal(p, w, r);
        }
    }
}

/// How far squad hood `them` lags behind `me` along my walk goal's direction (0x4DB29E..0x4DB306, disassembly):
/// `dx = Pos_dx_sub(me → them)`, `dy` likewise; `u = dx` when dx and the goal's x step have opposite signs, else
/// 0; then `dy < 0` with a positive y step replaces `u` when `|dy| > u`, `dy > 0` with a negative y step when
/// `dy > u` (signed compares, as the original). The caller waits when `|u| > 100`.
pub fn squad_lag(me: Pos, mine: WalkView, them: Pos) -> i32 {
    let dx = dx_sub(me, them);
    let dy = dy_sub(me, them);
    let mut u = 0;
    if (dx < 0 && mine.dx > 0) || (dx > 0 && mine.dx < 0) {
        u = dx;
    }
    if dy < 0 {
        if mine.dy > 0 && dy.wrapping_abs() > u {
            u = dy;
        }
    } else if dy > 0 && mine.dy < 0 && u < dy {
        u = dy;
    }
    u
}

/// `Gangster_pace` 0x4DA9D0 on the World.
pub fn gangster_pace(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.f_84 & 0x80 == 0 {
        squad_wait(p, w, r);
    } else if p.body.life == 0 {
        escorted(p, w, r);
    }
}

/// Mode "free" of 0x4DA9D0: wait for a squad hood that is too far behind.
fn squad_wait(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.order.is_none() {
        return;
    }
    let Some(mine) = engine::walking_goal(&p.goals).filter(|g| g.kind() == 2).map(WalkView::of) else { return };
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mp) = r.load(w, m) else { continue };
        if mp.order.is_none() {
            continue;
        }
        let Some(mg) = engine::walking_goal(&mp.goals) else { continue };
        if mg.kind() != 2 || mg.b[0x10] > 1 {
            continue;
        }
        if squad_lag(p.body.pos, mine, mp.body.pos).wrapping_abs() > 100 && r.d.map.on_pavement(p.body.pos) {
            officer::push_stop(p, 0, 0x10);
            hood_goals::start_goal(p, w, r);
            return;
        }
    }
}

/// The arrested gangster's pace rule (0x4DAA10..0x4DB15A): [`engine::keep_pace`] with the plain head goals.
pub fn escort_pace(action: u8, me: Pos, mine: Option<WalkView>, escort: Pos, escort_order: bool, escort_head: Option<(u8, WalkView)>, on_pavement: bool) -> Pace {
    engine::keep_pace(&PaceInput { active: true, action, me, mine, boss: escort, boss_has_order: escort_order, boss_goal: escort_head, on_pavement })
}

fn escorted(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let esc = w.obj(p.id).link("+0xA4").and_then(Ref::obj).filter(|&e| !w.is_removed(e));
    let ep = esc.and_then(|e| r.load(w, e)).filter(|e| e.body.life == 0);
    let Some(ep) = ep else {
        release(p, w, r);
        return;
    };
    if p.order.is_none() {
        return;
    }
    let Some(mine) = p.goals.front().filter(|g| g.kind() == 2).map(WalkView::of) else { return };
    let pace = escort_pace(
        p.body.action,
        p.body.pos,
        Some(mine),
        ep.body.pos,
        ep.order.is_some(),
        ep.goals.front().map(|g| (g.kind(), WalkView::of(g))),
        r.d.map.on_pavement(p.body.pos),
    );
    match pace {
        Pace::Nothing => {}
        Pace::Action(a) => squad_action(p, w, r, a),
        Pace::Stop => squad_stop(p, w, r, 0, 0x14),
    }
}

/// 0x4DB360(action): `+0x11` = action and `+0x59` = its animation on him and every hood of `+0x114`.
pub fn squad_action(p: &mut Person, w: &mut World, r: &mut PeopleRun, a: u8) {
    set_action(p, r, a);
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        set_action(&mut mp, r, a);
        r.store(w, &mp);
    }
}

/// `Gangster_squad_stop` 0x4DB3D0(mode, ticks): when he stands on pavement, he and every hood of `+0x114` (dead
/// ones too) get a new order if they have none (`Order_ctor`: one order id each), a stop goal
/// (`GoalList_push_stop`) and slot `+0x80` (`Hood_start_goal`).
pub fn squad_stop(p: &mut Person, w: &mut World, r: &mut PeopleRun, mode: u8, ticks: i16) {
    if !r.d.map.on_pavement(p.body.pos) {
        return;
    }
    if p.order.is_none() {
        p.order = Some(people::new_order(r.next_order_id));
    }
    officer::push_stop(p, mode, ticks);
    hood_goals::start_goal(p, w, r);
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        if mp.order.is_none() {
            mp.order = Some(people::new_order(r.next_order_id));
        }
        officer::push_stop(&mut mp, mode, ticks);
        hood_goals::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
}

/// The arrested gangster let go when his escort is gone (0x4DB15F..0x4DB1F6): `+0xA4` = 0, bit 7 of `+0x84`
/// cleared on him and every squad hood, his order queue `+0x88` cleared (`OrderList_clear`), his current order
/// becomes type 0x10 (return) to [`gang_nearest_base`] (the other order fields stay), his goals are cleared
/// (`GoalList_clear`), then slot `+0xC8` (`Gangster_copy_order_to_squad`) and `+0x80` (`Hood_start_goal`). The
/// original uses `+0x54` and the gang `+0x74` without a test (it would crash without them; here nothing more
/// happens then, counted).
pub fn release(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    officer::set_link(w, p.id, "+0xA4", None);
    p.body.f_84 &= !0x80;
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        mp.body.f_84 &= !0x80;
        r.store(w, &mp);
    }
    crate::patrol::answer::clear_queue(w, p.id);
    let gang = w.obj(p.id).link("+0x74").and_then(Ref::obj);
    let base = gang.and_then(|g| gang_nearest_base(w, g, p.body.pos));
    let (Some(o), Some(base)) = (p.order.as_mut(), base) else {
        r.stubs.hit("Gangster_pace release without an order +0x54 or a gang +0x74 (the original crashes)");
        return;
    };
    o.f_10 = 0x10;
    o.pos_14 = formats::save::objects::Pos { x: base.x, y: base.y, f_4: base.sx as u8, f_5: base.sy as u8 };
    p.goals.clear();
    super::gangster_orders::copy_order_to_squad(p, w, r);
    hood_goals::start_goal(p, w, r);
}

/// 0x6E1350(gang, from): the gang's base spot nearest to `from` — its HQ spot `+0x2D0` (with its sub-tile bytes),
/// or a tile of its kind-2 list `+0x1FC` whose illegal business type `+0x54` is 10, at the tile's `+4` / `+5` with
/// the sub-tile bytes of `Pos_ctor` (0x30, 0x30), when strictly nearer (`Pos_distance` 0x60ACF0; the list in
/// order). `None` when `gang` is not a gang object.
pub fn gang_nearest_base(w: &World, gang: ObjId, from: Pos) -> Option<Pos> {
    let gi = w.gangs.iter().position(|g| g.boss == gang)?;
    let ObjData::Gang(d) = &w.obj(gang).data else { return None };
    let hq = Pos { x: d.pos_2d0.x, y: d.pos_2d0.y, sx: d.pos_2d0.f_4 as i8, sy: d.pos_2d0.f_5 as i8 };
    let tiles = w.gangs[gi].tiles.tiles_1fc.iter().filter_map(|t| {
        let tile = crate::gang_ai_recruit::saved_tile(w, i32::from(t[0]), i32::from(t[1]))?;
        match &tile.body {
            formats::save::city::TileBody::Kind2 { k2, .. } => Some((t[0], t[1], k2.b_54)),
            _ => None,
        }
    });
    Some(nearest_base(hq, tiles, from))
}

/// The choice of 0x6E1350 on plain values: `hq` (the gang's `+0x2D0`), the tiles of list `+0x1FC` as (x, y, illegal
/// type `+0x54`) in list order.
pub fn nearest_base(hq: Pos, tiles: impl IntoIterator<Item = (u16, u16, u8)>, from: Pos) -> Pos {
    let mut best = hq;
    for (x, y, typ) in tiles {
        if typ != 10 {
            continue;
        }
        let c = Pos { x: (x as i16), y: (y as i16), sx: 0x30, sy: 0x30 };
        if distance(from, c) < distance(from, best) {
            best = c;
        }
    }
    best
}

#[cfg(test)]
mod squad_lag_tests {
    use super::*;

    fn p(x: i16, y: i16) -> Pos {
        Pos { x, y, sx: 0x30, sy: 0x30 }
    }

    fn walk(dx: i8, dy: i8) -> WalkView {
        WalkView { dx, dy, run: 0 }
    }

    /// `squad_lag` (0x4DB29E..0x4DB306, disassembly): only a squad hood **behind** me along my walking direction
    /// counts, in sub-units (`Pos_dx_sub` 0x60ACD0 = tiles × 0x60 + the sub-tile bytes), and the caller's test is
    /// `|u| > 100`. The three signed comparisons are the original's, quirks included: the `dy < 0` branch compares
    /// `|dy| > u` against `u` itself (so it always wins over a negative `u`), and the `dy > 0` branch replaces a
    /// negative `u` with `dy` (`u < dy`).
    #[test]
    fn squad_lag_counts_only_a_hood_behind_the_walk() {
        let me = p(10, 10);
        // along x: behind me (my step +x) is the lag; ahead is nothing; no x step is not "opposed"
        assert_eq!(squad_lag(me, walk(1, 0), p(9, 10)), -96);
        assert_eq!(squad_lag(me, walk(-1, 0), p(11, 10)), 96);
        assert_eq!(squad_lag(me, walk(1, 0), p(11, 10)), 0);
        assert_eq!(squad_lag(me, walk(0, 0), p(9, 10)), 0);
        // the caller's threshold: 1 tile 5 sub-units behind waits, 1 tile does not
        assert_eq!(squad_lag(me, walk(1, 0), Pos { x: 9, y: 10, sx: 0x30 - 5, sy: 0x30 }), -101);
        // along y: my step +y with the hood above me (dy < 0) takes the y lag
        assert_eq!(squad_lag(me, walk(0, 1), p(10, 9)), -96);
        assert_eq!(squad_lag(me, walk(0, -1), p(10, 11)), 96);
        // dy < 0 wins even against a negative u (the quirk: |dy| > u is true for every negative u)
        assert_eq!(squad_lag(me, walk(1, 1), p(9, 10)), -96, "dy = 0: the x branch alone");
        assert_eq!(squad_lag(me, walk(1, 1), p(9, 9)), -96, "dx and dy both -96: still -96");
        // dy > 0 replaces a negative u when u < dy (a hood behind in x but above in y reports +dy)
        assert_eq!(squad_lag(me, walk(1, -1), p(9, 11)), 96);
        // the sub-tile bytes are part of the lag
        assert_eq!(squad_lag(Pos { x: 10, y: 10, sx: 0x30, sy: 0x30 }, walk(1, 0), Pos { x: 9, y: 10, sx: 0x2B, sy: 0x30 }), -101);
    }
}
