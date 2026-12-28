// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly update of the kind-6 and kind-7 building tiles (docs/systems/legal_business.md "Weekly update").
//!
//! `Block_clear_destroyed` 0x557A40 (`Week_end` step 15) calls the tile virtual `+0x18` of every anchor tile of the
//! map; for a kind-6 tile (class vtable 0x77F8B0) that is 0x52D330, for a kind-7 tile 0x55F270. With a hood (0x1C) or
//! gang (0x1E) as controller both
//! 1. drop a dead controller first (life state 2 / 3: virtual `+0xAC(0)` = `Tile_set_controller(null)`),
//! 2. set the land band of the tile (`+0x40` bits 2..5 = block land value >> 4; the band is not saved, so the
//!    profit simply uses the current land value, which is what the original reads),
//! 3. credit the profit (virtual `+0x108`: 0x52D6F0 `-cost[band][6]` / 0x55F540, see `sim::legal_business`, an
//!    `i16`) to the controlling gang's cash `+0x514`; kind 6 also adds it to the gang's legal income `+0x4F0` (kind
//!    7 credits only while no construction is running),
//! 4. run the construction: countdown `+0x35` != 0 pays `cost / countdown` from the cash (`+0x504`, `+0x508` while
//!    the state is 4) and counts down while the works bit (`+0x40` bit 1) is set; at 0 the state becomes 0 and the
//!    flag 0x100 (open) is set,
//! 5. flag word: 0x40 = NOT 0x100, bit 0x400 cleared.
//!
//! A tile whose controller is not a hood / gang (and kinds 1 / 10) takes the generic path 0x527640 ([`generic`]:
//! the owner message handling, the people-list cleanup 0x61FD20 [`cleanup`], the sale at the end, flag 0x200 ->
//! `Gang_sell_property` 0x6D8E60 [`crate::tile_sale`]); run 50 d: the former "not reproduced" note here was stale.
//! 0x558D00 sets the look `+0x12` of the building's tiles when a countdown starts ([`redraw_on`], no draws); 0x558EC0 at the end of a countdown re-rolls the look
//! of tiles in state 3 (game draws, [`redraw_building`]; run 35 L2 for the generic path).
//!
//! The anchor test (`Tile_anchor` 0x5C4610 -> 0x5C4950 / 0x5C4700, a search over the 3 x 3 neighbours with the door
//! check 0x60A510) is the caller's in the week ([`week_tile`] from `building_remove::week_tiles`, which interleaves
//! it with the removal); the stand-alone [`week`] (tests) takes the anchors by kind instead (kinds 3 / 9 with
//! `a == -1`, every tile of the other kinds).
//!
//! Original quirk of 0x55F540 (extra cost and shares read from record `[type]` instead of `[+0x9D0 + type]`):
//! reproduced; `fix_k7_record` reads both from the right record.

use crate::business_week::Controller;
use crate::legal_business::{band, profit_kind6, profit_kind7};
use crate::week::{ctrl_info, share};
use crate::world::{ObjData, ObjId, Ref, World};
use formats::save::city::{Building, TileBody};

/// What one run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegalWeek {
    pub kind6_credited: u32,
    pub kind7_credited: u32,
    /// Tiles whose construction countdown ran.
    pub construction: u32,
    /// Controllers dropped because they are dead.
    pub controllers_dropped: u32,
    /// Tiles that took the generic path 0x527640 (controller that is not a hood / gang, no controller, kinds 1 / 8 / 10).
    pub generic: u32,
    /// Fear messages `-5` sent to a civilian controller (`Actor_change_fear(owner gang, -5)`).
    pub owner_messages: u32,
    /// Kind-1 / 8 / 10 tiles whose gang controller (type 0x1E) was credited the profit.
    pub kind1_credited: u32,
    /// Shut-down buildings (state 3: controller dropped, flag 0x80).
    pub shutdowns: u32,
    /// Hostility changes of a civilian controller towards the owner gang (kind 3, block byte `+0x79 + g`).
    pub attitude_changes: u32,
    /// Tiles with flag 0x200 (for sale) whose `Gang_sell_property` 0x6D8E60 call sold nothing (controller check).
    pub sales_pending: u32,
    /// Tiles sold by `Gang_sell_property` (`sim::tile_sale`) and the money credited.
    pub sales: u32,
    pub sale_income: i64,
    /// Entities / bodies taken off building tiles by the people cleanup 0x61FD20.
    pub cleanup_removed: u32,
    /// Kind-8 tiles whose `+0x44 == 4` branch of 0x6FD880 ended the countdown (no generic path).
    pub kind8_ended: u32,
}

/// Index in `GangSlot::stats` of ledger offset `off` (ledger = game `+0x84A4 + 0x8C * g`, stats from `+0x20`).
pub(crate) const fn ledger(off: usize) -> usize {
    (off - 0x20) / 4
}

/// `+0x40` bit 0 in the save byte `bits_40_lo` (see `map.rs` for the packing).
pub(crate) const BIT0: u8 = 1 << 7;
/// `+0x40` bit 1 (the works switch) in `bits_40_lo`.
pub(crate) const BIT1: u8 = 1 << 6;

pub(crate) fn building_mut(b: &mut TileBody) -> Option<&mut Building> {
    match b {
        // kinds 2 / 4 have a `Building` too (the illegal-business tile): the generic path 0x527640 runs on them for a
        // controller that is neither a hood (0x1C) nor a gang (0x1E) (`Kind2_week` 0x6ED000 step 2) and its countdown
        // `+0x35` is one of its writes (ticked loop, week 5: a kind-2 tile built during the week ended the turn at
        // `+0x35` 2 instead of the original's 1). Without them here the path returned before its first use.
        TileBody::Kind2 { building, .. }
        | TileBody::Kind4 { building, .. }
        | TileBody::Kind1 { building }
        | TileBody::Kind3 { building, .. }
        | TileBody::Kind5 { building, .. }
        | TileBody::Kind9 { building, .. }
        | TileBody::Kind6 { building, .. }
        | TileBody::Kind7 { building, .. }
        | TileBody::Kind8 { building, .. }
        | TileBody::Kind10 { building } => Some(building),
        _ => None,
    }
}

fn add(v: &mut u32, d: i32) {
    *v = (*v as i32).wrapping_add(d) as u32;
}

/// The weekly `+0x18` of every kind-1 / 3 / 5..10 anchor alone (blocks in order, each block's tiles in pointer-slot
/// order, column by column, as `Block_tiles_week` 0x557A40; run 34 AA: it walked the file order, row by row). The
/// week itself runs [`crate::building_remove::week_tiles`], which interleaves the removals.
pub fn week(w: &mut World, fix_k7_record: bool) -> LegalWeek {
    let mut out = LegalWeek::default();
    for bi in 0..w.game.city.blocks.len() {
        for slot in 0..w.game.city.blocks[bi].tiles.len() {
            let k = crate::block_lots::tile_of(slot);
            let t = &w.game.city.blocks[bi].tiles[k];
            let kind = t.kind;
            // Kinds 3 / 9 with `a != -1` are linked parts (class 0x6B7540, not anchors). Kinds 5 (vtable 0x77E140) and 9
            // (0x77FF68) share kind 3's slot +0x18 0x6272B0; kind 8 (0x781A10) has 0x6FD880, kinds 1 / 10 0x527640.
            if matches!(kind, 1 | 5 | 6 | 7 | 8 | 10) || (matches!(kind, 3 | 9) && t.a == -1) {
                tile(w, bi, k, kind, fix_k7_record, false, &mut out);
            }
        }
    }
    out
}

/// [`week`] for the one tile `k` of block `bi` (the caller has done the `Tile_anchor` test): the per-tile `+0x18`
/// that `Block_tiles_week` 0x557A40 interleaves with the removal ([`crate::building_remove::week_tiles`]).
pub fn week_tile(w: &mut World, bi: usize, k: usize, fix_k7_record: bool, out: &mut LegalWeek) {
    let t = &w.game.city.blocks[bi].tiles[k];
    let kind = t.kind;
    if matches!(kind, 1 | 5 | 6 | 7 | 8 | 10) || (matches!(kind, 3 | 9) && t.a == -1) {
        tile(w, bi, k, kind, fix_k7_record, true, out);
    } else if matches!(kind, 3 | 9) {
        part_generic(w, bi, k, out);
    }
}

/// Slot `+0x18` of a linked kind-3 / 9 part (vtable 0x781260: 0x6B7B40 = `Tile_week_generic` 0x527640 on the part
/// itself). `Block_tiles_week` reaches it only after a GX5 build (its `Tile_anchor` test on the part's own bytes
/// passes, docs/BUGS.md; run 35 I emulator `gx5_bw`). 0x527640 reads the part's own countdown `+0x35`, `+0x38` / `+0x40`
/// bits and people list, and every virtual it calls (`+0x20`, `+0x88` / `+0x8C`, `+0xA8` / `+0xAC`, `+0xB0`, `+0xC8` /
/// `+0xCC`, `+0xF0`, `+0x108`) the part forwards to its anchor `+0x6C` (the block's slot (`a`, `b`)):
/// 1. the people cleanup 0x61FD20 of the part (its own list against its own bytes),
/// 2. the anchor's controller: dead -> the anchor's `Tile_set_controller(0)`; else the owner message (the
///    anchor's owner and flags), as [`generic`] (a kind-3 anchor's profit `+0x108` is not credited: no gang
///    controller of type 0x1E holds a kind-3 tile),
/// 3. the anchor's state 3: the anchor's controller dropped and its flag 0x80 set,
/// 4. the part's own countdown `+0x35` (state 0 at the end goes to the anchor, `+0xCC(0)`),
/// 5. the anchor's flag word (0x40 = NOT 0x100, 0x400 cleared); flag 0x200 with a hood controller:
///    `Gang_sell_property` 0x6D8E60 on the part: the anchor's check / kind / controller / sale (forwarded), but the
///    gang list removals look for the part itself, so the anchor stays in the lists ([`sell_part`], run 49 d2).
fn part_generic(w: &mut World, bi: usize, k: usize, out: &mut LegalWeek) {
    let Some((ab, ak)) = crate::tick::building_attack::part_anchor(w, bi, k).filter(|&a| a != (bi, k)) else { return };
    out.generic += 1;
    cleanup(w, bi, k, out);
    let (mut c, mut o) = link(w, ab, ak);
    if let Some(id) = c.obj() {
        if dead(w, id) {
            crate::tile_controller::set_controller(w, ab, ak, None);
            out.controllers_dropped += 1;
            (c, o) = link(w, ab, ak);
        }
    }
    let Some(flags) = building_mut(&mut w.game.city.blocks[ab].tiles[ak].body).map(|b| b.bits_38_b) else { return };
    if let Some(cid) = c.obj() {
        let ty = type_of(w, cid);
        if let Some(oid) = o.obj() {
            if !(0x1A..=0x1F).contains(&ty) && flags & 1 == 0 && flags & 8 == 0 {
                let g = crate::actions::gang_index(w, oid);
                bump(w, cid, g, -5, true);
                out.owner_messages += 1;
            }
        }
    }
    let state = building_mut(&mut w.game.city.blocks[ab].tiles[ak].body).map_or(0, |b| b.bits_38_a & 7);
    if state == 3 {
        crate::tile_controller::set_controller(w, ab, ak, None);
        if let Some(b) = building_mut(&mut w.game.city.blocks[ab].tiles[ak].body) {
            b.bits_38_b |= 0x80;
        }
        out.shutdowns += 1;
    }
    let mut state0 = false;
    // 0x558D00 when the countdown runs and bit 0 is still clear (run 35 L3)
    if building_mut(&mut w.game.city.blocks[bi].tiles[k].body).is_some_and(|b| b.b_35 != 0 && b.bits_40_lo & BIT0 == 0) {
        redraw_on(w, bi, k);
    }
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        if b.b_35 != 0 {
            b.bits_40_lo |= BIT0;
            b.b_35 -= 1;
            if b.b_35 == 0 {
                b.bits_40_lo &= !BIT0;
                b.bits_38_c = 0;
                state0 = true;
            }
        }
    }
    if state0 {
        // 0x558EC0 on the part before the anchor's state goes to 0 (as [`generic`], run 35 L2)
        redraw(w, bi, k);
    }
    if let Some(b) = building_mut(&mut w.game.city.blocks[ab].tiles[ak].body) {
        if state0 {
            b.bits_38_a = 0;
        }
        b.bits_38_b = if b.bits_38_b & 0x100 == 0 { b.bits_38_b | 0x40 } else { b.bits_38_b & !0x40 } & !0x400;
    }
    let (c, _) = link(w, ab, ak);
    let flag200 = building_mut(&mut w.game.city.blocks[ab].tiles[ak].body).is_some_and(|b| b.bits_38_b & 0x200 != 0);
    if let Some(cid) = c.obj().filter(|&id| flag200 && type_of(w, id) == 0x1C) {
        match w.obj(cid).link("+0x74").and_then(|r| r.obj()) {
            Some(seller) => sell_part(w, ab, ak, (bi, k), seller, out),
            None => out.sales_pending += 1,
        }
    }
}

/// The land value `+0x68` of the block of the tile's own bytes `+4` / `+5` (`(+5 / 5) * w + +4 / 5`), which
/// 0x527640 / 0x52D330 / 0x55F270 write into the band bits of `+0x40` and the profits (`+0x108`) read. The tile's
/// own block except after a GX5 build (docs/BUGS.md; run 35 I emulator `gx5_rm`: the new kind-1 tiles of the GX5
/// building pay the land cost of block (5, 5), not (5, 6)). Bytes off the map: the tile's own block (not reachable:
/// the bytes are always a map position, from the save, `Tile_base_copy` 0x61FF10 of another tile or the build's
/// own position; run 49 d2).
pub(crate) fn bytes_land(w: &World, bi: usize, k: usize) -> u8 {
    let b = &w.game.city.blocks[bi].tiles[k].base;
    let c = &w.game.city;
    let (bx, by) = (usize::from(b.b_4 / 5), usize::from(b.b_5 / 5));
    let j = if bx < c.blocks_w as usize && by < c.blocks_h as usize { by * c.blocks_w as usize + bx } else { bi };
    c.blocks.get(j).map_or(c.blocks[bi].b_68, |b| b.b_68)
}

fn link(w: &World, bi: usize, k: usize) -> (Ref, Ref) {
    w.tile_links.find(bi, k).map_or((Ref::Null, Ref::Null), |t| (t.f_2c, t.f_30))
}

pub(crate) fn dead(w: &World, id: ObjId) -> bool {
    matches!(w.obj(id).data.life_state(), Some(2 | 3))
}

/// `anchored`: the caller did the anchor test (`Block_tiles_week` 0x557A40); then the uncontrolled kind-6 / 7 / 8 / 10
/// anchors run the generic path too (0x52D330 / 0x55F270 without a 0x1C / 0x1E controller, 0x6FD880 and slot `+0x18`
/// of kind 10 call 0x527640 unconditionally; run 30 C: the emulator's people cleanup of the uncontrolled police
/// stations / court house, `tests/run30_tile_lists.rs`; kinds 6 / 7 run 49 d from the disassembly).
#[allow(clippy::too_many_arguments)]
fn tile(w: &mut World, bi: usize, k: usize, kind: u8, fix_k7_record: bool, anchored: bool, out: &mut LegalWeek) {
    let (mut c, mut o) = link(w, bi, k);
    // Dead controller: virtual +0xAC(0).
    if let Some(id) = c.obj() {
        if dead(w, id) {
            crate::tile_controller::set_controller(w, bi, k, None);
            out.controllers_dropped += 1;
            (c, o) = link(w, bi, k);
        }
    }
    let ci = ctrl_info(w, c);
    let gangs = w.gang_bytes();
    // Kind 8 (0x6FD880): byte +0x44 == 4 with a countdown: the look is re-rolled (0x726670 with the state), the
    // countdown set to 0, and nothing else runs this week.
    if kind == 8 && kind8_end(w, bi, k) {
        out.kind8_ended += 1;
        return;
    }
    let kind = if matches!(kind, 5 | 9) { 3 } else { kind };
    // Kind 6 (0x52D330), kind 7 (0x55F270) and kind 3 (0x6272B0) have a hood / gang branch of their own; everything else
    // takes the generic path 0x527640.
    let special = matches!(kind, 3 | 6 | 7) && matches!(ci.ctrl, Controller::Hood { .. } | Controller::Gang);
    let (Some(gi), true) = (ci.gang, special) else {
        // Uncontrolled tiles: kind-6 / 7 / 8 / 10 anchors call 0x527640 unconditionally (0x52D330 / 0x55F270 when the
        // controller is no 0x1E / 0x1C, 0x6FD880, kind 10's slot +0x18); `Block_tiles_week` 0x557A40 runs slot +0x18
        // only on its own anchors (`Tile_anchor` 0x5C4610), which `anchored` says (the in-play path
        // `building_remove::week_tiles`). The test-only [`week`] has no anchor test and keeps "has a controller" there.
        if ci.obj.is_some() || matches!(kind, 1 | 3) || (anchored && matches!(kind, 6 | 7 | 8 | 10)) {
            generic(w, bi, k, kind, ci.obj, o, ci.gang, out);
        }
        return;
    };
    // the band (0x5294A0 in 0x52D330 / 0x55F270; kind 3's own slot 0x6272B0 is not in the all-dump, its window
    // reads the saved profit), then 0x61FD20
    let land = bytes_land(w, bi, k);
    if matches!(kind, 6 | 7) {
        if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            crate::legal_business::set_band(b, land);
        }
    }
    cleanup(w, bi, k, out);
    let gang = w.gangs[gi].boss;
    let bnd = band(land);
    let has_owner = o.obj().is_some();
    let (state, countdown) = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { building, .. }
        | TileBody::Kind5 { building, .. }
        | TileBody::Kind9 { building, .. }
        | TileBody::Kind6 { building, .. }
        | TileBody::Kind7 { building, .. } => (building.bits_38_a, building.b_35),
        _ => return,
    };
    // Profit (virtual +0x108), an i16 in the original.
    let profit: i16 = if kind == 3 {
        0
    } else if kind == 6 {
        profit_kind6(&w.game.economy.running_costs, bnd)
    } else {
        let TileBody::Kind7 { v_44, .. } = &w.game.city.blocks[bi].tiles[k].body else { return };
        let ty = v_44[0] as usize;
        let e = &w.game.economy;
        let base_rec = e.businesses.get(e.group_first[5] as usize + ty);
        let own_rec = if fix_k7_record { base_rec } else { e.businesses.get(ty) };
        match base_rec {
            Some(r) => {
                let extra = own_rec.map_or(0, |q| q.b_3c[6]);
                let sh = own_rec.map_or(0, |q| share(q, ci.share_index, gangs));
                profit_kind7(ci.ctrl, has_owner, &e.running_costs, bnd, r.b_3c[9], extra, state, sh, &e.market_share) as i16
            }
            None => 0,
        }
    };
    let p = i32::from(profit);
    if kind == 6 || (kind == 7 && countdown == 0) {
        if let ObjData::Gang(g) = &mut w.obj_mut(gang).data {
            add(&mut g.cash, p);
            if kind == 6 {
                add(&mut g.legal_income, p);
            }
        }
        if kind == 6 {
            out.kind6_credited += 1;
        } else {
            out.kind7_credited += 1;
        }
    }
    if countdown != 0 {
        construction(w, bi, k, gi, gang, out);
    }
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        // flag word: 0x40 = NOT 0x100, then 0x400 cleared.
        b.bits_38_b = if b.bits_38_b & 0x100 == 0 { b.bits_38_b | 0x40 } else { b.bits_38_b & !0x40 } & !0x400;
    }
    // Flag 0x200 (for sale) and a controller: `Gang_sell_property(seller, tile)`, seller = the gang controller itself,
    // else the hood's `+0x74` (both = the gang `gang` here).
    if building_mut(&mut w.game.city.blocks[bi].tiles[k].body).is_some_and(|b| b.bits_38_b & 0x200 != 0) {
        sell(w, bi, k, gang, out);
    }
    if kind == 3 {
        attitude(w, bi, k, out);
    }
}

/// The construction part of 0x52D330 / 0x55F270 for a tile whose countdown `+0x35` is not 0.
fn construction(w: &mut World, bi: usize, k: usize, gi: usize, gang: ObjId, out: &mut LegalWeek) {
    out.construction += 1;
    // First week (bit 0 not set yet): 0x558D00 redraws; kind 6 moves its three counters (+0x64 / +0x66 / +0x68)
    // into the gang's statistics (ledger +0x4C / +0x50 / +0x54).
    let mut moved = [0u32; 3];
    if building_mut(&mut w.game.city.blocks[bi].tiles[k].body).is_some_and(|b| b.bits_40_lo & BIT0 == 0) {
        redraw_on(w, bi, k);
    }
    match &mut w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind6 { building, w_64, .. }
        | TileBody::Kind3 { building, k3: formats::save::city::Kind3 { w_64, .. } }
        | TileBody::Kind5 { building, k3: formats::save::city::Kind3 { w_64, .. }, .. }
        | TileBody::Kind9 { building, k3: formats::save::city::Kind3 { w_64, .. }, .. } => {
            if building.bits_40_lo & BIT0 == 0 {
                building.bits_40_lo |= BIT0;
                for (m, v) in moved.iter_mut().zip(w_64.iter_mut()) {
                    *m = u32::from(*v);
                    *v = 0;
                }
            }
        }
        TileBody::Kind7 { building, .. } => building.bits_40_lo |= BIT0,
        _ => {}
    }
    for (i, m) in moved.iter().enumerate() {
        if *m != 0 {
            if let Some(s) = w.gangs[gi].stats.get_mut(ledger(0x4C + 4 * i)) {
                *s = s.wrapping_add(*m);
            }
        }
    }
    // Pay one instalment while the works bit is set.
    let (works, cd, state, cost) = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind6 { building, v_6c, .. } => (building.bits_40_lo & BIT1 != 0, building.b_35, building.bits_38_a, *v_6c as i32),
        TileBody::Kind3 { building, k3 } | TileBody::Kind5 { building, k3, .. } | TileBody::Kind9 { building, k3, .. } => {
            (building.bits_40_lo & BIT1 != 0, building.b_35, building.bits_38_a, k3.v_60 as i32)
        }
        TileBody::Kind7 { building, v_44, .. } => (building.bits_40_lo & BIT1 != 0, building.b_35, building.bits_38_a, v_44[2] as i32),
        _ => return,
    };
    let mut cd_new = cd;
    if works {
        let part = cost / i32::from(cd);
        if let ObjData::Gang(g) = &mut w.obj_mut(gang).data {
            if state & 7 == 4 {
                add(&mut g.f_508, part);
            } else {
                add(&mut g.f_504, part);
            }
            add(&mut g.cash, -part);
        }
        cd_new = cd - 1;
        match &mut w.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind6 { building, v_6c, .. } => {
                *v_6c = (cost - part) as u32;
                building.b_35 = cd_new;
            }
            TileBody::Kind3 { building, k3 } | TileBody::Kind5 { building, k3, .. } | TileBody::Kind9 { building, k3, .. } => {
                k3.v_60 = (cost - part) as u32;
                building.b_35 = cd_new;
            }
            TileBody::Kind7 { building, v_44, .. } => {
                v_44[2] = (cost - part) as u32;
                building.b_35 = cd_new;
            }
            _ => {}
        }
    }
    if cd_new == 0 {
        // 0x558EC0 (redraw), bit 0 cleared, state 0, +0x38 bit 14 cleared, flag 0x100 set.
        redraw(w, bi, k);
        if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            b.bits_40_lo &= !BIT0;
            b.bits_38_a = 0;
            b.bits_38_c = 0;
            b.bits_38_b |= 0x100;
        }
    }
}

/// `Block_redraw_building` 0x558EC0(block, tile) at the end of a construction: every tile of the block that belongs
/// to the same building as tile `k` gets 0x726670(its state) on its look: look `+0x12` = 0, and for state 3 a new
/// look of the same record and piece count ([`reroll`]). Same building: the tile itself; kinds 3 / 9 of the same
/// kind, type (vt `+0x12C`) and anchor (vt `+0x11C`); kinds 6 / 8 any tile of the same kind; kind 7 (when the tile is
/// kind 7) a kind-7 tile whose own `+0x44` (0x55EBD0, ECX = the scanned tile: `mov ebp,[ecx]` ... `mov ecx,ebp` at
/// 0x558FC9, run16 "build") is 1 or 2 (0 marks only tile `k` itself). Emulator run14 c0: `+0x12` 1 -> 0.
pub fn redraw_building(w: &mut World, bi: usize, k: usize) {
    redraw(w, bi, k)
}

/// The body of [`redraw_building`]. Decompile 0x558EC0 (helper run17 "build"): the switch is on the scanned tile's
/// kind (vt `+0x20`); a linked kind-3 / 9 part (class 0x781260, `a != -1`) forwards `+0x20` (kind), `+0x12C` (type)
/// and `+0xC8` (state) to its anchor `+0x6C` (0x6B79A0 / 0x6B7600 / 0x6B7940), `+0x11C` answers the anchor (0x6B7A20;
/// anchors 0x626DB0 answer 0). Cases: kinds 1 / 2 only the tile itself; 3 / 9 itself or same kind, type and anchor;
/// 6 / 8 same kind; 7 (tile `k` kind 7) `+0x44` 0 itself, 1..2 any; **every other kind (0, 4, 5, 10, 12, 13) is never
/// marked, not even tile `k`**. Kind 5 (class 0x77E140, no part class) keeps its own `+0xC8` (0x5268B0) and is never
/// redrawn here.
fn redraw(w: &mut World, bi: usize, k: usize) {
    for i in building_tiles(w, bi, k) {
        // the state vt +0xC8: a kind-3 / 9 part forwards to its anchor (emulator run16 "build2": a kind-3 part in
        // state 3 under a state-0 anchor 0 draws, a state-3 anchor re-rolls itself and both parts; run17 "build":
        // the same for kind 9); others their own `+0x38` bits 0..2
        if state_of(w, bi, i) == Some(3) {
            reroll(w, bi, i);
        }
        w.game.city.blocks[bi].tiles[i].base.path_12 = 0;
    }
}

/// `Tile_building_redraw_on` 0x558D00(block, tile), when a countdown `+0x35` starts (bit 0 of `+0x40` still clear):
/// the same tiles as [`redraw`] (the same switch, decompile run 35 L3) each get vt `+0x1C`(shut) (drawing only) and
/// 0x7265D0(shut) on their look, shut = state (vt `+0xC8`) 3: look `+0x12` = 1, or when shut one bit per look piece
/// (`+0x12 |= 1 << i`, i < the piece count). No game draws.
pub(crate) fn redraw_on(w: &mut World, bi: usize, k: usize) {
    for i in building_tiles(w, bi, k) {
        let shut = state_of(w, bi, i) == Some(3);
        let base = &mut w.game.city.blocks[bi].tiles[i].base;
        base.path_12 = if shut { (0..base.path_words.len()).fold(0u8, |m, j| m | (1u32 << (j & 0x1F)) as u8) } else { 1 };
    }
}

/// The state (`+0x38` bits 0..2) a tile's vt `+0xC8` answers: a linked kind-3 / 9 part forwards to its anchor.
fn state_of(w: &World, bi: usize, i: usize) -> Option<u8> {
    let t = &w.game.city.blocks[bi].tiles[i];
    let s = if matches!(t.kind, 3 | 9) && t.a != -1 { (t.b as usize) * 5 + t.a as usize } else { i };
    let mut body = w.game.city.blocks[bi].tiles.get(s)?.body.clone();
    building_mut(&mut body).map(|b| b.bits_38_a)
}

/// The tiles of block `bi` that 0x558EC0 / 0x558D00 count as the building of tile `k` (column order).
fn building_tiles(w: &World, bi: usize, k: usize) -> Vec<usize> {
    use formats::save::city::Tile;
    let blk = &w.game.city.blocks[bi];
    let ty3 = |t: &Tile| match &t.body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => Some(k3.b_44),
        _ => None,
    };
    // a linked kind-3 / 9 part (class 0x781260) names its anchor in a / b
    let is_part = |t: &Tile| matches!(t.kind, 3 | 9) && t.a != -1;
    let anchor = |i: usize, t: &Tile| if is_part(t) { (t.a as usize, t.b as usize) } else { (i % 5, i / 5) };
    let src = |i: usize, t: &Tile| if is_part(t) { (t.b as usize) * 5 + t.a as usize } else { i };
    let kind_of = |i: usize, t: &Tile| blk.tiles.get(src(i, t)).map_or(t.kind, |a| a.kind);
    let type_of_building = |i: usize, t: &Tile| blk.tiles.get(src(i, t)).and_then(ty3);
    let me = &blk.tiles[k];
    let (mk, mty, ma) = (kind_of(k, me), type_of_building(k, me), anchor(k, me));
    // columns outer (the game's tile slots are x * 5 + y; emulator run16 "build2" n1: the draw order)
    (0..25)
        .map(|j| (j % 5) * 5 + j / 5)
        .filter(|&i| {
            let t = &blk.tiles[i];
            match kind_of(i, t) {
                1 | 2 => i == k,
                tk @ (3 | 9) => i == k || (tk == mk && type_of_building(i, t) == mty && anchor(i, t) == ma),
                tk @ (6 | 8) => tk == mk,
                7 => {
                    mk == 7
                        && matches!(&t.body, TileBody::Kind7 { v_44, .. } if v_44[0] == 1 || v_44[0] == 2 || (v_44[0] == 0 && i == k))
                }
                _ => false,
            }
        })
        .collect()
}

/// 0x726670 with state 3 (decompile 0x726670, run16 "build"): new colours (as `Look_generate`), piece 0 = the
/// record's ground piece; with 3..=5 pieces a sequence of the record, middle pieces for 1..=n-2 and a top piece last,
/// offsets `2 i` (**2 + 1 + (n - 2) + 1 game draws**). Other counts keep only piece 0 (**2 draws**; emulator run16
/// "build2" n1: 1-piece parts 2 draws). Other counts would leave the original's fresh `GlobalAlloc` buffers
/// uninitialised after piece 0; not reachable (run 51 d): every look has 1 piece (no sequence) or floors + 2 / + 3
/// pieces, the builders pass floors 1..3, and the only floors-3 looks (industrial records 117..149 of category 3,
/// parts 0xB / 0x16 and 0xB / 0x19) have no sequence with extra pieces in the shipped data, so 3..=5; no tile of 506
/// saves (install, scenarios, re/extract/state) has 2 or more than 5 pieces.
fn reroll(w: &mut World, bi: usize, i: usize) {
    let Some(a) = w.assets.clone() else { return };
    let views = a.views();
    let t = views.looks();
    let rng = &mut w.rng;
    let base = &mut w.game.city.blocks[bi].tiles[i].base;
    base.path_e = t.colours0[1 + rng.below(t.colours0.len() as i32 - 1) as usize];
    base.path_10 = t.colours1[1 + rng.below(t.colours1.len() as i32 - 1) as usize];
    let Some(rec) = t.records.get(usize::from(base.path_c)) else { return };
    let n = base.path_words.len();
    if n == 0 {
        return;
    }
    base.path_words[0] = rec.base;
    if let Some(o) = base.path_bytes.first_mut() {
        *o = 0;
    }
    if !(3..6).contains(&n) || rec.seqs.is_empty() {
        return;
    }
    let s = &t.sequences[usize::from(rec.seqs[rng.below(rec.seqs.len() as i32) as usize])];
    for j in 1..n - 1 {
        base.path_words[j] = s.mid[rng.below(s.mid.len() as i32) as usize];
    }
    base.path_words[n - 1] = s.top[rng.below(s.top.len() as i32) as usize];
    for (j, o) in base.path_bytes.iter_mut().enumerate().take(n) {
        *o = (2 * j) as u8;
    }
}

/// Type byte (`+0x0A`) of an object, 0 for classes without one.
fn type_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

/// Kind 3 (0x6272B0), generic branch, last part: a controller that is not a hood / gang and an owner: the controller's
/// hostility (virtual `+0x6C`) towards the owner gang changes by the block byte `+0x79 + g`: 0 -> -16, 1 -> -8, 3 -> +2,
/// 4 -> +10 (2 and > 4: nothing). Disassembly (run 48 d): jump table 0x6276EC on the byte (0x627621..0x62762A), pushes
/// -0x10 / -8 / 2 / 0xA before vt `+0x6C` (0x62763F / 0x62766D / 0x62769B / 0x6276C9), slot 2 = 0x6276E1 (return).
fn attitude(w: &mut World, bi: usize, k: usize, out: &mut LegalWeek) {
    let (c, o) = link(w, bi, k);
    let (Some(cid), Some(oid)) = (c.obj(), o.obj()) else { return };
    if matches!(type_of(w, cid), 0x1C | 0x1E) {
        return;
    }
    let g = crate::actions::gang_index(w, oid);
    // The breakaway "slot 4" gang (bug GX9) reads `+0x7D`, which neither `Block_ctor` 0x545890 (it sets `+0x79` =
    // 0x02020202 only) nor the block reader writes: the block comes from `operator new` 0x76A240 (malloc, 0x80 bytes,
    // 0x6585A5 / 0x654FDB / 0x451E03), so the byte is heap contents in the original; 0 on fresh heap pages and in the
    // emulator (its bump allocator zero-fills), taken here (run 49 d2; was `+0x7C`, gang 3's byte).
    let byte = if usize::from(g) < crate::gang_slots::MAX_GANGS { w.game.city.blocks[bi].v_79[usize::from(g)] } else { 0 };
    let delta = match byte {
        0 => -16,
        1 => -8,
        3 => 2,
        4 => 10,
        _ => return,
    };
    bump(w, cid, g, delta, false);
    out.attitude_changes += 1;
}

/// GX18 (docs/BUGS.md): an empty lot is never shut down (default off; set once at start-up).
static FIX_GX18: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GX18 fix: [`generic`] leaves a bombed empty lot with its holder and takes the shut-down mark off every
/// empty lot, so that people can go there again (the entry tests 0x609CF0 / 0x609F40 refuse a marked tile).
pub fn set_fix_gx18(on: bool) {
    FIX_GX18.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// GW15 (docs/BUGS.md): a business opens again when its repairs end (default off; set once at start-up).
static FIX_GW15: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GW15 fix used by [`generic`].
pub fn set_fix_gw15(on: bool) {
    FIX_GW15.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// GW15: whether a tile of kind `kind` opens as its countdown ends: a business that was smashed (state 1) or burnt (2),
/// unless it is shut down (0x80) or for sale (0x200).
fn reopens(kind: u8, state: u8, flags: u16) -> bool {
    matches!(kind, 2 | 3 | 6 | 7) && matches!(state & 7, 1 | 2) && flags & 0x280 == 0
}

/// The generic tile weekly 0x527640 (kinds 1 / 8 / 10; kind 6 / 7 / 3 with a controller that is no hood / gang; the
/// uncontrolled kind-1 / kind-3 anchors). `ctrl` / `owner` = `+0x2C` / `+0x30`, `gang` = controller's gang slot.
/// 1. (a dead controller was dropped by the caller), the people cleanup 0x61FD20 ([`cleanup`]),
/// 2. controller present: owner present, controller not of type 0x1A..0x1F and flags 0x1 / 0x8 clear: the controller's
///    fear of the owner gang -5 (0x5A2BB0); a gang controller (0x1E) gets the profit (kinds 1 / 8 / 10: -cost[band][7]),
/// 3. state 3 (`+0x38 & 7`) of a tile that is not kind 8: controller dropped (virtual `+0xF0`), flag 0x80 (shut down);
///    also on the empty lot (kind 1) a bombed building leaves, where nothing clears the flag again (GX18),
/// 4. countdown `+0x35`: bit 0 set, countdown - 1, at 0: bit 0 cleared, state 0, `+0x38` bit 14 cleared (no payment);
///    unlike the hood / gang path ([`construction`]) it leaves 0x100 (open) clear, so the business stays shut (GW15),
/// 5. flag word as in [`tile`]; 0x200 with a hood controller: `Gang_sell_property` (not ported, counted).
#[allow(clippy::too_many_arguments)]
pub(crate) fn generic(w: &mut World, bi: usize, k: usize, kind: u8, ctrl: Option<ObjId>, owner: Ref, gang: Option<usize>, out: &mut LegalWeek) {
    out.generic += 1;
    // the band first (inline 0x5294A0)
    let land = bytes_land(w, bi, k);
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        crate::legal_business::set_band(b, land);
    }
    cleanup(w, bi, k, out);
    let Some(flags) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body).map(|b| b.bits_38_b) else { return };
    if let Some(cid) = ctrl {
        let ty = type_of(w, cid);
        if let Some(oid) = owner.obj() {
            if !(0x1A..=0x1F).contains(&ty) && flags & 1 == 0 && flags & 8 == 0 {
                let g = crate::actions::gang_index(w, oid);
                bump(w, cid, g, -5, true);
                out.owner_messages += 1;
            }
        }
        if ty == 0x1E && matches!(kind, 1 | 8 | 10) {
            if let Some(gi) = gang {
                let bnd = band(bytes_land(w, bi, k));
                let p = i32::from(crate::legal_business::profit_kind1(&w.game.economy.running_costs, bnd));
                if let ObjData::Gang(g) = &mut w.obj_mut(w.gangs[gi].boss).data {
                    add(&mut g.cash, p);
                    add(&mut g.legal_income, p);
                }
                out.kind1_credited += 1;
            }
        }
    }
    // State 3: shut down.
    let state = building_mut(&mut w.game.city.blocks[bi].tiles[k].body).map_or(0, |b| b.bits_38_a & 7);
    if kind == 1 && FIX_GX18.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            b.bits_38_b &= !0x80;
        }
    } else if state == 3 && kind != 8 {
        crate::tile_controller::set_controller(w, bi, k, None);
        if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            b.bits_38_b |= 0x80;
        }
        out.shutdowns += 1;
    }
    let mut ended = false;
    // 0x558D00 when the countdown runs and bit 0 is still clear (run 35 L3)
    if building_mut(&mut w.game.city.blocks[bi].tiles[k].body).is_some_and(|b| b.b_35 != 0 && b.bits_40_lo & BIT0 == 0) {
        redraw_on(w, bi, k);
    }
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        if b.b_35 != 0 {
            b.bits_40_lo |= BIT0;
            b.b_35 -= 1;
            ended = b.b_35 == 0;
        }
    }
    if ended {
        // 0x527800: `Tile_building_redraw_off` 0x558EC0 before the state goes to 0 (vt +0xCC(0)): a tile still in
        // state 3 gets its look re-rolled (game draws). Run 35 L2 (emulator, sds.02 second played week: the shut
        // kind-1 tile (47, 18), 5 look pieces, 7 draws); the port skipped it.
        redraw(w, bi, k);
        if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            b.bits_40_lo &= !BIT0;
            if FIX_GW15.load(std::sync::atomic::Ordering::Relaxed) && reopens(kind, b.bits_38_a, b.bits_38_b) {
                b.bits_38_b |= 0x100;
            }
            b.bits_38_a = 0;
            b.bits_38_c = 0;
        }
    }
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        b.bits_38_b = if b.bits_38_b & 0x100 == 0 { b.bits_38_b | 0x40 } else { b.bits_38_b & !0x40 } & !0x400;
    }
    let (c, _) = link(w, bi, k);
    let flag200 = building_mut(&mut w.game.city.blocks[bi].tiles[k].body).is_some_and(|b| b.bits_38_b & 0x200 != 0);
    if let Some(cid) = c.obj().filter(|&id| flag200 && type_of(w, id) == 0x1C) {
        match w.obj(cid).link("+0x74").and_then(|r| r.obj()) {
            Some(seller) => sell(w, bi, k, seller, out),
            None => out.sales_pending += 1,
        }
    }
    if kind == 3 {
        attitude(w, bi, k, out);
    }
}

/// The actor part of any person class that can control a tile (types 0x0F..0x24), mutable.
fn actor_mut(d: &mut ObjData) -> Option<&mut formats::save::objects::person::Actor> {
    use ObjData::*;
    Some(match d {
        Actor(a) => a,
        Civilian(p) => &mut p.base.base,
        T11(p) => &mut p.base.base.base,
        T12(p) => &mut p.base.base.base.base,
        T13(p) => &mut p.base.base.base,
        T14(p) => &mut p.base.base.base.base,
        T15(p) => &mut p.base.base.base,
        T16(p) => &mut p.base.base.base,
        T18(p) => &mut p.base.base.base,
        T19(p) => &mut p.base.base.base,
        T23(p) => &mut p.base.base.base.base,
        T24(p) => &mut p.base.base.base,
        T1A(p) => &mut p.base.base.base.base,
        T1B(p) => &mut p.base.base.base.base,
        T1C(p) => &mut p.base.base.base.base.base,
        Hood(p) => &mut p.base.base.base.base,
        Gang(p) => &mut p.base.base.base.base,
        T1F(p) => &mut p.base.base.base.base.base.base,
        T20(p) => &mut p.base.base.base,
        T21(p) => &mut p.base.base.base,
        T22(p) => &mut p.base.base.base,
        _ => return None,
    })
}

/// `Actor_change_fear` 0x5A2BB0 (fear = true, byte `+0x1C + g`) / `Actor_change_hostility` 0x5A2B10 (byte `+0x18 + g`):
/// the byte of gang `g` (0..3) += delta, clamped to 0..255. For an Actor of type 0x0F the original also refreshes the
/// block values (0x664E10 / 0x555C10): not modelled.
fn bump(w: &mut World, id: ObjId, g: u8, delta: i32, fear: bool) {
    if usize::from(g) >= w.gang_bytes() {
        return;
    }
    let Some(a) = actor_mut(&mut w.obj_mut(id).data) else { return };
    let word = if fear { &mut a.fear } else { &mut a.hostility };
    let b = &mut word[usize::from(g)];
    *b = (i32::from(*b) + delta).clamp(0, 255) as u8;
}

/// The people cleanup 0x61FD20 of tile (bi, k) (`sim::tile_sale::people_cleanup_tile`: the tile's own lists).
pub(crate) fn cleanup(w: &mut World, bi: usize, k: usize, out: &mut LegalWeek) {
    let c = crate::tile_sale::people_cleanup_tile(w, bi, k);
    out.cleanup_removed += c.removed + c.bodies;
}

/// [`sell`] on a linked part (`part`) of the anchor (bi, k): `tile_sale::gang_sell_property_part`.
fn sell_part(w: &mut World, bi: usize, k: usize, part: (usize, usize), seller: ObjId, out: &mut LegalWeek) {
    match crate::tile_sale::gang_sell_property_part(w, seller, bi, k, part.0, part.1) {
        crate::tile_sale::Sale::Sold(v) => {
            out.sales += 1;
            out.sale_income += i64::from(v);
        }
        crate::tile_sale::Sale::NotSold => out.sales_pending += 1,
    }
}

/// `Gang_sell_property(seller, tile)` (`sim::tile_sale`), counted.
fn sell(w: &mut World, bi: usize, k: usize, seller: ObjId, out: &mut LegalWeek) {
    match crate::tile_sale::gang_sell_property(w, seller, bi, k) {
        crate::tile_sale::Sale::Sold(v) => {
            out.sales += 1;
            out.sale_income += i64::from(v);
        }
        crate::tile_sale::Sale::NotSold => out.sales_pending += 1,
    }
}

/// Kind 8, 0x6FD880 after the dead-controller drop: byte `+0x44` == 4 and countdown `+0x35` != 0 -> 0x726670(look
/// `+0x0C`, state) (a re-roll of the look for state 3, game RNG; it needs the data-file look tables, so a World
/// without assets, a port-only test set-up the original never runs in, only clears `+0x12` and draws nothing),
/// countdown = 0; returns true (the caller skips the generic path). Otherwise false.
fn kind8_end(w: &mut World, bi: usize, k: usize) -> bool {
    let (b44, cd, state) = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind8 { building, b_44 } => (*b_44, building.b_35, building.bits_38_a & 7),
        _ => return false,
    };
    if b44 != 4 || cd == 0 {
        return false;
    }
    if let Some(assets) = w.assets.clone() {
        let views = assets.views();
        let looks = views.looks();
        let t = &mut w.game.city.blocks[bi].tiles[k];
        crate::tile_sale::look_reroll(&mut t.base, state, &looks, &mut w.rng);
    } else {
        w.game.city.blocks[bi].tiles[k].base.path_12 = 0;
    }
    if let TileBody::Kind8 { building, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
        building.b_35 = 0;
    }
    true
}

#[cfg(test)]
mod gw15_tests {
    use super::reopens;

    #[test]
    fn only_a_damaged_business_that_is_not_given_up_reopens() {
        for kind in [2, 3, 6, 7] {
            assert!(reopens(kind, 1, 0x40) && reopens(kind, 2, 0x40), "kind {kind} smashed or burnt");
            assert!(!reopens(kind, 0, 0x40) && !reopens(kind, 3, 0x40) && !reopens(kind, 4, 0x40), "kind {kind} in another state");
            assert!(!reopens(kind, 1, 0xC0) && !reopens(kind, 1, 0x240), "kind {kind} shut down or for sale");
        }
        assert!(!reopens(1, 1, 0x40) && !reopens(8, 1, 0x40) && !reopens(10, 1, 0x40), "no business");
    }
}
