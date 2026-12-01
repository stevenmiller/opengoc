// SPDX-License-Identifier: GPL-3.0-or-later
//! The class-0x10 (resident) branch of the bribe (17, 0x4D0060) and intimidate (19, 0x4D1200) orders, the witness
//! part of their acts (0x4DD6A0 / 0x4DE030), and the rest of `Lieutenant_schedule_cleanup` 0x494D50.
//! Docs: docs/systems/order_chain.md.
//!
//! **The meeting** (phase 0, target of class 0x10): the gangster's old marker (`+0x68`) loses him (slot `+4`), a
//! new arrest marker (0x5212C0, game list `+0x2A8`) goes to his `+0x68` and is placed at the target
//! (`ArrestMarker_place` 0x5214F0: the free-spot search 0x608B00, serial 0x79D000); the target is summoned
//! (0x5DD870: [`summon`]); the gangster and every member of his `+0x114` walk to a spot of the marker and back
//! (his slot `+0x100` 0x4DD3A0 -> 0x462B10(spot, 0, 0, 0): [`go_and_back`]); phase 1.
//! **Phase 1** (squad ready first): while the marker is not done and the target lives, the act runs once the
//! target's head goal is a watch goal (kind 12: he has arrived and waits); the order then ends (phase 4 on
//! success); either way the gangster and his members get a watch goal on the target (`GoalList_push_watch`
//! 0x565790(0, 0xA6, target)). A done marker or a dead target fails the order (sound, report) -> next order.

use super::goals::Goal;
use super::order_business::{bribe_speech, intimidate_speech, report_failed, say};
use super::sounds::Ph;
use super::order_steps::{next_order, with_phase};
use super::people::{self, handle, order_flags, set_order_flags, PeopleRun, Person};
use crate::behaviour::Pos;
use crate::tick::arrest_marker::Marker;
use crate::world::{Link, ObjData, ObjId, Ref, World};

// ---------------------------------------------------------------------------------------------------------------
// Witness lists of the crime events (police object `+0xF8`, FBI object `+0x138`)
// ---------------------------------------------------------------------------------------------------------------

/// `+0x64` bit 16 of a person: a witness of some crime event.
pub const WITNESS: u32 = 0x1_0000;

/// The `+0x64` flag word of a person (0 without a civilian part).
pub fn flags64(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.civilian().map_or(0, |c| people::flags64_from_saved(&c.bits_64))
}

/// Writes the `+0x64` flag word back (into the saved civilian bytes; nothing without a civilian part).
pub fn set_flags64(w: &mut World, id: ObjId, f: u32) {
    if let Some(c) = people::civ_mut(&mut w.obj_mut(id).data) {
        c.bits_64 = people::flags64_to_saved(f);
    }
}

/// The witness slots of an event (`+0x1C`, count `+0x18`) in slot order.
fn witnesses(w: &World, e: ObjId) -> Vec<ObjId> {
    crate::court_week::linked(w, e, "+0x1C")
}

/// `0x579470` (police object, list `+0xF8`) / `0x4F8620` (FBI object, list `+0x138`): the first event of the list
/// whose witness slots hold `who`.
pub fn event_with_witness(w: &World, police: bool, who: ObjId) -> Option<ObjId> {
    let owner = if police { w.lists.t21 } else { w.lists.t22 }?;
    let events: Vec<ObjId> = w.obj(owner).child_list("events").iter().copied().filter(|&e| !w.is_removed(e)).collect();
    let lists: Vec<Vec<ObjId>> = events.iter().map(|&e| witnesses(w, e)).collect();
    first_holding(&lists, who).map(|i| events[i])
}

/// The list walk of 0x579470 / 0x4F8620: the first event (in list order) whose witness slots hold `who`.
pub fn first_holding<T: PartialEq>(lists: &[Vec<T>], who: T) -> Option<usize> {
    lists.iter().position(|l| l.contains(&who))
}

/// The police list first, then the FBI's (the acts' `0x579470 || 0x4F8620`).
pub fn witness_event(w: &World, who: ObjId) -> Option<ObjId> {
    event_with_witness(w, true, who).or_else(|| event_with_witness(w, false, who))
}

/// `0x724D50(g)`: one of the event's perpetrators (`+0x10`, count `+0xC`) belongs to gang `g` (`+0x84 & 0x1F`).
/// A perpetrator without the hood part (`+0x84` of other classes) would never match here; not reachable (run 49 a4:
/// every perpetrator of the police and FBI events of the 4 saves is a 0x1B / 0x1C / 0x1D / 0x1F, all with the part).
pub fn event_has_gang(w: &World, e: ObjId, g: u8) -> bool {
    let f84: Vec<Option<u32>> =
        crate::court_week::linked(w, e, "+0x10").iter().map(|&p| w.obj(p).data.hood_base().map(|h| u32::from(h.flags))).collect();
    any_of_gang(&f84, g)
}

/// The test of 0x724D50 on the perpetrators' `+0x84` words.
pub fn any_of_gang(f84: &[Option<u32>], g: u8) -> bool {
    f84.iter().any(|f| f.is_some_and(|f| f & 0x1F == u32::from(g)))
}

/// `CrimeEvent_remove_witness` 0x723BB0 on plain data: the first slot holding `who` is removed (the later ones
/// move up) and the evidence becomes `ev + ev / -5`; returns whether he was found.
pub fn remove_from_list<T: PartialEq + Copy>(list: &mut Vec<T>, evidence: &mut i32, who: T) -> bool {
    let Some(i) = list.iter().position(|&x| x == who) else { return false };
    list.remove(i);
    *evidence = evidence.wrapping_add(*evidence / -5);
    true
}

/// The person's `+0x64` after 0x723BB0: witness bit 16 cleared, then 0x5DDD50 clears bits 13-15.
pub fn unwitnessed(f: u32) -> u32 {
    f & 0xFFFE_FFFF & 0xFFFF_1FFF
}

/// `CrimeEvent_remove_witness` 0x723BB0 on the World.
pub fn remove_witness(w: &mut World, e: ObjId, who: ObjId) {
    let mut list = witnesses(w, e);
    let mut ev = match &w.obj(e).data {
        ObjData::CrimeEvent(d) => d.evidence as i32,
        _ => return,
    };
    if !remove_from_list(&mut list, &mut ev, who) {
        return;
    }
    if let ObjData::CrimeEvent(d) = &mut w.obj_mut(e).data {
        d.evidence = ev as u32;
    }
    let o = w.obj_mut(e);
    o.links.retain(|l| l.field != "+0x1C");
    for (k, &p) in list.iter().enumerate() {
        o.links.push(Link { field: "+0x1C", at: [k as u32, 0, 0], target: Ref::To(p) });
    }
    let f = flags64(w, who);
    set_flags64(w, who, unwitnessed(f));
}

/// The class-0x10 case of `Order_intimidate_act` 0x4DE030 (after the attitude test passed; always a success): no
/// witness -> fear +10 (done by the caller); a witness -> the event is looked up with **the gangster** instead of
/// the witness (BUGS.md GO5; `fix` looks up the witness) and, when found, the witness is taken off it.
pub fn intimidate_witness(w: &mut World, gangster: ObjId, target: ObjId, fix: bool) {
    let who = if fix { target } else { gangster };
    if let Some(e) = witness_event(w, who) {
        remove_witness(w, e, target);
    }
}

/// The class-0x10 witness case of `Order_bribe_act` 0x4DD6A0: the event the witness belongs to (police, then FBI)
/// loses him when one of its perpetrators is of the briber's gang `g` (0x724D50).
pub fn bribe_witness(w: &mut World, target: ObjId, g: u8) {
    if let Some(e) = witness_event(w, target) {
        if event_has_gang(w, e, g) {
            remove_witness(w, e, target);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The meeting
// ---------------------------------------------------------------------------------------------------------------

/// `GoalList_push_watch` 0x565790(mode, ticks, target): a watch goal (kind 12) at the front.
fn push_watch(p: &mut Person, mode: u8, ticks: i16, target: ObjId) {
    let mut g = Goal::new(12);
    g.b[0xA] = mode;
    g.set_i16(8, ticks);
    g.set_u32(0xC, handle(target));
    p.goals.push_front(g);
}

fn pos_of(w: &World, id: ObjId) -> Option<Pos> {
    crate::patrol::officer::view(w, id).map(|v| v.pos)
}

/// `0x5DD870(marker, gangster)` on the summoned resident: his old marker loses him and is done (0x521E00), he
/// joins marker `k` (his `+0x68`), takes its next spot (`Spot_next` 0x60BAB0), his goals are cleared and his order
/// goes back to phase 0, he watches the gangster for 12000 ticks after walking (running) to the spot
/// (`Path_plan` 0x564060(pos, spot, 1, 0)), slot `+0x80`. Without an order object the original would write through a
/// null order; here nothing more happens. Not reachable in the original (run 49 a4): every civilian of the 4 saves
/// (2002..2004 each) has one; only the port's own new civilians (`building_attack::create_civilians`, no route,
/// see there) lack it.
pub fn summon(w: &mut World, r: &mut PeopleRun, target: ObjId, k: usize, gangster: ObjId) {
    if let Some(old) = r.markers.at_68.get(&target).copied() {
        r.markers.list[old].remove(w, r.stubs, target);
        r.markers.list[old].done = true;
    }
    r.markers.at_68.insert(target, k);
    r.markers.list[k].add(w, r.stubs, target);
    let mut spot = r.markers.list[k].spot;
    let s = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
    r.markers.list[k].spot = spot;
    let Some(mut tp) = Person::load(w, target) else { return };
    let Some(o) = tp.order.as_mut() else {
        r.stubs.hit("summoned resident without an order object (0x5DD870 writes through a null order)");
        return;
    };
    let f = order_flags(o);
    set_order_flags(o, f & 0x83FF);
    tp.goals.clear();
    push_watch(&mut tp, 0, 12000, gangster);
    let from = tp.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut tp.goals, from, s, 1, 0);
    super::messages::start_goal(&mut tp, w, r);
    tp.store(w);
}

/// `0x462B10(spot iterator, run 0, no watch)` (a gangster's slot `+0x100` base): an order object if he has none
/// (a plain `Order_ctor` 0x568670 at 0x462B58, no field written after it: [`people::new_order`], run 49 a), the
/// next spot of marker `k`, then the walk there and back (`Path_plan` spot -> here first, then here -> spot in
/// front of it), slot `+0x80`.
pub fn go_and_back(p: &mut Person, w: &mut World, r: &mut PeopleRun, k: usize) {
    if p.order.is_none() {
        p.order = Some(people::new_order(r.next_order_id));
    }
    let mut spot = r.markers.list[k].spot;
    let s = crate::spot::next_spot(&mut spot, r.d.map, &mut w.rng);
    r.markers.list[k].spot = spot;
    let here = p.body.pos;
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, s, here, 0, 0);
    people::plan_path(r.d.map, &mut w.rng, &mut p.goals, here, s, 0, 0);
    super::messages::start_goal(p, w, r);
}

/// Phase 0 of the bribe / intimidate order for a class-0x10 target: see the module docs. Sets phase 1.
pub fn meet_start(p: &mut Person, w: &mut World, r: &mut PeopleRun, target: ObjId) {
    if let Some(old) = r.markers.at_68.get(&p.id).copied() {
        r.markers.list[old].remove(w, r.stubs, p.id);
    }
    let mut m = Marker::default();
    if let Some(at) = pos_of(w, target) {
        m.spot.pos = at;
    }
    crate::path::spiral_to_street(r.d.map, &mut w.rng, &mut m.spot.pos);
    m.serial = r.markers.next_serial;
    r.markers.next_serial = r.markers.next_serial.wrapping_add(1);
    r.markers.list.push(m);
    let k = r.markers.list.len() - 1;
    r.markers.at_68.insert(p.id, k);
    summon(w, r, target, k, p.id);
    go_and_back(p, w, r, k);
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        if w.is_removed(h) {
            continue;
        }
        let Some(mut mp) = Person::load(w, h) else { continue };
        go_and_back(&mut mp, w, r, k);
        mp.store(w);
    }
    if let Some(o) = p.order.as_mut() {
        let f = order_flags(o);
        set_order_flags(o, with_phase(f, 1));
    }
}

/// Which order runs the meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meet {
    Bribe,
    Intimidate,
}

/// Phase 1 of the bribe / intimidate order for a class-0x10 target, after the squad-ready test: see the module
/// docs. The speeches (human gang, `tick::sounds`; their CRT `rand` draws): bribe "Offer" + "OkNormal1..3" (1 draw)
/// or "NoBribe" (0, plus the report), intimidate 2 either way; marker done / target gone: "Targetdead1/2" (1 draw;
/// bribe: plus the report).
/// A gangster without a marker at `+0x68` is taken as "marker done"; the original reads the done flag through the
/// null pointer (an access violation in the game; BUGS.md GQ8, emulator run 51 a: `tests/run51a_standup.rs`
/// `meet_without_marker_reads_null`, only the dword at address 0x1C changes the result, 1 = this port's outcome).
/// Counted stub. Not reachable as far as known: phase 1 with a class-0x10 target comes only from [`meet_start`]
/// (the queue `Gangster_queue_current` 0x4C8940 resets the phase of types 0x11 / 0x13, the street order's marker
/// drop turns the order into a return 0x10 or takes it away). Run 50 a2: not met in the saves (probe
/// `run50a2_probe::meet_orders_in_saves`: the 1 251 bribe / intimidate orders in phase >= 1 of 525 saves all have no
/// target, so they take the person-target branch, never this one); inside a week phase 1 with a class-0x10 target
/// is set only by [`meet_start`], which places the marker, and the marker goes only at the weekly cleanup, at a
/// done street-order marker (`street_order` lieutenants and hoods; run 51 a: a meet order queued behind the street
/// order went through `Gangster_queue_current`, which reset its phase to 0, so it comes back to [`meet_start`]) or
/// with the person's death / retirement.
pub fn meet_step(p: &mut Person, w: &mut World, r: &mut PeopleRun, target: Option<ObjId>, kind: Meet) {
    let me = (p.body.f_84 & 0x1F) as u8;
    let human = super::order_business::is_human(w, super::order_business::my_gang(w, p));
    if !r.markers.at_68.contains_key(&p.id) {
        r.stubs.hit("meet_step: no marker +0x68 (the original reads its done flag through NULL)");
    }
    let done = r.markers.at_68.get(&p.id).is_none_or(|&k| r.markers.list[k].done);
    let alive = target.filter(|&t| !w.is_removed(t) && w.obj(t).data.life_state() == Some(0));
    let (Some(t), false) = (alive, done) else {
        say(w, p, human, Ph::Rand(0x4A, 2)); // "Targetdead1/2"
        if kind == Meet::Bribe {
            report_failed(w, r, p, me);
        }
        next_order(p, w, r);
        return;
    };
    let watching = Person::load(w, t).is_some_and(|tp| tp.order.is_some() && tp.goals.front().map(Goal::kind) == Some(12));
    if watching {
        let ok = match kind {
            Meet::Bribe => super::order_business::bribe_act(p, w, r, t),
            Meet::Intimidate => super::order_business::intimidate_act(p, w, r, t),
        };
        match (kind, ok) {
            (Meet::Bribe, false) => {
                bribe_speech(w, p, human, Some(t), false);
                report_failed(w, r, p, me)
            }
            (Meet::Bribe, true) => bribe_speech(w, p, human, Some(t), true),
            (Meet::Intimidate, _) => intimidate_speech(w, p, human, Some(t), ok),
        }
        let o = p.order.as_mut().expect("order");
        let mut f = order_flags(o);
        if ok {
            f = with_phase(f, 4);
        }
        set_order_flags(o, f | 1);
    }
    push_watch(p, 0, 0xA6, t);
    for h in w.obj(p.id).child_list("hoods").to_vec() {
        if w.is_removed(h) {
            continue;
        }
        let Some(mut mp) = Person::load(w, h) else { continue };
        push_watch(&mut mp, 0, 0xA6, t);
        mp.store(w);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Lieutenant_schedule_cleanup 0x494D50: the second plan pass, compaction and re-placement
// ---------------------------------------------------------------------------------------------------------------

/// A plan as the cleanup sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CPlan {
    pub id: u32,
    /// `+0x10` order type.
    pub kind: u8,
    /// `+0x11` manpower.
    pub men: u8,
    /// `+0x50`: its hours were dropped after it ran.
    pub f50: bool,
    /// `+0x54`: started.
    pub f54: bool,
    /// `+0x5C` hours, `+0x64` distance.
    pub f5c: i32,
    pub f64: i32,
}

/// A schedule slot (`+0x248`, 0x18 bytes): `live` = its person is still there after the person pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CSlot {
    pub live: bool,
    /// `[1]`: one plan id per hour.
    pub hours: Vec<Option<u32>>,
    /// `[2]`: the current plan.
    pub cur: Option<u32>,
}

/// Comparator 0x493AE0 (`cmp(pivot, node)` as [`crate::plans::rand_sort`] takes it): more men first, then more
/// hours (`+0x5C`) first, then the shorter distance (`+0x64`) first.
pub fn cmp_cleanup(p: &CPlan, q: &CPlan) -> i32 {
    if q.men < p.men {
        return -1;
    }
    if p.men < q.men {
        return 1;
    }
    if q.f5c < p.f5c {
        return -1;
    }
    if p.f5c < q.f5c {
        return 1;
    }
    if q.f64 < p.f64 {
        return 1;
    }
    i32::from(q.f64 <= p.f64) - 1
}

/// 0x494D50 after the person pass and the first plan pass (invalid plans are already gone), when fewer slots
/// are live than there are slots: with no live slot the schedule is emptied; else every plan in list order
/// (0x495207..): not started -> all its hourly entries are cleared and, when it had any, its manpower is cut to
/// the live slots (unless `min_men(kind)`, crime.txt `+4`, is above them: then it is left out) and it joins a
/// list; started and not yet dropped (`+0x50`) and no live slot runs it now -> its entries are cleared and
/// `+0x50` = 1. The live slots are compacted (in order), the list is sorted ([`cmp_cleanup`], random pivots) and
/// placed again: hour by hour, slot by slot, at a slot whose entry for that hour is empty, the first plan of the
/// list that fits (slot + men <= slots) is written into `men` slots x `+0x5C` hours from there (overwriting; one
/// past the last hour -> undone, next plan) and leaves the list. Returns the plans (changed in place).
pub fn cleanup_rest(slots: &mut Vec<CSlot>, plans: &mut [CPlan], min_men: &dyn Fn(u8) -> i32, rng: &mut crate::rng::GameRng) {
    let live = slots.iter().filter(|s| s.live).count();
    if live >= slots.len() {
        return;
    }
    if live < 1 {
        slots.clear();
        return;
    }
    let hours = slots.first().map_or(0, |s| s.hours.len());
    let mut list: Vec<usize> = Vec::new();
    for (k, p) in plans.iter_mut().enumerate() {
        if !p.f54 {
            let mut found = false;
            for s in slots.iter_mut() {
                for h in s.hours.iter_mut() {
                    if *h == Some(p.id) {
                        found = true;
                        *h = None;
                    }
                }
            }
            if found {
                if usize::from(p.men) > live {
                    if min_men(p.kind) > live as i32 {
                        continue;
                    }
                    p.men = live as u8;
                }
                list.push(k);
            }
        } else if !p.f50 {
            if slots.iter().any(|s| s.live && s.cur == Some(p.id)) {
                continue;
            }
            for s in slots.iter_mut() {
                for h in s.hours.iter_mut() {
                    if *h == Some(p.id) {
                        *h = None;
                    }
                }
            }
            p.f50 = true;
        }
    }
    slots.retain(|s| s.live);
    let n = slots.len();
    crate::plans::rand_sort(&mut list, rng, &mut |a, b| cmp_cleanup(&plans[a], &plans[b]));
    let mut h = 0;
    while h < hours && !list.is_empty() {
        let mut s = 0;
        while s < n && !list.is_empty() {
            if slots[s].hours[h].is_none() {
                let mut placed = None;
                for (li, &k) in list.iter().enumerate() {
                    let p = &plans[k];
                    let men = usize::from(p.men);
                    if s + men > n {
                        continue;
                    }
                    let mut ok = true;
                    'fill: for j in 0..men {
                        for t in 0..p.f5c.max(0) as usize {
                            if h + t >= hours {
                                ok = false;
                                break 'fill;
                            }
                            slots[s + j].hours[h + t] = Some(p.id);
                        }
                    }
                    if ok {
                        placed = Some(li);
                        break;
                    }
                    for j in 0..men {
                        for t in 0..p.f5c.max(0) as usize {
                            if h + t < hours && slots[s + j].hours[h + t] == Some(p.id) {
                                slots[s + j].hours[h + t] = None;
                            }
                        }
                    }
                }
                if let Some(li) = placed {
                    list.remove(li);
                }
            }
            s += 1;
        }
        h += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(id: u32, men: u8, f5c: i32, f64: i32) -> CPlan {
        CPlan { id, kind: 7, men, f50: false, f54: false, f5c, f64 }
    }

    #[test]
    fn witness_list_removal() {
        let mut l = vec![5u32, 7, 9];
        let mut ev = 103;
        assert!(remove_from_list(&mut l, &mut ev, 7));
        assert_eq!((l.clone(), ev), (vec![5, 9], 83));
        assert!(!remove_from_list(&mut l, &mut ev, 7));
        assert_eq!(unwitnessed(0x1_E0FF), 0x00FF);
        assert!(any_of_gang(&[None, Some(0x41), Some(0xA2)], 2));
        assert!(!any_of_gang(&[None, Some(0x41)], 2));
    }

    /// Emulator oracle (EmuCall `-Proj 5`, fabricated objects at 0x20000000..): `CrimeEvent_remove_witness`
    /// 0x723BB0 (event: count `+0x18` = 3, slots `+0x1C` = (0x20001000, 0x11), (0x20001100, 0x22),
    /// (0x20001200, 0x33), witnesses' `+0x64` = 0x1E0FF), 0x724D50 (perpetrators' `+0x84`), 0x579470 / 0x4F8620
    /// (two events on the list `+0xF8` / `+0x138`: witnesses [0x30000000] and [0x30000100, 0x30000200]).
    #[test]
    fn witness_chain_matches_the_original() {
        // 0x723BB0: (evidence before, witness removed) -> (count, evidence, slots, his +0x64)
        let slots = [0x2000_1000u32, 0x2000_1100, 0x2000_1200];
        for (ev0, who, count, ev1, rest, f) in [
            (103, 0x2000_1100u32, 2, 83, vec![0x2000_1000u32, 0x2000_1200], 255u32),
            (-7, 0x2000_1000, 2, -6, vec![0x2000_1100, 0x2000_1200], 255),
            (103, 0x2000_1300, 3, 103, slots.to_vec(), 0x1E0FF),
        ] {
            let mut l = slots.to_vec();
            let mut ev = ev0;
            let found = remove_from_list(&mut l, &mut ev, who);
            assert_eq!((l.len(), ev, l.clone()), (count, ev1, rest), "{who:#x}");
            assert_eq!(if found { unwitnessed(0x1E0FF) } else { 0x1E0FF }, f);
        }
        // 0x724D50: (perpetrators' +0x84, gang) -> EAX
        for (f84, g, want) in [(vec![0x41u32, 0xA2, 0x23], 2u8, true), (vec![0x41, 0x43], 2, false), (vec![], 0, false), (vec![0xFF], 0x1F, true)] {
            let v: Vec<Option<u32>> = f84.into_iter().map(Some).collect();
            assert_eq!(any_of_gang(&v, g), want);
        }
        // 0x579470 (and 0x4F8620, same walk): the event holding the person
        let lists = vec![vec![0x3000_0000u32], vec![0x3000_0100, 0x3000_0200]];
        assert_eq!(first_holding(&lists, 0x3000_0200), Some(1));
        assert_eq!(first_holding(&lists, 0x3000_0000), Some(0));
        assert_eq!(first_holding(&lists, 0x3000_0300), None);
    }

    #[test]
    fn comparator_order() {
        let a = plan(1, 3, 2, 10);
        let b = plan(2, 2, 2, 10);
        // the node with more men than the pivot goes before it
        assert_eq!(cmp_cleanup(&b, &a), 1);
        assert_eq!(cmp_cleanup(&a, &b), -1);
        assert_eq!(cmp_cleanup(&a, &plan(3, 3, 2, 5)), 1);
        assert_eq!(cmp_cleanup(&a, &plan(3, 3, 2, 10)), 0);
        assert_eq!(cmp_cleanup(&a, &plan(3, 3, 2, 12)), -1);
    }

    #[test]
    fn cleanup_cuts_and_places() {
        let hrs = 6;
        let slot = |live: bool, hours: Vec<Option<u32>>, cur: Option<u32>| CSlot { live, hours, cur };
        let h = |v: &[u32]| -> Vec<Option<u32>> { (0..hrs).map(|i| v.get(i).copied().filter(|&x| x != 0)).collect() };
        // three slots, the middle one lost its person; plan 1 (3 men, 2 hours) is cut to 2 men; plan 2 is started
        // and not run by a live slot: dropped (+0x50); plan 3 (1 man, 1 hour) not started.
        let mut slots = vec![slot(true, h(&[1, 1, 3]), None), slot(false, h(&[1, 1]), None), slot(true, h(&[1, 1, 2]), None)];
        let mut plans = vec![plan(1, 3, 2, 0), CPlan { f54: true, ..plan(2, 1, 1, 0) }, plan(3, 1, 1, 0)];
        let mut rng = crate::rng::GameRng::new(1);
        cleanup_rest(&mut slots, &mut plans, &|_| 1, &mut rng);
        assert_eq!(slots.len(), 2);
        assert_eq!((plans[0].men, plans[1].f50), (2, true));
        // sorted: plan 1 (2 men) first -> slots 0..2 hours 0..2; plan 3 at the first empty entry (slot 0, hour 2)
        assert_eq!(slots[0].hours[..3], [Some(1), Some(1), Some(3)]);
        assert_eq!(slots[1].hours[..3], [Some(1), Some(1), None]);
        // a minimum above the live slots leaves the plan out (its entries stay cleared)
        let mut slots = vec![slot(true, h(&[1]), None), slot(false, h(&[1]), None)];
        let mut plans = vec![plan(1, 2, 1, 0)];
        cleanup_rest(&mut slots, &mut plans, &|_| 2, &mut rng);
        assert_eq!((slots.len(), slots[0].hours[0], plans[0].men), (1, None, 2));
        // no live slot: emptied
        let mut slots = vec![slot(false, h(&[1]), None)];
        cleanup_rest(&mut slots, &mut plans, &|_| 0, &mut rng);
        assert!(slots.is_empty());
    }
}
