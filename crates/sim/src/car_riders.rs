// SPDX-License-Identifier: GPL-3.0-or-later
//! The passengers of a car / truck (list `+0x28`, helper carpass): add `List_add_unique` 0x4A1390, remove (the
//! inlined list removal of the people's message handlers), and who gets out when the car stops on a kind-2
//! way-point (`Vehicle_move` 0x6121F0: owned vehicle, `+0x60` bit 6 clear: slot `+0x5C(0, 6)` of every passenger
//! of the classes 0x12, 0x14, 0x1A-0x1C, 0x1E, 0x1F).
//!
//! In the world a passenger is a link `+0x28` of the car (`at = [0, position in the list, 0]`). The list's
//! cursor `+0x30` / advance flag `+0x44` and the free-node pool `+0x38..+0x40` are not kept (the writer does not
//! save them). Run 49 d5: the cursor is only used by the `List_first` / `List_next` walkers inside one call; the
//! arrival walk of `Vehicle_move` does not use it (it follows `node[1]`, see [`deliver_out`]), and the removal only
//! moves the cursor off a removed node, so nothing depends on it across ticks.

use crate::behaviour::Pos;
use crate::world::{Link, ObjId, Ref, World};

/// The passengers in list order.
pub fn passengers(w: &World, car: ObjId) -> Vec<ObjId> {
    let mut v: Vec<(u32, ObjId)> =
        w.obj(car).links.iter().filter(|l| l.field == "+0x28").filter_map(|l| Some((l.at[1], l.target.obj()?))).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// `List_add_unique` 0x4A1390 on the car's list: appended at the tail unless already in. Returns whether added.
pub fn add_passenger(w: &mut World, car: ObjId, who: ObjId) -> bool {
    if passengers(w, car).contains(&who) {
        return false;
    }
    let n = w.obj(car).links.iter().filter(|l| l.field == "+0x28").count() as u32;
    w.obj_mut(car).links.push(Link { field: "+0x28", at: [0, n, 0], target: Ref::To(who) });
    true
}

/// Takes `who` out of the car's list (the later passengers move up). Returns whether he was in.
pub fn remove_passenger(w: &mut World, car: ObjId, who: ObjId) -> bool {
    let was = passengers(w, car).contains(&who);
    let o = w.obj_mut(car);
    let mut left: Vec<Link> = o.links.iter().filter(|l| l.field == "+0x28" && l.target.obj() != Some(who)).cloned().collect();
    left.sort_by_key(|l| l.at[1]);
    for (k, l) in left.iter_mut().enumerate() {
        l.at[1] = k as u32;
    }
    o.links.retain(|l| l.field != "+0x28");
    o.links.extend(left);
    was
}

/// Whether the class gets the "arrived" message 6 when its car stops (`Vehicle_move` case 2).
pub fn gets_out(class: u8) -> bool {
    matches!(class, 0x12 | 0x14 | 0x1A | 0x1B | 0x1C | 0x1E | 0x1F)
}

/// The passengers of `car` that the stop lets out, in list order.
pub fn getting_out(w: &World, car: ObjId) -> Vec<ObjId> {
    passengers(w, car)
        .into_iter()
        .filter(|&p| crate::patrol::officer::view(w, p).is_some_and(|v| gets_out(v.class)))
        .collect()
}

static FIX_GX7: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--fix-bug GX7` (BUGS.md GX7, run 35 L): a car that only waits on a tile and drives on to its stop `+0x12C` sends
/// no arrival, so an F.B.I. arrest team is not let out of its new truck at the headquarters (the first stop step of
/// `Vehicle_go_to`'s way-point takes the tile the truck was placed on, which is not taken). See [`stays_on_board`]. A process flag (the game sets it from
/// `--fix-bug`); default off = the original.
pub fn set_fix_gx7(on: bool) {
    FIX_GX7.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// See [`set_fix_gx7`].
pub fn fix_gx7() -> bool {
    FIX_GX7.load(std::sync::atomic::Ordering::Relaxed)
}

/// With [`fix_gx7`]: whether the passengers stay in a car that takes the tile `at`: it drives on from here
/// (way-point `+8` == 1) and its stop `+0x12C` is elsewhere. A car that stays for good lets them out even beside its
/// stop, as in the original: it does not move again, so there is no later arrival.
pub fn stays_on_board(fix: bool, drives_on: bool, at: Pos, stop: Pos) -> bool {
    fix && drives_on && (at.x, at.y) != (stop.x, stop.y)
}

/// Sends code 6 (sender 0: "the car arrived") to the passengers of every car that stopped this tick
/// (`Vehicle_move` case 2 → slot `+0x5C(0, 6)`). The handlers are the people's own ([`crate::tick::messages`]);
/// officers' handler 6 is still a stub there (a message without a sender is counted as one).
pub fn deliver_out(w: &mut World, st: &mut crate::tick::TickState) {
    let cars = std::mem::take(&mut w.riders_out);
    if cars.is_empty() {
        return;
    }
    let crate::tick::TickState { map, anims, actions, sin, stubs, next_order_id, opts, unsaved, markers, vehicle_anims, .. } = st;
    let d = crate::tick::people::TickData { map, anims, actions, sin, vehicle_anims };
    let mut r = crate::tick::people::PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
    for car in cars {
        let mut cur = passengers(w, car).first().copied();
        while let Some(p) = cur {
            if crate::patrol::officer::view(w, p).is_some_and(|v| gets_out(v.class)) {
                crate::tick::messages::send(w, &mut r, p, None, 6);
            }
            cur = next_after(w, car, p);
        }
    }
}

/// The walk step of `Vehicle_move` case 2 (0x6121F0): the next node is read from the current node *after* its
/// handler ran (`node[1]`, not the list cursor). A handler that took its own passenger out (the inlined list
/// removal puts the node in the free pool with `node[1]` = 0) therefore ends the walk: the later passengers get
/// code 6 on a later stop tick. Run 49 d5 (decompile of 0x6121F0 and the removal in 0x745E70); was a snapshot of
/// all passengers.
pub fn next_after(w: &World, car: ObjId, p: ObjId) -> Option<ObjId> {
    let now = passengers(w, car);
    let i = now.iter().position(|&q| q == p)?;
    now.get(i + 1).copied()
}
