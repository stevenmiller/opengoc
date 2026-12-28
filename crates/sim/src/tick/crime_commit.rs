// SPDX-License-Identifier: GPL-3.0-or-later
//! A hood commits a crime: the police crime event of an order act and the police tip (run 22, helper "crime").
//! Docs: docs/systems/crime_events.md "Creation". Decompiles: re/notes/decomp/Hood_commit_crime.c,
//! Witness_scan_tile.c, CrimeEvent_announce.c, FUN_006f15a0.c, Hood_commit_crime_simple.c.
//!
//! - **Person slot `+0x144`(order + 4, target)**: `Hood_commit_crime` 0x4DB700 for gangsters / lieutenants (0x1C /
//!   0x1F, vtables 0x77EF60 / 0x77E848); `Hood_report_kill` 0x6F9A40 for plain hoods (0x1D): his leader `+0xBC`'s
//!   slot `+0x144` with the same arguments (0 without a leader). The other classes have no such slot. [`slot_144`].
//! - **`Hood_commit_crime` 0x4DB700** ([`commit`]), `this` = the hood, the order (type `+0xC` = order `+0x10`, tile
//!   `+0x10/+0x12` = order `+0x14/+0x16`), the target (may be 0):
//!   1. nothing (0) against himself or a hood of his group `+0x114`; order types 0x12 / 0x13 / 0x18 / 0x1B against a
//!      gangster (class 0x1C) give nothing; a kill (0x1A) of a policeman / detective / agent / leader (0x11..0x14)
//!      adds 2 to the low 5 bits of `+0xA0` (wrapping) of him and of each hood of his group;
//!   2. `Police_new_event`(type) 0x573880: `CrimeEvent_new` 0x722DF0 (id from the global counter 0x7BFC4C =
//!      [`World::event_counter`], post-incremented; state 1, age 2, evidence = crime.txt suspicion, weeks =
//!      investigation, room 0xF, position −1 / −1), owner 0, appended to the police list `+0xF8`;
//!   3. types 0x15, 0x17..0x1C with a gang `+0x74`: gang `+0x834` += 1 ([`World::gang_week_crimes`]);
//!   4. suspicion `s` = crime.txt suspicion of the type; only when `s > 59`: against 0x11 / 0x12 `s >> 1`, against
//!      0x1C / 0x1D / 0x1F `s / 10`; `+0x7C` (i16) += s for him and each hood of his group;
//!   5. perpetrators (0x723A10, at most 10, room = his `+0x84 & 0x1F`): him, then his group in list order;
//!   6. position: the target's tile, or without a target the order's tile for types 0x19 / 0x1B / 0x1C, else his
//!      own; `Tile_anchor` 0x5C4610 (a building part goes to its anchor tile), sub-tile 0x30 / 0x30 (`Pos_ctor`);
//!      victim `+0x44` = the target;
//!   7. witnesses: `Map_tile_at` of **his** tile; none (off the map) → done, the event is returned as it is (no
//!      thinning, no announce). Tile kind 0 / 0xC: the spiral 0x60AD60 from his tile with context {event, radius
//!      5, his position}; kinds 1, 3..0xB: the context position goes through `Building_street_door` 0x6071E0
//!      (1 or 2 game draws, [`crate::path::street_door`]) and the spiral starts there with radius 3; other kinds:
//!      no search. Callback (0x401F91 → adapter 0x4DBCE0 → `Witness_scan_tile` 0x4DBD10, `this` = the hood):
//!      stops the spiral once |x − cx| or |y − cy| > radius (the context's `+0x10` "> 5" test reads a field that
//!      stays 0); on a street tile (kind 0) every resident (class 0x10) of the tile list (head first) who is not a
//!      witness yet (`+0x64` bit 16) and has line of sight (0x609200, flag 0) from himself to the context position,
//!      on any other tile only when it is the context's own tile and without the sight test: when hostility −
//!      fear toward the hood's gang (`+0x84 & 0x1F`) > 64 he becomes a witness (0x723AC0: at most 6; evidence
//!      += evidence / 4; `+0x64 |= 0x10000`);
//!   8. stealth: `n = (+0xB0 · witnesses) >> 6` times `rand() % witnesses` removed (0x723BB0: evidence −=
//!      evidence / 5, `+0x64 &= ~0x10000` and bits 13–15), then random ones until at most 4 are left (game draws);
//!   9. `CrimeEvent_announce` 0x6EFB60 for each object of game list `+0x44` (type 0x23, [`announce`]).
//! - **`Hood_commit_crime_simple` 0x7615F0** ([`commit_simple`], the lawyer's refused bribe 0x75F940 / 0x75E...):
//!   no self / group tests, no 0x834, one perpetrator, `+0x7C += s` unhalved when `s > 59`, position = target or
//!   own (no order-tile case), radius 5 for streets **and** buildings, thinning with `(+0x80 >> 2)` (intelligence).
//! - **The tip** at the order acts (extort 0x4DD9C0 twice, bribe 0x4DD6A0, intimidate 0x4DE030, assault
//!   0x4DFCB0, collect 0x4CD..., `Gangster_tip_police_on_tile` 0x4C64C0): when the target's stored attitude
//!   (`Actor_stored_attitude`, `+0x20 + g`) toward his gang > 200, slot `+0x144`; with an event: its evidence
//!   `+0x24` += 5, `LastWeekReport_add_tip` 0x43AED0 (report 0x7C0038) appends {event id, 0} to the report's
//!   pair list `+0x00` (its duplicate test compares a fresh node: always appended), `Actor_set_flag20` 0x5A4780 on
//!   the target (`+0x24 |= 0x100000 << g`, saved actor bit byte 8 = bits 20–23). [`tip`].
//!   The building attacks (bomb / smash / torch on a tile not of kind 2), the raid (other controllers), the
//!   assault step 0x4D6060 and the kill 0x4E0220 / 0x4D6E40 call the slot without the attitude test and ignore
//!   the result ([`slot_144`]).

use super::people::{hood_base_mut, PeopleRun, Person};
use crate::behaviour::Pos;
use crate::world::{Class, ChildList, Link, ObjData, ObjId, Ref, World};

/// The crime of an order act: its type (order `+0x10`) and tile (order `+0x14/+0x16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crime {
    pub kind: u8,
    pub x: i16,
    pub y: i16,
}

impl Crime {
    /// The crime of the current order of `p` (type 0, his own tile without an order).
    pub fn of(p: &Person) -> Crime {
        match p.order.as_ref() {
            Some(o) => Crime { kind: o.f_10, x: o.pos_14.x, y: o.pos_14.y },
            None => Crime { kind: 0, x: p.body.pos.x, y: p.body.pos.y },
        }
    }
}

fn class(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

/// The position of an actor: `p`'s own (it may not be stored yet) or the World's.
fn pos(w: &World, p: Option<&Person>, id: ObjId) -> Pos {
    if let Some(p) = p.filter(|p| p.id == id) {
        return p.body.pos;
    }
    w.obj(id).data.entity().map_or(Pos { x: 0, y: 0, sx: 0, sy: 0 }, |e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

fn gang_bits(w: &World, p: Option<&Person>, id: ObjId) -> u8 {
    if let Some(p) = p.filter(|p| p.id == id) {
        return (p.body.f_84 & 0x1F) as u8;
    }
    w.obj(id).data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8)
}

/// `Actor_stored_attitude` 0x5A4380-style byte `+0x20 + g` ("squeal"), 0 for g > 3.
pub fn squeal(w: &World, id: ObjId, g: u8) -> u8 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 0;
    }
    w.obj(id).data.actor().map_or(0, |a| a.attitude[usize::from(g)])
}

/// The original's witness threshold: `Witness_scan_tile` 0x4DBD10 accepts a civilian whose hostility minus fear
/// toward the criminal's gang is above this (0x4DBE11 / 0x4DBEBB).
pub const WITNESS_MIN: i32 = 0x40;

/// BUGS.md GL9 (gameplay improvement): the threshold of the Game Rules page's Standard witnesses
/// (`city_rules::Witnesses`). A civilian in sight whose hostility exceeds his fear toward the criminal's gang by more
/// than this becomes a witness (tuned with `trials_check`: a few police cases per 32-week game reach a trial; 0 gave
/// 8 to 33, the original's 64 gave none).
pub const GL9_WITNESS_MIN: i32 = 16;

/// The witness bar in force: an explicit `witness_min` (test tools), else the game's Game Rules witnesses when the
/// game binary asks for them (`witness_by_rule`), else the original's 64. The sim harnesses set neither.
pub fn witness_min(w: &World, o: &super::people::PeopleOptions) -> i32 {
    match o.witness_min {
        Some(m) => m,
        None if o.witness_by_rule => w.city_rules.witnesses.min(),
        None => WITNESS_MIN,
    }
}

/// `Actor_hostility` 0x5A2AB0 − `Actor_fear` 0x5A42B0 toward gang `g` (0 − 0 for g > 3).
fn hostility_minus_fear(w: &World, id: ObjId, g: u8) -> i32 {
    if usize::from(g) >= crate::gang_slots::MAX_GANGS {
        return 0;
    }
    w.obj(id).data.actor().map_or(0, |a| i32::from(a.hostility[usize::from(g)]) - i32::from(a.fear[usize::from(g)]))
}

/// `Tile_anchor` 0x5C4610 on (x, y) ([`crate::path::tile_anchor`]: a linked kind-3 / 9 part gives its anchor's own
/// position bytes, kinds 6 / 7 / 8 the door searches from the tile's own bytes; others stay).
pub(crate) fn tile_anchor(map: &crate::map::Map, x: i16, y: i16) -> (i16, i16) {
    let (ax, ay) = crate::path::tile_anchor(map, x.into(), y.into());
    (ax as i16, ay as i16)
}

/// `Police_new_event` 0x573880(kind): a new police event (owner 0), appended to the police list `+0xF8`.
fn new_police_event(w: &mut World, kind: u8) -> Option<ObjId> {
    let police = w.lists.t21?;
    let (susp, inv) = w.tables.crimes.get(usize::from(kind)).map_or((0, 0), |c| (c.suspicion, c.investigation));
    let id = w.consume_event_id(w.event_counter);
    let ev = formats::save::objects::person::CrimeEvent {
        pos: formats::save::objects::Pos { x: -1, y: -1, f_4: 0x30, f_5: 0x30 },
        crime_type: kind,
        event_id: id,
        bits_14a: crate::crime_events::state::PENDING,
        bits_14b: 2,
        bits_14c: 0,
        evidence: u32::from(susp),
        weeks_left: inv,
        owner: 0,
        f_07: 0,
        room: 0xF,
    };
    let e = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(ev)), Some((police, "events")));
    let ob = w.obj_mut(police);
    match ob.children.iter_mut().find(|l| l.field == "events") {
        Some(l) if !l.ids.contains(&e) => l.ids.push(e),
        Some(_) => {}
        None => ob.children.push(ChildList { field: "events", ids: vec![e] }),
    }
    Some(e)
}

fn linked(w: &World, e: ObjId, field: &str) -> Vec<ObjId> {
    crate::court_week::linked(w, e, field)
}

/// `CrimeEvent_add_perp` 0x723A10: appended (at most 10, no duplicate test), room = his gang bits.
fn add_perp(w: &mut World, e: ObjId, p: ObjId, g: u8) {
    let n = linked(w, e, "+0x10").len();
    if n >= 10 {
        return;
    }
    let o = w.obj_mut(e);
    o.links.push(Link { field: "+0x10", at: [n as u32, 0, 0], target: Ref::To(p) });
    if let ObjData::CrimeEvent(d) = &mut o.data {
        d.room = g;
    }
}

/// `CrimeEvent_add_witness` 0x723AC0: at most 6; evidence += evidence / 4; `+0x64 |= 0x10000`.
fn add_witness(w: &mut World, e: ObjId, who: ObjId) {
    let n = linked(w, e, "+0x1C").len();
    if n >= 6 {
        return;
    }
    let o = w.obj_mut(e);
    o.links.push(Link { field: "+0x1C", at: [n as u32, 0, 0], target: Ref::To(who) });
    if let ObjData::CrimeEvent(d) = &mut o.data {
        let ev = d.evidence as i32;
        d.evidence = (ev / 4 + ev) as u32;
    }
    let f = super::order_chain::flags64(w, who);
    super::order_chain::set_flags64(w, who, f | super::order_chain::WITNESS);
}

/// `Witness_scan_tile` 0x4DBD10 on tile (x, y) for the event `e`, gang `g`, context position `at` and `radius`.
/// False = stop the spiral.
fn scan_tile(w: &mut World, r: &mut PeopleRun, e: ObjId, g: u8, at: Pos, radius: i32, x: i32, y: i32) -> bool {
    if (x - i32::from(at.x)).abs() > radius || (y - i32::from(at.y)).abs() > radius {
        return false;
    }
    let Some(kind) = r.d.map.tile(x, y).map(|t| t.kind) else { return true };
    let street = kind == 0;
    if !street && (x != i32::from(at.x) || y != i32::from(at.y)) {
        return true;
    }
    let ids: Vec<ObjId> = w.tile_people.at(x as i16, y as i16).to_vec();
    for c in ids {
        if class(w, c) != 0x10 || super::order_chain::flags64(w, c) & super::order_chain::WITNESS != 0 {
            continue;
        }
        if street {
            let from = pos(w, None, c);
            let ctx = r.ctx(w);
            if !super::goals::line_of_sight(&ctx, from, at, false) {
                continue;
            }
        }
        if hostility_minus_fear(w, c, g) > witness_min(w, &r.opts) {
            add_witness(w, e, c);
        }
    }
    true
}

/// The witness search of 0x4DB700 / 0x7615F0 from the hood at `me` (tile kinds 0 / 0xC: radius `street`, from his
/// position; 1, 3..0xB: from `Building_street_door` of his position, radius `inside`). False = his tile is off the
/// map (the original returns the event right there).
fn find_witnesses(w: &mut World, r: &mut PeopleRun, e: ObjId, g: u8, me: Pos, street: i32, inside: i32) -> bool {
    let Some(kind) = r.d.map.tile(me.x.into(), me.y.into()).map(|t| t.kind) else { return false };
    let (at, radius) = match kind {
        0 | 0xC => (me, street),
        1 | 3..=0xB => {
            let mut d = me;
            crate::path::street_door(r.d.map, &mut w.rng, &mut d);
            (d, inside)
        }
        _ => return true,
    };
    let (mw, mh) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    crate::territory::ring_walk(i32::from(at.x), i32::from(at.y), mw, mh, |x, y| scan_tile(w, r, e, g, at, radius, x, y));
    true
}

/// The stealth thinning: `n` random witnesses removed, then random ones until at most 4 are left (game draws).
fn thin(w: &mut World, e: ObjId, mut n: i32) {
    while n > 0 {
        let wits = linked(w, e, "+0x1C");
        if wits.is_empty() {
            break;
        }
        n -= 1;
        let i = w.rng.below(wits.len() as i32) as usize;
        super::order_chain::remove_witness(w, e, wits[i]);
    }
    loop {
        let wits = linked(w, e, "+0x1C");
        if wits.len() <= 4 {
            break;
        }
        let i = w.rng.below(wits.len() as i32) as usize;
        super::order_chain::remove_witness(w, e, wits[i]);
    }
}

/// `CrimeEvent_announce` 0x6EFB60 (`this` = a type-0x23 object, ECX) on event `e`: when the object's grid `+0xBC`
/// has the event's block (x / 5, y / 5) and the event's `+0x14` bit 7 is clear: types 0x11 / 0x12 / 0x13 / 0x15 in
/// state 4, 0x14 in state 2, 0x17..0x1C always, 0x2D..0x39 in state 4 go into the object's list `+0x9C` (0x6F15A0:
/// before the first entry whose rank (0x6F02A0: table 0x79D558, [`crate::police_week::event_rank`]) is greater,
/// unless the event is already listed) and bit 7 is set. Returns true when it was listed.
pub fn announce(w: &mut World, o: ObjId, e: ObjId) -> bool {
    let ObjData::CrimeEvent(d) = &w.obj(e).data else { return false };
    let (kind, state, done, x, y) = (d.crime_type, d.bits_14a & 0x1F, d.bits_14c != 0, d.pos.x, d.pos.y);
    let ObjData::T23(t) = &w.obj(o).data else { return false };
    if !super::people::grid_bit(&t.grid, i32::from(x / 5), i32::from(y / 5)) || done {
        return false;
    }
    let ok = match kind {
        0x11 | 0x12 | 0x13 | 0x15 => state == 4,
        0x14 => state == 2,
        0x17..=0x1C => true,
        0x2D..=0x39 => state == 4,
        _ => false,
    };
    if !ok {
        return false;
    }
    let rank = |w: &World, r: Ref| match r.obj().map(|x| &w.obj(x).data) {
        Some(ObjData::CrimeEvent(d)) => crate::police_week::event_rank(d.crime_type),
        _ => 0,
    };
    let mine = crate::police_week::event_rank(kind);
    let mut list: Vec<Link> = w.obj(o).links.iter().filter(|l| l.field == "+0x9C").cloned().collect();
    list.sort_by_key(|l| l.at);
    if !list.iter().any(|l| l.target == Ref::To(e)) {
        let at = list.iter().position(|l| rank(w, l.target) > mine).unwrap_or(list.len());
        list.insert(at, Link { field: "+0x9C", at: [0, 0, 0], target: Ref::To(e) });
        for (k, l) in list.iter_mut().enumerate() {
            l.at[0] = k as u32;
        }
        let ob = w.obj_mut(o);
        ob.links.retain(|l| l.field != "+0x9C");
        ob.links.extend(list);
    }
    if let ObjData::CrimeEvent(d) = &mut w.obj_mut(e).data {
        d.bits_14c = 1;
    }
    true
}

/// The announce loop over game list `+0x44` (type 0x23), list order.
fn announce_all(w: &mut World, e: ObjId) {
    for o in w.lists.t23.clone() {
        announce(w, o, e);
    }
}

/// Position, victim and the rest shared by both creators: the event's tile = `Tile_anchor` of (x, y), sub-tile
/// 0x30 / 0x30, victim `+0x44` = `target`.
fn place(w: &mut World, r: &PeopleRun, e: ObjId, x: i16, y: i16, target: Option<ObjId>) {
    let (ax, ay) = tile_anchor(r.d.map, x, y);
    let o = w.obj_mut(e);
    if let ObjData::CrimeEvent(d) = &mut o.data {
        d.pos = formats::save::objects::Pos { x: ax, y: ay, f_4: 0x30, f_5: 0x30 };
    }
    o.links.retain(|l| l.field != "+0x44");
    if let Some(t) = target {
        o.links.push(Link { field: "+0x44", at: [0; 3], target: Ref::To(t) });
    }
}

fn add_suspicion(w: &mut World, id: ObjId, s: i16) {
    if let Some(h) = hood_base_mut(&mut w.obj_mut(id).data) {
        h.suspicion = (h.suspicion as i16).wrapping_add(s) as u16;
    }
}

/// `Hood_commit_crime` 0x4DB700 (`this` = `me`, a gangster / lieutenant; `p` = the loaded person when it is him,
/// for his live position / flags). Returns the new police event (None: no event).
pub fn commit(w: &mut World, r: &mut PeopleRun, p: Option<&Person>, me: ObjId, crime: Crime, target: Option<ObjId>) -> Option<ObjId> {
    if target == Some(me) {
        return None;
    }
    let group: Vec<ObjId> = w.obj(me).child_list("hoods").to_vec();
    if target.is_some_and(|t| group.contains(&t)) {
        return None;
    }
    let tclass = target.map(|t| class(w, t));
    match crime.kind {
        0x12 | 0x13 | 0x18 | 0x1B if tclass == Some(0x1C) => return None,
        0x1A if matches!(tclass, Some(0x11..=0x14)) => {
            super::people::squad_cursor_to_end(me);
            for h in std::iter::once(me).chain(group.iter().copied()) {
                if let Some(hb) = hood_base_mut(&mut w.obj_mut(h).data) {
                    hb.bits_a0 = crate::crime_events::cop_killer_add(u32::from(hb.bits_a0), 2) as u8;
                }
            }
        }
        _ => {}
    }
    let e = new_police_event(w, crime.kind)?;
    // the perpetrators loop (0x4DB963) walks `+0x114` with the shared cursor
    super::people::squad_cursor_to_end(me);
    if crime.kind == 0x15 || (0x17..=0x1C).contains(&crime.kind) {
        if let Some(gang) = w.obj(me).link("+0x74").and_then(Ref::obj) {
            // gang +0x834 += 1 (World::gang_week_crimes; History_week reads it)
            if let Some(i) = w.gangs.iter().position(|s| s.boss == gang) {
                w.gang_week_crimes[i] = w.gang_week_crimes[i].wrapping_add(1);
            }
        }
    }
    let s = w.tables.crimes.get(usize::from(crime.kind)).map_or(0, |c| c.suspicion);
    if s > 0x3B {
        let s = i16::from(crate::crime_events::crime_suspicion(s, tclass));
        for h in std::iter::once(me).chain(group.iter().copied()) {
            add_suspicion(w, h, s);
        }
    }
    let g = gang_bits(w, p, me);
    add_perp(w, e, me, g);
    for &h in &group {
        let hg = gang_bits(w, p, h);
        add_perp(w, e, h, hg);
    }
    let mine = pos(w, p, me);
    let (x, y) = match target {
        Some(t) => {
            let tp = pos(w, p, t);
            (tp.x, tp.y)
        }
        None if matches!(crime.kind, 0x19 | 0x1B | 0x1C) => (crime.x, crime.y),
        None => (mine.x, mine.y),
    };
    place(w, r, e, x, y, target);
    if !find_witnesses(w, r, e, g, mine, 5, 3) {
        return Some(e);
    }
    let stealth = super::hood_goals::hood(&w.obj(me).data).map_or(0, |h| h.skills[4]);
    let n = (i32::from(stealth) * linked(w, e, "+0x1C").len() as i32) >> 6;
    thin(w, e, n);
    announce_all(w, e);
    Some(e)
}

/// `Hood_commit_crime_simple` 0x7615F0 (`this` = `me`, e.g. a lawyer 0x1B; `p` as in [`commit`]).
pub fn commit_simple(w: &mut World, r: &mut PeopleRun, p: Option<&Person>, me: ObjId, kind: u8, target: Option<ObjId>) -> Option<ObjId> {
    let e = new_police_event(w, kind)?;
    let g = gang_bits(w, p, me);
    add_perp(w, e, me, g);
    let s = w.tables.crimes.get(usize::from(kind)).map_or(0, |c| c.suspicion);
    if s > 0x3B {
        add_suspicion(w, me, i16::from(s));
    }
    let mine = pos(w, p, me);
    let (x, y) = match target {
        Some(t) => {
            let tp = pos(w, p, t);
            (tp.x, tp.y)
        }
        None => (mine.x, mine.y),
    };
    place(w, r, e, x, y, target);
    if !find_witnesses(w, r, e, g, mine, 5, 5) {
        return Some(e);
    }
    let intel = w.obj(me).data.hood_base().map_or(0, |h| h.intelligence);
    let n = (i32::from(intel >> 2) * linked(w, e, "+0x1C").len() as i32) >> 6;
    thin(w, e, n);
    announce_all(w, e);
    Some(e)
}

/// Person slot `+0x144`(order + 4, target) of `p`: 0x1C / 0x1F [`commit`]; 0x1D his leader `+0xBC`'s slot with
/// `p`'s order (`Hood_report_kill` 0x6F9A40; None without a leader); other classes have no slot (None).
pub fn slot_144(p: &Person, w: &mut World, r: &mut PeopleRun, target: Option<ObjId>) -> Option<ObjId> {
    let crime = Crime::of(p);
    let mut me = p.id;
    for _ in 0..4 {
        match class(w, me) {
            0x1C | 0x1F => return commit(w, r, Some(p), me, crime, target),
            0x1D => me = w.obj(me).link("+0xBC").and_then(Ref::obj)?,
            _ => return None,
        }
    }
    None
}

/// The Game Rule "No squealer tips" (`GTIP`, off by default, `city_rules::CityRules::no_tips`): the
/// attitude-triggered tips of extort 0x4DD9C0, collect 0x4CD730, intimidate 0x4DE030, assault 0x4DFCB0, the
/// gangster's bribe 0x4DD6A0 and the lawyer's bribe 0x75F940 are not made, for every gang. The test comes before the
/// crime event is created, so the tip's event, its evidence (+5), its report entry (0x43AED0) and the squealer mark
/// (0x5A4780) are all skipped. Unconditional crime reports ([`slot_144`] at the assault, kill and building attacks),
/// witnesses and bystanders, existing cases and past marks are untouched. The failed building attack's tip
/// `Gangster_tip_police_on_tile` 0x4C64C0 ([`tip_on_tile`]) is the same attitude-triggered tip by the building's
/// controller and goes through [`tip`], so it is skipped too.
pub fn no_tips(w: &World) -> bool {
    w.city_rules.no_tips
}

/// What the tip sites do with a new event: evidence += 5, `LastWeekReport_add_tip` 0x43AED0 (pair {id, 0}),
/// `Actor_set_flag20` 0x5A4780(g) on the target.
fn tip_event(w: &mut World, e: ObjId, target: ObjId, g: u8) {
    let id = match &mut w.obj_mut(e).data {
        ObjData::CrimeEvent(d) => {
            d.evidence = d.evidence.wrapping_add(5);
            d.event_id
        }
        _ => return,
    };
    let b = id.to_le_bytes();
    w.game.report.pairs.push([b[0], b[1], b[2], b[3], 0, 0, 0, 0]);
    if g < 4 {
        if let Some(a) = w.obj_mut(target).data.actor_mut() {
            if let Some(byte) = a.bits_24.0.get_mut(8) {
                *byte |= 1 << g;
            }
        }
    } else {
        // Fan, gangs 4..7 (run 82 ab): the mark in `sim::gang_bits` (nothing in a game of up to four gangs)
        crate::gang_bits::tip_mark(w, target, usize::from(g));
    }
}

/// The police tip of the order acts: when `target`'s stored attitude toward `p`'s gang is above 200, slot
/// `+0x144` and, with an event, [`tip_event`]. Returns the event. Under the Game Rule `GTIP`
/// ([`no_tips`]) nothing happens: no event, no evidence, no report entry, no mark.
pub fn tip(p: &Person, w: &mut World, r: &mut PeopleRun, target: ObjId) -> Option<ObjId> {
    let g = (p.body.f_84 & 0x1F) as u8;
    if no_tips(w) || squeal(w, target, g) <= 200 {
        return None;
    }
    let e = slot_144(p, w, r, Some(target))?;
    tip_event(w, e, target, g);
    Some(e)
}

/// The lawyer's tip (0x75F940 / 0x75E...: a refused bribe of a squealer): as [`tip`] with [`commit_simple`] (the
/// lawyer himself, his order's type).
pub fn tip_simple(p: &Person, w: &mut World, r: &mut PeopleRun, target: ObjId) -> Option<ObjId> {
    let g = (p.body.f_84 & 0x1F) as u8;
    if no_tips(w) || squeal(w, target, g) <= 200 {
        return None;
    }
    let kind = p.order.as_ref().map_or(0, |o| o.f_10);
    let e = commit_simple(w, r, Some(p), p.id, kind, Some(target))?;
    tip_event(w, e, target, g);
    Some(e)
}

/// `Gangster_tip_police_on_tile` 0x4C64C0(place): a building tile (kind 1..10) with a controller (slot `+0xA8`)
/// whose stored attitude toward the gangster's gang is above 200: [`tip`] on the controller.
pub fn tip_on_tile(p: &Person, w: &mut World, r: &mut PeopleRun, x: i16, y: i16) -> Option<ObjId> {
    let view = super::tile_virtuals::WorldTiles { w, map: r.d.map };
    let kind = super::tile_virtuals::kind_20(&view, x.into(), y.into())?;
    if !(1..=10).contains(&kind) {
        return None;
    }
    let ctrl = super::tile_virtuals::controller_a8(&view, x.into(), y.into())?;
    tip(p, w, r, ctrl)
}
