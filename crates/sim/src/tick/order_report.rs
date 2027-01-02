// SPDX-License-Identifier: GPL-3.0-or-later
//! The report virtuals of a gang person's orders (helper run11 "reports", decompiler + disassembly):
//!
//! - `Gangster_report_orders` 0x4C7DE0 (0x1C vt `+0x160`; also run by the lieutenant's 0x49B700 on himself, then
//!   vt `+0x164` / `+0x168` dispatch to the lieutenant versions): the current order `+0x54` gets a result by its
//!   type, then every queued order not of type 0x10 gets the default result (4 when the life state is not 0, else 2,
//!   or 7 with `+0x84` bit 0x80). Life state ≠ 0: the current order also gets 4 (the dying path of
//!   [`super::gangster_die::report_orders`]).
//! - Collect (order 7, vt `+0x164`: 0x4CDDA0 gangster / 0x49B0F0 lieutenant): `+0x134` moves to `+0xC0`'s `+0x180`
//!   (lieutenant: his own `+0x180`) and to gang `+0x838`; then over the order's block grid (`+0x28`), the inner 3 × 3
//!   tiles (block tile slots 6..8, 11..13, 16..18) of kind 3 / 9 with a controller ([`scan_block_grid`]).
//! - Extort (order 0x12, vt `+0x168`: 0x4D1000 gangster / 0x49AE90 lieutenant): the same money move, then over the
//!   order's tile grid ([`scan_tile_grid`]: the tile's owner `+0xB0` decides instead of flag bit 1).
//! - Order 0x13 (0x4D2060, only when the order has no target `+0x1C`): tile grid, kinds 1..10, shopkeepers only.
//! - Raid money (0x4D2810, 0x1C vt `+0x16C`): `+0x134` → `+0xC0`'s `+0x180` and gang `+0x83C` ([`raid_money`];
//!   the only slot `+0x16C` call is 0x49BCAB in `Lieutenant_report_orders` 0x49B700, order type 0x15 case (jump
//!   table 0x49C0CC), sub-type 0x10 and life state 0 (`+0x24 & 0x38000000`): [`lieutenant_report_orders`]' 0x15 arm; run 48 a).
//!
//! Each scan collects the controllers it judges into a list (0x45F970 append-unique) that goes to the report entry
//! as its items (`LastWeekReport_add_order_result` 0x437DC0: game id `+0x40`, home tile `+0x3E` / `+0x3F`); a
//! shopkeeper (class 0xF) gets `+0x28` bit 0x80 set ("paying") or cleared. Result: 1 when the list is empty, else
//! 2, or 5 (0xB for 0x13) when any judged controller refused.
//!
//! Gang `+0x838` / `+0x83C` are not saved: [`World::gang_week_takings`]. Ported in run 11 (reports2): take-over
//! 0x4CC360 (order 2), buy 0x4CC8F0 (order 6; the purchase itself ported in run 12
//! "buybuild"; the closed-building rebuild `Building_remove_destroyed` in run 13: [`buy_result`]), order 0xF (gang `+0x27C` candidates; `+0x9A` += 50), the gang part 0x6DE6D0 of extort
//! (the "known" nibbles), the lieutenant's plan walk over `+0x258` ([`plan_report`]; the finishing actions of most
//! types are counted stubs). Build 0x4CD2E0 (order 9) is ported since (`build_result`); only its
//! construction of kinds 3 / 6 / 7 is a counted stub (run 48 a: the old "success assumed" note was stale).

use super::gangster_die::report_result_items;
use super::people::{order_flags, Person, Stubs};
use crate::patrol::officer::link_obj;
use crate::world::{ObjData, ObjId, World};
use formats::save::city::{Building, TileBody};
use formats::save::objects::person::{Plan, RouteHead};

/// One report item: game id `+0x40`, home tile `+0x3E`, `+0x3F` (the last two bytes are not written: 0 here).
pub type Item = [u8; 8];

fn building(b: &TileBody) -> Option<&Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

/// A map tile as the report scans see it.
#[derive(Debug, Clone, Copy)]
struct TileInfo {
    /// vt `+0x20`.
    kind: u8,
    /// vt `+0x88` = `(+0x38 >> 3) & 0xFFFF07FF`.
    flags: u32,
    /// vt `+0xC8` = `+0x38 & 7`.
    state: u8,
    /// vt `+0xA8` controller (tile `+0x2C`; a linked kind-3 / 9 part: its anchor's).
    ctrl: Option<ObjId>,
    /// vt `+0xB0` owner (tile `+0x30`).
    owner: Option<ObjId>,
}

fn tile_info(w: &World, bi: usize, k: usize) -> Option<TileInfo> {
    let t = w.game.city.blocks.get(bi)?.tiles.get(k)?;
    let b = building(&t.body);
    // a linked part of a kind-3 / 9 business (a, b = the anchor's tile in the block) answers vt +0xA8 with the
    // anchor's controller (emulator item order of the collect case); the owner +0xB0 likewise (the part vtable
    // 0x781260: +0xA8 0x6B7880 / +0xB0 0x6B78B0 jump to the anchor +0x6C's slot, run 49 a)
    let lk = if (t.kind == 3 || t.kind == 9) && (0..5).contains(&t.a) && (0..5).contains(&t.b) { (t.b * 5 + t.a) as usize } else { k };
    let link = w.tile_links.find(bi, lk);
    // run 51 m: the part vtable forwards the flag word +0x88 (0x6B7660) and the state +0xC8 (0x6B7940) to the
    // anchor as well (emulator sds52: the anchor of a played week's kind-9 business had flag bit 0, its parts not;
    // the collect scans skip all nine tiles)
    let b = if lk != k { w.game.city.blocks[bi].tiles.get(lk).and_then(|a| building(&a.body)).or(b) } else { b };
    Some(TileInfo {
        kind: t.kind,
        flags: b.map_or(0, |b| u32::from(b.bits_38_b) & 0x7FF),
        state: b.map_or(0, |b| b.bits_38_a & 7),
        ctrl: link.and_then(|l| l.f_2c.obj()),
        owner: link.and_then(|l| l.f_30.obj()),
    })
}

/// `Map_tile_at` (x, y) in tiles.
fn tile_xy(w: &World, x: i32, y: i32) -> Option<TileInfo> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    tile_info(w, ((y / 5) * bw + x / 5) as usize, ((y % 5) * 5 + x % 5) as usize)
}

fn grid_get(g: &formats::save::objects::BitGrid, x: i32, y: i32) -> bool {
    crate::plans::gbit(g, x, y)
}

fn class(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn f84(w: &World, id: ObjId) -> u32 {
    w.obj(id).data.hood_base().map_or(0, |h| h.flags)
}

/// Person `+0x28` bit 0x80 (saved actor bit byte 10; the scenario layout has no such byte: counted stub).
fn set_paying(w: &mut World, id: ObjId, on: bool, stubs: &mut Stubs) {
    match w.obj_mut(id).data.actor_mut() {
        Some(a) if a.bits_24.0.len() == 13 => a.bits_24.0[10] = u8::from(on),
        _ => stubs.hit("order report: +0x28 bit 0x80 of a person without the saved bit byte"),
    }
}

/// The scan list (0x45F970 append-unique by object).
#[derive(Default)]
struct Scan {
    list: Vec<ObjId>,
    result: u32,
}

impl Scan {
    fn new(result: u32) -> Self {
        Scan { list: Vec::new(), result }
    }
    fn add(&mut self, id: ObjId) {
        if !self.list.contains(&id) {
            self.list.push(id);
        }
    }
    /// The result passed on: 1 for an empty list.
    fn result(&self) -> u32 {
        if self.list.is_empty() { 1 } else { self.result }
    }
    fn items(&self, w: &World) -> Vec<Item> {
        self.list
            .iter()
            .map(|&id| {
                let (gid, x, y) = w.obj(id).data.actor().map_or((0, 0, 0), |a| (a.game_id, a.f_3e.0, a.f_3f.0));
                let g = gid.to_le_bytes();
                [g[0], g[1], g[2], g[3], x as u8, y as u8, (x >> 8) as u8, (y >> 8) as u8]
            })
            .collect()
    }
}

/// The non-shopkeeper controller part shared by the collect / extort scans: a hood-class person of `me`'s gang is
/// skipped, anyone else is listed as refusing (result 5, `+0x28` bit 0x80 cleared).
fn judge_other(w: &mut World, me: ObjId, c: ObjId, s: &mut Scan, stubs: &mut Stubs) {
    if crate::election_shares::is_hood_class(class(w, c)) && (f84(w, me) ^ f84(w, c)) & 0x1F == 0 {
        return;
    }
    s.add(c);
    s.result = 5;
    set_paying(w, c, false, stubs);
}

/// The block-grid scan of collect (0x4CDDA0 / 0x49B0F0): blocks (x outer, y inner) set in the grid, their inner
/// 3 × 3 tiles in pointer-slot order (column by column); kind 3 / 9 with a controller c: a shopkeeper with flags & 0xA → refusing (5, bit
/// cleared), else flags & 1 → skipped, else paying (bit set); others: [`judge_other`].
fn scan_block_grid(w: &mut World, me: ObjId, grid: &formats::save::objects::BitGrid, stubs: &mut Stubs, skip_empty: bool) -> Scan {
    let mut s = Scan::new(2);
    let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
    for x in 0..bw {
        for y in 0..bh {
            if !grid_get(grid, x, y) {
                continue;
            }
            // block tile pointers +0x18.. are column-major (slot = tx·5 + ty; emulator item order): tx outer
            for (tx, ty) in [(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (2, 3), (3, 1), (3, 2), (3, 3)] {
                let (bi, k) = ((y * bw + x) as usize, ty * 5 + tx);
                let Some(t) = tile_info(w, bi, k) else { continue };
                let Some(c) = t.ctrl.filter(|_| t.kind == 3 || t.kind == 9) else { continue };
                // This scan also lists unvisited shops, independently of the collection step.
                if skip_empty && super::order_business::empty_shop(w, bi, k) {
                    continue;
                }
                if class(w, c) == 0xF {
                    if t.flags & 0xA != 0 {
                        s.add(c);
                        s.result = 5;
                        set_paying(w, c, false, stubs);
                    } else if t.flags & 1 == 0 {
                        s.add(c);
                        set_paying(w, c, true, stubs);
                    }
                } else {
                    judge_other(w, me, c, &mut s, stubs);
                }
            }
        }
    }
    s
}

/// The tile-grid scan of extort (0x4D1000 / 0x49AE90): tiles (x outer, y inner) set in the grid, kind 3 / 9 with
/// a controller c: a shopkeeper whose tile owner is `gang` → skipped; owner another and flags & 6 → refusing (5,
/// bit cleared); else paying (bit set); others: [`judge_other`].
fn scan_tile_grid(w: &mut World, me: ObjId, gang: Option<ObjId>, grid: &formats::save::objects::BitGrid, stubs: &mut Stubs) -> Scan {
    let mut s = Scan::new(2);
    let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    for x in 0..tw {
        for y in 0..th {
            if !grid_get(grid, x, y) {
                continue;
            }
            let Some(t) = tile_xy(w, x, y) else { continue };
            let Some(c) = t.ctrl.filter(|_| t.kind == 3 || t.kind == 9) else { continue };
            if class(w, c) == 0xF {
                let own = t.owner.is_some() && t.owner == gang;
                if own {
                    continue;
                }
                if t.flags & 6 != 0 {
                    s.add(c);
                    s.result = 5;
                    set_paying(w, c, false, stubs);
                } else {
                    s.add(c);
                    set_paying(w, c, true, stubs);
                }
            } else {
                judge_other(w, me, c, &mut s, stubs);
            }
        }
    }
    s
}

/// 0x4D2060 (order 0x13 without a target): tile grid, kinds 1..10 whose controller is a shopkeeper: flags & 6 →
/// refusing (result 0xB, bit cleared); else flags & 0x10 → skipped; else paying (bit set).
fn scan_0x13(w: &mut World, grid: &formats::save::objects::BitGrid, stubs: &mut Stubs) -> Scan {
    let mut s = Scan::new(2);
    let (tw, th) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
    for x in 0..tw {
        for y in 0..th {
            if !grid_get(grid, x, y) {
                continue;
            }
            let Some(t) = tile_xy(w, x, y) else { continue };
            let Some(c) = t.ctrl.filter(|_| (1..=10).contains(&t.kind)) else { continue };
            if class(w, c) != 0xF {
                continue;
            }
            if t.flags & 6 != 0 {
                s.add(c);
                s.result = 0xB;
                set_paying(w, c, false, stubs);
            } else if t.flags & 0x10 == 0 {
                s.add(c);
                set_paying(w, c, true, stubs);
            }
        }
    }
    s
}

/// Gang slot of a gang object (the person's `+0x74`).
fn gang_slot(w: &World, g: ObjId) -> Option<usize> {
    w.gangs.iter().position(|s| s.boss == g)
}

/// Where `+0x134` goes: the lieutenant `+0xC0`'s `+0x180` (a gangster), his own `+0x180` (a lieutenant).
fn move_money(w: &mut World, me: ObjId, which: usize) {
    let (amount, lt) = match &mut w.obj_mut(me).data {
        ObjData::T1C(t) => (std::mem::take(&mut t.f_134), None),
        ObjData::T1F(t) => (std::mem::take(&mut t.base.f_134), Some(me)),
        _ => return,
    };
    let target = match lt {
        Some(l) => Some(l),
        None => link_obj(w, me, "+0xC0"),
    };
    // A null +0xC0 would make the original write to address 0x180; here nothing is added then. Not reachable
    // (run 48 d): every 0x1C is made under a lieutenant with `+0xC0` = him (0x4D9C20 via order_run / Hood_arrest
    // 0x6F8F90 promotion, street order 0x45C970 attaches to his `+0xC0`), `Gang_fix_member_links` 0x6DF710 sets it
    // again each week; the clears (Hood_release 0x6F9300 on a sack, the AI turn) are organiser / week processing
    // and take him out of the lieutenant's lists, so no order of his runs with it null.
    if let Some(ObjData::T1F(t)) = target.map(|l| &mut w.obj_mut(l).data) {
        t.f_180 = t.f_180.wrapping_add(amount);
    }
    if let Some(i) = link_obj(w, me, "+0x74").and_then(|g| gang_slot(w, g)) {
        let v = &mut w.gang_week_takings[i][which];
        *v = v.wrapping_add(amount as i32);
    }
}

/// 0x4D2810 (0x1C vt `+0x16C`): `+0x134` → `+0xC0`'s `+0x180` and gang `+0x83C`.
pub fn raid_money(w: &mut World, me: ObjId) {
    move_money(w, me, 1);
}

fn report(w: &mut World, stubs: &mut Stubs, o: &RouteHead, result: u32, p: &Person, s: Option<&mut Scan>) {
    let mut items = s.as_deref().map(|s| s.items(w)).unwrap_or_default();
    report_result_items(w, stubs, o, result, p, &mut items);
    if let Some(s) = s {
        s.list.retain(|&id| {
            let game_id = w.obj(id).data.game_id().unwrap_or(0).to_le_bytes();
            items.iter().any(|item| item[..4] == game_id)
        });
    }
}

/// Collect (vt `+0x164`: 0x4CDDA0 / 0x49B0F0).
fn report_collect(w: &mut World, stubs: &mut Stubs, o: &RouteHead, p: &Person) {
    move_money(w, p.id, 0);
    let mut s = scan_block_grid(w, p.id, &o.grid_28, stubs, super::order_business::fix_go6());
    report(w, stubs, o, s.result(), p, Some(&mut s));
}

/// Extort (vt `+0x168`: 0x4D1000 / 0x49AE90).
fn report_extort(w: &mut World, stubs: &mut Stubs, o: &RouteHead, p: &Person) {
    move_money(w, p.id, 0);
    let gang = link_obj(w, p.id, "+0x74");
    let mut s = scan_tile_grid(w, p.id, gang, &o.grid_28, stubs);
    report(w, stubs, o, s.result(), p, Some(&mut s));
    if order_flags(o) & 0x20 != 0 {
        gang_part_extort(w, p, &s.list);
    }
}

fn tile_idx(w: &World, x: i32, y: i32) -> Option<(usize, usize)> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    Some((((y / 5) * bw + x / 5) as usize, ((y % 5) * 5 + x % 5) as usize))
}

/// Person `+0x150` bit 0 (saved byte `b_0`: "runs a business").
fn set_runs(w: &mut World, id: ObjId, on: bool) {
    let b = match &mut w.obj_mut(id).data {
        ObjData::T1C(t) => &mut t.b_0,
        ObjData::T1F(t) => &mut t.base.b_0,
        _ => return,
    };
    if on {
        *b |= 1;
    } else {
        *b &= !1;
    }
}

/// Take-over 0x4CC360 (order 2 in phase 8): the tile at the order's `+0x14` (kind 1..11) controlled by `p`'s gang
/// (vt `+0x58`, kinds 1..10) and run by a gangster (0x1C: his `+0x150` bit 0 cleared) or by the gang itself
/// (0x1E): `p` runs it (`+0x150` bit 0 set, vt `+0xAC(p)` controller, `+0x3E` / `+0x3F` = the tile's `+4` / `+5`).
/// Otherwise (controlled, another controller class; or not controlled) `p`'s `+0x150` bit 0 is cleared.
fn take_over(w: &mut World, p: &Person, o: &RouteHead) {
    if p.body.life != 0 {
        return;
    }
    let Some((bi, k)) = tile_idx(w, i32::from(o.pos_14.x), i32::from(o.pos_14.y)) else { return };
    let t = &w.game.city.blocks[bi].tiles[k];
    if !(1..0xC).contains(&t.kind) {
        return;
    }
    let (x, y) = (t.base.b_4, t.base.b_5);
    if !crate::tile_sale::controlled_by_gang(w, bi, k, (p.body.f_84 & 0x1F) as u8) {
        set_runs(w, p.id, false);
        return;
    }
    // vt +0xA8 of a linked kind-3 / 9 part is its anchor's controller (0x6B7880); `tile_info` resolves it (run 49 a)
    let c = tile_info(w, bi, k).and_then(|t| t.ctrl);
    let cls = c.map_or(0, |c| class(w, c));
    if cls != 0x1C && cls != 0x1E {
        set_runs(w, p.id, false);
        return;
    }
    if cls == 0x1C {
        set_runs(w, c.unwrap(), false);
    }
    set_runs(w, p.id, true);
    crate::tile_controller::set_controller(w, bi, k, Some(p.id));
    if let Some(a) = w.obj_mut(p.id).data.actor_mut() {
        a.f_3e = crate::map_size::coord(x);
        a.f_3f = crate::map_size::coord(y);
    }
}

/// The business types of a kind-3 tile (vt `+0x12C`) that 0x439050 / 0x439260 report (a kind-7 soup kitchen too).
const REPORTED_TYPES: [u8; 9] = [0x1F, 0x43, 0x44, 0x4F, 0x66, 0x67, 0x6E, 0x8B, 0x8E];

/// `Report_business_bought` 0x439050 (ECX = the game report `0x7C0038`, list `+0x428`..): a kind-13 entry (`+0`
/// = 0, x, y, the byte `g`) when the tile at (x, y), or its kind-3/9 anchor, has a reported business type in
/// [`REPORTED_TYPES`] or is a kind-7 soup kitchen (`Charity_type` 0). Linked kind-3/9 parts forward the type lookup
/// to their anchor, but the entry keeps the original x/y. `Report_business_built` 0x439260 is its kind-14 twin (no
/// byte; called by build 0x4CD2E0).
fn report_business(w: &mut World, x: u16, y: u16, g: u8, kind13: bool) {
    use formats::save::report::{Entry, EntryData};
    let Some((bi, k)) = tile_idx(w, i32::from(x), i32::from(y)) else { return };
    let tile = &w.game.city.blocks[bi].tiles[k];
    let body = if (tile.kind == 3 || tile.kind == 9) && (0..5).contains(&tile.a) && (0..5).contains(&tile.b) {
        // A linked kind-3/9 tile forwards its business-type virtual to the anchor; the report still stores the part's
        // input coordinates (original 0x439050 reads and writes the same short pair).
        &w.game.city.blocks[bi].tiles[(tile.b * 5 + tile.a) as usize].body
    } else {
        &tile.body
    };
    let ok = match body {
        TileBody::Kind3 { k3, .. } => REPORTED_TYPES.contains(&k3.b_44),
        TileBody::Kind7 { v_44, .. } => v_44[0] == 0,
        _ => false,
    };
    if ok {
        let (x, y) = (crate::map_size::pos16(x), crate::map_size::pos16(y));
        let data = if kind13 { EntryData::Kind13 { d: x, e: y, b: g } } else { EntryData::Plain { d: x, e: y } };
        w.game.report.entries.push(Entry { kind: if kind13 { 13 } else { 14 }, v0: 0, data });
    }
}

/// Coordinates passed to `Report_business_bought` 0x439050: `Order_buy_finish` passes its raw route `+0x14` shorts,
/// even though it uses `Tile_anchor` coordinates for the preceding tile lookup. The original writer copies these
/// shorts directly to the kind-13 entry's `d/e` bytes (`FUN_00439050`).
fn buy_kind13_report_xy(pos: &formats::save::objects::Pos) -> (u16, u16) {
    (pos.x as u16, pos.y as u16)
}

/// Gang cash `+0x514` -= `price`, `+0x508` += `price` (the purchase).
fn pay(w: &mut World, gang: Option<ObjId>, price: u32) {
    let Some(i) = gang.and_then(|g| gang_slot(w, g)) else { return };
    let d = crate::week::gang_data_mut(w, i);
    d.cash = d.cash.wrapping_sub(price as _);
    d.f_508 = d.f_508.wrapping_add(price as _);
}

/// A gang tile list by kind (3 / 9 `+0x1DC` inline, 6 `+0x23C` 0x435260, 7 `+0x25C` 0x435560): append unique.
fn list_add(w: &mut World, gang: Option<ObjId>, kind: u8, xy: [u16; 2]) {
    let Some(i) = gang.and_then(|g| gang_slot(w, g)) else { return };
    let t = &mut w.gangs[i].tiles;
    let l = match kind {
        2 => &mut t.tiles_1fc,
        3 | 9 => &mut t.tiles_1dc,
        6 => &mut t.tiles_23c,
        7 => &mut t.tiles_25c,
        _ => return,
    };
    if !l.contains(&xy) {
        l.push(xy);
    }
}

/// The church's priest (kind-3 tile of type 0x8B): the first type-0x23 person of game list `+0x44` whose place
/// `+0xCC` / `+0xCE` is the tile; his hostility to gang `g` is halved (vt `+0x68(g, Actor_hostility(g) >> 1)`;
/// vt `+0x68` of type 0x23, vtable 0x781748, is `Actor_set_hostility` 0x5A2C50: run 49 a VtDump) and his fear
/// drops by 64 (`Actor_change_fear`).
fn church_priest(w: &mut World, x: u16, y: u16, g: u8) {
    let hit = w.lists.t23.iter().copied().find(|&q| match &w.obj(q).data {
        ObjData::T23(t) => t.pos.x == x as i16 && t.pos.y == y as i16,
        _ => false,
    });
    let Some(q) = hit else { return };
    if usize::from(g) >= w.gang_bytes() {
        return;
    }
    if let Some(a) = w.obj_mut(q).data.actor_mut() {
        let gi = usize::from(g);
        a.hostility[gi] >>= 1;
        a.fear[gi] = (i32::from(a.fear[gi]) - 64).clamp(0, 255) as u8;
    }
}

/// `Order_buy_finish` 0x4CC8F0 (order 6 in phase 0x10 with the gang's cash `+0x514` >= the price `+0x20`; ECX =
/// the person, arg = the route + 4). Returns 1 when `p` is dying or the tile at `Tile_anchor`(order `+0x14`) is
/// missing or not of kind 1..11; 0 when the tile has a controller gang (vt `+0x68` != 0xF). Else, by the tile:
/// - closed (vt `+0xDC`, bit 4 of `+0x28`): `Building_remove_destroyed` 0x557AF0 (3 draws;
///   [`crate::building_remove::remove_destroyed`]), vt `+0xD8(1)`, the price paid, controller of the new tile = the
///   gang (vt `+0xAC`);
/// - kind 3 / 9: the report entry 0x439050 (kind 13) uses the raw route `+0x14` coordinates (not the transformed
///   `Tile_anchor` lookup coordinates), the church's priest ([`church_priest`]), the price paid and
///   written to the report's order head `+0x4A` (`i16`; the write reaches the head the report copies, not the saved
///   route: the ticked loop's saved routes keep `-1` on both sides), the tile on gang list `+0x1DC`, controller = `p` (vt `+0xAC`), `p`'s
///   `+0x150` bit 0 and home `+0x3E/+0x3F` = the tile;
/// - kind 6: the price paid, list `+0x23C`, controller `p`, `+0x150`, home;
/// - kind 7: only a soup kitchen (`Charity_type` 0): as kind 6, list `+0x25C` last;
/// - other kinds: nothing. Then 1.
fn buy_result(w: &mut World, _stubs: &mut Stubs, p: &Person, o: &mut RouteHead) -> u32 {
    if p.body.life != 0 {
        return 1;
    }
    // Tile_anchor 0x5C4610 of the order's place (kinds 6 / 7 / 8: the door searches; run 35 I, they were the tile)
    let (ax, ay) = crate::gang_intel::tile_anchor_world(w, i32::from(o.pos_14.x), i32::from(o.pos_14.y));
    let Some((bi, k)) = tile_idx(w, ax, ay) else { return 1 };
    let Some(t) = tile_info(w, bi, k) else { return 1 };
    if !(1..0xC).contains(&t.kind) {
        return 1;
    }
    if crate::gang_ai_handlers7::controller_gang(w, t.ctrl.map_or(crate::world::Ref::Null, crate::world::Ref::To)) != 0xF {
        return 0;
    }
    let tile = &w.game.city.blocks[bi].tiles[k];
    let (x, y) = (tile.base.b_4, tile.base.b_5);
    let closed = building(&tile.body).is_some_and(|b| b.bits_28 & 0x10 != 0);
    let charity = match &tile.body {
        TileBody::Kind7 { v_44, .. } => v_44[0],
        _ => 0,
    };
    let church = matches!(&tile.body, TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } if k3.b_44 == 0x8B);
    let gang = link_obj(w, p.id, "+0x74");
    let price = o.f_20.0;
    let g = (p.body.f_84 & 0x1F) as u8;
    let take = |w: &mut World| {
        crate::tile_controller::set_controller(w, bi, k, Some(p.id));
        set_runs(w, p.id, true);
        if let Some(a) = w.obj_mut(p.id).data.actor_mut() {
            a.f_3e = crate::map_size::coord(x);
            a.f_3f = crate::map_size::coord(y);
        }
    };
    if closed {
        // Emulator (run12 case "closed"): 3 draws in the rebuild, the price paid, list +0x1DC and the person's home
        // unchanged; the new kind-1 tile has +0x28 = 0x11 (closed, gang 0) and the gang as controller.
        crate::building_remove::remove_destroyed(w, bi, k);
        if let TileBody::Kind1 { building } = &mut w.game.city.blocks[bi].tiles[k].body {
            building.bits_28 |= 0x10; // vt +0xD8(1)
        }
        pay(w, gang, price);
        crate::tile_controller::set_controller(w, bi, k, gang);
        return 1;
    }
    match t.kind {
        3 | 9 => {
            let (report_x, report_y) = buy_kind13_report_xy(&o.pos_14);
            report_business(w, report_x, report_y, g, true);
            if church {
                church_priest(w, x, y, g);
            }
            pay(w, gang, price);
            o.pos_4a.x = price as i16;
            list_add(w, gang, 3, crate::tile_controller::list_pos(w, bi, k));
            take(w);
        }
        6 => {
            // 0x4CCDD9: unlike kinds 3 / 9, this branch does not write the price into the order's `+0x4A`
            pay(w, gang, price);
            list_add(w, gang, 6, crate::tile_controller::list_pos(w, bi, k));
            take(w);
        }
        7 if charity == 0 => {
            pay(w, gang, price);
            take(w);
            list_add(w, gang, 7, crate::tile_controller::list_pos(w, bi, k));
        }
        _ => {}
    }
    1
}

/// 0x4C7DE0 keeps its default report result when `Order_build_finish` fails; only a nonzero finish result becomes 1.
fn build_order_report_result(build: u32, dflt: u32) -> u32 {
    if build == 0 {
        dflt
    } else {
        1
    }
}

/// `Order_build_finish` 0x4CD2E0 (order 9 phase 8; helper run13 "build"): a dying person (`+0x24` & 0x38000000)
/// → 1. `Building_construct` 0x556110 (`crate::building_construct`) at route `+0x14` with kind `+0x48`, type
/// `+0x49`; then always `Report_business_built` 0x439260 (kind-14 entry); construction failed → 0.
/// Kind 2: list `+0x1FC` append unique (0x434C60), controller = the person, `+0x150` bit 0, tile `+0x56` = route
/// `+0x4A` (4 bytes), `+0x5A` = route `+0x4E` (2 bytes: the sub-tile bytes `+4` / `+5` of the 6-byte Pos `+0x4A`), `+0x70` =
/// the price `+0x20`; vt `+0x18` (0x6ED000): first construction instalment (below); its rest and
/// `Illegal_business_week` 0x6EC580 (block land): counted stub.
/// No cash change here. Kinds 3 / 6 / 7 (lists `+0x1DC` / `+0x23C` / `+0x25C`, price into `+0x60` / `+0x6C` /
/// `+0x4C`): construction not ported, counted stub, result 1.
fn build_result(w: &mut World, stubs: &mut Stubs, p: &Person, o: &RouteHead) -> u32 {
    use crate::building_construct::{construct, Built};
    if p.body.life != 0 {
        return 1;
    }
    let (x, y) = (i32::from(o.pos_14.x), i32::from(o.pos_14.y));
    let r = construct(w, x, y, o.f_48, o.f_49);
    let size = w.map_size();
    report_business(w, size.wrap_pos(x), size.wrap_pos(y), 0, false);
    match r {
        Built::Failed => 0,
        Built::NotPorted => {
            stubs.hit("Order_build_finish 0x4CD2E0: Building_construct 0x556110 of kind 3 / 6 / 7 (not ported)");
            1
        }
        Built::Tile(bi, k) if w.game.city.blocks[bi].tiles[k].kind == 3 && w.game.city.blocks[bi].tiles[k].a != -1 => {
            // A linked part of a size-3 / 8 business (run15 "build", emulator s3f / s8a): list +0x1DC gets the part,
            // vt +0xAC forwards to the anchor (its controller = p), +0x150 bit 0, 0x628D60(price) on the part's own
            // `+0x60`, vt +0x18 = Tile_week_generic 0x527640 (no instalment; `+0x40` bit 5 is not saved), vt +0x10C
            // forwards to the anchor's LegalBusiness_week 0x626DC0.
            let (ax, ay) = (w.game.city.blocks[bi].tiles[k].a as usize, w.game.city.blocks[bi].tiles[k].b as usize);
            let ak = ay * 5 + ax;
            let gang = link_obj(w, p.id, "+0x74");
            list_add(w, gang, 3, [w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))]);
            crate::tile_controller::set_controller(w, bi, ak, Some(p.id));
            set_runs(w, p.id, true);
            if let TileBody::Kind3 { k3, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                k3.v_60 = o.f_20.0 as u32;
            }
            crate::week::business_week_tile(w, bi, ak);
            1
        }
        Built::Tile(bi, k) if w.game.city.blocks[bi].tiles[k].kind == 3 => {
            // Kind 3 (run14 "build", emulator l2): list +0x1DC, controller = p, +0x150 bit 0, 0x628D60(price)
            // `+0x60`, then vt +0x18 (TileKind3_week 0x6272B0: the first instalment) and vt +0x10C
            // (LegalBusiness_week 0x626DC0) with the block's land value.
            let gang = link_obj(w, p.id, "+0x74");
            list_add(w, gang, 3, [w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))]);
            crate::tile_controller::set_controller(w, bi, k, Some(p.id));
            set_runs(w, p.id, true);
            if let TileBody::Kind3 { k3, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                k3.v_60 = o.f_20.0 as u32;
            }
            let mut lw = crate::legal_week::LegalWeek::default();
            crate::legal_week::week_tile(w, bi, k, false, &mut lw);
            crate::week::business_week_tile(w, bi, k);
            1
        }
        Built::Tile(bi, k) if w.game.city.blocks[bi].tiles[k].kind == 6 => {
            // Kind 6 (run14 "build"): controller = p (the anchor), list +0x23C (0x435260), +0x150 bit 0, 0x52D710(price)
            // `+0x6C`, vt +0x18 (0x52D330). vt +0xAC of kind 6 (0x52CFA0) sets only the anchor (a part forwards to
            // it); the parts answer +0xA8 (0x52D030) with the anchor's controller (run 49 a).
            let gang = link_obj(w, p.id, "+0x74");
            crate::tile_controller::set_controller(w, bi, k, Some(p.id));
            let (bw, b5) = (w.game.city.blocks_w as usize, 5);
            let (ax, ay) = ((bi % bw) * b5 + k % 5, (bi / bw) * b5 + k / 5);
            list_add(w, gang, 6, [w.map_size().wrap_pos(ax as i32), w.map_size().wrap_pos(ay as i32)]);
            set_runs(w, p.id, true);
            if let TileBody::Kind6 { v_6c, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                *v_6c = o.f_20.0 as u32;
            }
            let mut lw = crate::legal_week::LegalWeek::default();
            crate::legal_week::week_tile(w, bi, k, false, &mut lw);
            1
        }
        Built::Tile(bi, k) if w.game.city.blocks[bi].tiles[k].kind == 7 => {
            // Kind 7 (run14 "build"): controller = p, +0x150 bit 0, list +0x25C (0x435560), 0x55F650(price) `+0x4C`,
            // vt +0x18 (TileKind7_week 0x55F270).
            let gang = link_obj(w, p.id, "+0x74");
            crate::tile_controller::set_controller(w, bi, k, Some(p.id));
            set_runs(w, p.id, true);
            list_add(w, gang, 7, [w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))]);
            if let TileBody::Kind7 { v_44, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                v_44[2] = o.f_20.0 as u32;
            }
            let mut lw = crate::legal_week::LegalWeek::default();
            crate::legal_week::week_tile(w, bi, k, false, &mut lw);
            1
        }
        // A size-3 type built on the block centre returns the old kind-1 tile (run16 "build"): 0x4CD2E0's default arm.
        Built::Tile(bi, k) if w.game.city.blocks[bi].tiles[k].kind == 1 => 1,
        Built::Tile(bi, k) => {
            let gang = link_obj(w, p.id, "+0x74");
            list_add(w, gang, 2, [w.map_size().wrap_pos(i32::from(x)), w.map_size().wrap_pos(i32::from(y))]);
            crate::tile_controller::set_controller(w, bi, k, Some(p.id));
            set_runs(w, p.id, true);
            if let TileBody::Kind2 { k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                k2.rec_56.a = o.pos_4a.x as u16;
                k2.rec_56.b = o.pos_4a.y as u16;
                // +0x5A (2 bytes) = route +0x4E: the Pos +0x4A's sub-tile bytes (emulator run14 il0p: 0x5566)
                k2.rec_56.c = o.pos_4a.f_4;
                k2.rec_56.d = o.pos_4a.f_5;
                k2.v_70 = o.f_20.0 as u32;
            }
            // vt +0x18 = the whole weekly 0x6ED000 (0x4CD2E0 case 2 calls it right after the controller is set, run
            // 49 a): the instalment `+0x70 / +0x35` into `+0x508` (state 4) or `+0x504` only with the works bit, the
            // first-week statistics, the end of the countdown, the sale, Kind2_suspicion_reset 0x6EC950 on the front
            // position +0x56 (no NULL test in the original: a position off the map crashes, see
            // run14_build_handover.md), the FBI racket event and the production ([`crate::kind2_week`]). Emulator
            // (run13 "il0d"): +0x35 2 -> 1, +0x70 1000 -> 500, gang cash -500 / +0x508 +500. Then
            // Illegal_business_week 0x6EC580 with the block's land value.
            let (mut lw, mut kw) = (crate::legal_week::LegalWeek::default(), crate::kind2_week::Kind2Week::default());
            crate::kind2_week::week_tile(w, bi, k, &mut lw, &mut kw);
            crate::week::business_week_tile(w, bi, k);
            1
        }
    }
}

/// The candidate test of order 0xF (gang `+0x27C`, the `any` list): with a target (`link`), the target is a
/// candidate; without, a candidate's class byte `+0xA` equals the order's `+0x24`.
/// A dead target is compared as himself, as the original's pointer compare. Run 51 g, a removed target cannot be met:
/// persons are removed only at the week end, and its fix-up first drops every route whose target `+0x1C` is not alive
/// (`Route_target_alive` 0x568E80 in `Civilian_week_fix_refs` 0x5DD6B0 for the current order, `RouteList_drop_dead`
/// 0x5698C0 for the queue `+0x88`; both EmuCall goldens, `crate::fix_refs_people`), so no order keeps such a link.
fn candidate_found(w: &World, me: ObjId, o: &RouteHead, target: Option<ObjId>) -> bool {
    let Some(g) = link_obj(w, me, "+0x74") else { return false };
    w.obj(g).child_list("any").iter().any(|&c| match target {
        Some(t) => c == t,
        None => class(w, c) == o.f_24,
    })
}

/// `Gang_order_result` 0x6DE6D0 for order 0x12 (extort) with the scan list: every listed person that is not a
/// gangster (0x1C) of another gang, whose home tile `+0x3E` / `+0x3F` is of kind 1..10 with the gang's "known"
/// nibble (vt `+0xA0`, tile `+0x40` bits 8..23; a linked kind-3 / 9 part: its anchor's) below 4: the nibble + 1.
fn gang_part_extort(w: &mut World, p: &Person, list: &[ObjId]) {
    let Some(g) = link_obj(w, p.id, "+0x74") else { return };
    let gi = crate::actions::gang_index(w, g);
    for &c in list {
        if class(w, c) == 0x1C && f84(w, c) & 0x1F != u32::from(gi) {
            continue;
        }
        let Some((x, y)) = w.obj(c).data.actor().map(|a| (a.f_3e, a.f_3f)) else { continue };
        let Some((bi, k)) = tile_idx(w, i32::from(x), i32::from(y)) else { continue };
        let t = &w.game.city.blocks[bi].tiles[k];
        if !(1..=10).contains(&t.kind) {
            continue;
        }
        // a linked part of a kind-3 / 9 business forwards vt +0xA0 / +0xA4 to its anchor (a, b in the block):
        // emulator, the part's own +0x40 unchanged; the part vtable 0x781260 +0xA0 0x6B7BF0 / +0xA4 0x6B7C10 call the
        // anchor +0x6C's slots, so the anchor gets the +1 (run 49 a)
        let k = if (t.kind == 3 || t.kind == 9) && (0..5).contains(&t.a) && (0..5).contains(&t.b) { (t.b * 5 + t.a) as usize } else { k };
        let n = super::order_business::known(w, bi, k, gi);
        if n < 4 {
            super::order_business::set_known(w, bi, k, gi, n + 1);
        }
    }
}

/// Run 35 M: `Gang_order_result` 0x6DE6D0 (ECX = the person's gang `+0x74`, its index `+0xF8`) for the order types
/// other than extort ([`gang_part_extort`]):
/// - 0x15 / 0x19 / 0x1B / 0x1C: the tile at the order's place `+0x14` of kind 1..10: result 0 / 3 / 4 →
///   `Tile_attack_counter_bump` 0x529000 on that tile (the gang's 2-bit counter in `+0x3C`, a direct call: a linked
///   part's own byte); result 1 → vt `+0xA4(gang, 0)`: the gang's "known" nibble 0 (a linked kind-3 / 9 part: its
///   anchor's, as [`gang_part_extort`]);
/// - 0x18 / 0x1A: result 0 / 3 / 4 and a target `+0x1C` alive of class 0x1A..0x1D / 0x1F → 0x462C60(gang) on him:
///   his 2-bit field of the gang in `+0xA8` goes 0 → 1, any other value → 3 (the rule of 0x529000).
/// `target`: the order's target (the caller's link). Run 51 g, emulator: `tests/run51g_gang_part.rs`, 12 EmuSteps
/// cases of 0x6DE6D0 on Week 25.011 (counter bump, known nibble cleared, results 1 / 2 without effect, the `+0xA8`
/// field 0 -> 1 and 1 / 2 -> 3 on classes 0x1A / 0x1C / 0x1F).
pub fn gang_part_tile_target(w: &mut World, o: &RouteHead, result: u32, p: &Person, target: Option<ObjId>) {
    let Some(g) = link_obj(w, p.id, "+0x74") else { return };
    let gi = crate::actions::gang_index(w, g);
    match o.f_10 {
        0x15 | 0x19 | 0x1B | 0x1C => {
            let Some((bi, k)) = tile_idx(w, i32::from(o.pos_14.x), i32::from(o.pos_14.y)) else { return };
            let t = &w.game.city.blocks[bi].tiles[k];
            if !(1..=10).contains(&t.kind) {
                return;
            }
            match result {
                0 | 3 | 4 => {
                    if let Some(b) = crate::buildings::building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
                        b.b_3c = super::building_attack::bump_counter(b.b_3c, gi);
                        crate::gang_bits::tile_attack_bump(w, bi, k, usize::from(gi));
                    }
                }
                1 => {
                    let k = if (t.kind == 3 || t.kind == 9) && (0..5).contains(&t.a) && (0..5).contains(&t.b) { (t.b * 5 + t.a) as usize } else { k };
                    super::order_business::set_known(w, bi, k, gi, 0);
                }
                _ => {}
            }
        }
        0x18 | 0x1A => {
            if !matches!(result, 0 | 3 | 4) {
                return;
            }
            let Some(t) = target else { return };
            let alive = w.obj(t).data.life_state().unwrap_or(1) == 0;
            if !alive || !matches!(class(w, t), 0x1A..=0x1D | 0x1F) {
                return;
            }
            if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(t).data) {
                h.f_a8 = super::building_attack::bump_counter(h.f_a8, gi);
                crate::gang_bits::hood_attack_bump(w, t, usize::from(gi));
            }
        }
        _ => {}
    }
}

/// The tile test of orders 0x19 / 0x1B / 0x1C: the order's tile `+0x14` (kind 1..10) in the wanted state → 1; else
/// the flag rule (flag 4 clear: `(+0xC >> 8) & 0x7C == 0xC`; set: `== 0x10`) → 1; no tile / other kind → 0.
fn tile_order_result(w: &World, o: &RouteHead, f: u32, want: impl Fn(u8) -> bool, dflt: u32) -> u32 {
    let Some(t) = tile_xy(w, i32::from(o.pos_14.x), i32::from(o.pos_14.y)) else { return 0 };
    if !(1..=10).contains(&t.kind) {
        return 0;
    }
    if want(t.state) {
        return 1;
    }
    let sub = (f >> 8) & 0x7C;
    let ok = if f & 4 == 0 { sub == 0xC } else { sub == 0x10 };
    if ok { 1 } else { dflt }
}

/// `Gangster_report_orders` 0x4C7DE0 on person `p` (a 0x1C, or a 0x1F through 0x49B700: the money then goes to
/// his own `+0x180`). Reads the order and queue from `p` / the World; writes the report entries, money, flags.
pub fn gangster_report_orders(w: &mut World, stubs: &mut Stubs, p: &Person) {
    let dying = p.body.life != 0;
    let dflt = if dying {
        4
    } else if p.body.f_84 & 0x80 == 0 {
        2
    } else {
        7
    };
    if let Some(mut o) = p.order.clone() {
        current_order(w, stubs, p, &mut o, dying, dflt);
    }
    // the queue `+0x88` (`OrderQueue_first` 0x5691E0 on `EDI + 0x88`, disassembly 0x4C8396; run 35 K: was the
    // gangster's list `+0x140`, which dropped the queued orders' reports of 0x17EC / 0x15BC / 0x13A2 on the second
    // played week of sadasd.01)
    let queued: Vec<RouteHead> =
        w.obj(p.id).data.hood_base().map_or_else(Vec::new, |h| h.routes.iter().map(|x| x.head.clone()).collect());
    for h in queued.iter().filter(|h| h.f_10 != 0x10) {
        report(w, stubs, h, dflt, p, None);
    }
}

fn current_order(w: &mut World, stubs: &mut Stubs, p: &Person, o: &mut RouteHead, dying: bool, dflt: u32) {
    if dying {
        report(w, stubs, o, 4, p, None);
        return;
    }
    let f = u32::from(order_flags(o));
    let sub = (f >> 8) & 0x7C;
    // Reprice the report copy before the cash check, so payment and receipt agree.
    o.f_20.0 = super::order_business::order_money(w, o) as u32;
    let target = w.obj(p.id).links.iter().any(|l| l.field == "route.+0x1C" && l.target.obj().is_some());
    let cash_ok = || {
        let g = link_obj(w, p.id, "+0x74").and_then(|g| gang_slot(w, g));
        g.is_some_and(|i| (o.f_20.0 as i32) <= crate::week::gang_data(w, i).cash as i32)
    };
    let r = match o.f_10 {
        0 | 0x1E => {
            if f & 0x8000 != 0 {
                return;
            }
            1
        }
        1 => {
            if f & 1 != 0 { 1 } else { dflt }
        }
        2 if sub == 8 => {
            take_over(w, p, o);
            1
        }
        6 if sub == 0x10 && cash_ok() => buy_result(w, stubs, p, o),
        7 => {
            report_collect(w, stubs, o, p);
            return;
        }
        9 if sub == 8 && cash_ok() => build_order_report_result(build_result(w, stubs, p, o), dflt),
        0xE | 0x17 => 1,
        0xF => {
            let t = w.obj(p.id).links.iter().find(|l| l.field == "route.+0x1C").and_then(|l| l.target.obj());
            if candidate_found(w, p.id, o, t) {
                // 0x4C8xxx: +0x9A += 50 of a living hood-class target with a gang, order flag bit 0 and phase 8
                // (the no-target branch tests the null target too: never)
                if let Some(t) = t {
                    let alive = w.obj(t).data.life_state().unwrap_or(0) == 0;
                    let has_gang = link_obj(w, t, "+0x74").is_some();
                    if alive && crate::election_shares::is_hood_class(class(w, t)) && f & 1 != 0 && sub == 8 && has_gang {
                        if let Some(h) = super::people::hood_base_mut(&mut w.obj_mut(t).data) {
                            h.wage_demanded = h.wage_demanded.wrapping_add(0x32);
                        }
                    }
                }
                1
            } else {
                dflt
            }
        }
        0x10 => return,
        0x12 => {
            report_extort(w, stubs, o, p);
            return;
        }
        0x13 if !target => {
            let mut s = scan_0x13(w, &o.grid_28, stubs);
            report(w, stubs, o, s.result(), p, Some(&mut s));
            return;
        }
        // with a target 0x4D2060 does nothing
        0x13 => {
            if sub == 0x10 { 1 } else { dflt }
        }
        0x19 => tile_order_result(w, o, f, |s| s == 3, dflt),
        0x1B => tile_order_result(w, o, f, |s| s != 0, dflt),
        0x1C => tile_order_result(w, o, f, |s| s == 2, dflt),
        _ => dflt,
    };
    report(w, stubs, o, r, p, None);
}

/// `Lieutenant_report_orders` 0x49B700 (0x1F vt `+0x160`): vt `+0x160` (0x4C7DE0) of every squad gangster
/// `+0x1C0`, then 0x4C7DE0 on the lieutenant himself, then the walk over his week plans `+0x258` ([`plan_report`]).
pub fn lieutenant_report_orders(w: &mut World, stubs: &mut Stubs, l: ObjId) {
    for c in w.obj(l).child_list("type1c").to_vec() {
        if w.is_removed(c) {
            continue;
        }
        if let Some(p) = Person::load(w, c) {
            gangster_report_orders(w, stubs, &p);
        }
    }
    if let Some(p) = Person::load(w, l) {
        gangster_report_orders(w, stubs, &p);
    }
    let n = match &w.obj(l).data {
        ObjData::T1F(t) => t.plans_b.len(),
        _ => 0,
    };
    for k in 0..n {
        let Some(lp) = Person::load(w, l) else { return };
        let plan = match &w.obj(l).data {
            ObjData::T1F(t) => match t.plans_b.get(k) {
                Some(p) => p.clone(),
                None => return,
            },
            _ => return,
        };
        let target = crate::plans::world::plan_link(w, l, "plans_b.head", k);
        plan_report(w, stubs, &lp, &plan, target);
    }
}

/// One plan of the walk in 0x49B700: flag 0x40 → result 8; not started (`+0x54` = 0) with a type → 4 when the
/// lieutenant's `+0x17A`, else 7 with `+0x280`, else 2 ([`World::lieutenant_week_flags`]); started but
/// `+0x50` = 0 → nothing; else by type (phase = `(flags >> 8) & 0x7C`): the finishing action (see
/// [`super::plan_finish`]: 12 are empty; stub left: build 0x4CD2E0; the hit effects of 0x4D7AD0 / 0x4D79E0 keep the
/// stubs of `order_business::hit_effects`) and the result 1 when the action ran, else 0. Types without a case report nothing.
fn plan_report(w: &mut World, stubs: &mut Stubs, lp: &Person, plan: &Plan, target: Option<ObjId>) {
    // the report's head copy: a buy-premises finish writes the price into `+0x4A` of the head it reports (see
    // `buy_result`), which must not reach the plan itself (its saved `pos_4a` stays -1 on both sides)
    let mut head = plan.head.clone();
    head.f_20.0 = super::order_business::order_money(w, &head) as u32;
    let o = &mut head;
    let f = u32::from(order_flags(o));
    let sub = (f >> 8) & 0x7C;
    let dying = lp.body.life != 0;
    let cash_ok = |w: &World| {
        let g = link_obj(w, lp.id, "+0x74").and_then(|g| gang_slot(w, g));
        g.is_some_and(|i| (o.f_20.0 as i32) <= crate::week::gang_data(w, i).cash as i32)
    };
    let r = if f & 0x40 != 0 {
        8
    } else if plan.f_54 == 0 {
        if o.f_10 == 0 {
            return;
        }
        // the lieutenant's unsaved week bytes (world/lt_flags.rs)
        if w.lt_flag(lp.id, World::LT_RESCHEDULE) {
            4
        } else if w.lt_flag(lp.id, World::LT_ARRESTED) {
            7
        } else {
            2
        }
    } else if plan.f_50 == 0 {
        return;
    } else {
        match o.f_10 {
            0 => {
                if f & 1 == 0 || f & 0x8000 != 0 {
                    return;
                }
                1 // 0x4CBCF0 is empty
            }
            1 => 1, // 0x4CC060 is empty
            2 => {
                if sub == 8 {
                    take_over(w, lp, o);
                    1
                } else {
                    0
                }
            }
            6 => {
                if sub == 0x10 && cash_ok(w) {
                    buy_result(w, stubs, lp, o)
                } else {
                    0
                }
            }
            7 => {
                if dying {
                    0
                } else {
                    report_collect(w, stubs, o, lp);
                    return;
                }
            }
            8 => {
                if sub == 0xC {
                    let g = link_obj(w, lp.id, "+0x74").and_then(|g| gang_slot(w, g));
                    if let Some(i) = g {
                        super::plan_finish::bribe_pay(w, i, o.f_20.0 as u32);
                    }
                    let me = (lp.body.f_84 & 0x1F) as u8;
                    super::plan_finish::bribe_attitudes(w, me, (o.pos_14.x, o.pos_14.y));
                    1
                } else {
                    0
                }
            }
            9 => {
                if sub == 8 && cash_ok(w) {
                    build_result(w, stubs, lp, o)
                } else {
                    0
                }
            }
            // 0x4CEB40, 0x4CED50, 0x4CF090, 0x4CEF60, 0x4D0B00: empty (plan_finish::EMPTY)
            0xC => u32::from(sub == 0x10),
            0xD | 0xE => 1,
            0xF => {
                if candidate_found(w, lp.id, o, target) {
                    super::plan_finish::raise_wage_demand(w, f, target);
                    1
                } else {
                    0
                }
            }
            0x10 => return,
            0x11 => u32::from(sub == 0x10),
            0x12 => {
                report_extort(w, stubs, o, lp);
                return;
            }
            0x13 => {
                if target.is_some() {
                    // 0x4D2060 does nothing with a target
                    u32::from(sub == 0x10)
                } else {
                    let mut s = scan_0x13(w, &o.grid_28, stubs);
                    report(w, stubs, o, s.result(), lp, Some(&mut s));
                    return;
                }
            }
            0x14 => {
                super::plan_finish::order14_finish(w, lp, f, target);
                u32::from(sub == 0x1C)
            }
            0x15 => {
                if sub == 0x10 && !dying {
                    raid_money(w, lp.id);
                    1
                } else {
                    0
                }
            }
            0x17 => u32::from(sub == 0x10), // 0x4D2940 is empty
            0x18 => {
                super::plan_finish::hit_finish(w, stubs, lp, o, target);
                u32::from(sub == 0x14)
            }
            // 0x4D3280 is empty
            0x19 => tile_order_result(w, o, f, |s| s == 3, 0),
            0x1A => {
                super::plan_finish::hit_finish(w, stubs, lp, o, target);
                u32::from(target.is_none_or(|t| w.is_removed(t) || w.obj(t).data.life_state().unwrap_or(0) != 0))
            }
            // 0x4D3AA0, 0x4D4450, 0x4CB780 are empty
            0x1B => tile_order_result(w, o, f, |s| s != 0, 0),
            0x1C => tile_order_result(w, o, f, |s| s == 2, 0),
            0x1F => u32::from(sub == 0xC),
            _ => return,
        }
    };
    report(w, stubs, o, r, lp, None);
}

#[cfg(test)]
mod tests {
    use super::{build_order_report_result, buy_kind13_report_xy, report_business};
    use formats::save::city::TileBody;
    use formats::save::objects::Pos;
    use formats::GameDir;

    /// A rival took the last protection account in our block. Buying that shop
    /// (0x4CC8F0) should put the block back on our map, even when the rival stays.
    #[test]
    fn buying_a_shop_recovers_the_lost_block() {
        use super::*;
        use crate::tile_controller::set_owner;
        use crate::week::{gang_data, territory_grid};

        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let start = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
        let (ours, rival) = (start.gangs[0].boss, start.gangs[1].boss);
        let lt = start.obj(ours).child_list("t1f_a")[0];

        // Find two independent open shops in a block neither gang holds.
        let (bi, k, other) = start.game.city.blocks.iter().enumerate().find_map(|(bi, b)| {
            if b.v_6a[0] != 0 || b.v_6a[1] != 0 {
                return None;
            }
            let mut shops = b.tiles.iter().enumerate().filter_map(|(k, t)| {
                let TileBody::Kind3 { building, .. } = &t.body else { return None };
                let keeper = tile_info(&start, bi, k)?.ctrl?;
                (t.a == -1 && building.bits_28 & 0x10 == 0 && class(&start, keeper) == 0x0F).then_some(k)
            });
            Some((bi, shops.next()?, shops.next()?))
        }).expect("a block with two shops");
        let xy = crate::tile_controller::list_pos(&start, bi, k);
        let holds = |w: &World, g| crate::plans::gbit(territory_grid(gang_data(w, g)), i32::from(xy[0] / 5), i32::from(xy[1] / 5));

        for shared in [false, true] {
            let mut w = start.clone();
            set_owner(&mut w, bi, k, Some(ours));
            assert!(holds(&w, 0));
            set_owner(&mut w, bi, k, Some(rival));
            assert!(!holds(&w, 0) && holds(&w, 1));
            if shared {
                set_owner(&mut w, bi, other, Some(rival));
            }

            let buyer = Person::load(&w, lt).unwrap();
            let mut order = crate::tick::people::new_order(&mut 0);
            order.f_10 = 6;
            order.f_20.0 = 100;
            (order.pos_14.x, order.pos_14.y) = (xy[0] as i16, xy[1] as i16);
            let cash = gang_data(&w, 0).cash;
            assert_eq!(buy_result(&mut w, &mut Stubs::default(), &buyer, &mut order), 1);
            assert_eq!(gang_data(&w, 0).cash, cash - 100);
            assert_eq!(tile_info(&w, bi, k).unwrap().ctrl, Some(lt));
            assert!(w.gangs[0].tiles.tiles_21c.contains(&xy));
            assert!(!w.gangs[1].tiles.tiles_21c.contains(&xy));
            assert!(holds(&w, 0));
            assert_eq!(holds(&w, 1), shared);
        }
    }

    /// `Order_buy_finish` 0x4CC8F0 writes the price into the reported order's `+0x4A` for a business of kind 3 / 9 only
    /// (0x4CCB60): the branches of a goods store or dock (0x4CCDD9) and of a soup kitchen (0x4CCE42) leave it alone.
    #[test]
    fn only_a_legal_business_puts_its_price_into_the_report() {
        use super::*;
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let bytes = dir.read("Scenarios/Scene1.dat").unwrap();
        for kind in [3, 6] {
            let mut w = World::from_save(formats::save::parse(&bytes).unwrap(), tables.clone());
            let (bw, p) = (w.game.city.blocks_w as usize, w.obj(w.gangs[0].boss).child_list("t1f_a")[0]);
            let p = Person::load(&w, p).unwrap();
            let mut o = crate::tick::people::new_order(&mut 0);
            o.f_10 = 6;
            o.f_20.0 = 1234;
            // an open business of the kind, with nobody running it
            let found = (0..w.game.city.blocks.len()).flat_map(|b| (0..25).map(move |k| (b, k))).any(|(b, k)| {
                if w.game.city.blocks[b].tiles.get(k).is_none_or(|t| t.kind != kind) {
                    return false;
                }
                let (x, y) = ((b % bw * 5 + k % 5) as i32, (b / bw * 5 + k / 5) as i32);
                let at = crate::gang_intel::tile_anchor_world(&w, x, y);
                let Some((ab, ak)) = tile_idx(&w, at.0, at.1) else { return false };
                crate::tile_controller::set_controller(&mut w, ab, ak, None);
                let Some(t) = tile_info(&w, ab, ak) else { return false };
                (o.pos_14.x, o.pos_14.y) = (x as i16, y as i16);
                if let TileBody::Kind3 { building, .. } | TileBody::Kind6 { building, .. } = &mut w.game.city.blocks[ab].tiles[ak].body {
                    building.bits_28 &= !0x10; // not closed
                }
                t.kind as i32 == kind as i32 && t.ctrl.is_none()
            });
            assert!(found, "a tile of kind {kind}");
            let (gang, before) = (link_obj(&w, p.id, "+0x74"), o.pos_4a.x);
            let cash = |w: &World| match gang.map(|g| &w.obj(g).data) {
                Some(ObjData::Gang(d)) => d.cash,
                _ => panic!("no gang"),
            };
            let had = cash(&w);
            assert_eq!(buy_result(&mut w, &mut Stubs::default(), &p, &mut o), 1);
            assert_eq!(cash(&w), had.wrapping_sub(1234), "kind {kind} is paid for");
            assert_eq!(o.pos_4a.x, if kind == 3 { 1234 } else { before }, "kind {kind}");
        }
    }

    fn world() -> Option<crate::world::World> {
        let dir = std::env::var_os("GANGSTERS_DIR")
            .or_else(|| std::env::var_os("OPENGOC_GAME_DIR"))
            .map(std::path::PathBuf::from)?;
        let game = GameDir::new(dir);
        let tables = formats::tables::Tables::load(&game).ok()?;
        let save = formats::save::parse(&std::fs::read(game.path("Saved Games/Week 11.011")).ok()?).ok()?;
        Some(crate::world::World::from_save(save, tables).after_game_load())
    }

    #[test]
    fn go6_unvisited_empty_shop_is_not_reported_as_paying_or_refusing() {
        use super::*;
        let Some(mut w) = world() else { return };
        let me = w.gangs[0].boss;
        let (bi, k, keeper) = (0..w.game.city.blocks.len()).find_map(|bi| {
            [6, 7, 8, 11, 12, 13, 16, 17, 18].into_iter().find_map(|k| {
                let tile = &w.game.city.blocks[bi].tiles[k];
                let c = tile_info(&w, bi, k)?.ctrl?;
                (tile.kind == 3 && tile.a == -1 && class(&w, c) == 0xF).then_some((bi, k, c))
            })
        }).unwrap();
        let bw = w.game.city.blocks_w as usize;
        let mut grid = crate::plans::galloc(bw as i32, w.game.city.blocks_h as i32);
        crate::plans::gset(&mut grid, (bi % bw) as i32, (bi / bw) as i32);
        for flags in [0, 8] {
            let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
            building.bits_28 |= 0x10;
            building.bits_38_b = flags;
            let mut stubs = Stubs::default();
            assert!(scan_block_grid(&mut w, me, &grid, &mut stubs, false).list.contains(&keeper));
            assert!(!scan_block_grid(&mut w, me, &grid, &mut stubs, true).list.contains(&keeper));
        }
    }

    /// Isolate the new source with an inert root. Stage a successful finish for each
    /// real planned order, not the intervening staffing, walk or combat.
    #[test]
    fn rival_donations_use_spare_money_and_stay_a_half_year_apart() {
        use super::*;
        use crate::gang_ai_turn::{goal_tree, store_goal_tree, tree_turn};
        use crate::week::{gang_data, gang_data_mut};
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped: rival donation test needs the scenario and door records");
            return;
        };
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let locations = formats::locations::parse_locations(&dir.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        let doors = locations.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect();
        let mut w = World::from_save(save, tables).with_assets(crate::world::GameAssets { doors, ..Default::default() }).after_game_load();
        let gi = 1;
        let lt = w.obj(w.gangs[gi].boss).child_list("t1f_a")[0];
        let p = Person::load(&w, lt).unwrap();
        let mut tree = goal_tree(&w, gi);
        tree.set_root(0);
        store_goal_tree(&mut w, gi, &tree);
        gang_data_mut(&mut w, gi).grid_b.data.fill(0xFF);
        for block in &mut w.game.city.blocks {
            block.b_68 = 64;
        }
        for (enabled, ai, cash, allowance, eligible) in [
            (false, true, 50_000, 50_000, false),
            (true, false, 50_000, 50_000, false),
            (true, true, 0, 0, false),
            (true, true, 49_999, 50_000, false),
            (true, true, 50_000, 49_999, false),
            (true, true, 50_000, 50_000, true),
        ] {
            w.city_rules.rival_donations = enabled;
            w.values.per_player[gi] = ai as u8;
            w.rng = crate::rng::GameRng::new(12345);
            let before = w.rng;
            let mut paid = Vec::new();
            for week in 0..52 * 20 {
                w.game.city.g_2594 = week;
                let g = gang_data_mut(&mut w, gi);
                g.cash = cash;
                g.allowance = allowance;
                let turn = tree_turn(&mut w, gi);
                if turn.orders.is_empty() {
                    assert_eq!(turn.ran, [0]);
                    assert_eq!(gang_data(&w, gi).allowance, allowance);
                    continue;
                }
                assert!(eligible);
                assert_eq!(week % 26, 7);
                assert_eq!(turn.ran, [0, 37]);
                assert_eq!(turn.orders.len(), 1);
                let order = &turn.orders[0];
                assert_eq!(order.kind, 8);
                let (x, y) = (order.pos.x, order.pos.y);
                let amount = crate::gang_ai_donate::place_donation(&w, x as u16, y as u16);
                assert_eq!(turn.h3.money, [(0, amount)]);
                assert_eq!(gang_data(&w, gi).allowance, allowance - amount as u32);
                let mut head = crate::tick::people::new_order(&mut 0);
                head.f_10 = order.kind;
                (head.pos_14.x, head.pos_14.y) = (x, y);
                head.f_20.0 = amount as u32;
                crate::tick::people::set_order_flags(&mut head, 0xC01);
                let plan = Plan { head, f_50: 1, f_54: 1, f_5c: 0, f_60: 0, f_64: 0, f_68: 7 };
                plan_report(&mut w, &mut Stubs::default(), &p, &plan, None);
                assert_eq!(gang_data(&w, gi).cash, cash - amount as u32);
                paid.push(week);
            }
            if eligible {
                eprintln!("staged payments in 20 years: {}", paid.len());
                assert!((10..=30).contains(&paid.len()));
                assert!(paid.windows(2).all(|pair| pair[1] - pair[0] >= 26));
            } else {
                assert!(paid.is_empty());
                assert_eq!(w.rng, before);
            }
        }
    }

    /// Order 8 at 0x49B700 -> 0x4CE3A0: the finish reads the place, not the recipient.
    #[test]
    fn donation_finish_uses_the_place_and_leaves_fear_alone() {
        use super::*;
        let Some(dir) = formats::test_game_dir() else { return };
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        for civic in [None, Some(11), Some(5)] {
            let mut w = World::from_save(save.clone(), tables.clone()).after_game_load();
            w.city_rules.civic_donations = civic.is_some();
            check_donation(&mut w, civic);
        }
    }

    fn check_donation(w: &mut super::World, civic: Option<u8>) {
        use super::*;
        let lt = w.obj(w.gangs[0].boss).child_list("t1f_a")[0];
        let p = Person::load(&w, lt).unwrap();
        let chief = w.lists.t21.unwrap();
        let gang = (p.body.f_84 & 0x1F) as usize;
        let mut head = crate::tick::people::new_order(&mut 0);
        head.f_10 = 8;
        let (bi, tile) = w.game.city.blocks.iter().enumerate().find_map(|(i, b)| {
            b.tiles.iter().find(|t| match &t.body {
                TileBody::Kind7 { v_44, .. } => civic.is_none() && v_44[0] == 1,
                TileBody::Kind8 { b_44, .. } => civic == Some(*b_44) && w.city_rules.accepts_civic_donation(t.kind, *b_44),
                _ => false,
            }).map(|t| (i, t))
        }).unwrap();
        let (x, y) = (tile.base.b_4, tile.base.b_5);
        (head.pos_14.x, head.pos_14.y) = (x as i16, y as i16);
        w.game.city.blocks[bi].b_68 = 100;
        head.f_20.0 = crate::gang_ai_donate::place_donation(w, x.into(), y.into()) as u32;
        let cash = crate::week::gang_data(&w, 0).cash;
        let actor = w.obj_mut(chief).data.actor_mut().unwrap();
        actor.hostility[gang] = 100;
        let fear = actor.fear;
        // 0x4CE3A0 walks every reporter group, not just its leader. This also applies to ordinary donations.
        let mut reporters = Vec::new();
        for &leader in &w.lists.t23 {
            reporters.push(leader);
            reporters.extend_from_slice(w.obj(leader).child_list("members"));
        }
        assert!(reporters.len() > w.lists.t23.len());
        for &m in &reporters {
            w.obj_mut(m).data.actor_mut().unwrap().hostility[gang] = 100;
        }
        let mut plan = Plan { head, f_50: 1, f_54: 1, f_5c: 0, f_60: 0, f_64: 0, f_68: 7 };
        for (flags, paid, h, reporter_h, land) in [(0x801, false, 100, 100, 100), (0xC01, true, 95, 90, 116)] {
            crate::tick::people::set_order_flags(&mut plan.head, flags);
            plan_report(w, &mut Stubs::default(), &p, &plan, None);
            let actor = w.obj(chief).data.actor().unwrap();
            assert_eq!((actor.hostility[gang], actor.fear), (h, fear));
            for &m in &reporters {
                assert_eq!(w.obj(m).data.actor().unwrap().hostility[gang], reporter_h);
            }
            assert_eq!(w.game.city.blocks[bi].b_68, land);
            assert_eq!(crate::week::gang_data(&w, 0).cash, if paid { cash.wrapping_sub(plan.head.f_20.0 as _) } else { cash });
        }
    }

    #[test]
    fn failed_build_keeps_default_current_order_result() {
        assert_eq!(build_order_report_result(0, 2), 2);
        assert_eq!(build_order_report_result(0, 4), 4);
        assert_eq!(build_order_report_result(1, 2), 1);
    }

    #[test]
    fn buy_kind13_report_uses_raw_order_position() {
        let pos = Pos { x: 43, y: 42, f_4: 0, f_5: 0 };
        assert_eq!(buy_kind13_report_xy(&pos), (43, 42));

        // The original passes signed route shorts to Map_tile_at; negative coordinates must not wrap into the map.
        let outside = Pos { x: -1, y: 42, f_4: 0, f_5: 0 };
        assert_eq!(buy_kind13_report_xy(&outside), (u16::MAX, 42));
    }

    #[test]
    fn kind13_part_lookup_uses_anchor_type_but_keeps_input_xy() {
        let Some(mut w) = world() else { return };
        let Some(mut anchor_body) = w.game.city.blocks.iter().flat_map(|b| &b.tiles).find_map(|t| {
            matches!(&t.body, TileBody::Kind3 { .. }).then(|| t.body.clone())
        }) else {
            return;
        };
        let TileBody::Kind3 { k3, .. } = &mut anchor_body else { unreachable!() };
        k3.b_44 = 0x1F;
        let mut part_body = anchor_body.clone();
        let TileBody::Kind3 { k3, .. } = &mut part_body else { unreachable!() };
        k3.b_44 = 0x80;

        // Synthetic linked tile: (1,0) is a part whose anchor is (0,0), in the same block.
        let block = &mut w.game.city.blocks[0];
        block.tiles[0].kind = 3;
        block.tiles[0].a = -1;
        block.tiles[0].b = -1;
        block.tiles[0].body = anchor_body;
        block.tiles[1].kind = 3;
        block.tiles[1].a = 0;
        block.tiles[1].b = 0;
        block.tiles[1].body = part_body;

        report_business(&mut w, 1, 0, 2, true);
        let entry = w.game.report.entries.last().expect("kind-13 entry for linked business part");
        assert_eq!(entry.kind, 13);
        assert_eq!(entry.data, formats::save::report::EntryData::Kind13 { d: 1, e: 0, b: 2 });
    }
}
