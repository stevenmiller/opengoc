// SPDX-License-Identifier: GPL-3.0-or-later
//! Hoods looking around and fighting on the world, and the people's dying (docs/systems/behaviour.md section 13):
//!
//! - `Hood_look_at_tile` 0x6F69A0, `Hood_look_around` 0x6F6B10, `Hood_look_ahead` 0x6F6BE0, `Hood_add_seen`
//!   0x6F66E0 on the tiles' entity lists ([`crate::world::TilePeople`]);
//! - `Hood_find_enemy` 0x6F76B0 (re-target around a given person, prune, look, judge, nearest);
//! - the hood's shoot goal (kind 3 of `Hood_tick` 0x6F22D0) with `Hood_set_shoot_phase` 0x6F63F0, `Hood_can_shoot`
//!   0x6F97A0 and `Hood_shoot` 0x6F7490 ([`crate::combat::shoot`]);
//! - slot `+0x30` (die): `Hood_die` 0x6F84B0 / `HoodBase_die` 0x4633F0 / `Person_die` 0x5DB940, and
//!   `Person_begin_dying` 0x5DB7A0;
//! - the die goal (kind 4) of `Hood_tick` and `Civilian_behave` 0x5D2740, the fire goal (kind 9) of
//!   `Civilian_behave`, the vehicle goal (kind 10: get in / ride / get out) of `Hood_tick`, `HoodBase_tick`,
//!   `Hood1C_tick` and `Civilian_behave`.
//!
//! Book-keeping without random numbers (week report 0x438480 / 0x4386E0 / 0x43AB60, messages slot `+0x5C`, the
//! alarm slot `+0x88`) are counted stubs; the log makers 0x480530 "DEAD!", 0x481000 and 0x480700 are made.

use super::goals::{self, Goal};
use super::people::{self, handle, obj_of, Person, PeopleRun};
use crate::behaviour::{self, Pos, SeenPerson};
use crate::patrol::engine;
use crate::patrol::notice::SeenList;
use crate::patrol::officer;
use crate::world::{GameList, ObjData, ObjId, World};
use formats::save::objects::person::Hood;

// ------------------------------------------------------------------------------------------------------------
// World access
// ------------------------------------------------------------------------------------------------------------

/// The hood record (`+0xAC` skills, `+0xC4` weapon) of the classes 0x1C / 0x1D / 0x1F.
pub fn hood(d: &ObjData) -> Option<&Hood> {
    match d {
        ObjData::Hood(h) => Some(h),
        ObjData::T1C(t) => Some(&t.base),
        ObjData::T1F(t) => Some(&t.base.base),
        _ => None,
    }
}

pub fn hood_mut(d: &mut ObjData) -> Option<&mut Hood> {
    match d {
        ObjData::Hood(h) => Some(h),
        ObjData::T1C(t) => Some(&mut t.base),
        ObjData::T1F(t) => Some(&mut t.base.base),
        _ => None,
    }
}

pub(crate) fn weapon(w: &World, id: ObjId) -> u8 {
    hood(&w.obj(id).data).map_or(0, |h| h.weapon)
}

fn is_hood_type(class: u8) -> bool {
    (0x1A..0x20).contains(&class)
}

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn pos_of(w: &World, id: ObjId) -> Option<Pos> {
    let e = w.obj(id).data.entity()?;
    Some(Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 })
}

fn alive(w: &World, id: ObjId) -> bool {
    !w.is_removed(id) && w.obj(id).data.life_state() == Some(0)
}

fn flags_84(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.hood_base().map_or(0, |h| h.flags)
}

/// The seen bytes `+0x5C..+0x5F` of a person.
fn seen_bytes(w: &World, id: ObjId) -> [u8; crate::gang_slots::MAX_GANGS] {
    w.obj(id).data.civilian().map_or([0; crate::gang_slots::MAX_GANGS], |c| c.seen_by_gang.bytes())
}

fn set_seen_byte(w: &mut World, id: ObjId, g: u8, v: u8) {
    if usize::from(g) >= w.gang_bytes() {
        return;
    }
    if let Some(c) = people::civ_mut(&mut w.obj_mut(id).data) {
        c.seen_by_gang[usize::from(g)] = v;
    }
}

fn gang_data_mut(w: &mut World, g: u8) -> Option<&mut formats::save::objects::person::Gang> {
    let id = w.gangs.get(usize::from(g))?.boss;
    match &mut w.obj_mut(id).data {
        ObjData::Gang(d) => Some(d),
        _ => None,
    }
}

/// Slot `+0x98(g)` ("gang g sees me"): every person `+0x5C + g` = 0xA6 (0x5D24F0); the hood classes
/// (0x462720) also count it in the gang: `+0x520` + 1, and `+0x524` + 1 when the hood stands in gang g's area
/// (`+0x98` = g).
pub fn seen_by_gang(w: &mut World, id: ObjId, g: u8) {
    if usize::from(g) >= w.gang_bytes() {
        // not reachable (run 49 a): the slot's callers pass a gang 0..3: Hood_add_seen 0x6F66E0 returns first for a
        // gangless looker (+0x84 & 0x1F = 0xF) and passes the low byte of +0x84 & ~0xE0; Actor_on_message 0x5A3C90
        // passes the tile owner's +0xF8; 0x5D24F0 / 0x462720 take the argument as a byte
        return;
    }
    if p_people_seen(w, id) {
        set_seen_byte(w, id, g, 0xA6);
    }
    if is_hood_type(class_of(w, id)) {
        let in_area = w.obj(id).data.hood_base().is_some_and(|h| h.f_98 == g);
        if let Some(d) = gang_data_mut(w, g) {
            d.f_520 = d.f_520.wrapping_add(1);
            if in_area {
                d.f_524 = d.f_524.wrapping_add(1);
            }
        }
    }
}

fn p_people_seen(w: &World, id: ObjId) -> bool {
    w.obj(id).data.civilian().is_some()
}

/// Slot `+0x94(g)` ("gang g lost me"): nothing for civilians (0x5D24E0); the hood classes (0x462620) undo the
/// counting of [`seen_by_gang`] (`+0x520` − 1, `+0x524` − 1 in the area). The seen byte stays.
pub fn unseen_by_gang(w: &mut World, id: ObjId, g: u8) {
    if usize::from(g) >= w.gang_bytes() || !is_hood_type(class_of(w, id)) {
        return;
    }
    let in_area = w.obj(id).data.hood_base().is_some_and(|h| h.f_98 == g);
    if let Some(d) = gang_data_mut(w, g) {
        d.f_520 = d.f_520.wrapping_sub(1);
        if in_area {
            d.f_524 = d.f_524.wrapping_sub(1);
        }
    }
}

/// The seen list `+0x2C` / count `+0x28` bits 5–6 (the saved links; the count = the number of saved ids).
fn seen_list(w: &World, id: ObjId) -> SeenList<ObjId> {
    officer::seen(w, id)
}

fn set_seen_list(w: &mut World, id: ObjId, s: &SeenList<ObjId>) {
    officer::set_seen(w, id, s);
}

fn line_of_sight(w: &mut World, r: &mut PeopleRun, from: Pos, to: Pos) -> bool {
    let ctx = r.ctx(w);
    goals::line_of_sight(&ctx, from, to, false)
}

/// Slot `+0x44` of the looker on person `t`: plain hoods 0x6F6660 (alive, |dx| < 10 and |dy| < 10 tiles, line of
/// sight); gangsters / lieutenants 0x4DCC10 the same unless they run a business (`+0x150` bit 0: 0x5A4000, alive
/// and |dx|, |dy| < 4); 0x1A / 0x1B 0x5A4000.
pub fn can_see(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    let Some(tp) = pos_of(w, t) else { return false };
    let (dx, dy) = ((i32::from(tp.x) - i32::from(p.body.pos.x)).abs(), (i32::from(tp.y) - i32::from(p.body.pos.y)).abs());
    let near_only = match p.body.class {
        0x1D => false,
        0x1C | 0x1F => business_running(w, p.id),
        _ => true,
    };
    if !alive(w, t) {
        return false;
    }
    if near_only {
        return dx < 4 && dy < 4;
    }
    dx < 10 && dy < 10 && line_of_sight(w, r, p.body.pos, tp)
}

/// `+0x150` bit 0 (a gangster / lieutenant running his own business: `Order_own_business_step` 0x4CC070 phase 2
/// sets it; the tick's `Hood1C_tick` branch reads the same byte). Run 50 b: was a stub returning 0;
/// `Gangster_can_see` 0x4DCC10 (31 bytes, vt `+0x44` of 0x77EF60 / 0x77E848) is `0x5A4000` with the bit, else 0x6F6660.
fn business_running(w: &World, id: ObjId) -> bool {
    match &w.obj(id).data {
        ObjData::T1C(t) => t.b_0 & 1 != 0,
        ObjData::T1F(t) => t.base.b_0 & 1 != 0,
        _ => false,
    }
}

// ------------------------------------------------------------------------------------------------------------
// Looking around
// ------------------------------------------------------------------------------------------------------------

/// What the hood's look-around found out (for the tests and the report).
#[derive(Debug, Default, Clone)]
pub struct LookLog {
    pub tiles: Vec<(i16, i16)>,
}

/// GB4's original linked check only reports true while the seen byte is zero; the fix trusts the linked list itself.
fn gb4_linked(linked: bool, seen_zero: bool, fix_gb4: bool) -> bool {
    linked && (fix_gb4 || seen_zero)
}

#[cfg(test)]
mod gb4_tests {
    use super::*;

    #[test]
    fn duplicate_seen_entry_is_originally_readded_but_fix_blocks_it() {
        assert!(!gb4_linked(true, false, false));
        assert!(gb4_linked(true, false, true));
        assert!(!gb4_linked(false, false, true));
    }
}

/// `Hood_add_seen` 0x6F66E0 (behaviour.md "Noticing enemies"; the line of sight gates every case, checked in
/// the disassembly: 0x6F6727 jumps to the end).
pub fn add_seen(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId, list: &mut SeenList<ObjId>) {
    let g = (p.body.f_84 & 0x1F) as u8;
    if g == 0xF || t == p.id || !alive(w, t) {
        return;
    }
    // slot +0x40 "already linked": hoods 0x6F6AC0 only while the target's seen byte for our gang is 0 (so a
    // person our gang has seen lately is added again — the list fills with repeats); 0x1A / 0x1B 0x5A4060.
    let linked = list.listed().any(|q| q == t);
    let linked = if matches!(p.body.class, 0x1C | 0x1D | 0x1F) {
        gb4_linked(linked, seen_bytes(w, t)[usize::from(g)] == 0, r.opts.fix_gb4)
    } else {
        linked
    };
    if linked {
        return;
    }
    let Some(tp) = pos_of(w, t) else { return };
    if !line_of_sight(w, r, p.body.pos, tp) {
        return;
    }
    let sh = officer::shooting_at(w, t);
    // decompile 0x6F66E0 (`param_2[0x15]`, head goal `+5` == 3, `+8` != 0): besides his `+0xB4`, the seen person's OWN head goal must be a shot (kind 3) with a target; a
    // gangster / lieutenant whose `+0xB4` answers for one of his hoods (0x4E0A20) gives no message (run 82 l)
    let own_shot = officer::view(w, t).is_some_and(|v| v.has_order && matches!(v.head, Some((3, h)) if h != 0));
    if sh != 0xF && sh != -1 && sh != i32::from(g) && own_shot {
        crate::message_log::fight(w, p.id, p.body.f_84, crate::message_log::pos_of(w, t).unwrap_or(p.body.pos));
    }
    let tclass = class_of(w, t);
    let add = if sh == i32::from(g) {
        true
    } else if !matches!(tclass, 0x1C | 0x1D | 0x1F) {
        // added only with game +0x23EC set; not reachable (run 47 V): App_start_game 0x72BCFB copies it from byte
        // 0x7C0070, toggled only by control 1042, the gangsters-shooting switch, of the Startup dialog 0x6A (dialog proc
        // 0x72E4BB), a check box without WS_VISIBLE (style 0x40010003) in the exe's resources
        false
    } else {
        let tf = flags_84(w, t);
        let tg = (tf & 0x1F) as u8;
        if tg == 0xF || tg == g || (tf >> 8) & (1 << g) & 0xF == 0 {
            false
        } else {
            let stealth = hood(&w.obj(t).data).map_or(0, |h| h.skills[4]);
            let intel = w.obj(p.id).data.hood_base().map_or(0, |h| h.intelligence);
            if behaviour::spots_enemy_hood(&mut w.rng, stealth, intel) {
                if seen_bytes(w, t)[usize::from(g)] == 0 {
                    if g != 0xF {
                        crate::message_log::seen(w, p.id, p.body.f_84, t);
                    }
                    report_spotted(w, r.next_order_id, p.id, t, None);
                    // `g_game +0x210 == hood +0x74` (decompile 0x6F66E0); no match after bug GX9 (run 51 h)
                    let local = crate::player_pointer::local_gang(w);
                    if local.is_some() && officer::link_obj(w, p.id, "+0x74") == local {
                        // Speech_say with the CRT rand: "Enemyspotted1/2" (rand % 2 + 2)
                        super::sounds::human_say1(w, true, p.id, p.body.pos, super::sounds::Ph::Rand(2, 2));
                    }
                }
                true
            } else {
                false
            }
        }
    };
    if add {
        list.add(t, r.opts.fix_gb2);
        seen_by_gang(w, t, g);
    }
}

/// `Hood_look_at_tile` 0x6F69A0: on a street tile (kind 0) every entity of the tile's list, head first — type
/// ≥ 0x10 directly, the passengers (`+0x28`, type ≥ 0x10) of a truck / car (0x0C / 0x0D).
pub fn look_at_tile(p: &Person, w: &mut World, r: &mut PeopleRun, x: i16, y: i16, list: &mut SeenList<ObjId>) {
    if !r.d.map.tile(x.into(), y.into()).is_some_and(|t| t.kind == 0) {
        return;
    }
    let ents = w.tile_people.at(x, y).to_vec();
    for e in ents {
        let k = class_of(w, e);
        if k < 0x10 {
            if k == 0x0C || k == 0x0D {
                let mut ps: Vec<(u32, ObjId)> =
                    w.obj(e).links.iter().filter(|l| l.field == "+0x28").filter_map(|l| Some((l.at[1], l.target.obj()?))).collect();
                ps.sort_by_key(|x| x.0);
                for (_, q) in ps {
                    if class_of(w, q) > 0xF {
                        add_seen(p, w, r, q, list);
                    }
                }
            }
        } else {
            add_seen(p, w, r, e, list);
        }
    }
}

/// The seen byte `+0x5C + g` of `t` for gang g (a gangless looker, g = 0xF, would read `+0x6B`, the top byte of the
/// held-object pointer `+0x68`; 0 here). Not reachable (run 49 a4): the searchers are gangsters / lieutenants on an
/// order (gang 0..3 in all 4 saves), their squad hoods (same gang, `squad_walk`) and detectives / FBI leaders on a
/// tail goal, whose `+0x84 & 0x1F` is 0 (all 0x11..0x14 of the 4 saves); hoods for hire (0xF) have no order.
fn seen_byte(w: &World, t: ObjId, g: u8) -> u8 {
    seen_bytes(w, t).get(usize::from(g)).copied().unwrap_or(0)
}

/// `LastWeekReport_spotted` 0x4386E0(spotter, target, order) on the report (global 0x7C0038), as called by the
/// hood's look-around 0x6F66E0 and search 0x6F6EB0 with no order (0x6F66E0: `PUSH 0` / `PUSH ESI` / `PUSH EDI` at
/// 0x6F68F5, disassembly run 50 a; like the four calls of 0x6F6EB0): nothing when the spotter has no boss / gang `+0x74`; for the local
/// player's gang (`+0x84 & 0x1F` = game `+0x505`) a new entry kind 2, `+0` = the spotter's id, `+0xD` / `+0xE` =
/// the target's tile x / y (low bytes), buffer {no object, the target's id}; another gang without an order makes
/// nothing. No random draws, but with a `+0x74` the report object `ReportObject_ctor(0, 1)` 0x566900 is always
/// made first and takes the next order id (global 0x79D59C), also when it is dropped.
/// With an order (`Gangster_on_message` 0x4C9A60 code 0x14: the other gang's man's order head, route `+4`): an
/// existing kind-2 entry whose object has the order's id (`+0`) → nothing more; else the object gets a copy of the
/// order (`Order_copy` 0x567220) and goes into the local gang's entry. Its `+0x18` target is copied from the
/// spotted person's current order `+0x1C` link (saved as `refs.report`); for another gang a kind-0x15 entry (`+0` = 0,
/// no data; the object is freed).
/// Verified (emulator, `spot_order_golden`, 13 cases): `Order_copy` 0x567220 copies `+0` / `+2`, so the report
/// object keeps the order's own ids; the new object's id is drawn first (one id with or without an order).
pub fn report_spotted(w: &mut World, next_order_id: &mut i16, spotter: ObjId, target: ObjId, order: Option<&formats::save::objects::person::RouteHead>) {
    use formats::save::report::{Entry, EntryData};
    if officer::link_obj(w, spotter, "+0x74").is_none() {
        return;
    }
    let _object_id = super::people::new_order(next_order_id); // ReportObject_ctor(0, 1)
    if let Some(o) = order {
        let dup = w.game.report.entries.iter().any(|e| {
            e.kind == 2 && matches!(&e.data, EntryData::OptObject { object: Some(ob), .. } if ob.w_0 == o.f_04 as u16)
        });
        if dup {
            return;
        }
    }
    let g = w.obj(spotter).data.hood_base().map_or(0xF, |h| h.flags & 0x1F);
    if !w.human_actor(g as u8) {
        if order.is_some() {
            w.game.report.entries.push(Entry { kind: 0x15, v0: 0, data: EntryData::Empty });
        }
        return;
    }
    let id = w.obj(spotter).data.actor().map_or(0, |a| a.game_id);
    let Some(e) = w.obj(target).data.entity() else { return };
    let (d, e8) = (crate::map_size::coord_of(e.pos.x).0, crate::map_size::coord_of(e.pos.y).0);
    let tid = w.obj(target).data.actor().map_or(0, |a| a.game_id);
    let object = order.map(|o| {
        let mut ob = super::gangster_die::report_object(o);
        ob.flags = o.bits_0c;
        ob
    });
    let object_target = order.and_then(|_| crate::patrol::officer::link_obj(w, target, "route.+0x1C"));
    w.game.report.entries.push(Entry { kind: 2, v0: id, data: EntryData::OptObject { object, v4: tid, d, e: e8 } });
    if let Some(t) = object_target {
        let k = (w.game.report.entries.len() - 1) as u32;
        w.game_links.push(crate::world::Link { field: "report.object", at: [k, 0, 0], target: crate::world::Ref::To(t) });
    }
}

static FIX_GB6: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Let an earlier gang sighting suppress only the report, as it does for passengers.
pub fn set_fix_gb6(on: bool) {
    FIX_GB6.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// What `Hood_search_tile` 0x6F6EB0 does with the wanted person `t` once it met him on the tile (directly or as a
/// passenger): nothing (None: go on) unless he is alive, not linked (slot `+0x40`) and in the line of sight. Then
/// by his class: 0x1A / 0x1B / 0x1E found (unseen by the looker's gang: crime witness 0x481000 and report
/// 0x4386E0, stubs); 0x1C / 0x1D / 0x1F one draw, found when `rand() % 63 + intelligence (+0x80) > stealth
/// (+0xB0)` — on foot only while his seen byte for the gang is 0 (a gang that saw him lately does not find him on
/// foot; in a car the byte only gates the reports); any other class found.
fn search_hit(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId, passenger: bool) -> bool {
    let g = (p.body.f_84 & 0x1F) as u8;
    // slot +0x40 (0x6F6AC0: in the seen list and seen byte 0) is false here: [`search`] returned listed people
    let los = alive(w, t) && pos_of(w, t).is_some_and(|tp| line_of_sight(w, r, p.body.pos, tp));
    let stealth = hood(&w.obj(t).data).map_or(0, |h| h.skills[4]);
    let intel = w.obj(p.id).data.hood_base().map_or(0, |h| h.intelligence);
    let (class, seen) = (class_of(w, t), seen_byte(w, t, g));
    let allow_seen = passenger || FIX_GB6.load(std::sync::atomic::Ordering::Relaxed);
    let (found, report) = search_accepts(class, allow_seen, alive(w, t), los, seen, stealth, intel, &mut w.rng);
    if report {
        if g != 0xF {
            crate::message_log::seen(w, p.id, p.body.f_84, t);
        }
        report_spotted(w, r.next_order_id, p.id, t, None);
    }
    found
}

/// The decision of [`search_hit`] without the world: (found, reported). Alive, line of sight, then by class:
/// 0x1A / 0x1B / 0x1E found; 0x1C / 0x1D / 0x1F one draw (`rand() % 63 + intelligence > stealth`), on foot found
/// only with seen byte 0 unless `allow_seen` (passengers and the GB6 opt-in). Other classes are found.
/// A report still requires a zero seen byte and a class in 0x1A..0x1F. Original verified in 192 runs.
#[allow(clippy::too_many_arguments)]
pub fn search_accepts(class: u8, allow_seen: bool, alive: bool, los: bool, seen: u8, stealth: u8, intel: u8, rng: &mut crate::rng::GameRng) -> (bool, bool) {
    if !alive || !los {
        return (false, false);
    }
    match class {
        0x1A | 0x1B | 0x1E => (true, seen == 0),
        0x1C | 0x1D | 0x1F => {
            if !behaviour::spots_enemy_hood(rng, stealth, intel) {
                return (false, false);
            }
            (seen == 0 || allow_seen, seen == 0)
        }
        _ => (true, false),
    }
}

/// The walk of `Hood_search_tile` 0x6F6EB0 over a tile's entities (head first: (id, class, passengers in list
/// order)): the wanted one himself, or a passenger of a truck / car (0x0C / 0x0D) that is the wanted one; each
/// meeting asks `hit(passenger)`; the first yes ends the walk.
pub fn search_walk<T: Copy + Eq>(ents: &[(T, u8, Vec<T>)], wanted: T, hit: &mut dyn FnMut(bool) -> bool) -> bool {
    for (e, class, ps) in ents {
        if *e == wanted {
            if hit(false) {
                return true;
            }
        } else if matches!(class, 0x0C | 0x0D) {
            for q in ps {
                if *q == wanted && hit(true) {
                    return true;
                }
            }
        }
    }
    false
}

/// `Hood_search_tile` 0x6F6EB0 (x, y, wanted): on a street tile (kind 0) the tile's entities head first; the
/// wanted person himself, or the passengers (`+0x28`) of a truck / car (0x0C / 0x0D). See [`search_hit`].
fn search_tile(p: &Person, w: &mut World, r: &mut PeopleRun, x: i16, y: i16, t: ObjId) -> bool {
    if !r.d.map.tile(x.into(), y.into()).is_some_and(|tl| tl.kind == 0) {
        return false;
    }
    let ents: Vec<(ObjId, u8, Vec<ObjId>)> = w
        .tile_people
        .at(x, y)
        .iter()
        .map(|&e| {
            let mut ps: Vec<(u32, ObjId)> =
                w.obj(e).links.iter().filter(|l| l.field == "+0x28").filter_map(|l| Some((l.at[1], l.target.obj()?))).collect();
            ps.sort_by_key(|x| x.0);
            (e, class_of(w, e), ps.into_iter().map(|x| x.1).collect())
        })
        .collect();
    search_walk(&ents, t, &mut |passenger| search_hit(p, w, r, t, passenger))
}

/// Slot `+0xBC(a, b, wanted)` of hoods 0x1C / 0x1D / 0x1F, `Hood_search` 0x6F7230: the wanted person when he is
/// in the seen list `+0x2C`; else [`search_tile`] on the hood's tile and the rings 1..9 around it (the order of
/// [`behaviour::look_around_order`]); `a`, `b` are not used. With no wanted person (the scan goal passes 0)
/// nothing can match: never found, no draws (BUGS.md GB5).
pub fn search(p: &Person, w: &mut World, r: &mut PeopleRun, wanted: Option<ObjId>) -> Option<ObjId> {
    let t = wanted?;
    if seen_list(w, p.id).listed().any(|q| q == t) {
        return Some(t);
    }
    for (dx, dy) in behaviour::look_around_order() {
        if search_tile(p, w, r, p.body.pos.x.wrapping_add(dx), p.body.pos.y.wrapping_add(dy), t) {
            return Some(t);
        }
    }
    None
}

/// `Hood_look_around` 0x6F6B10: own tile, then rings 1..9 (`behaviour::look_around_order`; the "list full"
/// test can never stop it, BUGS.md GB2).
pub fn look_around(p: &Person, w: &mut World, r: &mut PeopleRun, list: &mut SeenList<ObjId>) {
    for (dx, dy) in behaviour::look_around_order() {
        look_at_tile(p, w, r, p.body.pos.x.wrapping_add(dx), p.body.pos.y.wrapping_add(dy), list);
    }
}

/// The tiles `Hood_look_ahead` 0x6F6BE0 looks at for a walk direction (dx, dy) (each −1..1), in order, as
/// offsets from the hood's tile. Diagonal: 4 tiles along the diagonal, then for k = 1..6 two staggered lines of
/// 4 (odd k moves the second line's start by (dx, 0) / (0, dy) alternately); straight: 5 tiles ahead, then 4
/// pairs of parallel lines of 4 at the sides.
pub fn look_ahead_order(dx: i8, dy: i8) -> Vec<(i16, i16)> {
    let (dx, dy) = (i16::from(dx), i16::from(dy));
    let mut v = Vec::new();
    if dx != 0 && dy != 0 {
        let (mut x, mut y) = (0i16, 0i16);
        for _ in 0..4 {
            v.push((x, y));
            x += dx;
            y += dy;
        }
        // (lx0, ly0) = local_c / local_10 start of line A (x from local_c, y from local_10);
        // line B starts at (local_14, local_8)
        let (mut ax, mut ay) = (0i16, 0i16); // local_c, local_10
        let (mut bx, mut by) = (0i16, 0i16); // local_14, local_8
        for k in 1..7 {
            if k & 1 == 0 {
                ax -= dx;
                ay -= dy;
            } else {
                by += dy;
                bx += dx;
            }
            // the decompiled loop uses x = local_c (ax) with y = local_8 (by) for the first look, and
            // x = local_14 (bx) with y = local_10 (ay) for the second
            let (mut x1, mut y1) = (ax, by);
            let (mut x2, mut y2) = (bx, ay);
            for _ in 0..4 {
                v.push((x1, y1));
                v.push((x2, y2));
                x2 += dx;
                y2 += dy;
                x1 += dx;
                y1 += dy;
            }
        }
        return v;
    }
    let (mut x, mut y) = (0i16, 0i16);
    for _ in 0..5 {
        v.push((x, y));
        x += dx;
        y += dy;
    }
    let (mut cx, mut cy) = (0i16, 0i16); // local_c, local_8
    let (mut ex, mut ey) = (0i16, 0i16); // local_14, local_10
    for _ in 0..4 {
        cx += dy;
        cy += dx;
        ex -= dy;
        ey -= dx;
        let (mut x1, mut y1) = (cx, cy);
        let (mut x2, mut y2) = (ex, ey);
        for _ in 0..4 {
            v.push((x1, y1));
            v.push((x2, y2));
            x2 += dx;
            y2 += dy;
            x1 += dx;
            y1 += dy;
        }
    }
    v
}

pub fn look_ahead(p: &Person, w: &mut World, r: &mut PeopleRun, dx: i8, dy: i8, list: &mut SeenList<ObjId>) {
    for (ox, oy) in look_ahead_order(dx, dy) {
        look_at_tile(p, w, r, p.body.pos.x.wrapping_add(ox), p.body.pos.y.wrapping_add(oy), list);
    }
}

/// The look of `Hood_tick` / `Hood_find_enemy` by the head goal: no goal or kinds 1, 3, 6, 7 → look around;
/// a walk goal → look ahead along its direction; other kinds → nothing.
pub fn look_for_head(p: &Person, w: &mut World, r: &mut PeopleRun, list: &mut SeenList<ObjId>) {
    match p.goals.front().map(|g| (g.kind(), g.i8(8), g.i8(9))) {
        None | Some((1 | 3 | 6 | 7, _, _)) => look_around(p, w, r, list),
        Some((2, dx, dy)) => look_ahead(p, w, r, dx, dy, list),
        _ => {}
    }
}

/// Slot `+0x48` (`Actor_prune_seen` 0x5A3F10) with the looker's slot `+0x44`. The dropped ones get slot
/// `+0x94` with the 2-bit tag of `+0x51` for their slot — never written for hoods, so 0 (gang 0's counters;
/// BUGS.md GB3). Run 50 a, raw scan of the exe for byte writes `[reg+0x51]`: the only non-zero writer of a person's
/// `+0x51` is `Actor_on_message` 0x5A3C90, reached only through slot `+0x5C` of the Actor (0x780118) and Person
/// base (0x77EA08) vtables (no direct call, no other vtable holds it); `Actor_drop_dead_links` 0x5A3F10 and
/// `Actor_week_fix_refs` 0x5A41B0 only shift it, 0x5A1580 / 0x5A3830 / 0x5A3A40 / 0x5A40E0 write 0, and the copy
/// constructor 0x6E6F30 (which copies it) is called only from the gang AI at 0x6D1F86 / 0x6D2852 for a stack
/// temporary. Not saved. So a hood's `+0x51` stays 0.
pub fn prune(p: &Person, w: &mut World, r: &mut PeopleRun, list: &mut SeenList<ObjId>) {
    let mut keep = Vec::new();
    for t in list.listed().collect::<Vec<_>>() {
        if alive(w, t) && can_see(p, w, r, t) {
            keep.push(t);
        }
    }
    for d in list.prune(|t| keep.contains(&t)) {
        let tag = if r.opts.fix_gb3 { (p.body.f_84 & 0x1F) as u8 } else { 0 };
        unseen_by_gang(w, d, tag);
    }
}

/// The squad of the person a hood re-targets around (0x6F76B0): a gangster and his hoods (`+0x114`), a
/// detective / FBI leader and his squad, else the person himself.
fn group_of(w: &World, t: ObjId) -> Vec<ObjId> {
    let link = |f: &str| officer::link_obj(w, t, f);
    let (lead, list) = match class_of(w, t) {
        0x11 | 0x13 => (link("+0x88"), "members"),
        0x12 | 0x14 => (Some(t), "members"),
        0x1C => (Some(t), "hoods"),
        0x1D => (link("+0xBC"), "hoods"),
        0x1F => {
            if link("+0xC0") == Some(t) {
                (Some(t), "hoods")
            } else {
                (link("+0xBC"), "hoods")
            }
        }
        _ => (None, ""),
    };
    match lead {
        Some(l) => {
            let mut v = vec![l];
            v.extend(w.obj(l).child_list(list).iter().copied());
            v
        }
        None => vec![t],
    }
}

/// `Hood_find_enemy` 0x6F76B0 (`given`: re-target around this person). Returns the enemy (nearest alive one
/// with |dx| + |dy| < 10 tiles).
pub fn find_enemy(p: &Person, w: &mut World, r: &mut PeopleRun, given: Option<ObjId>) -> Option<ObjId> {
    let g = (p.body.f_84 & 0x1F) as u8;
    let mut list = seen_list(w, p.id);
    if let Some(t) = given {
        for q in list.listed().collect::<Vec<_>>() {
            unseen_by_gang(w, q, g);
        }
        list.count = 0;
        let mut cands = Vec::new();
        for q in group_of(w, t) {
            if cands.len() < 10 && can_see(p, w, r, q) {
                cands.push(q);
            }
        }
        // run 56 b: the add loop walks the candidate array `[ESP+0x28]` only up to `[ESP+0x38]` (0x6F7AF4..0x6F7AFA:
        // `LEA EAX,[ESP+0x38]; CMP EBX,EAX; JC`), so only the first 4 of up to 10 collected are added (and marked
        // seen by slot +0x98); busy variant 2 week 3 tick 6572: lieutenant 0x1486 re-targeting around policeman
        // 0x10C0 of a 14-man squad (4 adds wrap the 2-bit count to 0, GB2, so no enemy: the shoot goal ends a gang
        // tick later than with 10 adds)
        for q in cands.into_iter().take(4) {
            list.add(q, r.opts.fix_gb2);
            seen_by_gang(w, q, g);
            // the crime-witness branch after it tests the seen byte just set to 0xA6: never taken
        }
    }
    prune(p, w, r, &mut list);
    look_for_head(p, w, r, &mut list);
    set_seen_list(w, p.id, &list);
    // judge
    let gang = officer::link_obj(w, p.id, "+0x74");
    let loyalty = w.obj(p.id).data.hood_base().map_or(0, |h| h.loyalty);
    let mut cands = Vec::new();
    for q in list.listed().collect::<Vec<_>>() {
        let Some(qp) = pos_of(w, q) else { continue };
        let qf = flags_84(w, q);
        let sp = SeenPerson {
            distance: (i32::from(qp.x) - i32::from(p.body.pos.x)).abs() + (i32::from(qp.y) - i32::from(p.body.pos.y)).abs(),
            alive: alive(w, q),
            shooting_at: officer::shooting_at(w, q),
            is_hood: is_hood_type(class_of(w, q)),
            gang: (qf & 0x1F) as u8,
        };
        let h = u32::from(sp.gang);
        let (hos, fear) = officer::attitude(w, p.id, h);
        let attitude = (i32::from(hos) - i32::from(fear) + 256) >> 1;
        let (stance, own) = match gang.and_then(|gid| match &w.obj(gid).data {
            ObjData::Gang(d) => Some(d),
            _ => None,
        }) {
            Some(d) if h < 4 => (
                d.stance[h as usize],
                people::grid_bit(&d.grid_b, i32::from(qp.x / 5), i32::from(qp.y / 5)),
            ),
            _ => (0, false),
        };
        let enemy = behaviour::is_enemy(g, &sp, attitude, loyalty, stance, own);
        cands.push((sp, enemy, q));
    }
    let v: Vec<(SeenPerson, bool)> = cands.iter().map(|c| (c.0, c.1)).collect();
    behaviour::nearest_enemy(&v).map(|i| cands[i].2)
}

/// The every-32-ticks look of `Hood_tick` (stop / walk / scan / vehicle goals): slot `+0x48`, then the look by
/// the head goal.
pub fn prune_and_look(p: &Person, w: &mut World, r: &mut PeopleRun) {
    let mut list = seen_list(w, p.id);
    prune(p, w, r, &mut list);
    look_for_head(p, w, r, &mut list);
    set_seen_list(w, p.id, &list);
}

// ------------------------------------------------------------------------------------------------------------
// the shooting goal
// ------------------------------------------------------------------------------------------------------------

/// `Hood_set_shoot_phase` 0x6F63F0: only with a shoot goal at the head: frame 0, shot counter `+0xC5` 0; facing
/// to 16 directions when DRAW (1) or APPROACH (4) goes to AIM (2), back to 8 when AIM goes to HOLSTER (5) or FIRE
/// (3) to APPROACH / HOLSTER; the action and body set by phase: 0 run (action 1, body 7 when `+0x64` bit 18 else
/// 0), 1 draw (6), 2 aim (8), 3 fire (7), 5 holster (10) — these with the body set = the weapon `+0xC4` —, 4
/// approach (action 1, the goal's `+0xD` = 10). Always: facings beyond the animation fold to 8, a frame beyond the
/// count becomes 0.
pub fn set_shoot_phase(p: &mut Person, w: &World, r: &PeopleRun, new: u8) {
    let weapon = weapon(w, p.id);
    let g = p.goals.front_mut().filter(|g| g.kind() == 3);
    let d = r.d;
    shoot_phase_core(
        &mut p.body,
        g,
        new,
        weapon,
        &|b, a| people::anim_index(d.actions, b, a),
        &|a| d.anims.dirs(a),
        &|a, dir| d.anims.frames(a, dir),
    );
}

/// [`set_shoot_phase`] on a body and its head goal (`None` when the head is not a shoot goal), with the
/// animation look-ups passed in.
pub fn shoot_phase_core(
    b: &mut goals::Body,
    g: Option<&mut Goal>,
    new: u8,
    weapon: u8,
    anim_index: &dyn Fn(u8, u8) -> u8,
    dirs: &dyn Fn(u8) -> u8,
    frames: &dyn Fn(u8, u8) -> u8,
) {
    if let Some(g) = g {
        b.frame = 0;
        b.f_c5 = 0;
        match g.b[0xC] {
            1 | 4 if new == 2 => engine::facing16(b),
            2 if new == 5 => engine::facing8(b),
            3 if new == 4 || new == 5 => engine::facing8(b),
            _ => {}
        }
        g.b[0xC] = new;
        match new {
            0 => {
                b.action = 1;
                b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
            }
            1 => {
                b.action = 6;
                b.body = weapon;
            }
            2 => {
                b.action = 8;
                b.body = weapon;
            }
            3 => {
                b.action = 7;
                b.body = weapon;
            }
            4 => {
                b.action = 1;
                g.b[0xD] = 10;
            }
            5 => {
                b.action = 10;
                b.body = weapon;
            }
            _ => {}
        }
        b.anim = anim_index(b.body, b.action);
    }
    let n = dirs(b.anim);
    if n <= b.dir || n <= b.dir2 {
        engine::facing8(b);
    }
    if frames(b.anim, b.dir) <= b.frame || frames(b.anim, b.dir2) <= b.frame {
        b.frame = 0;
    }
}

/// `Hood_can_shoot` 0x6F97A0 (slot `+0xC0`): in a car (order type 0x18) line of sight and closer than half a
/// tile; else line of sight and a hit chance > 0 at the range.
pub fn can_shoot(p: &Person, w: &mut World, r: &mut PeopleRun, to: Pos) -> bool {
    let in_sight = line_of_sight(w, r, p.body.pos, to);
    let d = crate::patrol::point::distance(p.body.pos, to);
    if p.order.as_ref().is_some_and(|o| o.f_10 == 0x18) {
        return in_sight && d < 0x30;
    }
    engine::can_shoot_with_tables(&w.tables, weapon(w, p.id), d, in_sight)
}

/// Slot `+0x80` of the hoods (`Hood_start_goal` 0x6F65C0): a shoot goal of a hood without a gun (weapon not 1, 2,
/// 3, 9, 10) is dropped; then `Person_start_goal`.
pub fn start_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.order.is_none() {
        return;
    }
    if p.goals.front().is_some_and(|g| g.kind() == 3) && !matches!(weapon(w, p.id), 1 | 2 | 3 | 9 | 10) {
        p.goals.pop_front();
    }
    if p.goals.is_empty() {
        return;
    }
    // Not a shoot goal: when the weapon (+0xC4) equals the body (+0x58), the body becomes 7 (flags +0x64 bit 0x40000)
    // or 0 (Hood_start_goal 0x6F65C0).
    if p.goals.front().is_some_and(|g| g.kind() != 3) && weapon(w, p.id) == p.body.body {
        p.body.body = if p.body.flags & 0x40000 != 0 { 7 } else { 0 };
    }
    let mut ctx = r.ctx(w);
    goals::start_goal(&mut p.body, &mut p.goals, true, &mut ctx);
}

fn target(p: &Person) -> Option<ObjId> {
    p.goals.front().and_then(|g| obj_of(g.u32(8)))
}

fn set_target(p: &mut Person, t: Option<ObjId>) {
    if let Some(g) = p.goals.front_mut() {
        g.set_u32(8, t.map_or(0, handle));
    }
}

fn phase_of(p: &Person) -> u8 {
    p.goals.front().map_or(0, |g| g.b[0xC])
}

/// The goal is over: pop it, plan to the next walk (0x565E40), slot `+0x80`.
fn end_goal(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    p.goals.pop_front();
    officer::replan_to_first_walk(p, w, r);
    start_goal(p, w, r);
}

/// Frame += speed; wraps to 0 at the animation's frame count. Returns true on the wrap.
fn advance(p: &mut Person, r: &PeopleRun, speed: u8) -> bool {
    p.body.frame = p.body.frame.wrapping_add(speed);
    if r.d.anims.frames(p.body.anim, p.body.dir) <= p.body.frame {
        p.body.frame = 0;
        return true;
    }
    false
}

fn run_to(p: &mut Person, w: &mut World, r: &PeopleRun, np: Pos, speed: u8) {
    // the shoot moves of `Hood_tick` 0x6F22D0 (0x6F23xx..) change the tile lists inline (slots +0x34 / +0x30) on a
    // tile change, so someone taken off the map (a rider) is listed again, as the walk ([`World::walk_onto_tile`])
    if (np.x, np.y) != (p.body.pos.x, p.body.pos.y) {
        w.walk_onto_tile(p.id);
    }
    let b = &mut p.body;
    b.action = 1;
    b.anim = people::anim_index(r.d.actions, b.body, 1);
    let (d, d2) = goals::face_dirs(r.d.anims.dirs(b.anim), b.pos, np);
    b.dir = d;
    b.dir2 = d2;
    let _ = advance(p, r, speed);
    p.body.pos = np;
}

fn moved(r: &PeopleRun, from: Pos, a: Pos, b: Pos, len: i32) -> Pos {
    let ang = goals::angle_to(r.d.sin, a, b) as u8;
    goals::pos_add(from, goals::vec_x(r.d.sin, ang, len) as i16, goals::vec_y(r.d.sin, ang, len) as i16)
}

/// After a new target: phases 0–2 stay, 3 / 4 → AIM, 5 → DRAW, other phases end the goal (true).
fn retarget(p: &mut Person, w: &mut World, r: &mut PeopleRun) -> bool {
    match phase_of(p) {
        0..=2 => false,
        3 | 4 => {
            set_shoot_phase(p, w, r, 2);
            false
        }
        5 => {
            set_shoot_phase(p, w, r, 1);
            false
        }
        _ => {
            end_goal(p, w, r);
            true
        }
    }
}

/// The shoot goal (kind 3) of `Hood_tick` 0x6F22D0.
pub fn shoot_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let speed = w.game.city.g_16d8.max(1);
    for s in &mut p.body.seen {
        *s = s.saturating_sub(1);
    }
    p.body.counter = p.body.counter.wrapping_add(1);
    match target(p) {
        None => {
            let t = find_enemy(p, w, r, None);
            set_target(p, t);
            if t.is_some() && retarget(p, w, r) {
                return;
            }
        }
        Some(cur) if p.body.counter & 7 == 0 => {
            let mut t = Some(cur);
            if !alive(w, cur) {
                // `Game_object_by_id` 0x664E30 on its id `+0x40` (run 37 A: a promoted target's retired copy, life
                // state 3, is followed to the new object with that id; busy week sadasd.01 tick 8736, hood 0x1301 of
                // lieutenant 0x1347 shooting at 0x194C: no Hood_find_enemy in the original); a target found but not
                // alive -> Hood_find_enemy(it); none found -> no target
                t = crate::fix_refs::lookup_self(w, cur);
                if let Some(n) = t.filter(|&n| !alive(w, n)) {
                    t = find_enemy(p, w, r, Some(n));
                }
                set_target(p, t);
            }
            if let Some(x) = t {
                if !can_see(p, w, r, x) {
                    let n = find_enemy(p, w, r, Some(x));
                    set_target(p, n);
                    if n.is_some() && retarget(p, w, r) {
                        return;
                    }
                }
            }
        }
        _ => {}
    }
    if target(p).is_none() {
        match phase_of(p) {
            1..=3 => set_shoot_phase(p, w, r, 5),
            5 => {}
            _ => {
                end_goal(p, w, r);
                return;
            }
        }
    }
    let t = target(p);
    let tpos = t.and_then(|t| pos_of(w, t));
    match phase_of(p) {
        0 => {
            let Some(to) = tpos else { return };
            if !line_of_sight(w, r, p.body.pos, to) {
                set_target(p, None);
                return;
            }
            let lead = (p.body.class == 0x1D).then(|| officer::link_obj(w, p.id, "+0xBC")).flatten().and_then(|l| pos_of(w, l));
            if let Some(lp) = lead.filter(|lp| crate::patrol::point::distance(p.body.pos, *lp) < 0x10) {
                let np = moved(r, p.body.pos, lp, p.body.pos, i32::from(speed) * 4);
                if r.d.map.on_pavement(np) {
                    run_to(p, w, r, np, speed);
                    return;
                }
            }
            let ph = if can_shoot(p, w, r, to) { 1 } else { 4 };
            set_shoot_phase(p, w, r, ph);
        }
        1 => {
            p.body.frame = p.body.frame.wrapping_add(speed);
            if r.d.anims.frames(p.body.anim, p.body.dir) <= p.body.frame {
                set_shoot_phase(p, w, r, 2);
            }
        }
        2 => {
            let Some(to) = tpos else { return };
            if turn_towards(p, r, to) {
                set_shoot_phase(p, w, r, 3);
            }
        }
        3 => {
            let Some(tid) = t else { return };
            p.body.frame = p.body.frame.wrapping_add(speed);
            if p.body.counter & 0xF == 0 {
                // slot +0x88(10, 3, 0, 0) = Person_alarm_area 0x5DD630 (Hood_tick 0x6F2B03): code 0 on 21 x 21 tiles
                super::squad_enter::alarm_area(w, r, p.id, p.body.pos, 10, 3, 0);
            }
            if r.d.anims.frames(p.body.anim, p.body.dir) <= p.body.frame {
                p.body.frame = 0;
            }
            if engine::fire_frame(p.body.body, p.body.action, p.body.frame) {
                p.body.f_c5 = p.body.f_c5.wrapping_add(1);
                w.count_shot(p.id);
            }
            if p.body.frame != 0 {
                return;
            }
            // Hood_shoot's first act is the target's slot `+0x5C(shooter, 4)`, which reads the shooter's head goal in the
            // world (`Person_shooting_at_gang`): the target set a moment ago in this tick must be there
            r.store(w, p);
            let down = fire(p, w, r, tid);
            // run 64 a: into p (keeps its allocations)
            r.load_into(w, p.id, p);
            if down {
                if alive(w, tid) {
                    // Hood_tick 0x6F2BAC: slot +0x144(order + 4, target) with the order type set to 0x1A meanwhile
                    // (0x1D: Hood_report_kill 0x6F9A40 -> leader; 0x1C / 0x1F: Hood_commit_crime 0x4DB700)
                    let old = p.order.as_ref().map(|o| o.f_10);
                    if let Some(o) = p.order.as_mut() {
                        o.f_10 = 0x1A;
                    }
                    super::crime_commit::slot_144(p, w, r, Some(tid));
                    if let (Some(o), Some(k)) = (p.order.as_mut(), old) {
                        o.f_10 = k;
                    }
                    // run 35 M (0x6F2Bxx): a target of class 0x1A / 0x1B / 0x1C / 0x1D / 0x1F with a gang `+0x74`:
                    // `Person_set_attitude_hit` 0x6DF6E0 on that gang (our gang `+0x84 & 0x1F`, 0x21); run 35 M2,
                    // disassembly 0x6F2BCC..0x6F2BE1: ECX = the target's `+0x74` (0 → no call), after slot +0x144
                    // and before the order type is put back. Run 36 H: emulator cases `melee_golden::hood_shoot_hit_golden`
                    // (lieutenant 0x19D1 of gang 1 hits gang-0 gangsters: their boss's hostility to gang 1 251 → 255)
                    if matches!(class_of(w, tid), 0x1A..=0x1D | 0x1F) {
                        if let Some(gang) = officer::link_obj(w, tid, "+0x74") {
                            super::plan_finish::attitude_hit(w, gang, (p.body.f_84 & 0x1F) as u8, 0x21);
                        }
                    }
                }
                r.store(w, p);
                crate::incidents::wound(w, tid, Some(p.id), crate::incidents::Cause::Gunfire);
                die(w, r, tid);
                // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
                r.load_into(w, p.id, p);
                let n = find_enemy(p, w, r, Some(tid));
                set_target(p, n);
                if let Some(np) = n.and_then(|n| pos_of(w, n)) {
                    let ph = if can_shoot(p, w, r, np) { 2 } else { 5 };
                    set_shoot_phase(p, w, r, ph);
                }
                return;
            }
            let range = tpos.map_or(i32::MAX, |to| crate::patrol::point::distance(p.body.pos, to) / 0x60);
            let ph = if crate::combat::keeps_shooting(weapon(w, p.id), range) { 2 } else { 4 };
            set_shoot_phase(p, w, r, ph);
        }
        4 => {
            let Some(to) = tpos else { return };
            let np = moved(r, p.body.pos, p.body.pos, to, i32::from(speed) * 4);
            if !crate::path::walkable(r.d.map, np.x, np.y, 1) {
                let n = find_enemy(p, w, r, t);
                if n == t {
                    // 0x6F2EA2: pop the head, re-plan to the first walk, delete the goal, then one slot +0x80 at 0x6F6268
                    // (end_goal already starts the next goal; run 39 A: busy week sadasd.01 tick 9006, lieutenant 0x15D2)
                    end_goal(p, w, r);
                    return;
                }
                set_target(p, n);
                if n.is_none() {
                    return;
                }
            } else {
                run_to(p, w, r, np, speed);
                if let Some(g) = p.goals.front_mut() {
                    g.b[0xD] = g.b[0xD].saturating_sub(speed);
                }
            }
            let to = target(p).and_then(|t| pos_of(w, t));
            if !to.is_some_and(|to| can_shoot(p, w, r, to)) {
                if let Some(g) = p.goals.front_mut() {
                    g.b[0xD] = 0;
                }
            } else if p.goals.front().is_some_and(|g| g.b[0xD] == 0) {
                let ph = if p.body.body == 0 || p.body.body == 7 { 1 } else { 2 };
                set_shoot_phase(p, w, r, ph);
            }
        }
        5 => {
            p.body.frame = p.body.frame.wrapping_add(speed);
            if p.body.frame < r.d.anims.frames(p.body.anim, p.body.dir) {
                return;
            }
            if t.is_some() {
                set_shoot_phase(p, w, r, 4);
                return;
            }
            put_away(p, w, r);
        }
        _ => {
            p.body.frame = 0;
            put_away(p, w, r);
        }
    }
}

/// The end of the shoot goal: standing (action 2) with body set 7 / 0 (`+0x64` bit 18), frame 0, the goal
/// popped, plan to the next walk, slot `+0x80`.
fn put_away(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let b = &mut p.body;
    b.action = 2;
    b.body = if b.flags & 0x40000 != 0 { 7 } else { 0 };
    b.anim = people::anim_index(r.d.actions, b.body, 2);
    b.frame = 0;
    end_goal(p, w, r);
}

/// `Hood_shoot` 0x6F7490: the target's slot `+0x5C(shooter, 4)` ([`super::messages`]), then the shot with the weapon
/// `+0xC4` and firearms `+0xB3` against the target's defence. True when the target goes down.
fn fire(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    super::messages::send(w, r, t, Some(p.id), 4);
    let Some(tp) = pos_of(w, t) else { return false };
    let Some(me) = hood(&w.obj(p.id).data).map(|h| (h.weapon, h.skills[7])) else { return false };
    let defender = match class_of(w, t) {
        0x11 | 0x13 => {
            let lb = officer::law_bytes(w, t);
            crate::combat::Defender::Law { f70: lb[0], dodge: lb[2] }
        }
        0x1C | 0x1D | 0x1F => crate::combat::Defender::Hood { stealth: hood(&w.obj(t).data).map_or(0, |h| h.skills[4]) },
        _ => crate::combat::Defender::Other,
    };
    let range = crate::patrol::point::distance(p.body.pos, tp) / 0x60;
    let hit = w.tables.hit_table.clone();
    let dmg = w.tables.damage_table.clone();
    let shot = crate::combat::shoot(&hit, &dmg, me.0, me.1, defender, range, (tp.sx, tp.sy), &mut w.rng);
    if let Some(puff) = shot.puff {
        // Tile_impact_puff 0x6201F0 on the target's tile: a type-7 animation (list +0x164, crate::puffs)
        crate::puffs::add(w, tp.x, tp.y, puff);
    }
    shot.down
}

/// `Person_turn_towards` 0x5D7BE0 (the same as the officers' copy in `patrol::officer`): [`goals::turn_step`].
fn turn_towards(p: &mut Person, r: &PeopleRun, to: Pos) -> bool {
    let dirs = r.d.anims.dirs(p.body.anim);
    goals::turn_step(&mut p.body, dirs, to)
}

// ------------------------------------------------------------------------------------------------------------
// Dying
// ------------------------------------------------------------------------------------------------------------

/// The eight fall directions (dx, dy) of `Person_die` / `Person_begin_dying`, by `(rand() % 3 + facing + 7) & 7`.
pub const FALL_DIRS: [(i8, i8); 8] = [(-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1)];

/// The fall direction of `Person_die` 0x5DB940: from the head goal (walk: its direction `+8/+9`; flee: `+0xC/+0xD`;
/// none or any other kind: `rand() % 3 − 1` twice), its facing byte (game `+0x94C + 3·dx + dy`), then
/// `rand() % 3 + facing + 7 & 7` → [`FALL_DIRS`]; on a street tile its kind 0..7 (one pavement side) turns a fall
/// into the road away with one more `rand() % 2` / `rand() & 1`. `street` = the street kind of the tile (None:
/// not a street tile).
pub fn fall_direction(rng: &mut crate::rng::GameRng, head: Option<(i8, i8)>, street: Option<u8>) -> (i8, i8) {
    let (dx, dy) = match head {
        Some(d) => d,
        None => {
            let a = rng.next() % 3 - 1;
            let b = rng.next() % 3 - 1;
            (a as i8, b as i8)
        }
    };
    let facing = goals::FACING[(4 + i32::from(dx) * 3 + i32::from(dy)) as usize];
    let k = (rng.next() % 3 + i32::from(facing) + 7) & 7;
    let (mut dx, mut dy) = FALL_DIRS[k as usize];
    let odd = |rng: &mut crate::rng::GameRng| rng.next() & 1 != 0;
    match street {
        Some(0) if dx == -1 => dx = (rng.next() % 2) as i8,
        Some(1) if dx == 1 => dx = (rng.next() % 2 - 1) as i8,
        Some(2) if dy == -1 => dy = (rng.next() % 2) as i8,
        Some(3) if dy == 1 => dy = (rng.next() % 2 - 1) as i8,
        Some(4) if (dx, dy) == (-1, -1) => (dx, dy) = if odd(rng) { (-1, 0) } else { (0, -1) },
        Some(5) if (dx, dy) == (1, -1) => (dx, dy) = if odd(rng) { (1, 0) } else { (0, -1) },
        Some(6) if (dx, dy) == (1, 1) => (dx, dy) = if odd(rng) { (1, 0) } else { (0, 1) },
        Some(7) if (dx, dy) == (-1, 1) => (dx, dy) = if odd(rng) { (-1, 0) } else { (0, 1) },
        _ => {}
    }
    (dx, dy)
}

/// `Person_begin_dying` 0x5DB7A0 (a dying person, life state 1, without goals): an order if he has none, the
/// fall direction `FALL_DIRS[(rand() % 3 + facing + 7) & 7]` from his facing `+0x0E`, life state 1, a die goal at
/// the head, slot `+0x80`.
pub fn begin_dying(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if p.order.is_none() {
        p.order = Some(people::new_order(r.next_order_id));
    }
    let k = (w.rng.next() % 3 + i32::from(p.body.dir) + 7) & 7;
    let (dx, dy) = FALL_DIRS[k as usize];
    p.body.life = 1;
    let mut g = Goal::new(4);
    g.b[8] = dx as u8;
    g.b[9] = dy as u8;
    g.b[0xA] = 0;
    p.goals.push_front(g);
    slot_80(p, w, r);
}

/// Slot `+0x80` by class ([`super::messages::start_goal`]: hoods 0x6F65C0, officers 0x519470 / 0x4279C0, everyone
/// else 0x5D7110).
fn slot_80(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    super::messages::start_goal(p, w, r);
}

/// Runs `f` (which makes order objects, each taking the next order id of `World::order_serial`) inside a tick: the
/// tick's counter `r.next_order_id` (global 0x79D59C; the World's copy is written from it at the end of the tick, so a
/// serial taken from the World's copy alone is lost and the next order gets the same id twice) is the base and
/// receives what `f` took; the World's copy stays as it was.
fn with_tick_serial<T>(w: &mut World, r: &mut PeopleRun, f: impl FnOnce(&mut World) -> T) -> T {
    let kept = w.order_serial;
    w.order_serial = *r.next_order_id;
    let out = f(w);
    *r.next_order_id = w.order_serial;
    w.order_serial = kept;
    out
}

/// Slot `+0x30` (die) of a person of the world (not the one being ticked: he is written back first by the
/// caller). Hoods (`Hood_die` 0x6F84B0, read for 0x1D; 0x1C / 0x1F / 0x1A / 0x1B have their own methods, here the
/// same as 0x1D plus a counted stub): weapon out of the stocks ([`crate::combat::lose_weapon`]), his seen list
/// told (`+0x94`) and emptied, the leader's messages (stubs), `+0xA4` = 0; then `Person_die` 0x5DB940: only in
/// life state 0 or 4; the held object `+0x68` (stub), an order if none, the fall direction
/// ([`fall_direction`]; a rider is taken out of the car's passengers first), the alarm slot `+0x88(5, 2, 0x15,
/// 0)` (stub), life state 1, the goals replaced by a die goal, the order's target cleared, slot `+0x80`.
/// Officers (0x11 0x51B400, 0x12 0x7450F0, 0x13 0x429990, 0x14 0x582820): [`super::officer_die::die`]. The police
/// chief (0x21, 0x578B40) and the F.B.I. head (0x22, 0x4F80D0): [`crate::chief_die`] (a new one takes over).
pub fn die(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let class = class_of(w, id);
    if let ObjData::Actor(a) = &w.obj(id).data {
        // Owner slot +0x30 (0x5A3A70): no Person or dying goal. Mark the home
        // business, then retire immediately (+8 clears sightings and releases the shop).
        crate::incidents::death(w, id);
        let (hx, hy) = (i16::from(a.f_3e), i16::from(a.f_3f));
        let (x, y) = super::sounds::at(pos_of(w, id).unwrap());
        super::sounds::play_kind(w, x, y, 4 + super::sounds::gender(w, id));
        if let Some((bi, k)) = super::building_attack::save_tile(w, hx, hy) {
            if matches!(w.game.city.blocks[bi].tiles[k].kind, 3 | 9) {
                w.or_hot_spot(hx, hy, 2);
            }
        }
        crate::actions::retire(w, id);
        return;
    }
    if matches!(class, 0x11..=0x14) {
        super::officer_die::die(w, r, id);
        return;
    }
    // the police (0x21, vtable 0x77FC20) / F.B.I. (0x22, 0x77F298) objects: a new chief takes over at once
    // (PoliceChief_die 0x578B40 / FbiHead_die 0x4F80D0, crate::chief_die, run 34 N)
    match w.obj(id).data {
        ObjData::T20(_) => {
            crate::incidents::death(w, id);
            if let Err(reason) = with_tick_serial(w, r, |w| crate::election_week::mayor_die(w, id)) {
                r.stubs.hit(reason);
            }
            return;
        }
        ObjData::T21(_) => {
            with_tick_serial(w, r, |w| crate::chief_die::police_chief_die(w, id));
            return;
        }
        ObjData::T22(_) => {
            with_tick_serial(w, r, |w| crate::chief_die::fbi_head_die(w, id));
            return;
        }
        _ => {}
    }
    // 0x1A 0x4C0150 / 0x1B 0x75EF50 / 0x1F 0x496FF0: tick::lt_die (run 23)
    if matches!(class, 0x1A | 0x1B) {
        super::lt_die::staff_die(w, r, id);
        return;
    }
    // the gang boss 0x1E: `Gang_die` 0x6D9C20 (no draws; run 52 b: hum2 week 10 tick 5454, gangster 0x18D4's kill
    // order on boss 0x13BD after lieutenant 0x176B died in the building he entered; the emulator draws nothing there)
    if class == 0x1E {
        boss_die(w, r, id);
        return;
    }
    // a street group's leader (0x23) and members (0x19): slot +0x30 is 0x702F70, which clears the link to the leader
    // `+0x70` first, in any life state, and goes on with Person_die
    if matches!(class, 0x19 | 0x23) {
        crate::actions::clear_links(w, id, &["+0x70"]);
    }
    let Some(mut p) = r.load(w, id) else { return };
    if p.body.life != 0 && p.body.life != 4 {
        return;
    }
    if class == 0x1F {
        super::lt_die::lt_die(w, r, id);
        return;
    }
    if class == 0x1C {
        // Gangster_die 0x4C7700 (tick::gangster_die), then Hood_die
        super::gangster_die::gangster_die(w, r, id);
        let Some(q) = r.load(w, id) else { return };
        p = q;
    }
    if is_hood_type(class) {
        // game list +0x2EC4 (unique append; the slow half's B17, `tick::run`; freed by Week_end): only a 0x1D
        // (Hood_die 0x6F84B0 tests +0xA). Run 36 A2: a dying gangster 0x1C (Gangster_die -> Hood_die) is not
        // listed; listed, B17 ticked him a second time each slow half (his lieutenant's +0x1C0 is not one of the
        // lists B17 checks), so he died twice as fast (busy Week 25.011 tick 5154: an actor saw him dead, the
        // original still dying)
        if class == 0x1D && !w.dying_hoods.contains(&id) {
            w.dying_hoods.push(id);
        }
        w.lt_flag_from_hood(id); // his lieutenant's +0x17A (world/lt_flags.rs)
        hood_drop_weapon(w, id);
        let g = (p.body.f_84 & 0x1F) as u8;
        let list = seen_list(w, id);
        for q in list.listed().collect::<Vec<_>>() {
            unseen_by_gang(w, q, g);
        }
        set_seen_list(w, id, &SeenList::default());
        if let Some(l) = officer::link_obj(w, id, "+0xBC") {
            super::messages::send(w, r, l, Some(id), 0x15);
            // run 57 e: the message can reach him too (his gangster's `Gangster_flee_group` 0x4CB790 makes every
            // hood of `+0x114` flee, the dying one included), and `Person_die` below reads his head goal for the
            // fall: a flee goal's direction, no draws (busy v2 week 5 tick 4322, hood 0x1567 shot by detective 0x1614)
            if let Some(q) = r.load(w, id) {
                p = q;
            }
        }
        officer::set_link(w, id, "+0xA4", None);
    }
    person_die(&mut p, w, r);
    r.store(w, &p);
}

fn hood_drop_weapon(w: &mut World, id: ObjId) {
    let mut wp = weapon(w, id);
    let lt = officer::link_obj(w, id, "+0xC0");
    let gang = officer::link_obj(w, id, "+0x74");
    let mut ls = lt.and_then(|l| match &w.obj(l).data {
        ObjData::T1F(t) => Some([t.f_184 as i32, t.f_188 as i32, t.f_18c as i32, t.f_190 as i32, t.f_194 as i32]),
        _ => None,
    });
    let mut gs = gang.and_then(|g| match &w.obj(g).data {
        ObjData::Gang(d) => Some([d.stock_weapon10 as i32, d.stock_weapon9 as i32, d.stock_weapon2 as i32, d.stock_weapon1 as i32, d.stock_weapon3 as i32]),
        _ => None,
    });
    crate::combat::lose_weapon(&mut wp, ls.as_mut(), gs.as_mut());
    if let (Some(l), Some(s)) = (lt, ls) {
        if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
            (t.f_184, t.f_188, t.f_18c, t.f_190, t.f_194) = (s[0] as u32, s[1] as u32, s[2] as u32, s[3] as u32, s[4] as u32);
        }
    }
    if let (Some(g), Some(s)) = (gang, gs) {
        if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
            (d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3) =
                (s[0] as u32, s[1] as u32, s[2] as u32, s[3] as u32, s[4] as u32);
        }
    }
    if let Some(h) = hood_mut(&mut w.obj_mut(id).data) {
        h.weapon = wp;
    }
}

/// `Person_die` 0x5DB940 on a loaded person (life state already checked).
pub fn person_die(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    if officer::link_obj(w, p.id, "+0x68").is_some() {
        r.stubs.hit("Person_die: held object +0x68 released (slot +4)");
        officer::set_link(w, p.id, "+0x68", None);
    }
    // run 35 B2 (0x5DB9A0..: `+0x68` set -> its slot +4(me), `+0x68` = 0): his marker lets him go (the World keeps
    // markers in `PeopleRun::markers`); a dead detective kept his finished arrest marker, and a walker later joined
    // it as a body marker (busy week 0 tick 7510, emulator: the dead detective's +0x68 = 0)
    if let Some(k) = r.markers.at_68.remove(&p.id) {
        r.markers.slot_remove(w, r.stubs, k, p.id);
        // 0x5DB98D: a resident (0x10) also ends the marker (`ArrestMarker_set_done` 0x521E00, `+0x1C` = 1)
        if p.body.class == 0x10 {
            r.markers.list[k].done = true;
        }
    }
    if p.order.is_none() {
        let mut o = people::new_order(r.next_order_id);
        o.pos_14.x = 0;
        o.pos_14.y = 0;
        p.order = Some(o);
    }
    let head = p.goals.front().map(|g| (g.kind(), g.i8(8), g.i8(9), g.i8(0xC), g.i8(0xD), g.u32(8)));
    let src = match head {
        Some((2, dx, dy, _, _, _)) => Some((dx, dy)),
        Some((5, _, _, dx, dy, _)) => Some((dx, dy)),
        Some((10, _, _, _, _, v)) => {
            if let Some(v) = obj_of(v) {
                let me = p.id;
                w.obj_mut(v).links.retain(|l| !(l.field == "+0x28" && l.target.obj() == Some(me)));
            }
            None
        }
        _ => None,
    };
    let street = r.d.map.tile(p.body.pos.x.into(), p.body.pos.y.into()).filter(|t| t.kind == 0).map(|t| t.street_kind);
    let (dx, dy) = fall_direction(&mut w.rng, src, street);
    // slot +0x88(5, 2, 0x15, 0) = Person_alarm_area 0x5DD630: code 0x15 to the street tiles within 5
    super::squad_enter::alarm_area(w, r, p.id, p.body.pos, 5, 2, 0x15);
    p.body.life = 1;
    let mut g = Goal::new(4);
    g.b[8] = dx as u8;
    g.b[9] = dy as u8;
    p.goals.clear();
    p.goals.push_front(g);
    let me = p.id;
    w.obj_mut(me).links.retain(|l| l.field != "route.+0x1C");
    slot_80(p, w, r);
}

/// The slide and fall of the die goal (kind 4), shared by gang members, civilians and officers: frame += speed, the
/// body moves by the animation's step × speed along the goal's (dx, dy); at the last frame: the first time (goal
/// `+0xA` = 0, not burning) it lies down ([`engine::fall_facing`], action 0xD, frame 0, `+0xA` = 1) and false is
/// returned; the second time (or burning) true: the person is killed now. All copies check the map's edge.
pub(crate) fn die_slide(p: &mut Person, w: &mut World, r: &PeopleRun, speed: u8) -> bool {
    p.body.frame = p.body.frame.wrapping_add(speed);
    let step = i32::from(r.d.anims.step(p.body.anim, p.body.dir, p.body.frame)) * i32::from(speed);
    let g = p.goals.front().unwrap();
    let (gx, gy, fallen) = (i32::from(g.i8(8)), i32::from(g.i8(9)), g.b[0xA]);
    let np = goals::pos_add(p.body.pos, (gx * step) as i16, (gy * step) as i16);
    // the inlined tile change pair (Hood_tick 0x6F22D0 / Civilian_behave): a person off the map is listed again
    if (np.x, np.y) == (p.body.pos.x, p.body.pos.y) {
        p.body.pos = np;
    } else if !w.tile_exists(np.x, np.y) {
        // 0x6F304C..0x6F30A1 / 0x5D3338: past the map's edge he leaves his tile's list, but his position stays as it was
        w.unlink_from_map(p.id);
    } else {
        w.walk_onto_tile(p.id);
        p.body.pos = np;
    }
    let n = r.d.anims.frames(p.body.anim, p.body.dir);
    if i32::from(p.body.frame) < i32::from(n) - 1 {
        return false;
    }
    p.body.frame = n.wrapping_sub(1);
    if fallen == 0 && p.body.body != 0xC {
        if let Some(g) = p.goals.front_mut() {
            g.b[0xA] = 1;
        }
        let (d, d2) = engine::fall_facing(p.body.dir, p.body.action);
        p.body.dir = d;
        p.body.dir2 = d2;
        p.body.action = 0xD;
        p.body.anim = people::anim_index(r.d.actions, p.body.body, 0xD);
        p.body.frame = 0;
        return false;
    }
    true
}

/// The die goal (kind 4) of `Hood_tick`: seen bytes down, counter + 1, [`die_slide`], then killed: reports
/// ([`super::death_report`]), his seen list told and emptied, life state 2, out of the owners' lists (gang, gangster, lieutenant,
/// the game's hood lists) and into the game list `+0x24`, off the tile, goals / order queue cleared, `+0x74`,
/// `+0x78`, `+0xBC`, `+0xC0` = 0.
pub fn hood_die_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let speed = w.game.city.g_16d8.max(1);
    for s in &mut p.body.seen {
        *s = s.saturating_sub(1);
    }
    p.body.counter = p.body.counter.wrapping_add(1);
    let burning = p.goals.front().is_some_and(|g| g.b[0xA] == 0) && p.body.body == 0xC;
    if !die_slide(p, w, r, speed) {
        return;
    }
    // fallen: "DEAD!", 0x438480, 0x43AB60(him, 2) unless life state 4; burning body 0xC: 0x438480 only
    let gid = w.obj(p.id).data.game_id().unwrap_or(0);
    let (x, y) = (p.body.pos.x, p.body.pos.y);
    if burning {
        super::death_report::report_dead(w, p.id, gid, p.body.f_84, x, y);
        crate::message_log::dead(w, p.id, p.body.f_84, p.body.pos);
    } else {
        crate::message_log::dead(w, p.id, p.body.f_84, p.body.pos);
        super::death_report::report_dead(w, p.id, gid, p.body.f_84, x, y);
        if p.body.life != 4 {
            p.store(w);
            super::death_report::report_kind6(w, p.id, 2);
        }
    }
    let g = (p.body.f_84 & 0x1F) as u8;
    for q in seen_list(w, p.id).listed().collect::<Vec<_>>() {
        unseen_by_gang(w, q, g);
    }
    set_seen_list(w, p.id, &SeenList::default());
    killed(p, w);
}

fn killed(p: &mut Person, w: &mut World) {
    p.body.life = 2;
    let id = p.id;
    for f in ["+0x74", "+0xBC", "+0xC0"] {
        if let Some(o) = officer::link_obj(w, id, f) {
            for c in &mut w.obj_mut(o).children {
                c.ids.retain(|&x| x != id);
            }
        }
    }
    for f in ["+0x74", "+0x78", "+0xBC", "+0xC0"] {
        officer::set_link(w, id, f, None);
    }
    let l = &mut w.lists;
    // run 56 a: the graveyard game `+0x1C4` too (decompile 0x6F22D0, right after the life bits: a dying squad hood that
    // `Lieutenant_schedule_cleanup` put there leaves it when he is dead; default city seed 7 week 6 tick 8476)
    for v in [&mut l.graveyard, &mut l.hoods, &mut l.mixed_a, &mut l.mixed_b] {
        v.retain(|&x| x != id);
    }
    w.lay_body(id, p.body.pos.x, p.body.pos.y);
    w.list_add_unique(GameList::Objects, id);
    p.goals.clear();
    // `HoodBase_dtor` 0x4633C0 -> `OrderQueue_dtor` 0x569230 for **every** hood class (the same free `retire` does):
    // a dying gangster / lieutenant / accountant / lawyer saves no queued route either. Only `ObjData::Hood` was
    // cleared here, so a dead T1C in the game's `+0x24` list kept its 1-2 routes (the tenth save's week 2: 19 of them,
    // the 61-leaf difference).
    if let Some(h) = crate::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
        h.routes.clear();
    }
    w.obj_mut(id).links.retain(|l| !l.field.starts_with("routes"));
}

/// The die goal (kind 4) of `Civilian_behave` 0x5D2740: [`die_slide`] (16-bit position arithmetic), then killed:
/// reports ([`super::death_report`]), life state 2, off the tile, goals cleared, `+0x68` = 0; the body marker (0x5212C0,
/// `tick::arrest_marker`).
pub fn civilian_die_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let speed = w.game.city.g_16d8.max(1);
    let burning = p.goals.front().is_some_and(|g| g.b[0xA] == 0) && p.body.body == 0xC;
    if !die_slide(p, w, r, speed) {
        return;
    }
    // a hood type (0x1A..0x1F, 0x712D30): 0x438480 and "DEAD!"; fallen (not burning): 0x43AB60(him, 2) unless
    // life state 4, for every civilian
    if (0x1A..=0x1F).contains(&w.obj(p.id).data.entity().map_or(0, |e| e.kind)) {
        // 0x5D3DC6..0x5D3E30: the gang's accountant / lawyer pointer (+0x488 / +0x48C) = 0 when it is he, the
        // report, OrderList_clear on +0x88, +0x74 = +0x78 = 0, "DEAD!" (run 23)
        super::lt_die::civilian_die_hood(p, w);
    } else {
        crate::incidents::death(w, p.id);
    }
    if !burning && p.body.life != 4 {
        p.store(w);
        super::death_report::report_kind6(w, p.id, 2);
    }
    // Unlike Hood_die / Hood1C_die at the death transition, the generic Civilian_behave die goal does not notify
    // every entry in the dying person's seen list. The original leaves this counter unchanged here (verified against
    // the resident and staff branches). Retain the existing transient-list reset; only the notification is removed.
    set_seen_list(w, p.id, &SeenList::default());
    // The observed fall and burning paths retain the existing flee flag when retiring the body.
    p.body.life = 2;
    // the tile (corpse flag, body list), then the lists: out of +0x124, into +0x24, out of +0x04, +0xE4, +0x104,
    // +0x144 (0x5D3EA7..0x5D45CC; the burning branch adds to +0x24 before leaving +0x04, same result)
    let id = p.id;
    w.lay_body(id, p.body.pos.x, p.body.pos.y);
    w.list_remove(GameList::MixedA, id);
    w.list_add_unique(GameList::Objects, id);
    for l in [GameList::Residents, GameList::T15, GameList::T16, GameList::T24] {
        w.list_remove(l, id);
    }
    p.goals.clear();
    officer::set_link(w, p.id, "+0x68", None);
    let at = p.body.pos;
    r.markers.body(w, r.stubs, r.d.map, id, at);
}

/// The fire goal (kind 9) of `Civilian_behave`: while `+0xE` < 100: `+0xE` += speed, the person runs along
/// (`+0xC`, `+0xD`) by the animation's step × speed, frame wraps; leaving onto a missing tile, a building or a
/// street kind ≥ 0x37 → slot `+0x30` (die); at 100 → die.
pub fn fire_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let speed = w.game.city.g_16d8.max(1);
    let g = p.goals.front().unwrap().clone();
    if g.b[0xE] as i8 >= 100 {
        r.store(w, p);
        die(w, r, p.id);
        // run 64 a: into p (keeps its allocations; p is unchanged when he is no person)
        r.load_into(w, p.id, p);
        return;
    }
    if let Some(h) = p.goals.front_mut() {
        h.b[0xE] = h.b[0xE].wrapping_add(speed);
    }
    let step = i32::from(r.d.anims.step(p.body.anim, p.body.dir, p.body.frame)) * i32::from(speed);
    let np = goals::pos_add(p.body.pos, (i32::from(g.i8(0xC)) * step) as i16, (i32::from(g.i8(0xD)) * step) as i16);
    p.body.frame = p.body.frame.wrapping_add(speed);
    let n = r.d.anims.frames(p.body.anim, p.body.dir);
    if n <= p.body.frame {
        p.body.frame %= n.max(1);
    }
    if (np.x, np.y) == (p.body.pos.x, p.body.pos.y) {
        p.body.pos = np;
        return;
    }
    let ok = r.d.map.tile(np.x.into(), np.y.into()).is_some_and(|t| t.kind == 0 && t.street_kind < 0x37);
    if ok {
        p.body.pos = np;
    } else {
        r.store(w, p);
        die(w, r, p.id);
        if let Some(q) = r.load(w, p.id) {
            *p = q;
        }
    }
}

/// The car of a vehicle goal (`+8`).
fn goal_car(p: &Person) -> Option<ObjId> {
    p.goals.front().and_then(|g| obj_of(g.u32(8)))
}

/// The vehicle goal (kind 10) of `Hood_tick` 0x6F22D0 (case at 0x6F5D20), the car is the goal's `+8`:
/// - phase 1 (get in): door part `+0x16` open (0x615360) → phase 2 and off the map (`Entity_unlink_from_map`
///   0x712810 at 0x6F5D5C); else the door is asked for (0x615240). No door close, no passenger list: the squad's
///   gangster does that (0x4C3DD0);
/// - phase 2 (riding): counter + 1, every 32 the look, every 16 (+8) slot `+0x58`; then a plain hood (0x1D) whose
///   gangster `+0xBC` has a car (`+0x154`) stands at the car's position;
/// - phase 3 (get out): door open → he steps out at the door (0x615140, virtual `+4`: back on the map), the goal is
///   popped and deleted (no slot `+0x80`); else the door is asked for;
/// - any other phase: popped and deleted, slot `+0x80`.
///
/// No car (a goal without its `+8`): the original would call the door methods on a null car; here he waits. Not
/// reached (run 49 a6): every kind-10 goal of a hood 0x1C / 0x1D / 0x1F in 490 saves (4 shipped + 486 kept `.sav`,
/// 1064 goals, head or not, phases 1 / 2 / 3) points at a live car (only officers 0x11 / 0x12 ride with none).
pub fn hood_vehicle_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let phase = p.goals.front().map_or(0, |g| g.b[0xC]);
    let part = p.goals.front().map_or(0, |g| g.b[0x16]);
    match phase {
        1 => {
            let Some(car) = goal_car(p) else { return };
            if crate::patrol::car_doors::door_open(w, r.d.vehicle_anims, car, part) {
                p.goals.front_mut().unwrap().b[0xC] = 2;
                r.store(w, p);
                w.unlink_from_map(p.id);
            } else {
                crate::patrol::car_doors::request(w, car, part);
            }
        }
        3 => {
            let Some(car) = goal_car(p) else { return };
            if crate::patrol::car_doors::door_open(w, r.d.vehicle_anims, car, part) {
                step_out(p, w, r, car, part);
                p.goals.pop_front();
            } else {
                crate::patrol::car_doors::request(w, car, part);
            }
        }
        2 => {
            p.body.counter = p.body.counter.wrapping_add(1);
            if p.body.counter & 0x1F == 0 {
                prune_and_look(p, w, r);
            }
            if p.body.counter.wrapping_add(8) & 0xF == 0 {
                super::messages::deliver_pending(p, w, r); // slot +0x58
            }
            if p.body.class == 0x1D {
                if let Some(car) = officer::link_obj(w, p.id, "+0xBC").and_then(|l| officer::link_obj(w, l, "+0x154")) {
                    if let Some(cp) = pos_of(w, car) {
                        p.body.pos = cp;
                    }
                }
            }
        }
        _ => {
            p.goals.pop_front();
            start_goal(p, w, r);
        }
    }
}

/// Out of the car at door `part` (0x615140; the car's own position when the part does not exist), virtual `+4`
/// (`Civilian_set_pos` 0x5D1E50 for every hood class: `+0x6C` from the new tile, then `Entity_set_pos` 0x7125C0;
/// run 36 A, emulator: busy sds.02 tick 4840, a hood out of his car at a kind-0 street tile kept the kind 2 of the
/// tile he got in on, and his kerb check at tick 4860 took the wrong side): the position written and the tile
/// joined again ([`World::place_on_map`]).
pub(super) fn step_out(p: &mut Person, w: &mut World, r: &mut PeopleRun, car: ObjId, part: u8) {
    if let Some(d) = crate::patrol::car_doors::door_pos(w, r.d.vehicle_anims, car, part) {
        people::civilian_set_pos(&mut p.body, r.d.map, d);
    }
    r.store(w, p);
    w.place_on_map(p.id);
}

/// Unlinks him from the map (0x712810) with his current position (written first: the World's tile lists read the
/// stored position).
fn off_map(p: &Person, w: &mut World, r: &mut PeopleRun) {
    r.store(w, p);
    w.unlink_from_map(p.id);
}

/// The vehicle goal (kind 10) of `HoodBase_tick` 0x460AE0 (read from the disassembly 0x460B38..0x460BC0; the car is
/// the goal's `+8`): phase 1 → phase 2 and off the map (0x712810 at 0x460B73, no door); phase 2: counter + 1,
/// slot `+0x58` when `(counter + 8) & 0xF == 0`; phase 3: virtual `+4` to the car's position (back on the map),
/// popped and deleted (no slot `+0x80`); any other phase: popped and deleted, slot `+0x80` (`Person_start_goal`).
pub fn hoodbase_vehicle_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    match p.goals.front().map_or(0, |g| g.b[0xC]) {
        1 => {
            p.goals.front_mut().unwrap().b[0xC] = 2;
            off_map(p, w, r);
        }
        2 => {
            p.body.counter = p.body.counter.wrapping_add(1);
            if p.body.counter.wrapping_add(8) & 0xF == 0 {
                super::messages::deliver_pending(p, w, r);
            }
        }
        3 => {
            // no car: the original reads a null car's position (not reached in 490 saves, see above)
            if let Some(cp) = goal_car(p).and_then(|c| pos_of(w, c)) {
                // virtual +4: Civilian_set_pos (+0x6C from the tile, as step_out)
                people::civilian_set_pos(&mut p.body, r.d.map, cp);
            }
            r.store(w, p);
            w.place_on_map(p.id);
            p.goals.pop_front();
        }
        _ => {
            p.goals.pop_front();
            let has = p.order.is_some();
            let mut ctx = r.ctx(w);
            goals::start_goal(&mut p.body, &mut p.goals, has, &mut ctx);
        }
    }
}

/// The head goal of a squad hood as the gangster's car code sees it: a tail goal (kind 6) stands for its own head.
fn rider_head(m: &Person) -> Option<&Goal> {
    let g = m.goals.front()?;
    if g.kind() == 6 {
        g.sub.front()
    } else {
        Some(g)
    }
}

/// Whether `m` sits in a car: a vehicle goal (kind 10) past phase 1.
fn seated(m: &Person) -> bool {
    rider_head(m).is_some_and(|g| g.kind() == 10 && g.b[0xC] != 1)
}

/// The vehicle goal (kind 10) of `Hood1C_tick` 0x4C3DD0 (gangsters; his car `+0x154`):
/// - phase 1 (get in, 0x4C4212): door part `+0x16` open (0x615360), asked for (0x615240) every tick. He waits while
///   a hood of his squad `+0x114` is not seated yet (no goal, or the head — under a tail goal its own head — is not
///   a vehicle goal, or one still in phase 1), and on a kidnap order (0x14) while the target `+0x1C` (not himself)
///   runs his own squad (`+0x84` bit 19), has an order and is not seated (head not a vehicle goal or in phase 1).
///   Ready: off the map (0x712810 at 0x4C4351), phase 2; unless `+0x84` bit 7: all doors close (0x6152B0), he joins
///   the passengers (unique) and the car drives to the goal's `+0x10` (`Vehicle_go_to` 0x617010);
/// - phase 2: `Hood_tick` (its vehicle goal riding phase); with a car: the doors close unless `+0x84` bit 7, he
///   stands at the car's position;
/// - phase 3 (get out, 0x4C45D2): door open and no hood of the squad still in a vehicle goal (any phase) → at the
///   door (virtual `+4`, back on the map), out of the passengers, the goal popped; unless the new head is a tail goal
///   on a "follow" order (0x12) far from its place (|dx| or |dy| ≥ 0x240 sub-units from him: `Pos_dx_sub` 0x60AC90 /
///   `Pos_dy_sub` 0x60ACC0 with this = his `+4`, arg = the order's `+0x14`, absolute value; 0x4C4839..0x4C486B, run 48 a)
///   the order is planned to the goal's `+0x10` (type 0 for the call, `+0x50` = 0);
///   all doors close, slot `+0xC8` (copy to the squad), slot `+0x80`, the goal deleted. Not ready: the door is
///   asked for;
/// - any other phase: popped and deleted, slot `+0x80`.
pub fn gangster_vehicle_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    use crate::patrol::car_doors;
    let head = p.goals.front().unwrap().clone();
    let car = officer::link_obj(w, p.id, "+0x154");
    let part = head.b[0x16];
    let squad: Vec<Person> = w.obj(p.id).child_list("hoods").iter().filter_map(|&h| r.load(w, h)).collect();
    match head.b[0xC] {
        1 => {
            let Some(car) = car else { return };
            let mut ready = car_doors::door_open(w, r.d.vehicle_anims, car, part);
            car_doors::request(w, car, part);
            if !squad.iter().all(seated) {
                ready = false;
            }
            if let Some(o) = &p.order {
                if o.f_10 == 0x14 {
                    if let Some(t) = officer::link_obj(w, p.id, "route.+0x1C").filter(|&t| t != p.id) {
                        if let Some(tp) = r.load(w, t) {
                            let head_in = tp.goals.front().is_some_and(|g| g.kind() == 10 && g.b[0xC] != 1);
                            if tp.body.f_84 & 0x80000 != 0 && tp.order.is_some() && !head_in {
                                ready = false;
                            }
                        }
                    }
                }
            }
            if !ready {
                return;
            }
            off_map(p, w, r);
            p.goals.front_mut().unwrap().b[0xC] = 2;
            if p.body.f_84 & 0x80 != 0 {
                return;
            }
            car_doors::close_all(w, car);
            crate::car_riders::add_passenger(w, car, p.id);
            crate::patrol::squad::go_to_goal(w, r, p, car, false);
        }
        2 => {
            people::hood_tick(p, w, r);
            if let Some(car) = car {
                if p.body.f_84 & 0x80 == 0 {
                    car_doors::close_all(w, car);
                }
                if let Some(cp) = pos_of(w, car) {
                    p.body.pos = cp;
                }
            }
        }
        3 => {
            let Some(car) = car else { return };
            let mut ready = car_doors::door_open(w, r.d.vehicle_anims, car, part);
            if squad.iter().any(|m| rider_head(m).is_some_and(|g| g.kind() == 10)) {
                ready = false;
            }
            if !ready {
                car_doors::request(w, car, part);
                return;
            }
            step_out(p, w, r, car, part);
            crate::car_riders::remove_passenger(w, car, p.id);
            p.goals.pop_front();
            let tailing = p.goals.front().is_some_and(|g| g.kind() == 6);
            let far = p.order.as_ref().is_some_and(|o| {
                let to = Pos { x: o.pos_14.x, y: o.pos_14.y, sx: o.pos_14.f_4 as i8, sy: o.pos_14.f_5 as i8 };
                o.f_10 == 0x12 && (goals::sub_dx(p.body.pos, to).abs() >= 0x240 || goals::sub_dy(p.body.pos, to).abs() >= 0x240)
            });
            if !(tailing && far) {
                plan_to(p, w, r, head.pos(0x10));
            }
            car_doors::close_all(w, car);
            super::gangster_orders::copy_order_to_squad(p, w, r);
            start_goal(p, w, r);
        }
        _ => {
            p.goals.pop_front();
            start_goal(p, w, r);
        }
    }
}

/// `Order_plan` 0x568870 with the order's type set to 0 and its place to `to` for the call (`+0x50` = 0, so the
/// cached list is not cleared): a path from his position to `to` in front of his goals (run = order flag bit 4,
/// look = bit 3). No order: nothing (the original reads a null order; run 49 a3: not reachable, both callers run
/// inside a goal tick and goals live in the order's list, `Person::store`).
fn plan_to(p: &mut Person, w: &mut World, r: &mut PeopleRun, to: Pos) {
    let Some(o) = &p.order else { return };
    let f = people::order_flags(o);
    r.markers.set_planned(p.id, o, true); // +0x50 = 0 before the call, then 1
    let from = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, to, ((f >> 4) & 1) as u8, ((f >> 3) & 1) as u8);
}

/// The vehicle goal (kind 10) of `Civilian_behave` 0x5D2740 (case 0x5D4DBC, read from the disassembly; the vehicle
/// is the goal's `+8`):
/// - phase 1: off the map (0x712810 at 0x5D4E00), then 0x622410(him, goal `+0x10`) on the vehicle → phase 2 when
///   it returns 1, else phase 3. 0x622410 looks him up in the vehicle's stop list `+0x164` (`{person, stop}`, the
///   tram's riders, not modelled: [`super::tram`]) — not found returns 0, so here he always goes to phase 3
///   (counted stub). Run 50 a2: exact, the list is never filled (0x622410 itself only looks up and removes; no
///   code appends to a vehicle's `+0x164`, see [`super::tram`]);
/// - phase 2: with a vehicle he stands at its position;
/// - phase 3: virtual `+4` to the vehicle's position (back on the map), out of its passengers `+0x28`, the goal
///   popped; the order becomes for good a goto (type 0, flag bit 4 = run, `+0x50` = 0) to the goal's `+0x10`,
///   planned (`Order_plan` 0x568870), slot `+0x80`, the goal deleted;
/// - any other phase: popped and deleted, slot `+0x80`.
pub fn civilian_vehicle_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let head = p.goals.front().unwrap().clone();
    let car = obj_of(head.u32(8));
    let start = |p: &mut Person, w: &mut World, r: &mut PeopleRun| {
        let has = p.order.is_some();
        let mut ctx = r.ctx(w);
        goals::start_goal(&mut p.body, &mut p.goals, has, &mut ctx);
    };
    match head.b[0xC] {
        1 => {
            off_map(p, w, r);
            r.stubs.hit("0x622410 vehicle stop list +0x164 (tram riders not modelled: not found, phase 3)");
            p.goals.front_mut().unwrap().b[0xC] = 3;
        }
        2 => {
            if let Some(cp) = car.and_then(|c| pos_of(w, c)) {
                p.body.pos = cp;
            }
        }
        3 => {
            if let Some(cp) = car.and_then(|c| pos_of(w, c)) {
                p.body.pos = cp;
            }
            r.store(w, p);
            w.place_on_map(p.id);
            if let Some(c) = car {
                crate::car_riders::remove_passenger(w, c, p.id);
            }
            p.goals.pop_front();
            let to = head.pos(0x10);
            if let Some(o) = p.order.as_mut() {
                o.pos_14 = formats::save::objects::Pos { x: to.x, y: to.y, f_4: to.sx as u8, f_5: to.sy as u8 };
                o.f_10 = 0;
                let f = people::order_flags(o);
                people::set_order_flags(o, f | 0x10);
            }
            plan_to(p, w, r, to);
            start(p, w, r);
        }
        _ => {
            p.goals.pop_front();
            start(p, w, r);
        }
    }
}

/// Slot `+0x90` (set on fire, 0x5DC080; the officers 0x11..0x14 have it too (vtables 0x77F530 / 0x782360 /
/// 0x77E000 / 0x77FD68), with their own slot `+0x80` (0x519470 / 0x4279C0) and die (`+0x30`); gangsters /
/// lieutenants have 0x4E25C0: the same plus their business, below): only an alive person; life state 4 (burning); an order if none (target = his position); unless
/// he already burns (head = fire goal): a fire goal (kind 9) whose direction is `rand() % 3 − 1` twice outside a
/// building, or towards the building's street door (0x6071E0; no door → slot `+0x30`) with a random spot on his
/// tile (`rand() % 0x60` twice); (0, 0) becomes (1, 0); its counter `+0xE` = `rand() % 100`; pushed at the head,
/// slot `+0x80`. (Global 0x902860 = 7 makes him die at once: it is `GetSystemDefaultLangID() & 0x3FF` (0x72A0C1),
/// 7 = German, the German release's rule (no burning people; also dialog 0x83 "German operating system
/// detected"). The port behaves as the international release on a non-German Windows; decided run 47 V.)
pub fn set_on_fire(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let class = class_of(w, id);
    if class == 0x1E {
        boss_die(w, r, id);
        return;
    }
    person_set_on_fire(w, r, id);
    if matches!(class, 0x1C | 0x1F) {
        gangster_fire_business(w, r.d.map, id);
    }
}

/// A gang boss (0x1E) set on fire: his slot `+0x90` 0x6E1140 jumps to his slot `+0x30` 0x6D9C20 (no fire goal, no
/// draws; emulator: `building_damage_golden` d_k2g_*, the boss standing on his own kind-2 tile): in life state 0 or
/// 4 the week report 0x438480, `LastWeekReport_burned` 0x43AB60(him, 2) unless state 4 (with his name strings,
/// [`super::death_report`]), "DEAD!" 0x480530 unless gang 0xF, life state 2; then always
/// `Entity_unlink_from_map` 0x712810.
fn boss_die(w: &mut World, _r: &mut PeopleRun, id: ObjId) {
    let state = w.obj(id).data.life_state().unwrap_or(0);
    if state == 0 || state == 4 {
        let f84 = w.obj(id).data.hood_base().map_or(0xF, |h| h.flags);
        super::death_report::report_dead_obj(w, id, f84);
        if state != 4 {
            super::death_report::report_kind6(w, id, 2);
        }
        if let Some(pos) = crate::message_log::pos_of(w, id) {
            crate::message_log::dead(w, id, f84, pos);
        }
        if let Some(a) = w.obj_mut(id).data.actor_mut() {
            a.bits_24b = 2;
        }
    }
    w.unlink_from_map(id);
}

/// The tail of the gangster / lieutenant slot `+0x90` 0x4E25C0 (after `Person_set_on_fire` 0x5DC080, whatever it
/// did): running a business (`+0x150` bit 0), the tile at his `+0x3E` / `+0x3F` is a building (slot `+0x20` kind
/// 1..11) whose controller (slot `+0xA8`) is he → slot `+0xAC(+0x74)`: `Tile_set_controller` 0x525710 with his
/// gang (which also clears the tile's attack counter `+0x3C`). A linked part tile (slots forwarded
/// to its anchor) would be read as itself here; not reached:
/// run 49 a5 scan of 489 saves (4 shipped + 485 kept `.sav`): no gangster / lieutenant has a linked part at
/// `+0x3E` / `+0x3F` (business runners: kind 2 / 3 / 6 / 9 tiles, kind 3 / 9 always the anchor).
fn gangster_fire_business(w: &mut World, map: &crate::map::Map, id: ObjId) {
    let running = match &w.obj(id).data {
        crate::world::ObjData::T1C(t) => t.b_0 & 1 != 0,
        crate::world::ObjData::T1F(t) => t.base.b_0 & 1 != 0,
        _ => false,
    };
    if !running {
        return;
    }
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
    let gang = w.obj(id).link("+0x74").and_then(crate::world::Ref::obj);
    // the released controller goes home with his virtual +4 (person_set_pos: street kind, sub-tile bytes, tile lists),
    // as the arrest business branch verified in run 29 (`set_controller_on`, run 30 E)
    crate::tile_controller::set_controller_on(w, Some(map), bi, k, gang);
}

/// `Person_set_on_fire` 0x5DC080 (see [`set_on_fire`]).
fn person_set_on_fire(w: &mut World, r: &mut PeopleRun, id: ObjId) {
    let Some(mut p) = r.load(w, id) else { return };
    if p.body.life != 0 {
        return;
    }
    p.body.life = 4;
    if p.order.is_none() {
        let mut o = people::new_order(r.next_order_id);
        o.pos_14.x = p.body.pos.x;
        o.pos_14.y = p.body.pos.y;
        p.order = Some(o);
    }
    if p.goals.front().is_some_and(|g| g.kind() == 9) {
        r.store(w, &p);
        return;
    }
    let in_building = r.d.map.tile(p.body.pos.x.into(), p.body.pos.y.into()).is_some_and(|t| (1..12).contains(&(t.kind as i8)));
    let (mut dx, dy);
    if !in_building {
        dx = w.rng.next() % 3 - 1;
        dy = w.rng.next() % 3 - 1;
    } else {
        let mut door = p.body.pos;
        if !crate::path::street_door(r.d.map, &mut w.rng, &mut door) {
            r.store(w, &p);
            die(w, r, id);
            return;
        }
        dx = (i32::from(door.x) - i32::from(p.body.pos.x)).signum();
        dy = (i32::from(door.y) - i32::from(p.body.pos.y)).signum();
        p.body.pos.sx = (w.rng.next() % 0x60) as i8;
        p.body.pos.sy = (w.rng.next() % 0x60) as i8;
    }
    if dx == 0 && dy == 0 {
        dx = 1;
    }
    let mut g = Goal::new(9);
    g.b[0xC] = dx as u8;
    g.b[0xD] = dy as u8;
    g.b[0xE] = (w.rng.next() % 100) as u8;
    p.goals.push_front(g);
    slot_80(&mut p, w, r);
    r.store(w, &p);
}

/// `Hood_tail_tick` 0x5DE7D0 (tail goal, kind 6, of plain hoods; the caller did the look every 12 ticks): a
/// dead target is looked up by id ([`super::tail::refresh_target`]) and dropped when the object found is not alive; every `32 / speed`
/// ticks (offset 16) without the "in sight" bit 6 of `+0x18` slot `+0xBC(0x10, 0, target)` looks for him
/// ([`search`]; found: the bit set and the leader told, message 2, a stub), with it a lost sight (slot `+0x44`) clears the bit and tells the
/// gangster (message 5, a stub); then, if the goal is still the head, [`tail_follow`].
pub fn hood_tail_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let speed = w.game.city.g_16d8.max(1);
    if let Some(t) = target(p) {
        if !alive(w, t) {
            set_target(p, super::tail::refresh_target(w, t));
        }
    }
    let per = (32 / u32::from(speed)).max(1);
    if (u32::from(p.body.counter) + 0x10) % per == 0 {
        let bits = p.goals.front().map_or(0, |g| g.u32(0x18));
        if bits & 0x40 == 0 {
            // officers (policemen 0x11, FBI agents 0x13): slot +0xBC(0x10, 0, target) = Officer_find_near
            // 0x51A550 / 0x428AE0 (run 30 E)
            let found = if matches!(p.body.class, 0x11..=0x14) {
                target(p).is_some_and(|t| crate::patrol::steps::find_near(p, w, r, t))
            } else {
                search(p, w, r, target(p)).is_some()
            };
            if found {
                if let Some(g) = p.goals.front_mut() {
                    g.set_u32(0x18, bits | 0x40);
                }
                tail_tell_leader(p, w, r, target(p), 2);
            }
        } else {
            let t = target(p);
            // officers: slot +0x44 = Police_can_see 0x5199B0 / 0x427FE0 (run 30 E)
            let officer = matches!(p.body.class, 0x11..=0x14);
            let from = p.body.pos;
            if !t.is_some_and(|t| if officer { crate::patrol::officer::can_see(w, r, from, t) } else { can_see(p, w, r, t) }) {
                if let Some(g) = p.goals.front_mut() {
                    g.set_u32(0x18, bits & !0x40);
                }
                tail_tell_leader(p, w, r, t, 5);
            }
        }
    }
    if p.goals.front().is_some_and(|g| g.kind() == 6) {
        tail_follow(p, w, r);
    }
}

/// The message of `Hood_tail_tick` 0x5DE7D0 to the tailer's leader (run 31 B): policemen (0x11) and FBI agents
/// (0x13) tell their detective / FBI leader `+0x88`, plain hoods (0x1D) their gangster `+0xBC`, slot `+0x5C(target,
/// code)` (2 found, 5 lost: the leader recounts his order's `+0x20`). Other classes send nothing. He is stored
/// first: the leader's count reads his tail goal from the world.
fn tail_tell_leader(p: &Person, w: &mut World, r: &mut PeopleRun, t: Option<ObjId>, code: u8) {
    let leader = match p.body.class {
        0x11 | 0x13 => officer::link_obj(w, p.id, "+0x88"),
        0x1D => officer::link_obj(w, p.id, "+0xBC"),
        _ => return,
    };
    let Some(l) = leader else {
        r.stubs.hit("Hood_tail_tick: message to a NULL leader (original: crash)");
        return;
    };
    r.store(w, p);
    super::messages::send(w, r, l, t, code);
}

/// `Tail_follow` 0x5E0160: the next goal of the tail goal's own list (`+0xC`) runs one tick as the person's head
/// goal: pushed on the person's list, started (slot `+0x80`, the action kept), the person's own tick (slot
/// `+0x4C`) with `+0x64` bit 19 clear, then bit 19 set; while the order is the same, the sub goal — if it is
/// still on the list — goes back to the front of the tail's list. An empty tail list gets a stop goal (mode 1)
/// and the counter + 1.
pub fn tail_follow(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    tail_follow_at(p, w, r, 0);
}

pub(crate) fn tail_follow_at(p: &mut Person, w: &mut World, r: &mut PeopleRun, tail_index: usize) {
    let Some(sg) = p.goals.get_mut(tail_index).and_then(|g| g.sub.pop_front()) else {
        if let Some(g) = p.goals.get_mut(tail_index) {
            let mut st = Goal::new(1);
            st.b[0xA] = 1;
            g.sub.push_front(st);
        }
        p.body.counter = p.body.counter.wrapping_add(1);
        return;
    };
    let had_order = p.order.is_some();
    let behind = p.goals.len();
    // the sub goal's identity for the search below (the original keeps its pointer): its kind and, for a walk
    // goal, its target
    let key = |g: &Goal| (g.kind(), if g.kind() == 2 { Some(g.pos(0xA)) } else { None });
    let mine = key(&sg);
    p.goals.push_front(sg);
    let action = p.body.action;
    // slot +0x80 by class (run 31 B: officers 0x519470 / 0x4279C0)
    super::messages::start_goal(p, w, r);
    p.body.action = action;
    p.body.anim = people::anim_index(r.d.actions, p.body.body, action);
    p.body.flags &= !0x80000;
    own_tick(p, w, r);
    p.body.flags |= 0x80000;
    // `GoalList_remove` 0x5630C0 finds the sub goal anywhere on the person's list (run 35 B: a stop goal the own
    // tick pushed in front of it kept the walk goal off the tail list, busy week sadasd.01 tick 1582); it goes back
    // to the front of the tail goal's list. Here: among the goals in front of the ones that were there before.
    if had_order && p.order.is_some() && p.goals.len() > behind {
        let front = p.goals.len() - behind;
        let tail_at = front + tail_index;
        if tail_at < p.goals.len() && p.goals[tail_at].kind() == 6 {
            if let Some(i) = (0..front).find(|&i| key(&p.goals[i]) == mine) {
                let back = p.goals.remove(i).unwrap();
                p.goals[tail_at - 1].sub.push_front(back);
            }
        }
    }
}

/// Slot `+0x4C` (his own tick) as `Tail_follow` calls it (run 31 B, vtables 0x782360 / 0x77FD68 / 0x77F530):
/// policemen / FBI agents `Person11_tick` 0x516A70 / `Person13_tick` 0x425A90 ([`officer::engine`]), detectives /
/// FBI leaders `Person12_tick` 0x743CE0 / `Person14_tick` 0x5815C0 (bit 19 is clear here, so without the squad's
/// ticks); run 34 AE: gangsters (vtable 0x77EF60) `Hood1C_tick` 0x4C3DD0 ([`people::gangster_tick`]: its stop
/// case sets a squad-wait stop's `+8` = 1 when the squad is ready, so the stop ends and is not put back; a busy
/// week's car tail kept it for ever), lieutenants (0x77E848) `Hood1F_tick` 0x496DF0
/// ([`people::lieutenant_tick`], with his people), everyone else `Hood_tick` 0x6F22D0 ([`people::hood_tick`]).
fn own_tick(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    match p.body.class {
        0x11..=0x14 => {}
        0x1C => return people::gangster_tick(p, w, r),
        0x1F => return people::lieutenant_tick(p, w, r),
        _ => return people::hood_tick(p, w, r),
    }
    let st = officer::Street::build(w);
    let o = officer::OfficerOptions { fix_gb2: r.opts.fix_gb2, fix_gp4: r.opts.fix_gp4, fix_gq10: r.opts.fix_gq10 };
    if matches!(p.body.class, 0x12 | 0x14) {
        crate::patrol::squad::boss_step(p, w, r, &st, o, &mut false);
    } else {
        officer::engine(p, w, r, &st, o);
    }
}

// The golden modules are emulator outputs, generated by `tools/tickgoalcases.py` and gitignored; `crates/sim/build.rs`
// copies them into `OUT_DIR` when they exist and writes empty stubs otherwise, so a clean checkout builds its tests
// (they then report a skip).
#[cfg(test)]
mod gold {
    include!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/hood_goals_gold.rs"));
}

#[cfg(test)]
mod search_gold {
    include!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/hood_search_gold.rs"));
}

#[cfg(test)]
mod tests {
    use super::gold::*;
    use super::*;
    use crate::rng::GameRng;

    /// `Hood_tick` 0x6F304C..0x6F30A1: a dying gang member who slides past the map's edge leaves his tile's list, but
    /// his position stays as it was.
    #[test]
    fn a_gang_member_dying_at_the_edge_stays_on_his_last_tile() {
        dying_at_the_edge(crate::world::Class::Hood);
    }

    /// `Civilian_behave` 0x5D3338: the same for a resident. Found in a recorded campaign: the body lay at x = -1
    /// instead of 0, off the map, where no passer-by found it.
    #[test]
    fn a_resident_dying_at_the_edge_stays_on_his_last_tile() {
        dying_at_the_edge(crate::world::Class::Civilian);
    }

    #[test]
    fn an_officer_dying_at_the_edge_stays_on_his_last_tile() {
        dying_at_the_edge(crate::world::Class::T11);
    }

    fn dying_at_the_edge(class: crate::world::Class) {
        use crate::tick::TickState;
        use crate::world::Class;
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = match class {
            Class::Civilian => w.list(GameList::Residents).iter().copied().find(|&id| w.obj(id).class == class).expect("a resident"),
            Class::Hood => (0..w.gangs.len()).find_map(|g| w.obj(w.gangs[g].boss).child_list("hoods_a").first().copied()).expect("a gang member"),
            Class::T11 => ObjId(w.objects.iter().position(|o| o.class == class).expect("a police officer") as u32),
            _ => unreachable!(),
        };
        assert_eq!(w.obj(id).class, class);
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        // an animation that moves him
        let (anim, dir, frame) = (0..=255u8)
            .flat_map(|a| (0..16u8).flat_map(move |d| (1..8u8).map(move |f| (a, d, f))))
            .find(|&(a, d, f)| anims.frames(a, d) > f + 2 && anims.step(a, d, f) != 0)
            .expect("an animation with steps");
        for (x, off) in [(0, true), (8, false)] {
            let mut p = r.load(&w, id).unwrap();
            p.body.life = 1;
            p.body.pos = Pos { x, y: 7, sx: 1, sy: 48 };
            (p.body.anim, p.body.dir, p.body.frame) = (anim, dir, frame - 1);
            let mut goal = Goal::new(4);
            let back = if anims.step(anim, dir, frame) > 0 { -90i8 } else { 90 };
            goal.b[8] = back as u8;
            p.goals = [goal].into();
            r.store(&mut w, &p);
            w.place_on_map(id);
            assert_eq!(w.tile_people.tile_of(id), Some((x, 7)));
            let start = p.body.pos;
            match class {
                Class::Civilian => civilian_die_tick(&mut p, &mut w, &mut r),
                Class::Hood => hood_die_tick(&mut p, &mut w, &mut r),
                Class::T11 => {
                    use crate::patrol::officer;
                    p.order = Some(people::new_order(&mut 73));
                    officer::engine(&mut p, &mut w, &mut r, &officer::Street, Default::default());
                }
                _ => unreachable!(),
            }
            if off {
                assert_eq!(p.body.pos, start, "past the edge he stays where he was");
                assert!(w.tile_people.is_off_map(id));
            } else {
                assert!((0..8).contains(&p.body.pos.x), "inside the city he slides on");
                assert!(!w.tile_people.is_off_map(id));
            }
        }
    }

    /// An owner has no civilian route or dying animation. The hit must still remove him
    /// from the shop and the live actor list, leaving his identity for the case.
    #[test]
    fn kill_retires_the_shopkeeper_at_once() {
        use crate::tick::{building_attack::save_tile, TickState};
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped: shopkeeper hit needs a scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let (id, bi, k) = w.lists.actors.iter().find_map(|&id| {
            let a = w.obj(id).data.actor()?;
            let (bi, k) = save_tile(&w, a.f_3e.into(), a.f_3f.into())?;
            let tile = &w.game.city.blocks[bi].tiles[k];
            (tile.kind == 3 && tile.a == -1 && w.tile_links.find(bi, k)?.f_2c.obj() == Some(id)).then_some((id, bi, k))
        }).expect("independent shop");
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        assert!(alive(&w, id));
        die(&mut w, &mut r, id);
        assert_eq!(w.obj(id).data.life_state(), Some(3));
        assert!(!w.lists.actors.contains(&id));
        assert!(w.lists.objects.contains(&id));
        assert_eq!(w.tile_links.find(bi, k).unwrap().f_2c.obj(), None);
        assert_ne!(w.game.city.blocks[bi].tiles[k].base.b_8 & 2, 0);
    }

    /// A member of a street group loses the link to his leader when he is hit (slot `+0x30`, 0x702F70), not at the end
    /// of the week; the others keep theirs.
    #[test]
    fn a_dying_group_member_leaves_his_leader() {
        use crate::tick::TickState;
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let leader = w.lists.t23[0];
        let members = w.obj(leader).child_list("members").to_vec();
        let led = |w: &World| members.iter().filter(|&&m| officer::link_obj(w, m, "+0x70") == Some(leader)).count();
        assert_eq!(led(&w), members.len());
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        die(&mut w, &mut r, members[2]);
        assert_eq!(r.load(&w, members[2]).unwrap().body.life, 1);
        assert_eq!(officer::link_obj(&w, members[2], "+0x70"), None);
        assert_eq!(led(&w), members.len() - 1);
    }

    /// The observed fallen and burning transitions retain bit 17 in the saved flags.
    #[test]
    fn civilian_death_keeps_the_flee_flag_in_the_retired_list() {
        use crate::tick::TickState;
        use crate::world::Class;
        let Ok(dir) = formats::GameDir::locate(&[]) else {
            eprintln!("skipped: the civilian transition needs a scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.list(GameList::Residents).iter().copied().find(|&id| w.obj(id).class == Class::Civilian).unwrap();
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        for burning in [false, true] {
            let mut p = r.load(&w, id).unwrap();
            p.body.life = 1;
            p.body.flags |= 1 << 17;
            p.body.frame = anims.frames(p.body.anim, p.body.dir) - 1;
            if burning {
                p.body.body = 0xC;
            }
            let mut goal = Goal::new(4);
            goal.b[0xA] = u8::from(!burning);
            p.goals = [goal].into();
            civilian_die_tick(&mut p, &mut w, &mut r);
            r.store(&mut w, &p);
            assert_eq!(p.body.life, 2);
            assert!(w.list(GameList::Objects).contains(&id));
            assert_eq!(w.obj(id).data.civilian().unwrap().bits_64[8], 1);
        }
    }

    #[test]
    fn spotted_report_carries_the_copied_order_target_reference() {
        use crate::world::{ObjId, Ref, World};
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        let mut found = None;
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let w = World::from_save(save, tables.clone());
            let ids = (0..w.objects.len() as u32).map(ObjId).collect::<Vec<_>>();
            let target = ids.iter().copied().find(|&id| !w.is_removed(id) && crate::tick::people::Person::load(&w, id).is_some());
            let spotter = ids.iter().copied().find(|&id| {
                !w.is_removed(id) && target != Some(id) && w.obj(id).data.hood_base().is_some()
            });
            if let (Some(target), Some(spotter)) = (target, spotter) {
                let order_target = ids.into_iter().find(|&id| id != target && !w.is_removed(id));
                found = Some((w, target, spotter, order_target));
                break;
            }
        }
        let Some((mut w, target, spotter, Some(order_target))) = found else { return };
        let human_gang = w.values.g_505;
        if let Some(h) = crate::tick::people::hood_base_mut(&mut w.obj_mut(spotter).data) {
            h.flags = u32::from(human_gang);
        }
        crate::patrol::officer::set_link(&mut w, spotter, "+0x74", Some(target));
        crate::patrol::officer::set_link(&mut w, target, "route.+0x1C", Some(order_target));
        w.game.report.entries.clear();
        w.game_links.retain(|l| !l.field.starts_with("report."));
        let mut next_order = 0x100;
        let order = crate::tick::people::new_order(&mut next_order);
        report_spotted(&mut w, &mut next_order, spotter, target, Some(&order));
        let k = (w.game.report.entries.len() - 1) as u32;
        assert!(matches!(w.game.report.entries[k as usize].data, formats::save::report::EntryData::OptObject { object: Some(_), .. }));
        assert!(w.game_links.iter().any(|l| {
            l.field == "report.object" && l.at[0] == k && l.target == Ref::To(order_target)
        }));
    }

    #[test]
    fn killed_frees_the_order_queue_of_every_hood_class() {
        use crate::world::{Class, ObjId, Ref};
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        let mut found = None;
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let w = World::from_save(save, tables.clone());
            let ids = (0..w.objects.len() as u32).map(ObjId).collect::<Vec<_>>();
            // a gangster (T1C) with a queued route -- the class the die path used to skip
            if let Some(id) = ids.into_iter().find(|&id| {
                matches!(w.obj(id).class, Class::T1C) && w.obj(id).data.hood_base().is_some_and(|h| !h.routes.is_empty())
            }) {
                found = Some((w, id));
                break;
            }
        }
        let Some((mut w, id)) = found else { return };
        let mut p = crate::tick::people::Person::load(&w, id).expect("a person");
        assert!(p.body.life == 0);
        // the die path's world part (`killed`): life state 2, into `+0x24`, queue freed, queue links gone
        let _ = Ref::Null;
        killed(&mut p, &mut w);
        assert_eq!(p.body.life, 2);
        assert_eq!(w.obj(id).data.hood_base().map_or(0, |h| h.routes.len()), 0, "the queue is freed with him");
        assert!(w.list(crate::world::GameList::Objects).contains(&id), "the body is in the +0x24 list");
        assert!(w.obj(id).links.iter().all(|l| !l.field.starts_with("routes")), "the queue links are gone");
    }

    #[test]
    fn a_recent_sighting_can_suppress_only_the_report() {
        let check = |allow_seen, alive, los, seen, stealth, intel| {
            let mut rng = crate::rng::GameRng::new(42);
            let result = search_accepts(0x1D, allow_seen, alive, los, seen, stealth, intel, &mut rng);
            (result, rng.seed)
        };
        let (original, seed) = check(false, true, true, 1, 0, 100);
        assert_eq!(original, (false, false));
        assert_eq!(check(true, true, true, 1, 0, 100), ((true, false), seed));
        assert_eq!(check(true, true, true, 0, 0, 100), ((true, true), seed));
        assert_eq!(check(true, true, true, 1, 255, 0), ((false, false), seed));
        assert_eq!(check(true, false, true, 1, 0, 100), ((false, false), 42));
        assert_eq!(check(true, true, false, 1, 0, 100), ((false, false), 42));
    }

    #[test]
    fn search_matches_the_original() {
        use super::search_gold::GOLD_SEARCH;
        if GOLD_SEARCH.is_empty() {
            eprintln!("skipped: no hood-search goldens here (tools/tickgoalcases.py search-gold)");
            return;
        }
        for &(name, seed, lay, class, life, los, seen, stealth, intel, _gang, found, draws) in GOLD_SEARCH {
            const T: u32 = 1;
            let ents: Vec<(u32, u8, Vec<u32>)> = lay
                .chars()
                .enumerate()
                .map(|(k, c)| match c {
                    'T' => (T, class, vec![]),
                    'O' => (10 + k as u32, 0x10, vec![]),
                    'C' => (10 + k as u32, 0x0D, vec![20, T]),
                    _ => (10 + k as u32, 0x0D, vec![20]),
                })
                .collect();
            let mut rng = GameRng::new(seed);
            let mut n = 0;
            let got = search_walk(&ents, T, &mut |passenger| {
                let before = rng;
                let r = search_accepts(class, passenger, life == 0, los, seen, stealth, intel, &mut rng).0;
                if rng != before {
                    n += 1;
                }
                r
            });
            assert_eq!((got, n), (found, draws), "{name}");
        }
    }

    fn city_with_officials() -> Option<World> {
        use crate::world::GameAssets;
        let Ok(g) = formats::GameDir::locate(&[]) else {
            eprintln!("skipped: official replacement needs a scenario and the data files");
            return None;
        };
        let (Ok(scene), Ok(tables)) = (g.read("Scenarios/Scene1.dat"), formats::tables::Tables::load(&g)) else { return None };
        let (Ok(loc), Ok(heads), Ok(people), Ok(names)) = (
            g.read("Graphics/Map Graphics/locations.dat").map(|b| formats::locations::parse_locations(&b)),
            g.read("Graphics/Interface/640/Heads.dat").map(|b| formats::heads::parse(&b)),
            g.read("Graphics/PeopleSprites.dat").map(|b| formats::people::parse(&b)),
            g.read("Data/Names/Names.dat").map(|b| formats::pack::unpack(&b).and_then(|u| formats::names::parse(&u))),
        ) else {
            return None;
        };
        let (Ok(loc), Ok(heads), Ok(people), Ok(names)) = (loc, heads, people, names) else { return None };
        let assets = GameAssets::from_files(&loc, &heads, &people.look_groups, &names);
        Some(World::from_save(formats::save::parse(&scene).unwrap(), tables).after_game_load().with_assets(assets))
    }

    #[test]
    fn killing_mayor_starts_or_refreshes_the_race() {
        use crate::tick::TickState;
        for active in [false, true] {
            let Some(mut w) = city_with_officials() else { return };
            let old = w.lists.t20.unwrap();
            if active {
                crate::election_shares::start_world(&mut w).unwrap();
                w.game.chunk23.g_2555 = 3;
            }
            let mut state = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
            let data = people::TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
            die(&mut w, &mut r, old);
            assert_eq!(w.lists.t20, None);
            assert_eq!(w.obj(old).data.life_state(), Some(3));
            let race = crate::election_week::load(&w);
            assert_eq!(race.week, if active { 3 } else { 1 });
            assert!(!race.civ.contains(&Some(old)));
            if !active {
                assert_eq!(race.count, 2);
                assert!(race.hold);
                for _ in 0..6 {
                    crate::election_week::week_world(&mut w);
                }
                assert!(w.lists.t20.is_some());
            }
        }
    }

    /// A chief's replacement inside a tick (`PoliceChief_die` 0x578B40 / `FbiHead_die` 0x4F80D0 through [`die`]): the new
    /// chief's order takes one id from the tick's counter (global 0x79D59C), so the next order of the tick does not get
    /// it a second time (before the fix the counter was reset from the World's stale copy at the end of the tick: every
    /// later order id of the week was one too low against the native original), and the week report's kind-10 / kind-11
    /// entry names the new chief (`report.+8`, saved as his id). Skipped without the install.
    #[test]
    fn chief_replacement_takes_its_order_id_from_the_tick_counter() {
        use crate::tick::TickState;
        use crate::world::{GameAssets, Ref};
        let Some(mut w) = city_with_officials() else { return };
        for kind in [10u32, 11] {
            let old = if kind == 10 { w.lists.t21 } else { w.lists.t22 }.expect("the chief");
            let mut state = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
            // the tick's counter runs ahead of the World's copy, as after orders made earlier in the tick
            *next_order_id = w.order_serial.wrapping_add(7);
            let (world_copy, before) = (w.order_serial, *next_order_id);
            let data = people::TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
            let entries = w.game.report.entries.len();
            die(&mut w, &mut r, old);
            let new = if kind == 10 { w.lists.t21 } else { w.lists.t22 }.unwrap();
            assert_ne!(new, old, "a new chief takes over");
            assert_eq!(*r.next_order_id, before.wrapping_add(1), "one order id taken from the tick's counter");
            assert_eq!(w.order_serial, world_copy, "the World's copy is left for the tick's end to write");
            let head = w.obj(new).data.civilian().and_then(|c| c.base.route.as_ref()).map(|r| r.head.f_04);
            assert_eq!(head, Some(before), "the new chief's order has the tick's next id");
            assert_eq!(w.game.report.entries.len(), entries + 1);
            assert_eq!(w.game.report.entries.last().map(|e| e.kind), Some(kind));
            let link = w.game_links.iter().find(|l| l.field == "report.+8" && l.at[0] == entries as u32);
            assert_eq!(link.map(|l| l.target), Some(Ref::To(new)), "the entry names the new chief");
        }
    }

    /// BUGS.md GT1 (`Gang_tick` 0x6D7C80): a gang's pool hood who was shot falls, dies and leaves the gang, with the fix
    /// as in the original; one who burns does so only with the fix. A healthy one is left alone. Skipped without the
    /// install.
    #[test]
    fn a_dying_pool_hood_leaves_the_gang() {
        use crate::tick::TickState;
        let Some(base) = city_with_officials() else { return };
        let g = base.gangs.iter().map(|x| x.boss).find(|&g| {
            base.obj(g).child_list("t1f_a").first().is_some_and(|&l| base.obj(l).child_list("hoods_a").len() > 1)
        });
        let g = g.expect("a gang with a squad");
        let lt = base.obj(g).child_list("t1f_a")[0];
        let squad = base.obj(lt).child_list("hoods_a").to_vec();
        for fix in [false, true] {
            for burning in [false, true] {
                let mut w = base.clone();
                for &h in &squad[..2] {
                    crate::actions::send_to_pool(&mut w, g, h).unwrap();
                }
                let (victim, healthy) = (squad[0], squad[1]);
                let before = w.obj(healthy).clone();
                let mut state = TickState::new(&w);
                let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
                let data = people::TickData { map, anims, actions, sin, vehicle_anims };
                let opts = people::PeopleOptions { fix_gt1: fix, ..Default::default() };
                let mut r = PeopleRun { d: &data, stubs, opts, next_order_id, g_16f0: false, unsaved, markers };
                if burning {
                    set_on_fire(&mut w, &mut r, victim);
                } else {
                    die(&mut w, &mut r, victim);
                }
                assert_eq!(w.obj(victim).data.life_state(), Some(if burning { 4 } else { 1 }));
                for _ in 0..5000 {
                    people::gang_tick(&mut w, g, &mut r);
                }
                let gone = !["hoods_a", "hoods_b"].iter().any(|f| w.obj(g).child_list(f).contains(&victim));
                assert_eq!(gone, fix || !burning, "fix {fix}, burning {burning}: he leaves the gang");
                if gone {
                    assert_eq!(w.obj(victim).data.life_state(), Some(2), "fix {fix}, burning {burning}: killed");
                }
                assert!(w.obj(healthy).data == before.data, "fix {fix}: a healthy pool hood is not updated");
            }
        }
    }

    #[test]
    fn look_ahead_tiles() {
        let v = look_ahead_order(1, 0);
        assert_eq!(v.len(), 5 + 4 * 8);
        assert_eq!(&v[..5], &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);
        assert_eq!(&v[5..7], &[(0, 1), (0, -1)]);
        let d = look_ahead_order(1, 1);
        assert_eq!(d.len(), 4 + 6 * 8);
        assert_eq!(&d[..4], &[(0, 0), (1, 1), (2, 2), (3, 3)]);
    }

    /// `Person_die` 0x5DB940 (60 emulator runs: no goal / walk / flee / stop heads, street kinds 0–7, 9 and a
    /// non-pavement kind): the fall direction and its draws, then `Person_start_goal`'s two (flag, death action).
    #[test]
    fn person_die_matches_the_original() {
        if GOLD_DIE.is_empty() {
            eprintln!("skipped: no Person_die goldens here (tools/tickgoalcases.py gold)");
            return;
        }
        for &(name, seed, head, street, draws, want, action) in GOLD_DIE {
            let mut rng = GameRng::new(seed);
            let src = match head {
                Some((2, x, y, _, _)) => Some((x, y)),
                Some((5, _, _, x, y)) => Some((x, y)),
                _ => None,
            };
            let got = fall_direction(&mut rng, src, Some(street.unwrap_or(0x30)));
            assert_eq!(got, want, "{name}: direction");
            let _ = behaviour::start_goal_clears_flag(&mut rng);
            assert_eq!(behaviour::death_action(0, &mut rng), action, "{name}: death action");
            let mut n = GameRng::new(seed);
            for _ in 0..draws {
                n.next();
            }
            assert_eq!(rng.seed, n.seed, "{name}: draws");
        }
    }

    /// `Person_begin_dying` 0x5DB7A0 (8 runs, facings 0–7).
    #[test]
    fn begin_dying_matches_the_original() {
        if GOLD_DYING.is_empty() {
            eprintln!("skipped: no Person_begin_dying goldens here (tools/tickgoalcases.py gold)");
            return;
        }
        for &(name, seed, facing, draws, want) in GOLD_DYING {
            let mut rng = GameRng::new(seed);
            let k = (rng.next() % 3 + i32::from(facing) + 7) & 7;
            assert_eq!(FALL_DIRS[k as usize], want, "{name}");
            let _ = behaviour::start_goal_clears_flag(&mut rng);
            let _ = behaviour::death_action(0, &mut rng);
            let mut n = GameRng::new(seed);
            for _ in 0..draws {
                n.next();
            }
            assert_eq!(rng.seed, n.seed, "{name}: draws");
        }
    }

    /// `Hood_set_shoot_phase` 0x6F63F0 (36 runs: every old × new phase; fake animation table: 16 directions, 8
    /// frames, `Sprite_anim_index` stubbed to 3).
    #[test]
    fn shoot_phase_matches_the_original() {
        if GOLD_PHASE.is_empty() {
            eprintln!("skipped: no Hood_set_shoot_phase goldens here (tools/tickgoalcases.py gold)");
            return;
        }
        for &((old, new, weapon, flags, dir), want) in GOLD_PHASE {
            let mut b = goals::Body {
                me: 0,
                class: 0x1D,
                pos: Pos { x: 10, y: 10, sx: 48, sy: 48 },
                dir,
                frame: 5,
                dir2: (dir + 8) & 0xF,
                action: 2,
                life: 0,
                id: 5,
                counter: 1,
                body: 0,
                anim: 3,
                seen: [0; 8],
                flags,
                tile_kind: 0,
                variant: 0,
                f_84: 0,
                f_c5: 7,
            };
            let mut g = Goal::new(3);
            g.b[0xC] = old;
            g.b[0xD] = 3;
            shoot_phase_core(&mut b, Some(&mut g), new, weapon, &|_, _| 3, &|_| 16, &|_, _| 8);
            let got = (b.dir, b.frame, b.dir2, b.action, b.body, b.f_c5, g.b[0xC], g.b[0xD]);
            assert_eq!(got, want, "old {old} new {new} weapon {weapon}");
        }
    }

    #[test]
    fn fall_table() {
        assert_eq!(FALL_DIRS[0], (-1, 1));
        assert_eq!(FALL_DIRS[5], (1, 0));
    }
}
