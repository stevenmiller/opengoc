// SPDX-License-Identifier: GPL-3.0-or-later
//! The hood-list weeklies of `Gang_week_update` 0x6CFB30 and the lieutenant week 0x48E140 (helper run10_ltweek,
//! docs/systems/gang_member_week.md). Code-read from the decompile (`re/notes/decomp/FUN_0048e140.c`) and the
//! disassembly (the list each append goes to: `ECX` of `0x45C670` / `0x45C970` / `0x4A2910`).
//!
//! Gang lists, in the order of 0x6CFB30: pool `+0x13C` (alive → weekly, dying → removed), candidates `+0x27C`
//! (`gang_week_update::candidates_week`), jail `+0x15C`, lieutenants `+0xFC` / `+0x11C` ([`lieutenant_week`]), gangsters `+0x1BC`.

use super::{gangster_week, lieutenant_booking, member_week, Booked};
use crate::actions::{attach, convert_to_hood, detach, gangster_hoods_to_pool, release_squad, retire};
use crate::world::{Class, ObjData, ObjId, Ref, World};

/// What the lieutenant week / gang-list weeklies did (for reports, soak logs and tests).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LtCounts {
    pub lieutenants: u32,
    /// Lieutenants removed (dying), jailed (arrested → hood copy in the gang's `+0x15C`), turned gangster (business).
    pub died: u32,
    pub jailed: u32,
    pub to_gangster: u32,
    /// Squad gangsters `+0x1C0` / gang gangsters `+0x1BC` turned back into plain hoods.
    pub gangsters_to_hood: u32,
    /// Squad gangsters with a business moved to the gang's `+0x1BC`.
    pub gangsters_kept: u32,
    /// Plans `+0x200` dropped (person dead, empty block grid / too few men, or the plan check failing).
    pub plans_dropped: u32,
    /// Hoods released from the gang's `+0x15C` into the pool; hoods moved from a squad to `+0x15C`.
    pub freed: u32,
    pub to_jail: u32,
    /// Dying members removed from the pool.
    pub removed: u32,
    /// Not modelled branches: the stubs of the lieutenant report virtual `+0x160` (0x49B700) plan walk, vehicle
    /// weekly branches `sim::vehicle_week` does not model.
    pub stubs: u32,
    /// Squad walks `+0x1A0` cut short after a hood who left the gang (BUGS.md GW6).
    pub squad_walks_cut: u32,
}

pub(super) fn next_weekly_member_index(list: &[ObjId], index: usize, member: ObjId, fix_gw6: bool) -> Option<usize> {
    if list.get(index) == Some(&member) {
        Some(index + 1)
    } else if fix_gw6 || index == 0 {
        Some(index)
    } else {
        None
    }
}

thread_local! {
    static TRACE: std::cell::RefCell<Option<Vec<(String, u32)>>> = const { std::cell::RefCell::new(None) };
}

/// Starts recording the seed at the phase points of [`gang_lists_week`] / [`lieutenant_week`] (draw-count tests).
#[doc(hidden)]
pub fn trace_start() {
    TRACE.with(|t| *t.borrow_mut() = Some(Vec::new()));
}

/// The recorded `(phase, seed after it)` points; stops recording.
#[doc(hidden)]
pub fn trace_take() -> Vec<(String, u32)> {
    TRACE.with(|t| t.borrow_mut().take().unwrap_or_default())
}

fn mark(w: &World, what: impl FnOnce() -> String) {
    TRACE.with(|t| {
        if let Some(v) = t.borrow_mut().as_mut() {
            v.push((what(), w.rng.seed));
        }
    });
}

fn life(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.life_state().unwrap_or(0)
}

fn flags(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.hood_base().map_or(0, |h| h.flags)
}

fn arrested(w: &World, id: ObjId) -> bool {
    flags(w, id) & 0x80 != 0
}

/// Gang index byte 0xF: not in a gang (`Gang_remove_member` left him).
fn no_gang(w: &World, id: ObjId) -> bool {
    flags(w, id) & 0x1F == 0xF || w.obj(id).link("+0x74").and_then(Ref::obj).is_none()
}

fn owned_by(w: &World, id: ObjId, owner: ObjId, field: &str) -> bool {
    !w.is_removed(id) && w.obj(id).owner.is_some_and(|(o, f)| o == owner && f == field)
}

fn drop_links(w: &mut World, id: ObjId, fields: &[&str]) {
    w.obj_mut(id).links.retain(|l| !fields.contains(&l.field));
}

/// `List_remove` + vt `+8`: retired (life state 3, into game list `+0x24`), not freed ([`retire`]).
fn delete(w: &mut World, id: ObjId) {
    retire(w, id);
}

/// The current order `+0x54` freed (the queued list kept).
fn free_current_order(w: &mut World, id: ObjId) {
    if let Some(c) = w.obj_mut(id).data.civilian_mut() {
        c.base.route = None;
    }
    w.obj_mut(id).links.retain(|l| !l.field.starts_with("route."));
}

static FIX_GW10: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GW10 fix (docs/BUGS.md): a gang gangster `+0x1BC` that is dropped in the gang weekly (no business, or
/// dying) hands his own `+0x114` hoods to the gang's pool `+0x13C` (the original leaves them in his list).
pub fn set_fix_gw10(on: bool) {
    FIX_GW10.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn fix_gw10() -> bool {
    FIX_GW10.load(std::sync::atomic::Ordering::Relaxed)
}

/// The original's gang +0x1BC replacement copy is added back to the same gang before its virtual +0x50. Keep the
/// gang pointer even when a stale/dead source entry has already lost its saved +0x74 link.
fn gangster_to_pool_hood(w: &mut World, g: ObjId, c: ObjId) -> Option<ObjId> {
    let h = crate::actions::convert_to_hood(w, c)?;
    drop_links(w, h, &["+0xBC", "+0xC0"]);
    crate::patrol::officer::set_link(w, h, "+0x74", Some(g));
    attach(w, h, g, "hoods_a");
    Some(h)
}

/// A second lieutenant of a street order (docs/BUGS.md GQ7) goes back from the squad `+0x114` to the gang's lieutenants
/// `+0xFC`, where the original still has him: the World's one owner list took him out for the week. The weeklies below
/// put every squad member into a lieutenant's hoods `+0x1A0`, which a save can only hold as plain hoods.
///
/// He goes back to his old place: the original's `+0xFC` is the same from the order to the next week (0x6DA6D0 with two
/// lieutenants in four campaigns of the original program). Lieutenants hired since stand after him, as they were added.
fn second_lieutenants_home(w: &mut World, g: ObjId) {
    let order = w.lieutenant_order.remove(&g).unwrap_or_default();
    let mut leaders: Vec<ObjId> = Vec::new();
    for f in ["t1f_a", "t1f_b", "t1c"] {
        for &l in w.obj(g).child_list(f) {
            leaders.push(l);
            leaders.extend(w.obj(l).child_list("type1c"));
        }
    }
    for l in leaders {
        for m in w.obj(l).child_list("hoods").to_vec() {
            if w.obj(m).class == Class::T1F && owned_by(w, m, l, "hoods") {
                attach(w, m, g, "t1f_a");
                if let Some(n) = order.iter().position(|&x| x == m) {
                    let list = w.obj_mut(g).children.iter_mut().find(|c| c.field == "t1f_a").unwrap();
                    list.ids.retain(|&x| x != m);
                    let at = list.ids.iter().rposition(|x| order[..n].contains(x)).map_or(0, |k| k + 1);
                    list.ids.insert(at, m);
                }
                drop_links(w, m, &["+0xBC"]);
                crate::patrol::officer::set_link(w, m, "+0xC0", Some(m));
            }
        }
    }
}

/// The hood-list weeklies of `Gang_week_update` 0x6CFB30 for gang `i` (with the business takings).
pub fn gang_lists_week(w: &mut World, i: usize, fix_stale_skim: bool, fix_gw6: bool, out: &mut Booked) {
    let g = w.gangs[i].boss;
    second_lieutenants_home(w, g);
    // pool +0x13C: alive → vt +0x50 (HoodBase_week), else List_remove 0x4A1740 + vt +8
    for h in w.obj(g).child_list("hoods_a").to_vec() {
        if !owned_by(w, h, g, "hoods_a") {
            continue;
        }
        if life(w, h) == 0 {
            member_week(w, h, out);
        } else {
            out.lt.removed += 1;
            delete(w, h);
        }
    }
    mark(w, || "pool".into());
    // candidates +0x27C: re-resolved by id (0x664E30), vt +0x50 on the live ones (sim::gang_week_update)
    crate::gang_week_update::candidates_week(w, i, out);
    mark(w, || "candidates".into());
    // jail +0x15C: current order freed; life state 1 → 0; alive and not arrested → out to the pool (`List_add_unique2`
    // 0x45C670 with ECX = gang + 0x13C, 0x6D0D84) and vt +0x50; dying → removed
    for h in w.obj(g).child_list("hoods_b").to_vec() {
        if !owned_by(w, h, g, "hoods_b") {
            continue;
        }
        free_current_order(w, h);
        if life(w, h) == 1 {
            if let Some(a) = w.obj_mut(h).data.actor_mut() {
                a.bits_24b = 0;
            }
        }
        if life(w, h) == 0 {
            if !arrested(w, h) {
                attach(w, h, g, "hoods_a");
                out.lt.freed += 1;
                member_week(w, h, out);
            }
        } else {
            out.lt.removed += 1;
            delete(w, h);
        }
    }
    mark(w, || "jail".into());
    for f in ["t1f_a", "t1f_b"] {
        for l in w.obj(g).child_list(f).to_vec() {
            if owned_by(w, l, g, f) {
                lieutenant_week(w, i, l, fix_stale_skim, fix_gw6, out);
            }
        }
    }
    mark(w, || "lieutenants".into());
    // gangsters +0x1BC: no business, or life state 2 / 3 → removed (0x4A24D0), a plain hood copy (0x6F8B60) with
    // +0xBC = +0xC0 = 0 into the pool and its vt +0x50; else Gangster_week 0x4C3AA0
    for c in w.obj(g).child_list("t1c").to_vec() {
        if !owned_by(w, c, g, "t1c") {
            continue;
        }
        let running = matches!(&w.obj(c).data, ObjData::T1C(t) if t.b_0 & 1 != 0);
        let ls = life(w, c);
        if !running || ls == 2 || ls == 3 {
            // His own +0x114 hoods: the 0x1C's vt +8 (0x4E05D0: order lists +0x88 / +0x140, current order +0x54,
            // `PtrList_free` +0x158, 0x6F98F0) leaves them in his list, so they drop out of the gang's lists (bug
            // GW10); the fix puts them in the pool as `Gangster_hoods_to_pool` 0x4D9720 would. Latent (run 49 c2):
            // a +0x1BC gangster never has a squad (Lieutenant_week empties +0x114 before 0x45C970; 0x4D9E10 frees it).
            if fix_gw10() {
                gangster_hoods_to_pool(w, g, c);
            }
            if let Some(h) = gangster_to_pool_hood(w, g, c) {
                out.lt.gangsters_to_hood += 1;
                member_week(w, h, out);
            }
        } else {
            gangster_week(w, i, c, fix_stale_skim, fix_gw6, out);
        }
    }
    mark(w, || "gangsters".into());
}

/// 0x48E25F clears the signed schedule count, including a loaded absent-array marker.
fn clear_week_slots<T>(slots: &mut Vec<T>, slots_none: &mut bool) {
    slots.clear();
    *slots_none = false;
}

#[cfg(test)]
mod schedule_tests {
    #[test]
    fn weekly_schedule_reset_clears_negative_count_marker() {
        let mut slots: Vec<u8> = Vec::new();
        let mut absent = true;
        super::clear_week_slots(&mut slots, &mut absent);
        assert!(slots.is_empty());
        assert!(!absent, "week reset stores an empty schedule rather than an absent schedule");
        slots.extend([1, 2]);
        super::clear_week_slots(&mut slots, &mut absent);
        assert!(slots.is_empty());
        assert!(!absent);
    }
}

/// Lieutenant week 0x48E140 (0x1F vt `+0x50`) of lieutenant `l` of gang `i`.
pub fn lieutenant_week(w: &mut World, i: usize, l: ObjId, fix_stale_skim: bool, fix_gw6: bool, out: &mut Booked) {
    let g = w.gangs[i].boss;
    out.lt.lieutenants += 1;
    // 0x5148F0, then vt +0x160 (0x49B700: tick::order_report; its plan walk counted as stubs)
    let mut st = crate::tick::people::Stubs::default();
    crate::tick::order_report::lieutenant_report_orders(w, &mut st, l);
    w.lt_flags_clear(l); // +0x17A = +0x280 = 0 (world/lt_flags.rs)
    mark(w, || {
        let o = w.obj(l);
        format!(
            "lt {} report squad {} 1e0 {} 114 {} 1c0 {} cars {}",
            l.index(),
            o.child_list("hoods_a").len(),
            o.child_list("hoods_b").len(),
            o.child_list("hoods").len(),
            o.child_list("type1c").len(),
            o.child_list("vehicles").len()
        )
    });
    out.lt.stubs += st.0.values().sum::<u64>() as u32;
    // the week copies +0x258 and the schedule +0x248 freed, +0x240 / +0x244 = 0, +0x27C = 0, +0x280 = 0
    if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
        t.plans_b.clear();
        clear_week_slots(&mut t.slots, &mut t.slots_none);
        t.f_244 = 0;
        t.f_27c = 0;
    }
    w.obj_mut(l).links.retain(|x| !x.field.starts_with("plans_b.") && !x.field.starts_with("slots."));
    // `+0x138` and `+0x13C` are zeroed first, whether or not the booking follows (0x48E140: the stores before the
    // life / arrest test; a lieutenant who is dying or arrested keeps neither last week's sum nor his skim)
    if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
        t.base.f_138 = 0;
        t.base.f_13c = 0;
    }
    // first takings booking (not dying, not arrested): +0x138 = the sum, no cash
    if life(w, l) == 0 && !arrested(w, l) {
        lieutenant_booking(w, i, l, true, false, out);
    }
    mark(w, || "  booking".into());
    // squad +0x1A0: vt +0x50 on every entry, also the street-squad hoods and retired copies it keeps
    // (crate::lt_squad; a hood of his own +0x114 gets the weekly again below, as in the original).
    // Run 34 I, BUGS.md GW6: the walk (0x48E3A0..0x48E3FE) keeps the called entry's node in EBX and goes on with its
    // `next` (0x48E3D6); a hood who leaves the gang in his weekly (`Gang_remove_member` 0x6D87A0) is taken out of
    // +0x1A0 and his node, now in the list's free pool, has `next` = 0, so the walk ends after him and the hoods
    // behind him get no weekly (no wage, no leave test). A removed first entry is followed (the list's cursor goes
    // to the new head, advance flag cleared). Emulator: save A gang 1, lieutenant 0x14D1's walk stops after 0x1654
    // (Q probe 0x48E3C5); 0x1847 / 0x1946 keep their gang.
    let mut k = 0usize;
    while let Some(&h) = w.obj(l).child_list("hoods_a").get(k) {
        if !w.is_removed(h) {
            crate::lt_squad::entry_week(w, l, h, out);
        }
        match next_weekly_member_index(w.obj(l).child_list("hoods_a"), k, h, fix_gw6) {
            Some(next) => k = next,
            None => {
                out.lt.squad_walks_cut += 1;
                break;
            }
        }
    }
    // +0x1E0: current order freed; not arrested → out of +0x1E0, into +0x1A0 unless not in a gang, +0xBC = 0, vt +0x50
    for h in w.obj(l).child_list("hoods_b").to_vec() {
        if !owned_by(w, h, l, "hoods_b") {
            continue;
        }
        free_current_order(w, h);
        if !arrested(w, h) {
            if no_gang(w, h) {
                detach(w, h);
            } else {
                attach(w, h, l, "hoods_a");
            }
            drop_links(w, h, &["+0xBC"]);
            member_week(w, h, out);
        }
    }
    // the rest of +0x1E0 (arrested) → the gang's +0x15C, +0xC0 = +0xBC = 0
    for h in w.obj(l).child_list("hoods_b").to_vec() {
        if owned_by(w, h, l, "hoods_b") {
            attach(w, h, g, "hoods_b");
            drop_links(w, h, &["+0xBC", "+0xC0"]);
            out.lt.to_jail += 1;
        }
    }
    // his own hoods +0x114: vt +0x50, removed, +0xBC = 0; arrested → +0x1E0, else in a gang → +0x1A0 (disassembly
    // 0x48EA37..0x48EA57: `+0x84 & 0x80` → ECX = lieutenant + 0x1E0, else gang byte != 0xF → + 0x1A0). Run 47: was
    // "arrested or in a gang → +0x1A0", so an arrested hood of an arrested lieutenant reached the pool through his
    // squad (emulator, hum2 week end 6: hood 0x16A8 of lieutenant 0x1582, `+0x84` bit 0x80, is not in gang 3's pool
    // `+0x13C` at Gang_ai_turn).
    for h in w.obj(l).child_list("hoods").to_vec() {
        if !owned_by(w, h, l, "hoods") {
            continue;
        }
        member_week(w, h, out);
        if !owned_by(w, h, l, "hoods") {
            continue; // left the gang inside the weekly (Gang_remove_member)
        }
        detach(w, h);
        drop_links(w, h, &["+0xBC"]);
        if arrested(w, h) {
            attach(w, h, l, "hoods_b");
        } else if !no_gang(w, h) {
            attach(w, h, l, "hoods_a");
        }
    }
    mark(w, || "  hoods".into());
    // vehicles +0x220: vt +0x3C(gang +0x2D0) (`Car0D_place_at` 0x5FA380: back to the HQ, 1 draw + the find-stop
    // spiral), vt +0x34 (the vehicle weekly), passenger list +0x28 freed (emulator: 5 draws per car)
    let cars = w.obj(l).child_list("vehicles").to_vec();
    if !cars.is_empty() && !lieutenant_cars_week(w, i, &cars) {
        out.lt.stubs += 1;
    }
    mark(w, || "  vehicles".into());
    // gangsters +0x1C0
    for c in w.obj(l).child_list("type1c").to_vec() {
        if !owned_by(w, c, l, "type1c") {
            continue;
        }
        let was_arrested = arrested(w, c);
        gangster_week(w, i, c, fix_stale_skim, fix_gw6, out);
        detach(w, c);
        // his hoods +0x114: removed, +0xBC = 0; arrested → +0x1E0; in a gang → +0x1A0
        for h in w.obj(c).child_list("hoods").to_vec() {
            if w.is_removed(h) || w.obj(h).owner != Some((c, "hoods")) {
                continue;
            }
            detach(w, h);
            drop_links(w, h, &["+0xBC"]);
            if arrested(w, h) {
                attach(w, h, l, "hoods_b");
            } else if !no_gang(w, h) {
                attach(w, h, l, "hoods_a");
            }
        }
        let running = matches!(&w.obj(c).data, ObjData::T1C(t) if t.b_0 & 1 != 0);
        if !was_arrested && running {
            drop_links(w, c, &["+0xBC", "+0xC0"]);
            attach(w, c, g, "t1c");
            out.lt.gangsters_kept += 1;
            continue;
        }
        let alive = life(w, c) == 0;
        let Some(h) = convert_to_hood(w, c) else { continue };
        drop_links(w, h, &["+0xBC"]); // the copy keeps +0x74 / +0x78 / +0xC0 (0x6F8B60), +0xBC = 0 after
        out.lt.gangsters_to_hood += 1;
        if !alive {
            retire(w, h); // the new copy's vt +8
        } else if was_arrested {
            attach(w, h, l, "hoods_b");
        } else if !no_gang(w, h) {
            attach(w, h, l, "hoods_a");
        }
    }
    mark(w, || "  squad gangsters".into());
    // plans +0x200: person +0x58 dead → dropped; block orders (7, 14, 18; 15 / 19 without a target +0x1C) with an
    // empty grid +0x28 or more men +0x11 than the squad +0x1AC + 1 → dropped (`orders::plan_kept`)
    let squad = w.obj(l).child_list("hoods_a").len() as i32;
    let mut k = 0;
    loop {
        let (id, kind, cells, men) = match &w.obj(l).data {
            ObjData::T1F(t) => match t.plans_a.get(k) {
                Some(p) => (p.f_68 as i32, p.head.f_10, p.head.grid_28.data.iter().map(|b| b.count_ones()).sum::<u32>(), p.head.f_11),
                None => break,
            },
            _ => break,
        };
        let person = crate::plans::world::plan_link(w, l, "plans_a.+0x58", k);
        let dead = person.is_some_and(|p| w.is_removed(p) || life(w, p) != 0);
        let target = crate::plans::world::plan_link(w, l, "plans_a.head", k).is_some();
        let kept = !dead
            && crate::orders::OrderType::from_u8(kind).is_none_or(|t| crate::orders::plan_kept(t, target, cells, men, squad));
        if kept {
            k += 1;
        } else {
            crate::plans::world::remove_plan(w, l, id);
            out.lt.plans_dropped += 1;
        }
    }
    mark(w, || "  plan drops".into());
    // himself
    if life(w, l) != 0 {
        // dying: vt +0x158 (squad to the pool), out of +0xFC / +0x11C, +0x134 = 0, then vt +8.
        if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
            t.base.f_134 = 0;
        }
        release_squad(w, g, l);
        out.lt.died += 1;
        delete(w, l);
        return;
    } else if arrested(w, l) {
        // vt +0x158, out of +0xFC / +0x11C, 0x4C3AA0 on himself, a Hood copy (0x6F8C60, +0xBC = +0xC0 = 0) into
        // the gang's +0x15C, vt +8; +0x134 = 0. vt +8 sets life state 3 (Actor 0x5A3830), so the final booking
        // (inside `(+0x24 & 0x38000000) == 0`) is skipped: no booking here.
        release_squad(w, g, l);
        gangster_week(w, i, l, fix_stale_skim, fix_gw6, out);
        if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
            t.base.f_134 = 0;
        }
        if let Some(h) = convert_to_hood(w, l) {
            drop_links(w, h, &["+0xBC", "+0xC0"]);
            attach(w, h, g, "hoods_b");
        }
        out.lt.jailed += 1;
        return;
    } else if matches!(&w.obj(l).data, ObjData::T1F(t) if t.base.b_0 & 1 != 0) {
        // business: booking with cash, vt +0x158, 0x4C3AA0, a gangster (0x4D9E10) into the gang's +0x1BC, out of
        // +0xFC / +0x11C, vt +8 (life state 3: the final booking is skipped, cash booked once).
        lieutenant_booking(w, i, l, false, true, out);
        release_squad(w, g, l);
        gangster_week(w, i, l, fix_stale_skim, fix_gw6, out);
        to_gangster(w, g, l);
        out.lt.to_gangster += 1;
        return;
    } else {
        gangster_week(w, i, l, fix_stale_skim, fix_gw6, out);
    }
    if !owned_by(w, l, g, "t1f_a") && !owned_by(w, l, g, "t1f_b") {
        return; // left the gang inside the weekly
    }
    mark(w, || {
        let o = w.obj(l);
        let men: Vec<u8> = match &o.data {
            ObjData::T1F(t) => t.plans_a.iter().map(|p| p.head.f_11).collect(),
            _ => vec![],
        };
        format!(
            "  himself squad {} 1e0 {} 114 {} 1c0 {} plans men {:?}",
            o.child_list("hoods_a").len(),
            o.child_list("hoods_b").len(),
            o.child_list("hoods").len(),
            o.child_list("type1c").len(),
            men
        )
    });
    // plan check 0x4917D0 (+0x174); while negative and plans remain: the last plan is dropped
    let mut next = w.order_serial; // global 0x79D59C
    loop {
        crate::draw_probe::mark_obj(0x4917D0, w, l);
        let r = crate::plans::world::check_lieutenant(w, g, l, &mut next);
        mark(w, || format!("  check try {r:?}"));
        let v = match r {
            Ok(v) => v,
            Err(e) => err_code(e),
        };
        let n = match &mut w.obj_mut(l).data {
            ObjData::T1F(t) => {
                t.f_174 = v as u32;
                t.plans_a.len()
            }
            _ => 0,
        };
        if r.is_ok() || n == 0 {
            break;
        }
        let last = match &w.obj(l).data {
            ObjData::T1F(t) => t.plans_a[n - 1].f_68 as i32,
            _ => break,
        };
        crate::plans::world::remove_plan(w, l, last);
        out.lt.plans_dropped += 1;
    }
    w.order_serial = next;
    mark(w, || "  check".into());
    lieutenant_booking(w, i, l, false, true, out);
}

/// The vehicle loop of 0x48E140 on the cars of lieutenant list `+0x220`: each car placed at the gang's HQ `+0x2D0`
/// ([`crate::vehicle_week::place_pool_car`]), its weekly ([`crate::vehicle_week::vehicle_week`]) and its passenger
/// list `+0x28` freed (the car stays). A car with way-points walks them in the find-stop (run 30 B, EmuWeek golden
/// `run30_weekly::leave_and_waypoint_golden`). False when a car took a branch that is not modelled.
fn lieutenant_cars_week(w: &mut World, i: usize, cars: &[ObjId]) -> bool {
    let p = &crate::week::gang_data(w, i).pos_2d0;
    let at = crate::behaviour::Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 };
    // The original's Vehicle_leave_world (0x618CD0) has already released any retired cars' destination marks;
    // include their deferred tile changes before this week's car stop searches.
    let mut map = crate::tick::vehicle_leave::week_map(w);
    let before = map.flags2c_copy();
    let mut full = true;
    for &id in cars {
        if id.index() >= w.objects.len() || w.is_removed(id) {
            continue;
        }
        full &= crate::vehicle_week::place_pool_car(w, &mut map, id, at);
        full &= crate::vehicle_week::vehicle_week(w, &mut map, id);
        w.obj_mut(id).links.retain(|l| l.field != "+0x28");
    }
    let (bw, bh) = (before.blocks_w as i32 * 5, before.blocks_h as i32 * 5);
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark {
                    x: x as i16,
                    y: y as i16,
                    clear: a.flags2c & !b.flags2c,
                    set: b.flags2c & !a.flags2c,
                });
            }
        }
    }
    full
}

fn err_code(e: crate::plans::CheckError) -> i32 {
    use crate::plans::CheckError as E;
    match e {
        E::Time => -1,
        E::Men => -2,
        E::Person => -4,
        E::Bombs => -6,
        E::Money => -7,
        E::Weapons => -12,
        E::Other(c) => c,
    }
}

/// `0x4D9E10`: a gangster 0x1C made from lieutenant `l` (hood part, `+0x134/+0x138/+0x13C`, `+0x150`, routes),
/// appended to the gang's `+0x1BC` (0x45C970); the lieutenant is removed. With a business the home tile's
/// controller becomes the new gangster (tile vt `+0xAC` = `Tile_set_controller` 0x525710, which sets the controller
/// `+0x2C`; run 48 d).
/// Built by `lt_to_gangster::gangster_from_lieutenant` (golden-checked). Not modelled: 0x514990(`+0x158`), vt `+0x9C`.
fn to_gangster(w: &mut World, g: ObjId, l: ObjId) {
    let ObjData::T1F(t) = &w.obj(l).data else { return };
    // head goal of the current order: `GoalList_head` 0x563190 of the order's goal list (`ECX` = order + 0x54, its
    // head `+0x5C`; the goal's kind byte `+5`; disassembly 0x4D9F4A..0x4D9F5D, run 50 d2) = the first saved step
    let p = &t.base.base.base.base.base;
    let head_goal = p.route.as_ref().and_then(|r| r.steps.first()).map(|s| s.kind);
    let anim0 = crate::tick::people::anim_index(&w.tables.actions, p.f_58, 0);
    let c = crate::lt_to_gangster::gangster_from_lieutenant(t, head_goal, anim0);
    let b0 = c.b_0;
    let pos = w.obj(l).data.entity().map(|e| (e.pos.x, e.pos.y));
    // run 50 d6 (decompile of 0x48E140 / 0x4D9E10): the new gangster is built first (0x4D9E10 takes over the
    // business at his position with `Tile_set_controller` 0x525710, which releases the lieutenant as the old 0x1F
    // controller: presence, the gang's grid and tile list, his home `+0x3E/+0x3F` and position go to the HQ), then
    // appended to `+0x1BC` (0x45C970), and only then the lieutenant's vt `+8` runs: his home is the HQ by then, so the
    // Actor part 0x5A3830 finds no tile naming him. (Was: retired first, the tile's `+0x2C` written directly.)
    let new = w.add_object(Class::T1C, ObjData::T1C(Box::new(c)), None);
    // 0x4D9E10 copies the civilian part with the `Civilian_copy` family: only bits 0 and 13-16 of `+0x64`, and the
    // pending message's sender `+0x48` as every person copy does (native Scenario 1 week 18: the new gangster keeps it)
    crate::actions::copy_flags64(w, new);
    // the hood-part copy 0x6F8C60 (called first by 0x4D9E10; its HoodBase copy 0x4614C0) takes the gang `+0x74` and
    // the old gang `+0x78` (sweep 430, seed 435 week 18: a lieutenant hired from another gang's leavers and made a
    // gangster here keeps the old gang in the native save; the port's copy had none). 0x4D9E10 zeroes `+0xBC`; the
    // `+0xC0` copied by 0x6F8C60 is saved as none in that native save, so it is not taken here (TODO(verify) where it
    // is cleared).
    let links = crate::actions::copied_links(w, l, &["+0x74", "+0x78"]);
    w.obj_mut(new).links.extend(links);
    attach(w, new, g, "t1c");
    if let Some((x, y)) = pos {
        let bw = w.game.city.blocks_w as usize;
        let (bi, k) = ((y as usize / 5) * bw + x as usize / 5, (y as usize % 5) * 5 + x as usize % 5);
        let kind = w.game.city.blocks.get(bi).and_then(|b| b.tiles.get(k)).map(|t| t.kind as u8);
        if crate::lt_to_gangster::take_over_tile(b0, kind) {
            let map = w.place_map_shared();
            crate::tile_controller::set_controller_on(w, Some(&map), bi, k, Some(new));
        }
    }
    // vt +8 on the lieutenant: retired, his id now finds the new gangster
    retire(w, l);
    w.reindex();
    crate::actions::refresh_attitudes(w, new);
}

#[cfg(test)]
mod gw6_tests {
    use super::*;

    #[test]
    fn a_removed_member_cuts_the_original_walk_but_not_the_fix() {
        let shifted = [ObjId(1), ObjId(3)];
        assert_eq!(next_weekly_member_index(&shifted, 0, ObjId(1), false), Some(1));
        assert_eq!(next_weekly_member_index(&shifted, 1, ObjId(2), false), None);
        assert_eq!(next_weekly_member_index(&shifted, 1, ObjId(2), true), Some(1));
    }
}

#[cfg(test)]
mod dying_lieutenant_tests {
    use super::*;

    #[test]
    #[ignore = "requires the game install and a fixture save (WF_FILE is accepted)"]
    fn gangster_replacement_in_pool_keeps_its_gang_pointer() {
        use formats::GameDir;
        use std::path::PathBuf;

        let game = std::env::var_os("GANGSTERS_DIR").map_or_else(
            || GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(PathBuf::new())),
            |p| GameDir::new(PathBuf::from(p)),
        );
        let save = if let Some(path) = std::env::var_os("WF_FILE") {
            let bytes = std::fs::read(path).expect("fixture save");
            let chunks = formats::chunks::parse(&bytes).expect("fixture container");
            let packed = formats::save::write::write_packed(&chunks).expect("packed fixture");
            formats::save::parse(&packed).expect("save")
        } else {
            let bytes = std::fs::read(game.path("Saved Games/Week 10.012")).expect("fixture save");
            formats::save::parse(&bytes).expect("save")
        };
        let tables = formats::tables::Tables::load(&game).expect("tables");
        let mut w = World::from_save(save, tables).after_game_load();
        let (g, c) = w
            .gangs
            .iter()
            .map(|g| g.boss)
            .find_map(|g| {
                w.obj(g)
                    .child_list("t1c")
                    .iter()
                    .copied()
                    .find(|&c| matches!(w.obj(c).data, ObjData::T1C(_)))
                    .map(|c| (g, c))
            })
            .expect("fixture has a gang gangster");
        crate::patrol::officer::set_link(&mut w, c, "+0x74", None);

        let h = gangster_to_pool_hood(&mut w, g, c).expect("hood copy");

        assert_eq!(w.obj(h).owner, Some((g, "hoods_a")));
        assert_eq!(w.obj(h).link("+0x74").and_then(Ref::obj), Some(g));
    }

    /// GQ7: two lieutenants sent out by one street order are both lieutenants again after the week, and the game saves.
    #[test]
    fn second_lieutenant_of_a_street_squad_goes_back_to_the_gang() {
        let Some(dir) = formats::test_game_dir() else { return };
        let tables = formats::tables::Tables::load(&dir).expect("tables");
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").expect("scenario")).expect("save");
        let raw = save.raw.clone();
        let mut w = World::from_save(save, tables).after_game_load();
        let (i, pool) = (0..w.gangs.len())
            .map(|i| (i, w.obj(w.gangs[i].boss).child_list("hoods_a").to_vec()))
            .find(|(_, pool)| pool.len() >= 5)
            .expect("a gang with five free hoods");
        let g = w.gangs[i].boss;
        let first = crate::actions::promote(&mut w, g, pool[0]).expect("first lieutenant");
        let second = crate::actions::promote(&mut w, g, pool[1]).expect("second lieutenant");
        let third = crate::actions::promote(&mut w, g, pool[2]).expect("third lieutenant");
        crate::actions::promote(&mut w, g, pool[3]).expect("fourth lieutenant");
        let mut list = w.obj(g).child_list("t1f_a").to_vec();
        // two of them join the first one's squad, the later one first
        for m in [third, second] {
            crate::street_order::join_squad(&mut w, m, first);
            crate::patrol::officer::set_link(&mut w, m, "+0xC0", Some(first));
        }
        list.push(crate::actions::promote(&mut w, g, pool[4]).expect("a lieutenant made during the week"));

        gang_lists_week(&mut w, i, false, false, &mut Booked::default());

        assert_eq!(w.obj(g).child_list("t1f_a"), &list[..], "everyone at his old place");
        assert_eq!(w.obj(second).owner, Some((g, "t1f_a")));
        assert_eq!(w.obj(second).link("+0xBC").and_then(Ref::obj), None);
        assert_eq!(w.obj(second).link("+0xC0").and_then(Ref::obj), Some(second));
        for f in ["hoods", "hoods_a", "hoods_b"] {
            assert!(!w.obj(first).child_list(f).contains(&second), "{f}");
        }
        let _ = w.to_save(raw); // refuses a lieutenant in a hood list
    }

    /// Sweep 430 (seed 435, week 18): the gangster that `0x4D9E10` makes from a lieutenant keeps his old gang `+0x78`.
    #[test]
    fn lieutenant_made_gangster_keeps_the_old_gang_link() {
        let Some(dir) = formats::test_game_dir() else { return };
        let tables = formats::tables::Tables::load(&dir).expect("tables");
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").expect("scenario")).expect("save");
        let mut w = World::from_save(save, tables).after_game_load();
        let (i, pool) = (0..w.gangs.len())
            .map(|i| (i, w.obj(w.gangs[i].boss).child_list("hoods_a").to_vec()))
            .find(|(_, pool)| !pool.is_empty())
            .expect("a gang with a free hood");
        let g = w.gangs[i].boss;
        let other = w.gangs[(i + 1) % w.gangs.len()].boss;
        let l = crate::actions::promote(&mut w, g, pool[0]).expect("lieutenant");
        crate::patrol::officer::set_link(&mut w, l, "+0x78", Some(other));
        to_gangster(&mut w, g, l);
        let new = *w.obj(g).child_list("t1c").last().expect("the new gangster");
        assert_ne!(new, l);
        assert_eq!(w.obj(new).link("+0x78").and_then(Ref::obj), Some(other));
        assert_eq!(w.obj(new).link("+0x74").and_then(Ref::obj), Some(g));
    }

    #[test]
    fn dying_lieutenant_clears_current_takings_before_retirement() {
        use formats::GameDir;
        use std::path::PathBuf;

        let game = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(PathBuf::new()));
        let path = game.path("Saved Games/Week 10.012");
        let Ok(bytes) = std::fs::read(path) else { return };
        let tables = formats::tables::Tables::load(&game).expect("tables");
        let save = formats::save::parse(&bytes).expect("save");
        let mut w = World::from_save(save, tables).after_game_load();
        let (gang, l) = w.gangs.iter().enumerate().find_map(|(i, g)| {
            ["t1f_a", "t1f_b"].into_iter().find_map(|field| {
                w.obj(g.boss).child_list(field).iter().copied().find(|&id| matches!(w.obj(id).data, ObjData::T1F(_))).map(|id| (i, id))
            })
        }).expect("fixture has a lieutenant in a gang list");
        let ObjData::T1F(t) = &mut w.obj_mut(l).data else { unreachable!() };
        t.base.f_134 = 1705;
        t.base.base.base.base.base.route = None;
        t.plans_a.clear();
        t.plans_b.clear();
        t.hoods_a.clear();
        t.hoods_b.clear();
        t.base.hoods.clear();
        t.type1c.clear();
        t.vehicles.clear();
        for child in &mut w.obj_mut(l).children {
            child.ids.clear();
        }
        w.obj_mut(l).data.actor_mut().expect("lieutenant actor").bits_24b = 2;

        lieutenant_week(&mut w, gang, l, false, false, &mut Booked::default());

        let ObjData::T1F(t) = &w.obj(l).data else { unreachable!() };
        assert_eq!(t.base.f_134, 0, "the dying lieutenant's own +0x134 is cleared before vt +8 retires him");
        assert_eq!(life(&w, l), 3, "the fixture follows the dying-lieutenant branch");
    }
}

#[cfg(test)]
mod booking_reset_tests {
    use super::*;

    /// `Lieutenant_week` 0x48E140 zeroes `+0x138` / `+0x13C` before its life / arrest test: an arrested lieutenant
    /// does not keep the sum of the week before. Skipped without the install.
    #[test]
    fn arrested_lieutenant_is_left_with_zero_takings_fields() {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Ok(rd) = std::fs::read_dir(g.path("Saved Games")) else { return };
        for e in rd.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else { continue };
            let Ok(save) = formats::save::parse(&bytes) else { continue };
            let mut w = World::from_save(save, tables.clone());
            let found = (0..w.gangs.len()).find_map(|i| w.obj(w.gangs[i].boss).child_list("t1f_a").first().copied().map(|l| (i, l)));
            let Some((i, l)) = found else { continue };
            if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
                t.base.f_138 = 106;
                t.base.f_13c = 5;
                t.base.base.base.flags |= 0x80;
            }
            let mut out = Booked::default();
            lieutenant_week(&mut w, i, l, false, false, &mut out);
            let ObjData::T1F(t) = &w.obj(l).data else { panic!("still a lieutenant object") };
            assert_eq!((t.base.f_138, t.base.f_13c), (0, 0));
            return;
        }
    }
}
