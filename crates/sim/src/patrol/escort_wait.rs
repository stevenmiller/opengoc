// SPDX-License-Identifier: GPL-3.0-or-later
//! Phase 0 of the escort (`Detective_escort_step` 0x746950) after the police car was made / sent: the escorter
//! boards (`List_add_unique` 0x4A1390 on the car's passengers `+0x28`, cursor 0x4361D0) and he and every squad
//! member get a wait spot from the escorter's marker (his `+0x68`, the arrest marker at the hood): `Spot_next`
//! 0x60BAB0 ([`crate::spot::next_spot`]; the members draw from the same iterator, after him, in list order), put in
//! the order's target (`+0x14`), the order planned as a walk (type 0, run bit cleared; the escorter's type is
//! restored, the members keep 0) and the goal started. Helper carpass.

use crate::behaviour::Pos;
use crate::patrol::officer;
use crate::patrol::squad::{members, set_flags, set_target};
use crate::tick::people::{self, Person, PeopleRun};
use crate::world::{ObjId, World};

/// Gives `p`'s order the next spot of `spot` and plans the walk (the goals go in front of the existing ones). The
/// detective's 0x746950 clears the run bit 0x10 of his and his members' orders; the FBI leader's 0x583DC0 sets it
/// (`fbi`: they run to the spots; decompile, run 30 E).
fn plan_to_spot(p: &mut Person, w: &mut World, r: &mut PeopleRun, spot: Pos, fbi: bool) -> Option<u8> {
    let o = p.order.as_mut()?;
    let old_type = o.f_10;
    o.f_10 = 0;
    set_target(p, spot);
    set_flags(p, |f| if fbi { f | 0x10 } else { f & !0x10 });
    let f = p.order.as_ref().map_or(0, people::order_flags);
    let from = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, spot, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
    Some(old_type)
}

/// The boarding and the wait spots. `car` = the escorter's car (made or sent by `escort_car`).
pub fn board_and_wait(p: &mut Person, w: &mut World, r: &mut PeopleRun, car: Option<ObjId>) {
    if let Some(car) = car {
        crate::car_riders::add_passenger(w, car, p.id);
    }
    let Some(mi) = r.markers.at_68.get(&p.id).copied() else {
        r.stubs.hit("escort wait spot: no arrest marker at +0x68 (the original reads a null marker)");
        return;
    };
    let mut spot = r.markers.list[mi].spot;
    let s0 = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
    let fbi = p.body.class == 0x14;
    if let Some(t) = plan_to_spot(p, w, r, s0, fbi) {
        if let Some(o) = p.order.as_mut() {
            o.f_10 = t;
        }
    }
    if p.body.class == 9 && !fbi {
        r.stubs.hit("escort phase 0: class 9 animation 0x48A750(9, 0x32)");
    }
    for m in members(w, p.id) {
        let Some(mut mp) = Person::load(w, m) else { continue };
        let s = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
        if plan_to_spot(&mut mp, w, r, s, fbi).is_none() {
            continue;
        }
        officer::start_goal(&mut mp, w, r);
        mp.store(w);
    }
    r.markers.list[mi].spot = spot;
    officer::start_goal(p, w, r);
}
