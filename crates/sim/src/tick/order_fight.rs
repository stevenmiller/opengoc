// SPDX-License-Identifier: GPL-3.0-or-later
//! The fight orders of a gangster: **assault** (24, `Order_assault_step` 0x4D6060) and **kill** (26, 0x4D6E40) with
//! their callees `Order_outnumber_ok` 0x4E02E0 and the target's reaction (virtual `+0xA8` of the gangster classes,
//! 0x4E0620). Code-read from the decompile; docs/systems/orders.md "Fight orders".
//!
//! Two target kinds: class 0x0F (a shopkeeper / civilian in his business: walk to the door, squad goes in, act
//! 0x4DFCB0 / 0x4E0220) and everything else (gangsters 0x1C / 0x1D / 0x1F, police 0x11..0x14, ...).
//!
//! Person target, assault: phase 0 the tail push of the tail order ([`super::tail::step`]), phase 1 the checks and
//! the target's reaction (0: back to phase 0, 1: melee goal on the target's leader and phase 2, 2: the target
//! shoots at us or we attack him: [`super::attack::gangster_attack`], phase 0), phase 2 -> 5, 3 -> 4, 4 (the act
//! roll 0x4DFCB0, stub: always succeeds) -> 5, 5 (hit effects 0x4DE430(100), stub) -> done.
//! Person target, kill: phase 0 without a gun (weapon `+0xC4` not 1, 2, 3, 9, 10) turns the order into an assault
//! (type 0x18) and returns; with a gun the same tail push; phase 1 the same checks, but at the end the order is
//! planned as type 3 (a shoot goal on the target) and stays type 0x1A; phase 2 reports the result (dead target:
//! success, phase 3, effects 0x4DE430(200) stub), phase 3 -> 4, phase 4 the kill act 0x4E0220 (stub) -> phase 2.
//!
//! Ported since: the speeches (`tick::sounds`), the order-failed report 0x481290 (`message_log`), hit effects
//! 0x4DE430, the act roll 0x4DFCB0 and the act 0x4E0220 (`order_business`), the unarmed switch 0x4E0AB0, the
//! target's slot `+0xAC` ([`slot_ac`], run 51 a), the assault's phase-5 attitude hit (run 51 a), the squad entering
//! 0x665A90 and slot `+0x8C` ([`super::squad_enter`]), the sidestep from officers (0x608B00 + `Path_plan`).
//! Emulator goldens: `tests/order_fight_golden.rs` (phase 1, the reaction 0x4E0620, the melee goals 0x4E0C90).
//! An officer target's slot `+0xA8` is ported too ([`officer_reaction`], run 51 g; emulator:
//! `order_fight_golden::order_fight_officer_targets_golden`).

use super::goals::Goal;
use super::order_business::{assault_act, hit_effects, street_tile_near, kill_act, idx, is_human, kind, my_gang, order_pos, report_failed, rivals_ok, say, set_order_pos};
use super::sounds::Ph;
use super::order_steps::{next_order, phase, push_stop_wait, squad_ready, walk_squad, walk_to_target, with_phase};
use super::people::{handle, order_flags, set_order_flags, PeopleRun, Person};
use crate::behaviour::Pos;
use crate::patrol::officer::{link_obj, push_stop, shooting_at};
use crate::world::{ObjId, World};

pub const ASSAULT: u8 = 0x18;
pub const KILL: u8 = 0x1A;

fn class(w: &World, t: ObjId) -> u8 {
    w.obj(t).data.entity().map_or(0, |e| e.kind)
}

/// `+0x24 & 0x38000000 != 0`.
fn gone(w: &World, t: ObjId) -> bool {
    w.is_removed(t) || w.obj(t).data.life_state() != Some(0)
}

fn pos_of(w: &World, t: ObjId) -> Option<Pos> {
    let e = w.obj(t).data.entity()?;
    Some(Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

fn set_done(p: &mut Person) {
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    set_order_flags(o, f | 1);
}

fn set_phase(p: &mut Person, ph: u16) {
    let o = p.order.as_mut().unwrap();
    let f = order_flags(o);
    set_order_flags(o, with_phase(f, ph));
}

/// `Order_outnumber_ok` 0x4E02E0 (this = the gangster, arg = the target): my group size (his hoods + 1) against the
/// target's group (police: the members list; `+0xA0` / `+0xA4` are the counts of the FBI leader's `+0x94` / the
/// detective's `+0x98` member lists, game-list header head / tail / cursor / count `+0xC`; gangsters: `+0x120`,
/// list `+0x114`). Order flag bit 1: with a gun (`+0x148`) his group may be twice as big, without 1.5 times.
pub fn outnumber_ok(w: &World, p: &Person, t: ObjId) -> bool {
    let mine = w.obj(p.id).child_list("hoods").len() as i32;
    let hoods = |id: ObjId| w.obj(id).child_list("hoods").len() as i32;
    let members = |id: ObjId| w.obj(id).child_list("members").len() as i32;
    let tc = class(w, t);
    let count = match tc {
        0x11 | 0x13 => link_obj(w, t, "+0x88").map(members),
        0x12 | 0x14 => Some(members(t)),
        0x1C | 0x1F => Some(hoods(t)),
        0x1D => link_obj(w, t, "+0xBC").map(hoods),
        _ => return true,
    };
    let flag1 = p.order.as_ref().is_some_and(|o| order_flags(o) & 2 != 0);
    let armed = flag1 && super::messages::armed(w, p.id);
    outnumber_calc(mine, count, flag1, armed)
}

/// The arithmetic of `Order_outnumber_ok` 0x4E02E0: `mine` = the count `+0x120` of my hoods, `count` = the target's
/// group count (`None` when the link of a policeman / lieutenant is null), `flag` = order flag bit 1 (`+0xC & 2`),
/// `armed` = virtual `+0x148` (only asked when the flag is set). My group is `mine + 1`, the target's `count + 1`
/// (a null link: 1); without the flag it may not be bigger than mine, with it twice as big with a gun, else 1.5
/// times.
pub fn outnumber_calc(mine: i32, count: Option<i32>, flag: bool, armed: bool) -> bool {
    let mine = mine + 1;
    let theirs = count.map_or(1, |c| c + 1);
    if !flag {
        return theirs <= mine;
    }
    if armed {
        theirs <= mine * 2
    } else {
        theirs * 2 <= mine * 3
    }
}

/// The target's leader as the melee reaction sees it (0x4D6060 at 0x4D6940): a 0x1C himself, a 0x1D his `+0xBC`, a
/// 0x1F his `+0xBC` when his `+0xC0` is not himself, else himself; other classes none.
pub(super) fn leader(w: &World, t: ObjId) -> Option<ObjId> {
    match class(w, t) {
        0x1C => Some(t),
        0x1D => link_obj(w, t, "+0xBC"),
        0x1F if link_obj(w, t, "+0xC0") != Some(t) => link_obj(w, t, "+0xBC"),
        0x1F => Some(t),
        _ => None,
    }
}

/// `Person_hold_ground` 0x5DE4B0 (vtable slot `+0xAC` of every person class but 0x1C / 0x1F; run 51 a, decompile
/// and raw bytes): with an order, its flag bit 4 is set, `0x5663E0` on its goal list drops every stop goal (kind 1)
/// and sets byte `+0x10` = 1 of every walk goal (kind 2); then a person with action 0 gets action 1 and its
/// animation (`Sprite_anim_index` 0x48A750). Without an order nothing.
pub fn hold_ground(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    use super::goals::GoalCtx;
    let Some(o) = p.order.as_mut() else { return };
    let f = order_flags(o);
    set_order_flags(o, f | 0x10);
    p.goals.retain(|g| g.kind() != 1);
    for g in p.goals.iter_mut().filter(|g| g.kind() == 2) {
        g.b[0x10] = 1;
    }
    if p.body.action == 0 {
        p.body.action = 1;
        let ctx = r.ctx(w);
        p.body.anim = ctx.anim_index(p.body.body, 1);
    }
}

/// Vtable slot `+0xAC`: 0x1C / 0x1F `Gangster_hold_ground` 0x4E08B0 ([`hold_ground`] on himself, then slot `+0xAC`
/// of every member of his squad `+0x114` in list order: the walk through `+0x11C` / `+0x130`), every other class
/// [`hold_ground`]. `p` is written back before the squad and read again after it.
pub fn slot_ac(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    hold_ground(p, w, r);
    if !matches!(p.body.class, 0x1C | 0x1F) {
        return;
    }
    r.store(w, p);
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        if w.is_removed(h) {
            continue;
        }
        let Some(mut mp) = r.load(w, h) else { continue };
        slot_ac(&mut mp, w, r);
        r.store(w, &mp);
    }
    // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
    r.load_into(w, p.id, p);
}

/// What the target does when the assault order reaches him (virtual `+0xA8(attacker)`): 0x4E0620 for the gangster
/// classes 0x1C / 0x1D / 0x1F. 0 = he holds his ground (his slot `+0xAC`, [`slot_ac`]), 1 = he does not fight back
/// (melee), 2 = he fights (he attacks us, or we start the attack).
pub fn reaction(w: &mut World, r: &mut PeopleRun, me: &Person, t: ObjId) -> u8 {
    if matches!(class(w, t), 0x10 | 0x15 | 0x16 | 0x18 | 0x19 | 0x1A | 0x1B | 0x23 | 0x24) {
        // run 35 M2: the civilian classes' slot +0xA8 is 0x5DE3B0 (vtables, decompiled): an order object if he has
        // none, a close-fight goal (kind 13, phase 7, +8 = the attacker, +0x10 |= 0x3C00 with his facing in bits
        // 3-7) at the head, slot +0x80, answer 1 (emulator: order_fight_officers_golden fof_4 / 5 / 14 / 15)
        let Some(mut tp) = r.load(w, t) else { return 0 };
        if tp.order.is_none() {
            tp.order = Some(super::people::new_order(r.next_order_id));
        }
        let mut g = Goal::new(13);
        g.set_u32(8, handle(me.id));
        g.b[0xC] = 7;
        let b = g.u32(0x10) | 0x3C00;
        g.set_u32(0x10, (b & !0xF8) | ((u32::from(tp.body.dir) << 3) & 0xF8));
        tp.goals.push_front(g);
        super::messages::start_goal(&mut tp, w, r);
        r.store(w, &tp);
        return 1;
    }
    if matches!(class(w, t), 0x11..=0x14) {
        return officer_reaction(w, r, me, t);
    }
    if !matches!(class(w, t), 0x1C | 0x1D | 0x1F) {
        r.stubs.hit("target slot +0xA8 of a class other than civilians, officers and gangsters");
        return 0;
    }
    let Some(mut tp) = r.load(w, t) else { return 0 };
    // already shooting: he shoots at the attacker
    if shooting_at(w, t) != -1 {
        super::attack::gangster_attack(&mut tp, w, r, Some(me.id));
        r.store(w, &tp);
        return 2;
    }
    if super::messages::in_melee(&tp, w) {
        return 1;
    }
    let my_gang = (me.body.f_84 & 0x1F) as u8;
    let attitude = crate::police_week::actor_attitude_in(w, t, my_gang) as u8;
    let intelligence = w.obj(t).data.hood_base().map_or(0, |b| b.intelligence);
    let base = super::gang_fight::odds_base(tp.order.as_ref().map(|o| (o.f_10, order_flags(o) & 2 != 0)), attitude, intelligence);
    let atk_hoods = w.obj(me.id).child_list("hoods").len() as u8;
    let tgt_hoods = w.obj(t).child_list("hoods").len() as u8;
    let s = base.wrapping_sub(atk_hoods.wrapping_add(1)).wrapping_add(1).wrapping_add(tgt_hoods);
    let far = {
        let (a, b) = (tp.body.pos, me.body.pos);
        super::goals::sub_dx(a, b).abs() > 0x2F || super::goals::sub_dy(a, b).abs() > 0x2F
    };
    if s <= 2 && far {
        slot_ac(&mut tp, w, r);
        r.store(w, &tp);
        return 0;
    }
    let armed = super::messages::armed(w, t);
    let stance = crate::actions::gang_of(w, t)
        .and_then(|g| match &w.obj(g).data {
            crate::world::ObjData::Gang(d) if my_gang < 4 => Some(d.stance[usize::from(my_gang)]),
            _ => None,
        })
        .unwrap_or(0);
    let fights = armed
        && match stance {
            0..=2 => intelligence < 0x10,
            _ => true,
        };
    if !fights {
        // 0x4E0C90 (this = the target, arg = the attacker; calls at 0x4E076A / 0x4E07F0)
        super::order_steps4::melee_goals_p(&mut tp, w, r, me.id);
        r.store(w, &tp);
        return 1;
    }
    super::attack::gangster_attack(&mut tp, w, r, Some(me.id));
    r.store(w, &tp);
    2
}

/// Slot `+0xA8` of the officer classes (run 51 g, decompiles of the four slots, disassembly of the caller):
/// - 0x11 `Policeman_assault_reaction` 0x51B5C0 / 0x13 `FbiAgent_assault_reaction` 0x429A30: his leader `+0x88`'s
///   slot `+0xA8`; without a leader the caller's `EAX` with its low byte cleared, and the caller (0x4D68AA: `XOR ECX,
///   ECX; MOV CL, AL`) switches on the low byte only, so that is 0;
/// - 0x12 `Detective_assault_reaction` 0x74AB40 / 0x14 `FbiLeader_assault_reaction` 0x5874F0: not shooting (slot
///   `+0xB4` = −1): a heap order (`Order_ctor`: one order id) of type 0x1A, place `+0x14` = the attacker's `+4..+9`,
///   target `+0x1C` = the attacker, given with `Detective_take_order` 0x74A4C0 / 0x587310 (a second id; the heap
///   order is deleted); shooting: slot `+0xFC` (0x7457B0) / `+0x100` (0x582EE0), the squad opens fire on the
///   attacker. Answer 2. No life test.
///
/// Emulator (`order_fight_officer_targets_golden`, Week 25.011): foa_6, the detective 0x113F takes the chase order
/// (type, place, target = the attacker, goals, seed: 26 draws; the unarmed attacker then gets 0x4E0AB0's order);
/// foa_4 / 5 / 8, a policeman with `+0x88` zeroed: phase 0. The forward to a leader with the outnumber test passed
/// (run 51 o, foa_9..12: the armed gangster 0x1302 with flag bit 1 against detectives with one member): the
/// detective and his member take the chase order on the attacker (the member's copy keeps the target `+0x1C`), the
/// attacker goes back to phase 0; foa_13 without flag bit 1: outnumbered.
fn officer_reaction(w: &mut World, r: &mut PeopleRun, me: &Person, t: ObjId) -> u8 {
    match class(w, t) {
        0x11 | 0x13 => match crate::patrol::officer::boss(w, t) {
            Some(l) => reaction(w, r, me, l),
            None => 0,
        },
        _ => {
            let Some(mut tp) = r.load(w, t) else { return 0 };
            if shooting_at(w, t) == -1 {
                let mut head = super::people::new_order(r.next_order_id);
                head.f_10 = KILL;
                head.pos_14.x = me.body.pos.x;
                head.pos_14.y = me.body.pos.y;
                head.pos_14.f_4 = me.body.pos.sx as u8;
                head.pos_14.f_5 = me.body.pos.sy as u8;
                let st = crate::patrol::officer::Street::build(w);
                crate::patrol::messages::take_order(&mut tp, w, r, &st, head, Some(me.id));
            } else {
                crate::patrol::officer::squad_open_fire(&mut tp, w, r, Some(me.id));
            }
            r.store(w, &tp);
            2
        }
    }
}

/// The kill order does not report a target that is dying (1) or killed (2).
fn kill_report(w: &World, t: Option<ObjId>) -> bool {
    !t.is_some_and(|t| matches!(w.obj(t).data.life_state(), Some(1) | Some(2)))
}

/// End of the order for a reason that is reported (the speech `ph` of the human gang, order-failed report), then
/// done. The phrases: arrival test failed "Targetdestroyed1/2", target gone "Targetdead1/2", outnumbered
/// "Enemyspotted1/2" (0x4D6060 / 0x4D6E40).
fn fail(p: &mut Person, w: &mut World, r: &mut PeopleRun, kill: bool, ph: Ph) {
    let human = is_human(w, my_gang(w, p));
    say(w, p, human, ph);
    let t = link_obj(w, p.id, "route.+0x1C");
    if !kill || kill_report(w, t) {
        report_failed(w, r, p, (p.body.f_84 & 0x1F) as u8);
    }
    set_done(p);
}

/// Phase 0 of a civilian target: the order position = his tile, a street spot in front of his building,
/// `Gangster_walk_to_target`, phase 1.
fn civilian_phase0(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    if !squad_ready(w, p.id) {
        push_stop_wait(p, w, r);
        return;
    }
    let (tx, ty) = w.obj(t).data.actor().map_or((0, 0), |a| (i16::from(a.f_3e), i16::from(a.f_3f)));
    let old = order_pos(p);
    let pick = Pos { x: tx, y: ty, sx: old.sx, sy: old.sy };
    set_order_pos(p, pick);
    if let Some((bi, k)) = idx(w, tx, ty) {
        if (1..11).contains(&kind(w, bi, k)) {
            let mut spot = pick;
            if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
                set_order_pos(p, spot);
            }
        }
    }
    walk_to_target(p, w, r);
    set_order_pos(p, pick);
    set_phase(p, 1);
}

/// The arrival test of phase 1 (`Pos_street_tile_near` with no building pre-test, as the decompiles of 0x4D6060 /
/// 0x4D6E40 and the bribe's emulator case bof_0, run 49 a6; rivals 0x4DD1B0, `Other_officers_near` 0x4C6A10),
/// then go on: a civilian target (`person` false) walks the squad up (0x4C56E0(-1)), a sound draw, slot `+0x8C`,
/// phase 2 (both orders: `& 0x8bff | 0x800`); a person target in a building on my tile (0x4D6060 / 0x4D6E40 phase 1)
/// does not walk the squad, the assault makes the sound draw, the kill none, slot `+0x8C`, phase 3 (`| 0xc00`).
/// Emulator golden `order_fight_golden` (16 person-arrival cases: 1 game draw, assault 1 CRT draw, kill 0).
fn arrival(p: &mut Person, w: &mut World, r: &mut PeopleRun, f: u16, kill: bool, person: bool) {
    if !squad_ready(w, p.id) {
        push_stop_wait(p, w, r);
        return;
    }
    let pos = order_pos(p);
    let street_ok = street_tile_near(w, r, (p.body.f_84 & 0x1F) as u8, pos.x, pos.y);
    // run 35 M2: `Other_officers_near` 0x4C6A10 at the order's place `+0x14`, last (0x4D6060 / 0x4D6E40 phase 1)
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    if !(street_ok && rivals_ok(w, r.d.map, p, pos.x, pos.y) && !super::order_business::officers_at_order(p, w, r, target)) {
        fail(p, w, r, kill, Ph::Rand(4, 2));
        return;
    }
    if f & 0x100 == 0 {
        if !person {
            walk_squad(p, w, r);
        }
        if !(person && kill) {
            // kill: "Kill1..4"; assault: "WordWanted1..3"
            let human = is_human(w, my_gang(w, p));
            say(w, p, human, if kill { Ph::Rand(0x29, 4) } else { Ph::Rand(0x1D, 3) });
        }
        super::squad_enter::arrival_alarm(p, w, r);
        set_phase(p, if person { 3 } else { 2 });
    } else {
        set_order_flags(p.order.as_mut().unwrap(), f & !0x100);
        super::order_steps4::wait_order(p, w, r); // Gangster_wait_order 0x4DC130
    }
}

/// Phase 1 for a person target. Dead target -> done; he stands in a building on my tile -> the arrival test (phase
/// 3); counter `+0x20` below 1 -> wait 0xA0 ticks and start over; outnumbered -> done; officers near -> sidestep;
/// then the target's reaction (assault) or the plan towards him (kill).
fn person_phase1(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, f: u16, kill: bool) {
    if gone(w, t) {
        fail(p, w, r, kill, Ph::Rand(0x4A, 2));
        return;
    }
    if let Some(tp) = pos_of(w, t) {
        let in_b = r.d.map.tile(tp.x.into(), tp.y.into()).is_some_and(|x| x.is_building());
        if in_b && (tp.x, tp.y) == (p.body.pos.x, p.body.pos.y) {
            let o = p.order.as_mut().unwrap();
            o.pos_14.x = tp.x;
            o.pos_14.y = tp.y;
            o.pos_14.f_4 = tp.sx as u8;
            o.pos_14.f_5 = tp.sy as u8;
            arrival(p, w, r, f, kill, true);
            return;
        }
    }
    if (p.order.as_ref().unwrap().f_20.0 as i32) < 1 {
        if kill {
            set_phase(p, 2);
            return;
        }
        push_stop(p, 0, 0xA0);
        super::hood_goals::start_goal(p, w, r);
        set_phase(p, 0);
        super::gangster_orders::copy_order_to_squad(p, w, r);
        return;
    }
    if !outnumber_ok(w, p, t) {
        fail(p, w, r, kill, Ph::Rand(2, 2));
        return;
    }
    let officers = {
        use super::fight_counts::{ent, other_officers_near, WorldCounts};
        let lawyer = super::gangster_orders::lawyer_gang(w, p.id);
        let order = p.order.as_ref().map(|o| (order_flags(o), Some(ent(w, t))));
        let at0 = p.body.pos;
        let mut c = WorldCounts { w: &mut *w, r: &mut *r, at: at0 };
        let at = c.tile();
        other_officers_near(&mut c, at, lawyer, order)
    };
    if officers {
        let human = is_human(w, my_gang(w, p));
        say(w, p, human, Ph::Rand(2, 2)); // "Enemyspotted1/2"
        // a stop goal (assault 0xA6 ticks, kill 0xA0), then a running path to the nearest street spot
        // (0x608B00 on a copy of my position, `Path_plan` 0x564060(me, spot, 1, 0))
        push_stop(p, 0, if kill { 0xA0 } else { 0xA6 });
        let from = p.body.pos;
        let mut to = from;
        crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut to);
        super::people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, 1, 0);
        super::hood_goals::start_goal(p, w, r);
        set_phase(p, 0);
        super::gangster_orders::copy_order_to_squad(p, w, r);
        return;
    }
    if class(w, t) < 0x10 {
        return;
    }
    if kill {
        // Order_plan as type 3 (a shoot goal on him): the type is 3 while the order is copied to the squad, so the
        // hoods keep 3, and his own goes back to 0x1A after the calls (0x4D6E40). +0x50 is not written before the
        // call (a second plan clears the goals, but the step runs with an empty goal list)
        r.markers.plan(p.id, p.order.as_ref());
        set_order_type(p, 3);
        p.goals.clear();
        let mut g = Goal::new(3);
        g.set_u32(8, handle(t));
        p.goals.push_front(g);
        p.order.as_mut().unwrap().f_20 = formats::save::objects::Wide(0);
        super::gangster_orders::copy_order_to_squad(p, w, r);
        super::hood_goals::start_goal(p, w, r);
        set_order_type(p, KILL);
        return;
    }
    match reaction(w, r, p, t) {
        0 => set_phase(p, 0),
        2 => {
            if !super::messages::armed(w, p.id) {
                unarmed_switch(p, w, r);
                return;
            } else if shooting_at(w, p.id) == -1 {
                super::attack::gangster_attack(p, w, r, Some(t));
            }
            set_phase(p, 0);
        }
        _ => {
            let human = is_human(w, my_gang(w, p));
            say(w, p, human, Ph::Rand(0x1D, 3)); // "WordWanted1..3"
            if let Some(l) = leader(w, t) {
                // 0x4E0C90 (this = me, arg = his leader; call at 0x4D6969)
                super::order_steps4::melee_goals_p(p, w, r, l);
            } else {
                let mut g = Goal::new(13);
                g.b[0xC] = 7;
                g.set_u32(8, handle(t));
                let b = g.u32(0x10);
                g.set_u32(0x10, (b & !0xF8) | ((u32::from(p.body.dir) << 3) & 0xF8));
                p.goals.push_front(g);
                super::hood_goals::start_goal(p, w, r);
                for m in w.obj(p.id).child_list("hoods").to_vec() {
                    let Some(mut mp) = r.load(w, m) else { continue };
                    mp.goals.clear();
                    let mut st = Goal::new(1);
                    st.b[0xA] = 1;
                    mp.goals.push_front(st);
                    super::hood_goals::start_goal(&mut mp, w, r);
                    r.store(w, &mp);
                }
            }
            set_phase(p, 2);
        }
    }
}

fn set_order_type(p: &mut Person, t: u8) {
    if let Some(o) = p.order.as_mut() {
        o.f_10 = t;
    }
}

/// `Order_assault_step` 0x4D6060 (order type 24, a gangster / lieutenant without goals).
pub fn assault_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    step(p, w, r, false);
}

/// `Order_kill_step` 0x4D6E40 (order type 26).
pub fn kill_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    step(p, w, r, true);
}

fn step(p: &mut Person, w: &mut World, r: &mut PeopleRun, kill: bool) {
    if p.order.is_none() {
        return;
    }
    let target = link_obj(w, p.id, "route.+0x1C");
    if target.is_none() {
        set_done(p);
    }
    let f = order_flags(p.order.as_ref().unwrap());
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    let t = target.unwrap();
    if class(w, t) == 0x0F {
        civilian(p, w, r, t, f, kill);
    } else {
        person(p, w, r, t, f, kill);
    }
}

/// Phase 0 of a person target: the tail push of 0x4D4460 with kind 3 (assault) instead of 1: counter `+0x20` = 0,
/// phase 1, a tail goal on the target (mode 4, or 3 when `+0x150` bits 2-3 are set), bit 0x40 and the counter
/// `+0x20` = group size when he is already in sight, the order copied to the squad, `+0x80`. Not ready: wait.
fn tail_push(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    if !squad_ready(w, p.id) {
        push_stop_wait(p, w, r);
        return;
    }
    let at = order_pos(p);
    {
        let o = p.order.as_mut().unwrap();
        o.f_20 = formats::save::objects::Wide(0);
    }
    set_phase(p, 1);
    let f150 = match &w.obj(p.id).data {
        crate::world::ObjData::T1C(t) => t.b_0,
        crate::world::ObjData::T1F(t) => t.base.b_0,
        _ => 0,
    };
    let mode = if f150 & 0xC == 0 { 4 } else { 3 };
    if f150 & 0xC != 0 {
        // run 35 M: `+0xB8 &= ~2` on him and on every hood of his squad `+0x114` (0x4D64F0..0x4D6580)
        super::order_steps::set_b8_bit1(w, p.id, false);
    }
    let mut g = Goal::new(6);
    g.set_u32(8, handle(t));
    g.set_pos(0x10, at);
    g.set_u32(0x18, super::tail::tail_bits(3, mode));
    p.goals.push_front(g);
    if super::hood_goals::search(p, w, r, Some(t)).is_some() {
        let b = p.goals[0].u32(0x18);
        p.goals[0].set_u32(0x18, b | 0x40);
        let n = w.obj(p.id).child_list("hoods").len() as u32;
        p.order.as_mut().unwrap().f_20 = formats::save::objects::Wide(n + 1);
    }
    super::gangster_orders::copy_order_to_squad(p, w, r);
    super::hood_goals::start_goal(p, w, r);
}

fn person(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, f: u16, kill: bool) {
    match phase(f) {
        0 => {
            if kill {
                let weapon = super::hood_goals::hood(&w.obj(p.id).data).map_or(0, |h| h.weapon);
                if !super::messages::is_gun(weapon) {
                    // no gun: the kill order becomes an assault (the type byte is rewritten)
                    p.order.as_mut().unwrap().f_10 = ASSAULT;
                    return;
                }
            }
            tail_push(p, w, r, t);
        }
        1 => person_phase1(p, w, r, t, f, kill),
        2 => {
            if !kill {
                set_phase(p, 5);
            } else if gone(w, t) {
                set_phase(p, 3);
                set_done(p);
                hit_effects(p, w, r, 200, Some(t));
            } else {
                report_failed(w, r, p, (p.body.f_84 & 0x1F) as u8);
                set_done(p);
            }
        }
        3 => {
            set_phase(p, 4);
            super::squad_enter::enter(p, w, r);
        }
        4 => {
            if kill {
                kill_act(p, w, r, t);
                set_phase(p, 2);
            } else if assault_act(p, w, r, t) {
                set_phase(p, 5);
            } else {
                if (p.body.f_84 & 0x1F) != 0xF {
                    report_failed(w, r, p, (p.body.f_84 & 0x1F) as u8);
                }
                set_done(p);
            }
        }
        5 if !kill => {
            hit_effects(p, w, r, 100, Some(t));
            // run 51 a (bytes 0x4D6DC9..0x4D6DF1): a hood-class target (`Person_is_hood_class` 0x712D30, ECX = the
            // target) with a gang `+0x74`: `Person_set_attitude_hit` 0x6DF6E0 with ECX = that gang, (my gang, 0x10)
            if matches!(class(w, t), 0x1A..=0x1F) {
                if let Some(g) = crate::patrol::officer::link_obj(w, t, "+0x74") {
                    super::plan_finish::attitude_hit(w, g, (p.body.f_84 & 0x1F) as u8, 0x10);
                }
            }
            set_done(p);
        }
        _ => set_done(p),
    }
}

fn civilian(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, f: u16, kill: bool) {
    match phase(f) {
        0 => civilian_phase0(p, w, r, t),
        // both orders go on to phase 2 (0x8bff | 0x800; the earlier port sent the assault to phase 3 and skipped
        // the squad entering)
        1 => arrival(p, w, r, f, kill, false),
        2 => {
            set_phase(p, 3);
            super::squad_enter::enter(p, w, r);
        }
        3 if !kill => {
            if gone(w, t) {
                fail(p, w, r, false, Ph::Rand(0x4A, 2));
            } else {
                assault_act(p, w, r, t);
                super::crime_commit::slot_144(p, w, r, Some(t));
                set_phase(p, 4);
                hit_effects(p, w, r, 100, Some(t));
                set_done(p);
            }
        }
        3 => {
            if gone(w, t) {
                fail(p, w, r, true, Ph::Rand(0x4A, 2));
            } else {
                kill_act(p, w, r, t);
                if gone(w, t) {
                    // 0x4D71B2 repeats the crime already filed by 0x4E0220.
                    // Weekly duplicate removal cannot undo the extra suspicion.
                    if !r.opts.fix_gp10 {
                        super::crime_commit::slot_144(p, w, r, Some(t));
                    }
                    set_phase(p, 4);
                    hit_effects(p, w, r, 200, Some(t));
                }
                set_done(p);
            }
        }
        _ => set_done(p),
    }
}

/// Slot `+0xD4` 0x5E0270 (this = a person, arg = a position): less than one tile away (`Pos_distance` / 0x60) and in
/// line of sight.
fn near_los(p: &Person, w: &mut World, r: &mut PeopleRun, at: Pos) -> bool {
    if crate::patrol::point::distance(p.body.pos, at) / 0x60 >= 1 {
        return false;
    }
    let ctx = r.ctx(w);
    super::goals::line_of_sight(&ctx, p.body.pos, at, false)
}

/// The tail goal's "strong enough vs his leader" slot `+0xC4` 0x4E1D30 (kind 3 of the tail, the assault's): he
/// himself can shoot at the position (`Hood_can_shoot` 0x6F97A0, slot `+0xC0`), and of his hoods holding a gun
/// (weapon 1, 2, 3, 9, 10) more can shoot than cannot (he counts as one that can).
///
/// Detective 0x74AC10 / FBI leader 0x5875C0 (run 30 E, decompile; emulator t_tt_st): his officer slot `+0xC0`
/// ([`crate::patrol::officer::reach`]), then every squad member (`+0x98` / `+0x94`, no gun test) by his `+0xC0`.
pub fn strong_c4(p: &Person, w: &mut World, r: &mut PeopleRun, at: Pos) -> bool {
    if matches!(p.body.class, 0x12 | 0x14) {
        if !crate::patrol::officer::reach(p, w, r, at) {
            return false;
        }
        let (mut yes, mut no) = (1, 0);
        for m in w.obj(p.id).child_list("members").to_vec() {
            let Some(mp) = r.load(w, m) else { continue };
            if crate::patrol::officer::reach(&mp, w, r, at) {
                yes += 1;
            } else {
                no += 1;
            }
        }
        return no < yes;
    }
    if !super::hood_goals::can_shoot(p, w, r, at) {
        return false;
    }
    let (mut yes, mut no) = (1, 0);
    for m in w.obj(p.id).child_list("hoods").to_vec() {
        let Some(mp) = r.load(w, m) else { continue };
        if !super::messages::is_gun(super::hood_goals::hood(&w.obj(m).data).map_or(0, |h| h.weapon)) {
            continue;
        }
        if super::hood_goals::can_shoot(&mp, w, r, at) {
            yes += 1;
        } else {
            no += 1;
        }
    }
    no < yes
}

/// Slot `+0xD8` 0x4E1E30 (kind 4 of the tail): the same count over him and every hood with slot `+0xD4`
/// ([`near_los`]); more yes than no.
pub fn strong_d8(p: &Person, w: &mut World, r: &mut PeopleRun, at: Pos) -> bool {
    let mine = near_los(p, w, r, at);
    let (mut yes, mut no) = (u32::from(mine), u32::from(!mine));
    // detective 0x74ACE0 / FBI leader 0x587690: the squad (+0x98 / +0x94; run 30 E)
    let list = if matches!(p.body.class, 0x12 | 0x14) { "members" } else { "hoods" };
    for m in w.obj(p.id).child_list(list).to_vec() {
        let Some(mp) = r.load(w, m) else { continue };
        if near_los(&mp, w, r, at) {
            yes += 1;
        } else {
            no += 1;
        }
    }
    no < yes
}

/// `Gangster_stand_down` 0x4E0AB0 (slot `+0x148` false in the assault): the order ends (flag bit 0; crime report
/// 0x481860 "I've completed the … order." without the far-enough test; the lieutenant's `Lieutenant_order_done` 0x495770 unless flag bit 7), a return-to-base order
/// (type 0x10, a run to the gang's HQ spot `+0x2D0`) replaces it, and he and his hoods put their weapons away
/// (`Hood_set_weapon(0)` 0x6F9970). Run 50 a, decompile 0x4E0AB0: the new order's place starts as his own position,
/// `Pos_move_towards` 0x60B2D0 moves it at most 15 tiles towards the HQ (its street spiral draws), the order gets
/// flag 0x10 (run) for `Gangster_walk_to_target` 0x4C5810, then the flag is cleared and the place becomes the HQ
/// spot itself; `Gangster_squad_beaten` 0x4E1AC0 true → slot `+0xB8` (`Gangster_stand_up` 0x4E1C90, himself and
/// his squad: [`super::stand_up::slot_b8`], run 50 a2).
pub fn unarmed_switch(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if let Some(mut o) = p.order.clone() {
        // 0x4E0ADA: done first, so the lieutenant's plan takes the flag over with the rest of the order
        let f = order_flags(&o) | 1;
        set_order_flags(&mut o, f);
        if f & 0x80 == 0 {
            if (p.body.f_84 & 0x1F) != 0xF && f & 2 != 0 {
                crate::message_log::order_report(w, crate::message_log::KIND_ORDER_DONE, p.id, p.body.f_84, p.body.pos, o.f_10);
            }
            if let Some(lt) = link_obj(w, p.id, "+0xC0") {
                super::order_steps2::lieutenant_order_done(w, p.id, r, lt, &o);
            }
        }
    }
    {
        let obj = w.obj_mut(p.id);
        obj.links.retain(|l| l.field != "route.+0x1C");
    }
    let gang = crate::actions::gang_of(w, p.id);
    let home = gang.and_then(|g| match &w.obj(g).data {
        crate::world::ObjData::Gang(gd) => Some(Pos { x: gd.pos_2d0.x, y: gd.pos_2d0.y, sx: gd.pos_2d0.f_4 as i8, sy: gd.pos_2d0.f_5 as i8 }),
        _ => None,
    });
    let mut o = super::people::new_order(r.next_order_id);
    o.f_10 = 0x10;
    let f = order_flags(&o);
    super::people::set_order_flags(&mut o, f | 0x10);
    let home = home.unwrap_or(p.body.pos);
    let spot = super::tail::move_towards(w, r, p.body.pos, home, 0xF);
    o.pos_14 = formats::save::objects::Pos { x: spot.x, y: spot.y, f_4: spot.sx as u8, f_5: spot.sy as u8 };
    p.order = Some(o);
    p.goals.clear();
    walk_to_target(p, w, r);
    if let Some(o) = p.order.as_mut() {
        let f = order_flags(o);
        super::people::set_order_flags(o, f & !0x10);
        o.pos_14 = formats::save::objects::Pos { x: home.x, y: home.y, f_4: home.sx as u8, f_5: home.sy as u8 };
    }
    if super::melee::squad_beaten(w, r, p) {
        // slot +0xB8 = Gangster_stand_up 0x4E1C90 (run 50 a2, tick::stand_up)
        super::stand_up::slot_b8(p, w, r);
    }
    let mut ids = vec![p.id];
    ids.extend(w.obj(p.id).child_list("hoods").to_vec());
    for id in ids {
        crate::gang_ai_arm::set_weapon(w, id, 0);
    }
    // (the weapon of `p` itself lives in the person copy of the caller's World object)
}

/// GC5: use the usual stand-down, then retire only this squad's assignments for
/// the current week. Otherwise the next order or the lieutenant can send them out
/// again immediately. New street orders can still interrupt their walk home.
pub(super) fn assault_retreat(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(mut p) = r.load(w, id) else { return };
    let street_order = p.order.as_ref().is_some_and(|o| order_flags(o) & 0x80 != 0);
    unarmed_switch(&mut p, w, r);
    r.store(w, &p);
    let mut crew = w.obj(id).child_list("hoods").to_vec();
    crew.push(id);
    for &member in &crew {
        super::order_steps4::clear_queue_88(w, member);
        // A temporary street squad has its old job saved on a regroup marker.
        // Leave the marker and its orders available to any other participants.
        if let Some(&k) = r.markers.at_68.get(&member) {
            let marker = &mut r.markers.list[k];
            if let Some(squad) = &mut marker.squad {
                marker.people.retain(|&m| m != member);
                if squad.leader == Some(member) {
                    squad.leader = None;
                }
                r.markers.at_68.remove(&member);
                if let Some(flags) = crate::street_order::b150(&mut w.obj_mut(member).data) {
                    *flags &= !0xC;
                }
            }
        }
    }
    // Let the scheduler compact the week slots and their car links as usual.
    // Removing hours alone lets it assign fresh jobs to the same people later.
    if let Some(lt) = link_obj(w, id, "+0xC0").filter(|&lt| class(w, lt) == 0x1F) {
        if street_order {
            // Temporary squads can replace a hood. Stand-down skips the usual
            // lieutenant update for these orders, so resolve old slot IDs first.
            crate::order_run::schedule_cleanup(w, lt);
        }
        let links = &mut w.obj_mut(lt).links;
        let n = links.len();
        links.retain(|l| l.field != "slots.+0" || !l.target.obj().is_some_and(|m| crew.contains(&m)));
        if links.len() != n {
            crate::order_run::schedule_cleanup(w, lt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tick::{people, TickState};
    use crate::world::{Link, ObjData, ObjId, Ref, World};
    use formats::save::objects::person::Plan;

    #[test]
    fn shopkeeper_hit_registers_one_crime_and_one_suspicion_charge() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let base = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let police = base.lists.t21.unwrap();
        let lt = ObjId(base.objects.iter().position(|o| matches!(o.data, ObjData::T1F(_))).unwrap() as u32);
        let owner = *base.lists.actors.iter().find(|&&id| base.obj(id).data.life_state() == Some(0)).unwrap();
        let charge = crate::crime_events::crime_suspicion(base.tables.crimes[KILL as usize].suspicion, Some(0x0F)) as u16;
        let suspicion = |w: &World| w.obj(lt).data.hood_base().unwrap().suspicion;
        for (fix, calls) in [(false, 2), (true, 1)] {
            let mut w = base.clone();
            let mut st = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut st;
            let d = people::TickData { map, anims, actions, sin, vehicle_anims };
            let opts = people::PeopleOptions { fix_gp10: fix, ..Default::default() };
            let mut r = PeopleRun { d: &d, stubs, opts, next_order_id, g_16f0: false, unsaved, markers };
            let mut p = r.load(&w, lt).unwrap();
            let mut order = people::new_order(r.next_order_id);
            order.f_10 = KILL;
            p.order = Some(order);
            w.obj_mut(lt).links.retain(|l| l.field != "route.+0x1C");
            w.obj_mut(lt).links.push(Link { field: "route.+0x1C", at: [0; 3], target: Ref::To(owner) });
            set_phase(&mut p, 3);
            kill_step(&mut p, &mut w, &mut r);
            assert!(gone(&w, owner));
            let events = w.obj(police).child_list("events");
            assert_eq!(events.len() - base.obj(police).child_list("events").len(), calls);
            assert_eq!(suspicion(&w).wrapping_sub(suspicion(&base)), charge * calls as u16);
        }
    }

    /// `Gangster_stand_down` 0x4E0AB0 marks the order done (0x4E0ADA) before `Lieutenant_order_done` copies it over
    /// the plan of the week. Skipped without the install.
    #[test]
    fn a_plan_ended_by_standing_down_is_marked_done() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped the stand-down test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let lt = ObjId(w.objects.iter().position(|o| matches!(o.data, ObjData::T1F(_))).unwrap() as u32);
        let mut st = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut st;
        let d = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        // his own order of the week: a plan order (bit 5), not done yet
        let mut o = people::new_order(r.next_order_id);
        o.f_10 = 0x14;
        set_order_flags(&mut o, 0x20);
        let ObjData::T1F(l) = &mut w.obj_mut(lt).data else { unreachable!() };
        l.plans_b = vec![Plan { head: o.clone(), f_50: 0, f_54: 1, f_5c: 0, f_60: 0, f_64: 0, f_68: 3 }];
        w.obj_mut(lt).links.retain(|x| x.field != "+0xC0");
        w.obj_mut(lt).links.push(Link { field: "+0xC0", at: [0; 3], target: Ref::To(lt) });
        let mut p = r.load(&w, lt).unwrap();
        p.order = Some(o);
        unarmed_switch(&mut p, &mut w, &mut r);
        assert_eq!(p.order.as_ref().map(|o| o.f_10), Some(0x10), "back to base");
        let ObjData::T1F(l) = &w.obj(lt).data else { unreachable!() };
        assert_eq!((l.plans_b[0].f_50, order_flags(&l.plans_b[0].head) & 0x21), (1, 0x21), "ended, a plan order, done");
    }
}
