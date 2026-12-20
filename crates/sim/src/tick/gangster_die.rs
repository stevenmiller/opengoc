// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gangster_die` 0x4C7700 (slot `+0x30` of class 0x1C; helper "run10_die", docs/systems/gangster_die.md): the
//! gangster's own part before the common hood death (`Hood_die` 0x6F84B0, [`super::hood_goals::die`]). Only in
//! life state 0 or 4 (checked by the caller).
//!
//! 1. `in_car` = slot `+0xA4` (`Person_in_car`, [`super::messages::busy_in_car`]), taken first.
//! 2. The arrest marker `+0x68`: slot `+4` (he leaves its list; [`super::arrest_marker::Markers::slot_remove`]).
//! 3. `+0x150` bit 0 (running a business): the building on his tile `+0x3E/+0x3F` (kind 1..11) whose runner
//!    (slot `+0xA8`) is he gets slot `+0xAC(gang)` (a counted stub: the building's runner part); bit 0 cleared.
//! 4. His car `+0x154`: he leaves its passenger list `+0x28`.
//! 5. The first member of his squad `+0x114` in life state 0 is the successor.
//!    - None: in a car → car slot `+0x40` (`Vehicle_park` 0x615730, [`super::officer_die::park_car`]); with a
//!      lieutenant `+0xC0` every member leaves the squad into the lieutenant's `+0x1A0` (`hoods_a`), or, when in
//!      gang 0xF, the game's graveyard list `+0x1C4` (`World::lists.graveyard`, run 23);
//!      then, with life state 2 for the call, slot `+0x160` 0x4C7DE0 ([`report_orders`]: every order is reported
//!      with result 4); the marker (if `+0x150 & 0xC` = 0) is marked done (`ArrestMarker_set_done`).
//!    - Some(m): `m` leaves the squad; a plain hood (0x1D) becomes a gangster (new 0x1C object: hood part copied
//!      0x6F8A70, `+0xBC` = 0, attitudes slot `+0x9C`, an empty order (type 0, x = -1) dropped; the old hood is
//!      retired, vt `+8`; run 17: was a class change in place); in a car both are taken
//!      off the map (0x712810 ×2, counted stub). He gets the car (`+0x154`, passenger list 0x4A1390), the
//!      order (Order_copy of the head when he has one, else a copy with the goals 0x568CF0), the order queue
//!      `+0x88` (0x569660; the hood-base `routes_88`), the message stack `+0x158` (0x514990), the rest of the squad (`+0xBC` = him), the
//!      marker `+0x68` (bits 2-3 of `+0x150` copied; with the dead one in life state 2 for the calls: slot `+8`,
//!      and slot `+0xC` when the bits are 0xC, i.e. he had come back to a street marker; then the dead one's bits
//!      cleared and his life state 0) and joins the lieutenant's gangsters `+0x1C0` (0x45C970).
//! 6. `+0x154` = 0, then `Hood_die`.

use super::people::{self, PeopleRun, Person};
use crate::patrol::officer::{link_obj, set_link};
use crate::world::{ChildList, Class, ObjData, ObjId, World};
use formats::save::objects::person::{RouteHead, Type1C};
use formats::save::report::{Entry, EntryData, ReportObject, Rec6};

fn life(w: &World, id: ObjId) -> Option<u8> {
    w.obj(id).data.civilian().map(|c| c.base.base.bits_24b)
}

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn b150(d: &mut ObjData) -> Option<&mut u8> {
    match d {
        ObjData::T1C(t) => Some(&mut t.b_0),
        ObjData::T1F(t) => Some(&mut t.base.b_0),
        _ => None,
    }
}

fn get_b150(w: &mut World, id: ObjId) -> u8 {
    b150(&mut w.obj_mut(id).data).map_or(0, |b| *b)
}

fn set_b150(w: &mut World, id: ObjId, v: u8) {
    if let Some(b) = b150(&mut w.obj_mut(id).data) {
        *b = v;
    }
}

/// Moves `o` from its owner's child list to the end of `owner`'s `field` (a plain list move: the game lists are
/// not touched, as the original's List_remove / List_add_unique).
pub(crate) fn move_child(w: &mut World, o: ObjId, owner: ObjId, field: &'static str) {
    if let Some((old, f)) = w.obj(o).owner {
        if let Some(c) = w.obj_mut(old).children.iter_mut().find(|c| c.field == f) {
            c.ids.retain(|&x| x != o);
        }
    }
    let ob = w.obj_mut(owner);
    match ob.children.iter_mut().find(|c| c.field == field) {
        Some(c) => {
            if !c.ids.contains(&o) {
                c.ids.push(o);
            }
        }
        None => ob.children.push(ChildList { field, ids: vec![o] }),
    }
    w.obj_mut(o).owner = Some((owner, field));
    // run 36 A2: the id lookup walks these lists, so the index is out of date now. A promoted hood's new gangster
    // (`promote` reindexes before he joins the lieutenant's +0x1C0) was not found by his id: the squad fight's
    // sweep (0x665A90) followed the replaced hood to an older retired copy and ended the fight (busy sds.02 tick
    // 5096: the original fought on with the new gangster 0x13B8)
    w.mark_index_stale();
}

/// The building on his tile `+0x3E` / `+0x3F` (slot `+0x20` kind 1..11) whose controller (slot `+0xA8`) is he
/// gets slot `+0xAC(+0x74)` = `Tile_set_controller` 0x525710 with his gang. A linked part tile
/// (slots forwarded to its anchor) would be read as itself here; not reached:
/// run 49 a5 scan of 489 saves (4 shipped + 485 kept `.sav`): no gangster / lieutenant has a linked part at
/// `+0x3E` / `+0x3F` (business runners: kind 2 / 3 / 6 / 9 tiles, kind 3 / 9 always the anchor).
fn stop_business(w: &mut World, map: &crate::map::Map, id: ObjId) {
    let Some(a) = w.obj(id).data.civilian().map(|c| &c.base.base) else { return };
    let (x, y) = (i16::from(a.f_3e), i16::from(a.f_3f));
    let Some((bi, k)) = super::building_attack::save_tile(w, x, y) else { return };
    let kind = w.game.city.blocks[bi].tiles[k].kind as i8;
    if !(1..12).contains(&kind) {
        return;
    }
    let ctrl = w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
    if ctrl != Some(id) {
        return;
    }
    let gang = link_obj(w, id, "+0x74");
    // the released controller goes home with his virtual +4 (person_set_pos: street kind, sub-tile bytes, tile lists),
    // as the arrest business branch verified in run 29 (`set_controller_on`, run 30 E)
    crate::tile_controller::set_controller_on(w, Some(map), bi, k, gang);
}

/// Which way the dead gangster's squad goes (the decision of 0x4C7700, for tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Succession {
    /// No living member (life state 0).
    None,
    /// The member at this index of the squad.
    Member(usize),
}

/// The successor: the first squad member in life state 0 (`+0x24 & 0x38000000` = 0).
pub fn successor(lives: &[u8]) -> Succession {
    lives.iter().position(|&l| l == 0).map_or(Succession::None, Succession::Member)
}

/// `Gangster_die` 0x4C7700 up to `Hood_die` (see the module doc). The caller has checked the life state.
pub fn gangster_die(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(dp) = r.load(w, id) else { return };
    let in_car = super::messages::busy_in_car(&dp);
    // 2. the marker: slot +4
    if let Some(&k) = r.markers.at_68.get(&id) {
        r.markers.slot_remove(w, r.stubs, k, id);
    }
    // 3. the business he runs
    let f150 = get_b150(w, id);
    if f150 & 1 != 0 {
        stop_business(w, r.d.map, id);
        set_b150(w, id, f150 & !1);
    }
    // 4. the car's passengers
    let car = link_obj(w, id, "+0x154");
    if let Some(c) = car {
        crate::car_riders::remove_passenger(w, c, id);
    }
    let squad = w.obj(id).child_list("hoods").to_vec();
    let lives: Vec<u8> = squad.iter().map(|&m| life(w, m).unwrap_or(0xFF)).collect();
    match successor(&lives) {
        Succession::None => {
            if let (true, Some(c)) = (in_car, car) {
                super::officer_die::park_car(w, r, c);
            }
            if let Some(lt) = link_obj(w, id, "+0xC0") {
                for m in squad {
                    let g = r.load(w, m).map_or(0, |q| q.body.f_84) & 0x1F;
                    if g == 0xF {
                        // List_remove from the squad, List_add_unique2 on the graveyard game +0x1C4 (run 23)
                        if let Some(c) = w.obj_mut(id).children.iter_mut().find(|c| c.field == "hoods") {
                            c.ids.retain(|&x| x != m);
                        }
                        w.obj_mut(m).owner = None;
                        w.list_add_unique(crate::world::GameList::Graveyard, m);
                    } else {
                        move_child(w, m, lt, "hoods_a");
                    }
                }
            }
            report_orders(w, r, &dp, 4);
            if let Some(&k) = r.markers.at_68.get(&id) {
                if get_b150(w, id) & 0xC == 0 {
                    // ArrestMarker_set_done 0x521E00
                    r.markers.list[k].done = true;
                }
            }
        }
        Succession::Member(i) => {
            let m = squad[i];
            if let Some(c) = w.obj_mut(id).children.iter_mut().find(|c| c.field == "hoods") {
                c.ids.retain(|&x| x != m);
            }
            let mut m = m;
            if class_of(w, m) == 0x1D {
                let old = m;
                match promote(w, r, m) {
                    Some(n) => m = n,
                    None => return,
                }
                if in_car {
                    // 0x4C7A49..0x4C7A5B: `Entity_unlink_from_map` 0x712810 on the new gangster, then on the old
                    // hood (run 52 a: busy week variant 0 tick 22016, hood 0x150C promoted in a car; the new
                    // gangster stays off the tile list, so a look-around sees him only as the car's passenger)
                    w.unlink_from_map(m);
                    w.unlink_from_map(old);
                }
            }
            let lt = link_obj(w, id, "+0xC0");
            take_over(w, r, &dp, m, car, lt, true);
        }
    }
    set_link(w, id, "+0x154", None);
}

/// 0x4C79A7..0x4C7A6E: a plain hood (0x1D) becomes a gangster as a **new object** (`Hood1C_ctor` 0x160 bytes +
/// `Hood_copy_from` 0x6F8A70: hood part, game id, gang `+0x74`, old gang `+0x78`, `+0xC0` copied), class 0x1C,
/// `+0xBC` = 0, attitudes (slot `+0x9C`); the old hood's vtable `+8` ([`crate::actions::retire`]: life state 3,
/// game list `+0x24`, out of its owner's list). The new one's order `+0x54` is freed in both branches (an empty
/// one before the retire, any other after it), so he starts without a route and `take_over` gives him the copy
/// with the goals (0x568CF0). Lists that still hold the old hood keep the retired copy (until the weekly fix),
/// not the gangster: a promotion in place left a 0x1C in the gang pool `+0x13C` (run 17, sds.02 week 10).
/// Returns the new gangster.
pub(crate) fn promote(w: &mut World, r: &mut PeopleRun, m: ObjId) -> Option<ObjId> {
    let ObjData::Hood(hood) = &w.obj(m).data else {
        r.stubs.hit("Gangster_die: successor of an unexpected class");
        return None;
    };
    let mut hood = (**hood).clone();
    hood.base.base.base.base.base.kind = 0x1C;
    // Hood_copy_from copies his order into a new object (one order id; run 26 D emulator golden), freed below
    if hood.base.base.base.route.is_some() {
        let _ = people::new_order(r.next_order_id);
    }
    hood.base.base.base.route = None;
    // HoodBase_copy (0x461300) copies the queued orders too; each copy constructs an order.
    count_promoted_queue_orders(r.next_order_id, hood.base.routes.len());
    let t = Type1C {
        garage: formats::save::objects::vehicle::Garage { f_4: 0, cars: vec![], trucks: vec![] },
        base: hood,
        f_134: 0,
        f_138: 0,
        f_13c: 0,
        hoods: vec![],
        routes: vec![],
        b_0: 0,
    };
    let links = crate::actions::copied_links(w, m, &["+0x74", "+0x78", "+0xC0"]);
    crate::actions::detach(w, m);
    // vtable +8: he also leaves the people list of his marker +0x68 (run 26 D emulator golden k_g1)
    crate::street_order::retire(w, r, m);
    let new = w.add_object(Class::T1C, ObjData::T1C(Box::new(t)), None);
    crate::actions::copy_flags64(w, new);
    w.obj_mut(new).links.extend(links);
    for f in ["hoods", "cars", "trucks"] {
        w.obj_mut(new).children.push(ChildList { field: f, ids: Vec::new() });
    }
    w.reindex();
    crate::actions::refresh_attitudes(w, new);
    w.sync_tile(new);
    Some(new)
}

fn count_promoted_queue_orders(next_order_id: &mut i16, count: usize) {
    for _ in 0..count {
        let _ = people::new_order(next_order_id);
    }
}

/// 0x4C7A75..0x4C7C86: the successor `m` takes the dead one's car, order, queue, messages, squad, marker and
/// place in the lieutenant's gangsters (`lt`: the dead one's `+0xC0`; the dying lieutenant 0x496FF0 passes himself).
/// `dead_for_marker`: `Gangster_die` puts the dead one in life state 2 for the marker calls (0x4C7C2F; then 0, as
/// `+0x24 & 0xC7FFFFFF`), so a street marker forgets him as its leader; 0x496FF0 does not.
pub(crate) fn take_over(w: &mut World, r: &mut PeopleRun, dp: &Person, m: ObjId, car: Option<ObjId>, lt: Option<ObjId>, dead_for_marker: bool) {
    let d = dp.id;
    if let Some(c) = car {
        set_link(w, m, "+0x154", Some(c));
        crate::car_riders::add_passenger(w, c, m);
    }
    // the order: Order_copy of the head, then (0x4C7AC8, decompile run 50 a) the order's `+0x50` ("goals planned",
    // `Markers::order_planned`) copied from the dead one's order when he has one, else a copy with the goals
    // (0x568CF0) into a new order object (`+0x50` = 0 from `Order_ctor` 0x568670, not touched by the copy)
    if let Some(mut mp) = r.load(w, m) {
        if let Some(o) = &dp.order {
            if mp.order.is_some() {
                mp.order = Some(o.clone());
                let on = r.markers.planned(d, o);
                r.markers.set_planned(m, o, on);
                r.stubs.hit("Gangster_die: Order_copy keeps the successor's goals");
            } else {
                // 0x568CF0: a new order object (one order id; the old id copied over it)
                let _ = people::new_order(r.next_order_id);
                r.markers.set_planned(m, o, false);
                mp.order = Some(o.clone());
                // Goal_copy 0x5617B0 per goal: only the kind's own fields (a fire goal's counter starts at 0x30)
                mp.goals = dp.goals.iter().map(super::goals::Goal::order_copy).collect();
            }
            // run 73 f: the dead one's goal links as the store left them (live table)
            w.objects.flush_obj(d);
            let copied: Vec<_> = w.obj(d).links.iter().filter(|l| l.field.starts_with("route.")).cloned().collect();
            let ob = w.obj_mut(m);
            ob.links.retain(|l| !l.field.starts_with("route."));
            ob.links.extend(copied);
        }
        r.store(w, &mp);
    }
    // the queue +0x88 (0x4C8450 -> OrderQueue_copy 0x569660 on +0x88: replaced by copies; the hood-base queue
    // `routes_88`, not the 0x1C list +0x140 `routes_140`, run 23)
    let routes = w.obj(d).data.hood_base().map(|h| h.routes.clone());
    // a new order object per queued order (one order id each, as the marker's OrderQueue_copy thunk 0x407BE4)
    for _ in 0..routes.as_ref().map_or(0, Vec::len) {
        let _ = people::new_order(r.next_order_id);
    }
    if let (Some(rs), Some(h)) = (routes, people::hood_base_mut(&mut w.obj_mut(m).data)) {
        h.routes = rs;
    }
    let ql: Vec<_> = w.obj(d).links.iter().filter(|l| l.field.starts_with("routes_88.")).cloned().collect();
    let ob = w.obj_mut(m);
    ob.links.retain(|l| !l.field.starts_with("routes_88."));
    ob.links.extend(ql);
    // the message stack +0x158 (PairList_copy 0x514990: replaced by a copy)
    match r.markers.gangster_msgs.get(&d).cloned() {
        Some(v) => {
            r.markers.gangster_msgs.insert(m, v);
        }
        None => {
            r.markers.gangster_msgs.remove(&m);
        }
    }
    // the rest of the squad
    for mm in w.obj(d).child_list("hoods").to_vec() {
        set_link(w, mm, "+0xBC", Some(m));
        move_child(w, mm, m, "hoods");
    }
    // the marker +0x68: bits 2-3 of +0x150 handed over, slot +8 with him and, when the dead one had come back to it
    // (bits 0xC), slot +0xC with him (0x5226D0 for a street marker, 0x521DF0 = nothing for the others)
    if let Some(k) = r.markers.at_68.remove(&d) {
        r.markers.at_68.insert(m, k);
        let fd = get_b150(w, d);
        let fm = get_b150(w, m);
        set_b150(w, m, (fm & !0xC) | (fd & 0xC));
        let set_life = |w: &mut World, v: u8| {
            if let Some(a) = w.obj_mut(d).data.actor_mut() {
                a.bits_24b = v;
            }
        };
        if dead_for_marker {
            set_life(w, 2);
        }
        r.markers.slot_add(w, r.stubs, k, m);
        if fd & 0xC == 0xC {
            super::arrest_marker::slot_return(w, r, k, m);
        }
        let fd = get_b150(w, d);
        set_b150(w, d, fd & !0xC);
        if dead_for_marker {
            set_life(w, 0);
        }
    }
    // the lieutenant's gangsters +0x1C0 (0x45C970). A gangster without a lieutenant (`+0xC0` = 0): the original
    // appends through the null pointer (a write near address 0x1C0; harmless in the emulator), so the successor is
    // in no list that `Game_object_by_id` 0x664E30 walks and his id answers the retired copy. Run 37 D2: here he
    // is left in no list (was: the dead one's owner list), emulator probe run 37 D (`pre 4c7700` on 12B3, then
    // 0x664E30(0x133A) = the old object) and the squad fight goldens `tests/run37_sqenter_real.rs`
    // (`sqenter_real_no_lieutenant`, the 12B3 cases of `sqenter_real_police`)
    match lt {
        Some(lt) => move_child(w, m, lt, "type1c"),
        None => {
            if let Some((o, f)) = w.obj(m).owner {
                if let Some(c) = w.obj_mut(o).children.iter_mut().find(|c| c.field == f) {
                    c.ids.retain(|&x| x != m);
                }
            }
            w.obj_mut(m).owner = None;
            w.mark_index_stale();
        }
    }
}

/// Slot `+0x160` 0x4C7DE0 of a gangster whose life state is not 0 (`result` 4): `Order_report_result`
/// 0x6D9CA0 for the current order and every queued order not of type 0x10. (The other results of 0x4C7DE0, for a
/// living gangster, are not ported.)
pub fn report_orders(w: &mut World, r: &mut PeopleRun, p: &Person, result: u32) {
    if let Some(o) = &p.order {
        report_result(w, r, o, result, p);
    }
    // the queue `+0x88` (`OrderQueue_first` 0x5691E0 on `EDI + 0x88`, disassembly 0x4C8396; run 35 K: was the
    // gangster's list `+0x140`, which dropped the queued orders' reports of 0x17EC / 0x15BC / 0x13A2 on the second
    // played week of sadasd.01)
    let queued: Vec<RouteHead> =
        w.obj(p.id).data.hood_base().map_or_else(Vec::new, |h| h.routes.iter().map(|x| x.head.clone()).collect());
    for h in queued.iter().filter(|h| h.f_10 != 0x10) {
        report_result(w, r, h, result, p);
    }
}

/// The report's copy of an order (`ReportObject_ctor` 0x566900 + `Order_copy`: the order at `+4` of the route
/// object, so each report offset is the order's − 4), flag bit 0 set.
pub fn report_object(o: &RouteHead) -> ReportObject {
    let mut h = o.clone();
    let f = people::order_flags(&h) | 1;
    people::set_order_flags(&mut h, f);
    let pair = |g: &formats::save::objects::BitGrid| formats::save::names_used::PairBitmap { firsts: g.w, lasts: g.h, bytes: g.data.to_vec() };
    let rec = |p: &formats::save::objects::Pos| Rec6 { a: p.x as u16, b: p.y as u16, c: p.f_4, d: p.f_5 };
    ReportObject {
        flags: h.bits_0c,
        w_0: h.f_04 as u16,
        w_2: h.f_06 as u16,
        global_79d59c: h.g_79d59c as u16,
        w_4: h.f_08 as u16,
        b_c: h.f_10,
        b_d: h.f_11,
        v_1c: h.f_20.0,
        b_20: h.f_24,
        b_45: h.f_49,
        b_44: h.f_48,
        // `Order_copy` 0x567220 copies the source's +0xE (= the route's +0x12) as is; the crime.txt risk (game
        // +0x1708 + type·0x20, +1 with flag bit 2) is written afterwards by 0x6D9CA0's new entry only (see
        // `report_result`; run 48 a, decompile)
        b_e: h.f_12,
        bitmaps: [pair(&h.grid_28), pair(&h.grid_38)],
        rec_10: rec(&h.pos_14),
        rec_46: rec(&h.pos_4a),
    }
}

/// `Order_report_result` 0x6D9CA0(order, result, person, 0): only orders with flag bit 5 (0x20): the last-week
/// report 0x437DC0 and the gang's part 0x6DE6D0.
///
/// 0x437DC0 (person in a gang, `+0x74`): an entry of kind 0 / 7 for the same order id (`+0`) already there →
/// its result is updated (old 1 → new; old 0 → 0 when new is 1, else new; other results kept) when the first
/// grids have the same non-zero width, the grids are OR-ed and `+0xD` summed ([`grid_or`]), and no entry is added; else a new entry {game id, kind 0 (7 when the person is not of the player's gang g_game
/// `+0x505`), the order copy, result, no list, his position bytes `+4` / `+6`} is appended.
/// 0x6DE6D0 does nothing for the order types other than 0x12, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C (0x12 with a list:
/// `tick::order_report`; the others: stub).
pub fn report_result(w: &mut World, r: &mut PeopleRun, o: &RouteHead, result: u32, p: &Person) {
    // run 30 L: the entry's order serial goes to the tick's counter (see [`report_serial_to_tick`])
    let mut items = Vec::new();
    report_serial_to_tick(w, r.next_order_id, |w| report_result_items(w, r.stubs, o, result, p, &mut items));
}

/// Run 30 L: runs `f` (which may make last-week report entries, each taking one order serial from
/// `World::order_serial`) inside a tick: the serials it took go to the tick's counter `next` (global 0x79D59C;
/// the World's copy is written from it at the end of the tick) and the World's copy stays as it was.
pub fn report_serial_to_tick<R>(w: &mut World, next: &mut i16, f: impl FnOnce(&mut World) -> R) -> R {
    let before = w.order_serial;
    let out = f(w);
    *next = next.wrapping_add(w.order_serial.wrapping_sub(before));
    w.order_serial = before;
    out
}

/// [`report_result`] with the list argument (`tick::order_report`): a new entry copies the scan items; for a repeated
/// order with matching grid widths, already-reported ids are removed from the scan list while new ids are appended.
pub fn report_result_items(w: &mut World, stubs: &mut people::Stubs, o: &RouteHead, result: u32, p: &Person, list: &mut Vec<[u8; 8]>) {
    if people::order_flags(o) & 0x20 == 0 {
        return;
    }
    if link_obj(w, p.id, "+0x74").is_some() {
        // run 30 L: 0x437DC0 first makes the entry's order object (`ReportObject_ctor(0, 1)`: one order serial,
        // global 0x79D59C), also when an entry is found and it is freed again (emulator: `run25_marker` case
        // lt_week, the lieutenant's meeting order with flag 0x20 reported by `Lieutenant_week`)
        w.order_serial = w.order_serial.wrapping_add(1);
        let id = o.f_04 as u16;
        let found = find_order_report(&mut w.game.report.entries, id);
        match found {
            Some(e) => {
                if let EntryData::WithList { object, v4, items, .. } = &mut e.data {
                    // the first grids' widths (`BitGrid_width` 0x412620): 0 or different -> nothing at all
                    let same = object.bitmaps[0].firsts != 0 && object.bitmaps[0].firsts == o.grid_28.w;
                    if same {
                        if *v4 != result {
                            if *v4 == 1 {
                                *v4 = result;
                            } else if *v4 == 0 {
                                *v4 = if result == 1 { 0 } else { result };
                            }
                        }
                        merge_report_items(items, list);
                        // `BitGrid_or` 0x4122E0 of the first grids (over the report grid's byte count); the
                        // second grids only when width and height (0x412630) match; then `+0xD` += the order's
                        grid_or(&mut object.bitmaps[0].bytes, &o.grid_28.data);
                        let g2 = &mut object.bitmaps[1];
                        if g2.firsts == o.grid_38.w && g2.lasts == o.grid_38.h {
                            grid_or(&mut g2.bytes, &o.grid_38.data);
                        }
                        object.b_d = object.b_d.wrapping_add(o.f_11);
                    }
                }
            }
            None => {
                let kind = if u32::from(w.values.g_505) != p.body.f_84 & 0x1F { 7 } else { 0 };
                let gid = w.obj(p.id).data.game_id().unwrap_or(0);
                // `+0xE` = crime.txt risk of the order type: public (game `+0x1708 + 0x20 type`), private with
                // flag bit 2 (`+0x1709`)
                let mut object = report_object(o);
                if let Some(c) = w.tables.crimes.get(usize::from(object.b_c)) {
                    object.b_e = if people::order_flags(o) & crate::plans::flag::PRIVATE == 0 { c.risk_public } else { c.risk_private };
                }
                // run 51 m: `Order_copy` 0x567220 copies the target `+0x1C` too (saved as the entry's reference;
                // emulator sds52: three lieutenants' squad gangsters' type-0x1A orders kept theirs)
                if let Some(t) = order_target(w, p, o) {
                    let k = w.game.report.entries.len() as u32;
                    w.game_links.push(crate::world::Link { field: "report.object", at: [k, 0, 0], target: crate::world::Ref::To(t) });
                }
                let (d, e) = report_person_xy(w, p);
                w.game.report.entries.push(Entry {
                    kind,
                    v0: gid,
                    data: EntryData::WithList { object, v4: result, items: list.to_vec(), d, e },
                });
            }
        }
    }
    // 0x12: only with a list (the extort report, `tick::order_report` runs that part); empty: nothing
    if matches!(o.f_10, 0x15 | 0x18 | 0x19 | 0x1A | 0x1B | 0x1C) {
        // run 35 M: the gang part 0x6DE6D0 of these types (was a counted stub)
        let target = order_target(w, p, o);
        super::order_report::gang_part_tile_target(w, o, result, p, target);
    }
    let _ = stubs;
}

/// `LastWeekReport_add_order_result` reads the actor's `+4/+6` from the live object. Order finishing can update that
/// position in `World` after the `Person` snapshot was loaded, so do not use the stale `p.body.pos` there.
fn report_person_xy(w: &World, p: &Person) -> (u16, u16) {
    let (x, y) = w.obj(p.id).data.actor().map_or((p.body.pos.x, p.body.pos.y), |a| (a.base.pos.x, a.base.pos.y));
    (crate::map_size::coord_of(x).0, crate::map_size::coord_of(y).0)
}

/// The original `0x437DC0` merge removes scan-list nodes whose game id (`+0`) is already in the report record.
fn find_order_report(entries: &mut [Entry], serial: u16) -> Option<&mut Entry> {
    // 0x437DC0 first selects by serial alone. A zero or mismatched first-grid width then drops the new copy;
    // it does not append a second entry for the same order.
    entries.iter_mut().find(|e| {
        (e.kind == 0 || e.kind == 7)
            && matches!(&e.data, EntryData::WithList { object, .. } if object.w_0 == serial)
    })
}

fn merge_report_items(recorded: &mut Vec<[u8; 8]>, scan: &mut Vec<[u8; 8]>) {
    let recorded_ids: Vec<[u8; 4]> = recorded.iter().map(|item| item[..4].try_into().unwrap()).collect();
    let mut additions = Vec::new();
    scan.retain(|item| {
        let id: [u8; 4] = item[..4].try_into().unwrap();
        if recorded_ids.contains(&id) {
            false
        } else {
            additions.push(*item);
            true
        }
    });
    for item in additions {
        if !recorded.iter().any(|old| old[..4] == item[..4]) {
            recorded.push(item);
        }
    }
}

/// The target `+0x1C` of order `o` of person `p`: his current order's (link `route.+0x1C`) or a queued one's
/// (`routes_88.+0x1C`, by its place in the queue `+0x88`); None for an order he does not hold (a finished-order
/// list of `Gang_week_update`).
fn order_target(w: &World, p: &Person, o: &RouteHead) -> Option<ObjId> {
    if p.order.as_ref() == Some(o) {
        return link_obj(w, p.id, "route.+0x1C");
    }
    let find = |field: &str, i: usize| {
        w.obj(p.id).links.iter().find(|l| l.field == field && l.at[0] == i as u32).and_then(|l| l.target.obj())
    };
    if let Some(i) = w.obj(p.id).data.hood_base().and_then(|h| h.routes.iter().position(|r| &r.head == o)) {
        return find("routes_88.+0x1C", i);
    }
    // run 51 m: a lieutenant's week plan `+0x258` (0x49B700's walk), the accountant's / lawyer's finished orders
    match &w.obj(p.id).data {
        ObjData::T1F(t) => t.plans_b.iter().position(|x| &x.head == o).and_then(|i| find("plans_b.head", i)),
        ObjData::T1A(t) => t.routes.iter().position(|r| &r.head == o).and_then(|i| find("routes_fc.+0x1C", i)),
        ObjData::T1B(t) => t.routes.iter().position(|r| &r.head == o).and_then(|i| find("routes_110.+0x1C", i)),
        _ => None,
    }
}

/// `BitGrid_or` 0x4122E0: `dst[i] |= src[i]` for every byte of `dst` (a shorter `src` would be read past its end
/// in the original; here the missing bytes count as 0). Run 50 a: not reached: the caller tests the same non-zero
/// width first, and every order grid is a tile grid 200 × 160 or a block grid 40 × 32 (or a copy of one), so the
/// same width means the same size.
fn grid_or(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d |= *s;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn promotion_counts_each_copied_queued_order() {
        let mut serial = 100;
        super::count_promoted_queue_orders(&mut serial, 3);
        assert_eq!(serial, 103);
    }

    use super::*;

    fn test_world() -> Option<World> {
        let dir = std::env::var_os("GANGSTERS_DIR")
            .or_else(|| std::env::var_os("OPENGOC_GAME_DIR"))
            .map(std::path::PathBuf::from)?;
        let game = formats::GameDir::new(dir);
        let tables = formats::tables::Tables::load(&game).ok()?;
        let save = formats::save::parse(&std::fs::read(game.path("Saved Games/Week 11.011")).ok()?).ok()?;
        Some(World::from_save(save, tables).after_game_load())
    }

    #[test]
    fn report_result_uses_live_actor_position_after_order_finish() {
        let Some(mut w) = test_world() else { return };
        let id = w.objects.iter().enumerate().find_map(|(i, o)| {
            matches!(o.data, ObjData::T1C(_) | ObjData::T1F(_)).then_some(ObjId(i as u32))
        }).expect("saved person");
        let p = Person::load(&w, id).unwrap();
        let old = (p.body.pos.x, p.body.pos.y);
        let live = w.obj_mut(id).data.actor_mut().unwrap();
        live.base.pos.x = old.0.wrapping_add(1);
        live.base.pos.y = old.1.wrapping_add(2);

        assert_eq!(report_person_xy(&w, &p), (crate::map_size::coord_of(old.0.wrapping_add(1)).0, crate::map_size::coord_of(old.1.wrapping_add(2)).0));
    }

    #[test]
    fn successor_first_living() {
        assert_eq!(successor(&[]), Succession::None);
        assert_eq!(successor(&[1, 2, 4]), Succession::None);
        assert_eq!(successor(&[2, 0, 0]), Succession::Member(1));
        assert_eq!(successor(&[0]), Succession::Member(0));
    }

    #[test]
    fn mp8_duplicate_order_is_claimed_even_when_existing_first_grid_width_is_zero() {
        use formats::save::names_used::PairBitmap;

        // MP8 index 30: kind 7, actor 8246, order serial 16636, first grid width 0. Actor 8587 later reports
        // the same order; 0x437DC0 claims this serial then drops the new copy instead of appending it.

        let object = ReportObject {
            flags: [0; 2],
            w_0: 16636,
            w_2: 16636,
            global_79d59c: 0,
            w_4: 0,
            b_c: 0,
            b_d: 0,
            v_1c: 0,
            b_20: 0,
            b_45: 0,
            b_44: 0,
            b_e: 0,
            bitmaps: [
                PairBitmap { firsts: 0, lasts: 0, bytes: vec![] },
                PairBitmap { firsts: 0, lasts: 0, bytes: vec![] },
            ],
            rec_10: Rec6::default(),
            rec_46: Rec6::default(),
        };
        let mut entries = vec![Entry {
            kind: 7,
            v0: 8246,
            data: EntryData::WithList { object, v4: 0, items: vec![], d: 0, e: 0 },
        }];

        let found = find_order_report(&mut entries, 16636)
            .expect("serial match must claim the existing entry");
        assert!(matches!(&found.data, EntryData::WithList { object, .. } if object.bitmaps[0].firsts == 0));
    }

    #[test]
    fn repeated_report_removes_already_reported_scan_tile() {
        let item = |id: u32| {
            let mut bytes = [0; 8];
            bytes[..4].copy_from_slice(&id.to_le_bytes());
            bytes
        };
        let duplicate = item(0x71d);
        let new_tile = item(0x720);
        let mut recorded = vec![duplicate];
        let mut scan = vec![duplicate, new_tile];

        merge_report_items(&mut recorded, &mut scan);

        assert_eq!(scan, vec![new_tile], "the previously reported tile is not passed to 0x6DE6D0");
        assert_eq!(recorded, vec![duplicate, new_tile], "newly found tiles are still merged into the report");
    }
}
