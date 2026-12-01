// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gang_ai_meetings` 0x6D6390 (the last step of a computer gang's turn) with `Lieutenant_call_meeting` 0x49C1A0
//! and the AI placement 0x49CA80 (helper "run10_meetings", 2026-10-28; spec: docs/systems/weekly_stubs.md, last
//! section).
//!
//! - The meeting places are the distinct lieutenant positions `+0x250` (`World::lieutenant_at`, compared with
//!   `Pos_equal` 0x6090F0: x, y and the two sub-tile bytes) in list `+0xFC` order; each place gets a 0xC-byte entry
//!   `{u32 slot = 0, Pos}`.
//! - Per place, per lieutenant at it (list order), 0x49C1A0(entry):
//!   1. computer gang (`GangIsAi` of his `+0x84 & 0x1F`): 0x49CA80 — his position is spread (0x60DD60(12, gang))
//!      and set (`Civilian_set_pos` 0x5D1E50, vtable `+4`); his squad `+0x114` gets that same position; each
//!      gangster of `+0x1C0` gets his own spread from the lieutenant's new position, the gangster's squad the
//!      gangster's.
//!   2. each hood of his squad: an order (a new 0x70-byte `Order_ctor` with type byte `+0x10` = 4 when he has none),
//!      a stop goal `GoalList_push_stop(0, slot)` at the head (wait `slot` ticks) and vtable `+0x80`; the same for
//!      the lieutenant; `slot += 0x10`.
//!   3. each gangster: his squad as in 2, then the gangster's order / stop goal — but vtable `+0x80` is called on
//!      the **lieutenant** again (`MOV ECX,EDI` at 0x49C493; the gangster's stop goal is not started: original
//!      quirk), `slot += 0x10`.
//!
//! `0x60DD60` (thiscall pos, radius, gang): up to 1000 times `0x60B040(radius)` from the current position
//! (cumulative), until the tile there is controlled (`+0x58`) or owned (`+0x60`) by the gang.
//! vtable `+0x80`: `Hood_start_goal` 0x6F65C0 for 0x1C / 0x1D / 0x1F, `Person_start_goal` 0x5D7110 for 0x1A
//! (VtSlot, 2026-10-28).
//!
//! Squad / gangster branches emulator-verified (run 23e, EmuMeet `K` list-header writes; tests
//! `meetings_week25_gang2_squads_golden`, `meetings_week25_gang0_squads_golden`): draw count, seed, positions,
//! order ids (push order: squad, lieutenant, per gangster his squad then him) and stop ticks equal; the gangsters'
//! own goals stay unstarted (the `+0x80`-on-the-lieutenant quirk) in the original too.

use crate::behaviour::Pos;
use crate::tick::people::{self, PeopleRun};
use crate::world::{ObjId, World};

/// Lieutenant `+0x250` (absent: the `Pos_ctor` 0x606340 default (−1, −1, 0x30, 0x30) of `Hood1F_ctor` 0x48C950;
/// the loader does not read the field: run 35 L4, emulator "plansx" of an untouched gang after a load).
pub fn place_of(w: &World, lt: ObjId) -> Pos {
    w.lieutenant_at.get(&lt).copied().unwrap_or(Pos { x: -1, y: -1, sx: 0x30, sy: 0x30 })
}

/// The distinct meeting places of the lieutenants, in first-seen order.
pub fn meeting_places(w: &World, lts: &[ObjId]) -> Vec<Pos> {
    let mut out: Vec<Pos> = Vec::new();
    for &l in lts {
        let p = place_of(w, l);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// What one run did (for the week report / tests).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meetings {
    pub places: usize,
    /// (person, stop ticks) in the order the stop goals were pushed.
    pub stops: Vec<(ObjId, i16)>,
    /// New order objects made.
    pub new_orders: usize,
}

/// `Gang_ai_meetings` 0x6D6390 on gang object `gang` (`ai`: `GangIsAi` of the gang slot).
pub fn gang_ai_meetings(w: &mut World, r: &mut PeopleRun, gang: ObjId, ai: bool) -> Meetings {
    let lts = w.obj(gang).child_list("t1f_a").to_vec();
    let places = meeting_places(w, &lts);
    let mut out = Meetings { places: places.len(), ..Default::default() };
    for place in places {
        let mut slot: u32 = 0;
        for &lt in &lts {
            if place_of(w, lt) == place {
                call_meeting(w, r, lt, &mut slot, ai, &mut out);
            }
        }
    }
    out
}

/// [`gang_ai_meetings`] in the weekly turn: the tick data of a fresh `TickState` (map of the world; the people
/// animations of the World's assets, [`crate::world::GameAssets::people_anims`], as the original has them loaded at
/// start-up: they only set the stop goal's direction / frame, never the number of draws; without the sprite file
/// the stand-in table), the order serial from the World's global 0x79D59C (`World::order_serial`, written back).
///
/// Order serial rule (run 22n, EmuMeet on Week 25.011): after a load 0x79D59C is the value the last loaded order
/// head stored (`crate::tick::run::last_order_id`: 22886 there); each new meeting order (`Order_ctor`) takes the
/// serial and post-increments it, in the order the stop goals are pushed: gang 1's 7 lieutenants get ids 22886..22892,
/// gang 2's 12 get 22886..22897 (each run on the fresh load).
pub fn run_on_world(w: &mut World, gang: ObjId, ai: bool) -> Meetings {
    let st = crate::tick::TickState::new(w);
    run_with(w, gang, ai, st)
}

/// [`run_on_world`] with a given tick state (tests: with the people sprites).
pub fn run_with(w: &mut World, gang: ObjId, ai: bool, mut st: crate::tick::TickState) -> Meetings {
    let crate::tick::TickState { map, anims, actions, sin, stubs, next_order_id, opts, unsaved, markers, vehicle_anims, .. } = &mut st;
    let d = crate::tick::people::TickData { map, anims, actions, sin, vehicle_anims };
    *next_order_id = w.order_serial;
    let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
    let m = gang_ai_meetings(w, &mut r, gang, ai);
    w.order_serial = *r.next_order_id;
    m
}

fn list(w: &World, o: ObjId, name: &str) -> Vec<ObjId> {
    w.obj(o).child_list(name).to_vec()
}

/// `Lieutenant_call_meeting` 0x49C1A0.
fn call_meeting(w: &mut World, r: &mut PeopleRun, lt: ObjId, slot: &mut u32, ai: bool, out: &mut Meetings) {
    crate::draw_probe::mark_obj(0x49C1A0, w, lt);
    if ai {
        crate::draw_probe::mark_obj(0x49CA80, w, lt);
        place_people(w, r, lt);
    }
    for h in list(w, lt, "hoods") {
        meet_order(w, r, h, *slot, out);
        start(w, r, h);
    }
    meet_order(w, r, lt, *slot, out);
    start(w, r, lt);
    *slot = slot.wrapping_add(0x10);
    for c in list(w, lt, "type1c") {
        for h in list(w, c, "hoods") {
            meet_order(w, r, h, *slot, out);
            start(w, r, h);
        }
        meet_order(w, r, c, *slot, out);
        start(w, r, lt); // original: vtable +0x80 of the lieutenant, not of the gangster
        *slot = slot.wrapping_add(0x10);
    }
}

/// An order of type 4 when he has none, then `GoalList_push_stop(0, slot)` (a stop goal of `slot` ticks at the head).
fn meet_order(w: &mut World, r: &mut PeopleRun, id: ObjId, slot: u32, out: &mut Meetings) {
    let Some(mut p) = r.load(w, id) else { return };
    if p.order.is_none() {
        let mut h = people::new_order(r.next_order_id);
        h.f_10 = 4;
        p.order = Some(h);
        out.new_orders += 1;
    }
    crate::patrol::officer::push_stop(&mut p, 0, slot as i16);
    out.stops.push((id, slot as i16));
    r.store(w, &p);
}

/// Vtable `+0x80`.
fn start(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(mut p) = r.load(w, id) else { return };
    match w.obj(id).class.type_id() {
        Some(0x1C | 0x1D | 0x1F) => {
            crate::draw_probe::mark_obj(0x6F65C0, w, id);
            crate::tick::hood_goals::start_goal(&mut p, w, r)
        }
        _ => {
            r.stubs.hit("Gang_ai_meetings: vtable +0x80 of a person that is not a 0x1C / 0x1D / 0x1F");
            return;
        }
    }
    r.store(w, &p);
}

/// The gang slot `+0x84 & 0x1F` of a hood.
fn gang_byte(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.hood_base().map_or(0xFF, |h| (h.flags & 0x1F) as u8)
}

fn pos_of(w: &World, id: ObjId) -> Option<Pos> {
    let e = w.obj(id).data.entity()?;
    Some(Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

/// 0x49CA80: the lieutenant, his squad, his gangsters and their squads are put near the lieutenant's position.
fn place_people(w: &mut World, r: &mut PeopleRun, lt: ObjId) {
    let g = gang_byte(w, lt);
    let Some(mut pos) = pos_of(w, lt) else { return };
    spread(w, r.d.map, &mut pos, 0xC, g);
    set_pos(w, r, lt, pos);
    for h in list(w, lt, "hoods") {
        set_pos(w, r, h, pos);
    }
    let Some(base) = pos_of(w, lt) else { return };
    for c in list(w, lt, "type1c") {
        let mut p = base;
        spread(w, r.d.map, &mut p, 0xC, g);
        set_pos(w, r, c, p);
        for h in list(w, c, "hoods") {
            set_pos(w, r, h, p);
        }
    }
}

/// 0x60DD60(radius, gang) on `pos`: `0x60B040(radius)` from the current position until the tile there is
/// controlled (`+0x58`) or owned (`+0x60`) by gang `g`, at most 1000 times. Run 82 f: the kind-8 anchors (a place map
/// and a tile index of the whole city) are built once for the tries, not once per try (the tries change only the
/// random number; the same draws and result; on a Huge city each build cost ≈ 1.5 ms, 1000 tries ≈ 1.5 s).
pub fn spread(w: &mut World, map: &crate::map::Map, pos: &mut Pos, radius: i32, g: u8) {
    let k8 = crate::population_week::Kind8Anchors::new(w);
    let mut n = 0;
    loop {
        n += 1;
        crate::gang_ai_handlers7::pos_random_near_k8(w, map, &k8, pos, radius);
        let t = crate::building_window::tile_index(w, pos.x, pos.y);
        if n >= 1000 {
            return;
        }
        let Some((bi, k)) = t else { continue };
        if crate::tile_sale::controlled_by_gang(w, bi, k, g) || owned_by_gang(w, bi, k, g) {
            return;
        }
    }
}

/// Tile virtual `+0x60` 0x61FCA0: kind 1..10 and the owner (`+0x30`) has gang index `g`.
fn owned_by_gang(w: &World, bi: usize, k: usize, g: u8) -> bool {
    let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
    let kind = w.game.city.blocks[bi].tiles[k].base.b_7;
    if !(1..=10).contains(&kind) {
        return false;
    }
    let owner = w.tile_links.find(bi, k).and_then(|l| l.f_30.obj());
    owner.is_some_and(|o| crate::actions::gang_index(w, o) == g)
}

/// `Civilian_set_pos` 0x5D1E50 (vtable `+4`): nothing in life state 3; no tile there → `+0x6C` = 0x36 (not moved);
/// else `+0x6C` = 0x29 on a building tile (kind ≠ 0), the tile's street kind `+0x29` on a street, and
/// `Entity_set_pos` 0x7125C0 (position, tile list: off the old tile, at the **head** of the new one, also when it is
/// the same tile; run 70 d, emulator: Week 25.011 chain week 10 after the processing, (127, 147): lieutenant 0x1DD1 and
/// gangster 0x13AC, placed on the tile they already stood on, are listed before three other lieutenants there).
fn set_pos(w: &mut World, r: &mut PeopleRun, id: ObjId, pos: Pos) {
    let Some(mut p) = r.load(w, id) else { return };
    if p.body.life == 3 {
        return;
    }
    match r.d.map.tile(i32::from(pos.x), i32::from(pos.y)) {
        None => p.body.tile_kind = 0x36,
        Some(t) => {
            p.body.tile_kind = if t.kind != 0 { 0x29 } else { t.street_kind };
            p.body.pos = pos;
        }
    }
    r.store(w, &p);
    if r.d.map.tile(i32::from(pos.x), i32::from(pos.y)).is_some() {
        w.place_on_map(id);
    }
}
