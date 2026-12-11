// SPDX-License-Identifier: GPL-3.0-or-later
//! Weekly reference repair of the people classes: vtable slot `+0x54` per class, called by `Week_fix_references`
//! 0x6635D0 (docs/systems/object_lifecycle.md) on the mayor, police, FBI, gangs and the game lists, and by the
//! container classes on their members. Helper "run9_weekly", 2026-10-28.
//!
//! - [`actor_fix`]: `Actor_week_fix_refs` 0x5A41B0 (seen list `+0x2C..` with [`seen_list_fix`], sender `+0x48`);
//! - [`civilian_fix`]: `Civilian_week_fix_refs` 0x5DD6B0 (actor step, held object `+0x68`, current route `+0x54`);
//! - [`route_list_drop_dead`]: `RouteList_drop_dead` 0x5698C0 (a route list: dead targets delete the route);
//! - [`hoodbase_fix`]: `HoodBase_week_fix_refs` 0x462590 (civilian step, route list `+0x88`, `+0x78`, `+0xA4`);
//! - [`slot54`]: the per-class dispatch (0x0F, civilian classes, 0x11 / 0x13 0x51B080 / 0x4295A0, 0x12 0x74A810,
//!   0x14 0x5870D0, 0x1A 0x4C0E40, 0x1B 0x761170, 0x1C 0x4DB5E0, 0x1D 0x6F9680, 0x1F 0x49B410, 0x23 0x6F0AE0).
//!
//! Goldens: EmuCall on fabricated objects (0x5A41B0, 0x5DD6B0, 0x462590), `crates/sim/tests/week_people_fix_golden.rs`.
//!
//! Lookups: `Game_object_by_id` 0x664E30 on the target's own id = [`lookup_self`]. A link the World holds as
//! `Ref::Null` / `Ref::Unresolved` is NULL in the original and is left alone.

use crate::fix_refs::{lookup_self, state};
use crate::lifecycle::STATE_REPLACED;
use crate::patrol::officer::{seen, set_link, set_seen};
use crate::world::{Class, ObjData, ObjId, Ref, World};

/// What the people rules changed (summed over all objects).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PeopleFix {
    /// Slot `+0x54` calls.
    pub objects: u32,
    /// Seen-list entries (`+0x2C..`) removed / replaced by their successor.
    pub seen_dropped: u32,
    pub seen_followed: u32,
    /// Single links re-pointed to another object / cleared.
    pub links_followed: u32,
    pub links_cleared: u32,
    /// Routes deleted (current route `+0x54` and the route lists) / route targets `+0x1C` re-pointed.
    pub routes_dropped: u32,
    pub routes_followed: u32,
    /// Id-list entries removed / successors added (0x1B `+0xAC`, police `+0x170`).
    pub list_dropped: u32,
    pub list_followed: u32,
    /// Parts that had work to do but are not in the World (none since run 11: the 0x1B pairs `+0xCC` are [`pairs_fix`]).
    pub not_modelled: u32,
    /// Message-stack records (`PtrList_drop_dead` 0x514B80) removed / re-pointed to the sender's successor.
    pub msgs_dropped: u32,
    pub msgs_followed: u32,
}

impl PeopleFix {
    pub fn add(&mut self, o: PeopleFix) {
        self.objects += o.objects;
        self.seen_dropped += o.seen_dropped;
        self.seen_followed += o.seen_followed;
        self.links_followed += o.links_followed;
        self.links_cleared += o.links_cleared;
        self.routes_dropped += o.routes_dropped;
        self.routes_followed += o.routes_followed;
        self.list_dropped += o.list_dropped;
        self.list_followed += o.list_followed;
        self.not_modelled += o.not_modelled;
        self.msgs_dropped += o.msgs_dropped;
        self.msgs_followed += o.msgs_followed;
    }

    /// Whether anything changed.
    pub fn changed(&self) -> bool {
        self.seen_dropped + self.seen_followed + self.links_followed + self.links_cleared + self.routes_dropped
            + self.routes_followed + self.list_dropped + self.list_followed + self.msgs_dropped + self.msgs_followed
            > 0
    }
}

// ------------------------------------------------------------------------------------------------------------
// Actor 0x5A41B0
// ------------------------------------------------------------------------------------------------------------

/// The 2-bit tags of `+0x51` (one per seen-list slot) after slot `i` was removed (the switch of 0x5A41B0): the
/// tags above `i` move down one slot, those below stay; the top slot's tag is kept as it was only for `i = 3`.
pub fn seen_tags_remove(tags: u8, i: usize) -> u8 {
    match i {
        0 => tags >> 2,
        1 => (tags & 0xF3) >> 2 | tags & 3,
        2 => (tags & 0xC3) >> 2 | tags & 0xF,
        3 => tags & 0x3F,
        _ => tags,
    }
}

/// The seen-list part of `Actor_week_fix_refs` 0x5A41B0 on raw slots (EmuCall golden): for `i` in `0..count`
/// (count re-read each time), a slot whose person is not alive (`fix` returns `Some`) takes the result of the id
/// lookup when that is alive (`Some(Some(n))`); otherwise the slots above move down (`memcpy` of `3 − i` dwords:
/// slot 3 keeps its value), the tags move ([`seen_tags_remove`]), the count drops by one — and the walk goes on at
/// `i + 1`, so the person moved into slot `i` is **not** checked this week (the same skip as `Actor_prune_seen`,
/// GP2). `fix(p)`: `None` = alive (kept). Returns (removed, replaced).
pub fn seen_list_fix<T: Copy>(slots: &mut [Option<T>; 4], count: &mut u8, tags: &mut u8, fix: impl FnMut(T) -> Option<Option<T>>) -> (u32, u32) {
    seen_list_fix_wide(slots, count, tags, &mut 0, fix)
}

/// [`seen_list_fix`] with the "plus 4" bits of the tags (run 82 z, [`crate::gang_bits::seen_hi_remove`]).
pub fn seen_list_fix_wide<T: Copy>(
    slots: &mut [Option<T>; 4],
    count: &mut u8,
    tags: &mut u8,
    hi: &mut u8,
    mut fix: impl FnMut(T) -> Option<Option<T>>,
) -> (u32, u32) {
    let (mut dropped, mut followed) = (0, 0);
    let mut i = 0usize;
    while i < usize::from(*count & 3) {
        if let Some(p) = slots[i] {
            match fix(p) {
                None => {}
                Some(Some(n)) => {
                    slots[i] = Some(n);
                    followed += 1;
                }
                Some(None) => {
                    for k in i..3 {
                        slots[k] = slots[k + 1];
                    }
                    *tags = seen_tags_remove(*tags, i);
                    *hi = crate::gang_bits::seen_hi_remove(*hi, i);
                    *count = count.wrapping_sub(1) & 3;
                    dropped += 1;
                }
            }
        }
        i += 1;
    }
    (dropped, followed)
}

fn link_target(w: &World, id: ObjId, field: &str) -> Option<ObjId> {
    w.obj(id).links.iter().find(|l| l.field == field && l.at == [0; 3]).and_then(|l| l.target.obj())
}

fn put(w: &mut World, id: ObjId, field: &'static str, old: ObjId, new: Option<ObjId>, r: &mut PeopleFix) {
    if new == Some(old) {
        return;
    }
    set_link(w, id, field, new);
    if new.is_some() {
        r.links_followed += 1;
    } else {
        r.links_cleared += 1;
    }
}

/// The usual "fix-up": not alive → a replaced target is looked up by id (result not checked), any other is
/// cleared (hood-base `+0xA4`, 0x1A `+0xF4`, 0x12 `+0xBC`, 0x14 `+0xB8`, 0x1C `+0xA4`).
fn fix_lenient(w: &mut World, id: ObjId, field: &'static str, r: &mut PeopleFix) {
    if let Some(t) = link_target(w, id, field) {
        match state(w, t) {
            0 => {}
            STATE_REPLACED => {
                let n = lookup_self(w, t);
                put(w, id, field, t, n, r);
            }
            _ => put(w, id, field, t, None, r),
        }
    }
}

/// Only a replaced target is followed (result not checked); a killed one is kept (0x1D `+0xC0` / `+0xBC`).
fn fix_follow_replaced(w: &mut World, id: ObjId, field: &'static str, r: &mut PeopleFix) {
    if let Some(t) = link_target(w, id, field) {
        if state(w, t) == STATE_REPLACED {
            let n = lookup_self(w, t);
            put(w, id, field, t, n, r);
        }
    }
}

/// Not alive → looked up by id, NULL unless the result is alive (0x11 / 0x13 `+0x88`). With `always`, the lookup
/// is done even for an alive target (hood-base `+0x78`): an alive target whose id is not found is cleared.
fn fix_strict(w: &mut World, id: ObjId, field: &'static str, always: bool, r: &mut PeopleFix) {
    if let Some(t) = link_target(w, id, field) {
        if always || state(w, t) != 0 {
            let n = lookup_self(w, t).filter(|&n| state(w, n) == 0);
            put(w, id, field, t, n, r);
        }
    }
}

/// `Actor_week_fix_refs` 0x5A41B0 (EmuCall golden): the seen list `+0x2C` ([`seen_list_fix`]; the tags `+0x51`
/// = `World::actor_tags`) and the sender `+0x48`: not alive → looked up by id (result not checked, may be NULL),
/// and the code `+0x4C` = 0.
pub fn actor_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    let mut s = seen(w, id);
    if s.count > 0 {
        let mut tags = w.actor_tags.get(&id).copied().unwrap_or(0);
        let mut hi = crate::gang_bits::seen_tags_hi(w, id);
        let (d, f) = seen_list_fix_wide(&mut s.slots, &mut s.count, &mut tags, &mut hi, |t| {
            (state(w, t) != 0).then(|| lookup_self(w, t).filter(|&n| state(w, n) == 0))
        });
        if d + f > 0 {
            crate::tick::actor_message::set_tag(w, id, tags);
            crate::gang_bits::set_seen_tags_hi(w, id, hi);
            set_seen(w, id, &s);
            r.seen_dropped += d;
            r.seen_followed += f;
        }
    }
    if let Some(t) = link_target(w, id, "+0x48") {
        if state(w, t) != 0 {
            let n = lookup_self(w, t);
            put(w, id, "+0x48", t, n, r);
            if let Some(a) = w.obj_mut(id).data.actor_mut() {
                a.f_4c = 0;
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// Routes: `Route_target_alive` 0x568E80, `RouteList_drop_dead` 0x5698C0
// ------------------------------------------------------------------------------------------------------------

/// `Route_target_alive` 0x568E80 on a route target: `None` = the route goes; `Some(new)` = it stays with target
/// `new` (NULL / alive kept; replaced → the object found by its id, the route goes when none).
fn route_target(w: &World, t: Ref) -> Option<Ref> {
    let Ref::To(p) = t else { return Some(t) };
    match state(w, p) {
        0 => Some(t),
        STATE_REPLACED => lookup_self(w, p).map(Ref::To),
        _ => None,
    }
}

/// `Civilian_week_fix_refs` 0x5DD6B0 (EmuCall golden): the actor step ([`actor_fix`]); the held object `+0x68`
/// cleared when its `+0x20` is −1 (a chunk-20 object: that list is empty in every shipped file, the link never
/// resolves, nothing to do); the current route `+0x54` deleted (vtable `+0`) when [`route_target`] says so,
/// else its target `+0x1C` re-pointed.
pub fn civilian_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    actor_fix(w, id, r);
    let has_route = w.obj(id).data.civilian().is_some_and(|c| c.base.route.is_some());
    if !has_route {
        return;
    }
    let Some(t) = w.obj(id).links.iter().find(|l| l.field == "route.+0x1C").map(|l| l.target) else { return };
    match route_target(w, t) {
        Some(n) if n == t => {}
        Some(n) => {
            if let Some(l) = w.obj_mut(id).links.iter_mut().find(|l| l.field == "route.+0x1C") {
                l.target = n;
            }
            r.routes_followed += 1;
        }
        None => {
            if let Some(c) = crate::tick::people::civ_mut(&mut w.obj_mut(id).data) {
                c.base.route = None;
            }
            w.obj_mut(id).links.retain(|l| !l.field.starts_with("route."));
            r.routes_dropped += 1;
        }
    }
}

/// The saved route list of an object by its link prefix (`routes_88` hood-base `+0x88`, `routes_78` 0x11 / 0x13
/// `+0x78`).
fn routes_of<'a>(d: &'a mut ObjData, prefix: &str) -> Option<&'a mut Vec<formats::save::objects::person::Route>> {
    match prefix {
        "routes_88" => crate::tick::people::hood_base_mut(d).map(|h| &mut h.routes),
        "routes_78" => crate::patrol::officer::queue_routes(d),
        _ => None,
    }
}

/// `RouteList_drop_dead` 0x5698C0 (EmuCall golden through 0x462590): every route of the list whose target `+0x1C`
/// is gone ([`route_target`]) is unlinked and deleted, the others keep their (re-pointed) target; order kept.
/// `names` = the link fields (`<prefix>.step`, `<prefix>.+0x1C`), at = [route, …].
pub fn route_list_drop_dead(w: &mut World, id: ObjId, names: (&'static str, &'static str), r: &mut PeopleFix) {
    let prefix = names.0.split('.').next().unwrap_or("");
    let n = routes_of(&mut w.obj_mut(id).data, prefix).map_or(0, |v| v.len() as u32);
    let mut gone: Vec<u32> = Vec::new();
    for k in 0..n {
        let Some(i) = w.obj(id).links.iter().position(|l| l.field == names.1 && l.at[0] == k) else { continue };
        let t = w.obj(id).links[i].target;
        match route_target(w, t) {
            Some(nt) if nt == t => {}
            Some(nt) => {
                w.obj_mut(id).links[i].target = nt;
                r.routes_followed += 1;
            }
            None => gone.push(k),
        }
    }
    if gone.is_empty() {
        return;
    }
    r.routes_dropped += gone.len() as u32;
    let o = w.obj_mut(id);
    o.links.retain(|l| !((l.field == names.0 || l.field == names.1) && gone.contains(&l.at[0])));
    for l in o.links.iter_mut().filter(|l| l.field == names.0 || l.field == names.1) {
        l.at[0] -= gone.iter().filter(|&&g| g < l.at[0]).count() as u32;
    }
    if let Some(v) = routes_of(&mut o.data, prefix) {
        let mut k = 0u32;
        v.retain(|_| {
            k += 1;
            !gone.contains(&(k - 1))
        });
    }
}

/// `HoodBase_week_fix_refs` 0x462590 (EmuCall golden): [`civilian_fix`]; the route list `+0x88`
/// ([`route_list_drop_dead`]); `+0x78` strict (looked up by id even when alive, NULL unless the result is alive);
/// `+0xA4` (not for class 0x1C) fix-up (replaced → looked up, other not-alive → NULL).
pub fn hoodbase_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    civilian_fix(w, id, r);
    route_list_drop_dead(w, id, ("routes_88.step", "routes_88.+0x1C"), r);
    fix_strict(w, id, "+0x78", true, r);
    if w.obj(id).class != Class::T1C {
        fix_lenient(w, id, "+0xA4", r);
    }
}

/// 0x11 / 0x13 (0x51B080 / 0x4295A0): civilian step, `+0x88` strict (only when not alive), route list `+0x78`.
fn officer_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    civilian_fix(w, id, r);
    fix_strict(w, id, "+0x88", false, r);
    route_list_drop_dead(w, id, ("routes_78.step", "routes_78.+0x1C"), r);
}

/// 0x12 / 0x14 (0x74A810 / 0x5870D0): the officer step, slot `+0x54` of each member (`+0x98` / `+0x94`), the
/// fix-up of `+0xBC` / `+0xB8`, then the case link `+0xC0` / `+0xBC`: kept (re-found by its id `+0x08` in the
/// police / FBI event list) only while the leader is alive, the event's state (`+0x14 & 0x1F`) is not 3 and `+0x8C`
/// is set; else cleared. Last `PtrList_drop_dead` 0x514B80 on the message stack `+0xC4` / `+0xC0` (the World's
/// `patrol.msgq` links, [`msgq_drop_dead`]).
fn leader_fix(w: &mut World, id: ObjId, fix_field: &'static str, case_field: &'static str, r: &mut PeopleFix) {
    officer_fix(w, id, r);
    for m in w.obj(id).child_list("members").to_vec() {
        slot54(w, m, r);
    }
    fix_lenient(w, id, fix_field, r);
    if let Some(ev) = link_target(w, id, case_field) {
        let ev_state = match &w.obj(ev).data {
            ObjData::CrimeEvent(d) => d.bits_14a & 0x1F,
            _ => 0,
        };
        // A freed event is read as it was (the original reads the freed memory: the state and `+0x8C` stay, and the
        // lookup by id then finds a live event of that id, e.g. the one that replaced a deleted duplicate; measured:
        // a detective whose pending event was deleted as a duplicate keeps an event after the week).
        let keep = state(w, id) == 0 && ev_state != 3 && link_target(w, id, "+0x8C").is_some();
        if !keep {
            put(w, id, case_field, ev, None, r);
        } else {
            // run 36 b: kept = `Type21_event_by_id` 0x5785E0 / `Type22_event_by_id` 0x4F79D0 on the event's id `+0x08`:
            // the FIRST event of the police / FBI list with that id. Event ids repeat once the counter 0x7BFC4C
            // (restarted by the loaders) hands out an id a loaded event still has, so the detective can move to an
            // earlier event with his event's id (emulator sadasd.01 played week 7: detective 0x182E of `+0x158` moves
            // from event 0x38 with a gang-2 perpetrator to the earlier event 0x38 whose perpetrator was dropped dead,
            // so Court Cases 0x4B2E90 makes no Bribe for him).
            let list = if case_field == "+0xC0" { w.lists.t21 } else { w.lists.t22 };
            let eid = |e: ObjId| match &w.obj(e).data {
                ObjData::CrimeEvent(d) => Some(d.event_id),
                _ => None,
            };
            let ev_id = eid(ev);
            let first = list.and_then(|l| w.obj(l).child_list("events").iter().copied().find(|&e| !w.is_removed(e) && eid(e) == ev_id));
            put(w, id, case_field, ev, first, r);
        }
    }
    msgq_drop_dead(w, id, r);
}

/// What `PtrList_drop_dead` 0x514B80 does with one message record `{from, code}` (8 bytes, pushed by 0x514AF0):
/// `None` = the record is freed and its node unlinked, `Some(from)` = kept with that sender. The sender's life
/// state (`+0x24 & 0x38000000`): alive → kept; replaced (3) → `Game_object_by_id` on its id `+0x40`, kept with the
/// result **without an alive check** (a dead successor stays), removed when the lookup gives NULL; any other
/// state → removed. A NULL sender is removed. Relative order of the kept records is unchanged.
/// EmuCall golden (fabricated list, `crates/sim/tests/msg_stack_golden.rs`).
pub fn msg_drop_dead(w: &World, from: Option<ObjId>) -> Option<ObjId> {
    let p = from?;
    match state(w, p) {
        0 => Some(p),
        STATE_REPLACED => lookup_self(w, p),
        _ => None,
    }
}

/// [`msg_drop_dead`] on a message stack held as `(from, code)` entries (the gangsters' `+0x158`,
/// `Markers::gangster_msgs`).
pub fn msg_stack_drop_dead(w: &World, stack: &mut Vec<(ObjId, u8)>, r: &mut PeopleFix) {
    stack.retain_mut(|(from, _)| match msg_drop_dead(w, Some(*from)) {
        Some(n) => {
            if n != *from {
                r.msgs_followed += 1;
                *from = n;
            }
            true
        }
        None => {
            r.msgs_dropped += 1;
            false
        }
    });
}

/// 0x12 / 0x14 message stack (`+0xC4` / `+0xC0`): [`msg_drop_dead`] on the boss's `patrol.msgq` links.
pub fn msgq_drop_dead(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    let new: Vec<(usize, Option<ObjId>)> = w
        .obj(id)
        .links
        .iter()
        .enumerate()
        .filter(|(_, l)| l.field == "patrol.msgq")
        .map(|(k, l)| (k, msg_drop_dead(w, l.target.obj())))
        .collect();
    if new.is_empty() {
        return;
    }
    let o = w.obj_mut(id);
    let mut gone = Vec::new();
    for (k, n) in new {
        match n {
            Some(n) if o.links[k].target == Ref::To(n) => {}
            Some(n) => {
                o.links[k].target = Ref::To(n);
                r.msgs_followed += 1;
            }
            None => gone.push(k),
        }
    }
    r.msgs_dropped += gone.len() as u32;
    let mut k = 0;
    o.links.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
}

/// `Gangster_drop_dead_links` 0x4DB5E0's first part for every gangster / lieutenant: `PtrList_drop_dead` on the
/// message stack `+0x158` (`Markers::gangster_msgs`, not in the World, so the weekly turn's caller runs this next
/// to `Week_fix_references`). Stacks of removed objects are left alone (`slot54` skips them).
pub fn gangster_msgs_week_fix(w: &World, msgs: &mut std::collections::BTreeMap<ObjId, Vec<(ObjId, u8)>>) -> PeopleFix {
    let mut r = PeopleFix::default();
    for (g, stack) in msgs.iter_mut() {
        if g.index() >= w.objects.len() || w.is_removed(*g) {
            continue;
        }
        msg_stack_drop_dead(w, stack, &mut r);
    }
    msgs.retain(|_, v| !v.is_empty());
    r
}

/// The gangsters / lieutenants whose message stack `+0x158` the weekly turn frees (`PtrList_free` 0x5148F0 via
/// thunk 0x401D9D, ECX = `+0x158`, disassembly-checked): `Lieutenant_week` 0x48E140 at its start (every owned
/// lieutenant of `+0xFC` / `+0x11C`) and `Gangster_week` 0x4C3AA0 unconditionally before its branches (the gang's
/// running gangsters `+0x1BC` not in life state 2 / 3, and every lieutenant's gangsters `+0x1C0`), all inside
/// `Gang_week_update` 0x6CFB30 of the gangs that reach the hood-list weeklies (life flags clear, still in the game).
/// The 0x1C destructor 0x4C3900 and the 0x1F reset 0x4E05D0 (from 0x49C150) free it too; a gangster turned into a
/// hood copy is only retired (vt `+8`, not destroyed), so his stack stays (never popped: he is not alive).
/// For every gang as the World stands now; the weekly turn takes each gang's inside its own `Gang_week_update`,
/// right before the hood-list weeklies ([`gangster_msgs_week_owners_of`], run 51 d: the steps before them, e.g.
/// succession, `Objects_week`, the police / FBI weeklies, `Court_cases_week`, the gang's captives and HQ check
/// (a lost HQ ends the update before them), can change the lists and life states first; was taken before the whole
/// turn).
pub fn gangster_msgs_week_owners(w: &World) -> Vec<ObjId> {
    (0..w.gangs.len()).flat_map(|i| gangster_msgs_week_owners_of(w, i)).collect()
}

/// [`gangster_msgs_week_owners`] of gang `i` (the World before its `Gang_week_update`; the walk detaches the
/// lieutenants' gangsters, so it is taken before).
pub fn gangster_msgs_week_owners_of(w: &World, i: usize) -> Vec<ObjId> {
    let owned = |id: ObjId, owner: ObjId, f: &str| {
        !w.is_removed(id) && w.obj(id).owner.is_some_and(|(o, ff)| o == owner && ff == f)
    };
    let mut out = Vec::new();
    {
        let gd = crate::week::gang_data(w, i);
        if crate::week::gang_out_flags(gd) || gd.out_of_game != 0 {
            return out;
        }
        let g = w.gangs[i].boss;
        for f in ["t1f_a", "t1f_b"] {
            for &l in w.obj(g).child_list(f) {
                if !owned(l, g, f) {
                    continue;
                }
                out.push(l);
                out.extend(w.obj(l).child_list("type1c").iter().copied().filter(|&c| owned(c, l, "type1c")));
            }
        }
        for &c in w.obj(g).child_list("t1c") {
            if !owned(c, g, "t1c") {
                continue;
            }
            let running = matches!(&w.obj(c).data, ObjData::T1C(t) if t.b_0 & 1 != 0);
            let ls = w.obj(c).data.life_state().unwrap_or(0);
            if running && ls != 2 && ls != 3 {
                out.push(c);
            }
        }
    }
    out
}

/// The week's `PtrList_free` on the message stacks of [`gangster_msgs_week_owners`] (collected during the turn,
/// `World::week_msg_owners`).
/// Returns the number of records freed.
pub fn gangster_msgs_week_free(owners: &[ObjId], msgs: &mut std::collections::BTreeMap<ObjId, Vec<(ObjId, u8)>>) -> u32 {
    owners.iter().filter_map(|o| msgs.remove(o)).map(|v| v.len() as u32).sum()
}

/// 0x1C part `Gangster_drop_dead_links` 0x4DB5E0: 0x6F9680 (hood step); `PtrList_drop_dead` on the message stack
/// `+0x158` (not saved, empty after a load: not modelled); slot `+0x54` of the squad `+0x114`; `+0xA4` fix-up
/// (the hood-base step skipped it for 0x1C); `+0x154` = 0 when he himself is not alive.
fn gangster_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    hood_fix(w, id, r);
    for h in w.obj(id).child_list("hoods").to_vec() {
        slot54(w, h, r);
    }
    fix_lenient(w, id, "+0xA4", r);
    if state(w, id) != 0 {
        if let Some(t) = link_target(w, id, "+0x154") {
            put(w, id, "+0x154", t, None, r);
        }
    }
}

/// `Hood_week_fix_refs` 0x6F9680 (0x1D): hood-base step, then `+0xC0` and `+0xBC` follow a replaced target.
pub fn hood_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    hoodbase_fix(w, id, r);
    fix_follow_replaced(w, id, "+0xC0", r);
    fix_follow_replaced(w, id, "+0xBC", r);
}

/// The 0x1B pair list `+0xCC` in 0x761170 (EmuCall golden, `crates/sim/tests/msg_stack_golden.rs`): walked in
/// order; a record `{+0 f_0, +4 target, +8 f_8}` whose target is not alive leaves the list (0x763F90: node to the
/// pool, the cursor steps back so nothing is skipped); when the target is replaced, `+4` = `Game_object_by_id` of
/// its id, and when that object is alive the record is appended again at the tail (0x45D270, visited again later:
/// alive, nothing to do). Net: the kept records in order, then the followed ones in walk order. A dropped record's
/// data is lost (the original leaks it). A NULL target would crash the original (it reads `+0x24` unchecked):
/// kept here. Save probe (run 50 d, 525 saves of the install and re/extract/state, 36 pair records): none has a
/// missing target.
pub fn pairs_fix(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    let ObjData::T1B(p) = &w.obj(id).data else { return };
    let n = p.pairs.len();
    if n == 0 {
        return;
    }
    let target = |k: usize| {
        w.obj(id).links.iter().find(|l| l.field == "pairs.+4" && l.at[0] == k as u32).map(|l| l.target)
    };
    let mut kept: Vec<(usize, Option<Ref>)> = Vec::new();
    let mut moved: Vec<(usize, Option<Ref>)> = Vec::new();
    for k in 0..n {
        let t = target(k);
        let Some(Ref::To(o)) = t else {
            kept.push((k, t));
            continue;
        };
        match state(w, o) {
            0 => kept.push((k, t)),
            STATE_REPLACED => match lookup_self(w, o).filter(|&s| state(w, s) == 0) {
                Some(s) => {
                    moved.push((k, Some(Ref::To(s))));
                    r.list_followed += 1;
                }
                None => r.list_dropped += 1,
            },
            _ => r.list_dropped += 1,
        }
    }
    if moved.is_empty() && kept.len() == n {
        return;
    }
    kept.extend(moved);
    let o = w.obj_mut(id);
    let ObjData::T1B(p) = &mut o.data else { return };
    let old = std::mem::take(&mut p.pairs);
    p.pairs = kept.iter().map(|&(k, _)| old[k].clone()).collect();
    o.links.retain(|l| l.field != "pairs.+4");
    for (j, (_, t)) in kept.into_iter().enumerate() {
        if let Some(t) = t {
            o.links.push(crate::world::Link { field: "pairs.+4", at: [j as u32, 0, 0], target: t });
        }
    }
}

/// Vtable slot `+0x54` of `id` by class (object_lifecycle.md table). Gangs, police and FBI have their own entry
/// points in `fix_refs` (they also walk lists outside this module); here a gang gets only its hood-base step.
pub fn slot54(w: &mut World, id: ObjId, r: &mut PeopleFix) {
    if id.index() >= w.objects.len() || w.is_removed(id) {
        return;
    }
    r.objects += 1;
    match w.obj(id).class {
        Class::Actor => actor_fix(w, id, r),
        Class::Civilian | Class::T15 | Class::T16 | Class::T18 | Class::T19 | Class::T24 | Class::T20 => {
            civilian_fix(w, id, r)
        }
        Class::T21 | Class::T22 => civilian_fix(w, id, r),
        Class::T11 | Class::T13 => officer_fix(w, id, r),
        Class::T12 => leader_fix(w, id, "+0xBC", "+0xC0", r),
        Class::T14 => leader_fix(w, id, "+0xB8", "+0xBC", r),
        Class::T1A => {
            hoodbase_fix(w, id, r);
            fix_lenient(w, id, "+0xF4", r);
        }
        Class::T1B => {
            // 0x761170: hood-base step; list +0xAC: not alive → removed (0x523E30), replaced → successor appended
            // when alive (`List_add_unique`); then the pair list +0xCC ([`pairs_fix`]).
            hoodbase_fix(w, id, r);
            let l = crate::fix_refs::id_list_fix(w, id, "+0xAC", 0, false, false);
            r.list_dropped += l.dropped;
            r.list_followed += l.followed;
            pairs_fix(w, id, r);
        }
        Class::Hood => hood_fix(w, id, r),
        Class::T1C => gangster_fix(w, id, r),
        Class::T1F => {
            // 0x49B410: the 0x1C step, then lists +0x1A0, +0x1E0, +0x1C0 (= hoods_a, hoods_b, type1c: +0x1C0 holds the
            // 0x1C gangsters in 0x6DF710 / 0x48D8F0).
            gangster_fix(w, id, r);
            for f in ["hoods_a", "hoods_b", "type1c"] {
                for m in w.obj(id).child_list(f).to_vec() {
                    slot54(w, m, r);
                }
            }
        }
        Class::T23 => {
            // 0x6F0AE0: civilian step, then slot +0x54 of each member (+0x7C, type 0x19: civilian step).
            civilian_fix(w, id, r);
            for m in w.obj(id).child_list("members").to_vec() {
                slot54(w, m, r);
            }
        }
        Class::Gang => hoodbase_fix(w, id, r),
        _ => r.objects -= 1,
    }
}

#[cfg(test)]
mod freed_event_tests {
    use super::*;
    use crate::world::Class;

    /// A detective whose event was deleted (a pending duplicate) still holds the pointer; the next fix reads the freed
    /// event as it was and re-finds the live event with its id, so he keeps an event (measured against the original:
    /// the detectives of deleted duplicate events kept the surviving event of the same id). Skipped without a save
    /// that has such a detective.
    #[test]
    fn detective_of_a_deleted_duplicate_moves_to_the_event_with_the_same_id() {
        let Ok(game) = formats::GameDir::locate(&[]) else { return };
        let Ok(tables) = formats::tables::Tables::load(&game) else { return };
        let Ok(rd) = std::fs::read_dir(game.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let mut w = World::from_save(save, tables.clone()).after_game_load();
            let Some(police) = w.lists.t21 else { continue };
            let found = w.obj(police).child_list("type12.2").iter().copied().find_map(|d| {
                let ev = link_target(&w, d, "+0xC0")?;
                let live = state(&w, d) == 0 && link_target(&w, d, "+0x8C").is_some();
                let ok = matches!(&w.obj(ev).data, ObjData::CrimeEvent(c) if c.bits_14a & 0x1F != 3);
                (live && ok).then_some((d, ev))
            });
            let Some((d, ev)) = found else { continue };
            // a second event with the same id takes the first one's place in the list, the first one is deleted
            let data = w.obj(ev).data.clone();
            let twin = w.add_object(Class::CrimeEvent, data, Some((police, "events")));
            w.obj_mut(police).children.iter_mut().find(|c| c.field == "events").unwrap().ids.retain(|&x| x != ev);
            w.removed.insert(ev);
            w.reindex();
            slot54(&mut w, d, &mut PeopleFix::default());
            assert_eq!(link_target(&w, d, "+0xC0"), Some(twin));
            return;
        }
    }
}
