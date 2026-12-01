// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gang_human_turn` 0x6D6860 (this = a human gang's boss, run once per human gang on the week-processing screen,
//! before the computer gangs' turns; helper run22i). Read from the decompiler (re/notes/decomp/Gang_human_turn.c):
//!
//! 1. `Gang_fix_member_links` 0x6DF710; `+0x834`, `+0x838`, `+0x83C` = 0 (`World::gang_week_crimes`,
//!    `World::gang_week_takings`).
//! 2. The captive list `+0x17C` (saved as the gang's `paths`): every record with `+0x55` != 0 leaves the list
//!    (0x6E8690: unlinked, the node goes to the list's free pool; the record itself is not freed).
//! 3. List `+0x29C` (ids, [`seen_ids`]): see there; then the list is emptied.
//! 4. `Gang_apply_offers` 0x6DDE60 (`gang_ai_handlers9::apply_offers`): last stance = stance, stance = the
//!    diplomacy offer, weights 2 + 5 × stance.
//! 5. Every lieutenant of `+0xFC`: `Lieutenant_start_week` 0x48FF60 (`order_run::start_week`, with the plan check's
//!    random draws).
//! 6. Candidates `+0x27C`: released as in the AI turn (`gang_ai_turn::release_candidates`).
//! 7. The weekly finance fields `+0x4F0..+0x510` = 0.
//! 8. Accountant `+0x488`: his `+0xF4` (a saved object reference) = NULL. Lawyer `+0x48C`: [`lawyer_week`] 0x760E00.
//! 9. The grudge memory `+0x52C` (as the AI turn), `Gang_ai_meetings` 0x6D6390 with `ai` = false (the lieutenants
//!    call their meetings; no people placing), `Gang_fix_member_links` again.

use crate::world::{ObjData, ObjId, World};

/// What one human turn did (tests / the week report).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HumanTurn {
    /// Captive records with `+0x55` set that left `+0x17C`.
    pub captives_dropped: u32,
    /// Ids of `+0x29C` whose person got the `+0x6C` call.
    pub seen_hits: u32,
    /// Lieutenants whose week was started: (lieutenant, plans started, random draws of his week start).
    pub lieutenants: Vec<(ObjId, usize, u32)>,
    /// Candidates released.
    pub candidates_released: u32,
    /// Lawyer plans removed by 0x760E00 (duplicates, then the ones without flag 0x200).
    pub lawyer_plans_removed: u32,
    /// Meeting places of `Gang_ai_meetings`.
    pub meeting_places: usize,
}

/// Step 2: captive records with `+0x55` != 0 leave `+0x17C` (links `paths.*` re-indexed).
pub fn drop_released_captives(w: &mut World, g: ObjId) -> u32 {
    let gone: Vec<u32> = match &w.obj(g).data {
        ObjData::Gang(d) => d.paths.iter().enumerate().filter(|(_, p)| p.f_55 != 0).map(|(k, _)| k as u32).collect(),
        _ => return 0,
    };
    if gone.is_empty() {
        return 0;
    }
    let o = w.obj_mut(g);
    o.links.retain(|l| !(l.field.starts_with("paths.") && gone.contains(&l.at[0])));
    for l in o.links.iter_mut().filter(|l| l.field.starts_with("paths.")) {
        l.at[0] -= gone.iter().filter(|&&x| x < l.at[0]).count() as u32;
    }
    if let ObjData::Gang(d) = &mut o.data {
        let mut k = 0;
        d.paths.retain(|_| {
            k += 1;
            !gone.contains(&(k - 1))
        });
    }
    gone.len() as u32
}

/// `0x760E00` (this = the lawyer): his plan list `+0xF0` (`Type1B::items`, link field `items`):
/// 1. walked from the back: of the types 0x27 / 0x2A (go straight / back to crime) only the **last** one in the
///    list stays, earlier ones are removed (0x764640, not freed); the same for 0x28 / 0x2B (run for office / drop
///    out);
/// 2. walked from the front: `0x75F2A0` on the plan's head (`+4`), then every plan without flag bit 0x200 (repeat)
///    is removed and deleted.
/// Returns the number removed.
pub fn lawyer_week(w: &mut World, l: ObjId) -> u32 {
    let ObjData::T1B(p) = &w.obj(l).data else { return 0 };
    let kinds: Vec<(u8, u16)> =
        p.items.iter().map(|it| (it.head.f_10, crate::orders::OrderFlags::from_saved(it.head.bits_0c).0)).collect();
    let mut keep = vec![true; kinds.len()];
    let (mut a, mut b) = (false, false);
    for k in (0..kinds.len()).rev() {
        match kinds[k].0 {
            0x27 | 0x2A => {
                if a {
                    keep[k] = false;
                } else {
                    a = true;
                }
            }
            0x28 | 0x2B => {
                if b {
                    keep[k] = false;
                } else {
                    b = true;
                }
            }
            _ => {}
        }
    }
    // Fan edition (docs/fan_orders_qol.md, run 82 m): several week-long jobs (Bribe officials 0x29 / Employ police
    // 0x26; only the Fan rule [`crate::order_issue::lawyer_multi`] lets the player give more than one) share the week:
    // each gets the order time / their number. The original never has two (`lawyer_check` refuses the second).
    let share = (0..kinds.len()).filter(|&k| keep[k] && matches!(kinds[k].0, 0x26 | 0x29)).count().max(1) as i32;
    for k in 0..kinds.len() {
        if !keep[k] {
            continue;
        }
        start_lawyer_plan(w, l, k, share);
        if kinds[k].1 & 0x200 == 0 {
            keep[k] = false;
        }
    }
    let gone: Vec<u32> = (0..kinds.len()).filter(|&k| !keep[k]).map(|k| k as u32).collect();
    if gone.is_empty() {
        return 0;
    }
    let o = w.obj_mut(l);
    o.links.retain(|x| !(x.field == "items" && gone.contains(&x.at[0])));
    for x in o.links.iter_mut().filter(|x| x.field == "items") {
        x.at[0] -= gone.iter().filter(|&&g| g < x.at[0]).count() as u32;
    }
    if let ObjData::T1B(p) = &mut o.data {
        let mut k = 0;
        p.items.retain(|_| {
            k += 1;
            keep[k - 1]
        });
    }
    gone.len() as u32
}

/// `0x75F2A0` (this = the lawyer, plan `k` of `+0xF0`): types 0, 0x0D, 0x10, 0x26..0x2B become a new order (a copy
/// of the plan's head, `Order_reset`) appended to his queue `+0x88` (`HoodBase::routes`); 0x0D first takes the
/// gang's lie-low place `+0x2D6`, 0x10 the HQ `+0x2D0` as its position; 0x2A (back to crime) also sets the gang's
/// `+0x4E8` = 0 and adds last-week report entry 0x12 (0x439740). Other types: nothing. 0x26 / 0x29 first set the
/// plan head's `+4` (the saved route head's `f_08`) to the type's order time (game `+0x16F8 + 0x20 × type`,
/// `crime.txt`); the copy `Order_reset` 0x568810 -> 0x567220 also takes the plan's target `+0x18` (the job's `items`
/// link becomes the new order's `routes_88.+0x1C`; run 36 D: a bribe job of Week 25.011's gang 2, field compare of
/// the week processing). 0x2A then marks the current order `+0x54` done (`+0xC |= 1`) and calls
/// `Lawyer_next_order` 0x75EEA0 right away (decompile of 0x75F2A0; run 50 d: [`lawyer_next_order_now`]).
fn start_lawyer_plan(w: &mut World, l: ObjId, k: usize, share: i32) {
    let ObjData::T1B(p) = &w.obj(l).data else { return };
    let mut head = p.items[k].head.clone();
    let target = w.obj(l).links.iter().find(|x| x.field == "items" && x.at == [k as u32, 0, 0]).map(|x| x.target);
    let gang = w.obj(l).link("+0x74").and_then(crate::world::Ref::obj);
    let (hq, lie) = match gang.map(|g| &w.obj(g).data) {
        Some(ObjData::Gang(d)) => (Some(d.pos_2d0.clone()), Some(d.pos_2d6.clone())),
        _ => (None, None),
    };
    let back = head.f_10 == 0x2A;
    match head.f_10 {
        0x26 | 0x29 => {
            let t = w.tables.crimes.get(usize::from(head.f_10)).map_or(0, |c| c.order_time) / share;
            head.f_08 = t as i16;
            if let ObjData::T1B(p) = &mut w.obj_mut(l).data {
                p.items[k].head.f_08 = t as i16;
            }
        }
        0 | 0x27 | 0x28 | 0x2B => {}
        0x0D => {
            if let Some(p) = lie {
                head.pos_14 = p;
            }
        }
        0x10 => {
            if let Some(p) = hq {
                head.pos_14 = p;
            }
        }
        0x2A => {
            if let Some(g) = gang {
                if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
                    d.lawyer_weeks = 0;
                }
            }
            let f84 = w.obj(l).data.hood_base().map_or(0, |h| h.flags);
            use formats::save::report::{Entry, EntryData};
            w.game.report.entries.push(Entry { kind: 0x12, v0: 0, data: EntryData::Byte { b: (f84 & 0x1F) as u8 } });
        }
        _ => return,
    }
    // the new order object (`Order_ctor` 0x568670: one order serial; `Order_reset` gives it the plan head's `+4` /
    // `+6`; run 34 U2, emulator serial trace of Week 25.011's human turn)
    crate::gang_ai_recruit::take_serial(w);
    let o = w.obj_mut(l);
    if let Some(hb) = crate::tick::people::hood_base_mut(&mut o.data) {
        let i = hb.routes.len() as u32;
        hb.routes.push(formats::save::objects::person::Route { head, steps: Vec::new() });
        if let Some(t) = target {
            o.links.push(crate::world::Link { field: "routes_88.+0x1C", at: [i, 0, 0], target: t });
        }
    }
    if back {
        lawyer_next_order_now(w, l);
    }
}

/// The end of 0x75F2A0's case 0x2A (back to crime) in the week: the lawyer's current order `+0x54` gets bit 0
/// (`+0xC |= 1`), then `Lawyer_next_order` 0x75EEA0 ([`crate::tick::lawyer_orders::next_order`]: the current order
/// to `+0x110`, the queue `+0x88` popped, vtable `+0x80`) runs on a fresh tick state, with the World's order serial.
fn lawyer_next_order_now(w: &mut World, l: ObjId) {
    use crate::tick::people::{self, order_flags, set_order_flags, PeopleRun};
    if let Some(c) = people::civ_mut(&mut w.obj_mut(l).data) {
        if let Some(r) = &mut c.base.route {
            let f = order_flags(&r.head) | 1;
            set_order_flags(&mut r.head, f);
        }
    }
    let mut st = crate::tick::TickState::new(w);
    let crate::tick::TickState { map, anims, actions, sin, stubs, next_order_id, opts, unsaved, markers, vehicle_anims, .. } =
        &mut st;
    let d = people::TickData { map, anims, actions, sin, vehicle_anims };
    *next_order_id = w.order_serial;
    let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
    if let Some(mut p) = r.load(w, l) {
        crate::tick::lawyer_orders::next_order(&mut p, w, &mut r);
        r.store(w, &p);
    }
    w.order_serial = *r.next_order_id;
}

/// Step 8a: the accountant's `+0xF4` = NULL.
pub fn accountant_week(w: &mut World, a: ObjId) {
    w.obj_mut(a).links.retain(|l| l.field != "+0xF4");
}


/// Step 3: the gang's id list `+0x29C` (saved as the gang's `ids`, `Gang_load` 0x6CCD60 `LEA EDI,[EBX+0x29C]`):
/// each id is looked up (`Game_object_by_id` 0x664E30); a person of this gang (`+0x84 & 0x1F` = gang `+0xF8`) that
/// is not wanted (`+0x84 & 0x40`) gets vtable `+0x6C` = `Actor_hostility_add` 0x5A2B10(gang, +0x20) (hostility
/// towards his own gang, clamped to 255). Then the list is emptied. Returns the people raised.
pub fn seen_ids(w: &mut World, g: ObjId) -> u32 {
    let (ids, me) = match &w.obj(g).data {
        ObjData::Gang(d) => (d.ids.clone(), d.gang_index),
        _ => return 0,
    };
    if ids.is_empty() {
        return 0;
    }
    w.refresh_index();
    let mut n = 0;
    for id in ids {
        let Some(p) = w.lookup(id) else { continue };
        let Some(f) = w.obj(p).data.hood_base().map(|h| h.flags) else { continue };
        if (f & 0x1F) as u8 == me && f & 0x40 == 0 {
            crate::tick::plan_finish::hostility_add(&mut w.obj_mut(p).data, me, 0x20);
            n += 1;
        }
    }
    if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
        d.ids.clear();
    }
    n
}

/// `Gang_human_turn` 0x6D6860 on gang slot `i`.
pub fn human_turn(w: &mut World, i: usize) -> HumanTurn {
    let mut out = HumanTurn::default();
    let g = w.gangs[i].boss;
    crate::gang_member_links::gang_fix_member_links(w, g);
    w.gang_week_takings[i] = [0, 0];
    w.gang_week_crimes[i] = 0;
    out.captives_dropped = drop_released_captives(w, g);
    out.seen_hits = seen_ids(w, g);
    let nb = w.gang_bytes();
    apply_offers(crate::week::gang_data_mut(w, i), nb);
    for lt in w.obj(g).child_list("t1f_a").to_vec() {
        if w.is_removed(lt) {
            continue;
        }
        let s0 = w.rng.seed;
        crate::draw_probe::mark_obj(0x48FF60, w, lt);
        let s = crate::order_run::start_week(w, lt);
        out.lieutenants.push((lt, s.plans.len(), draws_between(s0, w.rng.seed)));
    }
    out.candidates_released = crate::gang_ai_turn::release_candidates(w, g);
    {
        let d = crate::week::gang_data_mut(w, i);
        d.legal_income = 0;
        d.illegal_income = 0;
        d.other_income = 0;
        d.wages = 0;
        d.f_500 = 0;
        d.f_504 = 0;
        d.f_508 = 0;
        d.tax = 0;
        d.tax_paid = 0;
    }
    for a in w.obj(g).child_list("t1a").to_vec() {
        accountant_week(w, a);
    }
    for l in w.obj(g).child_list("t1b").to_vec() {
        out.lawyer_plans_removed += lawyer_week(w, l);
    }
    crate::week::hostility_memory(crate::week::gang_data_mut(w, i));
    crate::draw_probe::mark(0x6D6390, i as u32, w.rng.seed);
    out.meeting_places = crate::gang_meetings::run_on_world(w, g, false).places;
    crate::gang_member_links::gang_fix_member_links(w, g);
    out
}

/// `Gang_apply_offers` 0x6DDE60 on the saved gang (the same rule as `gang_ai_handlers9::apply_offers`).
fn apply_offers(d: &mut formats::save::objects::person::Gang, gangs: usize) {
    let offer = d.diplomacy_offer;
    d.last_stance = d.stance;
    d.stance = d.diplomacy_offer;
    for k in 0..gangs {
        if offer[k] <= 4 {
            d.stance_weight[k] = 2 + 5 * offer[k];
        }
    }
}

/// Draws from seed `a` to seed `b` (at most 10 million; for the report only).
fn draws_between(a: u32, b: u32) -> u32 {
    let mut r = crate::rng::GameRng::new(a);
    let mut n = 0;
    while r.seed != b && n < 10_000_000 {
        r.next();
        n += 1;
    }
    n
}
