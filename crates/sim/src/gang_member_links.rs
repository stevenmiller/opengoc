// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gang_fix_member_links` 0x6DF710 (this = gang boss; run once per computer gang in the week-processing screen,
//! before `Gang_ai_power`, docs/systems/weekly_stubs.md). Helper "run9_weekly", 2026-10-28. No random numbers.
//!
//! Every member of the gang's people lists gets `+0x74` = the gang; the lieutenants' squads also get `+0xC0` = their
//! lieutenant (only for the lieutenants of `+0xFC`); every member that is not alive (any state bit of `+0x24`
//! bits 27–29) is taken out of its list and removed from the world (vtable `+8`: `actions::retire`, life state 3,
//! game list `+0x24`; the object is not freed, so routes / links that still name it stay valid until the weekly
//! fix drops them, and it is saved in chunk 15. Run 14: was `remove_object`, which made the soak's save round trip
//! lose an officer route `+0x1C` to a dying hood, sds.02 week 2). The lists, in order:
//!
//! 1. lieutenants `+0xFC` (`t1f_a`): each one's squad `+0x114` (`hoods`) and `+0x1A0` (`hoods_a`): `+0xC0` = L,
//!    `+0x74` = gang, dead → removed; his gangsters `+0x1C0` (`type1c`): their squads `+0x114` the same (`+0xC0` = the
//!    **lieutenant**), then the gangster `+0xC0` = L, `+0x74` = gang, dead → vtable `+0x158` (0x4D9720: his hoods to
//!    the gang's pool `+0x13C`), out of the list (0x4A24D0), removed; then L `+0x74` = gang, dead → vtable `+0x158`
//!    (0x48D8F0 `release_squad`), out of `+0xFC` (0x4A2910), removed. L's list `+0x1E0` (`hoods_b`) is **not**
//!    visited.
//! 2. lieutenants `+0x11C` (`t1f_b`): the same without any `+0xC0`.
//! 3. pool `+0x15C` (`hoods_b`): `+0x74`, dead → removed.
//! 4. gangsters `+0x1BC` (`t1c`): `+0x74`, dead → out of the list and removed (no vtable `+0x158`: his squad goes
//!    with him).
//! 5. candidates `+0x27C` (`any`): dead → removed (0x4A8430), `+0x74` untouched.
//! 6. pool `+0x13C` (`hoods_a`): `+0x74`, dead → removed.
//!
//! The list names follow the saved lists' offsets (`world/build.rs`); `+0x1C0` holding the gangsters fixes the
//! 0x1F mapping (`+0x1A0` hoods_a, `+0x1C0` type1c, `+0x1E0` hoods_b, as `actions::release_squad`).

use crate::fix_refs::state;
use crate::patrol::officer::set_link;
use crate::world::{ObjId, World};

/// What one [`gang_fix_member_links`] changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemberLinks {
    /// `+0x74` / `+0xC0` links written with a new value.
    pub gang_set: u32,
    pub lieutenant_set: u32,
    /// Members removed from the world (not alive).
    pub removed: u32,
    /// Of those, gangsters / lieutenants whose squads went to the pool first (vtable `+0x158`).
    pub released: u32,
}

fn link(w: &World, o: ObjId, f: &str) -> Option<ObjId> {
    w.obj(o).links.iter().find(|l| l.field == f && l.at == [0; 3]).and_then(|l| l.target.obj())
}

fn set(w: &mut World, o: ObjId, f: &'static str, t: ObjId) -> bool {
    if link(w, o, f) == Some(t) {
        return false;
    }
    set_link(w, o, f, Some(t));
    true
}

fn gone(w: &World, o: ObjId) -> bool {
    o.index() >= w.objects.len() || w.is_removed(o)
}

/// One plain member: `+0xC0` = `lt` (when given), `+0x74` = `g`, removed when not alive.
fn member(w: &mut World, g: ObjId, lt: Option<ObjId>, h: ObjId, r: &mut MemberLinks) {
    if gone(w, h) {
        return;
    }
    if let Some(l) = lt {
        r.lieutenant_set += u32::from(set(w, h, "+0xC0", l));
    }
    r.gang_set += u32::from(set(w, h, "+0x74", g));
    if state(w, h) != 0 {
        crate::actions::retire(w, h);
        r.removed += 1;
    }
}

/// The lieutenant loops 1 / 2 (`with_c0` for `+0xFC`).
fn lieutenants(w: &mut World, g: ObjId, field: &str, with_c0: bool, r: &mut MemberLinks) {
    for l in w.obj(g).child_list(field).to_vec() {
        if gone(w, l) {
            continue;
        }
        let lt = with_c0.then_some(l);
        for f in ["hoods", "hoods_a"] {
            for h in w.obj(l).child_list(f).to_vec() {
                member(w, g, lt, h, r);
            }
        }
        for c in w.obj(l).child_list("type1c").to_vec() {
            if gone(w, c) {
                continue;
            }
            for h in w.obj(c).child_list("hoods").to_vec() {
                member(w, g, lt, h, r);
            }
            if let Some(l) = lt {
                r.lieutenant_set += u32::from(set(w, c, "+0xC0", l));
            }
            r.gang_set += u32::from(set(w, c, "+0x74", g));
            if state(w, c) != 0 {
                crate::actions::gangster_hoods_to_pool(w, g, c);
                crate::actions::retire(w, c);
                r.removed += 1;
                r.released += 1;
            }
        }
        r.gang_set += u32::from(set(w, l, "+0x74", g));
        if state(w, l) != 0 {
            crate::actions::release_squad(w, g, l);
            crate::actions::retire(w, l);
            r.removed += 1;
            r.released += 1;
        }
    }
}

/// `Gang_fix_member_links` 0x6DF710 on gang boss `g` (see the module notes).
pub fn gang_fix_member_links(w: &mut World, g: ObjId) -> MemberLinks {
    // the hoods a squad's leader pick replaced (`order_run::make_gangster`) reach game list `+0x24` here
    crate::actions::flush_retired(w);
    let mut r = MemberLinks::default();
    lieutenants(w, g, "t1f_a", true, &mut r);
    lieutenants(w, g, "t1f_b", false, &mut r);
    for h in w.obj(g).child_list("hoods_b").to_vec() {
        member(w, g, None, h, &mut r);
    }
    for c in w.obj(g).child_list("t1c").to_vec() {
        member(w, g, None, c, &mut r);
    }
    for c in w.obj(g).child_list("any").to_vec() {
        if !gone(w, c) && state(w, c) != 0 {
            // 0x4A8430 (out of the list), then vtable +8 like the others
            crate::actions::retire(w, c);
            r.removed += 1;
        }
    }
    for h in w.obj(g).child_list("hoods_a").to_vec() {
        member(w, g, None, h, &mut r);
    }
    r
}
