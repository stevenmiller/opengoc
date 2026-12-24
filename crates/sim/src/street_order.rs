// SPDX-License-Identifier: GPL-3.0-or-later
//! The street view's direct orders, sim side (run 24 piece S): `0x6DA370` ([`give`]: the selection grouped by
//! leader, the Kill gun test) and `0x6DA6D0` ([`form`]: the group re-formed into one squad that takes the order).
//! The front end (`crates/game/src/street_orders.rs`) builds the template and calls [`give`]. Emulator golden:
//! `tools/streetsquadcase.py`, `crates/sim/tests/run24_streetsquad_golden.rs`.
//!
//! `0x6DA6D0(group, template)` (thiscall, `this` = the ordering gang; single player branch, game `+0x16E8` = 0):
//! 1. Dead hoods (`+0x24 & 0x38000000`) in the squads `+0x114` of the group's gangsters / lieutenants that are not in
//!    the group leave the squad and go to the graveyard (game `+0x1C4`); dead group members leave the group and every
//!    list (0x1C: graveyard, out of the lieutenant's `+0x1C0`; 0x1D: graveyard, out of `+0xBC`'s `+0x114`, the
//!    lieutenant's `+0x1A0` / `+0x1E0`, the gang's `+0x13C` / `+0x15C`).
//! 2. No gangster / lieutenant in the group: the first member leaves the group and is made a new gangster
//!    (`Hood1C_ctor` + `Gangster_from_hood` 0x4D9C20; out of his `+0xBC`'s squad and his lieutenant's `+0x1A0`, into
//!    the lieutenant's `+0x1C0`, the hood retired by vtable `+8`), who joins the group at its end.
//! 3. Exactly one gangster / lieutenant and he is in a car (slot `+0xA4`): he takes a copy of the order with flag
//!    0x80 (`Gangster_take_order` 0x4C8A70) and nothing else happens (the group is left as it is).
//! 4. Otherwise the leaders of the members (a 0x1D: his `+0xBC`; else himself) are split into those without a marker
//!    `+0x68` (list A) and those with one (list B); the last non-zero `+0x154` (car) of them is kept. Every member's
//!    `+0x84` bits 12..16 are cleared.
//!    - A leader of list A gets a new street-order marker (0x521F90, `ArrestMarker_place` 0x5214F0 at his position:
//!      `Pos_nearest_free_tile`, serial 0x79D000++, game list `+0x2A8`); `Gangster_take_order(0)` (his current
//!      order queued when it has flag bit 5), his queues `+0x88` / `+0x140` copied to the marker and cleared; every
//!      hood of his squad gets `+0x68` = the marker and joins it (slot `+8`); those in the group leave the squad
//!      (`+0xBC` = 0).
//!    - A leader of list B (his marker kept) the same without a new marker, without copying the queues and without
//!      the hoods joining it.
//!    - When the leader is in the group himself: the first hood left in his squad becomes a new gangster (`+0x150`
//!      = (& ~8) | 4, no orders, into the lieutenant's `+0x1C0`, the marker's slot `+8`) and takes the rest of the
//!      squad; a lieutenant gets `+0x68` = the marker and joins it; a gangster becomes a plain hood again
//!      (`Hood_copy_from_gangster` 0x6F8B60, `+0x68` = the marker, joins it) in his place at the group's end, leaves
//!      the list he is iterated from (0x4A24D0; the walk goes on: emulator case `stop`), leaves his lieutenant's `+0x1C0` and
//!      is retired. When he is not in the group: `+0x68` = the marker (list A: he joins it) and `+0x150` = (& ~8) | 4.
//! 5. The new leader: the first member, unless a later one is a lieutenant and he is not (a lieutenant after a
//!    lieutenant gets `+0xC0` = the first one). Not a lieutenant: a new gangster made from him (no orders, the
//!    marker's slot `+8`, the lieutenant's `+0x1C0`; the old one retired). Leader `+0x154` = the kept car; the others
//!    leave the group into his `+0x114` with `+0xBC` = him. He takes a copy of the order (an `Order_ctor` id for the
//!    copy; type 0: `Pos_nearest_free_tile` on its place) with flag 0x80, `+0x150` = (& ~8) | 4, then 0x4E2240
//!    ([`gather`]); a speech when the gang is the player's (CRT `rand() & 3` = 0: 8, else `'1' + rand() % 3`).
//!    Returns the leader.
//!
//! Run 30 G: none of these steps takes a hood out of his lieutenant's `+0x1A0` except step 2 (squad hoods and
//! retired copies stay there): [`form`] and [`regroup`] run inside `crate::lt_squad::keep` (docs/systems/lt_squad.md).
//!
//! Emulator findings (run 24 piece S, 11 cases draw-exact): a retired person leaves his marker's people list; the
//! order copies carry the template's order id (`Order_copy` 0x567220 copies `+4` / `+6`; every `Order_ctor` still
//! draws one: the template, the copy here, the one in `Gangster_take_order`, a member without an order, and each
//! copied order of a person remade by `Gangster_from_hood` / `Hood_copy_from_gangster`). **Original crashes**
//! (vtable call through a null `+0x68`, 0x6DB6C9 / 0x6DB9C2): the hoods that join a street squad never get the
//! marker, so re-selecting a lieutenant that has a marker together with only part of his street squad, or a
//! leaderless hood group (not built by 0x6DA370), calls through 0; here a stub is hit instead (bug GQ1,
//! docs/BUGS.md; the marker's tick and slots, `tick::arrest_marker`, never set a squad hood's `+0x68` either).

use crate::actions;
use crate::patrol::officer::{link_obj, set_link};
use crate::tick::arrest_marker::{Marker, SquadParts};
use crate::tick::people::{self, order_flags, set_order_flags, PeopleRun};
use crate::world::{Class, GameList, ObjData, ObjId, World};
use formats::save::objects::person::{Hood, RouteHead, Type1C};

/// Marker bits 12..16 of `+0x84` (the street selection).
const MARK_BITS: u32 = 0x1F000;

/// What [`give`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Given {
    /// The leaders that took the order, in order.
    pub leaders: Vec<ObjId>,
    /// Leaders refused (Kill without a gun; speech 9 for the player's gang).
    pub refused: Vec<ObjId>,
    /// The speeches said (`Speech_say` code: 8, b'1'..b'3', 9); also queued as `World::speech_events`.
    pub speech: Vec<u8>,
}

pub(crate) fn kind(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

fn head(k: u8) -> bool {
    matches!(k, 0x1C | 0x1F)
}

fn dead(w: &World, id: ObjId) -> bool {
    w.obj(id).data.life_state().unwrap_or(0) != 0
}

pub(crate) fn hoods(w: &World, id: ObjId) -> Vec<ObjId> {
    w.obj(id).child_list("hoods").to_vec()
}

fn f84(w: &mut World, id: ObjId) -> Option<&mut u32> {
    people::hood_base_mut(&mut w.obj_mut(id).data).map(|h| &mut h.flags)
}

fn weapon(w: &World, id: ObjId) -> u8 {
    hood_of(&w.obj(id).data).map_or(0, |h| h.weapon)
}

fn hood_of(d: &ObjData) -> Option<&Hood> {
    match d {
        ObjData::Hood(h) => Some(h),
        ObjData::T1C(c) => Some(&c.base),
        ObjData::T1F(f) => Some(&f.base.base),
        _ => None,
    }
}

pub(crate) fn b150(d: &mut ObjData) -> Option<&mut u8> {
    match d {
        ObjData::T1C(t) => Some(&mut t.b_0),
        ObjData::T1F(t) => Some(&mut t.base.b_0),
        _ => None,
    }
}

/// `+0x150` = (& ~8) | 4 (bits 2..3: the street order).
fn mark_150(w: &mut World, id: ObjId) {
    if let Some(b) = b150(&mut w.obj_mut(id).data) {
        *b = (*b & !8) | 4;
    }
}

/// `OrderList_clear` on `+0x88` and (`also_140`) `+0x140`.
fn clear_queues(w: &mut World, id: ObjId, also_140: bool) {
    crate::tick::order_steps4::clear_queue_88(w, id);
    if also_140 {
        match &mut w.obj_mut(id).data {
            ObjData::T1C(t) => t.routes.clear(),
            ObjData::T1F(t) => t.base.routes.clear(),
            _ => {}
        }
        w.obj_mut(id).links.retain(|l| !l.field.starts_with("routes_140."));
    }
}

/// The order `+0x54` deleted (its target link too).
pub(crate) fn drop_order(w: &mut World, id: ObjId) {
    if let Some(c) = w.obj_mut(id).data.civilian_mut() {
        c.base.route = None;
    }
    w.obj_mut(id).links.retain(|l| !l.field.starts_with("route."));
}

static FIX_GQ1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gq1(enabled: bool) {
    FIX_GQ1.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

// When part of a street squad stays behind, the promoted member may
// never have received the marker. Use only the existing squad marker.
fn promotion_marker(markers: &mut crate::tick::arrest_marker::Markers, promoted: ObjId, previous: usize, fixed: bool) -> Option<usize> {
    if let Some(&current) = markers.at_68.get(&promoted) {
        return Some(current);
    }
    if !fixed || !markers.list.get(previous).is_some_and(|m| !m.done && m.squad.is_some()) {
        return None;
    }
    markers.at_68.insert(promoted, previous);
    Some(previous)
}

#[test]
fn gq1_promoted_member_inherits_only_a_live_squad_marker() {
    let mut markers = crate::tick::arrest_marker::Markers::default();
    let promoted = ObjId(3);
    markers.list.push(Marker::default());
    assert_eq!(promotion_marker(&mut markers, promoted, 0, true), None);
    markers.list[0].squad = Some(Box::default());
    markers.list[0].done = true;
    assert_eq!(promotion_marker(&mut markers, promoted, 0, true), None);
    markers.list[0].done = false;
    assert_eq!(promotion_marker(&mut markers, promoted, 0, false), None);
    assert!(markers.at_68.is_empty());
    assert_eq!(promotion_marker(&mut markers, promoted, 0, true), Some(0));
    assert_eq!(markers.at_68[&promoted], 0);
    markers.list.push(Marker { squad: Some(Box::default()), ..Default::default() });
    for fixed in [false, true] {
        assert_eq!(promotion_marker(&mut markers, promoted, 1, fixed), Some(0));
        assert_eq!(markers.at_68[&promoted], 0);
    }
}

/// The marker `+0x68` of a person.
fn marker(r: &PeopleRun, id: ObjId) -> Option<usize> {
    r.markers.at_68.get(&id).copied()
}

/// Slot `+8` of the street-order marker (0x522510, [`crate::tick::arrest_marker::Markers::squad_add`]).
fn marker_add(w: &World, r: &mut PeopleRun, k: usize, id: ObjId) {
    r.markers.squad_add(w, k, id);
}

/// Vtable `+8` (retired, `+0x68` cleared with the other pointer fields); he also leaves the people list of his
/// marker (emulator golden: the retired hood / gangster is not in it afterwards).
pub(crate) fn retire(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    actions::retire(w, id);
    if let Some(k) = r.markers.at_68.remove(&id) {
        r.markers.list[k].people.retain(|&x| x != id);
    }
}

/// `Hood1C_ctor` + `Gangster_from_hood` 0x4D9C20 on `h` (a hood or gangster): a new 0x1C with his hood part (his
/// order copied into a new object: one order id; an empty order, type 0 with place x = −1, dropped), the links `+0x74` / `+0x78` / `+0xC0` and his marker `+0x68`;
/// `+0xBC` = 0, no owner. The old one is not touched.
pub(crate) fn from_hood(w: &mut World, r: &mut PeopleRun, h: ObjId) -> Option<ObjId> {
    // run 73 f: his route (steps) and goal links are copied: as the store left them (live table)
    w.objects.flush_obj(h);
    let mut hood = hood_of(&w.obj(h).data)?.clone();
    hood.base.base.base.base.base.kind = 0x1C;
    if hood.base.base.base.route.is_some() {
        // the order is copied into a new order object (`Order_ctor`: one order id; `Order_copy` copies the ids
        // too, emulator golden). An empty order also costs its id: the copy 0x4A4610 (via 0x6F8A70 / 0x461300 /
        // 0x5DC740) makes the order object (`Order_ctor` 0x568670) whenever the source has one, and 0x4D9C20 only
        // deletes it afterwards (decompile, run 50 d2)
        let _ = people::new_order(r.next_order_id);
    }
    if hood.base.base.base.route.as_ref().is_some_and(|rt| rt.head.f_10 == 0 && rt.head.pos_14.x == -1) {
        hood.base.base.base.route = None;
    }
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
    let mut links = actions::copied_links(w, h, &["+0x74", "+0x78", "+0xC0"]);
    // the order's target follows the copied order
    if w.obj(h).data.civilian().is_some_and(|c| c.base.route.is_some()) {
        links.extend(w.obj(h).links.iter().filter(|l| l.field.starts_with("route.")).cloned());
    }
    let new = w.add_object(Class::T1C, ObjData::T1C(Box::new(t)), None);
    actions::copy_flags64(w, new);
    w.obj_mut(new).links.extend(links);
    for f in ["hoods", "cars", "trucks"] {
        w.obj_mut(new).children.push(crate::world::ChildList { field: f, ids: Vec::new() });
    }
    w.reindex();
    actions::refresh_attitudes(w, new);
    w.sync_tile(new);
    if let Some(k) = marker(r, h) {
        r.markers.at_68.insert(new, k);
    }
    Some(new)
}

/// 0x45C970 on the lieutenant's gangsters `+0x1C0` of `c` (his `+0xC0`).
fn to_lt(w: &mut World, r: &mut PeopleRun, c: ObjId) {
    match link_obj(w, c, "+0xC0") {
        Some(lt) => actions::attach(w, c, lt, "type1c"),
        None => r.stubs.hit("street order: a new gangster without a lieutenant (+0x1C0 of a null +0xC0)"),
    }
}

/// `Gangster_take_order(0)` 0x4C8A70: a vehicle head goal is dropped (its car slot `+0x40`: stub), the current
/// order queued when it has flag bit 5 (`Gangster_queue_current`), no new order.
fn take_no_order(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(mut p) = r.load(w, id) else { return };
    if p.order.is_some() && p.goals.front().is_some_and(|g| g.kind() == 10) {
        r.stubs.hit("Gangster_take_order(0): car slot +0x40 of a vehicle head goal");
        p.goals.pop_front();
    }
    crate::tick::gangster_orders::queue_current(&mut p, w, r);
    r.store(w, &p);
}

/// A leader's part of step 4 (`a`: list A, a new marker; else his marker `+0x68`). Returns whether the walk of
/// his list stops (a gangster in the group replaced by a hood: 0x4A24D0 on the list being walked).
fn take_apart(w: &mut World, r: &mut PeopleRun, group: &mut Vec<ObjId>, l: ObjId, a: bool) -> bool {
    let k = if a {
        // 0x521F90 + ArrestMarker_place 0x5214F0 + game list +0x2A8 (0x6E96D0)
        let mut m = Marker::default();
        let lp = w.obj(l).data.entity().map(|e| e.pos.clone());
        if let Some(p) = lp {
            m.spot.pos = crate::behaviour::Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 };
        }
        crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut m.spot.pos);
        m.serial = r.markers.next_serial;
        r.markers.next_serial = r.markers.next_serial.wrapping_add(1);
        m.squad = Some(Box::default());
        r.markers.list.push(m);
        r.markers.list.len() - 1
    } else {
        match marker(r, l) {
            Some(k) => k,
            None => return false,
        }
    };
    take_no_order(w, r, l);
    if a {
        let (q88, q140) = match &w.obj(l).data {
            ObjData::T1C(t) => (t.base.base.routes.clone(), t.routes.clone()),
            ObjData::T1F(t) => (t.base.base.base.routes.clone(), t.base.routes.clone()),
            d => (d.hood_base().map(|h| h.routes.clone()).unwrap_or_default(), Vec::new()),
        };
        // OrderQueue_copy 0x407BE4: a new order object per queued order (one order id each; Order_copy then
        // copies the old id over it)
        for _ in 0..q88.len() + q140.len() {
            let _ = people::new_order(r.next_order_id);
        }
        // 0x523140: the largest crime-table manpower (game +0x16FC + 0x20 type) of the queue +0x6C
        let f_8c = q88.iter().map(|o| crate::tick::arrest_marker::manpower(w, o.head.f_10)).max().unwrap_or(0);
        // Order_copy keeps each order's target +0x1C (the links routes_88 / routes_140 of the leader)
        let targets_6c = crate::tick::arrest_marker::get_targets(w.obj(l), "routes_88.+0x1C", q88.len());
        let targets_7c = crate::tick::arrest_marker::get_targets(w.obj(l), "routes_140.+0x1C", q140.len());
        r.markers.list[k].squad =
            Some(Box::new(SquadParts { orders_6c: q88, orders_7c: q140, targets_6c, targets_7c, f_8c, ..SquadParts::default() }));
    }
    clear_queues(w, l, true);
    for h in hoods(w, l) {
        if a {
            r.markers.at_68.insert(h, k);
            marker_add(w, r, k, h);
        }
        if group.contains(&h) {
            actions::detach(w, h);
            set_link(w, h, "+0xBC", None);
        }
    }
    if !group.contains(&l) {
        r.markers.at_68.insert(l, k);
        if a {
            marker_add(w, r, k, l);
        }
        mark_150(w, l);
        return false;
    }
    let rest = hoods(w, l);
    if let Some((&h0, more)) = rest.split_first() {
        actions::detach(w, h0);
        if let Some(n) = from_hood(w, r, h0) {
            to_lt(w, r, n);
            retire(w, r, h0);
            match promotion_marker(r.markers, n, k, FIX_GQ1.load(std::sync::atomic::Ordering::Relaxed)) {
                Some(nk) => marker_add(w, r, nk, n),
                None => r.stubs.hit("street order: promoted squad hood without a marker (original crash 0x6DB6C9)"),
            }
            mark_150(w, n);
            clear_queues(w, n, false);
            drop_order(w, n);
            for &h in more {
                actions::attach(w, h, n, "hoods");
                set_link(w, h, "+0xBC", Some(n));
            }
        }
    }
    if kind(w, l) == 0x1F {
        r.markers.at_68.insert(l, k);
        marker_add(w, r, k, l);
        return false;
    }
    // Hood_ctor + Hood_copy_from_gangster 0x6F8B60; the old gangster leaves the group, list A / B (stops the walk),
    // his lieutenant's +0x1C0 and is retired (vtable +8)
    let lt = link_obj(w, l, "+0xC0");
    let Some(nh) = hood_copy(w, r, l) else { return false };
    r.markers.at_68.insert(nh, k);
    marker_add(w, r, k, nh);
    group.retain(|&x| x != l);
    group.push(nh);
    if let Some(lt) = lt {
        if w.obj(l).owner == Some((lt, "type1c")) {
            actions::detach(w, l);
        }
    }
    retire(w, r, l);
    w.sync_tile(nh);
    true
}

/// `Hood_ctor` + `Hood_copy_from_gangster` 0x6F8B60 on the gangster / lieutenant `l`: a new plain hood (0x1D) with
/// his hood part (his order copied into a new object: one order id) and the links `+0x74` / `+0x78` / `+0xBC` /
/// `+0xC0` and his marker `+0x68` (emulator: run 25 piece B); no owner, not on the marker's people list, not on the
/// tile yet (`World::sync_tile` after the old one is retired).
pub(crate) fn hood_copy(w: &mut World, r: &mut PeopleRun, l: ObjId) -> Option<ObjId> {
    let mut hood = hood_of(&w.obj(l).data)?.clone();
    hood.base.base.base.base.base.kind = 0x1D;
    if hood.base.base.base.route.is_some() {
        let _ = people::new_order(r.next_order_id); // the copied order object (as `from_hood`)
    }
    let links = actions::copied_links(w, l, &["+0x74", "+0x78", "+0xBC", "+0xC0"]);
    let nh = w.add_object(Class::Hood, ObjData::Hood(Box::new(hood)), None);
    actions::copy_flags64(w, nh);
    w.obj_mut(nh).links.extend(links);
    w.reindex();
    actions::refresh_attitudes(w, nh);
    if let Some(k) = marker(r, l) {
        r.markers.at_68.insert(nh, k);
    }
    Some(nh)
}

/// 0x4DC340 (thiscall on the leader; the first step of `Hood1C_tick` state 1, the street order done): his squad
/// `+0x114` regrouped by marker `+0x68`. Every hood leaves `+0x114` and goes to the first group whose first member
/// has the same `+0x68` (a new group at the end if none); group 0 starts with the leader.
/// - One group: everyone goes back into `+0x114` in the same order with `+0xBC` = the leader (no change).
/// - More groups (the squad of a street order made from hoods of several markers, or with a marker-less hood): per
///   group a head is picked: the first 0x1C or 0x1D, replaced by any later 0x1F; a 0x1C passed over (a later 0x1C,
///   or the head when a 0x1F replaces it) leaves his lieutenant's `+0x1C0` (0x4A24D0). The head leaves the group:
///   a 0x1C stays himself; a 0x1D is made a gangster (`Hood1C_ctor` + the hood copy 0x6F8A70, `+0xBC` = 0, type
///   0x1C, slot `+0x9C`, an empty order dropped, queue `+0x88` cleared, the order deleted), the old hood retired,
///   the new one into his lieutenant's `+0x1C0` (0x45C970) and his marker's slot `+8`; a 0x1F gets `+0xC0` = himself.
///   The head gets `+0x150` = (& ~8) | 4 (state 1 again) and loses his order. The rest of the group goes into his
///   `+0x114` with `+0xBC` = him; a 0x1C / 0x1F among them is first made a plain hood (`Hood_ctor` + 0x6F8A70, the
///   old one retired, the new one into his marker's slot `+8`).
///   Any other kind in a group ends the function at once (the rest stays out of every squad; counted stub).
///
/// Returns whether the leader is still the head of group 0 (the caller goes on with him).
pub fn regroup(w: &mut World, r: &mut PeopleRun, this: ObjId) -> bool {
    crate::lt_squad::keep(w, |w| regroup_lists(w, r, this))
}

fn regroup_lists(w: &mut World, r: &mut PeopleRun, this: ObjId) -> bool {
    let squad = hoods(w, this);
    let mut groups: Vec<(Option<usize>, Vec<ObjId>)> = vec![(marker(r, this), vec![this])];
    for &h in &squad {
        let m = marker(r, h);
        match groups.iter_mut().find(|(gm, _)| *gm == m) {
            Some((_, g)) => g.push(h),
            None => groups.push((m, vec![h])),
        }
    }
    if groups.len() <= 1 {
        for &h in &squad {
            set_link(w, h, "+0xBC", Some(this));
        }
        return true;
    }
    for &h in &squad {
        actions::detach(w, h);
    }
    let mut still = false;
    for (gi, (_, mut g)) in groups.into_iter().enumerate() {
        let mut pick: Option<ObjId> = None;
        for &m in &g {
            match kind(w, m) {
                0x1C if pick.is_some() => lt_remove(w, r, m),
                0x1C | 0x1D if pick.is_none() => pick = Some(m),
                0x1D => {}
                0x1F => {
                    if let Some(p) = pick.filter(|&p| kind(w, p) == 0x1C) {
                        lt_remove(w, r, p);
                    }
                    pick = Some(m);
                }
                _ => {
                    r.stubs.hit("0x4DC340: a squad member of another kind (the function returns, the rest stays out)");
                    return still;
                }
            }
        }
        let Some(p) = pick else { continue };
        g.retain(|&x| x != p);
        let q = match kind(w, p) {
            0x1D => {
                let Some(n) = from_hood(w, r, p) else { continue };
                clear_queues(w, n, false);
                drop_order(w, n);
                retire(w, r, p);
                to_lt(w, r, n);
                // no marker: `operator new(0x94)` + 0x521F90 alone (not placed, not in game list +0x2A8)
                let k = marker(r, n).unwrap_or_else(|| {
                    r.markers.list.push(Marker { squad: Some(Box::default()), unlisted: true, ..Marker::default() });
                    let k = r.markers.list.len() - 1;
                    r.markers.at_68.insert(n, k);
                    k
                });
                marker_add(w, r, k, n);
                n
            }
            0x1F => {
                set_link(w, p, "+0xC0", Some(p));
                p
            }
            _ => p,
        };
        if gi == 0 && q == this {
            still = true;
        }
        mark_150(w, q);
        drop_order(w, q);
        for m in g {
            let m = if head(kind(w, m)) {
                // Hood_ctor + 0x6F8A70 (0x4DC8F5 / 0x4DC906; the decompile drops the block as unreachable):
                // 0x6F8A70 starts with HoodBase_copy_from 0x461300, which sets type 0x1D and ends with vt +0x9C,
                // so the attitudes are refreshed as in hood_copy; then the old one's vt +8 and the marker's slot +8
                let Some(nh) = hood_copy(w, r, m) else { continue };
                retire(w, r, m);
                w.sync_tile(nh);
                match marker(r, nh) {
                    Some(k) => marker_add(w, r, k, nh),
                    None => r.stubs.hit("0x4DC340: a remade hood without a marker (original crash: slot +8 of a null +0x68)"),
                }
                nh
            } else {
                m
            };
            actions::attach(w, m, q, "hoods");
            set_link(w, m, "+0xBC", Some(q));
        }
    }
    still
}

/// 0x4A24D0 on the lieutenant's gangsters `+0x1C0` of `c` (his `+0xC0`).
fn lt_remove(w: &mut World, r: &mut PeopleRun, c: ObjId) {
    match link_obj(w, c, "+0xC0") {
        Some(lt) if w.obj(c).owner == Some((lt, "type1c")) => actions::detach(w, c),
        Some(_) => {}
        None => r.stubs.hit("0x4DC340: a gangster without a lieutenant (+0x1C0 of a null +0xC0)"),
    }
}

/// `0x6DA6D0(group, template)`: see the module doc. `human`: the ordering gang is the player's (speech). The group
/// is emptied except in the car branch (as the original). Returns the leader that took the order.
pub fn form(w: &mut World, r: &mut PeopleRun, human: bool, group: &mut Vec<ObjId>, tpl: &RouteHead, target: Option<ObjId>, speech: &mut Vec<u8>) -> Option<ObjId> {
    // every lieutenant's +0x1A0 entries are kept (crate::lt_squad), except the hood of step 2 (emulator `lone_back`,
    // `s1_lone`: `Gangster_from_hood` there takes him out of his lieutenant's +0x1A0; the leader made from a hood
    // in step 5 stays in it as the retired copy: `hood_first`)
    let snap = crate::lt_squad::snapshot(w);
    let mut out_1a0 = None;
    let res = form_lists(w, r, human, group, tpl, target, speech, &mut out_1a0);
    crate::lt_squad::restore(w, snap);
    if let Some(h) = out_1a0 {
        crate::lt_squad::remove(w, h);
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn form_lists(
    w: &mut World,
    r: &mut PeopleRun,
    human: bool,
    group: &mut Vec<ObjId>,
    tpl: &RouteHead,
    target: Option<ObjId>,
    speech: &mut Vec<u8>,
    out_1a0: &mut Option<ObjId>,
) -> Option<ObjId> {
    // 1. the dead
    for &m in group.clone().iter() {
        if head(kind(w, m)) {
            for h in hoods(w, m) {
                if dead(w, h) && !group.contains(&h) {
                    actions::detach(w, h);
                    w.list_add_unique(GameList::Graveyard, h);
                }
            }
        }
    }
    for m in group.clone() {
        if dead(w, m) {
            group.retain(|&x| x != m);
            actions::detach(w, m);
            w.list_add_unique(GameList::Graveyard, m);
        }
    }
    // 2. no head: the first member becomes a gangster
    let heads: Vec<ObjId> = group.iter().copied().filter(|&m| head(kind(w, m))).collect();
    let mut leader = heads.last().copied();
    if leader.is_none() {
        let &h = group.first()?;
        group.remove(0);
        let n = from_hood(w, r, h)?;
        // out of his gangster's +0x114 and his lieutenant's +0x1A0, into +0x1C0
        actions::detach(w, h);
        *out_1a0 = Some(h);
        to_lt(w, r, n);
        retire(w, r, h);
        set_link(w, n, "+0xBC", None);
        group.push(n);
        leader = Some(n);
    }
    let leader = leader?;
    // 3. one head in a car
    if heads.len() == 1 && r.load(w, leader).is_some_and(|p| crate::tick::messages::busy_in_car(&p)) {
        give_copy(w, r, leader, tpl, target, false);
        return Some(leader);
    }
    // 4. the old squads taken apart
    let mut car: Option<ObjId> = None;
    let (mut la, mut lb): (Vec<ObjId>, Vec<ObjId>) = (Vec::new(), Vec::new());
    for &m in group.iter() {
        if let Some(f) = f84(w, m) {
            *f &= !MARK_BITS;
        }
        let l = if kind(w, m) == 0x1D { link_obj(w, m, "+0xBC") } else { Some(m) };
        let Some(l) = l else { continue };
        if let Some(c) = link_obj(w, l, "+0x154") {
            car = Some(c);
        }
        let list = if marker(r, l).is_none() { &mut la } else { &mut lb };
        if !list.contains(&l) {
            list.push(l);
        }
    }
    // (0x4A24D0 takes the demoted gangster out of the list being walked; the emulator shows the walk going on)
    for l in la {
        take_apart(w, r, group, l, true);
    }
    for l in lb {
        take_apart(w, r, group, l, false);
    }
    // 5. the new leader
    let mut first: Option<ObjId> = None;
    for &m in group.iter() {
        match first {
            None => first = Some(m),
            Some(f) if kind(w, m) == 0x1F => {
                if kind(w, f) != 0x1F {
                    first = Some(m);
                } else {
                    set_link(w, m, "+0xC0", Some(f));
                }
            }
            _ => {}
        }
    }
    let first = first?;
    let leader = if kind(w, first) == 0x1F {
        first
    } else {
        let n = from_hood(w, r, first)?;
        clear_queues(w, n, false);
        drop_order(w, n);
        retire(w, r, first);
        if let Some(k) = marker(r, n) {
            marker_add(w, r, k, n);
        } else {
            r.stubs.hit("street order: new leader without a marker (+0x68 null, vtable call through 0)");
        }
        to_lt(w, r, n);
        n
    };
    set_link(w, leader, "+0x154", car);
    group.retain(|&x| x != first);
    for m in std::mem::take(group) {
        join_squad(w, m, leader);
    }
    give_copy(w, r, leader, tpl, target, true);
    if human {
        // Speech_say at the leader: CRT rand() & 3 = 0 → 8 "Uh-Huh!", else '1' + rand() % 3 "OkNormal1..3"
        let s = if w.crt.next() & 3 == 0 { 8 } else { b'1' + (w.crt.next() % 3) as u8 };
        speech.push(s);
        if let Some(at) = crate::message_log::pos_of(w, leader) {
            crate::tick::sounds::say1(w, leader, at, s);
        }
    }
    Some(leader)
}

/// `m` into the squad `+0x114` of `leader`. A second lieutenant (0x1F) leaves the gang's lieutenant list here; the
/// original adds him to the leader's +0x114 and keeps him in the gang's +0xFC as well (ticked twice a frame, a corrupt
/// save: docs/BUGS.md GQ7). The port keeps one owner list per person (decided run 50 d5: no switch) and remembers the
/// list's order in [`World::lieutenant_order`] for his way back.
pub(crate) fn join_squad(w: &mut World, m: ObjId, leader: ObjId) {
    if let Some((g, "t1f_a")) = w.obj(m).owner {
        let now = w.obj(g).child_list("t1f_a").to_vec();
        let order = w.lieutenant_order.entry(g).or_default();
        for l in now {
            if !order.contains(&l) {
                order.push(l);
            }
        }
    }
    actions::attach(w, m, leader, "hoods");
    set_link(w, m, "+0xBC", Some(leader));
}

/// The order copy (`Order_ctor` 0x70 + `Order_copy`: one order id; type 0 → `Pos_nearest_free_tile` on its place
/// when `squad`), flag 0x80, `Gangster_take_order`; with `squad` then `+0x150` = (& ~8) | 4 and [`gather`].
fn give_copy(w: &mut World, r: &mut PeopleRun, leader: ObjId, tpl: &RouteHead, target: Option<ObjId>, squad: bool) {
    let _ = people::new_order(r.next_order_id);
    let mut h = tpl.clone();
    if squad && h.f_10 == 0 {
        let mut p = crate::behaviour::Pos { x: h.pos_14.x, y: h.pos_14.y, sx: h.pos_14.f_4 as i8, sy: h.pos_14.f_5 as i8 };
        crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut p);
        h.pos_14 = formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 };
    }
    let f = order_flags(&h) | 0x80;
    set_order_flags(&mut h, f);
    let Some(mut p) = r.load(w, leader) else { return };
    let new = crate::tick::gangster_orders::NewOrder { head: h, goals: Default::default(), target };
    crate::tick::gangster_orders::take_order(&mut p, w, r, new);
    r.store(w, &p);
    if squad {
        mark_150(w, leader);
        gather(w, r, leader);
    }
}

/// 0x4E2240: the leader stops (stop goal (1, 0)); off the pavement he walks to the first spot of a spot iterator
/// (0x60BE40: one draw for its side) at his position moved to the street (`Pos_snap_to_street` towards his order's
/// place, or `Pos_nearest_free_tile` when it has none), on the pavement the iterator starts at his position; his
/// slot `+0x80`. Each hood of his squad within 0x60 sub-units stops (1, 0), the others walk to the iterator's next
/// spot; their slot `+0x80`.
pub fn gather(w: &mut World, r: &mut PeopleRun, leader: ObjId) {
    use crate::tick::arrest_marker::Spot;
    let Some(mut p) = r.load(w, leader) else { return };
    if p.order.is_none() {
        r.stubs.hit("0x4E2240 without an order (null +0x54)");
        return;
    }
    let here = p.body.pos;
    crate::patrol::officer::push_stop(&mut p, 1, 0);
    let mut at = here;
    let side = |w: &mut World| if w.rng.next() & 1 == 0 { 1 } else { -1 };
    let mut spot;
    if r.d.map.on_pavement(here) {
        spot = Spot { pos: at, f_8: 0, size: 0, f_10: 0, sign: side(w) };
    } else {
        let place = p.order.as_ref().map(|o| o.pos_14.clone()).unwrap();
        if place.x != -1 {
            let other = crate::behaviour::Pos { x: place.x, y: place.y, sx: place.f_4 as i8, sy: place.f_5 as i8 };
            crate::path::snap_to_street(r.d.map, &mut w.rng, &mut at, other);
        } else {
            crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut at);
        }
        spot = Spot { pos: at, f_8: 0, size: 0, f_10: 0, sign: side(w) };
        let s = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
        people::plan_path(r.d.map, &mut w.rng, &mut p.goals, here, s, 1, 0);
    }
    crate::tick::messages::start_goal(&mut p, w, r);
    r.store(w, &p);
    for h in hoods(w, leader) {
        let Some(mut q) = r.load(w, h) else { continue };
        if q.order.is_none() {
            r.stubs.hit("0x4E2240: a squad hood without an order (null +0x54)");
            continue;
        }
        if crate::patrol::point::distance(q.body.pos, here) <= 0x60 {
            crate::patrol::officer::push_stop(&mut q, 1, 0);
        } else {
            let s = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
            let from = q.body.pos;
            people::plan_path(r.d.map, &mut w.rng, &mut q.goals, from, s, 1, 0);
        }
        crate::tick::messages::start_goal(&mut q, w, r);
        r.store(w, &q);
    }
}

/// `0x6DA370(selection, template)` (thiscall, `this` = the ordering gang): every selected person's `+0x84` bits
/// 12..16 cleared; the leaders in selection order (a 0x1D: his `+0xBC`, skipped without one; else himself). For
/// each leader: a Kill (type 0x1A) needs a gun (`+0xC4` 1, 2, 3, 9, 10), else speech 9 (player's gang) and
/// nothing; otherwise the selected hoods of his `+0x114` (list order), then himself when selected, are added to
/// the one group list (kept across leaders: [`form`] empties it except in its car branch) and [`form`] runs.
pub fn give(w: &mut World, r: &mut PeopleRun, human: bool, sel: &[ObjId], tpl: &RouteHead, target: Option<ObjId>) -> Given {
    let mut out = Given::default();
    let mut leaders: Vec<ObjId> = Vec::new();
    for &s in sel {
        if let Some(f) = f84(w, s) {
            *f &= !MARK_BITS;
        }
        let l = if kind(w, s) == 0x1D { link_obj(w, s, "+0xBC") } else { Some(s) };
        if let Some(l) = l.filter(|l| !leaders.contains(l)) {
            leaders.push(l);
        }
    }
    let mut group: Vec<ObjId> = Vec::new();
    for l in leaders {
        if tpl.f_10 == 0x1A && !matches!(weapon(w, l), 1 | 2 | 3 | 9 | 10) {
            out.refused.push(l);
            if human {
                out.speech.push(9);
                // "Ah-Ah!" at him (0x6DA370)
                if let Some(at) = crate::message_log::pos_of(w, l) {
                    crate::tick::sounds::say1(w, l, at, 9);
                }
            }
            continue;
        }
        for h in hoods(w, l) {
            if sel.contains(&h) && !group.contains(&h) {
                group.push(h);
            }
        }
        if sel.contains(&l) && !group.contains(&l) {
            group.push(l);
        }
        if let Some(x) = form(w, r, human, &mut group, tpl, target, &mut out.speech) {
            out.leaders.push(x);
        }
    }
    out
}

/// The template of the street order makers (0x70C780 .. 0x70D680: `ReportObject_ctor` 0x566900(0, 1), one order
/// id): type, flags | 2 (Flee: | 0x112), the place.
pub fn template(next_id: &mut i16, order_type: u8, flee: bool, place: Option<formats::save::objects::Pos>) -> RouteHead {
    let mut h = people::new_order(next_id);
    h.f_10 = order_type;
    let f = order_flags(&h) | if flee { 0x112 } else { 2 };
    set_order_flags(&mut h, f);
    if let Some(p) = place {
        h.pos_14 = p;
    }
    h
}
