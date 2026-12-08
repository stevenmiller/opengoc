// SPDX-License-Identifier: GPL-3.0-or-later
//! Arming of the computer gangs at the end of the weekly planning, `Gang_ai_arm` 0x6DBFE0 (docs/systems/gang_ai.md
//! "Planning" step 7).
//!
//! 1. **Scores**: for each lieutenant of `+0xFC`, then of `+0x11C`: the lieutenant (firearms `+0xB3` + the danger of
//!    the orders in his queue `+0x88` + 20), his hoods `+0x114` (firearms + the **lieutenant's** danger), each of his
//!    gangsters `+0x1C0` (firearms + own danger) followed by that gangster's hoods `+0x114` (firearms + the
//!    gangster's danger), then the persons of his schedule `+0x248` (`+0x240` slots; see [`arm_scores`]).
//!    Every entry is a new score object, so the "add if not in the list" 0x4A3180 never finds one: a person met twice
//!    is listed twice.
//! 2. **Sort** ascending by score ([`arm_sort`]: top level inline in 0x6DBFE0, recursion 0x4A3EC0 = [`list_sort`];
//!    comparator `Score_compare` 0x6DD1E0 with ECX = pivot, EDX = node). The **lowest** scores come first and get the
//!    best weapons (GA15, verified for 0x4A3EC0 by EmuCall, and for the whole of 0x6DBFE0 by the emulator golden
//!    `tests/run24_arm_golden.rs`: 12 cases on Week 25.011, weapons, sprite variants and seed exact). The
//!    lieutenant's arming 0x494410 uses the other comparator 0x4959D0 (`sign(node - pivot)`, descending), see
//!    `lt_week_start::arm_lieutenant`.
//! 3. **Hand-out** in that order from local copies of the stock ([`crate::gang_ai_plan::arm_handout`]), each via
//!    `Hood_set_weapon` 0x6F9970 (weapon `+0xC4`; weapons 1–3 draw `rand() % 3 + 1` into the sprite variant `+0x60`,
//!    others set 0).

use crate::rng::GameRng;
use crate::world::{ObjData, ObjId, World};
use formats::save::objects::BitGrid;
use std::collections::VecDeque;

/// `ListSort` 0x4A3EC0 (`list`, n, comparator, context): random-pivot quicksort of a linked list.
/// The pivot is node `rand() % n`, unlinked; every other node, in list order, is compared as `cmp(pivot, node)` and
/// pushed to the **front** of one of three lists: > 0 (`gt`), = 0 (`eq`), < 0 (`lt`). The pivot then goes to the
/// front of `gt` when `gt` is shorter than `lt`, else to the front of `lt`; `gt` then `lt` are sorted again when they
/// have more than one node; result `gt ++ eq ++ lt`. With 0x6DD1E0 (`sign(pivot − node)`) that is ascending.
/// Verified by EmuCall (test `list_sort_golden`).
pub fn list_sort<T>(v: Vec<T>, rng: &mut GameRng, cmp: &dyn Fn(&T, &T) -> i32) -> Vec<T> {
    let mut v = v;
    let k = rng.below(v.len() as i32) as usize;
    let pivot = v.remove(k);
    let (mut gt, mut eq, mut lt) = (VecDeque::new(), VecDeque::new(), VecDeque::new());
    for node in v {
        match cmp(&pivot, &node) {
            r if r < 0 => lt.push_front(node),
            0 => eq.push_front(node),
            _ => gt.push_front(node),
        }
    }
    if gt.len() < lt.len() {
        gt.push_front(pivot);
    } else {
        lt.push_front(pivot);
    }
    let gt: Vec<T> = if gt.len() > 1 { list_sort(gt.into(), rng, cmp) } else { gt.into() };
    let lt: Vec<T> = if lt.len() > 1 { list_sort(lt.into(), rng, cmp) } else { lt.into() };
    gt.into_iter().chain(eq).chain(lt).collect()
}

/// The top-level partition inline in 0x6DBFE0 (disassembly 0x6DCD76..0x6DCEEF): only with 2 or more entries; pivot =
/// entry `rand() % n` but **not** unlinked (it meets itself and lands in `eq`), no pivot placement step; then
/// `gt` / `lt` (more than one entry) go to [`list_sort`]; result `gt ++ eq ++ lt`.
pub fn arm_sort<T: Clone>(v: Vec<T>, rng: &mut GameRng, cmp: &dyn Fn(&T, &T) -> i32) -> Vec<T> {
    if v.len() < 2 {
        return v;
    }
    let k = rng.below(v.len() as i32) as usize;
    let pivot = v[k].clone();
    let (mut gt, mut eq, mut lt) = (VecDeque::new(), VecDeque::new(), VecDeque::new());
    for node in v {
        match cmp(&pivot, &node) {
            r if r < 0 => lt.push_front(node),
            0 => eq.push_front(node),
            _ => gt.push_front(node),
        }
    }
    let gt: Vec<T> = if gt.len() > 1 { list_sort(gt.into(), rng, cmp) } else { gt.into() };
    let lt: Vec<T> = if lt.len() > 1 { list_sort(lt.into(), rng, cmp) } else { lt.into() };
    gt.into_iter().chain(eq).chain(lt).collect()
}

/// `Score_compare` 0x6DD1E0(a = ECX, b = EDX): −1 when a < b, 1 when a > b, else 0.
pub fn score_compare(a: i32, b: i32) -> i32 {
    (a > b) as i32 - (a < b) as i32
}

/// `Order_risk` 0x567660(order, gang): whose territory (gang `+0x54C` of the four gangs, game `+0x1FC..+0x208`) the
/// order's place touches. A rival gang's territory → 2 at once; only the own → 1; none → 3.
/// Place kinds 0, 1, 2, 6, 8, 9, 13, 16, 17, 21, 25, 27, 28, 31: the block of `pos` (tile / 5); area kinds 7, 12, 14,
/// 15, 18: the area grid overlaps the territory (0x412640); kind 19: with a target (head `+0x1C`, the plan link
/// `plans_b.head`) the block of the target's tile (its `+4` / `+6`, / 5), without one the area (decompile 0x567660,
/// run 44 J); other kinds → 3.
pub fn order_risk(kind: u8, pos: (i16, i16), area: &BitGrid, target: Option<(i16, i16)>, own: usize, territories: &[&BitGrid]) -> u8 {
    let mut r = 3;
    for (k, t) in territories.iter().enumerate() {
        let hit = match (kind, target) {
            (0 | 1 | 2 | 6 | 8 | 9 | 0xD | 0x10 | 0x11 | 0x15 | 0x19 | 0x1B | 0x1C | 0x1F, _) | (0x13, Some(_)) => {
                let pos = target.filter(|_| kind == 0x13).unwrap_or(pos);
                crate::territory::bit(t, i32::from(pos.0 / 5), i32::from(pos.1 / 5))
            }
            (7 | 0xC | 0xE | 0xF | 0x12 | 0x13, _) => crate::territory::overlaps(t, area),
            _ => false,
        };
        if hit {
            if k != own {
                return 2;
            }
            r = 1;
        }
    }
    r
}

/// The danger of a person's queued orders (`+0x88`, `OrderQueue_first` 0x5691E0 / next 0x569200): per order
/// [`crate::gang_ai_plan::arm_order_danger`] with its risk. The queue is the hood's `routes` (`+0x88`, as
/// `human_turn` / `lt_week_start`, emulator run 24 B); flag bit 2 of `+0x0C` is decoded from the saved bytes by
/// [`crate::orders::OrderFlags::from_saved`] (0x566C60: saved byte 0 bit 4; run 49 c, was byte 0 bit 2 = flag bit 3).
/// The target of queued order `k` is its route's `+0x1C` (link `routes_88.+0x1C`).
fn person_danger(w: &World, id: ObjId, own: usize, territories: &[&BitGrid]) -> i32 {
    let Some(hb) = w.obj(id).data.hood_base() else { return 0 };
    let target = |k: usize| {
        let l = w.obj(id).links.iter().find(|l| l.field == "routes_88.+0x1C" && l.at == [k as u32, 0, 0])?;
        let o = l.target.obj().filter(|&o| !w.is_removed(o))?;
        w.obj(o).data.entity().map(|e| (e.pos.x, e.pos.y))
    };
    hb.routes.iter().enumerate().map(|(k, r)| head_danger(&r.head, target(k), own, territories)).sum()
}

/// Where the target of week copy `k` of `lt` (link `plans_b.head`, head `+0x1C`) stands.
fn week_target(w: &World, lt: ObjId, k: usize) -> Option<(i16, i16)> {
    let o = crate::plans::world::plan_link(w, lt, crate::plans::world::WEEK_FIELDS[0], k)?;
    w.obj(o).data.entity().map(|e| (e.pos.x, e.pos.y))
}

/// The danger of one order / plan (its route head, its target's tile): type `f_10`, flags `+0x0C` (decoded), risk
/// 0x567660.
fn head_danger(h: &formats::save::objects::person::RouteHead, target: Option<(i16, i16)>, own: usize, territories: &[&BitGrid]) -> i32 {
    let risk = order_risk(h.f_10, (h.pos_14.x, h.pos_14.y), &h.grid_28, target, own, territories);
    crate::gang_ai_plan::arm_order_danger(h.f_10, u32::from(crate::orders::OrderFlags::from_saved(h.bits_0c).0), risk)
}

/// Firearms skill `+0xB3` (skill 7).
fn firearms(w: &World, id: ObjId) -> i32 {
    i32::from(crate::gang_ai_turn::hood_view(w, id).skills[7])
}

/// One score entry (the 8-byte object of 0x6DBFE0: score, person).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmEntry {
    pub score: i32,
    pub person: ObjId,
}

/// Step 1 of 0x6DBFE0 for gang `gi`. Returns the entries in list order and whether a lieutenant had schedule slots
/// (`+0x248`, now scored from the slot-person links `slots.+0`, see the loop). A successful plan check leaves the
/// schedule empty.
pub fn arm_scores(w: &World, gi: usize) -> (Vec<ArmEntry>, bool) {
    let terr: Vec<&BitGrid> =
        w.gangs.iter().take(4).map(|s| crate::week::territory_grid(gang_of(w, s.boss))).collect();
    let g = w.gangs[gi].boss;
    let mut out = Vec::new();
    let mut slots = false;
    let mut last: Option<u32> = None;
    for list in ["t1f_a", "t1f_b"] {
        for &lt in w.obj(g).child_list(list) {
            let d = person_danger(w, lt, gi, &terr);
            out.push(ArmEntry { score: firearms(w, lt) + d + 20, person: lt });
            for &h in w.obj(lt).child_list("hoods") {
                out.push(ArmEntry { score: firearms(w, h) + d, person: h });
            }
            for &c in w.obj(lt).child_list("type1c") {
                let dc = person_danger(w, c, gi, &terr);
                out.push(ArmEntry { score: firearms(w, c) + dc, person: c });
                for &h in w.obj(c).child_list("hoods") {
                    out.push(ArmEntry { score: firearms(w, h) + dc, person: h });
                }
            }
            // The schedule `+0x248`: every slot whose person (`+0`) is not the lieutenant adds that person with
            // firearms + the danger of his 24 hourly plans, skipping empty hours and a plan equal to the last one
            // counted (`last`, kept across slots, lieutenants and both lists; its start value is an uninitialised
            // local, taken as none). Slots without a person link are skipped: the original reads `[slot]+0xB3`
            // unguarded, but no null slot person reaches the arming (run 49 c): `Lieutenant_start_week` 0x48FF60 fills
            // every new slot (`order_run::start_week_with`), and `Lieutenant_schedule_cleanup` 0x494D50 compacts the
            // slots it empties (`tick::order_chain::cleanup_rest`); only a save with an unresolvable slot id gives one.
            if let ObjData::T1F(p) = &w.obj(lt).data {
                for (k, s) in p.slots.iter().enumerate() {
                    slots = true;
                    let Some(person) = w.obj(lt).links.iter().find(|l| l.field == "slots.+0" && l.at == [k as u32, 0, 0]).and_then(|l| l.target.obj()) else {
                        continue;
                    };
                    if person == lt {
                        continue;
                    }
                    let mut d = 0;
                    for &hid in s.hours.iter().flatten() {
                        if last == Some(hid) {
                            continue;
                        }
                        // the hours name the week copies `+0x258`
                        if let Some(pk) = p.plans_b.iter().position(|pl| pl.f_68 == hid) {
                            d += head_danger(&p.plans_b[pk].head, week_target(w, lt, pk), gi, &terr);
                        }
                        last = Some(hid);
                    }
                    out.push(ArmEntry { score: firearms(w, person) + d, person });
                }
            }
        }
    }
    (out, slots)
}

/// The entries of one lieutenant `lt` of gang `gi` in the order of 0x494410 (the human gangs' arming at the week
/// start, `lt_week_start::arm_lieutenant`): as [`arm_scores`] for that lieutenant, with the "last plan" of the
/// schedule part starting empty. In the original it is the uninitialised local `[ESP₀ − 0x6C]` of 0x494410: run 49
/// c2 (frozen `EmuStepsR49c2.java` option `peek6c`, `pre 48ff60` on the six player lieutenants of Week 25.011) read
/// it at the entry under 0x48FF60: 0 for all six, so no callee of 0x48FF60 before the call 0x491581 writes it. In
/// the real game it holds what earlier calls of the caller left there (e.g. the previous lieutenant's last plan);
/// it can only equal one of this lieutenant's new week copies through a freed-and-reused heap block (not modelled).
pub fn lieutenant_scores(w: &World, gi: usize, lt: ObjId) -> Vec<ArmEntry> {
    let terr: Vec<&BitGrid> =
        w.gangs.iter().take(4).map(|s| crate::week::territory_grid(gang_of(w, s.boss))).collect();
    let mut out = Vec::new();
    let d = person_danger(w, lt, gi, &terr);
    out.push(ArmEntry { score: firearms(w, lt) + d + 20, person: lt });
    for &h in w.obj(lt).child_list("hoods") {
        out.push(ArmEntry { score: firearms(w, h) + d, person: h });
    }
    for &c in w.obj(lt).child_list("type1c") {
        let dc = person_danger(w, c, gi, &terr);
        out.push(ArmEntry { score: firearms(w, c) + dc, person: c });
        for &h in w.obj(c).child_list("hoods") {
            out.push(ArmEntry { score: firearms(w, h) + dc, person: h });
        }
    }
    let mut last: Option<u32> = None;
    if let ObjData::T1F(p) = &w.obj(lt).data {
        for (k, s) in p.slots.iter().enumerate() {
            let Some(person) = w.obj(lt).links.iter().find(|l| l.field == "slots.+0" && l.at == [k as u32, 0, 0]).and_then(|l| l.target.obj()) else {
                continue;
            };
            if person == lt {
                continue;
            }
            let mut d = 0;
            for &hid in s.hours.iter().flatten() {
                if last == Some(hid) {
                    continue;
                }
                // the hours name the week copies `+0x258`, the area copies of 0x48FF60's check among them (appended
                // by `plans::world::store_expansion` before the arming). A copy's head is `Order_copy` 0x567220 of its
                // plan's, target `+0x1C` included (link copied there too), but `Lieutenant_expand_plans` 0x493D40
                // expands an intimidate (19) / recruit (15) only without a target (`+0x1C` == 0), so the only kind
                // whose risk reads the target (19, `Order_risk` 0x567660) never has one in an area copy (run 45 J)
                if let Some(pk) = p.plans_b.iter().position(|pl| pl.f_68 == hid) {
                    d += head_danger(&p.plans_b[pk].head, week_target(w, lt, pk), gi, &terr);
                }
                last = Some(hid);
            }
            out.push(ArmEntry { score: firearms(w, person) + d, person });
        }
    }
    out
}

fn gang_of(w: &World, g: ObjId) -> &formats::save::objects::person::Gang {
    match &w.obj(g).data {
        ObjData::Gang(x) => x,
        _ => unreachable!("gang object"),
    }
}

/// `Hood_set_weapon` 0x6F9970: weapon `+0xC4`; weapons 1–3 draw `rand() % 3 + 1` into the sprite variant `+0x60`,
/// others set it to 0; then the sprite `+0x0C` (a signed short) loses its remainder mod 4 (C `%`) and gets the
/// variant added (decompiled; run 36 D: the sprites of the armed people after the week processing,
/// tests/run35_week_fields.rs).
pub fn set_weapon(w: &mut World, id: ObjId, weapon: u8) {
    let v = if (1..=3).contains(&weapon) { w.rng.below(3) + 1 } else { 0 };
    // run 36 F (emulator, tests/run36_set_weapon.rs): the switch of 0x6F9970 keeps only the weapons 0..5, 9, 10 and 11;
    // any other value is stored as 0
    let weapon = if matches!(weapon, 0..=5 | 9..=11) { weapon } else { 0 };
    let d = &mut w.obj_mut(id).data;
    match d {
        ObjData::Hood(p) => p.weapon = weapon,
        ObjData::T1C(p) => p.base.weapon = weapon,
        ObjData::T1F(p) => p.base.base.weapon = weapon,
        _ => return,
    }
    if let Some(hb) = crate::tick::people::hood_base_mut(d) {
        hb.base.f_60 = v as u8;
    }
    if let Some(e) = d.actor_mut().map(|a| &mut a.base) {
        let s = e.f_0c as i16;
        e.f_0c = (s - s % 4).wrapping_add(v as i16) as u16;
    }
}

/// Options to fix original bugs in [`gang_ai_arm`] (all off = the original).
#[derive(Debug, Clone, Copy, Default)]
pub struct ArmFixes {
    /// GA15: hand the weapons out from the highest score down.
    pub ga15: bool,
}

/// What [`gang_ai_arm`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArmResult {
    /// (person, weapon) in hand-out order.
    pub given: Vec<(ObjId, u8)>,
    /// Some lieutenant had schedule slots (scored, see [`arm_scores`]).
    pub slots_skipped: bool,
}

/// `Gang_ai_arm` 0x6DBFE0 for AI gang `gi` (the caller checks `GangIsAi` 0x46C4B0): scores, sort, hand-out.
pub fn gang_ai_arm(w: &mut World, gi: usize, fixes: ArmFixes) -> ArmResult {
    let (entries, slots_skipped) = arm_scores(w, gi);
    let mut sorted = arm_sort(entries, &mut w.rng, &|p: &ArmEntry, n: &ArmEntry| score_compare(p.score, n.score));
    if fixes.ga15 {
        sorted.reverse();
    }
    let gd = crate::week::gang_data(w, gi);
    let stock = [gd.stock_weapon10, gd.stock_weapon3, gd.stock_weapon1, gd.stock_weapon2, gd.stock_weapon9]
        .map(|x| x as i32);
    let kinds = crate::gang_ai_plan::arm_handout(stock, sorted.len());
    let mut given = Vec::with_capacity(sorted.len());
    for (e, k) in sorted.iter().zip(kinds) {
        set_weapon(w, e.person, k);
        given.push((e.person, k));
    }
    ArmResult { given, slots_skipped }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0x4A3EC0 in the emulator (EmuCall, `-Proj 2`, game copy re/original): list nodes 0x20000000 + 0x10 i
    /// (`+0` → entry 0x20001000 + 8 i = (score, i), `+4` next, `+8` prev), head at 0x20002000, comparator 0x6DD1E0,
    /// rand seed 0x9008E4. Rows: (seed, scores, order of i after, seed after).
    #[test]
    fn list_sort_golden() {
        let cases: [(u32, &[i32], &[usize], u32); 3] = [
            (0x1234, &[5, 3, 5, 1, 3, 9, 5], &[3, 4, 1, 2, 0, 6, 5], 352789304),
            (7, &[2, 2, 2, 2, 2], &[4, 3, 2, 0, 1], 4029102),
            (0xABCDEF, &[30, 10, 20, 10, 40, 20, 25, 0, 10], &[7, 1, 8, 3, 2, 5, 6, 0, 4], 833027738),
        ];
        for (seed, scores, want, seed_after) in cases {
            let mut rng = GameRng::new(seed);
            let v: Vec<usize> = (0..scores.len()).collect();
            let got = list_sort(v, &mut rng, &|p: &usize, n: &usize| score_compare(scores[*p], scores[*n]));
            assert_eq!(got, want, "seed {seed:#x}");
            assert_eq!(rng.seed, seed_after);
        }
    }

    /// 0x4A3EC0 with lieutenant comparator 0x4959D0: alternating scores contain equal-score ties.
    #[test]
    fn lieutenant_sort_ties_match_original() {
        let scores = [5, 3, 5, 3, 5, 3];
        let mut rng = GameRng::new(0x9008E4);
        let got = list_sort((0..scores.len()).collect(), &mut rng, &|p: &usize, n: &usize| {
            score_compare(scores[*n], scores[*p])
        });
        assert_eq!(got, vec![0, 4, 2, 3, 1, 5]);
        assert_eq!(rng.seed, 0xEB447E7E);
    }

    #[test]
    fn arm_sort_ascending() {
        let scores = [7, 1, 7, 3, 0];
        let mut rng = GameRng::new(99);
        let got = arm_sort((0..5usize).collect(), &mut rng, &|p: &usize, n: &usize| score_compare(scores[*p], scores[*n]));
        let s: Vec<i32> = got.iter().map(|&i| scores[i]).collect();
        assert_eq!(s, vec![0, 1, 3, 7, 7]);
        assert_eq!(arm_sort(vec![5usize], &mut rng, &|_: &usize, _: &usize| 0), vec![5]);
    }

    #[test]
    fn risk() {
        let mut own = BitGrid { w: 40, h: 32, data: vec![0; 40 * 32 / 8].into() };
        own.data[0] = 0x80; // block (0, 0)
        let mut rival = BitGrid { w: 40, h: 32, data: vec![0; 40 * 32 / 8].into() };
        rival.data[0] = 0x40; // block (1, 0)
        let empty = BitGrid { w: 0, h: 0, data: vec![].into() };
        let t = [&own, &rival];
        assert_eq!(order_risk(0, (2, 2), &empty, None, 0, &t), 1);
        assert_eq!(order_risk(0, (7, 2), &empty, None, 0, &t), 2);
        assert_eq!(order_risk(0, (12, 2), &empty, None, 0, &t), 3);
        assert_eq!(order_risk(0x1A, (2, 2), &empty, None, 0, &t), 3);
    }
}
