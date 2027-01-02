// SPDX-License-Identifier: GPL-3.0-or-later
//! Plans on the [`World`]: the organiser's job cards ("give a lieutenant an order", 0x5B9C00 / message kind 0x15
//! `OrgMsg_add_plan` 0x682450), cancelling a plan (0x5BA630 / kind 0x16 0x6826A0) and the re-check after the
//! squad changed (0x5BBB30). The plans are the formats `Plan` records of the lieutenant's `plans_a` (`+0x200`);
//! their references are the links `plans_a.head` (target `+0x1C`), `plans_a.+0x58` (preferred person) and
//! `plans_a.+0x6C` (car), indexed by the plan's place in the list.

use super::{check, flag, gcount, Arena, CheckError, Lt, Plan as CPlan, BLOCKS};
use crate::actions::gang_index;
use crate::behaviour::Pos;
use crate::map::Map;
use crate::world::{Link, ObjData, ObjId, Ref, World};
use formats::save::city::TileBody;
use formats::save::objects::person::{Plan, RouteHead};
use formats::save::objects::{BitGrid, Wide};

fn pos_of(p: &formats::save::objects::Pos) -> Pos {
    Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 }
}

fn pos_to(p: Pos) -> formats::save::objects::Pos {
    formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 }
}

fn t1f(w: &World, lt: ObjId) -> &formats::save::objects::person::Type1F {
    match &w.obj(lt).data {
        ObjData::T1F(p) => p,
        _ => panic!("not a lieutenant"),
    }
}

fn t1f_mut(w: &mut World, lt: ObjId) -> &mut formats::save::objects::person::Type1F {
    match &mut w.obj_mut(lt).data {
        ObjData::T1F(p) => p,
        _ => panic!("not a lieutenant"),
    }
}

/// The plan link of `field` for plan `k` of `lt`.
pub fn plan_link(w: &World, lt: ObjId, field: &str, k: usize) -> Option<ObjId> {
    w.obj(lt).links.iter().find(|l| l.field == field && l.at[0] == k as u32).and_then(|l| l.target.obj())
}

pub(crate) fn set_plan_link(w: &mut World, lt: ObjId, field: &'static str, k: usize, to: Option<ObjId>) {
    let links = &mut w.obj_mut(lt).links;
    links.retain(|l| !(l.field == field && l.at[0] == k as u32));
    if let Some(o) = to {
        links.push(Link { field, at: [k as u32, 0, 0], target: Ref::To(o) });
    }
}

const PLAN_FIELDS: [&str; 3] = ["plans_a.head", "plans_a.+0x58", "plans_a.+0x6C"];

/// The link fields of the week's copies `+0x258` (`plans_b`). `plans_b.head` (target `+0x1C`) is a model link
/// only: the original's ref load / save (0x499070 / 0x430470) keeps no head reference for this list, so a copy
/// loaded from a save has no target. The original's too: run 50 c3 emulator case `ld` (`Game_load` of the emulated
/// Week 25.011 week processing's save `r35m3_week25_proc.bin`, lieutenant 0x1B62's six copies of kinds 6, 9, 9, 2,
/// 2, 6): every copy's `+0x1C` (and `+0x58`) is 0 after the load, so its later hours start it without a target, as
/// here.
pub const WEEK_FIELDS: [&str; 3] = ["plans_b.head", "plans_b.+0x58", "plans_b.+0x6C"];

/// Which plan list of a lieutenant: `+0x200` (`plans_a`, the plans given for the week) or `+0x258` (`plans_b`,
/// the week's copies made by 0x48FF60, which the schedule runs on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanList {
    Given,
    Week,
}

impl PlanList {
    /// The link fields (head target, preferred person `+0x58`, car `+0x6C`).
    pub fn fields(self) -> [&'static str; 3] {
        match self {
            PlanList::Given => PLAN_FIELDS,
            PlanList::Week => WEEK_FIELDS,
        }
    }

    /// The list on a lieutenant record.
    pub fn of(self, f: &formats::save::objects::person::Type1F) -> &Vec<Plan> {
        match self {
            PlanList::Given => &f.plans_a,
            PlanList::Week => &f.plans_b,
        }
    }

    /// The list on a lieutenant record, mutable.
    pub fn of_mut(self, f: &mut formats::save::objects::person::Type1F) -> &mut Vec<Plan> {
        match self {
            PlanList::Given => &mut f.plans_a,
            PlanList::Week => &mut f.plans_b,
        }
    }
}

/// The week copies of `0x48FF60` (loop after the `+0x258` free): the old `+0x258` copies are deleted; every plan of
/// `+0x200` except type 5 gets a new 0x74-byte copy appended to `+0x258` (head by `Order_copy` 0x567220, which
/// copies every head field incl. the target `+0x1C`; `+0x50` and `+0x58..+0x6C` copied; `+0x54` = 0; `+0x70` = 1,
/// not kept by the model); type 5 (adjust protection) is handed on at once (0x4C8BB0 → 0x4C9820,
/// [`crate::order_run::adjust_protection`], counted in the result, not copied); then every plan without flag bit 0x200 (repeat) leaves `+0x200` and is
/// deleted. Returns the number of type 5 plans handed on.
pub fn make_week_copies(w: &mut World, lt: ObjId) -> usize {
    let given: Vec<Plan> = t1f(w, lt).plans_a.clone();
    let links: Vec<[Option<ObjId>; 3]> = (0..given.len()).map(|k| PLAN_FIELDS.map(|f| plan_link(w, lt, f, k))).collect();
    w.obj_mut(lt).links.retain(|l| !WEEK_FIELDS.contains(&l.field));
    let mut copies = Vec::new();
    let mut type5 = 0;
    for (k, p) in given.iter().enumerate() {
        if p.head.f_10 == 5 {
            // 0x4903C4: Gangster_take_plan_order with ECX = the lieutenant -> 0x4C9820 (run 49 d3)
            crate::order_run::adjust_protection(w, lt, &p.head.grid_28, p.head.f_20.0 as i16);
            type5 += 1;
            continue;
        }
        let j = copies.len();
        copies.push(Plan { f_54: 0, ..p.clone() });
        for (i, f) in WEEK_FIELDS.into_iter().enumerate() {
            set_plan_link(w, lt, f, j, links[k][i]);
        }
    }
    t1f_mut(w, lt).plans_b = copies;
    // The test is `+0xC & 0x200` (0x4906xx). Run 50 c3 (decompile): only
    // the card option `+0x2DB7` sets it (`Order_from_card` 0x5B8DC0: `+0x2DB7 == 1` -> head `+8` bit 0x200, the
    // plan's `+0xC`), and `Org_jobcard_open` 0x5B1D70 enables `+0x2DB7` only on the card classes 4, 8, 9 (Collect
    // protection, Guard business, Patrol; 2 = off elsewhere), so these orders are the ones that repeat each week
    // (`+0x2DB6`, bit 4, is enabled on Smash up / Torch / Bomb, classes 0x12 / 0x14 / 0x15)
    let drop: Vec<i32> = given.iter().filter(|p| plan_flags(p) & flag::REPEAT == 0).map(plan_id).collect();
    for id in drop {
        remove_plan(w, lt, id);
    }
    type5
}

/// The week copy with id `id` leaves `+0x258` and is deleted (0x4A1DC0 + the vtable delete, as the cleanup
/// 0x494D50 does with an invalid plan). Returns its type.
pub fn remove_week_copy(w: &mut World, lt: ObjId, id: i32) -> Option<u8> {
    remove_from(w, lt, PlanList::Week, id)
}

fn remove_from(w: &mut World, lt: ObjId, list: PlanList, id: i32) -> Option<u8> {
    let k = list.of(t1f(w, lt)).iter().position(|p| p.f_68 as i32 == id)?;
    let kind = list.of_mut(t1f_mut(w, lt)).remove(k).head.f_10;
    let fields = list.fields();
    let links = &mut w.obj_mut(lt).links;
    links.retain(|l| !(fields.contains(&l.field) && l.at[0] == k as u32));
    for l in links.iter_mut() {
        if fields.contains(&l.field) && l.at[0] > k as u32 {
            l.at[0] -= 1;
        }
    }
    Some(kind)
}

/// The order type of a saved plan.
pub fn plan_kind(p: &Plan) -> u8 {
    p.head.f_10
}

/// The plan id `+0x68`.
pub fn plan_id(p: &Plan) -> i32 {
    p.f_68 as i32
}

/// The flag word of a saved plan.
pub fn plan_flags(p: &Plan) -> u16 {
    crate::orders::OrderFlags::from_saved(p.head.bits_0c).0
}

/// Global 0x79BE28 (the next plan id): every lieutenant record saves it; the loader keeps the last value read
/// (all records of a save hold the same value). Taken as the largest value of the lieutenant records: a lieutenant
/// made after the load (e.g. `Gang_ai_new_lieutenant` 0x6D5870) starts with 0 here (run 34 J: the AI's plan ids
/// restarted at 0 for every new job lieutenant; the original's counter runs on).
pub fn next_plan_id(w: &World) -> i32 {
    w.objects.iter().filter_map(|o| if let ObjData::T1F(p) = &o.data { Some(p.g_79be28 as i32) } else { None }).max().unwrap_or(0)
}

/// Run 82 aj: [`next_plan_id`] over the lieutenant records only ([`ObjectStore::t1f_indices`], no walk over every
/// object; the same maximum).
///
/// [`ObjectStore::t1f_indices`]: crate::world::ObjectStore::t1f_indices
fn next_plan_id_mut(w: &mut World) -> i32 {
    w.objects.t1f_indices();
    let mut best: Option<i32> = None;
    for &i in w.objects.t1f_cached() {
        if let ObjData::T1F(p) = &w.objects[i as usize].data {
            best = Some(best.map_or(p.g_79be28 as i32, |b| b.max(p.g_79be28 as i32)));
        }
    }
    best.unwrap_or(0)
}

/// Every lieutenant record's copy of global 0x79BE28 set to `v` (run 82 aj: the lieutenant records only, and only
/// those holding another value are written).
fn set_next_plan_id(w: &mut World, v: i32) {
    w.objects.t1f_indices();
    for k in 0..w.objects.t1f_cached().len() {
        let i = w.objects.t1f_cached()[k] as usize;
        if matches!(&w.objects[i].data, ObjData::T1F(p) if p.g_79be28 != v as u32) {
            if let ObjData::T1F(p) = &mut w.objects[i].data {
                p.g_79be28 = v as u32;
            }
        }
    }
}

/// Where a target object stands (`+4`, `+6`, `+8`).
fn obj_pos(w: &World, o: ObjId) -> Option<Pos> {
    w.obj(o).data.entity().map(|e| pos_of(&e.pos))
}

/// The gathering place of week copy `k` of `lt` in `Lieutenant_reschedule` 0x496310 (0x4969A0..0x4969E8):
/// `Order_end_pos` 0x5674D0 of the plan ([`super::end_pos`]: its place, its target's position or the street next
/// to its area's middle), then on a building tile (`Pos_is_building` 0x6064C0, kinds 1..=11) `Building_street_door`
/// 0x6071E0, else `Pos_pavement_sub` 0x607E80 (both with their random draws); x = −1 is left to the caller (the HQ).
pub fn week_gather_pos(w: &mut World, lt: ObjId, k: usize) -> Pos {
    let Some(sp) = t1f(w, lt).plans_b.get(k) else { return crate::path::NONE };
    let mut p = super::Plan::new(sp.head.f_10, pos_of(&sp.head.pos_14));
    p.area = sp.head.grid_28.clone();
    p.target = plan_link(w, lt, WEEK_FIELDS[0], k).and_then(|o| obj_pos(w, o));
    let map = w.place_map_shared();
    let mut rng = w.rng;
    let mut at = super::end_pos(&p, &map, &mut rng);
    if map.tile(at.x.into(), at.y.into()).is_some_and(|t| t.is_building()) {
        crate::path::street_door(&map, &mut rng, &mut at);
    } else {
        crate::path::pavement_sub(&map, &mut rng, &mut at);
    }
    w.rng = rng;
    at
}

/// `Lieutenant_has_member` 0x48FD00: the person is the lieutenant, one of his `+0x114` hoods, of his squad
/// `+0x1A0`, one of his gangsters `+0x1C0` or one of their `+0x114` hoods (not `+0x1E0`).
pub fn has_member(w: &World, lt: ObjId, p: ObjId) -> bool {
    if p == lt {
        return true;
    }
    let o = w.obj(lt);
    if o.child_list("hoods").contains(&p) || o.child_list("hoods_a").contains(&p) {
        return true;
    }
    o.child_list("type1c").iter().any(|&c| c == p || w.obj(c).child_list("hoods").contains(&p))
}

/// The tile record at (x, y) of the saved city.
fn tile_b54(w: &World, x: u16, y: u16) -> Option<u8> {
    let c = &w.game.city;
    let bw = c.blocks_w as usize;
    let (x, y) = (usize::from(x), usize::from(y));
    let b = c.blocks.get((y / 5) * bw + x / 5)?;
    // `Map_tile_at` 0x664D50 (run 34 AC: by the block's pointers, not the tiles' position bytes)
    let t = b.tiles.get((y % 5) * 5 + x % 5)?;
    match &t.body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => Some(k2.b_54),
        _ => None,
    }
}

/// The check's view of lieutenant `lt` (gang `g`) and his plans.
pub fn view(w: &World, g: ObjId, lt: ObjId) -> (Lt, Arena) {
    view_of(w, g, lt, PlanList::Given)
}

/// [`view`] on the plan list `list` of `lt` (the other lieutenants' money is always read from `+0x200`, as
/// `Lieutenant_check_plans` 0x4917D0 does. The week-start run does not use it: 0x48FF60 and its schedule 0x493230
/// have no money test and no loop over the gang's lieutenants `+0xFC` (run 50 c3, decompile), and
/// `plans::check_core` skips the money cases when `week`).
fn view_of(w: &World, g: ObjId, lt: ObjId, list: PlanList) -> (Lt, Arena) {
    let [f_head, f_58, f_6c] = list.fields();
    let f = t1f(w, lt);
    let gd = match &w.obj(g).data {
        ObjData::Gang(p) => p,
        _ => panic!("not a gang"),
    };
    let gi = gang_index(w, g);
    let slot = w.gangs.iter().position(|s| s.boss == g);
    let offices = slot
        .map(|s| w.gangs[s].tiles.tiles_1fc.iter().filter(|t| tile_b54(w, t[0], t[1]) == Some(10)).map(|t| (t[0], t[1])).collect())
        .unwrap_or_default();
    let mut others_money = 0i32;
    for &o in w.obj(g).child_list("t1f_a") {
        if o == lt {
            continue;
        }
        if let ObjData::T1F(p) = &w.obj(o).data {
            for pl in &p.plans_a {
                if matches!(pl.head.f_10, 6 | 8 | 9 | 0x11) {
                    others_money = others_money.wrapping_add(crate::tick::order_business::order_money(w, &pl.head));
                }
            }
        }
    }
    let lo = w.obj(lt);
    let l = Lt {
        hq: pos_of(&gd.pos_2d0),
        offices,
        weapons: [f.f_184, f.f_188, f.f_18c, f.f_190, f.f_194, f.f_198].map(|v| v as i32),
        squad: lo.child_list("hoods_a").len() as i32,
        cars: lo.child_list("vehicles").len() as i32,
        cash: gd.cash as i32,
        others_money,
        ai: crate::week::gang_is_ai(w, usize::from(gi & 3)),
        bombs_used: f.f_19c as i32,
        money: f.f_27c as i32,
        car_flag: false,
        f174: f.f_174 as i32,
        slots: vec![],
        at: pos_of(&gd.pos_2d0),
    };
    let plans = list
        .of(f)
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let h = &p.head;
            let person = plan_link(w, lt, f_58, k).map(|o| (w.obj(o).game_id.unwrap_or(0), has_member(w, lt, o)));
            let vehicle = plan_link(w, lt, f_6c, k).and_then(|v| lo.child_list("vehicles").iter().position(|&x| x == v));
            CPlan {
                id: p.f_68 as i32,
                kind: h.f_10,
                men: h.f_11,
                flags: plan_flags(p),
                pos: pos_of(&h.pos_14),
                target: plan_link(w, lt, f_head, k).and_then(|o| obj_pos(w, o)),
                money: crate::tick::order_business::order_money(w, h),
                area: h.grid_28.clone(),
                person,
                f5c: p.f_5c as i32,
                f60: p.f_60 as i32,
                f64: p.f_64 as i32,
                vehicle,
                // `+0x70`: 1 on the week copies (0x48FF60)
                f70: list == PlanList::Week,
                src: None,
                serial6: 0,
            }
        })
        .collect::<Vec<_>>();
    let own = plans.len();
    (l, Arena { plans, own })
}

/// 0x568080: the buildings of block (bx, by) the explore order visits: of the inner 3 × 3 tiles (not the middle
/// one) those of kinds 1..=11 that are their own anchor (`Tile_anchor` 0x5C4610,
/// [`crate::new_city::hq::map_tile_anchor`]: a linked kind-3 / 9 part is not, kinds 6 / 7 / 8 by their anchor
/// searches, which need the door bytes of the look records in [`Map::doors`]).
pub fn block_buildings(map: &Map, bx: i32, by: i32) -> i32 {
    let mut n = 0;
    for dx in 1..4 {
        for dy in 1..4 {
            if dx == 2 && dy == 2 {
                continue;
            }
            let (x, y) = (bx * 5 + dx, by * 5 + dy);
            if map.tile(x, y).is_some_and(|t| (1..12).contains(&t.kind))
                && crate::new_city::hq::map_tile_anchor(map, x, y) == (x, y)
            {
                n += 1;
            }
        }
    }
    n
}

/// Runs `Lieutenant_check_plans` 0x4917D0 for `lt` on the World and writes back what it changes. Returns the
/// share of the week used (`+0x174`) or the error.
pub fn check_lieutenant(w: &mut World, g: ObjId, lt: ObjId, next_order_id: &mut i16) -> Result<i32, CheckError> {
    run_check(w, g, lt, next_order_id).0
}

/// [`check_lieutenant`] and the lieutenant's `+0x250` (not saved) as the check left it.
fn run_check(w: &mut World, g: ObjId, lt: ObjId, next_order_id: &mut i16) -> (Result<i32, CheckError>, Pos) {
    let (mut l, mut a) = view(w, g, lt);
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let mut next_plan = next_plan_id_mut(w);
    let bb = |bx: i32, by: i32| block_buildings(&map, bx, by);
    let r = {
        let mut env = super::Env {
            map: &map,
            rng: &mut w.rng,
            order_times: &times,
            block_buildings: &bb,
            next_plan_id: &mut next_plan,
            next_order_id,
        };
        check(&mut l, &mut a, &mut env)
    };
    set_next_plan_id(w, next_plan);
    write_back(w, lt, &l, &a);
    (if r < 0 { Err(CheckError::from_code(r)) } else { Ok(r) }, l.at)
}

/// [`check_lieutenant`] that also returns the [`super::Layout`] and the check's arena (the plan indices of the
/// layout; copies made by the area expansion have indices >= `arena.own`), for `0x48FF60`
/// ([`crate::order_run`]). The check's side effects are written back; the schedule is returned, not stored.
/// Runs on the week copies `+0x258` ([`make_week_copies`] first), as 0x48FF60's real run does.
pub fn check_lieutenant_layout(w: &mut World, g: ObjId, lt: ObjId, next_order_id: &mut i16) -> (i32, super::Layout, Arena) {
    let (mut l, mut a) = view_of(w, g, lt, PlanList::Week);
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let mut next_plan = next_plan_id_mut(w);
    let bb = |bx: i32, by: i32| block_buildings(&map, bx, by);
    let mut lay = super::Layout::default();
    // 0x4907CE: export plans load their goods on trucks during the walk (ledger of the lieutenant's gang `+0x84 & 0x1F`)
    let gi = w.obj(lt).data.hood_base().map_or(0xF, |h| h.flags & 0x1F) as usize;
    let mut new_trucks = vec![];
    let r = {
        let (city, trucks, gangs) = (&mut w.game.city, &mut w.lists.trucks, &mut w.gangs);
        let mut export = |p: &super::Plan, rng: &mut crate::rng::GameRng| {
            if let Some(gs) = gangs.get_mut(gi) {
                let mut cx = crate::goods_delivery::ExportCtx {
                    city: &mut *city,
                    trucks: &mut *trucks,
                    deliveries: &mut gs.deliveries,
                    new_trucks: &mut new_trucks,
                };
                crate::goods_delivery::export_plan(&mut cx, rng, p.pos.x, p.pos.y, &mut Vec::new());
            }
        };
        let mut env = super::Env {
            map: &map,
            rng: &mut w.rng,
            order_times: &times,
            block_buildings: &bb,
            next_plan_id: &mut next_plan,
            next_order_id,
        };
        super::check_layout_with(&mut l, &mut a, &mut env, &mut lay, &mut export)
    };
    if gi < w.gangs.len() {
        crate::goods_delivery::finish_new_trucks(w, gi, &new_trucks);
    }
    set_next_plan_id(w, next_plan);
    write_back_of(w, lt, &l, &a, PlanList::Week);
    store_expansion(w, lt, &a);
    // 0x48FF60 sorts `+0x258` itself (PlanList_sort 0x493D10, l. 445) before the route start and the expansion,
    // so the copies are left in the check's order (run 34 C emulator: 0x1B38's extort before his collects)
    let ids: Vec<u32> = lay.order.iter().filter_map(|&i| a.plans.get(i)).map(|p| p.id as u32).collect();
    reorder_week_copies(w, lt, &ids);
    (r, lay, a)
}

/// Puts the week copies `+0x258` of `lt` in the order of the plan ids `ids` (copies not named keep their order
/// after them), with their links.
fn reorder_week_copies(w: &mut World, lt: ObjId, ids: &[u32]) {
    let old: Vec<u32> = t1f(w, lt).plans_b.iter().map(|p| p.f_68).collect();
    let mut perm: Vec<usize> = Vec::new();
    for id in ids {
        if let Some(k) = (0..old.len()).find(|&k| old[k] == *id && !perm.contains(&k)) {
            perm.push(k);
        }
    }
    for k in 0..old.len() {
        if !perm.contains(&k) {
            perm.push(k);
        }
    }
    if perm.iter().enumerate().all(|(i, &k)| i == k) {
        return;
    }
    let plans = std::mem::take(&mut t1f_mut(w, lt).plans_b);
    t1f_mut(w, lt).plans_b = perm.iter().map(|&k| plans[k].clone()).collect();
    for l in w.obj_mut(lt).links.iter_mut() {
        if WEEK_FIELDS.contains(&l.field) {
            if let Some(n) = perm.iter().position(|&k| k == l.at[0] as usize) {
                l.at[0] = n as u32;
            }
        }
    }
}

/// 0x48FF60 runs `Lieutenant_expand_plans` 0x493D40 on `+0x258` itself (decomp l. 445-451): every expanded week
/// copy (`+0x70` = 1) is unlinked from `+0x258` and deleted, and its area copies (new 0x74-byte plans: the head by
/// `Order_copy`, `+0x50..+0x64` and `+0x6C` copied, `+0x68` = a new plan id, `+0x70` = 0, the area share and the
/// men) are appended to `+0x258`, where the schedule, [`crate::order_run::reschedule`] and the cleanup find them.
/// Here the check's arena copies (indices `>= own`, [`super::Plan::src`]) are appended to `plans_b` with the check's
/// place / hours / car, then the expanded originals are removed ([`check_lieutenant_layout`] then puts the list in
/// the order the original's in-place sort and expansion leave it, [`super::Layout::order`]). The copy's head keeps
/// the source's `+4` and has `+6` = its second serial ([`super::Plan::serial6`]; run 34 U2, emulator "plansx").
fn store_expansion(w: &mut World, lt: ObjId, a: &Arena) {
    let vehicles: Vec<ObjId> = w.obj(lt).child_list("vehicles").to_vec();
    let mut gone: Vec<i32> = Vec::new();
    for c in &a.plans[a.own..] {
        let Some(k) = c.src.filter(|&k| k < a.own) else { continue };
        let mut p = t1f(w, lt).plans_b[k].clone();
        p.f_68 = c.id as u32;
        p.head.f_06 = c.serial6;
        p.head.f_11 = c.men;
        p.head.grid_28 = c.area.clone();
        p.head.pos_14 = pos_to(c.pos);
        p.f_5c = c.f5c as u32;
        p.f_60 = c.f60 as u32;
        p.f_64 = c.f64 as u32;
        let (head, person) = (plan_link(w, lt, WEEK_FIELDS[0], k), plan_link(w, lt, WEEK_FIELDS[1], k));
        let car = c.vehicle.and_then(|i| vehicles.get(i).copied());
        let j = {
            let f = t1f_mut(w, lt);
            f.plans_b.push(p);
            f.plans_b.len() - 1
        };
        set_plan_link(w, lt, WEEK_FIELDS[0], j, head);
        set_plan_link(w, lt, WEEK_FIELDS[1], j, person);
        set_plan_link(w, lt, WEEK_FIELDS[2], j, car);
        if a.plans[k].f70 && !gone.contains(&a.plans[k].id) {
            gone.push(a.plans[k].id);
        }
    }
    for id in gone {
        remove_week_copy(w, lt, id);
    }
}

/// The check's side effects on the lieutenant: the plans' `+0x5C/+0x60/+0x64`, place and car `+0x6C`, the bombs
/// `+0x19C`, money `+0x27C`, `+0x174` and the schedule.
fn write_back(w: &mut World, lt: ObjId, l: &Lt, a: &Arena) {
    write_back_of(w, lt, l, a, PlanList::Given)
}

/// [`write_back`] onto plan list `list`.
fn write_back_of(w: &mut World, lt: ObjId, l: &Lt, a: &Arena, list: PlanList) {
    w.lieutenant_at.insert(lt, l.at); // +0x250 as the check left it (gang_meetings)
    let vehicles: Vec<ObjId> = w.obj(lt).child_list("vehicles").to_vec();
    for k in 0..a.own {
        let p = &a.plans[k];
        let car = p.vehicle.and_then(|i| vehicles.get(i).copied());
        {
            let f = t1f_mut(w, lt);
            let s = &mut list.of_mut(f)[k];
            s.f_5c = p.f5c as u32;
            s.f_60 = p.f60 as u32;
            s.f_64 = p.f64 as u32;
            s.head.pos_14 = pos_to(p.pos);
        }
        set_plan_link(w, lt, list.fields()[2], k, car);
    }
    let own_ids: Vec<i32> = a.plans.iter().map(|p| p.id).collect();
    let f = t1f_mut(w, lt);
    f.f_19c = l.bombs_used as u32;
    f.f_27c = l.money as u32;
    f.f_174 = l.f174 as u32;
    // The schedule: emptied after a successful check; a failed one leaves its table. The save stores per hour the
    // plan id `+0x68` (run 50 c3, tests/run50c3_plan_markers.rs: every hour entry of 1040 files, 217 194 of them in
    // the emulated original's `Game_save` outputs, names a `+0x258` copy of the same lieutenant by its id).
    f.slots = l
        .slots
        .iter()
        .map(|s| formats::save::objects::person::Type1FSlot {
            hours: s.hours.iter().map(|h| h.map(|i| own_ids[i] as u32)).collect(),
            f_08: None,
            f_0c: 0,
            pos: pos_to(s.pos),
        })
        .collect();
}

/// `Lieutenant_shrink_area` 0x492E80 on plan `id` of lieutenant `lt` ([`super::shrink_area`], each try a full plan
/// check with its side effects and random draws): the plan's area is left at the last try. Returns the code (−1 not
/// an area order, −2 nothing fits, −10 the area now fits) and that area. `at` = the lieutenant's `+0x250` (where
/// the last check left it).
pub fn shrink_plan(
    w: &mut World,
    g: ObjId,
    lt: ObjId,
    id: i32,
    at: Pos,
    next_order_id: &mut i16,
) -> (i32, Option<BitGrid>) {
    let Some(k) = find_plan(w, lt, id) else { return (-1, None) };
    let (mut l, mut a) = view(w, g, lt);
    let map = w.place_map_shared();
    let times: Vec<i32> = w.tables.crimes.iter().map(|c| c.order_time).collect();
    let mut next_plan = next_plan_id_mut(w);
    let bb = |bx: i32, by: i32| block_buildings(&map, bx, by);
    let mut area = a.plans[k].area.clone();
    let kind = a.plans[k].kind;
    let rule = w.rule_size();
    let r = {
        let mut env = super::Env {
            map: &map,
            rng: &mut w.rng,
            order_times: &times,
            block_buildings: &bb,
            next_plan_id: &mut next_plan,
            next_order_id,
        };
        super::shrink_area(rule, kind, &mut area, at, &mut |cand| {
            a.plans[k].area = cand.clone();
            check(&mut l, &mut a, &mut env)
        })
    };
    a.plans[k].area = area.clone();
    set_next_plan_id(w, next_plan);
    write_back(w, lt, &l, &a);
    t1f_mut(w, lt).plans_a[k].head.grid_28 = area.clone();
    (r, (r != -1).then_some(area))
}

/// What a job card asks for (the order head 0x5B8B.. builds from the card, page `+0x3AD4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderCard {
    /// Order type (`crime.txt` record).
    pub kind: u8,
    /// The place (a building's anchor tile, or the area's mean cell for goto / set up business).
    pub pos: Pos,
    /// Target object `+0x1C` (a person to bribe / kidnap / assault / kill / recruit, the receiver of a donation).
    pub target: Option<ObjId>,
    /// Money `+0x20`.
    pub money: i32,
    /// The area `+0x28` (block grid 40 × 32 or tile grid 200 × 160), if the order has one.
    pub area: Option<BitGrid>,
    /// Manpower (card button, page `+0x2DBA` + 1).
    pub men: u8,
    /// [`flag::PRIORITY`] / [`flag::WAIT`] / [`flag::PRIVATE`] / [`flag::REPEAT`].
    pub flags: u16,
    /// The preferred person `+0x58`.
    pub person: Option<ObjId>,
    /// `+0x24` (recruit: what kind of person, page `+0x3169`).
    pub f_24: u8,
    /// Set up business (0x5B8DC0 case 2): the business group (report `+0x44`, route `+0x48`: 2 illegal, 3 legal, 6 /
    /// 7 / 9 the other groups; the economics group of the business panel's entry), the type (`+0x45` / `+0x49`) and
    /// the front of an illegal business (`+0x46` / `+0x4A`). Other cards keep the route's defaults (0xD, 0, none).
    pub f_48: u8,
    pub f_49: u8,
    pub pos_4a: Pos,
    /// The order serials `+4` / `+6` of the order the plan is copied from: a computer gang's planning order
    /// (`gang_ai_turn::AiOrder::serial`). `None`: the card's own order (0x5B9C00) takes a new serial.
    pub serials: Option<[i16; 2]>,
}

impl OrderCard {
    pub fn new(kind: u8) -> OrderCard {
        OrderCard {
            kind,
            pos: crate::path::NONE,
            target: None,
            money: 0,
            area: None,
            men: 1,
            flags: 0,
            person: None,
            f_24: 0x10,
            f_48: 0xD,
            f_49: 0,
            pos_4a: crate::path::NONE,
            serials: None,
        }
    }
}

/// The result of giving an order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    /// The plan was added (its id); the share of the week the lieutenant now uses.
    Added { id: i32, week_share: i32 },
    /// The lieutenant already has a plan equal to this one (0x5671B0): the original asks "You've already got
    /// someone doing that this week boss. Sure you wanna do it again?" — the plan is in the list; call
    /// [`confirm_plan`] to go on or [`cancel_plan`] to take it back.
    Duplicate { id: i32 },
    /// The check failed; the plan was taken back.
    Refused(CheckError),
    /// An area order failed with −1 / −2: the plan was taken back after `Lieutenant_shrink_area` 0x492E80 searched
    /// the largest area that fits; `area` (the last area tried) goes on the job card, and the lieutenant answers
    /// with `code` (−10 a smaller area fits, −2 none).
    Smaller { error: CheckError, code: i32, area: BitGrid },
}

/// `Lieutenant_add_plan` 0x48F860: a new plan from the card, appended to `+0x200`: flag bit 5 (report), plan id
/// from global 0x79BE28 (incremented), manpower = the `crime.txt` manpower when the card gives 0, the area of a
/// tile grid kept to anchor tiles ([`keep_anchor_tiles`], 0x49C890), the preferred person.
/// The plan's constructor takes one order serial and `Order_copy` gives it the card order's `+4` / `+6`: a computer
/// gang's planning order's ([`OrderCard::serials`]), else the card's own order (0x5B9C00), which took the serial
/// before. Returns the plan's index and whether an equal plan already existed (0x5671B0: same target, place,
/// money, `+0x24`, type and area).
pub fn add_plan(w: &mut World, lt: ObjId, card: &OrderCard, next_order_id: &mut i16) -> (usize, i32, bool) {
    let mut head: RouteHead = crate::tick::people::new_order(next_order_id);
    match card.serials {
        Some([a, b]) => {
            head.f_04 = a;
            head.f_06 = b;
        }
        None => *next_order_id = next_order_id.wrapping_add(1),
    }
    head.f_10 = card.kind;
    head.f_11 = card.men;
    head.f_20 = Wide(card.money as u32);
    head.f_24 = card.f_24;
    head.f_48 = card.f_48;
    head.f_49 = card.f_49;
    head.pos_14 = pos_to(card.pos);
    head.pos_4a = pos_to(card.pos_4a);
    if let Some(a) = &card.area {
        head.grid_28 = a.clone();
        keep_anchor_tiles(w, &mut head.grid_28);
    }
    let flags = (card.flags & !flag::PACE) | flag::REPORT;
    crate::tick::people::set_order_flags(&mut head, flags);
    if head.f_11 == 0 {
        head.f_11 = w.tables.crimes.get(usize::from(card.kind)).map_or(0, |c| c.manpower as u8);
    }
    let dup = {
        let f = t1f(w, lt);
        f.plans_a.iter().enumerate().any(|(k, p)| {
            p.head.f_20.0 == head.f_20.0
                && p.head.pos_14 == head.pos_14
                && plan_link(w, lt, "plans_a.head", k) == card.target
                && p.head.f_24 == head.f_24
                && p.head.f_10 == head.f_10
                && p.head.grid_28 == head.grid_28
        })
    };
    let id = next_plan_id_mut(w);
    set_next_plan_id(w, id + 1);
    let plan = Plan { head, f_50: 0, f_54: 0, f_5c: 0, f_60: 0, f_64: 0, f_68: id as u32 };
    let k = {
        let f = t1f_mut(w, lt);
        f.plans_a.push(plan);
        f.plans_a.len() - 1
    };
    set_plan_link(w, lt, "plans_a.head", k, card.target);
    set_plan_link(w, lt, "plans_a.+0x58", k, card.person);
    (k, id, dup)
}

/// 0x49C890 on a plan's area (`Lieutenant_add_plan` 0x48F860 on the head's `+0x28`; run 50 c3 decompile): only a
/// 200 × 160 tile grid with a set bit; in every 5 × 5 block the inner tiles (1..=3, 1..=3) that are set and whose
/// `Tile_anchor` 0x5C4610 is another tile are cleared (a big building keeps only its anchor tile). No draws.
pub fn keep_anchor_tiles(w: &World, g: &mut BitGrid) {
    // run 82 f: the rule size's tile grid (200 × 160 unless a Fan large city)
    let (tw, th) = (w.rule_size().tiles_w() as i32, w.rule_size().tiles_h() as i32);
    if g.w != tw as u32 || g.h != th as u32 || g.data.iter().all(|&b| b == 0) {
        return;
    }
    // run 82 t: only the set cells are looked at (`territory::set_bits`; a plan's area is a few cells of a Huge
    // city's 128 000); each cell's test reads the World and its own bit only, so the order does not matter
    let cells = (tw * th) as usize;
    let drop: Vec<usize> = crate::territory::set_bits(&g.data)
        .take_while(|&k| k < cells)
        .filter(|&k| {
            let (x, y) = ((k % tw as usize) as i32, (k / tw as usize) as i32);
            (1..4).contains(&(x % 5)) && (1..4).contains(&(y % 5)) && crate::gang_intel::tile_anchor_world(w, x, y) != (x, y)
        })
        .collect();
    for k in drop {
        g.data[k >> 3] &= !(0x80u8 >> (k & 7));
    }
}

/// The index of plan `id` in the lieutenant's list (0x48FA30).
pub fn find_plan(w: &World, lt: ObjId, id: i32) -> Option<usize> {
    t1f(w, lt).plans_a.iter().position(|p| p.f_68 as i32 == id)
}

/// `Lieutenant_remove_plan` 0x48FAE0: the plan with id `id` leaves `+0x200` and is deleted. Returns its type.
pub fn remove_plan(w: &mut World, lt: ObjId, id: i32) -> Option<u8> {
    remove_from(w, lt, PlanList::Given, id)
}

/// A bomb order (25) takes a bomb from the gang's stock `+0x340` into the lieutenant's `+0x198` when all his
/// bombs are in use (`+0x198 <= +0x19C`), the stock is not empty and he holds fewer than 200 (0x5B9C00 /
/// 0x682450, before the check).
fn take_bomb(w: &mut World, g: ObjId, lt: ObjId) {
    let (have, used) = {
        let f = t1f(w, lt);
        (f.f_198 as i32, f.f_19c as i32)
    };
    let stock = match &w.obj(g).data {
        ObjData::Gang(p) => p.stock_explosives as i32,
        _ => 0,
    };
    if (have == used || have - used < 0) && stock != 0 && have < 200 {
        if let ObjData::Gang(p) = &mut w.obj_mut(g).data {
            p.stock_explosives = (stock - 1) as u32;
        }
        t1f_mut(w, lt).f_198 = (have + 1) as u32;
    }
}

/// Cancelling a bomb order gives a bomb back (0x5BA630 / 0x6826A0): when the lieutenant has more bombs than in
/// use and the gang's stock is below 200.
fn return_bomb(w: &mut World, g: ObjId, lt: ObjId) {
    let (have, used) = {
        let f = t1f(w, lt);
        (f.f_198 as i32, f.f_19c as i32)
    };
    let stock = match &w.obj(g).data {
        ObjData::Gang(p) => p.stock_explosives as i32,
        _ => 0,
    };
    if have - used > 0 && stock < 200 {
        t1f_mut(w, lt).f_198 = (have - 1) as u32;
        if let ObjData::Gang(p) = &mut w.obj_mut(g).data {
            p.stock_explosives = (stock + 1) as u32;
        }
    }
}

/// Giving lieutenant `lt` of gang `g` an order (the job card's Confirm, 0x5B9C00 single player; the network
/// message kind 0x15 runs the same steps in 0x682450): [`add_plan`]; an equal plan already there → [`Given::Duplicate`]
/// (the check runs once for the page's time indicator); else [`confirm_plan`].
pub fn give_order(w: &mut World, g: ObjId, lt: ObjId, card: &OrderCard, next_order_id: &mut i16) -> Given {
    give_order_with(w, g, lt, card, next_order_id, None)
}

/// [`give_order`] with the bomb decision of 0x5B9C00 given: it takes a bomb when the job card's class `+0x2DD0` is
/// 0x15 (Bomb). On a Retry Order (0x4AF560) that is the class of the last card opened or viewed, not the retried
/// order's (bug GU9, run 35 N2); `None` decides by the plan's kind (a card's own Confirm, where both agree).
pub fn give_order_with(w: &mut World, g: ObjId, lt: ObjId, card: &OrderCard, next_order_id: &mut i16, bomb: Option<bool>) -> Given {
    let (_, id, dup) = add_plan(w, lt, card, next_order_id);
    if dup {
        let _ = check_lieutenant(w, g, lt, next_order_id);
        return Given::Duplicate { id };
    }
    confirm_plan_with(w, g, lt, id, next_order_id, bomb)
}

/// The second half of 0x5B9C00 (also after the repeat confirmation — yes): a bomb order takes a bomb, the
/// plans are checked; a failure takes the plan back (0x48FAE0); for −1 / −2 on explore, extort, collect
/// protection, intimidate and recruit first [`shrink_plan`] (0x492E80) finds the area that would fit
/// ([`Given::Smaller`]).
pub fn confirm_plan(w: &mut World, g: ObjId, lt: ObjId, id: i32, next_order_id: &mut i16) -> Given {
    confirm_plan_with(w, g, lt, id, next_order_id, None)
}

/// [`confirm_plan`] with the bomb decision given (see [`give_order_with`]).
pub fn confirm_plan_with(w: &mut World, g: ObjId, lt: ObjId, id: i32, next_order_id: &mut i16, bomb: Option<bool>) -> Given {
    let by_kind = || find_plan(w, lt, id).map(|k| t1f(w, lt).plans_a[k].head.f_10) == Some(0x19);
    if bomb.unwrap_or_else(by_kind) {
        take_bomb(w, g, lt);
    }
    match run_check(w, g, lt, next_order_id) {
        (Ok(week_share), _) => Given::Added { id, week_share },
        (Err(e), at) => {
            let kind = find_plan(w, lt, id).map(|k| t1f(w, lt).plans_a[k].head.f_10);
            let mut suggestion = None;
            if matches!(e, CheckError::Time | CheckError::Men) && matches!(kind, Some(7 | 0xC | 0xF | 0x12 | 0x13)) {
                let (code, area) = shrink_plan(w, g, lt, id, at, next_order_id);
                suggestion = area.map(|a| (code, a));
            }
            remove_plan(w, lt, id);
            match suggestion {
                Some((code, area)) => Given::Smaller { error: e, code, area },
                None => Given::Refused(e),
            }
        }
    }
}

/// The AI's retry of a failed area order (Gang_ai 0x6D46B2 at 0x6D4CB8): `Lieutenant_shrink_area` 0x492E80 runs
/// on the **job's** order head (`job_area`, shrunk in place), not on the plan, which holds a deep copy (0x567220) —
/// so every try checks the unchanged plans (bug GO3; the tries still draw random numbers and leave their side
/// effects), and then the plans are checked once more. `at` = the lieutenant's `+0x250` after the failed check.
/// Returns that last check.
pub fn ai_shrink_retry(
    w: &mut World,
    g: ObjId,
    lt: ObjId,
    kind: u8,
    job_area: &mut BitGrid,
    at: Pos,
    next_order_id: &mut i16,
) -> Result<i32, CheckError> {
    super::shrink_area(w.rule_size(), kind, job_area, at, &mut |_| {
        crate::draw_probe::mark_obj(0x4917D0, w, lt);
        run_check(w, g, lt, next_order_id).0.unwrap_or_else(|e| match e {
            CheckError::Time => -1,
            CheckError::Men => -2,
            CheckError::Person => -4,
            CheckError::Bombs => -6,
            CheckError::Money => -7,
            CheckError::Weapons => -12,
            CheckError::Other(c) => c,
        })
    });
    crate::draw_probe::mark_obj(0x4917D0, w, lt);
    check_lieutenant(w, g, lt, next_order_id)
}

/// The lieutenant's `+0x250` (not saved) as a check of his plans leaves it, with the check's result.
pub fn check_lieutenant_at(
    w: &mut World,
    g: ObjId,
    lt: ObjId,
    next_order_id: &mut i16,
) -> (Result<i32, CheckError>, Pos) {
    run_check(w, g, lt, next_order_id)
}

/// The cancel-order action (0x5BA630 single player, network kind 0x16 0x6826A0): the plan leaves the list, the plans are
/// checked again (the time indicator), and a cancelled bomb order gives its bomb back (after the check).
pub fn cancel_plan(w: &mut World, g: ObjId, lt: ObjId, id: i32, next_order_id: &mut i16) -> Result<i32, CheckError> {
    cancel_plan_with(w, g, lt, id, next_order_id, None)
}

/// [`cancel_plan`] with the bomb decision of 0x5BA630 given. The single-player routine gives a bomb back when the job
/// card's class `+0x2DD0` is 0x15 (Bomb), not by the removed plan's type (the network twin 0x6826A0 reads the
/// plan's type), and only when 0x48FAE0 found the plan: the lieutenant holds more bombs than are in use
/// (`+0x198 - +0x19C > 0`) and the gang's stock `+0x340` is below 200 (one bomb moves, whether or not this order had
/// taken one). A card's own Edit / Cancel has the class of its plan; the repeat-order box's No after a Retry Order
/// (bug GU9) has the stale class, which the caller passes as `Some`. `None`: by the plan's type.
pub fn cancel_plan_with(w: &mut World, g: ObjId, lt: ObjId, id: i32, next_order_id: &mut i16, bomb: Option<bool>) -> Result<i32, CheckError> {
    let kind = remove_plan(w, lt, id);
    let r = check_lieutenant(w, g, lt, next_order_id);
    if kind.is_some() && bomb.unwrap_or(kind == Some(0x19)) {
        return_bomb(w, g, lt);
    }
    r
}

/// `Org_recheck_plans` 0x5BBB30 (after a hood left a lieutenant's squad, message kind 1): when the check fails
/// with −4 every plan whose preferred person is no longer in the squad (0x688AF0) is deleted; on another failure
/// the newest plan (largest id) is deleted; then again, until the check passes.
pub fn recheck_plans(w: &mut World, g: ObjId, lt: ObjId, next_order_id: &mut i16) -> i32 {
    recheck_plans_first(w, g, lt, next_order_id).1
}

/// [`recheck_plans`], also returning the first check's code (0x5BBB30 with its flag set answers a first failure
/// other than −4 with the speech sample of 0x5BBEE0; the recursive calls pass 0).
pub fn recheck_plans_first(w: &mut World, g: ObjId, lt: ObjId, next_order_id: &mut i16) -> (i32, i32) {
    let mut first = None;
    let r = recheck_loop(w, g, lt, next_order_id, &mut first);
    (first.unwrap_or(r), r)
}

fn recheck_loop(w: &mut World, g: ObjId, lt: ObjId, next_order_id: &mut i16, first: &mut Option<i32>) -> i32 {
    for _ in 0..64 {
        let r = check_lieutenant(w, g, lt, next_order_id);
        first.get_or_insert(match &r {
            Ok(v) => *v,
            Err(e) => crate::plans::CheckError::code(e),
        });
        match r {
            Ok(v) => return v,
            Err(CheckError::Person) => {
                let n = t1f(w, lt).plans_a.len();
                let gone: Vec<i32> = (0..n)
                    .filter(|&k| plan_link(w, lt, "plans_a.+0x58", k).is_some_and(|p| !has_member(w, lt, p)))
                    .map(|k| t1f(w, lt).plans_a[k].f_68 as i32)
                    .collect();
                if gone.is_empty() {
                    return -4;
                }
                for id in gone {
                    remove_plan(w, lt, id);
                }
            }
            Err(_) => {
                let Some(id) = t1f(w, lt).plans_a.iter().map(|p| p.f_68 as i32).max() else { return 0 };
                remove_plan(w, lt, id);
            }
        }
    }
    -1
}

/// A block grid (40 × 32) with the given blocks set; a tile grid (200 × 160) with the given tiles set.
pub fn block_area(blocks: &[(i32, i32)]) -> BitGrid {
    let mut g = super::grid(BLOCKS.0, BLOCKS.1);
    for &(x, y) in blocks {
        super::gset(&mut g, x, y);
    }
    g
}

pub fn tile_area(tiles: &[(i32, i32)]) -> BitGrid {
    let mut g = super::grid(super::TILES.0, super::TILES.1);
    for &(x, y) in tiles {
        super::gset(&mut g, x, y);
    }
    g
}

/// Number of cells of a plan's area.
pub fn area_cells(p: &Plan) -> i32 {
    gcount(&p.head.grid_28)
}

#[cfg(test)]
mod cancel_tests {
    use super::*;

    /// A shipped save with a gang boss and a lieutenant (read from the player's install at run time; the test
    /// returns when there is none).
    fn fixture() -> Option<(World, ObjId, ObjId)> {
        let dir = formats::test_game_dir()?;
        let tables = formats::tables::Tables::load(&dir).ok()?;
        std::fs::read_dir(dir.path("Saved Games")).ok()?.flatten().find_map(|f| {
            let save = formats::save::parse(&std::fs::read(f.path()).ok()?).ok()?;
            let w = World::from_save(save, tables.clone()).after_game_load();
            w.gangs.iter().find_map(|g| {
                let lt = w.obj(g.boss).child_list("t1f_a").first().copied()?;
                Some((g.boss, lt))
            })
            .map(|(boss, lt)| (w, boss, lt))
        })
    }

    fn bombs(w: &World, g: ObjId, lt: ObjId) -> (u32, u32) {
        let stock = match &w.obj(g).data {
            ObjData::Gang(p) => p.stock_explosives,
            _ => unreachable!(),
        };
        (t1f(w, lt).f_198, stock)
    }

    fn set_bombs(w: &mut World, g: ObjId, lt: ObjId, held: u32, used: u32, stock: u32) {
        let f = t1f_mut(w, lt);
        f.f_198 = held;
        f.f_19c = used;
        if let ObjData::Gang(p) = &mut w.obj_mut(g).data {
            p.stock_explosives = stock;
        }
    }

    /// 0x5BA630 (single player): after 0x48FAE0 found the plan and the check ran, a bomb moves from the lieutenant to
    /// the gang's stock when the card class is Bomb, the lieutenant holds more bombs than are in use and the stock is
    /// below 200. The class is the removed plan's own on a card's Edit / Cancel (`None`) and the stale card's after a
    /// Retry Order (`Some`, bug GU9). A plan that is not in the list moves no bomb.
    #[test]
    fn cancel_returns_a_bomb_by_the_card_class_when_the_plan_was_found() {
        let Some((mut w, g, lt)) = fixture() else { return };
        let mut serial = w.order_serial;
        fn give(w: &mut World, lt: ObjId, serial: &mut i16, kind: u8) -> i32 {
            add_plan(w, lt, &OrderCard::new(kind), serial).1
        }
        let cases: [(u8, Option<bool>, bool); 6] = [
            (0x19, None, true),          // a bomb order: its own class
            (0x19, Some(true), true),
            (0x19, Some(false), false),  // retried under another card's class: none
            (0x15, None, false),         // a raid: none
            (0x15, Some(true), true),    // retried under a bomb card's class: one
            (0x15, Some(false), false),
        ];
        for (kind, bomb, moves) in cases {
            set_bombs(&mut w, g, lt, 2, 0, 3);
            let id = give(&mut w, lt, &mut serial, kind);
            let _ = cancel_plan_with(&mut w, g, lt, id, &mut serial, bomb);
            let want = if moves { (1, 4) } else { (2, 3) };
            assert_eq!(bombs(&w, g, lt), want, "kind {kind:#x} bomb {bomb:?}");
        }
        // no plan with that id: nothing moves, whatever the class
        set_bombs(&mut w, g, lt, 2, 0, 3);
        let _ = cancel_plan_with(&mut w, g, lt, 0x7FFF, &mut serial, Some(true));
        assert_eq!(bombs(&w, g, lt), (2, 3));
        // the check starts from `+0x19C` = 0 and counts the bombs the remaining plans use, so a lieutenant with no spare
        // bomb or a full stock moves none
        for (held, used, stock) in [(0, 0, 3), (2, 0, 200)] {
            set_bombs(&mut w, g, lt, held, used, stock);
            let id = give(&mut w, lt, &mut serial, 0x19);
            let _ = cancel_plan_with(&mut w, g, lt, id, &mut serial, None);
            assert_eq!(bombs(&w, g, lt), (held, stock), "held {held} used {used} stock {stock}");
        }
    }
}
