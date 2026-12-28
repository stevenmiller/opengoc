// SPDX-License-Identifier: GPL-3.0-or-later
//! The die slots (`+0x30`) of the lieutenant and the gang staff (run 23, helper "die extras"; Ghidra copy 14).
//!
//! `Lieutenant_die` 0x496FF0 (class 0x1F, vtable 0x77E848; only in life state 0 or 4, checked by the caller):
//! 1. `+0x17A` = 1 (not saved: [`World::lieutenant_week_flags`]); `in_car` = slot `+0xA4` ([`super::messages::busy_in_car`]);
//! 2. the arrest marker `+0x68`: slot `+4` (he leaves its list; [`super::arrest_marker::Markers::slot_remove`]);
//! 3. his car `+0x154`: he leaves its passenger list `+0x28` (no business step, unlike `Gangster_die`);
//! 4. the first member of his squad `+0x114` in life state 0 is the successor
//!    ([`super::gangster_die::successor`]):
//!    - None: riding → car slot `+0x40` ([`super::officer_die::park_car`]); every member leaves the squad into
//!      **his own** `+0x1A0` (`hoods_a`; `List_add_unique2`, no gang-0xF graveyard branch, no order reports);
//!      the marker (if `+0x150 & 0xC` = 0) is marked done;
//!    - Some(m): as `Gangster_die` ([`super::gangster_die::promote`] for a plain hood, then
//!      [`super::gangster_die::take_over`]; the marker calls with him alive: a street marker he leads keeps him as
//!      its leader, so a successor who comes back to it (bits 0xC: slot `+0xC`) joins him), and the successor joins
//!      **his own** gangsters `+0x1C0` (0x45C970);
//! 5. `+0x154` = 0;
//! 6. a body: a new civilian (`Civilian_ctor` 0x5D1D20 + 0x5DC840: the actor part 0x5A18C0, the order with its
//!    goals 0x4A4610, `+0x48/+0x4C/+0x5C/+0x60/+0x68/+0x6C`, bits 0, 13–16 of `+0x64`; class 0x10, his life state),
//!    id = game `+0x16F4`++; the lieutenant leaves the map (0x712810) and gets **life state 2** directly; the body
//!    runs its slot `+0x30` (`Person_die` 0x5DB940, [`super::hood_goals::person_die`]: fall direction, alarm, die
//!    goal) and is appended to game list `+0x04`;
//! 7. `LastWeekReport_dead` 0x438480 and, unless gang 0xF, "DEAD!" (0x481140);
//! 8. his weapon `+0xC4` leaves his own stock `+0x184..+0x194` (when positive; then the weapon is 0) and the
//!    gang's `+0x32C..+0x33C` (when positive; the weapon is 0 in any case) — [`crate::combat::lose_weapon`] with
//!    himself as the lieutenant.
//!
//! No `Hood_die` part (no seen-list drop, no leader message, no `+0xA4`); the body keeps his seen list and `+0x48`.
//!
//! `Accountant_die` 0x4C0150 (0x1A) / `Lawyer_die` 0x75EF50 (0x1B) ([`staff_die`]): the lawyer first frees his list
//! `+0xF0` (the `items`, vtable 0x7826E8, whatever the life state); then only in life state 0 or 4: the car
//! (`+0xAC` / `+0xEC`, the World's `vehicle` child) loses him from its passengers and, when he is in a gang
//! (`+0x74`), goes to the gang's vehicles `+0x19C` (`PtrList_add_unique` 0x42C4B0; boss child `vehicles`); the
//! field = 0; then `HoodBase_die` 0x463xxx (thunk 0x404881): `+0xA4` = 0 and `Person_die`. No weapon / seen-list /
//! leader part (that is `Hood_die` 0x6F84B0 of the 0x1D / 0x1C).

use super::people::PeopleRun;
use crate::patrol::officer::{link_obj, set_link};
use crate::world::{Class, GameList, ObjData, ObjId, World};

fn life(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.civilian().map_or(0xFF, |c| c.base.base.bits_24b)
}

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn b150(w: &World, id: ObjId) -> u8 {
    match &w.obj(id).data {
        ObjData::T1C(t) => t.b_0,
        ObjData::T1F(t) => t.base.b_0,
        _ => 0,
    }
}

/// `Lieutenant_die` 0x496FF0 (see the module doc). The caller has checked the life state (0 or 4).
pub fn lt_die(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    w.lt_flag_set(id, World::LT_RESCHEDULE); // +0x17A = 1 (unsaved, world/lt_flags.rs)
    let Some(dp) = r.load(w, id) else { return };
    let in_car = super::messages::busy_in_car(&dp);
    if let Some(&k) = r.markers.at_68.get(&id) {
        r.markers.slot_remove(w, r.stubs, k, id);
    }
    let car = link_obj(w, id, "+0x154");
    if let Some(c) = car {
        crate::car_riders::remove_passenger(w, c, id);
    }
    let squad = w.obj(id).child_list("hoods").to_vec();
    let lives: Vec<u8> = squad.iter().map(|&m| life(w, m)).collect();
    match super::gangster_die::successor(&lives) {
        super::gangster_die::Succession::None => {
            if let (true, Some(c)) = (in_car, car) {
                super::officer_die::park_car(w, r, c);
            }
            for m in squad {
                super::gangster_die::move_child(w, m, id, "hoods_a");
            }
            if let Some(&k) = r.markers.at_68.get(&id) {
                if b150(w, id) & 0xC == 0 {
                    r.markers.list[k].done = true;
                }
            }
        }
        super::gangster_die::Succession::Member(i) => {
            let mut m = squad[i];
            if let Some(c) = w.obj_mut(id).children.iter_mut().find(|c| c.field == "hoods") {
                c.ids.retain(|&x| x != m);
            }
            if class_of(w, m) == 0x1D {
                let old = m;
                match super::gangster_die::promote(w, r, m) {
                    Some(n) => m = n,
                    None => return,
                }
                if in_car {
                    // Entity_unlink_from_map 0x712810 on the new gangster and the old hood (0x49744A / 0x497452)
                    w.unlink_from_map(m);
                    w.unlink_from_map(old);
                }
            }
            super::gangster_die::take_over(w, r, &dp, m, car, Some(id), false);
        }
    }
    set_link(w, id, "+0x154", None);
    // the body
    // run 73 f: his route steps and goal links as the store left them (live table): both are copied
    w.objects.flush_obj(id);
    if let Some(mut c) = w.obj(id).data.civilian().cloned() {
        // Actor_copy 0x5A18C0 keeps his life state bits (0 or 4 here); class 0x10
        c.base.base.base.kind = 0x10;
        c.base.base.game_id = w.new_game_id();
        super::people::actor_copy_bits_24(&mut c.base.base.bits_24.0);
        c.bits_64 = body_flags(&c.bits_64);
        // Actor_copy 0x5A18C0 also copies the seen list +0x2C (with its count, +0x28 bits 5-6) and the pending
        // person +0x48 (run 40 a, emulator: the body of lieutenant 0x12D5 at sadasd.01 tick 8728 has +0x28 = 0x4C
        // and the seen list 0x13A1, 0x13A1 as he had)
        let route: Vec<_> =
            w.obj(id).links.iter().filter(|l| l.field.starts_with("route.") || l.field == "+0x2C" || l.field == "+0x48").cloned().collect();
        // 0x4A4610: the order with its goals copied into a new object (one order id; run 26 D emulator golden)
        if c.base.route.is_some() {
            let _ = super::people::new_order(r.next_order_id);
        }
        let body = w.add_object(Class::Civilian, ObjData::Civilian(Box::new(c)), None);
        w.obj_mut(body).links.extend(route);
        w.reindex();
        w.unlink_from_map(id);
        if let Some(cv) = w.obj_mut(id).data.civilian_mut() {
            cv.base.base.bits_24b = 2;
        }
        // Entity_copy 0x7128B0: vtable +4 set_pos (Civilian_set_pos) puts the body on its tile
        w.sync_tile(body);
        if let Some(mut bp) = r.load(w, body) {
            super::hood_goals::person_die(&mut bp, w, r);
            r.store(w, &bp);
        }
        w.list_add_unique(GameList::Residents, body);
    }
    let Some(dp) = r.load(w, id) else { return };
    let gid = w.obj(id).data.game_id().unwrap_or(0);
    super::death_report::report_dead(w, id, gid, dp.body.f_84, dp.body.pos.x, dp.body.pos.y);
    crate::message_log::dead(w, id, dp.body.f_84, dp.body.pos);
    lose_own_weapon(w, id);
}

/// The body's `+0x64` (step 6): the constructor's `0x80018` with bits 0 and 13-16 taken from the lieutenant (0x5DC840);
/// the others (e.g. bit 1, set while he walked on a 0x36 / 0x25 / 0x26 street tile) are not copied.
fn body_flags(lieutenant: &[u8; 12]) -> [u8; 12] {
    let v = super::people::flags64_from_saved(lieutenant);
    super::people::flags64_to_saved(0x80018 | (v & 0x1E001))
}

/// Step 8: the weapon out of his own stock and the gang's.
fn lose_own_weapon(w: &mut World, id: ObjId) {
    let gang = link_obj(w, id, "+0x74");
    let ObjData::T1F(t) = &w.obj(id).data else { return };
    let mut wp = t.base.base.weapon;
    let mut ls = [t.f_184 as i32, t.f_188 as i32, t.f_18c as i32, t.f_190 as i32, t.f_194 as i32];
    let mut gs = gang.and_then(|g| match &w.obj(g).data {
        ObjData::Gang(d) => Some([d.stock_weapon10 as i32, d.stock_weapon9 as i32, d.stock_weapon2 as i32, d.stock_weapon1 as i32, d.stock_weapon3 as i32]),
        _ => None,
    });
    crate::combat::lose_weapon(&mut wp, Some(&mut ls), gs.as_mut());
    if let ObjData::T1F(t) = &mut w.obj_mut(id).data {
        (t.f_184, t.f_188, t.f_18c, t.f_190, t.f_194) = (ls[0] as u32, ls[1] as u32, ls[2] as u32, ls[3] as u32, ls[4] as u32);
        t.base.base.weapon = wp;
    }
    if let (Some(g), Some(s)) = (gang, gs) {
        if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
            (d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3) =
                (s[0] as u32, s[1] as u32, s[2] as u32, s[3] as u32, s[4] as u32);
        }
    }
}

/// `Accountant_die` 0x4C0150 / `Lawyer_die` 0x75EF50 (see the module doc), life state checked here.
pub fn staff_die(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    if let ObjData::T1B(t) = &mut w.obj_mut(id).data {
        t.items.clear();
        w.obj_mut(id).links.retain(|l| l.field != "items");
    }
    if !matches!(life(w, id), 0 | 4) {
        return;
    }
    if let Some(car) = w.obj(id).child_list("vehicle").first().copied() {
        crate::car_riders::remove_passenger(w, car, id);
        match link_obj(w, id, "+0x74") {
            Some(g) => crate::actions::attach(w, car, g, "vehicles"),
            None => {
                // the field = 0: the car is no longer his (still on the map, as the original's)
                if let Some(c) = w.obj_mut(id).children.iter_mut().find(|c| c.field == "vehicle") {
                    c.ids.retain(|&x| x != car);
                }
                w.obj_mut(car).owner = None;
            }
        }
    }
    // HoodBase_die: +0xA4 = 0, Person_die
    set_link(w, id, "+0xA4", None);
    if let Some(mut p) = r.load(w, id) {
        super::hood_goals::person_die(&mut p, w, r);
        r.store(w, &p);
    }
}

/// The hood-type branch (classes 0x1A..0x1F, `Person_is_hood_class` 0x712D30) of the die goal of
/// `Civilian_behave` 0x5D2740 (0x5D3DC6..0x5D3E30), when the body has slid down: his gang's (`+0x74`) accountant
/// `+0x488` / lawyer `+0x48C` = 0 when it is he (the boss's `t1a` / `t1b` child), `LastWeekReport_dead`
/// 0x438480, `OrderList_clear` on his queue `+0x88`, `+0x74` = `+0x78` = 0, "DEAD!" unless gang 0xF (`+0x84`).
pub fn civilian_die_hood(p: &super::people::Person, w: &mut World) {
    let id = p.id;
    if let Some(g) = link_obj(w, id, "+0x74") {
        for f in ["t1a", "t1b"] {
            if w.obj(g).child_list(f).first() == Some(&id) {
                if let Some(c) = w.obj_mut(g).children.iter_mut().find(|c| c.field == f) {
                    c.ids.retain(|&x| x != id);
                }
                w.obj_mut(id).owner = None;
            }
        }
    }
    let gid = w.obj(id).data.game_id().unwrap_or(0);
    super::death_report::report_dead(w, id, gid, p.body.f_84, p.body.pos.x, p.body.pos.y);
    super::order_steps4::clear_queue_88(w, id);
    set_link(w, id, "+0x74", None);
    set_link(w, id, "+0x78", None);
    crate::message_log::dead(w, id, p.body.f_84, p.body.pos);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_takes_only_bits_0_and_13_to_16_of_the_lieutenants_flags() {
        let walking = super::super::people::flags64_to_saved(0x80018 | 0x2 | 0x1 | 0x4000 | 0x100 | 0x20_0000);
        let b = super::super::people::flags64_from_saved(&body_flags(&walking));
        assert_eq!(b, 0x80018 | 0x1 | 0x4000);
    }
}
