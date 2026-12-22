// SPDX-License-Identifier: GPL-3.0-or-later
//! The remaining building orders of a gangster (helper "ordsteps5", docs/systems/order_steps4.md): **own business**
//! (2, `Order_own_business_step` 0x4CC070), **donate** (8, `Order_donate_step` 0x4CE040), **set up** an illegal
//! business (9, `Order_setup_step` 0x4CCEF0), **recruit** (15, `Order_recruit_step` 0x4CF0A0) and **export** (31,
//! `Order_export_step` 0x4CB340) and **kidnap** (20, `Order_kidnap_step` 0x4D45B0; its fights and the captive are stubs).
//!
//! Own business, set up and donate start like the other building orders (order_steps3.md): phase 0 waits for the
//! squad and walks to the street spot next to the building (the order keeps the building's place), phase 1 tests
//! the arrival (`Pos_street_tile_near` 0x609F40, the rival check 0x4DD1B0; set up also wants a kind-1 tile) and
//! lines the squad up; a failed arrival makes the failure sound (one CRT `rand() & 1` for the human gang) and the
//! order-failed report 0x481290. The CRT draws of the sounds are made, the sounds and speech are stubs.

use super::goals::Goal;
use super::order_business::{enterable, idx, street_tile_near, is_human, kind, my_gang, order_pos, report_failed, rivals_ok, set_order_pos};
use super::order_steps::{next_order, phase, push_stop_wait, squad_ready, walk_to_target, with_phase};
use super::people::{handle, order_flags, set_order_flags, PeopleRun, Person};
use super::sounds::{self, Ph};
use crate::behaviour::Pos;
use crate::world::{GameList, ObjData, ObjId, Ref, World};

pub const OWN_BUSINESS: u8 = 2;
pub const DONATE: u8 = 8;
pub const SET_UP: u8 = 9;
pub const RECRUIT: u8 = 0xF;
pub const EXPORT: u8 = 0x1F;

// ---------------------------------------------------------------------------------------------------------------
// Shared pieces (as in order_steps3)
// ---------------------------------------------------------------------------------------------------------------

fn flags_of(p: &Person) -> u16 {
    order_flags(p.order.as_ref().unwrap())
}

fn set_flags(p: &mut Person, v: u16) {
    set_order_flags(p.order.as_mut().unwrap(), v);
}

fn set_done(p: &mut Person) {
    let f = flags_of(p);
    set_flags(p, f | 1);
}

fn set_phase(p: &mut Person, ph: u16) {
    let f = flags_of(p);
    set_flags(p, with_phase(f, ph));
}

fn human(w: &World, p: &Person) -> bool {
    is_human(w, my_gang(w, p))
}

fn me(p: &Person) -> u8 {
    (p.body.f_84 & 0x1F) as u8
}

/// A speech of the human gang (`Speech_say` 0x6ABEA0, g_game `+0x210` = the gangster's gang): one phrase by the
/// gangster (a [`Ph::Rand`] makes its CRT `rand()` draw), queued by `tick::sounds`.
fn sound(w: &mut World, p: &Person, ph: Ph) {
    let h = human(w, p);
    sounds::human_say1(w, h, p.id, p.body.pos, ph);
}

/// The two-phrase speeches: the gangster says `first`, `other` (voice `other_voice`, `None` = his own) answers
/// `second` (the draw of a [`Ph::Rand`]). One CRT draw per speech (run 49 a4: `recruit_consts_golden`, the human
/// gangster's cases os4_60..75 (phase 3) and os4_87..96 (person form, phase 1, both answers) end one `rand()` on).
fn sound2(w: &mut World, p: &Person, first: u8, second: Ph, other_voice: Option<ObjId>) {
    let h = human(w, p);
    let g2 = other_voice.map(|o| sounds::gender(w, o));
    sounds::human_say(w, h, p.id, p.body.pos, |w, g| [(first, g), (second.pick(w), g2.unwrap_or(g)), sounds::NO]);
}

/// Sound `4 + (rand & 1)` (human gang), report 0x481290 (in a gang, flag bit 5 or 7), done.
fn arrival_failed(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    sound(w, p, Ph::Rand(4, 2));
    report_failed(w, r, p, me(p));
    set_done(p);
}

/// `Pos_street_tile_near` 0x609F40 for the gangster's gang ([`street_tile_near`]: a closed lot searches its block
/// for a gang tile with a street door); a tile that is not a building (a street tile, off the map) gives 0, as the
/// decompile (same rule as order_steps3).
fn street_near(w: &mut World, r: &PeopleRun, p: &Person, pos: Pos) -> bool {
    street_tile_near(w, r, me(p), pos.x, pos.y)
}

/// Tile slot `+0x20` (the tile class) at (x, y); `None` off the map.
fn tile_kind(w: &World, x: i16, y: i16) -> Option<u8> {
    idx(w, x, y).map(|(bi, k)| kind(w, bi, k))
}

/// The walk of phase 0: to the street spot next to a building (`Pos_is_building` 0x6064C0 → `Pos_street_spot`
/// 0x607530), the order keeps the building's position, phase 1.
fn walk_to_building(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    set_phase(p, 1);
    let pos = order_pos(p);
    if tile_kind(w, pos.x, pos.y).is_some_and(|k| (1..11).contains(&k)) {
        let mut spot = pos;
        if crate::gang_ai_recruit::street_spot_w(w, r.d.map, &mut spot, (p.body.f_84 & 0x1F) as u8) {
            set_order_pos(p, spot);
        }
    }
    walk_to_target(p, w, r);
    set_order_pos(p, pos);
    set_phase(p, 1);
}

/// Phase 0 of own business / set up / donate: squad ready → [`walk_to_building`]; else a stop goal (mode 1).
fn walk_phase(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if !squad_ready(w, p.id) {
        push_stop_wait(p, w, r);
        return;
    }
    walk_to_building(p, w, r);
}

/// Line up: bit 8 → bit cleared and the squad's wait order 0x4DC130 ([`wait_order`]); else `Gangster_walk_squad` 0x4C56E0
/// (argument `n`: −1, donate 10), the speech, slot `+0x8C(x, y, 0xB, 3, 0)`, phase 2.
fn line_up(p: &mut Person, w: &mut World, r: &mut PeopleRun, speech: Option<u8>, n: i32) {
    let f = flags_of(p);
    if f & 0x100 != 0 {
        squad_wait_order(p, w, r, f);
        return;
    }
    super::order_steps::walk_squad_n(p, w, r, n);
    if let Some(s) = speech {
        sound(w, p, Ph::Fixed(s));
    }
    super::squad_enter::arrival_alarm(p, w, r);
    set_phase(p, 2);
}

/// Bit 8: the bit is cleared on the current order and `Gangster_wait_order` 0x4DC130 runs ([`wait_order`]).
fn squad_wait_order(p: &mut Person, w: &mut World, r: &mut PeopleRun, f: u16) {
    set_flags(p, f & !0x100);
    wait_order(p, w, r);
}

/// `Gangster_wait_order` 0x4DC130 (disassembly read in run 23): nothing when `+0x84` bit 7 is set, the life bits
/// `+0x24 & 0x38000000` are not 0 or the current order is already a wait order (0x1E). With a current order a car
/// goal is taken off his goals: head kind 6 (tail) whose sub list `+0xC` starts with a kind-10 goal → that sub head
/// (any phase); head kind 10 with phase `+0xC` != 1 → the head. A new order object (`Order_ctor` 0x568670: one order
/// id) of type 0x1E gets the car goal (`GoalList_push`) and, with one, his position `+4` as its place `+0x14`, moved
/// onto the pavement (0x606450 no → on the network 0x609060: `Pos_pavement_sub` 0x607E80, else
/// `Pos_nearest_free_tile` 0x608B00), which the car goal's `+0x10` takes too. Then `Gangster_take_order` 0x4C8A70
/// ([`super::gangster_orders::take_order`]: the old order to the queue with flag bit 5, the squad copy, slot
/// `+0x80`), the heap order deleted, slot `+0xEC` (`Gangster_leave_car` 0x4E2400, [`super::leave_car::leave_car`])
/// and, unless he has no gang (`+0x84 & 0x1F` = 0xF), the report 0x481480 (kind 9 "I'm waiting to do the <old
/// order> order." on his gang's log `+0x24D4`; order type 0 when he had no order). Emulator golden:
/// `tests/run23_wait_golden.rs`.
pub fn wait_order(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.f_84 & 0x80 != 0 || p.body.life != 0 {
        return;
    }
    let old = p.order.as_ref().map_or(0, |o| o.f_10);
    if p.order.is_some() && old == 0x1E {
        return;
    }
    let mut car: Option<Goal> = None;
    if p.order.is_some() {
        match p.goals.front_mut() {
            Some(h) if h.kind() == 6 => {
                if h.sub.front().is_some_and(|g| g.kind() == 10) {
                    car = h.sub.pop_front();
                }
            }
            Some(h) if h.kind() == 10 && h.b[0xC] != 1 => car = p.goals.pop_front(),
            _ => {}
        }
    }
    let mut head = super::people::new_order(r.next_order_id);
    head.f_10 = 0x1E;
    let mut goals = super::goals::GoalQueue::new();
    if let Some(mut g) = car {
        let mut at = p.body.pos;
        let map = r.d.map;
        if !map.on_pavement(at) {
            if crate::path::on_network(map, at.x, at.y) {
                crate::path::pavement_sub(map, &mut w.rng, &mut at);
            } else {
                crate::path::spiral_to_street(map, &mut w.rng, &mut at);
            }
        }
        head.pos_14 = formats::save::objects::Pos { x: at.x, y: at.y, f_4: at.sx as u8, f_5: at.sy as u8 };
        g.set_pos(0x10, at);
        goals.push_back(g);
    }
    // run 51 g: the heap order is deleted after the copy: its car goal's block goes back to the pool (tick::goal_pool)
    let heap_goals = goals.clone();
    super::gangster_orders::take_order(p, w, r, super::gangster_orders::NewOrder { head, goals, target: None });
    super::goal_pool::free_heap(&heap_goals);
    super::leave_car::leave_car(p, w, r);
    if p.body.f_84 & 0x1F != 0xF {
        crate::message_log::order_report(w, crate::message_log::KIND_WAITING, p.id, p.body.f_84, p.body.pos, old);
    }
}

/// `Gangster_cancel_order` 0x4DBF10 (the person popup's Cancel Order: message 0xE on the squad leader; disassembly
/// 0x4DBF10..0x4DC112, run 71 a): nothing when `+0x84` bit 7 is set, the life bits `+0x24 & 0x38000000` are not 0,
/// he has no current order or it is a return to base (0x10). A plan order (bit 0x20): the report 0x481860 "I've
/// completed the … order." when bit 0x80 is clear, he is in a gang and bit 2 is set (no `Order_far_enough` test, unlike
/// `Gangster_next_order`), then `Lieutenant_order_done` 0x495770 whenever `+0xC0` is set. A car goal K is taken off
/// the order's goals as in [`wait_order`] (head kind 6 whose sub list starts with a kind-10 goal → that sub head; head
/// kind 10 with phase `+0xC` != 1 → the head). The order is deleted (flags | 0x40, vt 0) and the queue `+0x88` pops
/// ([`super::order_steps::drop_order_pop_queue`], with its start report). With K: no current order → a new order
/// (`Order_ctor` 0x568670, one order id, type 0) at his position, moved onto the pavement (0x606450 / 0x609060 →
/// `Pos_pavement_sub` 0x607E80 / `Pos_nearest_free_tile` 0x608B00), K's place `+0x10` = that place; K goes to the
/// head of the current order's goals (`GoalList_push` 0x563080 pushes at the head) and slot `+0xEC`
/// (`Gangster_leave_car` 0x4E2400). Always slot `+0x80` at the end. No squad copy, no end-of-order speech, no
/// `+0x150` / `+0xB8` bits (all of which `Gangster_next_order` has).
pub fn cancel_order(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.body.f_84 & 0x80 != 0 || p.body.life != 0 {
        return;
    }
    let Some(o) = p.order.as_ref() else { return };
    if o.f_10 == 0x10 {
        return;
    }
    let f = order_flags(o);
    if f & 0x20 != 0 {
        if f & 0x80 == 0 && p.body.f_84 & 0x1F != 0xF && f & 2 != 0 {
            crate::message_log::order_report(w, crate::message_log::KIND_ORDER_DONE, p.id, p.body.f_84, p.body.pos, o.f_10);
        }
        if let Some(lt) = w.obj(p.id).link("+0xC0").and_then(Ref::obj) {
            let head = o.clone();
            super::order_steps2::lieutenant_order_done(w, p.id, r, lt, &head);
        }
    }
    let car = match p.goals.front_mut() {
        Some(h) if h.kind() == 6 => {
            if h.sub.front().is_some_and(|g| g.kind() == 10) {
                h.sub.pop_front()
            } else {
                None
            }
        }
        Some(h) if h.kind() == 10 && h.b[0xC] != 1 => p.goals.pop_front(),
        _ => None,
    };
    super::order_steps::drop_order_pop_queue(p, w);
    if let Some(mut g) = car {
        if p.order.is_none() {
            let mut head = super::people::new_order(r.next_order_id);
            let mut at = p.body.pos;
            let map = r.d.map;
            if !map.on_pavement(at) {
                if crate::path::on_network(map, at.x, at.y) {
                    crate::path::pavement_sub(map, &mut w.rng, &mut at);
                } else {
                    crate::path::spiral_to_street(map, &mut w.rng, &mut at);
                }
            }
            head.pos_14 = formats::save::objects::Pos { x: at.x, y: at.y, f_4: at.sx as u8, f_5: at.sy as u8 };
            g.set_pos(0x10, at);
            p.order = Some(head);
        }
        p.goals.push_front(g);
        super::leave_car::leave_car(p, w, r);
    }
    super::hood_goals::start_goal(p, w, r);
}

/// `+0x150` of a gangster / lieutenant (`b_0`, bit 0 = running a business).
fn set_runs_business(w: &mut World, id: ObjId) {
    match &mut w.obj_mut(id).data {
        ObjData::T1C(t) => t.b_0 |= 1,
        ObjData::T1F(t) => t.base.b_0 |= 1,
        _ => {}
    }
}

fn timer_run_down(p: &mut Person, w: &World) {
    let speed = i16::from(w.game.city.g_16d8);
    let o = p.order.as_mut().unwrap();
    o.f_08 = o.f_08.wrapping_sub(speed);
}

// ---------------------------------------------------------------------------------------------------------------
// Own business (2), set up (9)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_own_business_step` 0x4CC070. Done: a stop goal (mode 1) and slot `+0x80` — he stays. Phase 0 the walk;
/// phase 1 (squad ready) 0x609F40 and the rival check → line up (speech 0x16), else failure; phase 2: `+0x150`
/// bit 0 (he runs the business), the timer `+0x08` runs down by the game speed, done when it is below 1; other
/// phases: done.
pub fn own_business_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = flags_of(p);
    if f & 1 != 0 {
        push_stop_wait(p, w, r);
        return;
    }
    match phase(f) {
        0 => walk_phase(p, w, r),
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            if street_near(w, r, p, pos) && rivals_ok(w, r.d.map, p, pos.x, pos.y) {
                line_up(p, w, r, Some(0x16), -1); // "RunBusiness"
            } else {
                arrival_failed(p, w, r);
            }
        }
        2 => {
            set_runs_business(w, p.id);
            if p.order.as_ref().unwrap().f_08 < 1 {
                set_done(p);
            } else {
                timer_run_down(p, w);
            }
        }
        _ => set_done(p),
    }
}

/// `Order_setup_step` 0x4CCEF0. Done: in phase 2 → `+0x150` bit 0 and a stop goal (mode 1, slot `+0x80`); else
/// `Gangster_next_order`. Phase 0 the walk; phase 1 (squad ready) 0x609F40, the rival check and a kind-1 tile
/// (an empty building) → line up (speech 0x17), else failure; phase 2: the timer runs down, below 1 → done and
/// `+0x150` bit 0. The business itself is set up by the order's result `Order_build_finish` 0x4CD2E0
/// (order 9, slot `+0x160` report; `order_report::build_result` + `crate::building_construct`; run 48 a).
pub fn set_up_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = flags_of(p);
    if f & 1 != 0 {
        if phase(f) == 2 {
            set_runs_business(w, p.id);
            push_stop_wait(p, w, r);
        } else {
            next_order(p, w, r);
        }
        return;
    }
    match phase(f) {
        0 => walk_phase(p, w, r),
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            
            if street_near(w, r, p, pos) && rivals_ok(w, r.d.map, p, pos.x, pos.y) && tile_kind(w, pos.x, pos.y) == Some(1) {
                line_up(p, w, r, Some(0x17), -1); // "SetUpBusiness"
            } else {
                arrival_failed(p, w, r);
            }
        }
        2 => {
            if p.order.as_ref().unwrap().f_08 < 1 {
                set_done(p);
                set_runs_business(w, p.id);
            } else {
                timer_run_down(p, w);
            }
        }
        _ => set_done(p),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Donate (8)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_donate_step` 0x4CE040. Done: `Gangster_next_order`. Phase 0 the walk; phase 1 (squad ready) 0x609F40 and
/// the rival check → (bit 8: squad wait order) `Gangster_walk_squad(10)`, slot `+0x8C`, phase 2 (no speech);
/// else failure; phase 2 → phase 3 + the squad enters (0x665A90); phase 3: at the full order time (crime.txt
/// `+0x16F8`) the human gang's speech 0x13; the timer runs down while above 0, then done and
/// `LastWeekReport_add_donation` 0x438F60 (g_last_week_report 0x7C0038): a report entry of kind 12 with the
/// gang byte and the amount (order counter `+0x20`). No money moves here.
pub fn donate_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = flags_of(p);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    match phase(f) {
        0 => walk_phase(p, w, r),
        1 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            if street_near(w, r, p, pos) && rivals_ok(w, r.d.map, p, pos.x, pos.y) {
                line_up(p, w, r, None, 10);
            } else {
                arrival_failed(p, w, r);
            }
        }
        2 => {
            set_phase(p, 3);
            super::squad_enter::enter(p, w, r);
        }
        3 => {
            let t = p.order.as_ref().unwrap().f_08;
            let full = w.tables.crimes.get(usize::from(DONATE)).map_or(0, |c| c.order_time);
            if full == i32::from(t) {
                // "Donation", the receiver (order target +0x1C, voice 0 without one) "ThankYou"
                let to = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
                let h = human(w, p);
                let g2 = to.map_or(0, |t| sounds::gender(w, t));
                sounds::human_say(w, h, p.id, p.body.pos, |_, g| [(0x13, g), (0x3F, g2), sounds::NO]);
            }
            if t > 0 {
                timer_run_down(p, w);
                return;
            }
            set_done(p);
            let amount = p.order.as_ref().unwrap().f_20.0;
            add_donation(w, me(p), amount);
        }
        _ => set_done(p),
    }
}

/// `LastWeekReport_add_donation` 0x438F60(gang, amount): entry kind 12 (`+4`), data buffer {byte gang, u32
/// amount}, appended to the report's list (`+0x43C` / `+0x440`, count `+0x428`).
pub fn add_donation(w: &mut World, gang: u8, amount: u32) {
    use formats::save::report::{Entry, EntryData};
    w.game.report.entries.push(Entry { kind: 12, v0: 0, data: EntryData::Kind12 { b: gang, v: amount } });
}

// ---------------------------------------------------------------------------------------------------------------
// Export (31)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_export_step` 0x4CB340: goods go out by a vehicle from a kind-6 tile (the docks). Done:
/// `Gangster_next_order`. Phase 0: a kind-6 tile → `Gangster_walk_to_target` and phase 1; else failure (sound,
/// done, report). Phase 1: bit 8 → squad wait order; else speech 0x14 and on a kind-6 tile the vehicle there
/// (0x41FBD0 on the tile's vehicle list) becomes his car `+0x154` (its `+0x54` | 4) and he drives to the
/// target (slot `+0xE8`), phase 2; else failure. Phase 2: the car's `+0x54` bit 2 cleared, 0x618C50 (the car's
/// next way point), 0x41FD70(car) — the unloading — succeeds: speech 0x15, phase 3; fails: sound, report; done
/// in both cases. The vehicle parts are `crate::goods_delivery` (0x41FBD0 / 0x41FD70 / goods updates 0x41F3D0..
/// golden; turn-back `Vehicle_find_stop` and the 0x618BF0 messages wired; the drive slot `+0xE8` is
/// [`super::gangster_drive::drive`]; the other delivery vehicles' vt `+0x38` in the unloading drive through
/// [`crate::goods_delivery::export_unload`] with the World's drive kit).
pub fn export_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let f = flags_of(p);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    let pos = order_pos(p);
    match phase(f) {
        0 => {
            if tile_kind(w, pos.x, pos.y) == Some(6) {
                walk_to_target(p, w, r);
                set_phase(p, 1);
                return;
            }
            sound(w, p, Ph::Rand(4, 2));
            set_done(p);
            report_failed(w, r, p, me(p));
        }
        1 => {
            if f & 0x100 != 0 {
                squad_wait_order(p, w, r, f);
                return;
            }
            sound(w, p, Ph::Fixed(0x14)); // "GetLoaded"
            if tile_kind(w, pos.x, pos.y) == Some(6) {
                // GoodsLedger_delivery_at 0x41FBD0 on our ledger: the delivery vehicle waiting at this tile
                let (bi, k) = idx(w, pos.x, pos.y).unwrap();
                let b = &w.game.city.blocks[bi].tiles[k].base;
                let tile = [crate::map_size::pos16(b.b_4), crate::map_size::pos16(b.b_5)];
                let (car, dest) = crate::goods_delivery::export_take_vehicle(w, usize::from(me(p)), tile);
                if let Some(d) = dest {
                    let mut to = order_pos(p);
                    to.x = d[0] as i16;
                    to.y = d[1] as i16;
                    set_order_pos(p, to);
                }
                match car {
                    Some(car) => {
                        let o = w.obj_mut(p.id);
                        o.links.retain(|l| l.field != "+0x154");
                        o.links.push(crate::world::Link { field: "+0x154", at: [0; 3], target: Ref::To(car) });
                        crate::goods_delivery::set_flag_54(w, car, 4, 0);
                        // slot +0xE8 to the order's target +0x14 (the destination 0x41FBD0 wrote)
                        let to = order_pos(p);
                        super::gangster_drive::drive(p, w, r, to);
                    }
                    // Original bug GD1 (docs/BUGS.md): with no delivery vehicle at the tile the original writes
                    // through NULL (`[0 + 0x54] |= 4`) and crashes; a crash cannot be reproduced, so the order fails
                    // here as it does on a tile that is no dock.
                    None => {
                        r.stubs.hit("export: no delivery vehicle at the docks (original crashes, GD1: order fails)");
                        sound(w, p, Ph::Rand(4, 2));
                        set_done(p);
                        report_failed(w, r, p, me(p));
                        return;
                    }
                }
                set_phase(p, 2);
                return;
            }
            sound(w, p, Ph::Rand(4, 2));
            set_done(p);
            report_failed(w, r, p, me(p));
        }
        2 => {
            let car = w.obj(p.id).link("+0x154").and_then(Ref::obj);
            let ok = match car {
                Some(car) => {
                    crate::goods_delivery::set_flag_54(w, car, 0, 4);
                    crate::goods_delivery::pop_waypoint(w, car);
                    // 0x618BF0 inside each release (before the later items, run 51 d): the released car's
                    // passengers of the getting-out types get vt +0x5C(0, 6) (the gangster himself is the copy being
                    // ticked); the walk follows node[1] after each handler, so a passenger who took himself out of
                    // the car ends it (run 49 d6, as car_riders::deliver_out)
                    let d = r.d;
                    let gi = usize::from(me(p));
                    let mut walk = |w: &mut World, car: ObjId| {
                        let mut cur = crate::car_riders::passengers(w, car).first().copied();
                        while let Some(q) = cur {
                            if crate::patrol::officer::view(w, q).is_some_and(|v| crate::car_riders::gets_out(v.class)) {
                                if q == p.id {
                                    crate::tick::messages::on_message(p, w, r, None, 6);
                                } else {
                                    crate::tick::messages::send(w, r, q, None, 6);
                                }
                            }
                            cur = crate::car_riders::next_after(w, car, q);
                        }
                    };
                    let u = crate::goods_delivery::export_unload_with(w, gi, car, Some(d.map), Some(d.vehicle_anims), &mut walk);
                    for s in u.stubs {
                        r.stubs.hit(s);
                    }
                    u.ok
                }
                None => {
                    // The original reads NULL +0x54 here; taken as a success as before. Not reachable (run 48 d):
                    // phase 2 is set only right after phase 1 stores the car in `+0x154`; the in-week clears of
                    // `+0x154` are death (gangster_die / lt_die), arrest (0x4DA27F..), kidnap 0x4E1790 (order
                    // replaced by type 4) and the escort / kidnap car hand-overs, none of which leaves the export
                    // order running.
                    r.stubs.hit("export: no car +0x154 in phase 2 (original reads NULL)");
                    true
                }
            };
            if ok {
                sound(w, p, Ph::Fixed(0x15)); // "Unload"
                set_phase(p, 3);
                set_done(p);
            } else {
                sound(w, p, Ph::Rand(4, 2));
                set_done(p);
                report_failed(w, r, p, me(p));
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Recruit (15)
// ---------------------------------------------------------------------------------------------------------------

/// `Order_tile_test` 0x4D8EA0 for type 0xF: the order's grid `+0x28` has the tile's bit (tile coordinates), the
/// tile is kind 3 or 9 and `Pos_building_enterable`.
fn recruit_tile_test(w: &mut World, r: &PeopleRun, p: &Person, x: i16, y: i16) -> bool {
    let o = p.order.as_ref().unwrap();
    if !crate::plans::gbit(&o.grid_28, i32::from(x), i32::from(y)) {
        return false;
    }
    match tile_kind(w, x, y) {
        Some(3 | 9) => enterable(w, r, x, y),
        _ => false,
    }
}

/// `Order_pick_tile` 0x4D8950 with the recruit test, in the one ring order all order types share
/// ([`super::order_business::ring_pick`]); the gangster's own position when a whole ring is off the map.
fn recruit_pick(w: &mut World, r: &PeopleRun, p: &Person) -> Pos {
    let at = (p.body.pos.x, p.body.pos.y);
    let size = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    match super::order_business::ring_pick(at, size, None, |x, y| recruit_tile_test(w, r, p, x, y)) {
        Some((x, y)) => Pos { x, y, sx: 0x30, sy: 0x30 },
        None => p.body.pos,
    }
}

/// `BitGrid_clear_bit` on the order's grid `+0x28` at the order's tile, and phase 0 (`& 0xFFFF83FF`).
fn recruit_next_tile(p: &mut Person) {
    let o = p.order.as_mut().unwrap();
    crate::plans::gclear(&mut o.grid_28, i32::from(o.pos_14.x), i32::from(o.pos_14.y));
    let f = order_flags(o);
    set_order_flags(o, f & 0x83FF);
}

/// The gang's candidates (gang list `+0x27C`, child list `any`): appended unless listed (`List_add_unique`); the
/// person keeps his owner when he has one (a poached gang member stays in his gang's lists until he leaves).
fn add_candidate(w: &mut World, gang: ObjId, id: ObjId) {
    if w.obj(gang).child_list("any").contains(&id) {
        return;
    }
    let o = w.obj_mut(gang);
    match o.children.iter_mut().find(|c| c.field == "any") {
        Some(c) => c.ids.push(id),
        None => o.children.push(crate::world::ChildList { field: "any", ids: vec![id] }),
    }
    if w.obj(id).owner.is_none() {
        w.obj_mut(id).owner = Some((gang, "any"));
    }
}

fn class(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn hood_flags(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.hood_base().map_or(0, |h| h.flags)
}

fn hostility(w: &World, id: ObjId, g: u8) -> u8 {
    w.obj(id).data.actor().map_or(0, |a| if usize::from(g) < crate::gang_slots::MAX_GANGS { a.hostility[usize::from(g)] } else { 0 })
}

/// Phase 3 of the block form: the people for hire on the tile (types 0x1A / 0x1B / 0x1D without a gang), head to
/// tail, at most 5 who accept ([`crate::hoods::recruit_accepts`]); each one leaves the people for hire (game list
/// `+0x124`), joins the gang's candidates `+0x27C`, takes the gang's bits in `+0x84` and the order's counter
/// `+0x20` goes up. Speech 0xD with `0x43 + (rand & 1)` (nobody) or `0x31 + rand % 3` (someone): one CRT draw for
/// the human gang. Phase 4.
fn recruit_act(p: &mut Person, w: &mut World, _r: &mut PeopleRun) {
    let pos = order_pos(p);
    let gang = my_gang(w, p);
    let my = me(p);
    let mut any = false;
    if tile_kind(w, pos.x, pos.y).is_some_and(|k| (1..11).contains(&k)) {
        let consts = crate::hoods::RecruitConstants::from_constants(&w.tables.constants);
        let intel = w.obj(p.id).data.hood_base().map_or(0, |h| h.intelligence);
        let size = gang.map_or(0, |g| crate::hoods::gang_size(w, g));
        let people: Vec<ObjId> = w.tile_people.at(pos.x, pos.y).to_vec();
        let mut n = 0;
        for c in people {
            if n >= crate::hoods::RECRUITS_PER_VISIT {
                break;
            }
            if !matches!(class(w, c), 0x1A | 0x1B | 0x1D) || hood_flags(w, c) & 0x1F != 0xF {
                continue;
            }
            let Some((hc, ab)) = crate::hoods::abilities(w, c) else { continue };
            if !crate::hoods::recruit_accepts(&consts, intel, hc, &ab, hostility(w, c, my), size) {
                continue;
            }
            n += 1;
            any = true;
            w.list_remove(GameList::MixedA, c);
            if let Some(g) = gang {
                add_candidate(w, g, c);
            }
            if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(c).data) {
                h.flags = (h.flags & !0x1F) | u32::from(my);
            }
            let o = p.order.as_mut().unwrap();
            o.f_20 = formats::save::objects::Wide(o.f_20.0.wrapping_add(1));
        }
    }
    if any {
        sound2(w, p, 0xD, Ph::Rand(0x31, 3), None); // "Offer", "OkNormal1..3" (both in his voice)
    } else {
        sound2(w, p, 0xD, Ph::Rand(0x43, 2), None); // "Offer", "NoRecruit1/2"
    }
    let f = flags_of(p);
    set_flags(p, (f & 0x93FF) | 0x1000);
}

/// `Order_recruit_step` 0x4CF0A0. Two forms by the order's target `+0x1C`:
///
/// **Block** (no target), done → `Gangster_next_order`. Phase 0: the next tile (0x4D8950 with the type-0xF test:
/// grid bit, kind 3 / 9, enterable) becomes the order's place; none (his own position) → phase 5 and done; else
/// the walk to its street spot (no squad test), phase 1. Phase 1: bit 8 → squad wait order; squad not ready →
/// stop goal; 0x609F40 fails, the tile is no building, or the rival check fails → (sound) the tile's grid bit
/// cleared and phase 0; a controller (tile slot `+0xA8`) of type 0x1C / 0x1E of another gang → the same without
/// a sound; else `Gangster_walk_squad(1)`, slot `+0x8C`, phase 2. Phase 2 → 3 + the squad enters. Phase 3: the
/// act ([`recruit_act`]), phase 4. Phase 4: the timer runs down; below 1 → grid bit cleared, phase 0, the timer
/// back to the order time. Other phases: `Gangster_next_order`.
///
/// **Person** (a target), see [`recruit_person`].
pub fn recruit_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    let f = flags_of(p);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    if let Some(t) = target {
        recruit_person(p, w, r, t);
        return;
    }
    match phase(f) {
        0 => {
            let pick = recruit_pick(w, r, p);
            set_order_pos(p, pick);
            let here = p.body.pos;
            if pick == here {
                set_flags(p, (f & 0x97FF) | 0x1401);
                return;
            }
            walk_to_building(p, w, r);
        }
        1 => {
            if f & 0x100 != 0 {
                squad_wait_order(p, w, r, f);
                return;
            }
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            if !street_near(w, r, p, pos) || !tile_kind(w, pos.x, pos.y).is_some_and(|k| (1..11).contains(&k)) {
                sound(w, p, Ph::Rand(4, 2));
                recruit_next_tile(p);
                return;
            }
            let ctrl = idx(w, pos.x, pos.y).and_then(|(bi, k)| {
                w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj())
            });
            if ctrl.is_some_and(|c| matches!(class(w, c), 0x1C | 0x1E) && (hood_flags(w, c) ^ u32::from(me(p))) & 0x1F != 0) {
                recruit_next_tile(p);
                return;
            }
            if !rivals_ok(w, r.d.map, p, pos.x, pos.y) {
                sound(w, p, Ph::Rand(4, 2));
                recruit_next_tile(p);
                return;
            }
            super::order_steps::walk_squad_n(p, w, r, 1);
            super::squad_enter::arrival_alarm(p, w, r);
            set_phase(p, 2);
        }
        2 => {
            set_phase(p, 3);
            super::squad_enter::enter(p, w, r);
        }
        3 => recruit_act(p, w, r),
        4 => {
            let o = p.order.as_mut().unwrap();
            if o.f_08 < 1 {
                recruit_next_tile(p);
                let t = w.tables.crimes.get(usize::from(RECRUIT)).map_or(0, |c| c.order_time);
                p.order.as_mut().unwrap().f_08 = t as i16;
            } else {
                timer_run_down(p, w);
            }
        }
        _ => next_order(p, w, r),
    }
}

/// The person form of 0x4CF0A0 (order target `+0x1C` set). Phase 0: a tail goal on the target at the order's
/// place (`GoalList_push_tail`(target, place, 4, 4)); a new goal (bit 0x40 clear): slot `+0xBC(0x10, 0, target)`
/// finds him → bit 0x40 and the counter `+0x20` + 1; (a goal with bit 0x40 whose slot `+0x44` loses him: bit
/// cleared, counter − 1); phase 1 (no slot `+0x80`). Phase 1: he refuses when `128 + intelligence / 2 <=`
/// hostility towards our gang + his loyalty `+0x9C` (0 without a gang): speech 0xD `0x43 + (rand & 1)`, report
/// 0x481290, done; else speech 0xD `0x31 + rand % 3`, he joins the candidates `+0x27C`, report entry kind 1
/// (0x438580), `+0x84` bit 20 set and bit 21 cleared (he leaves his gang this week), then the meeting
/// ([`meet_walk`]); done, phase 2. Other phases: `Gangster_next_order`.
fn recruit_person(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    let f = flags_of(p);
    match phase(f) {
        0 => {
            let at = order_pos(p);
            let mut g = Goal::new(6);
            g.set_u32(8, handle(t));
            g.set_pos(0x10, at);
            g.set_u32(0x18, super::tail::tail_bits(4, 4));
            p.goals.push_front(g);
            if super::hood_goals::search(p, w, r, Some(t)).is_some() {
                let b = p.goals[0].u32(0x18);
                p.goals[0].set_u32(0x18, b | 0x40);
                let o = p.order.as_mut().unwrap();
                o.f_20 = formats::save::objects::Wide(o.f_20.0.wrapping_add(1));
            }
            set_phase(p, 1);
        }
        1 => {
            let tgang = w.obj(t).link("+0x74").and_then(Ref::obj);
            let loyalty = if tgang.is_some() { w.obj(t).data.hood_base().map_or(0, |h| i32::from(h.loyalty)) } else { 0 };
            let intel = i32::from(w.obj(p.id).data.hood_base().map_or(0, |h| h.intelligence));
            let host = i32::from(hostility(w, t, me(p)));
            if (intel >> 1) + 0x80 <= host + loyalty {
                sound2(w, p, 0xD, Ph::Rand(0x43, 2), Some(t)); // "Offer", the target "NoRecruit1/2"
                report_failed(w, r, p, me(p));
                set_done(p);
                return;
            }
            sound2(w, p, 0xD, Ph::Rand(0x31, 3), Some(t)); // "Offer", the target "OkNormal1..3"
            if let Some(g) = my_gang(w, p) {
                add_candidate(w, g, t);
            }
            // GU39: this record also feeds the deaths/desertions card. A neutral has left no gang;
            // a reservation's gang bits (or a later hire) must not turn acceptance into desertion.
            if !r.opts.fix_gu39 || tgang.is_some() {
                add_found_report(w, t);
            }
            if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(t).data) {
                h.flags = (h.flags | 0x10_0000) & !0x20_0000;
            }
            meet_walk(p, w, r, t);
            let f = flags_of(p);
            set_flags(p, (f & 0x8BFF) | 0x801);
        }
        _ => next_order(p, w, r),
    }
}

/// The meeting of the person form: `Spot_init_random_side` 0x60BE40 (a spot iterator at the target's position,
/// `+0x14` = ±1 by one game `rand()`), `Pos_nearest_free_tile` 0x608B00 on it ([`crate::path::spiral_to_street`]),
/// then slot `+0x100(spot, 1, target, 0)` on the gangster (0x4DD3A0: himself, then every member of his `+0x114`)
/// and on the target (classes 0x1C / 0x1F: 0x4DD3A0 too, others 0x462B10), all sharing the one iterator.
fn meet_walk(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    use crate::tick::arrest_marker::Spot;
    let Some(at) = crate::patrol::officer::view(w, t).map(|v| v.pos) else { return };
    let sign = if w.rng.next() & 1 == 0 { 1 } else { -1 };
    let mut spot = Spot { pos: at, f_8: 0, size: 0, f_10: 0, sign };
    crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut spot.pos);
    walk_and_back(p, w, r, &mut spot, Some(t));
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        if w.is_removed(h) {
            continue;
        }
        let Some(mut mp) = Person::load(w, h) else { continue };
        walk_and_back(&mut mp, w, r, &mut spot, Some(t));
        mp.store(w);
    }
    let Some(mut tp) = Person::load(w, t) else { return };
    walk_and_back(&mut tp, w, r, &mut spot, Some(t));
    tp.store(w);
    if matches!(class(w, t), 0x1C | 0x1F) {
        for h in w.obj(t).child_list("hoods").to_vec() {
            if w.is_removed(h) {
                continue;
            }
            let Some(mut mp) = Person::load(w, h) else { continue };
            walk_and_back(&mut mp, w, r, &mut spot, Some(t));
            mp.store(w);
        }
    }
}

/// `Hood_walk_to_spot_and_back` 0x462B10(spot, run 1, watch, mode 0): an order object if he has none, the next
/// spot (`Spot_next` 0x60BAB0), `Path_plan`(spot -> here, run), a watch goal (mode 0, 300 ticks) on `watch`,
/// `Path_plan`(here -> spot, run), slot `+0x80`.
fn walk_and_back(p: &mut Person, w: &mut World, r: &mut PeopleRun, spot: &mut crate::tick::arrest_marker::Spot, watch: Option<ObjId>) {
    if p.order.is_none() {
        p.order = Some(super::people::new_order(r.next_order_id));
    }
    let s = crate::spot::next_spot(spot, r.d.map, &mut w.rng);
    let here = p.body.pos;
    super::people::plan_path(r.d.map, &mut w.rng, &mut p.goals, s, here, 1, 0);
    if let Some(t) = watch {
        let mut g = Goal::new(12);
        g.b[0xA] = 0;
        g.set_i16(8, 300);
        g.set_u32(0xC, handle(t));
        p.goals.push_front(g);
    }
    super::people::plan_path(r.d.map, &mut w.rng, &mut p.goals, here, s, 1, 0);
    super::messages::start_goal(p, w, r);
}

/// `LastWeekReport_add_recruit` 0x438580(person): report entry kind 1, `+0` = his game id `+0x40`, `+8` = him (game
/// link `report.+8`, saved as his id), `+0xD` / `+0xE` = his tile, or 0xFF / 0xFF on a building (kinds 1..10) the human gang does not know
/// (tile slot `+0x90(g_game +0x505)` = bit g of `+0x28`).
pub(crate) fn add_found_report(w: &mut World, t: ObjId) {
    use formats::save::report::{Entry, EntryData};
    let Some(e) = w.obj(t).data.entity() else { return };
    let (x, y) = (e.pos.x, e.pos.y);
    let id = w.obj(t).data.game_id().unwrap_or(0);
    let hg = w.values.g_505;
    let hidden = idx(w, x, y).is_some_and(|(bi, k)| {
        (1..11).contains(&kind(w, bi, k)) && super::order_business::bld(w, bi, k).is_some_and(|b| if hg >= 4 && crate::gang_bits::is_wide(w, usize::from(hg)) { !crate::gang_bits::tile_knows(w, bi, k, usize::from(hg)) } else { hg < 8 && b.bits_28 & (1 << hg) == 0 })
    });
    let (d, e) = if hidden { (w.map_size().wrap_pos(-1), w.map_size().wrap_pos(-1)) } else { (w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))) };
    w.game.report.entries.push(Entry { kind: 1, v0: id, data: EntryData::Plain { d, e } });
    // `+8` = the person: saved as his id in chunk 12 (without the link the writer saved id 0; run 30 B)
    let k = (w.game.report.entries.len() - 1) as u32;
    w.game_links.push(crate::world::Link { field: "report.+8", at: [k, 0, 0], target: crate::world::Ref::To(t) });
}

// ---------------------------------------------------------------------------------------------------------------
// Kidnap (20)
// ---------------------------------------------------------------------------------------------------------------

pub const KIDNAP: u8 = 0x14;

/// `flags = (flags & and) | or` (the literal masks of 0x4D45B0).
fn mask(p: &mut Person, and: u16, or: u16) {
    let f = flags_of(p);
    set_flags(p, (f & and) | or);
}

/// `+0x24 & 0x38000000`: gone (removed, dying, dead, replaced).
fn gone(w: &World, t: ObjId) -> bool {
    w.is_removed(t) || w.obj(t).data.life_state() != Some(0)
}

/// `GoalList_push_watch` 0x565790(mode, ticks, target).
fn push_watch(p: &mut Person, mode: u8, ticks: i16, t: ObjId) {
    let mut g = Goal::new(12);
    g.b[0xA] = mode;
    g.set_i16(8, ticks);
    g.set_u32(0xC, handle(t));
    p.goals.push_front(g);
}

/// `Other_officers_near` 0x4C6A10 at his own tile (the order's target excepted).
fn officers_near(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    use super::fight_counts::{ent, other_officers_near, WorldCounts};
    let lawyer = super::gangster_orders::lawyer_gang(w, p.id);
    let order = p.order.as_ref().map(|o| (order_flags(o), Some(ent(w, t))));
    let at0 = p.body.pos;
    let mut c = WorldCounts { w: &mut *w, r: &mut *r, at: at0 };
    let at = c.tile();
    other_officers_near(&mut c, at, lawyer, order)
}

/// The kidnapper's marker `+0x68` leaves him (slot `+4`) and is forgotten; `+0x150 &= ~0xC`.
fn drop_marker(p: &Person, w: &mut World, r: &mut PeopleRun) {
    if let Some(k) = r.markers.at_68.remove(&p.id) {
        r.markers.list[k].remove(w, r.stubs, p.id);
        match &mut w.obj_mut(p.id).data {
            ObjData::T1C(t) => t.b_0 &= !0xC,
            ObjData::T1F(t) => t.base.b_0 &= !0xC,
            _ => {}
        }
    }
}

/// The next spot of marker `k` (`Pos_spiral_spot` 0x60BAB0 on its iterator `+4`).
fn marker_spot(w: &mut World, r: &mut PeopleRun, k: usize) -> Pos {
    let mut spot = r.markers.list[k].spot;
    let s = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
    r.markers.list[k].spot = spot;
    s
}

/// The leader of a 0x1D (`+0xBC`).
fn leader_of(w: &World, t: ObjId) -> Option<ObjId> {
    crate::patrol::officer::link_obj(w, t, "+0xBC")
}

/// `OrderList_clear` 0x569230 on a hood's queue `+0x88` (every queued order deleted, head / current / count = 0):
/// the hood base's saved `routes` and their `routes_88` links.
pub(crate) fn clear_queue_88(w: &mut World, id: ObjId) {
    if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(id).data) {
        h.routes.clear();
    }
    w.obj_mut(id).links.retain(|l| !l.field.starts_with("routes_88."));
}

/// `List_append_unique` of a car on game list `+0x24` (0x4C1140 / 0x762080 / 0x4E1790; deleted by the weekly
/// clean-up, [`crate::week_people::world_cleanup_week`]) after it left its holder's list `field` (the accountant's /
/// lawyer's one-car `vehicle` child = `+0xAC` / `+0xEC` = 0; the lieutenant's `vehicles` +0x220, `List_remove`
/// 0x4A2700). The car itself is not touched (still on the map and in the vehicle lists, as in the original).
pub(crate) fn car_to_game_list(w: &mut World, holder: ObjId, field: &str, car: ObjId) {
    if let Some(c) = w.obj_mut(holder).children.iter_mut().find(|c| c.field == field) {
        c.ids.retain(|&x| x != car);
    }
    if w.obj(car).owner.is_some_and(|(o, f)| o == holder && f == field) {
        w.obj_mut(car).owner = None;
    }
    w.list_add_unique(crate::world::GameList::Objects, car);
}

/// 0x462DB0(kidnapper) on the victim (classes 0x1A, 0x1D without a leader): he gives himself up. `+0xA4` = the
/// kidnapper, `+0x84 |= 0x80080`, his queued orders `+0x88` cleared ([`clear_queue_88`]), an order with type 0, goals
/// cleared; his old marker loses him, he joins the kidnapper's marker (`+0x68`) and walks (no run) to its next
/// spot, then watches the kidnapper for 12000 ticks; slot `+0x80`. Returns 1.
fn give_up(w: &mut World, r: &mut PeopleRun, t: ObjId, me: ObjId) -> u8 {
    crate::patrol::officer::set_link(w, t, "+0xA4", Some(me));
    if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(t).data) {
        h.flags |= 0x8_0080;
    }
    clear_queue_88(w, t);
    let Some(mut tp) = r.load(w, t) else { return 1 };
    if tp.order.is_none() {
        tp.order = Some(super::people::new_order(r.next_order_id));
    }
    tp.order.as_mut().unwrap().f_10 = 0;
    tp.goals.clear();
    if let Some(old) = r.markers.at_68.get(&t).copied() {
        r.markers.list[old].remove(w, r.stubs, t);
    }
    if let Some(k) = r.markers.at_68.get(&me).copied() {
        r.markers.at_68.insert(t, k);
        r.markers.list[k].add(w, r.stubs, t);
        let s = marker_spot(w, r, k);
        push_watch(&mut tp, 0, 12000, me);
        let from = tp.body.pos;
        super::people::plan_path(r.d.map, &mut w.rng, &mut tp.goals, from, s, 0, 0);
    }
    super::hood_goals::start_goal(&mut tp, w, r);
    r.store(w, &tp);
    1
}

/// `HoodBase_marked_for_gang` 0x461600(g): bit 8 + g of `+0x84`.
fn marked_for_gang(w: &World, id: ObjId, g: u8) -> bool {
    g < 8 && hood_flags(w, id) & (1 << (8 + u32::from(g))) != 0
}

/// 0x4E13F0 (slot `+0x130` of 0x1C / 0x1F), the giving-up branch: the victim and every hood of his `+0x114` clear
/// their goals, walk (no run) to a spot and watch the kidnapper for 12000 ticks (his hoods' order type 0).
/// `Pos_spiral_spot` runs on the kidnapper's (the argument's) marker: `ECX = [arg + 0x68] + 4` at 0x4E14EB, 0x4E1589,
/// 0x4E163E, 0x4E16DC (run 49 a); no NULL test there (a kidnapper without a marker: the victim's own spot here).
fn surrender_squad(w: &mut World, r: &mut PeopleRun, t: ObjId, me: ObjId) -> u8 {
    let k = r.markers.at_68.get(&me).copied();
    let Some(mut tp) = r.load(w, t) else { return 1 };
    let spot = |w: &mut World, r: &mut PeopleRun, from: Pos| k.map_or(from, |k| marker_spot(w, r, k));
    let from = tp.body.pos;
    let s = spot(w, r, from);
    tp.goals.clear();
    push_watch(&mut tp, 0, 12000, me);
    super::people::plan_path(r.d.map, &mut w.rng, &mut tp.goals, from, s, 0, 0);
    for m in w.obj(t).child_list("hoods").to_vec() {
        let Some(mut mp) = r.load(w, m) else { continue };
        if let Some(o) = mp.order.as_mut() {
            o.f_10 = 0;
        }
        mp.goals.clear();
        let from = mp.body.pos;
        let s = spot(w, r, from);
        push_watch(&mut mp, 0, 12000, me);
        super::people::plan_path(r.d.map, &mut w.rng, &mut mp.goals, from, s, 0, 0);
        super::hood_goals::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
    super::hood_goals::start_goal(&mut tp, w, r);
    r.store(w, &tp);
    1
}

/// The victim's slot `+0x130(kidnapper)`: 0 = nothing (he got away), 1 = he gives up (watch goals around the
/// marker), 2 = he fights armed (his slot `+0x14C`, stub), 3 = he fights unarmed (melee goals 0x4E0C90, stub).
/// 0x1A 0x4C1140 / 0x1B 0x762080 = 0x462DB0, then (result 1) his car `+0xAC` / `+0xEC` to game list `+0x24`
/// ([`car_to_game_list`]; 0x4C2160 only resets that list's iterator); 0x1D 0x6F9B70: his leader's
/// slot, else 0x462DB0; 0x1C / 0x1F 0x4E13F0: nobody of the kidnapper's squad is known to his gang (bit 8 + g of
/// `+0x84`) or `Order_outnumber_ok`(him vs the kidnapper) fails → [`surrender_squad`] (1); else armed (slot
/// `+0x148` = `Gangster_armed` 0x4E0950) → 2, unarmed → 3.
fn victim_decides(w: &mut World, r: &mut PeopleRun, t: ObjId, me: &Person) -> u8 {
    match class(w, t) {
        0x1A | 0x1B => {
            let res = give_up(w, r, t, me.id);
            if res == 1 {
                if let Some(car) = super::accountant_orders::car_of(w, t) {
                    car_to_game_list(w, t, "vehicle", car);
                }
            }
            res
        }
        0x1D => match leader_of(w, t) {
            Some(l) if l != t && matches!(class(w, l), 0x1C | 0x1F) => victim_decides(w, r, l, me),
            Some(_) => {
                r.stubs.hit("kidnap 0x6F9B70: leader of another class");
                0
            }
            None => give_up(w, r, t, me.id),
        },
        0x1C | 0x1F => {
            let g = (hood_flags(w, t) & 0x1F) as u8;
            let known = marked_for_gang(w, me.id, g) || w.obj(me.id).child_list("hoods").iter().any(|&m| marked_for_gang(w, m, g));
            let Some(tp) = r.load(w, t) else { return 0 };
            if !known || !super::order_fight::outnumber_ok(w, &tp, me.id) {
                return surrender_squad(w, r, t, me.id);
            }
            if super::messages::armed(w, t) {
                // slot +0x14C (`Gangster_attack`) on the kidnapper: 0x4E14B9 `PUSH ESI`, ESI = the first argument of
                // 0x4E13F0 (the kidnapper, whose squad +0x114 the function walks; run 48 a, disassembly)
                let Some(mut tp) = r.load(w, t) else { return 2 };
                super::attack::gangster_attack(&mut tp, w, r, Some(me.id));
                r.store(w, &tp);
                2
            } else {
                melee_goals(w, r, t, me.id);
                3
            }
        }
        _ => {
            r.stubs.hit("kidnap: victim slot +0x130 of another class");
            0
        }
    }
}

/// The victim's slot `+0x134(kidnapper)` in phase 2: 0x1A / 0x1B 0x462EF0 (`+0x84 |= 0x80080`, his order's goals
/// `+0x54` cleared when he has an order (`GoalList_clear` 0x5631B0), slot `+0x80`; 1; the argument is not read); a 0x1D without leader / lieutenant / gang the same; 0x1C /
/// 0x1F 0x4E1790 ([`squad_taken`]); a 0x1D with a leader `+0xBC`: 0x6F9BA0 passes it to his leader's slot `+0x134`
/// (the result = the leader's: disassembly run 47 V, 0x6F9BDD calls it and jumps to the epilogue 0x6F9F42, which
/// does not touch EAX); the other 0x1D (0x6F9BA0 makes him a
/// 0x1C / 0x1F first: new object 0x4C3760 / 0x48C950): stub, 0.
fn victim_taken(w: &mut World, r: &mut PeopleRun, t: ObjId, me: ObjId) -> u8 {
    if matches!(class(w, t), 0x1C | 0x1F) {
        return squad_taken(w, r, t, me);
    }
    if class(w, t) == 0x1D {
        if let Some(l) = leader_of(w, t).filter(|&l| l != t) {
            return victim_taken(w, r, l, me);
        }
    }
    let simple = match class(w, t) {
        0x1A | 0x1B => true,
        0x1D => {
            leader_of(w, t).is_none()
                && crate::patrol::officer::link_obj(w, t, "+0xC0").is_none()
                && w.obj(t).link("+0x74").and_then(Ref::obj).is_none()
        }
        _ => false,
    };
    if !simple {
        r.stubs.hit("kidnap phase 2: victim slot +0x134 (0x4E1790 / 0x6F9BA0)");
        return 0;
    }
    if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(t).data) {
        h.flags |= 0x8_0080;
    }
    let Some(mut tp) = r.load(w, t) else { return 1 };
    if tp.order.is_some() {
        tp.goals.clear();
    }
    super::hood_goals::start_goal(&mut tp, w, r);
    r.store(w, &tp);
    1
}

/// Fists `+0xAD` (skill byte 1) of a hood.
fn fists(w: &World, id: ObjId) -> u32 {
    super::hood_goals::hood(&w.obj(id).data).map_or(0, |h| u32::from(h.skills[1]))
}

/// A gangster's fists plus those of the hoods of his `+0x114`.
fn squad_fists(w: &World, id: ObjId) -> u32 {
    fists(w, id) + w.obj(id).child_list("hoods").iter().map(|&m| fists(w, m)).sum::<u32>()
}

/// 0x4E1790 (slot `+0x134` of 0x1C / 0x1F, this = the victim, arg = the kidnapper). An unarmed kidnapper (slot
/// `+0x148`) has to win a fist fight first: victim squad fists + `rand() % 16` against kidnapper squad fists +
/// `rand() % 16` (two game draws 0x712500, the victim's first; emulator golden kidnap2); the victim's side strictly greater → 0x4E0C90 on the
/// kidnapper (his melee goals: stub), 3. Else the victim is taken: `+0xA4` = the kidnapper; his car `+0x154` leaves
/// his lieutenant's (`+0xC0`; a lieutenant's is himself) vehicle list `+0x220` (0x4A2700) into game list `+0x24`
/// ([`car_to_game_list`]) and `+0x154` = 0; `+0x84 |= 0x80080` for him and every hood of his `+0x114`, his order
/// queue `+0x88` cleared ([`clear_queue_88`]), his order (a new one if none) type 4, goals cleared, `Order_plan(0)`
/// (type 4: a stand goal), slots `+0xC8` and `+0x80`; 1.
fn squad_taken(w: &mut World, r: &mut PeopleRun, t: ObjId, me: ObjId) -> u8 {
    if !super::messages::armed(w, me) {
        let v = squad_fists(w, t) + (w.rng.next() & 0xF) as u32;
        let k = squad_fists(w, me) + (w.rng.next() & 0xF) as u32;
        if k < v {
            melee_goals(w, r, t, me);
            return 3;
        }
    }
    crate::patrol::officer::set_link(w, t, "+0xA4", Some(me));
    if let Some(car) = crate::patrol::officer::link_obj(w, t, "+0x154") {
        match crate::patrol::officer::link_obj(w, t, "+0xC0") {
            Some(lt) => car_to_game_list(w, lt, "vehicles", car),
            None => {
                // the original calls 0x4A2700 on address 0x220 (no lieutenant): a crash
                r.stubs.hit("kidnap 0x4E1790: car +0x154 without a lieutenant +0xC0 (the original crashes)");
                w.list_add_unique(crate::world::GameList::Objects, car);
            }
        }
        crate::patrol::officer::set_link(w, t, "+0x154", None);
    }
    for m in std::iter::once(t).chain(w.obj(t).child_list("hoods").to_vec()) {
        if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(m).data) {
            h.flags |= 0x8_0080;
        }
    }
    clear_queue_88(w, t);
    let Some(mut tp) = r.load(w, t) else { return 1 };
    if tp.order.is_none() {
        tp.order = Some(super::people::new_order(r.next_order_id));
    }
    tp.order.as_mut().unwrap().f_10 = 4;
    tp.goals.clear();
    // Order_plan 0x568870(0), type 4: one stand goal (kind 1, `+0xA` = 1, `+8` = 0); +0x50 = 1 (a set one would
    // clear the goals, which are already empty)
    r.markers.plan(t, tp.order.as_ref());
    let mut st = Goal::new(1);
    st.b[0xA] = 1;
    tp.goals.push_front(st);
    super::gangster_orders::copy_order_to_squad(&tp, w, r);
    super::hood_goals::start_goal(&mut tp, w, r);
    r.store(w, &tp);
    1
}

/// `Pos_distance` 0x60ACF0 (sub-units, 96 per tile; truncated square root).
fn melee_distance(a: Pos, b: Pos) -> i32 {
    let dx = ((i32::from(b.x) - i32::from(a.x)) * 96 - i32::from(a.sx) + i32::from(b.sx)).abs();
    let dy = ((i32::from(b.y) - i32::from(a.y)) * 96 - i32::from(a.sy) + i32::from(b.sy)).abs();
    f64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))).sqrt() as i32
}

fn obj_pos(w: &World, id: ObjId) -> Pos {
    w.obj(id).data.entity().map_or(Pos { x: 0, y: 0, sx: 0, sy: 0 }, |e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

/// `Gangster_melee_goals` 0x4E0C90 (this = `me`, a 0x1C / 0x1F; arg = the enemy gangster). The list = the enemy and
/// the hoods of his `+0x114`. Me first, then each hood of my `+0x114`, when not already in a close fight (slot
/// `+0xB0`, [`super::messages::in_melee`]): an order made if none, goals cleared, the nearest one of the list to him
/// (`Melee_target_compare` 0x6F9AD0 = `Pos_distance` 0x60ACF0 from him; first one on a tie) taken out of the list,
/// a close-fight goal (kind 13, `+0xC` = 7, `+0x10` bits 3-7 = **my** byte `+0xE`, `+8` = the target, or 0 when the
/// target is in a close fight himself (slot `+0xB0`) with a close fight against someone else at his head), slot
/// `+0x80`. A hood finding the list empty gets a close fight without target. (Me with an empty list would take the
/// global 0x79C628: cannot happen, the enemy is in the list.)
pub fn melee_goals(w: &mut World, r: &mut PeopleRun, me: ObjId, enemy: ObjId) {
    let Some(mut p) = r.load(w, me) else { return };
    melee_goals_p(&mut p, w, r, enemy);
    r.store(w, &p);
}

/// [`melee_goals`] with `me` already loaded (not stored here).
pub fn melee_goals_p(me: &mut Person, w: &mut World, r: &mut PeopleRun, enemy: ObjId) {
    let mut list: Vec<ObjId> = std::iter::once(enemy).chain(w.obj(enemy).child_list("hoods").iter().copied()).collect();
    let my_dir = me.body.dir;
    melee_assign(me, w, r, &mut list, my_dir);
    for who in w.obj(me.id).child_list("hoods").to_vec() {
        let Some(mut p) = r.load(w, who) else { continue };
        melee_assign(&mut p, w, r, &mut list, my_dir);
        r.store(w, &p);
    }
}

fn melee_assign(p: &mut Person, w: &mut World, r: &mut PeopleRun, list: &mut Vec<ObjId>, my_dir: u8) {
    let who = p.id;
    {
        if super::messages::in_melee(p, w) {
            return;
        }
        if p.order.is_none() {
            p.order = Some(super::people::new_order(r.next_order_id));
        }
        p.goals.clear();
        let tgt = if list.is_empty() {
            None
        } else {
            let at = p.body.pos;
            let mut best = 0;
            for i in 1..list.len() {
                let d_best = melee_distance(at, obj_pos(w, list[best]));
                if melee_distance(at, obj_pos(w, list[i])) < d_best {
                    best = i;
                }
            }
            Some(list.remove(best))
        };
        let tgt = tgt.filter(|&t| {
            let Some(tp) = r.load(w, t) else { return true };
            let busy_other = super::messages::in_melee(&tp, w)
                && tp.order.is_some()
                && tp.goals.front().is_some_and(|h| h.kind() == 13 && h.u32(8) != handle(who));
            !busy_other
        });
        let mut g = Goal::new(13);
        g.b[0xC] = 7;
        g.set_u32(8, tgt.map_or(0, handle));
        let b = g.u32(0x10);
        g.set_u32(0x10, (b & !0xF8) | ((u32::from(my_dir) << 3) & 0xF8));
        p.goals.push_front(g);
        super::hood_goals::start_goal(p, w, r);
    }
}

/// The kidnapper's side of an unarmed fight (phase 1 / 2, victim result 3): unarmed (slot `+0x148`) → the enemy is
/// the victim (0x1C), a 0x1D's leader `+0xBC`, a 0x1F's leader `+0xBC` when his `+0xC0` is not himself (else
/// the 0x1F himself; decompile of 0x4D45B0 phases 1 / 2 at 0x4D4ED7 / 0x4D546A, run 50 a), else nobody; an enemy → [`melee_goals_p`] on him, else / armed → slot `+0x14C` (`Gangster_attack`)
/// on the victim.
fn kidnap_melee(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    let enemy = if super::messages::armed(w, p.id) {
        None
    } else {
        match class(w, t) {
            0x1C => Some(t),
            0x1D => leader_of(w, t),
            0x1F if crate::patrol::officer::link_obj(w, t, "+0xC0") != Some(t) => leader_of(w, t),
            0x1F => Some(t),
            _ => None,
        }
    };
    match enemy {
        Some(e) => melee_goals_p(p, w, r, e),
        None => super::attack::gangster_attack(p, w, r, Some(t)),
    }
}

/// Victim result 2 (he fights armed): unarmed → the order-failed report and `Gangster_unarmed_switch` 0x4E0AB0
/// (`done` = the order's bit 0 set too, phase 2 only); armed and not shooting (slot `+0xB4` = -1) → slot `+0x14C`.
fn kidnap_armed_fight(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, done: bool) {
    if !super::messages::armed(w, p.id) {
        report_failed(w, r, p, me(p));
        super::order_fight::unarmed_switch(p, w, r);
        if done {
            set_done(p);
        }
    } else if crate::patrol::officer::shooting_at(w, p.id) == -1 {
        super::attack::gangster_attack(p, w, r, Some(t));
    }
}

/// `LastWeekReport_add_kidnap` 0x438900(kidnapper, victim): only for a gang member (`+0x74`) of the human gang
/// (g_game `+0x505`): report entry kind 3, `+0` = the kidnapper's game id, `+8` = the victim's, `+0xD` / `+0xE` = the
/// kidnapper's tile.
fn add_kidnap_report(w: &mut World, p: &Person, t: ObjId) {
    use formats::save::report::{Entry, EntryData};
    if my_gang(w, p).is_none() || w.values.g_505 != me(p) {
        return;
    }
    let id = w.obj(p.id).data.game_id().unwrap_or(0);
    let v8 = w.obj(t).data.game_id().unwrap_or(0);
    let (d, e) = (crate::map_size::coord_of(p.body.pos.x).0, crate::map_size::coord_of(p.body.pos.y).0);
    w.game.report.entries.push(Entry { kind: 3, v0: id, data: EntryData::Value { v8, d, e } });
}

/// Order failed: the speech / sound (one CRT draw for the human gang), report 0x481290, done.
fn kidnap_fail(p: &mut Person, w: &mut World, r: &mut PeopleRun, ph: Ph) {
    sound(w, p, ph);
    report_failed(w, r, p, me(p));
    set_done(p);
}

fn hq_pos(w: &World, p: &Person) -> Option<Pos> {
    my_gang(w, p).and_then(|g| match &w.obj(g).data {
        ObjData::Gang(d) => Some(Pos { x: d.pos_2d0.x, y: d.pos_2d0.y, sx: d.pos_2d0.f_4 as i8, sy: d.pos_2d0.f_5 as i8 }),
        _ => None,
    })
}

/// `Order_kidnap_step` 0x4D45B0 (order 20, the target `+0x1C`; none → done). Done → `Gangster_next_order`.
///
/// - Phase 0 (squad ready, else stop goal): phase 1, counter `+0x20` = 0, a tail goal (4, 4) on the target; in
///   sight → bit 0x40 and counter = his hoods + 1; slot `+0xC8` (copy to the squad), slot `+0x80`.
/// - Phase 1: target gone → speech `0x4A + (rand & 1)`, report, done. Target in a building on my tile → the
///   order's place = his; squad ready: `Pos_street_tile_near`, rivals 0x4DD1B0 and no `Other_officers_near` →
///   (bit 8: wait order) speech `0x1D + rand % 3`, slot `+0x8C`, phase 3; else sound `4 + (rand & 1)`, report,
///   done. Counter < 1 → phase 2. `Order_outnumber_ok` fails → speech `2 + (rand & 1)`, report, done. Officers
///   near → speech, stop goal (0, 0xA0), run to the nearest street spot, slot `+0x80`, phase 0, slot `+0xC8`.
///   Else a new arrest marker (his old one loses him and is done) placed at the target, and the victim decides
///   ([`victim_decides`]): 0 → phase 0, marker dropped; 1 → speech `0x1D + rand % 3`, he and his hoods go to the
///   marker's spots watching the victim (0x50 ticks, running), phase 2; 2 / 3 → the fight (stubs), phase 0.
/// - Phase 2: markers dropped, the victim's slot `+0x134` ([`victim_taken`]); the victim looked up again by id
///   (gone → speech `0x4A`.., done); 0 → speech 0x45, phase 0; 1 → speech 0x3E, phase 4 (armed) / 5; 2 / 3 → the
///   fight (stubs), phase 0.
/// - Phase 3 → phase 2 + `Squad_enter_building`. Phase 4: 0x5666C0 (a kind-15 goal on the victim at the head),
///   slot `+0xC8`, `+0x80`, phase 5.
/// - Phase 5: victim gone → speech, report, done; else the order's place = the gang's HQ `+0x2D0`, the walk, the
///   victim's car pointer = the kidnapper's `+0x154`, the victim gets a copy of the goals (order type 0x20, `GoalList_rebase`, slot `+0x80`; 0x1C / 0x1F also `+0xC8`),
///   phase 6. Phase 6 (squad ready): at the HQ with the victim (alive, on the HQ tile, `+0x84` bits 7 and 19, `+0xA4`
///   = me) → phase 7, report 0x438900 ([`add_kidnap_report`]) and the captive objects (0x4A69F0 / 0x4A6C60, gang
///   list `+0x17C`: [`super::captive::kidnapped`]); done either way. Other phases: done.
pub fn kidnap_step(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
    if target.is_none() {
        set_done(p);
    }
    let f = flags_of(p);
    if f & 1 != 0 {
        next_order(p, w, r);
        return;
    }
    let t = target.unwrap();
    match phase(f) {
        0 => {
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            mask(p, 0x87FF, 0x400);
            p.order.as_mut().unwrap().f_20 = formats::save::objects::Wide(0);
            let at = order_pos(p);
            let mut g = Goal::new(6);
            g.set_u32(8, handle(t));
            g.set_pos(0x10, at);
            g.set_u32(0x18, super::tail::tail_bits(4, 4));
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
        1 => kidnap_phase1(p, w, r, t, f),
        2 => kidnap_phase2(p, w, r, t),
        3 => {
            mask(p, 0x8BFF, 0x800);
            super::squad_enter::enter(p, w, r);
        }
        4 => {
            // 0x5666C0 (this = the order's goal list +0x54, disassembly 0x4D54C3): a kind-15 goal ("get in": `+8` /
            // `+0xA` zero, `+0xC` = the victim) pushed at the head (run 35 M2, code-read)
            let mut g = Goal::new(15);
            g.set_u32(0xC, handle(t));
            p.goals.push_front(g);
            super::gangster_orders::copy_order_to_squad(p, w, r);
            super::hood_goals::start_goal(p, w, r);
            mask(p, 0x97FF, 0x1400);
        }
        5 => kidnap_phase5(p, w, r, t, f),
        6 => {
            if !squad_ready(w, p.id) {
                return;
            }
            let at_hq = hq_pos(w, p).filter(|h| (h.x, h.y) == (p.body.pos.x, p.body.pos.y));
            if let Some(h) = at_hq {
                let vpos = w.obj(t).data.entity().map(|e| (e.pos.x, e.pos.y));
                if !gone(w, t)
                    && vpos == Some((h.x, h.y))
                    && hood_flags(w, t) & 0x8_0080 == 0x8_0080
                    && crate::patrol::officer::link_obj(w, t, "+0xA4") == Some(p.id)
                {
                    mask(p, 0x9FFF, 0x1C00);
                    add_kidnap_report(w, p, t);
                    if let Some(g) = my_gang(w, p) {
                        super::captive::kidnapped(w, g, t, me(p));
                    }
                }
            }
            set_done(p);
        }
        _ => set_done(p),
    }
}

fn kidnap_phase1(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, f: u16) {
    if gone(w, t) {
        kidnap_fail(p, w, r, Ph::Rand(0x4A, 2)); // "Targetdead1/2"
        return;
    }
    let tpos = crate::patrol::officer::view(w, t).map(|v| v.pos);
    if let Some(tp) = tpos {
        let in_b = r.d.map.tile(tp.x.into(), tp.y.into()).is_some_and(|x| x.is_building());
        if in_b && (tp.x, tp.y) == (p.body.pos.x, p.body.pos.y) {
            set_order_pos(p, tp);
            if !squad_ready(w, p.id) {
                push_stop_wait(p, w, r);
                return;
            }
            let pos = order_pos(p);
            if !(street_near(w, r, p, pos) && rivals_ok(w, r.d.map, p, pos.x, pos.y)) || officers_near(p, w, r, t) {
                kidnap_fail(p, w, r, Ph::Rand(4, 2));
                return;
            }
            let f = flags_of(p);
            if f & 0x100 != 0 {
                squad_wait_order(p, w, r, f);
                return;
            }
            sound(w, p, Ph::Rand(0x1D, 3)); // "WordWanted1..3"
            super::squad_enter::arrival_alarm(p, w, r);
            mask(p, 0x8FFF, 0xC00);
            return;
        }
    }
    if (p.order.as_ref().unwrap().f_20.0 as i32) < 1 {
        set_flags(p, (f & 0x8BFF) | 0x800);
        return;
    }
    if !super::order_fight::outnumber_ok(w, p, t) {
        kidnap_fail(p, w, r, Ph::Rand(2, 2)); // "Enemyspotted1/2"
        return;
    }
    if officers_near(p, w, r, t) {
        sound(w, p, Ph::Rand(2, 2)); // "Enemyspotted1/2"
        crate::patrol::officer::push_stop(p, 0, 0xA0);
        let from = p.body.pos;
        let mut to = from;
        crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut to);
        super::people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, 1, 0);
        super::hood_goals::start_goal(p, w, r);
        mask(p, 0x83FF, 0);
        super::gangster_orders::copy_order_to_squad(p, w, r);
        return;
    }
    // a new arrest marker at the target (0x5212C0, ArrestMarker_place 0x5214F0, game list +0x2A8)
    if let Some(old) = r.markers.at_68.get(&p.id).copied() {
        r.markers.list[old].remove(w, r.stubs, p.id);
        r.markers.list[old].done = true;
    }
    let mut m = crate::tick::arrest_marker::Marker::default();
    m.spot.pos = tpos.unwrap_or(p.body.pos);
    crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut m.spot.pos);
    m.serial = r.markers.next_serial;
    r.markers.next_serial = r.markers.next_serial.wrapping_add(1);
    r.markers.list.push(m);
    let k = r.markers.list.len() - 1;
    r.markers.at_68.insert(p.id, k);
    match victim_decides(w, r, t, p) {
        0 => {
            mask(p, 0x83FF, 0);
            drop_marker(p, w, r);
        }
        1 => {
            sound(w, p, Ph::Rand(0x1D, 3)); // "WordWanted1..3"
            let ty = p.order.as_ref().unwrap().f_10;
            let s = marker_spot(w, r, k);
            set_order_pos(p, s);
            {
                let o = p.order.as_mut().unwrap();
                o.f_10 = 0;
                let f = order_flags(o);
                set_order_flags(o, f | 0x10);
            }
            push_watch(p, 0, 0x50, t);
            let from = p.body.pos;
            // Order_plan 0x568870 as type 0: a running path to the order's place, in front of the watch goal
            // (0x4D45B0 writes +0x50 = 0 before the call, so the watch goal is not cleared; then +0x50 = 1)
            r.markers.set_planned(p.id, p.order.as_ref().unwrap(), true);
            super::people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, s, 1, 0);
            p.order.as_mut().unwrap().f_10 = ty;
            for h in w.obj(p.id).child_list("hoods").to_vec() {
                let Some(mut mp) = r.load(w, h) else { continue };
                if mp.order.is_none() {
                    continue;
                }
                let s = marker_spot(w, r, k);
                set_order_pos(&mut mp, s);
                {
                    let o = mp.order.as_mut().unwrap();
                    o.f_10 = 0;
                    let f = order_flags(o);
                    set_order_flags(o, f | 0x10);
                }
                push_watch(&mut mp, 0, 0x50, t);
                let from = mp.body.pos;
                // Order_plan as for the leader: +0x50 = 0 before the call, then 1
                r.markers.set_planned(h, mp.order.as_ref().unwrap(), true);
                super::people::plan_path(r.d.map, &mut w.rng, &mut mp.goals, from, s, 1, 0);
                super::hood_goals::start_goal(&mut mp, w, r);
                r.store(w, &mp);
            }
            mask(p, 0x8BFF, 0x800);
        }
        2 => {
            kidnap_armed_fight(p, w, r, t, false);
            drop_marker(p, w, r);
            mask(p, 0x83FF, 0);
        }
        _ => {
            kidnap_melee(p, w, r, t);
            drop_marker(p, w, r);
            mask(p, 0x83FF, 0);
        }
    }
}

fn kidnap_phase2(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId) {
    drop_marker(p, w, r);
    if let Some(k) = r.markers.at_68.remove(&t) {
        r.markers.list[k].remove(w, r.stubs, t);
    }
    let res = victim_taken(w, r, t, p.id);
    // Game_object_by_id(victim +0x40): the order's target follows a replaced victim
    let gid = w.obj(t).data.game_id();
    w.refresh_index();
    let nt = gid.and_then(|g| w.lookup(g)).filter(|&x| !w.is_removed(x));
    crate::patrol::officer::set_link(w, p.id, "route.+0x1C", nt);
    if nt.is_none() {
        sound(w, p, Ph::Rand(0x4A, 2)); // "Targetdead1/2"
        set_done(p);
        return;
    }
    match res {
        0 => {
            sound(w, p, Ph::Fixed(0x45)); // "NoKidnap"
            mask(p, 0x83FF, 0);
        }
        1 => {
            sound(w, p, Ph::Fixed(0x3E)); // "OkKidnap"
            if super::messages::armed(w, p.id) {
                mask(p, 0x93FF, 0x1000);
            } else {
                mask(p, 0x97FF, 0x1400);
            }
        }
        2 => {
            sound(w, p, Ph::Fixed(0x45)); // "NoKidnap"
            kidnap_armed_fight(p, w, r, t, true);
            mask(p, 0x83FF, 0);
        }
        _ => {
            sound(w, p, Ph::Fixed(0x45)); // "NoKidnap"
            kidnap_melee(p, w, r, t);
            mask(p, 0x83FF, 0);
        }
    }
}

fn kidnap_phase5(p: &mut Person, w: &mut World, r: &mut PeopleRun, t: ObjId, f: u16) {
    if gone(w, t) {
        sound(w, p, Ph::Rand(0x4A, 2)); // "Targetdead1/2"
        if f & 0xA0 != 0 {
            report_failed(w, r, p, me(p));
        }
        set_done(p);
        return;
    }
    if let Some(hq) = hq_pos(w, p) {
        set_order_pos(p, hq);
    }
    walk_to_target(p, w, r);
    let mut v = t;
    if class(w, t) == 0x1D {
        if let Some(l) = leader_of(w, t) {
            crate::patrol::officer::set_link(w, p.id, "route.+0x1C", Some(l));
            v = l;
        }
    }
    // the victim's car = the kidnapper's `+0x154` (0x4D5640.., run 35 M2, code-read): 0x1A `+0xAC`, 0x1B `+0xEC`
    // (their own car pointers: the "vehicle" child list, replaced; the old car is no longer theirs, as the
    // original overwrites the pointer), 0x1C / 0x1F and the leader of a 0x1D `+0x154`
    let car = crate::patrol::officer::link_obj(w, p.id, "+0x154");
    match class(w, v) {
        0x1A | 0x1B => {
            let l = &mut w.obj_mut(v).children;
            if let Some(cl) = l.iter_mut().find(|c| c.field == "vehicle") {
                cl.ids = car.into_iter().collect();
            } else if let Some(c) = car {
                l.push(crate::world::ChildList { field: "vehicle", ids: vec![c] });
            }
        }
        0x1C | 0x1F => crate::patrol::officer::set_link(w, v, "+0x154", car),
        // a 0x1D without a leader: the original writes through a null pointer
        0x1D => r.stubs.hit("kidnap phase 5: 0x1D victim without a leader +0xBC (the original crashes)"),
        _ => {}
    }
    if let Some(mut vp) = r.load(w, v) {
        if vp.order.is_none() {
            vp.order = Some(super::people::new_order(r.next_order_id));
        }
        // Order_copy_goals 0x568CF0 (in 0x4D45B0 phase 5): the victim's order becomes a copy of the kidnapper's
        // (`Order_copy` 0x567220: ids, flags, the hq place, target `+0x1C`) with `Goal_copy` 0x5617B0 copies of its
        // goals, then type 0x20 (run 52 c, decompile; before, only the goals were copied). Emulator golden run 53 b:
        // tests/order_steps4_golden.rs `kidnap4_golden` (head fields, ids / target, goals, order serial)
        if let Some(head) = p.order.clone() {
            let old = vp.order.as_ref().map_or(0, |o| o.f_04);
            r.markers.order_copied(v, old, head.f_04);
            vp.order = Some(head);
            let target = crate::patrol::officer::link_obj(w, p.id, "route.+0x1C");
            crate::patrol::officer::set_link(w, v, "route.+0x1C", target);
        }
        vp.goals = p.goals.iter().map(super::goals::Goal::order_copy).collect();
        vp.order.as_mut().unwrap().f_10 = 0x20;
        let from = vp.body.pos;
        super::goal_rebase::rebase(&mut vp.goals, from, r.d.map, &mut w.rng);
        super::hood_goals::start_goal(&mut vp, w, r);
        if matches!(class(w, v), 0x1C | 0x1F) {
            super::gangster_orders::copy_order_to_squad(&vp, w, r);
        }
        r.store(w, &vp);
    }
    mask(p, 0x9BFF, 0x1800);
}

#[cfg(test)]
mod tests {
    /// Of two buildings on the same ring the recruiter takes the one on his right: (x + r, y - i) comes before
    /// (x - r, y + i) (0x4D8950). Recruit had its own copy of the search with those two the other way round.
    #[test]
    fn a_recruiter_takes_the_building_on_his_right_first() {
        use super::*;
        use crate::tick::TickState;
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        // the doors of the buildings come from the data files
        let loc = formats::locations::parse_locations(&dir.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        let heads = formats::heads::parse(&dir.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
        let names = formats::names::parse(&formats::pack::unpack(&dir.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
        let assets = crate::world::GameAssets::from_files(&loc, &heads, &[], &names);
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load().with_assets(assets);
        let id = (0..w.gangs.len()).find_map(|g| w.obj(w.gangs[g].boss).child_list("t1f_a").first().copied()).unwrap();
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = super::super::people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        let size = (w.game.city.blocks_w as i16 * 5, w.game.city.blocks_h as i16 * 5);
        let mut shops = Vec::new();
        for y in 0..size.1 {
            for x in 0..size.0 {
                if matches!(tile_kind(&w, x, y), Some(3 | 9)) && enterable(&mut w, &r, x, y) {
                    shops.push((x, y));
                }
            }
        }
        // a place between two of them: one at (+r, -i), the other at (-r, +i), 0 < i < r
        let (a, b) = shops
            .iter()
            .flat_map(|&a| shops.iter().map(move |&b| (a, b)))
            .find(|&(a, b)| {
                let (dx, dy) = (a.0 - b.0, b.1 - a.1);
                dx % 2 == 0 && dy % 2 == 0 && 0 < dy && dy < dx
            })
            .expect("two shops on one ring");
        let mut p = r.load(&w, id).unwrap();
        p.body.pos = Pos { x: (a.0 + b.0) / 2, y: (a.1 + b.1) / 2, sx: 0x30, sy: 0x30 };
        let mut o = super::super::people::new_order(r.next_order_id);
        o.f_10 = 0xF;
        o.grid_28 = w.rule_size().tile_grid();
        for (x, y) in [a, b] {
            crate::plans::gset(&mut o.grid_28, x.into(), y.into());
        }
        p.order = Some(o);
        let got = recruit_pick(&mut w, &r, &p);
        assert_eq!((got.x, got.y), a, "the other one is at {b:?}");
    }

    /// Synthetic overlap: an area visit reserved a neutral before a named visit reaches him.
    /// The original 0x4CF0A0 adds a kind-1 report even though he has never joined or left a gang.
    #[test]
    fn gu39_neutral_acceptance_is_not_a_desertion() {
        use super::*;
        use crate::tick::{people::TickData, TickState};
        let Some(dir) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let loc = formats::locations::parse_locations(&dir.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        let heads = formats::heads::parse(&dir.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
        let names = formats::names::parse(&formats::pack::unpack(&dir.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
        let assets = crate::world::GameAssets::from_files(&loc, &heads, &[], &names);
        let base = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load().with_assets(assets);
        let gang = base.gangs[0].boss;
        let recruiter = base.obj(gang).child_list("t1f_a")[0];
        let target = base.lists.mixed_a.iter().chain(&base.lists.hoods).copied()
            .find(|&o| base.obj(o).class == crate::world::Class::Hood
                && base.obj(o).link("+0x74").and_then(Ref::obj).is_none()).unwrap();
        let gi = crate::actions::gang_index(&base, gang);
        let mut results = Vec::new();
        for fix in [false, true] {
            let mut w = base.clone();
            crate::last_week_report::clear_entries(&mut w);
            // The area form reserves a hood without employing him or writing an old-gang link.
            w.list_remove(GameList::MixedA, target);
            add_candidate(&mut w, gang, target);
            crate::patrol::officer::set_link(&mut w, target, "+0x74", None);
            crate::patrol::officer::set_link(&mut w, target, "+0x78", None);
            super::super::people::hood_base_mut(&mut w.obj_mut(target).data).unwrap().flags = u32::from(gi);
            w.obj_mut(target).data.actor_mut().unwrap().hostility[usize::from(gi)] = 0;
            super::super::people::hood_base_mut(&mut w.obj_mut(recruiter).data).unwrap().intelligence = u8::MAX;
            let mut state = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
            let data = TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
            r.opts.fix_gu39 = fix;
            let mut p = r.load(&w, recruiter).unwrap();
            p.order = Some(super::super::people::new_order(r.next_order_id));
            set_flags(&mut p, 0x400);
            recruit_person(&mut p, &mut w, &mut r, target);
            r.store(&mut w, &p);
            let reports = w.game.report.entries.iter().filter(|e| e.kind == 1).count();
            assert_eq!(reports, usize::from(!fix));
            assert!(w.obj(gang).child_list("any").contains(&target));
            assert!(w.obj(target).link("+0x74").and_then(Ref::obj).is_none());
            assert!(w.obj(target).link("+0x78").and_then(Ref::obj).is_none());
            let kit = w.person_kit().unwrap();
            crate::objects_week::hood_week_no_gang(&mut w, target, &kit.map, &kit.territory);
            assert_eq!(hood_flags(&w, target) & 0x10_0000, 0);
            results.push((w.rng.seed, hood_flags(&w, target), w.obj(target).data.life_state()));
            // A real departure still produces its own report; only neutral acceptance is suppressed.
            crate::actions::hire(&mut w, gang, target, crate::actions::Hire::Pool).unwrap();
            super::super::people::hood_base_mut(&mut w.obj_mut(target).data).unwrap().flags |= 0x10_0000;
            let mut booked = Default::default();
            crate::takings::member_week(&mut w, target, &mut booked);
            assert_eq!(booked.left, 1);
            assert_eq!(w.game.report.entries.iter().filter(|e| e.kind == 1).count(), reports + 1);
            assert_eq!(w.obj(target).link("+0x78").and_then(Ref::obj), Some(gang));
        }
        assert_eq!(results[0], results[1], "report correction must not change the recruit or random stream");
    }

    #[test]
    fn phase_masks() {
        // 0x97FF | 0x1400 = phase 5 from phase 0; 0x93FF | 0x1000 = phase 4 from phase 3; 0x8BFF | 0x800 = phase 2
        assert_eq!(super::phase((0x0C00 & 0x97FF) | 0x1401), 5);
        assert_eq!(super::phase((0x0C00 & 0x93FF) | 0x1000), 4);
        assert_eq!(super::phase((0x0400 & 0x8BFF) | 0x801), 2);
    }
}
