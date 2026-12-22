// SPDX-License-Identifier: GPL-3.0-or-later
//! Carrying out the plans of a lieutenant (`+0x200`): the bridge from the plan list to the men's orders.
//!
//! The original does this through the week schedule: `0x48FF60` copies the plans to `+0x258`, fills the schedule
//! `+0x248`, `Lieutenant_reschedule` 0x496310 groups the slots, `Lieutenant_form_squad` 0x495C00 makes the leader
//! and `Gangster_take_plan_order` 0x4C8BB0 appends the order to his queue `+0x88`; the leader's tick picks it up
//! (`Gangster_next_order`, `sim::tick::order_steps`). Only the end of that chain is ported here, for the case of
//! **one group led by the lieutenant himself** (form_squad prefers a 0x1F as leader): the plans' heads are copied
//! to the lieutenant's queue in list order, and his squad (`hoods_a`, as many as the largest manpower needs) moves
//! into his group list `+0x114` with `+0xBC` = him, which is where `Gangster_squad_ready` / `walk_squad` look.
//!
//! [`start_week`] below is the fuller port of the chain (several groups, schedule slots, gathering orders); this
//! shortcut stays for callers that expect the lieutenant to lead.
//!
//! The schedule itself (several groups at once, hourly slot order, gathering orders 0x80A0 before a plan whose
//! people are away from the HQ, the plan state `+0x54` = 1 of a started plan) is in [`start_week_with`] /
//! [`reschedule`] (emulator goldens `weekstart_golden`, `reschedule_golden`), the removal of a finished plan in
//! `tick::order_steps2::lieutenant_order_done` (0x495770). The shortcut [`start_plans`] (used by the order
//! tests only) queues in plan list order.

use crate::actions;
use crate::plans::world::{plan_id, plan_link};
use crate::tick::people;
use crate::world::{Link, ObjData, ObjId, Ref, World};
use formats::save::objects::person::Route;

/// What [`start_plans`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Started {
    /// The plan ids whose orders were queued, in queue order.
    pub plans: Vec<i32>,
    /// The hoods that joined the group.
    pub members: Vec<ObjId>,
    /// [`start_week_with`]: what 0x48FF60 returns (1 = started; 0 when the plan check of the week copies failed or
    /// a person could not be picked). `Gang_ai_plan` 0x6D4690 sacks a job lieutenant whose start returned 0
    /// (`Gang_remove_member` 0x6D87A0, run 34 J).
    pub ok: bool,
    /// Bug GA27 (docs/BUGS.md): the whole-week pass's leader pick found nobody, where the original goes on with NULL
    /// and crashes (`Gangster_from_hood` 0x4D9C20 / vtable `+8` of NULL). Without the fix ([`set_fix_ga27`]) the
    /// port leaves that plan unstarted and goes on; with it the week start ends there (returns 0, `ok` false).
    pub crash_ga27: bool,
}

static FIX_GA27: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// GA27 (docs/BUGS.md): `Lieutenant_start_week` 0x48FF60 tests the whole-week pass's leader pick like the pass's
/// later picks (a failed pick ends the week start, 0x48FF60 returns 0) instead of going on with NULL (process flag,
/// off = as close to the original as the port gets; set at start-up like GA26).
pub fn set_fix_ga27(on: bool) {
    FIX_GA27.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn fix_ga27() -> bool {
    FIX_GA27.load(std::sync::atomic::Ordering::Relaxed)
}

/// Queues the orders of all plans of lieutenant `lt` on his own queue and forms his group. Plans whose order is
/// already queued or running are not queued again (`+0x54` of the plan is not saved: the queue is compared by the
/// order id `+4` / `+6`, which the plan's head keeps). Returns what was started.
pub fn start_plans(w: &mut World, lt: ObjId) -> Started {
    let mut out = Started::default();
    if !matches!(w.obj(lt).data, ObjData::T1F(_)) {
        return out;
    }
    // the week copies `+0x258` (0x48FF60), which `Lieutenant_order_done` updates
    crate::plans::world::make_week_copies(w, lt);
    let ObjData::T1F(f) = &w.obj(lt).data else { return out };
    let heads: Vec<(i32, formats::save::objects::person::RouteHead, Option<ObjId>)> = f
        .plans_b
        .iter()
        .enumerate()
        .map(|(k, p)| (plan_id(p), p.head.clone(), plan_link(w, lt, "plans_b.head", k)))
        .collect();
    let need = heads.iter().map(|h| usize::from(h.1.f_11)).max().unwrap_or(0).saturating_sub(1);
    // the group: the lieutenant leads (`+0xC0` = himself); the first `need` squad hoods follow him
    let squad: Vec<ObjId> = w.obj(lt).child_list("hoods_a").to_vec();
    for h in squad.into_iter().take(need) {
        actions::attach(w, h, lt, "hoods");
        let o = w.obj_mut(h);
        o.links.retain(|l| l.field != "+0xBC");
        o.links.push(Link { field: "+0xBC", at: [0; 3], target: Ref::To(lt) });
        out.members.push(h);
    }
    let o = w.obj_mut(lt);
    o.links.retain(|l| l.field != "+0xC0");
    o.links.push(Link { field: "+0xC0", at: [0; 3], target: Ref::To(lt) });
    for (id, mut head, target) in heads {
        if plan_flags_of(&head) & 0x20 == 0 {
            continue;
        }
        // the order timer `+0x08` = the crime.txt order time (the business steps compare it with that value to
        // act once per visit); the original sets it by type in `Gangster_take_plan_order` 0x4C8BB0 (game `+0x16F8 +
        // 0x20 type`, [`take_plan_order`], the real path in [`start_week`]); this test shortcut fills a zero only
        if head.f_08 == 0 {
            head.f_08 = w.tables.crimes.get(usize::from(head.f_10)).map_or(0, |c| c.order_time) as i16;
        }
        let o = w.obj_mut(lt);
        let Some(hb) = people::hood_base_mut(&mut o.data) else { break };
        if hb.routes.iter().any(|r| r.head.f_06 == head.f_06 && r.head.f_04 == head.f_04) {
            continue;
        }
        let k = hb.routes.len() as u32;
        hb.routes.push(Route { head, steps: Vec::new() });
        if let Some(t) = target {
            o.links.push(Link { field: "routes_88.+0x1C", at: [k, 0, 0], target: Ref::To(t) });
        }
        out.plans.push(id);
    }
    out
}

fn plan_flags_of(h: &formats::save::objects::person::RouteHead) -> u16 {
    crate::orders::OrderFlags::from_saved(h.bits_0c).0
}

// ---------------------------------------------------------------------------------------------------------------
// The chain 0x48FF60 -> Lieutenant_reschedule 0x496310 -> form_squad 0x495C00 -> take_plan_order 0x4C8BB0
// ---------------------------------------------------------------------------------------------------------------

/// `Gangster_take_plan_order` 0x4C8BB0, the part that changes the order head before the copy is appended to the
/// leader's queue (`OrderQueue_append` 0x568FE0): by order type
///
/// - 1, 3, 14, 20, 23, 24, 26, 29, 31: unchanged; 2, 6, 9: timer `+0x08` = 0;
/// - 0: the place goes to the pavement, [`go_to_place`] (the caller does it: it needs the map and draws);
/// - 7, 8, 12, 15, 17, 18, 19, 21, 25, 27, 28, 30: timer = the crime.txt order time (`order_time`);
/// - 13 (lie low): place = gang `+0x2D6`; 16 (return to base): place = gang `+0x2D0` (`hq`);
/// - 25, 27, 28 (bomb, smash up, torch): flag bit 2 when the place is at the middle (`x % 5 == 2 && y % 5 == 2`);
/// - 12 and 18 also call `BitGrid_alloc` 0x4124E0(200, 160) on the template's grid `+0x34` (the queued order's
///   `+0x38`; disassembly 0x4C8F7D / 0x4C9203; the grid is zeroed whether or not it is resized): 18 before
///   `Order_reset` copies the template, so the queued extort order holds a zeroed 200 x 160 grid (run 35 M4, field
///   compare of the emulated processing: every extort order of the computer gangs); 12 after the copy (the queued
///   order keeps the template's grid). Scheduled groups use a temporary head (0x566900 + `Order_copy`), so
///   those changes do not reach their week copies. The whole-week pass at 0x4912EB passes the real week head;
///   [`take_direct_plan_order`] retains its mutations separately from the queued copy;
/// - 5 (adjust protection) is not queued: 0x4C9820 applies it at once ([`adjust_protection`], called from
///   [`crate::plans::world::make_week_copies`], the only place a type-5 plan reaches 0x4C8BB0);
/// - every other type (4, 10, 11, 22, 32 ..) is **not taken** (returns 0).
///
/// Returns `false` when the order is not queued.
pub fn take_plan_order(head: &mut formats::save::objects::person::RouteHead, order_time: i16, hq: [i16; 2], lie_low: [i16; 2]) -> bool {
    take_plan_order_in(crate::map_size::MapSize::FIXED, head, order_time, hq, lie_low)
}

/// [`take_plan_order`] with the template grid of the rule size `rule` (run 82 f: 200 × 160 unless a Fan large city).
pub fn take_plan_order_in(rule: crate::map_size::MapSize, head: &mut formats::save::objects::person::RouteHead, order_time: i16, hq: [i16; 2], lie_low: [i16; 2]) -> bool {
    let t = head.f_10;
    match t {
        0 | 1 | 3 | 14 | 20 | 23 | 24 | 26 | 29 | 31 => {}
        2 | 6 | 9 => head.f_08 = 0,
        7 | 8 | 12 | 15 | 17 | 18 | 19 | 21 | 25 | 27 | 28 | 30 => head.f_08 = order_time,
        13 => {
            head.pos_14.x = lie_low[0];
            head.pos_14.y = lie_low[1];
        }
        16 => {
            head.pos_14.x = hq[0];
            head.pos_14.y = hq[1];
        }
        _ => return false,
    }
    if t == 18 {
        head.grid_38 = rule.tile_grid();
    }
    if matches!(t, 25 | 27 | 28) && head.pos_14.x % 5 == 2 && head.pos_14.y % 5 == 2 {
        let f = people::order_flags(head) | 4;
        people::set_order_flags(head, f);
    }
    true
}

/// 0x4C8BFD..0x4C8C12, type 0 (Go to) at the start of 0x4C8BB0: a place that is not a building (`Pos_is_building`
/// 0x6064C0) is moved into a pavement quarter of its tile (`Pos_pavement_sub` 0x607E80), in the head it is given. Two
/// draws when it was not in one. The computer gangs' guard orders are there already, a place the player picked on the
/// map often is not.
fn go_to_place(map: &crate::map::Map, rng: &mut crate::rng::GameRng, head: &mut formats::save::objects::person::RouteHead) {
    let at = &mut head.pos_14;
    if head.f_10 != 0 || map.tile(at.x.into(), at.y.into()).is_some_and(|t| t.is_building()) {
        return;
    }
    let mut p = crate::behaviour::Pos { x: at.x, y: at.y, sx: at.f_4 as i8, sy: at.f_5 as i8 };
    crate::path::pavement_sub(map, rng, &mut p);
    (at.f_4, at.f_5) = (p.sx as u8, p.sy as u8);
}

/// 0x4912EB passes the weekly plan's own head to 0x4C8BB0. Type 12 allocates the source grid after the queue
/// copy; type 18 allocates it before copying. Scheduled groups at 0x496A49 instead pass a temporary head.
fn take_direct_plan_order(
    rule: crate::map_size::MapSize,
    source: &mut formats::save::objects::person::RouteHead,
    order_time: i16,
    hq: [i16; 2],
    lie_low: [i16; 2],
) -> Option<formats::save::objects::person::RouteHead> {
    let mut queued = source.clone();
    if !take_plan_order_in(rule, &mut queued, order_time, hq, lie_low) {
        return None;
    }
    *source = queued.clone();
    if source.f_10 == 12 {
        source.grid_38 = rule.tile_grid();
    }
    Some(queued)
}

/// Adjust protection, order type 5 (`0x4C9820`, called by `Gangster_take_plan_order` 0x4C8BB0 with ECX = the
/// lieutenant from the week copies of 0x48FF60, 0x4903C4..0x4903D0; disassembly 0x4C9820..0x4C9965): for every
/// block (x outer, y inner) whose bit is set in the order's grid (head `+0x28`), the block byte `+0x79 + gang`
/// (`lt +0x84 & 0x1F`) = the level (head `+0x20`, low byte), and every tile of pointer slots 5..8, 10..13, 15..18
/// of kind 3 or 9 whose controller (vt `+0xA8`) has type byte 0x0F and whose owner (vt `+0xB0`) is the
/// lieutenant's gang (`+0x74`) gets vt `+0x138` = record PR (`+0x3A`) × level × 50 / 100 into `+0x4E` (a linked
/// part forwards its slots to the anchor). The same write as the AI's Increase Protection, with the level given.
pub fn adjust_protection(w: &mut World, lt: ObjId, grid: &formats::save::objects::BitGrid, level: i16) {
    let Some(gang) = actions::gang_of(w, lt) else { return };
    let g = actions::gang_index(w, gang);
    let (bw, bh) = (w.game.city.blocks_w as usize, w.game.city.blocks_h as usize);
    for bx in 0..bw {
        for by in 0..bh {
            if !people::grid_bit(grid, bx as i32, by as i32) {
                continue;
            }
            let bi = by * bw + bx;
            if usize::from(g) < w.gang_bytes() {
                w.game.city.blocks[bi].v_79[usize::from(g)] = level as u8;
            }
            for row in 1..4 {
                for col in 0..4 {
                    let (tb, tk) = crate::tile_sale::virtual_tile(w, bi, crate::block_lots::tile_of(row * 5 + col));
                    let kind = w.game.city.blocks[tb].tiles[tk].base.b_7;
                    if kind != 3 && kind != 9 {
                        continue;
                    }
                    let (ctrl, owner) = w
                        .tile_links
                        .find(tb, tk)
                        .map_or((None, None), |l| (l.f_2c.obj(), l.f_30.obj()));
                    let ctrl_type = ctrl.map(|c| w.obj(c).data.entity().map_or(0, |e| e.kind));
                    if ctrl_type != Some(0x0F) || owner != Some(gang) {
                        continue;
                    }
                    let ty = match &w.game.city.blocks[tb].tiles[tk].body {
                        formats::save::city::TileBody::Kind3 { k3, .. }
                        | formats::save::city::TileBody::Kind9 { k3, .. }
                        | formats::save::city::TileBody::Kind5 { k3, .. } => k3.b_44,
                        _ => continue,
                    };
                    let pr = w.game.economy.businesses.get(usize::from(ty)).map_or(0, |r| r.protection as i16);
                    if let formats::save::city::TileBody::Kind3 { k3, .. }
                    | formats::save::city::TileBody::Kind9 { k3, .. }
                    | formats::save::city::TileBody::Kind5 { k3, .. } = &mut w.game.city.blocks[tb].tiles[tk].body
                    {
                        k3.w_4e = (i32::from(level) * i32::from(pr) * 50 / 100) as u16;
                    }
                }
            }
        }
    }
}

/// Rank of a person for [`form_squad`]'s leader choice: lieutenant 0x1F > gangster 0x1C > hood 0x1D.
fn rank(w: &World, p: ObjId) -> u8 {
    match &w.obj(p).data {
        ObjData::T1F(_) => 2,
        ObjData::T1C(_) => 1,
        _ => 0,
    }
}

/// A new gangster (type 0x1C, ctor 0x4C3760 + `Hood_copy_from` 0x4D9C20) made from plain hood `h`, which is
/// removed; the gangster joins the lieutenant's gangsters `+0x1C0` (`type1c`) with `+0xC0` = the lieutenant.
/// Run 49 d6 (decompile of `Lieutenant_form_squad` 0x495C00): the hood is taken out of the lieutenant's `+0x1A0`
/// (inlined list removal), retired (vt `+8`), then the gangster is appended to the lieutenant's `+0x1C0` by
/// `List_append` 0x45C970 (0x495F22: `ECX` = `ESI + 0x1C0`) and gets the slot car (`+0x154`);
/// nothing in 0x495C00 fills his garage, so it stays as `Hood1C_ctor` made it (empty here).
fn make_gangster(w: &mut World, h: ObjId, lt: ObjId, next_order_id: &mut i16) -> Option<ObjId> {
    let ObjData::Hood(hood) = &w.obj(h).data else { return None };
    let mut hood = (**hood).clone();
    hood.base.base.base.base.base.kind = 0x1C;
    // run 31 A (emulator fs_sq / fs_m): 0x4D9C20 copies the hood's order into a new order object (one order id, as
    // `street_order::from_hood`), then 0x495C00 deletes the new gangster's order `+0x54` (0x495D4A..) and clears his
    // queue `+0x88` (`OrderList_clear` at 0x495D6A)
    if hood.base.base.base.route.is_some() {
        let _ = people::new_order(next_order_id);
    }
    hood.base.base.base.route = None;
    hood.base.routes.clear();
    let t = formats::save::objects::person::Type1C {
        garage: formats::save::objects::vehicle::Garage { f_4: 0, cars: vec![], trucks: vec![] },
        base: hood,
        f_134: 0,
        f_138: 0,
        f_13c: 0,
        hoods: vec![],
        routes: vec![],
        b_0: 0,
    };
    // 0x4D9C20 -> 0x6F8A70 -> 0x461300: gang +0x74, old gang +0x78 and +0xC0 copied, +0xBC = 0
    let links = actions::copied_links(w, h, &["+0x74", "+0x78", "+0xC0"]);
    // 0x495C00: `List_remove` when `+0xBC` is set, then the old hood's vtable +8: retired, not freed
    // (life state 3, game list +0x24; run 14, was `remove_object`)
    actions::detach(w, h);
    actions::retire_later(w, h);
    let new = w.add_object(crate::world::Class::T1C, ObjData::T1C(Box::new(t)), None);
    // `Entity_copy` 0x7128B0 calls the new object's vt `+4` with the hood's position, so he heads his tile's list from
    // here on (a later walk of that list meets him in this place: native, a collect order kept for a second week,
    // where an intruder fought the squad in list order)
    w.place_on_map(new);
    actions::copy_flags64(w, new);
    w.obj_mut(new).links.extend(links);
    w.reindex();
    actions::refresh_attitudes(w, new);
    actions::attach(w, new, lt, "type1c");
    set_link(w, new, "+0xC0", Some(lt));
    Some(new)
}

fn set_link(w: &mut World, id: ObjId, field: &'static str, to: Option<ObjId>) {
    let o = w.obj_mut(id);
    o.links.retain(|l| !(l.field == field && l.at == [0; 3]));
    if let Some(t) = to {
        o.links.push(Link { field, at: [0; 3], target: Ref::To(t) });
    }
}

/// 0x495C00's demotion of a 0x1C squad member (see [`form_squad`]): returns the new hood (no owner yet).
fn gangster_to_member_hood(w: &mut World, lt: ObjId, c: ObjId, next_order_id: &mut i16) -> Option<ObjId> {
    // +0x114 freed: the nodes only; the hoods keep +0xBC
    for h in w.obj(c).child_list("hoods").to_vec() {
        if w.obj(h).owner == Some((c, "hoods")) {
            w.obj_mut(h).owner = None;
        }
    }
    if let Some(l) = w.obj_mut(c).children.iter_mut().find(|l| l.field == "hoods") {
        l.ids.clear();
    }
    // 0x4A24D0 (out of +0x1C0) and vt +8: `convert_to_hood` retires him (which also leaves his owner's list)
    // The copy takes one serial per current / queued order from the same global as this reschedule.
    // Keep its World-based counter in step with the caller's live counter (S4 W41 tick 12386).
    w.order_serial = *next_order_id;
    let h = actions::convert_to_hood(w, c);
    *next_order_id = w.order_serial;
    let h = h?;
    replace_slot_person(w, lt, c, h);
    Some(h)
}

/// 0x495C00's `*local_14 = new`: the lieutenant's slot persons (`slots.+0`) that named `old` name `new`.
fn replace_slot_person(w: &mut World, lt: ObjId, old: ObjId, new: ObjId) {
    for l in w.obj_mut(lt).links.iter_mut() {
        if l.field == "slots.+0" && l.target == Ref::To(old) {
            l.target = Ref::To(new);
        }
    }
}

/// `Lieutenant_form_squad` 0x495C00: the leader of `members` is the first of the best rank (lieutenant, gangster,
/// hood); a plain hood leader becomes a gangster ([`make_gangster`]). The others join his `+0x114` list (`hoods`,
/// `+0xBC` = leader). Returns the leader (None for an empty group).
///
/// A gangster (0x1C) that is not the leader is turned back into a plain hood first (0x495C00, both branches): a
/// new 0x1D (`Hood_ctor` 0xCC + `Hood_copy_from_gangster` 0x6F8B60, links `+0x74`/`+0x78`/`+0xBC`/`+0xC0`
/// copied), the gangster leaves the lieutenant's gangsters `+0x1C0` (0x4A24D0), his own squad list `+0x114` is
/// freed node by node (its hoods keep `+0xBC` = him but are in no list any more), his vtable `+8` retires him, and
/// the member entry (`*local_14`, the slot's person) becomes the new hood, which then joins the leader's `+0x114`
/// like any member. `members` is updated in place, as are the lieutenant's slot persons (`slots.+0`) that named
/// the gangster. Run 19: a promoted gangster (`gangster_die::promote` keeps the hood's game id) was found again by
/// `schedule_cleanup`'s id lookup and joined a squad as a 0x1C (a shipped save / save A week 6 save failure).
/// A promoted hood leader's entry names the new gangster the same way (before run 19 the retired hood stayed in
/// the group and was appended to the new gangster's `+0x114`).
/// (On the World's order serial `World::order_serial`; [`form_squad_cars`] takes the counter.)
pub fn form_squad(w: &mut World, lt: ObjId, members: &mut [ObjId]) -> Option<ObjId> {
    let mut serial = w.order_serial;
    let r = form_squad_cars(w, lt, members, None, &mut serial);
    w.order_serial = serial;
    r
}

/// [`form_squad`] on schedule slots, as `Lieutenant_reschedule` 0x496310 calls it: `cars[i]` is the car `+0x14`
/// of member i's slot; the leader's `+0x154` = his slot's car (`local_30`, written also when none, on the new
/// gangster for a promoted hood).
pub fn form_squad_cars(
    w: &mut World,
    lt: ObjId,
    members: &mut [ObjId],
    cars: Option<&[Option<ObjId>]>,
    next_order_id: &mut i16,
) -> Option<ObjId> {
    let best = members.iter().map(|&m| rank(w, m)).max()?;
    let li = members.iter().position(|&m| rank(w, m) == best)?;
    // run 31 A: every plain hood of the group leaves the lieutenant's `+0x1A0` (0x495C00: the hood leader unlinked by
    // hand, the others `List_remove` at 0x496073 / 0x496258), also a kept street-squad entry (`crate::lt_squad`)
    // that the World owns by his squad leader's `+0x114` (`attach` / `retire` below take him out of that one)
    for &m in members.iter() {
        if rank(w, m) == 0 {
            if let Some(c) = w.obj_mut(lt).children.iter_mut().find(|c| c.field == "hoods_a") {
                c.ids.retain(|&x| x != m);
            }
        }
    }
    let mut leader = members[li];
    if best == 0 {
        let old = leader;
        leader = make_gangster(w, old, lt, next_order_id)?;
        members[li] = leader;
        replace_slot_person(w, lt, old, leader);
    }
    if let Some(cars) = cars {
        set_link(w, leader, "+0x154", cars.get(li).copied().flatten());
    }
    for m in members.iter_mut() {
        if *m == leader || w.is_removed(*m) {
            continue;
        }
        if matches!(w.obj(*m).data, ObjData::T1C(_)) {
            if let Some(h) = gangster_to_member_hood(w, lt, *m, next_order_id) {
                *m = h;
            }
        }
        let m = *m;
        actions::attach(w, m, leader, "hoods");
        set_link(w, m, "+0xBC", Some(leader));
    }
    if leader == lt {
        set_link(w, lt, "+0xC0", Some(lt));
    }
    // `+0x64` bit 19 (`Hood1C_tick` then ticks his hoods, `tick::people::squad_tick`): not written by
    // `Lieutenant_form_squad` 0x495C00 (run 49 d6). Found (run 49 d7): `Civilian_ctor` 0x5D1D20 sets it (word
    // `& .. | 0x80018`: bits 3, 4, 19) for every person, and the only other writer is `Tail_follow` 0x5E0160's
    // clear / restore around the tail's own tick, so every leader already has it; the set below is a no-op for
    // ctor-made people (`actions::copy_flags64` gives copies 0x80018 too); save probe (490 saves): every person has
    // it. The port's former set here (a no-op on every loaded world) was removed in run 50 d2 (goldens
    // run30_tick_draws, run35_chain, run35_week_fields unchanged).
    Some(leader)
}

/// Queues `head` on `leader` after [`take_plan_order`]'s changes. Returns false when the type is not taken or the
/// order is already in his queue (same id). A taken type makes the queued order object (`Order_ctor` 0x568670 in
/// 0x4C8BB0: one order serial; `Order_reset` 0x568810 then gives it the head's `+4` / `+6`; run 34 U2, emulator
/// serial trace of a shipped save's processing).
fn queue_order(
    w: &mut World,
    g: ObjId,
    leader: ObjId,
    mut head: formats::save::objects::person::RouteHead,
    target: Option<ObjId>,
    next_order_id: &mut i16,
) -> bool {
    let (hq, lie) = match &w.obj(g).data {
        ObjData::Gang(gd) => ([gd.pos_2d0.x, gd.pos_2d0.y], [gd.pos_2d6.x, gd.pos_2d6.y]),
        _ => ([-1, -1], [-1, -1]),
    };
    let time = w.tables.crimes.get(usize::from(head.f_10)).map_or(0, |c| c.order_time) as i16;
    if !take_plan_order_in(w.rule_size(), &mut head, time, hq, lie) {
        return false;
    }
    *next_order_id = next_order_id.wrapping_add(1);
    let o = w.obj_mut(leader);
    let Some(hb) = people::hood_base_mut(&mut o.data) else { return false };
    if hb.routes.iter().any(|r| r.head.f_06 == head.f_06 && r.head.f_04 == head.f_04) {
        return false;
    }
    let k = hb.routes.len() as u32;
    hb.routes.push(Route { head, steps: Vec::new() });
    if let Some(t) = target {
        o.links.push(Link { field: "routes_88.+0x1C", at: [k, 0, 0], target: Ref::To(t) });
    }
    true
}

fn t1f_of(w: &World, lt: ObjId) -> &formats::save::objects::person::Type1F {
    match &w.obj(lt).data {
        ObjData::T1F(f) => f,
        _ => panic!("not a lieutenant"),
    }
}

fn t1f_of_mut(w: &mut World, lt: ObjId) -> &mut formats::save::objects::person::Type1F {
    match &mut w.obj_mut(lt).data {
        ObjData::T1F(f) => f,
        _ => panic!("not a lieutenant"),
    }
}

/// Queues week copy `k` (`+0x258`) of lieutenant `lt` on `leader` and marks it started (`+0x54` = 1).
fn start_plan(w: &mut World, g: ObjId, lt: ObjId, leader: ObjId, k: usize, out: &mut Started, next_order_id: &mut i16, direct_head: bool) -> bool {
    let (id, mut head) = {
        let p = &t1f_of(w, lt).plans_b[k];
        (plan_id(p), p.head.clone())
    };
    if plan_flags_of(&head) & 0x20 == 0 {
        return false;
    }
    let target = plan_link(w, lt, "plans_b.head", k);
    if head.f_10 == 0 {
        go_to_place(&w.place_map_shared(), &mut w.rng, &mut head);
        if direct_head {
            t1f_of_mut(w, lt).plans_b[k].head.pos_14 = head.pos_14.clone();
        }
    }
    if direct_head {
        let (hq, lie) = match &w.obj(g).data {
            ObjData::Gang(gd) => ([gd.pos_2d0.x, gd.pos_2d0.y], [gd.pos_2d6.x, gd.pos_2d6.y]),
            _ => ([-1, -1], [-1, -1]),
        };
        let time = w.tables.crimes.get(usize::from(head.f_10)).map_or(0, |c| c.order_time) as i16;
        let rule = w.rule_size();
        let Some(queued) = take_direct_plan_order(rule, &mut t1f_of_mut(w, lt).plans_b[k].head, time, hq, lie) else { return false };
        head = queued;
    }
    let ok = queue_order(w, g, leader, head, target, next_order_id);
    if ok {
        t1f_of_mut(w, lt).plans_b[k].f_54 = 1;
        out.plans.push(id);
    }
    ok
}

/// `Lieutenant_schedule_cleanup` 0x494D50, the plan part: a plan whose target (`+0x18`, validity test 0x567490:
/// no target, or a target whose life bits `+0x24 & 0x38000000` are clear or "replaced") is gone is removed from
/// every hourly entry of the slots and deleted ([`crate::plans::world::remove_plan`]).
/// Before that the person pass: an arrested slot person (life bits clear, `+0x84` bit 7) empties his slot and
/// sets `+0x280`; a dead / replaced one is looked up by his id (`Game_object_by_id`): the new object stays in the
/// slot unless it too is dead or arrested, then (a 0x1D leaves his gangster's `+0x114`, `+0xBC`; he goes on the
/// graveyard list `+0x1C4`) the slot is emptied and `+0x17A` set. After the plan pass, when slots
/// were emptied: [`crate::tick::order_chain::cleanup_rest`] (manpower cut / hours dropped, compaction, the sorted
/// re-placement; random pivots). Sets and returns `(+0x17A, +0x280)` ([`World::lieutenant_week_flags`]).
/// The plan list is the week copies `+0x258` (`plans_b`, made by [`start_week_with`]), as in the original: the cut
/// and the deletion touch only the week's copy, so a repeating plan (flag bit 0x200) keeps its manpower and stays
/// in `+0x200` for the next week. A "replaced" target (life bits 0x18000000) is followed by its id (0x567490 calls
/// `Game_object_by_id` 0x664E30 and stores the result as the target `+0x18` of its `this`, the link
/// `plans_b.head`; none → the plan is gone).
pub fn schedule_cleanup(w: &mut World, lt: ObjId) -> (bool, bool) {
    let (mut dead, mut arrested) = (false, false);
    let n = t1f_of(w, lt).slots.len();
    let mut persons: Vec<Option<ObjId>> = (0..n)
        .map(|k| w.obj(lt).links.iter().find(|l| l.field == "slots.+0" && l.at == [k as u32, 0, 0]).and_then(|l| l.target.obj()))
        .collect();
    let f84 = |w: &World, o: ObjId| w.obj(o).data.hood_base().map_or(0, |h| h.flags);
    let gone = |w: &World, o: ObjId| w.is_removed(o) || w.obj(o).data.life_state().unwrap_or(0) != 0;
    for slot in persons.iter_mut() {
        let Some(p) = *slot else { continue };
        if !gone(w, p) {
            if f84(w, p) & 0x80 != 0 {
                arrested = true;
                *slot = None;
            }
            continue;
        }
        w.refresh_index();
        let new = w.obj(p).data.game_id().and_then(|g| w.lookup(g)).filter(|&o| !w.is_removed(o));
        *slot = new;
        let Some(q) = new else { continue };
        if gone(w, q) || f84(w, q) & 0x80 != 0 {
            if matches!(w.obj(q).data, ObjData::Hood(_)) {
                if let Some(leader) = w.obj(q).links.iter().find(|l| l.field == "+0xBC").and_then(|l| l.target.obj()) {
                    if w.obj(q).owner == Some((leader, "hoods")) {
                        actions::detach(w, q);
                    }
                    // run 56 a: then `List_add_unique` 0x45C670 on the graveyard game `+0x1C4` (disassembly
                    // 0x494F72..0x494F82, after the `+0x114` walk, whenever he has a leader); the slow half's B16
                    // ticks him there (default city seed 7 week 6 tick 8460: a dying hood of a gangster made from a
                    // dead lieutenant's hood)
                    w.list_add_unique(crate::world::GameList::Graveyard, q);
                }
            }
            dead = true;
            *slot = None;
        }
    }
    // the unsaved week bytes `+0x17A` / `+0x280` (only set here; `world/lt_flags.rs`)
    if dead {
        w.lt_flag_set(lt, World::LT_RESCHEDULE);
    }
    if arrested {
        w.lt_flag_set(lt, World::LT_ARRESTED);
    }
    let ids: Vec<(usize, i32)> = t1f_of(w, lt).plans_b.iter().enumerate().map(|(k, p)| (k, plan_id(p))).collect();
    let mut gone: Vec<i32> = Vec::new();
    for (k, id) in ids {
        let Some(t) = plan_link(w, lt, "plans_b.head", k) else { continue };
        if w.is_removed(t) {
            gone.push(id);
            continue;
        }
        let st = w.obj(t).data.life_state().unwrap_or(0);
        if st == crate::lifecycle::STATE_REPLACED {
            // 0x567490: a replaced target is looked up by its id (`Game_object_by_id` 0x664E30) and the target
            // link follows it; no object → the plan is gone. The new object is not tested again.
            w.refresh_index();
            let new = w.obj(t).data.game_id().and_then(|g| w.lookup(g)).filter(|&o| !w.is_removed(o));
            crate::plans::world::set_plan_link(w, lt, "plans_b.head", k, new);
            if new.is_none() {
                gone.push(id);
            }
        } else if st != 0 {
            gone.push(id);
        }
    }
    for id in gone {
        for s in t1f_of_mut(w, lt).slots.iter_mut() {
            for h in s.hours.iter_mut() {
                if *h == Some(id as u32) {
                    *h = None;
                }
            }
        }
        crate::plans::world::remove_week_copy(w, lt, id);
    }
    // write the person pass back (slot links), then the rest of 0x494D50 when slots were emptied
    let o = w.obj_mut(lt);
    o.links.retain(|l| l.field != "slots.+0");
    for (k, p) in persons.iter().enumerate() {
        if let Some(p) = p {
            o.links.push(Link { field: "slots.+0", at: [k as u32, 0, 0], target: Ref::To(*p) });
        }
    }
    use crate::tick::order_chain::{cleanup_rest, CPlan, CSlot};
    let mut slots: Vec<CSlot> = t1f_of(w, lt)
        .slots
        .iter()
        .zip(&persons)
        .map(|(s, p)| CSlot { live: p.is_some(), hours: s.hours.clone(), cur: s.f_08 })
        .collect();
    if slots.iter().all(|s| s.live) {
        return (dead, arrested);
    }
    let mut plans: Vec<CPlan> = t1f_of(w, lt)
        .plans_b
        .iter()
        .map(|p| CPlan {
            id: p.f_68,
            kind: p.head.f_10,
            men: p.head.f_11,
            f50: p.f_50 != 0,
            f54: p.f_54 != 0,
            f5c: p.f_5c as i32,
            f64: p.f_64 as i32,
        })
        .collect();
    let crimes = w.tables.crimes.clone();
    let min_men = |k: u8| crimes.get(usize::from(k)).map_or(0, |c| c.manpower);
    let mut rng = w.rng;
    cleanup_rest(&mut slots, &mut plans, &min_men, &mut rng);
    w.rng = rng;
    let f = t1f_of_mut(w, lt);
    for (s, c) in f.plans_b.iter_mut().zip(&plans) {
        s.head.f_11 = c.men;
        s.f_50 = u32::from(c.f50);
    }
    let kept: Vec<formats::save::objects::person::Type1FSlot> = f
        .slots
        .iter()
        .zip(&persons)
        .filter(|(_, p)| p.is_some())
        .zip(&slots)
        .map(|((s, _), c)| formats::save::objects::person::Type1FSlot { hours: c.hours.clone(), ..s.clone() })
        .collect();
    f.slots = kept;
    // the new array exists: `+0x240` is the count, not the "no array" -1 of a load
    f.slots_none = false;
    let live: Vec<ObjId> = persons.iter().flatten().copied().collect();
    // the kept slots keep their cars `+0x14` (`slots.+0x14`, 0x49C530)
    let cars: Vec<Option<ObjId>> =
        (0..persons.len()).filter(|&k| persons[k].is_some()).map(|k| crate::lt_week_start::slot_car(w, lt, k)).collect();
    let o = w.obj_mut(lt);
    o.links.retain(|l| l.field != "slots.+0" && l.field != "slots.+0x14");
    for (k, &p) in live.iter().enumerate() {
        o.links.push(Link { field: "slots.+0", at: [k as u32, 0, 0], target: Ref::To(p) });
    }
    for (k, c) in cars.into_iter().enumerate() {
        if let Some(c) = c {
            o.links.push(Link { field: "slots.+0x14", at: [k as u32, 0, 0], target: Ref::To(c) });
        }
    }
    (dead, arrested)
}

/// `Lieutenant_reschedule` 0x496310 on the stored schedule (`+0x248`; slot persons are the links `slots.+0`, the
/// state byte `+0xC` is `f_0c`, the current plan `+8` is `f_08` as a plan id): see the module docs.
/// Slots of one group are consecutive with the same current plan and state (0 free / 2 waiting).
/// The place of a gathering order: [`crate::plans::world::week_gather_pos`] (0x5674D0 + street door / pavement,
/// the HQ for x = −1; emulator golden `reschedule_golden`). Slot `+0x14` is the slot's car (link `slots.+0x14`;
/// 0x49C530 `lt_week_start::hand_out_cars` hands the lieutenant's cars `+0x220` to the slots); [`form_squad_cars`]
/// gives the leader's slot car to his `+0x154` (emulator golden `weekstart_golden`).
/// At its start the cleanup 0x494D50 ([`schedule_cleanup`]; decompile of 0x496310). `0x569220` is `OrderQueue_count`
/// on the slot person's queue `+0x88` (`ECX` = person + 0x88 at 0x496400 / 0x496427 / 0x496453): a person with no
/// order `+0x54` and an empty queue sets the slot state to 0.
pub fn reschedule(w: &mut World, lt: ObjId, next_order_id: &mut i16, out: &mut Started) {
    let Some((g, _)) = w.obj(lt).owner else { return };
    schedule_cleanup(w, lt);
    let n = t1f_of(w, lt).slots.len();
    let hq = match &w.obj(g).data {
        ObjData::Gang(gd) => [gd.pos_2d0.x, gd.pos_2d0.y],
        _ => [-1, -1],
    };
    let persons: Vec<Option<ObjId>> = (0..n)
        .map(|k| {
            w.obj(lt).links.iter().find(|l| l.field == "slots.+0" && l.at == [k as u32, 0, 0]).and_then(|l| l.target.obj())
        })
        .collect();
    // current plan and state of every slot
    for k in 0..n {
        let Some(p) = persons[k] else { continue };
        let no_order = people::civ_mut(&mut w.obj_mut(p).data).is_some_and(|c| c.base.route.is_none());
        let no_queue = people::hood_base_mut(&mut w.obj_mut(p).data).is_some_and(|h| h.routes.is_empty());
        let s = &mut t1f_of_mut(w, lt).slots[k];
        s.f_08 = s.hours.iter().find_map(|h| *h);
        if no_order && no_queue {
            s.f_0c = 0;
        }
    }
    // groups of consecutive slots with the same current plan and state (0 free / 2 waiting)
    // run 35 B2 (0x4964xx..0x496656, emulator busy week 2 tick 5422): the slots' cars `+0x14` are shared out with
    // the groups. `car` is the running car: a slot joining a group takes it (or, while there is none yet, gives
    // the group its own); a slot starting a group gives the group its own car, unless that is the running car of
    // the group before (then the slot's car is emptied and `shared` is set: later members holding the same car lose
    // it, the first one with another car gives the group that one). Starting a group first writes the running car
    // into every slot of the group before.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let (mut prev, mut grouped): (Option<(Option<u32>, u8)>, bool) = (None, false);
    let (mut car, mut shared): (Option<ObjId>, bool) = (None, false);
    for k in 0..n {
        if persons[k].is_none() {
            continue;
        }
        let s = &t1f_of(w, lt).slots[k];
        let key = (s.f_08, s.f_0c);
        let own = crate::lt_week_start::slot_car(w, lt, k);
        let mut next = car;
        if matches!(key.1, 0 | 2) {
            if grouped && prev == Some(key) {
                groups.last_mut().expect("group").push(k);
                if !shared {
                    if car.is_none() {
                        next = own;
                    } else {
                        set_slot_car(w, lt, k, car);
                    }
                } else if car == own {
                    set_slot_car(w, lt, k, None);
                } else {
                    shared = false;
                    next = own;
                }
            } else {
                if let Some(g) = groups.last() {
                    for &j in &g.clone() {
                        set_slot_car(w, lt, j, car);
                    }
                }
                groups.push(vec![k]);
                next = own;
                if car == own {
                    shared = true;
                    set_slot_car(w, lt, k, None);
                } else {
                    shared = false;
                }
            }
            grouped = true;
        } else {
            grouped = false;
        }
        prev = Some(key);
        car = next;
    }
    for grp in groups {
        let (cur, state) = {
            let s = &t1f_of(w, lt).slots[grp[0]];
            (s.f_08, s.f_0c)
        };
        let Some(plan_id_) = cur else {
            // no plan: whoever is away from the HQ is sent back (return to base 16), the rest stays free; the order
            // head is made first (`OrderHead_ctor` 0x566900: one order serial), also when nobody is away
            let mut head = people::new_order(next_order_id);
            head.f_10 = 16;
            let mut away = Vec::new();
            let mut away_cars = Vec::new();
            for &k in &grp {
                let p = persons[k].expect("person");
                let at = w.obj(p).data.entity().map(|e| [e.pos.x, e.pos.y]);
                if at == Some(hq) {
                    continue;
                }
                t1f_of_mut(w, lt).slots[k].f_0c = 3;
                away.push(p);
                away_cars.push(crate::lt_week_start::slot_car(w, lt, k));
            }
            if let Some(leader) = form_squad_cars(w, lt, &mut away, Some(&away_cars), next_order_id) {
                queue_order(w, g, leader, head, None, next_order_id);
                out.members.extend(away.iter().copied().filter(|&m| m != leader && !w.is_removed(m)));
            }
            continue;
        };
        let Some(k_plan) = t1f_of(w, lt).plans_b.iter().position(|p| p.f_68 == plan_id_) else {
            // the plan is gone (the cleanup 0x494D50 would drop it): the slots stay free
            continue;
        };
        let men = usize::from(t1f_of(w, lt).plans_b[k_plan].head.f_11);
        let mut members: Vec<ObjId> = grp.iter().map(|&k| persons[k].expect("person")).collect();
        let cars: Vec<Option<ObjId>> = grp.iter().map(|&k| crate::lt_week_start::slot_car(w, lt, k)).collect();
        let set_state = |w: &mut World, st: u8| {
            for &k in &grp {
                t1f_of_mut(w, lt).slots[k].f_0c = st;
            }
        };
        if state == 0 && grp.len() != men {
            // gathering: a goto order flagged 0x80A0 to the plan's place
            // the order object is made first (its serials), then the place (crate::plans::world::week_gather_pos)
            let mut head = people::new_order(next_order_id);
            let at = crate::plans::world::week_gather_pos(w, lt, k_plan);
            let at = formats::save::objects::Pos { x: at.x, y: at.y, f_4: at.sx as u8, f_5: at.sy as u8 };
            head.pos_14 = if at.x == -1 {
                match &w.obj(g).data {
                    ObjData::Gang(gd) => gd.pos_2d0.clone(),
                    _ => at,
                }
            } else {
                at
            };
            let f = people::order_flags(&head) | 0x80A0;
            people::set_order_flags(&mut head, f);
            set_state(w, 1);
            if let Some(leader) = form_squad_cars(w, lt, &mut members, Some(&cars), next_order_id) {
                queue_order(w, g, leader, head, None, next_order_id);
                out.members.extend(members.iter().copied().filter(|&m| m != leader && !w.is_removed(m)));
            }
        } else if grp.len() == men {
            set_state(w, 3);
            // the order head the plan is copied into (`OrderHead_ctor` 0x566900 + `Order_copy`: one order serial)
            *next_order_id = next_order_id.wrapping_add(1);
            let Some(leader) = form_squad_cars(w, lt, &mut members, Some(&cars), next_order_id) else { continue };
            if state == 2 {
                // the leader's current order is dropped first (vtable +0x80)
                if let Some(c) = people::civ_mut(&mut w.obj_mut(leader).data) {
                    c.base.route = None;
                }
                w.obj_mut(leader).links.retain(|l| l.field != "route.step");
            }
            start_plan(w, g, lt, leader, k_plan, out, next_order_id, false);
            out.members.extend(members.iter().copied().filter(|&m| m != leader && !w.is_removed(m)));
        }
    }
}

/// The chain `0x48FF60` (plans into the schedule and the people) -> reschedule 0x496310 -> form_squad 0x495C00 ->
/// take_plan_order 0x4C8BB0 -> the leaders' queues `+0x88`, as far as read:
///
/// 0. The week copies: the old `+0x258` copies are deleted, every plan of `+0x200` but type 5 is copied to
///    `+0x258`, plans without flag bit 0x200 leave `+0x200` ([`crate::plans::world::make_week_copies`]). Everything
///    below (and [`reschedule`], [`schedule_cleanup`], `Lieutenant_order_done`) works on the copies.
/// 1. The copies are sorted, route-started and expanded in place and walked as the plan check 0x4917D0 does, with
///    its random draws, but without its money / weapons / time tests ([`crate::plans::check_layout_with`]); a
///    failure starts nothing (the original returns 0).
/// 2. Plans with a preferred person (`+0x58`) form a group led by him ([`form_squad`]) with `max men - 1` hoods
///    from the squad `+0x1A0`; their orders go to his queue in the check's order.
/// 3. Whole-week plans (`order_time == week`) get their own squad of `men` hoods (the lieutenant leads the first
///    one when the squad is too small).
/// 4. The remaining hoods and the lieutenant (last) become the people of the schedule slots (`+0x248`, one per
///    man) and are put at the walk start `+0x250` (vt `+4`); [`reschedule`] then starts the plans of hour 0, gathers
///    or sends people home. The schedule's plans include the area copies of the expansion, which 0x48FF60 keeps in
///    `+0x258` ([`crate::plans::world::check_lieutenant_layout`]).
///
/// The people are picked with `Lieutenant_pick_hood` 0x49B540 by skill score for the order's fight class
/// (`lt_week_start::pick_hood`, one `rand()` per call), then the arming 0x494410 (`lt_week_start::arm_lieutenant`,
/// human gangs), the cars 0x49C530 (`lt_week_start::hand_out_cars`) and [`reschedule`] run as in 0x48FF60 (type 5,
/// adjust protection, is applied in step 0: [`adjust_protection`]); the `+0x179` reschedule after each finished
/// order is `Hood1F_tick`'s (`tick::order_steps`). Emulator golden `weekstart_golden` (draw-exact).
pub fn start_week_with(w: &mut World, lt: ObjId, next_order_id: &mut i16) -> Started {
    let mut out = Started::default();
    let Some((g, _)) = w.obj(lt).owner else { return out };
    // the stack return-to-base order (0x566900 at the start: takes an order serial)
    let rtb = crate::lt_week_start::return_order(w, lt, next_order_id);
    crate::plans::world::make_week_copies(w, lt);
    // every week copy is made by 0x566900(0, 1) too, which takes an order serial (Order_copy 0x567220 then
    // overwrites the copy's `+4` / `+6` with the source's): emulator golden `weekstart_golden`
    *next_order_id = next_order_id.wrapping_add(t1f_of(w, lt).plans_b.len() as i16);
    // no plans: the original goes on all the same (run 34 J: no early return in 0x48FF60; the schedule then has
    // squad + 1 empty slots, each with its person pick, and the reschedule sends them home). 0x48FF60 has the
    // check inline (it does not call 0x4917D0).
    let (r, lay, arena) = crate::plans::world::check_lieutenant_layout(w, g, lt, next_order_id);
    if r < 0 {
        crate::draw_probe::note(|| format!("path week start failed r={r}"));
        return out;
    }
    // 0x48FF60 puts the people and the cars at the route start `iStack_6c` and writes it back to `+0x250` at its
    // end; the schedule moved `+0x250` meanwhile (run 34 J: emulator save B, gang 1's meeting places)
    let start = lay.start.or_else(|| w.lieutenant_at.get(&lt).copied());
    let map = w.place_map_shared();
    // 0x4907CE: the export plans' deliveries are made in the check's walk (plans::world::check_lieutenant_layout).
    // the check's arena index -> the plan's index in `plans_b` (by id: the expansion copies were appended and the
    // expanded originals removed, plans::world::store_expansion)
    let own_of = |w: &World, i: usize| -> Option<usize> {
        let id = arena.plans.get(i)?.id as u32;
        t1f_of(w, lt).plans_b.iter().position(|p| p.f_68 == id)
    };
    for p in t1f_of_mut(w, lt).plans_b.iter_mut() {
        p.f_54 = 0;
    }
    let mut free: std::collections::VecDeque<ObjId> = w.obj(lt).child_list("hoods_a").iter().copied().collect();
    let mut lt_used = false;
    // 2. preferred-person groups
    for (list, group_start) in &lay.groups {
        let ks: Vec<usize> = list.iter().filter_map(|&i| own_of(w, i)).collect();
        let Some(&k0) = ks.first() else { continue };
        let Some(pid) = plan_link(w, lt, "plans_b.+0x58", k0) else { continue };
        let max_men = ks.iter().map(|&k| usize::from(t1f_of(w, lt).plans_b[k].head.f_11)).max().unwrap_or(1);
        let mut members = vec![pid];
        if pid == lt {
            lt_used = true;
        }
        free.retain(|&h| h != pid);
        // 0x48FF60 (run22i): `max men - 1` is stored and decremented once in the first pass, so the second pass
        // picks `max men - 2` hoods with Lieutenant_pick_hood 0x49B540 (class = the highest fight class of the
        // group's plans); a failed pick ends the whole week start.
        let class = ks.iter().map(|&k| crate::tick::gang_fight::order_fight(t1f_of(w, lt).plans_b[k].head.f_10)).max().unwrap_or(0);
        for _ in 0..max_men.saturating_sub(2) {
            let c: Vec<ObjId> = free.iter().copied().collect();
            match crate::lt_week_start::pick_hood(w, lt, class, &c).0 {
                Some(h) => {
                    free.retain(|&x| x != h);
                    members.push(h);
                }
                None => {
                    crate::draw_probe::note(|| format!("path week start fail group pick serial={:x}", *next_order_id as u16));
                    return out;
                }
            }
        }
        crate::draw_probe::mark_obj(0x495C00, w, lt);
        let Some(leader) = form_squad_cars(w, lt, &mut members, None, next_order_id) else { continue };
        out.members.extend(members.iter().copied().filter(|&m| m != leader && !w.is_removed(m)));
        // The original places the preferred leader (0x491024) and each
        // additional member (0x4911A7) at the start saved for this group.
        crate::lt_week_start::person_set_pos(w, &map, leader, *group_start);
        for &m in &members {
            if m != leader && !w.is_removed(m) {
                crate::lt_week_start::person_set_pos(w, &map, m, *group_start);
            }
        }
        for k in ks {
            start_plan(w, g, lt, leader, k, &mut out, next_order_id, false);
        }
        queue_order(w, g, leader, rtb.clone(), None, next_order_id);
    }
    // 3. whole-week plans
    for &i in &lay.full {
        let Some(k) = own_of(w, i) else { continue };
        let men = usize::from(t1f_of(w, lt).plans_b[k].head.f_11);
        let mut members: Vec<ObjId> = Vec::new();
        let mut failed = false;
        let class = crate::tick::gang_fight::order_fight(t1f_of(w, lt).plans_b[k].head.f_10);
        if free.len() < men && !lt_used {
            lt_used = true;
            members.push(lt);
        }
        // the leader (when not the lieutenant; no test for a failed pick) and `men - 1` more: 0x49B540 each
        while members.len() < men {
            let c: Vec<ObjId> = free.iter().copied().collect();
            match crate::lt_week_start::pick_hood(w, lt, class, &c).0 {
                Some(h) => {
                    free.retain(|&x| x != h);
                    members.push(h);
                }
                None if members.is_empty() => {
                    // GA27: the original takes NULL as the leader (`List_remove`, a new 0x1C 0x4C3760, then
                    // `Gangster_from_hood` 0x4D9C20(NULL) and vtable `+8` of NULL: a crash, no draw before it).
                    out.crash_ga27 = true;
                    crate::draw_probe::note(|| format!("path GA27 leader pick failed fix={}", fix_ga27()));
                    if fix_ga27() {
                        return out;
                    }
                    break;
                }
                None => {
                    // 0x4912xx: the leader was already made a gangster (0x4C3760 + 0x4D9C20), sent to the start and
                    // given the plan and the way home (0x4C8BB0 twice) before the other members are picked one by
                    // one, so a failed later pick leaves those done (order serials; run 35 L4 fuzz case
                    // sds_g1_s5_4): finish the leader's part below, then end the week start
                    crate::draw_probe::note(|| format!("path week start fail whole-week pick serial={:x} men={men} picked={} lt_leader={}", *next_order_id as u16, members.len(), members.first() == Some(&lt)));
                    failed = true;
                    break;
                }
            }
        }
        crate::draw_probe::mark_obj(0x495C00, w, lt);
        let Some(leader) = form_squad_cars(w, lt, &mut members, None, next_order_id) else { continue };
        out.members.extend(members.iter().copied().filter(|&m| m != leader && !w.is_removed(m)));
        // vtable +4 to the start position: the leader, then (as each is picked) the members
        if let Some(at) = start {
            crate::lt_week_start::person_set_pos(w, &map, leader, at);
            for &m in &members {
                if m != leader && !w.is_removed(m) {
                    crate::lt_week_start::person_set_pos(w, &map, m, at);
                }
            }
        }
        start_plan(w, g, lt, leader, k, &mut out, next_order_id, true);
        queue_order(w, g, leader, rtb.clone(), None, next_order_id);
        if failed {
            return out;
        }
    }
    // 4. the schedule
    let ids: Vec<u32> = arena.plans.iter().map(|p| p.id as u32).collect();
    // every slot: Lieutenant_pick_hood 0x49B540 with the highest fight class of its hours; none → the lieutenant
    // (once; a second failure ends the week start)
    let mut persons: Vec<Option<ObjId>> = Vec::new();
    for s in &lay.slots {
        let class = s
            .hours
            .iter()
            .flatten()
            .map(|&i| crate::tick::gang_fight::order_fight(arena.plans[i].kind))
            .max()
            .unwrap_or(0);
        let c: Vec<ObjId> = free.iter().copied().collect();
        let p = match crate::lt_week_start::pick_hood(w, lt, class, &c).0 {
            Some(h) => {
                free.retain(|&x| x != h);
                h
            }
            None if !lt_used => {
                lt_used = true;
                lt
            }
            None => {
                crate::draw_probe::note(|| format!("path week start fail slot pick serial={:x}", *next_order_id as u16));
                return out;
            }
        };
        // `+0xB8 |= 1` (the lieutenant too)
        if let Some(h) = actions::hood_part_mut(&mut w.obj_mut(p).data) {
            h.bits_b8 |= 1;
        }
        persons.push(Some(p));
    }
    // every slot person (the lieutenant too) goes to the start position (vtable +4); the others go back to the
    // pool +0x1A0 (List_add_unique2 after the pick's List_remove) with +0xBC = 0
    if let Some(at) = start {
        for p in persons.iter().flatten() {
            crate::lt_week_start::person_set_pos(w, &map, *p, at);
        }
    }
    let t = t1f_of_mut(w, lt);
    t.slots = lay
        .slots
        .iter()
        .map(|s| formats::save::objects::person::Type1FSlot {
            hours: s.hours.iter().map(|h| h.map(|i| ids[i])).collect(),
            f_08: None,
            f_0c: 0,
            pos: formats::save::objects::Pos { x: s.pos.x, y: s.pos.y, f_4: s.pos.sx as u8, f_5: s.pos.sy as u8 },
        })
        .collect();
    // the new array exists: `+0x240` is the count, not the "no array" -1 of a load
    t.slots_none = false;
    // every slot person but the lieutenant: `List_add_unique2` (after the pick's `List_remove`: to the end of the
    // pool `+0x1A0`, `hoods_a`) and `+0xBC` = 0 (0x491415..0x49147B, after his vtable +4)
    for p in persons.iter().flatten().copied().filter(|&p| p != lt) {
        if let Some(c) = w.obj_mut(lt).children.iter_mut().find(|c| c.field == "hoods_a") {
            if c.ids.contains(&p) {
                c.ids.retain(|&x| x != p);
                c.ids.push(p);
            }
        }
        set_link(w, p, "+0xBC", None);
    }
    let o = w.obj_mut(lt);
    // a new slot array: no cars yet (0x49C530 below)
    o.links.retain(|l| l.field != "slots.+0" && l.field != "slots.+0x14");
    for (k, p) in persons.iter().enumerate() {
        if let Some(p) = p {
            o.links.push(Link { field: "slots.+0", at: [k as u32, 0, 0], target: Ref::To(*p) });
        }
    }
    // 0x494410 (the human gangs' arming), 0x49C530 (the cars, no draws: `lt_week_start::hand_out_cars`), reschedule, then the cars
    // 0x491415..0x49147B: every slot person (also the lieutenant) gets vtable `+4` (`Civilian_set_pos` 0x5D1E50 for
    // every member class, the lieutenant 0x1F too: run 29 VtSlot, docs/systems/gang_member_week.md) with the walk's
    // start `+0x250`, before the reschedule
    // (so an idle slot person who is not at the HQ is sent back by it).
    if let Some(at) = start {
        let map = w.place_map_shared();
        for p in persons.iter().flatten() {
            if let Some(mut q) = crate::tick::people::Person::load(w, *p) {
                crate::tick::people::civilian_set_pos(&mut q.body, &map, at);
                q.store(w);
                // run 70 d: `Entity_set_pos` 0x7125C0 re-heads him on his tile also when he already stands at the
                // start (mostly: the whole squad at the HQ). Not seen in a tile-list dump: in the computer gangs'
                // turn the meetings (0x49CA80, `gang_meetings::place_people`) put the same people again afterwards
                if q.body.life != 3 && map.tile(at.x.into(), at.y.into()).is_some() {
                    w.place_on_map(*p);
                }
            }
        }
    }
    let gi = w.gangs.iter().position(|s| s.boss == g).unwrap_or(0);
    crate::lt_week_start::arm_lieutenant(w, gi, lt);
    crate::lt_week_start::hand_out_cars(w, lt);
    crate::draw_probe::mark_obj(0x496310, w, lt);
    reschedule(w, lt, next_order_id, &mut out);
    if let Some(at) = start {
        w.lieutenant_at.insert(lt, at);
        crate::lt_week_start::place_vehicles(w, lt, at);
    }
    out.ok = true;
    out
}

/// [`start_week_with`] on the order serial global 0x79D59C (`World::order_serial`; inside the tick it is
/// `PeopleRun::next_order_id`, copied from / back to the World by `run_tick`).
pub fn start_week(w: &mut World, lt: ObjId) -> Started {
    let mut next = w.order_serial;
    let r = start_week_with(w, lt, &mut next);
    w.order_serial = next;
    r
}

/// The original runs the chain for every lieutenant of an AI gang after its planning (`Gang_ai`, gang_ai.md).
pub fn start_gang(w: &mut World, g: ObjId) -> Vec<Started> {
    let lts: Vec<ObjId> = w.obj(g).child_list("t1f_a").to_vec();
    lts.into_iter().map(|lt| start_week(w, lt)).collect()
}

/// [`start_gang`] for every AI gang, for a world whose computer gangs did not plan (a loaded game ticked without the
/// week processing, e.g. tests/tick_stub_census.rs). After the week processing it must not run: the original
/// starts every lieutenant inside `Gang_ai_plan` 0x6D4690 (run 34 C, emulator: the plans are in the week copies
/// `+0x258` when `Gang_ai_turn` returns; `sim::gang_ai_turn::ai_plan_with`), and a second start would replace the
/// week copies by the (then empty) `+0x200` list.
pub fn start_ai_gangs(w: &mut World) -> usize {
    let mut n = 0;
    for i in 0..w.gangs.len() {
        if crate::week::gang_is_ai(w, i) {
            let g = w.gangs[i].boss;
            n += start_gang(w, g).iter().map(|s| s.plans.len()).sum::<usize>();
        }
    }
    n
}

/// Slot `k`'s car `+0x14` (link `slots.+0x14`).
fn set_slot_car(w: &mut World, lt: ObjId, k: usize, car: Option<ObjId>) {
    let o = w.obj_mut(lt);
    o.links.retain(|l| !(l.field == "slots.+0x14" && l.at == [k as u32, 0, 0]));
    if let Some(c) = car {
        o.links.push(Link { field: "slots.+0x14", at: [k as u32, 0, 0], target: Ref::To(c) });
    }
}

#[cfg(test)]
mod direct_plan_tests {
    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn demoted_squad_member_advances_the_live_order_counter() {
        use crate::world::{Class, World};
        let g = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&g).unwrap();
        let save = formats::save::parse(&std::fs::read(g.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let find = |class| w.objects.iter().enumerate().find(|(_, o)| o.class == class).map(|(i, _)| crate::world::ObjId(i as u32)).unwrap();
        let lt = find(Class::T1F);
        let member = find(Class::T1C);
        let mut serial = 50;
        let route = formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut serial), steps: vec![] };
        crate::tick::people::civ_mut(&mut w.obj_mut(member).data).unwrap().base.route = Some(route.clone());
        crate::tick::people::hood_base_mut(&mut w.obj_mut(member).data).unwrap().routes = vec![route.clone(), route];
        w.order_serial = 7; // stale relative to the caller's live tick counter
        let mut live = 1000;
        let hood = super::gangster_to_member_hood(&mut w, lt, member, &mut live).unwrap();
        assert_eq!((live, w.order_serial), (1003, 1003));
        assert_eq!(w.obj(hood).class, Class::Hood);
        assert_eq!(w.obj(hood).data.hood_base().unwrap().routes.len(), 2);
    }

    /// A Go to order's place on a street is moved to the pavement with two draws (0x4C8BFD), one that is there already
    /// or on a building, and any other order's place, are left alone.
    #[test]
    fn a_go_to_place_moves_to_the_pavement() {
        use crate::rng::GameRng;
        let mut map = crate::map::Map::from_spec("size 1 1");
        map.quarters = vec![0; 4 * 0x40];
        // street kind 1: only its last quarter is pavement
        map.quarters[4 + 3] = 1;
        {
            let mut t = map.tile_mut(2, 3).unwrap();
            (t.kind, t.street_kind, t.flags28) = (crate::map::kind::STREET, 1, 1);
        }
        let run = |map: &crate::map::Map, kind: u8, sub: (u8, u8)| {
            let mut head = crate::tick::people::new_order(&mut 0);
            head.f_10 = kind;
            (head.pos_14.x, head.pos_14.y, head.pos_14.f_4, head.pos_14.f_5) = (2, 3, sub.0, sub.1);
            let mut rng = GameRng::new(5);
            super::go_to_place(map, &mut rng, &mut head);
            let (mut again, mut n) = (GameRng::new(5), 0);
            while again.seed != rng.seed {
                again.next();
                n += 1;
            }
            ((head.pos_14.f_4, head.pos_14.f_5), n)
        };
        let ((sx, sy), draws) = run(&map, 0, (0x10, 0x10));
        assert!((0x42..0x4E).contains(&sx) && (0x42..0x4E).contains(&sy), "{sx:#x} {sy:#x}");
        assert_eq!(draws, 2);
        assert_eq!(run(&map, 0, (0x40, 0x40)), ((0x40, 0x40), 0), "on the pavement already");
        assert_eq!(run(&map, 1, (0x10, 0x10)), ((0x10, 0x10), 0), "another order");
        map.tile_mut(2, 3).unwrap().kind = 3;
        assert_eq!(run(&map, 0, (0x10, 0x10)), ((0x10, 0x10), 0), "a building");
    }

    #[test]
    fn direct_plan_keeps_source_mutation_and_copy_order() {
        let rule = crate::map_size::MapSize::FIXED;
        for kind in [12, 18] {
            let mut serial = 0;
            let mut source = crate::tick::people::new_order(&mut serial);
            source.f_10 = kind;
            let queued = super::take_direct_plan_order(rule, &mut source, 7, [10, 11], [12, 13]).unwrap();
            assert_eq!(source.f_08, 7);
            assert_eq!(queued.f_08, 7);
            assert_eq!((source.grid_38.w, source.grid_38.h, source.grid_38.data.len()), (200, 160, 4000));
            assert!(source.grid_38.data.iter().all(|&b| b == 0));
            if kind == 12 {
                assert_eq!((queued.grid_38.w, queued.grid_38.h, queued.grid_38.data.len()), (0, 0, 0));
            } else {
                assert_eq!(queued.grid_38, source.grid_38);
            }
        }
    }
}

#[cfg(test)]
mod preferred_dispatch_tests {
    use super::*;
    use crate::plans::world::{add_plan, view, OrderCard};

    #[test]
    fn preferred_group_starts_at_the_office_chosen_for_its_order() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let tables = formats::tables::Tables::load(&dir).unwrap();
        for extra in [false, true] {
            let mut w = World::from_save(save.clone(), tables.clone()).after_game_load();
            let (gi, lt) = w.gangs.iter().enumerate().find_map(|(gi, gang)| {
                w.obj(gang.boss).child_list("t1f_a").iter().copied()
                    .find(|&id| w.obj(id).child_list("hoods_a").len() >= 2)
                    .map(|id| (gi, id))
            }).expect("a staffed lieutenant");
            let g = w.gangs[gi].boss;
            let hq = view(&w, g, lt).0.hq;
            // Use another existing office as the destination. Only the
            // second run includes that tile in the issuing gang's list.
            let target = w.gangs.iter().enumerate().filter(|(i, _)| *i != gi)
                .flat_map(|(i, _)| crate::gang_ai_handlers6::hq_near_world(&w, i))
                .find(|&p| p != (hq.x, hq.y)).expect("another office");
            if extra {
                w.gangs[gi].tiles.tiles_1fc.push([target.0 as u16, target.1 as u16]);
            }
            t1f_of_mut(&mut w, lt).plans_a.clear();
            w.obj_mut(lt).links.retain(|l| !l.field.starts_with("plans_a."));
            let mut card = OrderCard::new(0);
            card.men = 3;
            card.person = Some(lt);
            card.pos = crate::behaviour::Pos { x: target.0, y: target.1, sx: 48, sy: 48 };
            let mut serial = 0;
            add_plan(&mut w, lt, &card, &mut serial);
            // A newer, unassigned order keeps the shared start at HQ.
            // Using it for the preferred group would fail the second case.
            card.person = None;
            card.men = 1;
            card.pos = hq;
            add_plan(&mut w, lt, &card, &mut serial);
            let r = start_week(&mut w, lt);
            assert!(r.ok);
            assert_eq!(r.plans.len(), 2);
            assert_eq!(w.lieutenant_at.get(&lt), Some(&hq));
            let expected = if extra { target } else { (hq.x, hq.y) };
            for id in [lt, r.members[0]] {
                let p = &w.obj(id).data.entity().unwrap().pos;
                assert_eq!((p.x, p.y), expected);
            }
        }
    }
}
