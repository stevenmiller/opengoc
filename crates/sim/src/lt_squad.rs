// SPDX-License-Identifier: GPL-3.0-or-later
//! The lieutenant's squad list `+0x1A0` (`hoods_a` of a type-0x1F object) as the original keeps it during street
//! orders (run 30 piece G, docs/systems/lt_squad.md).
//!
//! The World gives every person one owner list. The original's lists are plain pointer lists, and the street-order
//! code (`0x6DA6D0` / `0x6DA370`, the meeting regroup `0x4DC340`, the street-order marker slots, the gangster /
//! lieutenant die slots reached from it) **never takes a hood out of his lieutenant's `+0x1A0`**:
//! - a hood that joins a street squad (a leader's `+0x114`) stays in `+0x1A0` at his place (emulator: every
//!   `run25_marker` case; `s1_aa`: 13b8 and 18dd in 1864's `+0x114` and `+0x1A0`);
//! - a hood made a gangster or a plain hood again (`Gangster_from_hood` 0x4D9C20 / `Hood_copy_from_gangster`
//!   0x6F8B60, the old object retired by vtable `+8`) stays there as the retired copy (life state 3, `+0x24` =
//!   0x18000000), in front of the gangsters `+0x1C0`, so the id lookup 0x664E30 (0x49A470) finds the copy first;
//! - `List_add_unique` back into `+0x1A0` (a hood leaving the marker) does not move him.
//!
//! [`keep`] runs a street-order step and then puts every entry the step took out of a lieutenant's `hoods_a` back
//! at its place (not as its owner: the entry is a second membership, the person stays owned by his squad leader's
//! `hoods`, or by nobody when retired). Readers that walk `hoods_a` then see what the original's walks see: the
//! lieutenant's tick 0x496DF0 ticks those hoods once more, and `Lieutenant_week` 0x48E140 runs the weekly
//! (`HoodBase_week` 0x460300) on every entry: a retired copy has no gang (`+0x74` = 0, vt `+8`) and gets the
//! civilian weekly 0x5D1EC0 (one entrance draw, life state cleared: he is alive again, in `+0x1A0` next to the new
//! hood copy of the gangster, emulator `lt_week`).

use crate::world::{Class, ObjId, World};

/// Every lieutenant (type 0x1F) of every gang with his `hoods_a`.
pub fn snapshot(w: &World) -> Vec<(ObjId, Vec<ObjId>)> {
    let mut out = Vec::new();
    for g in &w.gangs {
        for f in ["t1f_a", "t1f_b"] {
            for &lt in w.obj(g.boss).child_list(f) {
                if w.obj(lt).class == Class::T1F && !w.is_removed(lt) {
                    out.push((lt, w.obj(lt).child_list("hoods_a").to_vec()));
                }
            }
        }
    }
    out
}

/// Puts the entries of `snap` back: each lieutenant's `hoods_a` becomes his old entries in their old order (also
/// those taken out since), then the entries added since that were not there before.
pub fn restore(w: &mut World, snap: Vec<(ObjId, Vec<ObjId>)>) {
    for (lt, old) in snap {
        if w.is_removed(lt) {
            continue;
        }
        let now = w.obj(lt).child_list("hoods_a").to_vec();
        if now == old {
            continue;
        }
        let mut ids: Vec<ObjId> = old.iter().copied().filter(|&h| !w.is_removed(h)).collect();
        ids.extend(now.iter().copied().filter(|h| !old.contains(h)));
        let o = w.obj_mut(lt);
        match o.children.iter_mut().find(|c| c.field == "hoods_a") {
            Some(c) => c.ids = ids,
            None => o.children.push(crate::world::ChildList { field: "hoods_a", ids }),
        }
    }
}

/// Runs `f` (a street-order step) and keeps every lieutenant's `+0x1A0` entries, see the module doc.
pub fn keep<R>(w: &mut World, f: impl FnOnce(&mut World) -> R) -> R {
    let snap = snapshot(w);
    let r = f(w);
    restore(w, snap);
    r
}

/// `h` out of every lieutenant's `hoods_a` (a `List_remove` on `+0x1A0` inside a step run by [`keep`]).
pub fn remove(w: &mut World, h: ObjId) {
    for (lt, ids) in snapshot(w) {
        if ids.contains(&h) {
            if let Some(c) = w.obj_mut(lt).children.iter_mut().find(|c| c.field == "hoods_a") {
                c.ids.retain(|&x| x != h);
            }
        }
    }
}

/// The weekly virtual `+0x50` of a `+0x1A0` entry (`Lieutenant_week` 0x48E140 step 3): `HoodBase_week` 0x460300
/// with a gang `+0x74` ([`crate::takings::member_week`]); without one (a retired copy: vt `+8` cleared `+0x74`)
/// the civilian weekly 0x5D1EC0 ([`crate::objects_week::hood_week_no_gang`]: one entrance draw, a new home when it
/// fails, life state 0 — the copy is alive again; emulator `lt_week`). Needs the data-file tables (`World::assets`)
/// for the no-gang branch; without them that entry is skipped. An entry nobody owns (the copy) is owned by `lt`'s
/// `hoods_a` afterwards: from now on it is an ordinary squad entry (later moves take it out of `+0x1A0`).
pub fn entry_week(w: &mut World, lt: ObjId, h: ObjId, out: &mut crate::takings::Booked) {
    if w.obj(h).link("+0x74").and_then(crate::world::Ref::obj).is_some() {
        crate::takings::member_week(w, h, out);
        return;
    }
    if w.assets.is_none() {
        return;
    }
    if let Some(k) = w.person_kit() {
        crate::objects_week::hood_week_no_gang(w, h, &k.map, &k.territory);
    }
    if w.obj(h).owner.is_none() {
        w.obj_mut(h).owner = Some((lt, "hoods_a"));
    }
}

/// Whether `h` is an entry of lieutenant `lt`'s `+0x1A0` that he does not own (a street-squad hood or a retired
/// copy, see the module doc).
pub fn kept(w: &World, lt: ObjId, h: ObjId) -> bool {
    w.obj(lt).child_list("hoods_a").contains(&h) && w.obj(h).owner != Some((lt, "hoods_a"))
}

/// Every squad list of the gangs' lieutenants that holds `id` (run 31 A): each lieutenant's `hoods` (`+0x114`),
/// `hoods_a` (`+0x1A0`), `hoods_b` (`+0x1E0`), `type1c` (`+0x1C0`) and each of his gangsters' `hoods`, with the index.
pub fn memberships(w: &World, id: ObjId) -> Vec<(ObjId, &'static str, usize)> {
    let mut out = Vec::new();
    for (lt, _) in snapshot(w) {
        let mut owners = vec![(lt, ["hoods", "hoods_a", "hoods_b", "type1c"].as_slice())];
        for &c in w.obj(lt).child_list("type1c") {
            owners.push((c, ["hoods"].as_slice()));
        }
        for (o, fields) in owners {
            for c in w.obj(o).children.iter().filter(|c| fields.contains(&c.field)) {
                if let Some(i) = c.ids.iter().position(|&x| x == id) {
                    out.push((o, c.field, i));
                }
            }
        }
    }
    out
}

/// Runs `f`, a removal that found `id` in the squad list `from` (the original's `List_remove` on that list, then
/// vt `+8` / `+0x108`: `Lieutenant_kill_member` 0x48D1A0, 0x48D5A0 / 0x4D94F0 of `Gang_remove_member`), and
/// keeps `id` in every other squad list he was in ([`memberships`], at his place, not as its owner): the
/// original's lists are plain pointer lists, a street-squad hood is in his leader's `+0x114` and his lieutenant's
/// `+0x1A0` at once (module doc), and only the list he is found in loses him. `id` leaves `from` in any case.
pub fn remove_from<R>(w: &mut World, id: ObjId, from: (ObjId, &'static str), f: impl FnOnce(&mut World) -> R) -> R {
    let before = memberships(w, id);
    let r = f(w);
    for (o, field, i) in before {
        if (o, field) == from || w.is_removed(o) || w.is_removed(id) {
            continue;
        }
        let ob = w.obj_mut(o);
        match ob.children.iter_mut().find(|c| c.field == field) {
            Some(c) if !c.ids.contains(&id) => c.ids.insert(i.min(c.ids.len()), id),
            Some(_) => {}
            None => ob.children.push(crate::world::ChildList { field, ids: vec![id] }),
        }
    }
    if let Some(c) = w.obj_mut(from.0).children.iter_mut().find(|c| c.field == from.1) {
        c.ids.retain(|&x| x != id);
    }
    r
}
