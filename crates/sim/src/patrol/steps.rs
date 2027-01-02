// SPDX-License-Identifier: GPL-3.0-or-later
//! The detectives' and FBI leaders' remaining order steps on the world (helper "officers", session 4): raid
//! (0x7477D0 / 0x584940), chase (0x747B30 / 0x584C30), gather (0x747290), escort (0x746950; the leader's
//! 0x583DC0 is the same function with the FBI's car / headquarters and the run bit set on the wait spots: emulator
//! run 30 E, cases fe*), the FBI leader's investigation (0x5844A0), and the arrest
//! of a hood by a detective (`Detective_arrest_at_tile` 0x748C20 and the arrest part of `Detective_stop`
//! 0x7496F0). docs/systems/patrols.md "Detective orders".
//!
//! The hoods' answers are [`super::answer`] (helper "officers2"); the FBI leader's raid end is
//! [`fbi_raid_tile`] (0x438B90 and the tile flag) and [`fbi_arrest_at_tile`] (0x585CB0).
//!
//! Stubs (counted): the arrest marker (chunk-20 object 0x5212C0), speech / sounds, the police car of an escort
//! (0x5737D0 / 0x617010; see `police_car::escort_car`).

use super::messages;
use super::officer::{self, Street};
use super::squad::{self, done, phase, set_done, set_flags, set_phase, set_target, target};
use crate::behaviour::Pos;
use crate::tick::goals::Goal;
use crate::tick::people::{self, handle, Person, PeopleRun};
use crate::world::{ObjData, ObjId, World};

fn speed(w: &World) -> u8 {
    w.game.city.g_16d8.max(1)
}

fn is_hood(class: u8) -> bool {
    (0x1A..0x20).contains(&class)
}

fn enterable(w: &mut World, r: &PeopleRun, t: Pos) -> bool {
    crate::behaviour::building_enterable(&mut w.rng, &squad::Streets(r.d.map), t.x, t.y)
}

fn is_building(r: &PeopleRun, t: Pos) -> bool {
    r.d.map.tile(t.x.into(), t.y.into()).is_some_and(|x| x.is_building())
}

/// The prisoner field: detective `+0xBC`, FBI leader `+0xB8`.
fn prisoner_field(p: &Person) -> &'static str {
    if p.body.class == 0x14 {
        "+0xB8"
    } else {
        "+0xBC"
    }
}

/// Done (bit 0) → the order is deleted, the next queued one starts (`OrderQueue_pop`, `+0xC8`, `+0x80`).
fn finish(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    squad::next_order(p, w, r, st);
}

fn set_hood_flags(w: &mut World, id: ObjId, or: u32) {
    if let Some(h) = people::hood_base_mut(&mut w.obj_mut(id).data) {
        h.flags |= or;
    }
}

// ------------------------------------------------------------------------------------------------------------
// Raid 0x7477D0 / 0x584940
// ------------------------------------------------------------------------------------------------------------

/// The raid order (type 0x15): see [`super::orders::raid_step`] for the phases. Phase 0 sets off towards the
/// building's street door (`Building_street_door` on the target when it is a building, the target put back
/// after `Detective_go`).
pub fn raid_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let leader = p.body.class == 0x14;
    if done(p) {
        if squad::squad_ready(w, p.id) {
            finish(p, w, r, st);
        }
        return;
    }
    match phase(p) {
        0 => {
            if !squad::squad_ready(w, p.id) {
                squad::wait_for_squad(p, w, r);
                return;
            }
            let t = target(p);
            if enterable(w, r, t) {
                if is_building(r, t) {
                    let mut d = t;
                    crate::path::street_door(r.d.map, &mut w.rng, &mut d);
                    set_target(p, d);
                }
                squad::go(p, w, r, st);
                set_target(p, t);
                set_phase(p, 1);
            } else {
                set_done(p);
            }
        }
        1 => {
            if !squad::squad_ready(w, p.id) {
                squad::wait_for_squad(p, w, r);
                return;
            }
            if leader {
                set_phase(p, 3);
            }
            let t = target(p);
            if enterable(w, r, t) {
                set_phase(p, 3);
                squad::go(p, w, r, st);
                // 0x7477D0 / 0x584940: slot +0x88(5, 3, 0x17, 0) = `Person_alarm_area` 0x5DD630 (mode 0, posted)
                // round him, then slot +0x8C(order x, order y, 0x16, 1, 0) = `Person_alarm_tile` 0x5DD420 on the
                // raided tile (order +0x14 / +0x16 read after the go). Not a speech (run 28 G).
                crate::tick::squad_enter::alarm_area(w, r, p.id, p.body.pos, 5, 3, 0x17);
                let t = target(p);
                crate::tick::squad_enter::alarm_tile(w, r, p.id, t.x, t.y, 0x16, 1);
                crate::tick::sounds::say1(w, p.id, p.body.pos, 0xC); // "Raid2" (any gang)
            } else {
                set_done(p);
            }
        }
        3 => {
            let sp = speed(w);
            let Some(o) = p.order.as_mut() else { return };
            if let super::orders::RaidStep::ArrestNow = super::orders::raid_step(&mut o.f_08, sp) {
                set_done(p);
                let t = target(p);
                if leader {
                    fbi_raid_tile(p, w, t);
                    fbi_arrest_at_tile(p, w, r, st, t);
                } else {
                    arrest_at_tile(p, w, r, st, t);
                }
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------------------
// Arrests
// ------------------------------------------------------------------------------------------------------------

/// `Detective_arrest_at_tile` 0x748C20: every person on the tile who is a hood, not arrested, of a gang (`+0x84`
/// gang bits ≠ 0xF) is arrested in turn ([`arrest`]) until one of the classes 0x1C / 0x1D / 0x1F (or a resisting
/// one of them) has been handled — the loop returns after those; accountants / lawyers (0x1A / 0x1B) and gang
/// bosses (0x1E) let it go on. The walk is the tile's entity list `+0x20` head to tail (iterator 0x61EF40, decomp
/// l.35), which [`Street::at`] gives from `World::tile_people` (run 49 b; a killed person has left that list).

pub fn arrest_at_tile(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, at: Pos) {
    for h in st.at(w, at.x, at.y) {
        let Some(v) = officer::view(w, h) else { continue };
        if !is_hood(v.class) || v.flags_84 & 0x80 != 0 || v.flags_84 & 0x1F == 0xF {
            continue;
        }
        if arrest(p, w, r, st, h, false) {
            return;
        }
    }
}

/// One arrest by a detective (0x748C20's body, also `Detective_stop`'s): the marker (stub), the answer, then by
/// the class of the object with the hood's id (the same object here, promotions being stubs): alive and resisted
/// → a chase order (type 0x1A, `Detective_take_order` 0x74A4C0) on him; arrested → the current order goes back
/// to the front of the queue (0x568F20), an escort order (0x20, run flag cleared) becomes current, the squad
/// copies it, `+0x80`, and the prisoner (`+0xBC`; for a plain hood his gangster `+0xBC`) is kept; an accountant
/// / lawyer also loses his orders and stands (stop goal of 10000 ticks); a boss (0x1E) goes into custody (police
/// list `+0xB8`). Returns whether the caller's loop stops (classes 0x1C, 0x1D, 0x1F).
///
/// From `Detective_stop` (`from_stop`): the current order's phase is reset before it is queued, a boss (0x1E) is
/// escorted like a gangster and also stands 10000 ticks like an accountant (its case jumps into that tail; a
/// gangster 0x1C does not: decompile of 0x7496F0 / 0x5867D0, run 35 B); returns whether he was handled (1).
pub fn arrest(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, h: ObjId, from_stop: bool) -> bool {
    arrest_impl(p, w, r, st, h, from_stop, false)
}

/// The arrest of `FbiLeader_stop` 0x5867D0 (decompile-read, run 9 "run9_tick2"): [`arrest`] from a stop, except
/// that a hood who is arrested after his answer (`+0x84` bit 7) ends it too (returns 0) — only alive, not arrested
/// ones get the chase (`FbiLeader_take_order` 0x587310) or the escort (prisoner `+0xB8`); the test is in the
/// disassembly (0x586B33..0x586B3B). The escort branch is unreachable (run 49 b4, code-read): every answer that
/// returns 1 sets `+0x84` bit 7 on the person looked up again by his id - `HoodBase_arrest` (0x1A / 0x1B / 0x1E),
/// the gangster's answer (0x1C / 0x1F: himself and every member of his squad `+0x114`), a hood 0x1D only through
/// his gangster (he is in that squad) or as the promoted object, which keeps his id.
pub fn arrest_fbi_stop(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, h: ObjId) -> bool {
    arrest_impl(p, w, r, st, h, true, true)
}

fn arrest_impl(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, h: ObjId, from_stop: bool, fbi: bool) -> bool {
    if let Some(at) = officer::view(w, h).map(|v| v.pos) {
        r.markers.arrest(w, r.stubs, r.d.map, p.id, at);
    }
    let gid = officer::view(w, h).map(|v| v.game_id);
    let ok = super::answer::answer(p.id, w, r, h);
    // the arrested person by his id (`Game_object_by_id` 0x664E30): a promoted hood is a new object
    w.refresh_index();
    let h = gid.and_then(|g| w.lookup(g)).filter(|&x| !w.is_removed(x)).unwrap_or(h);
    let Some(v) = officer::view(w, h) else { return false };
    let alive = v.life == 0;
    if fbi && v.flags_84 & 0x80 != 0 {
        return false;
    }
    match v.class {
        c @ (0x1A..=0x1F) if alive && (c != 0x1E || from_stop) => {
            if !ok {
                let mut head = people::new_order(r.next_order_id);
                head.f_10 = 0x1A;
                head.pos_14.x = v.pos.x;
                head.pos_14.y = v.pos.y;
                head.pos_14.f_4 = v.pos.sx as u8;
                head.pos_14.f_5 = v.pos.sy as u8;
                messages::take_order(p, w, r, st, head, Some(h));
            } else {
                let prisoner = if v.class == 0x1D { officer::link_obj(w, h, "+0xBC") } else { Some(h) };
                if from_stop {
                    set_flags(p, |f| f & 0x83FF);
                }
                officer::queue_push_front(p, w);
                let mut head = people::new_order(r.next_order_id);
                head.f_10 = 0x20;
                p.order = Some(head);
                set_flags(p, |f| f & !0x10);
                p.goals.clear();
                squad::copy_order_to_squad(p, w, r, st);
                officer::start_goal(p, w, r);
                officer::set_link(w, p.id, prisoner_field(p), prisoner);
                // run 35 B (decompile of Detective_stop 0x7496F0 and FbiLeader_stop 0x5867D0): only the accountant /
                // lawyer cases and, from a stop, the boss (0x1E jumps into their tail) clear the queue and stand; a
                // gangster (0x1C) keeps his answer's order and goals (busy week Week 25.011 tick 1804)
                if matches!(v.class, 0x1A | 0x1B) || (from_stop && v.class == 0x1E) {
                    // OrderList_clear 0x569230 on his queue +0x88 (ECX = prisoner + 0x88: 0x749069 / 0x586C23)
                    super::answer::clear_queue(w, h);
                    if let Some(mut q) = Person::load(w, h) {
                        if let Some(o) = q.order.as_mut() {
                            o.f_10 = 0;
                        }
                        q.goals.clear();
                        officer::push_stop(&mut q, 0, 10000);
                        q.store(w);
                    }
                }
            }
            from_stop || !matches!(v.class, 0x1A | 0x1B)
        }
        0x1E if !from_stop => {
            set_hood_flags(w, h, 0x80);
            if let Some(police) = w.lists.t21 {
                crate::police_week::custody_add(w, police, false, h);
            }
            false
        }
        _ => false,
    }
}

/// The FBI raid's mark on the building (0x584940 phase 3): on a building tile (kinds 1..10)
/// `LastWeekReport_add_raid` 0x438B90 (`this` = `g_last_week_report` 0x7C0038) appends a report entry of kind 8
/// (`+8` = 1 when the leader already holds a prisoner `+0xB8`, `+0xD` / `+0xE` = the tile's x / y bytes), and
/// unless the tile is a block centre (kind 2) whose byte `+0x54` is 10, the tile flag (virtual `+0x88` / `+0x8C`
/// = `+0x38` bits 3–13) gets 0x80 (`bits_38_b |= 0x80`; the weekly clear `&= 0x1C0` keeps it).
pub fn fbi_raid_tile(p: &Person, w: &mut World, at: Pos) {
    use formats::save::city::TileBody;
    use formats::save::report::{Entry, EntryData};
    let has_prisoner = officer::link_obj(w, p.id, "+0xB8").is_some();
    let c = &mut w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    let (x, y) = (i32::from(at.x), i32::from(at.y));
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return;
    }
    let Some(t) = c.blocks[((y / 5) * bw + x / 5) as usize].tiles.get_mut(((y % 5) * 5 + x % 5) as usize) else { return };
    if !(1..11).contains(&t.kind) {
        return;
    }
    let (tx, ty) = (t.base.b_4, t.base.b_5);
    let type10 = matches!(&t.body, TileBody::Kind2 { k2, .. } if k2.b_54 == 10);
    // vt +0x88 / +0x8C of a linked kind-3 / 9 part (0x6B7660 / 0x6B7670) forward to its anchor +0x6C (the block's
    // slot (a, b)): the anchor gets the flag (run 35 I; it was the part's own bits, which nothing reads)
    let (pa, pb) = (t.a, t.b);
    let fwd = matches!(t.kind, 3 | 9) && pa != -1 && (0..5).contains(&pa) && (0..5).contains(&pb);
    let blk = ((y / 5) * bw + x / 5) as usize;
    let t = if fwd { &mut c.blocks[blk].tiles[(pb * 5 + pa) as usize] } else { t };
    if !type10 {
        let b = match &mut t.body {
            TileBody::Kind1 { building }
            | TileBody::Kind2 { building, .. }
            | TileBody::Kind3 { building, .. }
            | TileBody::Kind4 { building, .. }
            | TileBody::Kind5 { building, .. }
            | TileBody::Kind6 { building, .. }
            | TileBody::Kind7 { building, .. }
            | TileBody::Kind8 { building, .. }
            | TileBody::Kind9 { building, .. }
            | TileBody::Kind10 { building } => Some(building),
            _ => None,
        };
        if let Some(b) = b {
            b.bits_38_b = (b.bits_38_b | 0x80) & 0x7FF;
        }
    }
    w.game.report.entries.push(Entry { kind: 8, v0: 0, data: EntryData::Byte8 { b8: u8::from(has_prisoner), d: crate::map_size::pos16(tx), e: crate::map_size::pos16(ty) } });
}

/// A prisoner can move during the arrest. The raid continues from his new link,
/// so only people following him at the destination are still in the walk.
fn moved_arrest_tail(lists: &crate::world::TilePeople, from: (i16, i16), person: ObjId) -> Option<&[ObjId]> {
    let to = lists.tile_of(person)?;
    if to == from {
        return None;
    }
    let people = lists.at(to.0, to.1);
    let index = people.iter().position(|&id| id == person)?;
    Some(&people[index + 1..])
}

/// `Fbi_arrest_at_tile` 0x585CB0 (the FBI leader's raid end): every hood on the tile, not arrested, of a gang,
/// in turn (the loop does not stop, unlike the detective's). Without a prisoner (`+0xB8`): the arrest marker (a
/// stub) and the answer (virtual `+0x104`, [`super::answer::answer`]); with one only a gang boss is still
/// handled. Then by the class of the object with his id: alive 0x1A..0x1D / 0x1F and no prisoner yet — resisted:
/// a chase order (type 0x1A, `Leader_take_order` 0x587310) on him; arrested: the current order to the front of
/// the queue, an escort order (0x20, run flag cleared) with the squad (slots `+0xC8`, `+0x80`), the prisoner
/// `+0xB8` = him (a plain hood: his gangster `+0xBC`); an accountant / lawyer also loses his queue and stands
/// (stop goal of 10000 ticks). A boss (0x1E): `+0x84 |= 0x80`, into the FBI's custody list (`+0xF8`, link
/// `+0xB0` of the FBI object); when he has a crime event (police, else FBI) a custody report (0x438C80) and his
/// slot `+4` to the FBI headquarters `+0x158` (run 28 A).
pub fn fbi_arrest_at_tile(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street, at: Pos) {
    let mut pending = st.at(w, at.x, at.y).into_iter();
    while let Some(h) = pending.next() {
        let Some(v) = officer::view(w, h) else { continue };
        if !is_hood(v.class) || v.flags_84 & 0x80 != 0 || v.flags_84 & 0x1F == 0xF {
            continue;
        }
        let free = officer::link_obj(w, p.id, "+0xB8").is_none();
        if !free && v.class != 0x1E {
            continue;
        }
        if free {
            r.markers.arrest(w, r.stubs, r.d.map, p.id, v.pos);
        }
        let ok = super::answer::answer(p.id, w, r, h);
        w.refresh_index();
        let h = w.lookup(v.game_id).filter(|&x| !w.is_removed(x)).unwrap_or(h);
        let Some(v) = officer::view(w, h) else { continue };
        let free = officer::link_obj(w, p.id, "+0xB8").is_none();
        match v.class {
            0x1A..=0x1D | 0x1F => {
                if !free || v.life != 0 {
                    continue;
                }
                if !ok {
                    let mut head = people::new_order(r.next_order_id);
                    head.f_10 = 0x1A;
                    head.pos_14.x = v.pos.x;
                    head.pos_14.y = v.pos.y;
                    head.pos_14.f_4 = v.pos.sx as u8;
                    head.pos_14.f_5 = v.pos.sy as u8;
                    messages::take_order(p, w, r, st, head, Some(h));
                    continue;
                }
                let prisoner = if v.class == 0x1D { officer::link_obj(w, h, "+0xBC") } else { Some(h) };
                officer::queue_push_front(p, w);
                let mut head = people::new_order(r.next_order_id);
                head.f_10 = 0x20;
                p.order = Some(head);
                set_flags(p, |f| f & !0x10);
                p.goals.clear();
                squad::copy_order_to_squad(p, w, r, st);
                officer::start_goal(p, w, r);
                officer::set_link(w, p.id, "+0xB8", prisoner);
                if let Some(tail) = moved_arrest_tail(&w.tile_people, (at.x, at.y), h) {
                    pending = tail.iter().copied().filter(|&id| !w.is_removed(id) && w.obj(id).data.life_state() != Some(2)).collect::<Vec<_>>().into_iter();
                }
                if matches!(v.class, 0x1A | 0x1B) {
                    // OrderList_clear 0x569230 on his queue +0x88 (ECX = prisoner + 0x88: 0x749069 / 0x586C23)
                    super::answer::clear_queue(w, h);
                    if let Some(mut q) = r.load(w, h) {
                        if let Some(o) = q.order.as_mut() {
                            o.f_10 = 0;
                        }
                        q.goals.clear();
                        officer::push_stop(&mut q, 0, 10000);
                        r.store(w, &q);
                    }
                }
            }
            0x1E => {
                set_hood_flags(w, h, 0x80);
                if let Some(fbi) = w.lists.t22 {
                    crate::police_week::custody_add(w, fbi, true, h);
                }
                // his crime event (police first, then FBI): a custody report (0x438C80) and slot +4
                // (`Civilian_set_pos` 0x5D1E50: vtable 0x781428 slot +4 -> thunk 0x406A05 -> 0x5D1E50, run 49 b) to
                // the FBI headquarters +0x158

                let id = v.game_id;
                let ev = w.lists.t21.and_then(|o| event_of_person(w, o, id)).or_else(|| w.lists.t22.and_then(|o| event_of_person(w, o, id)));
                if let Some(ev) = ev {
                    add_custody_report(w, id, Some(ev));
                    if let Some(hq) = crate::police_car::fbi_hq(w) {
                        crate::lt_week_start::person_set_pos(w, r.d.map, h, hq);
                    }
                }
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// Chase 0x747B30 / 0x584C30
// ------------------------------------------------------------------------------------------------------------

/// `Officer_find_near` (virtual `+0xBC`, 0x51A550 / 0x428AE0) for one person: `t` is found when he is a hood,
/// alive, listed on a street tile (kind 0) within 9 tiles on both axes (rings of radius 0..9: the tiles' entity
/// lists `+0x20` are searched, not his position) and in line of sight. One who is off the tile lists (a rider in a
/// car, `Entity_unlink_from_map` 0x712810) is never found (run 39 E: busy week Week 25.011 tick 20224, detective
/// 0x116F tailing gangster 0x1C riding car 0x1E6F; emulator tile lists and X probes at 0x5DF5BF / 0x5DF5C9).
pub(crate) fn find_near(p: &Person, w: &mut World, r: &mut PeopleRun, t: ObjId) -> bool {
    let Some(v) = officer::view(w, t) else { return false };
    if !is_hood(v.class) || v.life != 0 {
        return false;
    }
    if !listed_near(&w.tile_people, r.d.map, (p.body.pos.x, p.body.pos.y), t) {
        return false;
    }
    let ctx = r.ctx(w);
    crate::tick::goals::line_of_sight(&ctx, p.body.pos, v.pos, false)
}

/// Whether the entity list of a street tile within 9 tiles of `at` holds `t`. The lists themselves are read: a
/// person whose list was cut off before him ([`crate::world::tile_people::TilePeople::join_off_pos`]: a link shared
/// by two lists) still has a tile to leave, and the original does not find him there.
fn listed_near(lists: &crate::world::TilePeople, map: &crate::map::Map, at: (i16, i16), t: ObjId) -> bool {
    let on = |x: i16, y: i16| lists.at(x, y).contains(&t) && map.tile(x.into(), y.into()).is_some_and(|k| k.kind == 0);
    let near = |(x, y): (i16, i16)| (x - at.0).abs() <= 9 && (y - at.1).abs() <= 9;
    // nearly always on the tile he leaves next
    if lists.tile_of(t).is_some_and(|(x, y)| near((x, y)) && on(x, y)) {
        return true;
    }
    (at.0 - 9..=at.0 + 9).any(|x| (at.1 - 9..=at.1 + 9).any(|y| on(x, y)))
}

//// What the chase step does (0x747B30 / 0x584C30, verified in 13 emulator runs, `tools/patrolcase.py chase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaseAct {
    /// Done: the order is deleted, the next queued one starts (`+0xC8`, `+0x80`).
    Finish,
    /// Squad not ready: a waiting stop goal, `+0x80`.
    WaitForSquad,
    /// Phase 0: a tail goal on the target pushed in front (mode 3, flags 4 with order flag 0x20 else 1), then
    /// the find (bit 0x40 clear: virtual `+0xBC`) or sight test (set: virtual `+0x44`), `+0xC8`, `+0x80`.
    Tail { flags: u8 },
    /// Phase 1, he stands on the target's building tile: the target's slot `+0x30` (his die, run 35 M).
    TargetSlot30,
    /// Phase 1 with order `+0x20` > 0: `Order_plan` as type 3 (a shoot goal on him), `+0xC8`, `+0x80`.
    Shoot,
    /// Phase 1: `Order_plan` as a kill order (a tail goal), `+0xC8`, `+0x80`.
    PlanTail,
    Nothing,
}

/// The inputs of [`chase_decide`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaseIn {
    /// Order flags `+0x0C`.
    pub flags: u16,
    /// Target missing, not alive or (a hood) arrested.
    pub gone: bool,
    /// The target's life state is not 0.
    pub dead: bool,
    pub ready: bool,
    /// Phase 1: he stands on a building tile and on the target's tile.
    pub on_target_building: bool,
    /// Order `+0x20`.
    pub count: i32,
    /// The head tail goal's `+0x18` after the push (phase 0).
    pub goal_bits: u32,
    /// Virtual `+0xBC` finds the target / virtual `+0x44` sees him.
    pub found: bool,
    pub seen: bool,
    /// Squad size `+0xA4` (detective) / `+0xA0` (leader).
    pub squad: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaseOut {
    pub flags: u16,
    pub count: i32,
    pub goal_bits: u32,
    pub act: ChaseAct,
    /// Phase 0 with a ready squad: the target's group becomes wanted (detectives only; the caller decides).
    pub mark_wanted: bool,
}

pub fn chase_decide(i: &ChaseIn) -> ChaseOut {
    let mut o = ChaseOut { flags: i.flags, count: i.count, goal_bits: i.goal_bits, act: ChaseAct::Nothing, mark_wanted: false };
    if i.gone {
        o.flags |= 1;
    }
    if o.flags & 1 != 0 {
        o.act = ChaseAct::Finish;
        return o;
    }
    let set_phase = |f: u16, ph: u16| f & 0x83FF | (ph << 10);
    match (o.flags >> 10) & 0x1F {
        0 => {
            if !i.ready {
                o.act = ChaseAct::WaitForSquad;
                return o;
            }
            o.mark_wanted = true;
            o.count = 0;
            o.flags = set_phase(o.flags, 1);
            o.act = ChaseAct::Tail { flags: if i.flags & 0x20 != 0 { 4 } else { 1 } };
            if o.goal_bits & 0x40 == 0 {
                if i.found {
                    o.goal_bits |= 0x40;
                    o.count = i.squad + 1;
                }
            } else if !i.seen {
                o.count = 0;
                o.goal_bits &= !0x40;
            }
        }
        1 => {
            if i.on_target_building {
                o.act = ChaseAct::TargetSlot30;
                o.flags = set_phase(o.flags, 2);
            } else if i.count > 0 {
                o.flags = set_phase(o.flags, 2);
                o.act = ChaseAct::Shoot;
            } else if i.dead {
                o.flags = set_phase(o.flags, 2) | 1;
            } else {
                o.act = ChaseAct::PlanTail;
            }
        }
        2 => {
            if i.dead {
                o.flags |= 1;
            } else {
                o.flags = set_phase(o.flags, 0);
            }
        }
        _ => {}
    }
    o
}

/// The chase order (type 0x1A, target `+0x1C`) on the world ([`chase_decide`]): done when the target is gone,
/// dead or (a hood) arrested. Phase 0 with a ready squad: (detectives) a gangster / lieutenant target — for a
/// plain hood his gangster — and all his hoods become wanted (`+0x84 |= 0x40`), then the tail goal and the
/// find / sight test. The tail goal's `+0x18` low bits: mode 3, flags << 3.
pub fn chase_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let t = officer::link_obj(w, p.id, "route.+0x1C");
    let tv = t.and_then(|t| officer::view(w, t));
    let gone = tv.is_none_or(|v| v.life != 0 || (is_hood(v.class) && v.flags_84 & 0x80 != 0));
    let flags = p.order.as_ref().map_or(0, people::order_flags);
    let mut i = ChaseIn {
        flags,
        gone,
        dead: tv.is_none_or(|v| v.life != 0),
        ready: false,
        on_target_building: false,
        count: p.order.as_ref().map_or(0, |o| o.f_20.0 as i32),
        goal_bits: 0,
        found: false,
        seen: false,
        squad: squad::members(w, p.id).len() as i32,
    };
    let ph = (flags >> 10) & 0x1F;
    if !gone && flags & 1 == 0 {
        let tv = tv.unwrap();
        match ph {
            0 => {
                i.ready = squad::squad_ready(w, p.id);
                if i.ready {
                    // the tail goal pushed by 0x565B00 is new: its bit 0x40 is clear
                    i.found = find_near(p, w, r, t.unwrap());
                }
            }
            1 => i.on_target_building = is_building(r, p.body.pos) && (p.body.pos.x, p.body.pos.y) == (tv.pos.x, tv.pos.y),
            _ => {}
        }
    }
    let o = chase_decide(&i);
    if let Some(ord) = p.order.as_mut() {
        people::set_order_flags(ord, o.flags);
        ord.f_20 = formats::save::objects::Wide(o.count as u32);
    }
    match o.act {
        ChaseAct::Finish => finish(p, w, r, st),
        ChaseAct::WaitForSquad => squad::wait_for_squad(p, w, r),
        ChaseAct::Tail { flags: tf } => {
            let (t, tv) = (t.unwrap(), tv.unwrap());
            if p.body.class == 0x12 {
                let g = match tv.class {
                    0x1C | 0x1F => Some(t),
                    0x1D => officer::link_obj(w, t, "+0xBC"),
                    _ => None,
                };
                if let Some(g) = g {
                    set_hood_flags(w, g, 0x40);
                    for x in w.obj(g).child_list("hoods").to_vec() {
                        set_hood_flags(w, x, 0x40);
                    }
                }
            }
            let mut g = Goal::new(6);
            g.set_u32(8, handle(t));
            g.set_pos(0x10, tv.pos);
            g.set_u32(0x18, 3 | (u32::from(tf) << 3) | (o.goal_bits & 0x40));
            p.goals.push_front(g);
            squad::copy_order_to_squad(p, w, r, st);
            officer::start_goal(p, w, r);
        }
        ChaseAct::TargetSlot30 => {
            // run 35 M: the target's slot +0x30 = his die (0x747B9x / FBI 0x584C30; phase 2 next, which ends the
            // order once he is no longer alive), the chaser written back first and read again after (run 35 M2: the
            // call itself is in the emulator golden officer_steps_golden ch_p1_building; slot +0x30 of 0x1C / 0x1D /
            // 0x1F is 0x4C7700 / Hood_die 0x6F84B0 / 0x496FF0 in their vtables, the dies of `hood_goals::die`)
            if let Some(t) = t {
                r.store(w, p);
                crate::incidents::wound(w, t, Some(p.id), crate::incidents::Cause::Unknown);
                crate::tick::hood_goals::die(w, r, t);
                if let Some(np) = r.load(w, p.id) {
                    *p = np;
                }
            }
        }
        ChaseAct::Shoot => {
            // Order_plan as type 3: +0x20 = 0, a shoot goal on the target
            p.goals.clear();
            let mut g = Goal::new(3);
            g.set_u32(8, handle(t.unwrap()));
            p.goals.push_front(g);
            if let Some(ord) = p.order.as_mut() {
                ord.f_20 = formats::save::objects::Wide(0);
                ord.f_10 = 3;
            }
            squad::copy_order_to_squad(p, w, r, st);
            officer::start_goal(p, w, r);
            // the order is type 3 only for the plan and the copy (disassembly of 0x747B30: `+0x10` = 3 before
            // `Order_plan`, 0x1A again after slot `+0x80`), so the squad's copies stay type 3
            restore_chase_type(p);
        }
        ChaseAct::PlanTail => {
            plan_tail(p, t.unwrap(), tv.unwrap().pos);
            squad::copy_order_to_squad(p, w, r, st);
            officer::start_goal(p, w, r);
        }
        ChaseAct::Nothing => {}
    }
}

/// The leader's order type back to the chase order (0x1A) after the shoot copy.
fn restore_chase_type(p: &mut Person) {
    if let Some(ord) = p.order.as_mut() {
        ord.f_10 = 0x1A;
    }
}

/// `Order_plan` 0x568870 for a kill order (0x1A): the goals cleared, a tail goal (kind 6, flags 0x23) on the
/// target appended.
fn plan_tail(p: &mut Person, t: ObjId, at: Pos) {
    p.goals.clear();
    let mut g = Goal::new(6);
    g.set_u32(8, handle(t));
    g.set_pos(0x10, at);
    g.set_u32(0x18, 0x23);
    p.goals.push_back(g);
}

// ------------------------------------------------------------------------------------------------------------
// Gather 0x747290
// ------------------------------------------------------------------------------------------------------------

/// The gather order (0x1E): phase 0 (squad ready) → phase 1 and off (`Detective_go`); phase 1 (ready again) →
/// done; not ready → a waiting stop goal. Done: when neither he nor any squad member stands on the target tile,
/// a stop goal of 12000 ticks (squad copies, `+0x80`); else the done bit and the phase are cleared (the order
/// starts again).
pub fn gather_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let flags = p.order.as_ref().map_or(0, people::order_flags);
    let ready = flags & 1 == 0 && (flags >> 10) & 0x1F <= 1 && squad::squad_ready(w, p.id);
    let t = target(p);
    let there = (p.body.pos.x, p.body.pos.y) == (t.x, t.y)
        || squad::members(w, p.id).into_iter().any(|m| w.obj(m).data.entity().is_some_and(|v| (v.pos.x, v.pos.y) == (t.x, t.y)));
    let (f, act) = gather_decide(flags, ready, there);
    set_flags(p, |_| f);
    match act {
        GatherAct::WaitForSquad => squad::wait_for_squad(p, w, r),
        GatherAct::Go => squad::go(p, w, r, st),
        GatherAct::Stand => {
            officer::push_stop(p, 0, 12000);
            squad::copy_order_to_squad(p, w, r, st);
            officer::start_goal(p, w, r);
        }
        GatherAct::Nothing => {}
    }
}

/// What the gather step does (0x747290, verified in 7 emulator runs, `tools/patrolcase.py gather`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatherAct {
    /// A waiting stop goal (mode 1), `+0x80`.
    WaitForSquad,
    /// `Detective_go` (phase 1 set first).
    Go,
    /// A stop goal of 12000 ticks, `+0xC8`, `+0x80`.
    Stand,
    Nothing,
}

/// `flags` = order `+0x0C`, `ready` = squad ready (asked in phases 0 and 1 only), `there` = he or a squad member
/// stands on the target tile (asked when done only). Returns the new flags and the action.
pub fn gather_decide(flags: u16, ready: bool, there: bool) -> (u16, GatherAct) {
    if flags & 1 != 0 {
        return if there { (flags & 0x83FE, GatherAct::Nothing) } else { (flags, GatherAct::Stand) };
    }
    match (flags >> 10) & 0x1F {
        0 | 1 if !ready => (flags, GatherAct::WaitForSquad),
        0 => (flags & 0x83FF | 0x400, GatherAct::Go),
        1 => (flags | 1, GatherAct::Nothing),
        _ => (flags, GatherAct::Nothing),
    }
}

// ------------------------------------------------------------------------------------------------------------
// Escort 0x746950
// ------------------------------------------------------------------------------------------------------------

/// The escort order (0x20): prisoner gone (none, or not alive) → done and the prisoner field cleared. Phase 0: the
/// police car and the wait spots ([`super::escort_wait::board_and_wait`]), phase 1. Phase 1 with a car: a watch
/// goal on the prisoner (12000 ticks) until the car arrives; without one, and phase 2: to the station (police
/// `+0xEE8`, `Detective_go`; phase 2 first gives the prisoner the escorter's car), the prisoner follows
/// ([`prisoner_follows`] 0x747EC0), phase 3. Phase 3: at the station tile with a ready squad (and a
/// ready prisoner's squad for a gangster / lieutenant) the prisoner — with his hoods — goes into custody (police
/// list `+0xB8`, FBI leader 0x583DC0: FBI `+0xF8`), a gangster's `+0xA4` is cleared, his event
/// ([`event_of_person`]) makes a report entry ([`add_custody_report`]), the field is cleared and the order done;
/// not ready: a waiting stop goal; not at the station: phase 2.
pub fn escort_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    let field = prisoner_field(p);
    let pr = officer::link_obj(w, p.id, field);
    if !done(p) && pr.is_none_or(|x| w.obj(x).data.life_state().unwrap_or(0) != 0) {
        set_done(p);
        officer::set_link(w, p.id, field, None);
    }
    if done(p) {
        finish(p, w, r, st);
        return;
    }
    let pr = pr.unwrap();
    // the FBI leader's 0x583DC0 takes the prisoner to the FBI headquarters (FBI +0x158), not the police station;
    // FbiLeader_go and 0x584EF0 (his prisoner follows, +0xB8) are the detective's 0x744A70 / 0x747EC0 (run 30 E)
    let stn = if p.body.class == 0x14 { crate::police_car::fbi_hq(w).unwrap_or(crate::path::NONE) } else { squad::station(w) };
    match phase(p) {
        0 => {
            let at = w.obj(pr).data.entity().map(|e| Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 });
            let car = at.and_then(|at| crate::police_car::escort_car(w, r.d.map, p.id, at, stn));
            if car.is_none() {
                r.stubs.hit("escort phase 0: police car 0x5737D0 / 0x617010 (branches not ported)");
            }
            super::escort_wait::board_and_wait(p, w, r, car);
            set_phase(p, 1);
        }
        1 if !w.obj(p.id).child_list("vehicle").is_empty() => {
            // with his car: watch the prisoner (0x565790: mode 0, 12000 ticks) until the car's message 6 (phase 2,
            // `messages::car_arrived`)
            officer::push_watch(p, 0, 12000, pr);
            officer::start_goal(p, w, r);
        }
        ph @ (1 | 2) => {
            set_target(p, stn);
            squad::go(p, w, r, st);
            if ph == 2 {
                // the prisoner's car = the escorter's car +0xB8 (none possible): 0x1A +0xAC, 0x1B +0xEC, 0x1C / 0x1F
                // +0x154
                let car = w.obj(p.id).child_list("vehicle").first().copied();
                match officer::view(w, pr).map(|v| v.class) {
                    Some(0x1C | 0x1F) => officer::set_link(w, pr, "+0x154", car),
                    Some(0x1A | 0x1B) => w.set_staff_escort_vehicle(pr, car),
                    _ => {}
                }
            }
            prisoner_follows(p, w, r);
            set_phase(p, 3);
        }
        3 => {
            if (p.body.pos.x, p.body.pos.y) != (stn.x, stn.y) {
                set_phase(p, 2);
                return;
            }
            let pv = officer::view(w, pr);
            // 0x746EE5..0x746F0F: his squad ready (slot +0xD0), then `Pos_equal` 0x6090F0 of the PRISONER's
            // position (+4: x, y, both sub-tile bytes) with the station; either failing: stop goal + slot +0x80
            // (emulator run 29 e3c: the prisoner left at the arrest tile keeps the escort in phase 3)
            let pr_at = pv.is_some_and(|v| (v.pos.x, v.pos.y, v.pos.sx, v.pos.sy) == (stn.x, stn.y, stn.sx, stn.sy));
            if !squad::squad_ready(w, p.id) || !pr_at {
                squad::wait_for_squad(p, w, r);
                return;
            }
            // a gangster / lieutenant prisoner also needs his own squad ready (his slot +0xD0 =
            // `Gangster_squad_ready` 0x4C5F70; the lieutenant vtable 0x77E848 has the same slot, run 30 E), else
            // nothing this tick
            // (emulator run 29 e3p_sq: his hoods walking after the arrester keep the escort waiting, no draw)
            let pr_ready = !matches!(pv.map(|v| v.class), Some(0x1C | 0x1F)) || crate::tick::order_steps::squad_ready(w, pr);
            if pr_ready {
                let mut held = vec![];
                if matches!(pv.map(|v| v.class), Some(0x1C | 0x1F)) {
                    held.extend(w.obj(pr).child_list("hoods").to_vec());
                }
                let gangster = matches!(pv.map(|v| v.class), Some(0x1C | 0x1F));
                held.push(pr);
                // custody (PtrList_add_unique 0x434960): police +0xB8 (detective 0x746F44), FBI +0xF8 (leader
                // 0x584363); the World keeps them as the civilian-relative "+0x70" / "+0xB0" id lists
                let fbi = p.body.class == 0x14;
                let owner = if fbi { w.lists.t22 } else { w.lists.t21 };
                if let Some(owner) = owner {
                    for h in held {
                        crate::police_week::custody_add(w, owner, fbi, h);
                    }
                    if gangster {
                        officer::set_link(w, pr, "+0xA4", None);
                    }
                    // his event (Police_event_of_person 0x578A30 / Fbi_event_of_person 0x4F7FC0) → report 0x438C80
                    let id = w.obj(pr).data.game_id().unwrap_or(0);
                    if let Some(ev) = event_of_person(w, owner, id) {
                        add_custody_report(w, id, Some(ev));
                    }
                }
                officer::set_link(w, p.id, field, None);
                set_done(p);
            }
        }
        _ => {}
    }
}

/// "The prisoner follows" 0x747EC0 (this = the escorter, prisoner = `+0xBC`): the prisoner gets an order
/// (`Order_ctor`, one order id) if he has none, `Order_copy_goals` gives him the escorter's whole order head (ids,
/// type 0x20, flags, place, target `+0x1C`) and goals, `GoalList_rebase` from his position, his slot `+0x80`;
/// a gangster / lieutenant (0x1C / 0x1F) also copies it to his squad (slot `+0xC8`,
/// [`crate::tick::gangster_orders::copy_order_to_squad`]; the lieutenant vtable 0x77E848 slot `+0xC8` is the same
/// 0x4D7B90, run 30 E).
pub fn prisoner_follows(p: &mut Person, w: &mut World, r: &mut PeopleRun) {
    let Some(pr) = officer::link_obj(w, p.id, prisoner_field(p)) else { return };
    let Some(mut q) = r.load(w, pr) else { return };
    if q.order.is_none() {
        q.order = Some(people::new_order(r.next_order_id));
    }
    q.order = p.order.clone();
    q.goals = p.goals.iter().map(crate::tick::goals::Goal::order_copy).collect(); // Goal_copy 0x5617B0 per goal
    let target = officer::link_obj(w, p.id, "route.+0x1C");
    w.obj_mut(pr).links.retain(|l| l.field != "route.step");
    officer::set_link(w, pr, "route.+0x1C", target);
    let from = q.body.pos;
    crate::tick::goal_rebase::rebase(&mut q.goals, from, r.d.map, &mut w.rng);
    crate::tick::messages::start_goal(&mut q, w, r);
    if matches!(q.body.class, 0x1C | 0x1F) {
        crate::tick::gangster_orders::copy_order_to_squad(&q, w, r);
    }
    r.store(w, &q);
}

/// `Police_event_of_person` 0x578A30 (police events `+0xF8`) / `Fbi_event_of_person` 0x4F7FC0 (FBI `+0x138`) on
/// `owner`: among the events whose perpetrators (`+0x10`, count `+0xC`) hold a person with game id `id` (`+0x40`),
/// the one with the lowest state (`+0x14 & 0x1F`); the first of equal ones (the first match is always taken, a later
/// one only with a strictly lower state). Read from the decompile (run 9).
pub fn event_of_person(w: &World, owner: ObjId, id: u32) -> Option<ObjId> {
    let mut evs = Vec::new();
    let mut st = Vec::new();
    for &e in w.obj(owner).child_list("events") {
        if w.is_removed(e) {
            continue;
        }
        let crate::world::ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
        let named = crate::court_week::linked(w, e, "+0x10").iter().any(|&q| w.obj(q).data.game_id() == Some(id));
        evs.push(e);
        st.push((u32::from(d.bits_14a), named));
    }
    lowest_state_named(&st).map(|i| evs[i])
}

/// The choice of 0x578A30 on (state word `+0x14`, names him) per event in list order (EmuCases golden,
/// `tools/eventofpersoncases.py`).
pub fn lowest_state_named(events: &[(u32, bool)]) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    for (i, &(state, named)) in events.iter().enumerate() {
        let s = state & 0x1F;
        if named && best.is_none_or(|(_, b)| s < b) {
            best = Some((i, s));
        }
    }
    best.map(|b| b.0)
}

/// `LastWeekReport` 0x438C80(id, event) on the report (global 0x7C0038): unless an entry of kind 9 for this person
/// exists, a new one (kind 9, `+0` = 0, buffer `{id, event}`: chunk 18 keeps the id, chunk 12 the event's id). Read
/// from the decompile. The event is the game link `report.kind9` of the entry: the week end's kind-9 pass
/// (`last_week_report_update`, 0x43BDA0) keeps the entry while the event is in the police / FBI lists, and the
/// newspaper's arrest item 0x5983D0 names its crime. Run 73 b: the port stored no event before, so the week end
/// removed the entry (no "... was arrested" item, no GANGLAND BOSS ARRESTED! headline; a surviving one said "crimes
/// against the community"); every caller of the original passes the event it found (Detective_week 0x7425E0,
/// Leader_week 0x580360, the escort, the FBI arrest).
pub fn add_custody_report(w: &mut World, id: u32, ev: Option<ObjId>) {
    use formats::save::report::{Entry, EntryData};
    let have = w.game.report.entries.iter().any(|e| e.kind == 9 && matches!(e.data, EntryData::Kind9 { v } if v == id));
    if !have {
        w.game.report.entries.push(Entry { kind: 9, v0: 0, data: EntryData::Kind9 { v: id } });
        let k = (w.game.report.entries.len() - 1) as u32;
        let target = ev.map_or(crate::world::Ref::Null, crate::world::Ref::To);
        w.game_links.push(crate::world::Link { field: "report.kind9", at: [k, 0, 0], target });
    }
}

// ------------------------------------------------------------------------------------------------------------
// FBI leader's investigation 0x5844A0
// ------------------------------------------------------------------------------------------------------------

/// Game `+0x1B18` (the FBI's wait at a scene / home): run 48 b, located: `+0x16F8 + 0x20 · 33`, the order time
/// (record `+0x00`) of `crime.txt` record 33, read as a short (0x5844A0: `(short)*(u32 *)(game + 0x1B18)` into the
/// order's `+0x08`). 0 without data-file tables (unit tests). Was the constant 0 before run 48 b.
pub fn fbi_wait(w: &World) -> i16 {
    w.tables.crimes.get(FBI_WAIT_RECORD).map_or(0, |c| c.order_time as i16)
}

/// The `crime.txt` record whose order time is game `+0x1B18` ((0x1B18 − 0x16F8) / 0x20).
pub const FBI_WAIT_RECORD: usize = (0x1B18 - 0x16F8) / 0x20;

/// `Leader_investigate` 0x5844A0 on the event `+0xBC` ([`super::fbi::leader_investigate_phase2`]). Done: a stop
/// goal of 12000 ticks, `+0x80`, the squad copies (the order is kept). No event → done.
pub fn leader_investigate_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, st: &Street) {
    if done(p) {
        officer::push_stop(p, 0, 12000);
        officer::start_goal(p, w, r);
        squad::copy_order_to_squad(p, w, r, st);
        return;
    }
    let Some(ev) = officer::link_obj(w, p.id, "+0xBC") else {
        set_done(p);
        return;
    };
    let mut wit: Vec<(u32, ObjId)> = w.obj(ev).links.iter().filter(|l| l.field == "+0x1C").filter_map(|l| Some((l.at[0], l.target.obj()?))).collect();
    wit.sort_by_key(|x| x.0);
    let count = wit.len() as u8;
    let home = |w: &World, k: usize| {
        let (x, y) = wit.get(k).and_then(|&(_, who)| w.obj(who).data.actor()).map_or((0, 0), |a| (a.f_3e.0, a.f_3f.0));
        Pos { x: (x as i16), y: (y as i16), sx: 0x30, sy: 0x30 }
    };
    let index = |p: &Person| p.order.as_ref().map_or(0, |o| o.f_20.0 as u8);
    let set_index = |p: &mut Person, k: u8| {
        if let Some(o) = p.order.as_mut() {
            o.f_20 = formats::save::objects::Wide(u32::from(k));
        }
    };
    match phase(p) {
        0 => {
            let at = match &w.obj(ev).data {
                ObjData::CrimeEvent(e) => Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 },
                _ => crate::path::NONE,
            };
            set_target(p, at);
            if !enterable(w, r, at) {
                set_done(p);
                return;
            }
            squad::go(p, w, r, st);
            if r.d.map.tile(at.x.into(), at.y.into()).is_some_and(|t| t.kind == 0) {
                set_index(p, 0);
                set_phase(p, 2);
            } else {
                let wait = fbi_wait(w);
                if let Some(o) = p.order.as_mut() {
                    o.f_08 = wait;
                }
                set_phase(p, 1);
            }
        }
        1 => {
            let sp = speed(w);
            let o = p.order.as_mut().unwrap();
            if o.f_08 > 0 {
                o.f_08 = o.f_08.wrapping_sub(i16::from(sp));
                return;
            }
            set_phase(p, 2);
            if count == 0 {
                set_done(p);
                return;
            }
            let k = index(p);
            set_target(p, home(w, usize::from(k)));
            squad::go(p, w, r, st);
            set_index(p, k.wrapping_add(1));
        }
        2 => {
            let sp = speed(w);
            let mut k = index(p);
            let mut timer = p.order.as_ref().map_or(0, |o| o.f_08);
            let res = super::fbi::leader_investigate_phase2(&mut timer, sp, &mut k, count);
            if let Some(o) = p.order.as_mut() {
                o.f_08 = timer;
            }
            match res {
                super::fbi::LeaderInvestigate::Wait => {}
                super::fbi::LeaderInvestigate::Done => set_done(p),
                super::fbi::LeaderInvestigate::Witness(i) => {
                    set_target(p, home(w, usize::from(i)));
                    squad::go(p, w, r, st);
                    set_index(p, k);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raid_follows_the_moved_prisoners_next_link() {
        let (prisoner, old, next, earlier) = (ObjId(1), ObjId(2), ObjId(3), ObjId(4));
        let mut lists = crate::world::TilePeople::default();
        lists.join(old, 1, 1);
        lists.join(prisoner, 1, 1);
        assert_eq!(moved_arrest_tail(&lists, (1, 1), prisoner), None);
        lists.join(next, 2, 2);
        lists.join(prisoner, 2, 2);
        lists.join(earlier, 2, 2);
        assert_eq!(moved_arrest_tail(&lists, (1, 1), prisoner), Some(&[next][..]));
    }

    /// A person whose list was cut off before him still has a tile to leave, but a detective does not find him; one
    /// whose entry was left on another street tile is found there.
    #[test]
    fn a_person_cut_off_his_tile_list_is_not_found() {
        let mut map = crate::map::Map::from_spec("size 4 4");
        for (x, y) in [(5, 5), (7, 7), (9, 9)] {
            map.tile_mut(x, y).unwrap().kind = 0;
        }
        let (walker, target, other) = (ObjId(1), ObjId(2), ObjId(3));
        let mut lists = crate::world::TilePeople::default();
        lists.join_off_pos(walker, (5, 5), (9, 9));
        lists.join(target, 7, 7);
        assert!(listed_near(&lists, &map, (6, 6), target));
        assert!(!listed_near(&lists, &map, (17, 6), target), "10 tiles away");
        // the walker's entry left on (5, 5) shares his link with the list he joins: leaving it cuts that list at him
        lists.join(walker, 5, 5);
        lists.join(other, 5, 5);
        assert!(listed_near(&lists, &map, (6, 6), other));
        // listed on one tile, leaving another next
        let mut lists = crate::world::TilePeople::default();
        lists.join_off_pos(target, (5, 5), (19, 19));
        assert_eq!(lists.tile_of(target), Some((19, 19)));
        assert!(listed_near(&lists, &map, (6, 6), target));
        assert!(!listed_near(&lists, &map, (19, 19), target));
        map.tile_mut(5, 5).unwrap().kind = 1;
        assert!(!listed_near(&lists, &map, (6, 6), target), "not a street tile");
    }

    /// The chase order's shoot phase hands the squad the order as type 3 and leaves the leader on 0x1A.
    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn chase_shoot_copies_type_3_to_the_squad() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let mut ts = crate::tick::TickState::new(&mut w);
        let police = w.lists.t21.expect("police");
        let boss = w
            .obj(police)
            .children
            .iter()
            .flat_map(|c| c.ids.iter().copied())
            .find(|&d| w.obj(d).class == crate::world::Class::T12 && !w.obj(d).child_list("members").is_empty())
            .expect("a detective with a squad");
        let target = w.objects.iter().position(|o| o.class == crate::world::Class::Hood && o.data.life_state() == Some(0));
        let target = crate::world::ObjId(target.expect("a hood") as u32);
        let crate::tick::TickState { map, anims, actions, sin, stubs, next_order_id, opts, unsaved, markers, vehicle_anims, .. } = &mut ts;
        let d = crate::tick::people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
        let mut p = r.load(&w, boss).unwrap();
        let mut order = people::new_order(r.next_order_id);
        order.f_10 = 0x1A;
        order.f_20 = formats::save::objects::Wide(5);
        people::set_order_flags(&mut order, 1 << 10); // phase 1
        p.order = Some(order);
        crate::patrol::officer::set_link(&mut w, boss, "route.+0x1C", Some(target));
        let st = Street::build(&w);
        chase_step(&mut p, &mut w, &mut r, &st);
        assert_eq!(p.order.as_ref().unwrap().f_10, 0x1A);
        for m in squad::members(&w, boss) {
            let mp = r.load(&w, m).unwrap();
            if mp.body.life == 0 {
                assert_eq!(mp.order.as_ref().unwrap().f_10, 3);
            }
        }
    }

    /// Run 48 b: game `+0x1B18` (0x5844A0's wait at a scene) is `crime.txt` record 33's order time, not 0.
    #[test]
    fn fbi_wait_is_crime_record_33() {
        use formats::GameDir;
        assert_eq!(FBI_WAIT_RECORD, 33);
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(bytes) = std::fs::read(g.path("Saved Games").join("Week 25.011")) else { return };
        let w = World::from_save(formats::save::parse(&bytes).unwrap(), tables);
        let c = &w.tables.crimes[33];
        eprintln!("crime record 33: {:?} order time {}", c.name, c.order_time);
        assert_eq!(fbi_wait(&w), c.order_time as i16);
        assert_ne!(fbi_wait(&w), 0);
    }
}
