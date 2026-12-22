// SPDX-License-Identifier: GPL-3.0-or-later
//! Step 8 of the week-processing box (`WeekProcess_update` 0x7669D0): the goods ledgers. For each gang in turn
//! `GoodsLedger_reset` 0x41FA10 then `GoodsLedger_recalc_capacity` 0x41A1D0 on its ledger (game `+0x84A4 + 0x8C g`,
//! the World's `GangSlot::stats` = ledger `+0x20..+0x84`). Doc: docs/systems/goods_ledger.md. Emulator golden on the
//! three saves: `tests/run35_ledgers.rs` (tools/ledgercase.py).
//!
//! The recalculation counts the goods and the room in the gang's buildings (kind-2 list `+0x1FC`, legal list
//! `+0x1DC`, stores `+0x23C`) into the ledger and then moves goods for the next week:
//! - liquor from the distilleries (illegal type 8) to the speakeasies (type 0x0C), proportionally when there is
//!   less liquor than room, then from the stores; what is left in the distilleries goes to the stores (both by
//!   delivery trucks, `GoodsLedger_add_deliveries` 0x41DB30);
//! - counterfeit from the printers (type 2) and then the stores to the kind-2 and legal businesses with room
//!   (at once, no trucks); what is left in the printers goes to the stores by truck;
//! - stolen goods from the stores to the legal businesses (at once);
//! - then every delivery of the ledger is sent on its way (`GoodsLedger_dispatch` 0x41FA80 -> 0x618A20).
//!
//! Every move walks two cursors over the lists ([`Cur`]): the value under each cursor is read from the building
//! when the cursor reaches it (a later move sees the stocks the earlier ones left), the smaller of the two is moved,
//! and the cursor whose value ran out goes on. The original's quirks are kept: values that are assigned rather than
//! summed keep the previous value over a building that does not qualify (so such a building can receive goods), the
//! first legal room of the counterfeit pass is not scaled down, the counterfeit stores pass restarts the legal list.
//!
//! "Qualifies" (`0x41FB70`, every pass): flag word (vt `+0x88`) bit 0x100 (open), state (vt `+0xC8`) 0, a controller
//! (vt `+0xA8`) whose type `+0xA` is not 0x1E. A linked kind-3 / 9 part (class 0x6B7540) would forward these slots
//! to its anchor, but the lists hold the anchors: run 50 d4 save probe, 539 saves (shipped + re/extract/state), 25 329
//! entries of lists `+0x1DC` / `+0x1FC` / `+0x23C`, no kind-3 / 9 tile with a linked anchor (`a` != -1) among them
//! (284 kind-2 entries of the emulator-made new-city saves do carry `a` != -1; kind 2 has no forwarding class).

use crate::behaviour::Pos;
use crate::map::Map;
use crate::world::{ObjData, ObjId, World};
use formats::save::city::TileBody;

/// Index in `GangSlot::stats` of ledger offset `off`.
const fn ledger(off: usize) -> usize {
    (off - 0x20) / 4
}

const L20: usize = ledger(0x20); // liquor crates in the distilleries (rounded up)
const L24: usize = ledger(0x24); // liquor crates in the stores (rounded up)
const L28: usize = ledger(0x28); // liquor room of the speakeasies
const L2C: usize = ledger(0x2C); // stolen goods in the stores (hundredths)
const L30: usize = ledger(0x30); // stolen-goods room
const L34: usize = ledger(0x34); // counterfeit in the printers (hundredths)
const L38: usize = ledger(0x38); // counterfeit in the stores (hundredths)
const L3C: usize = ledger(0x3C); // counterfeit room (hundredths)

/// What step 8 did on one gang.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedgerRun {
    /// Delivery items added (`0x41DB30`).
    pub deliveries: usize,
    /// Deliveries sent (`0x618A20`).
    pub dispatched: usize,
    /// Branches that are not modelled.
    pub stubs: Vec<&'static str>,
}

/// Step 8 on every gang in turn (the four slots always exist in the World; bug GU1, the test of gang 0's slot before
/// each gang, does not matter then).
pub fn week_ledgers(w: &mut World) -> Vec<LedgerRun> {
    (0..w.gang_count()).map(|g| ledger_step(w, g)).collect()
}

/// `GoodsLedger_reset` 0x41FA10 (ledger `+0x20..+0x84` = 0, `+0x88` = the gang) and `GoodsLedger_recalc_capacity`
/// 0x41A1D0 on gang `gi`'s ledger.
pub fn ledger_step(w: &mut World, gi: usize) -> LedgerRun {
    for v in w.gangs[gi].stats.iter_mut() {
        *v = 0;
    }
    // the gang goes to `+0x88` (0x41FA6A): after a succession the ledger belongs to the new gang
    let boss = w.gangs[gi].boss;
    w.gangs[gi].stats_88 = crate::world::Ref::To(boss);
    recalc(w, gi)
}

// ---------------------------------------------------------------------------------------------------------------
// the building lists
// ---------------------------------------------------------------------------------------------------------------

type At = (usize, usize);

fn index(w: &World, p: [u16; 2]) -> Option<At> {
    let (x, y) = ((p[0] as i16), (p[1] as i16));
    if !w.tile_exists(x, y) {
        return None;
    }
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = (usize::from(p[0]), usize::from(p[1]));
    Some(((y / 5) * bw + x / 5, (y % 5) * 5 + x % 5))
}

/// `0x41FB70`.
fn qualifies(w: &World, (bi, k): At) -> bool {
    let Some(b) = crate::buildings::building_of(&w.game.city.blocks[bi].tiles[k].body) else { return false };
    if b.bits_38_b & crate::buildings::OPEN == 0 || b.bits_38_a & 7 != 0 {
        return false;
    }
    let ctl = w
        .tile_links
        .find(bi, k)
        .and_then(|l| l.f_2c.obj())
        .filter(|&o| o.index() < w.objects.len() && !w.is_removed(o))
        .map(|o| w.obj(o).data.entity().map_or_else(|| w.obj(o).class.type_id().unwrap_or(0), |e| e.kind));
    ctl.is_some_and(|c| c != 0x1E)
}

fn k2(w: &World, (bi, k): At) -> Option<&formats::save::city::Kind2> {
    match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => Some(k2),
        _ => None,
    }
}

fn k2_mut(w: &mut World, (bi, k): At) -> Option<&mut formats::save::city::Kind2> {
    match &mut w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => Some(k2),
        _ => None,
    }
}

fn k3(w: &World, (bi, k): At) -> Option<&formats::save::city::Kind3> {
    match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => Some(k3),
        _ => None,
    }
}

fn k3_mut(w: &mut World, (bi, k): At) -> Option<&mut formats::save::city::Kind3> {
    match &mut w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => Some(k3),
        _ => None,
    }
}

fn store(w: &World, (bi, k): At) -> Option<&[u16; 3]> {
    match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind6 { w_64, .. } => Some(w_64),
        _ => None,
    }
}

fn store_mut(w: &mut World, (bi, k): At) -> Option<&mut [u16; 3]> {
    match &mut w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind6 { w_64, .. } => Some(w_64),
        _ => None,
    }
}

fn up(v: u16) -> i32 {
    (i32::from(v) + 99) / 100
}

/// The illegal record of a kind-2 tile (game `+0xA2C + 0x84 type`): goods flags `+0x50..+0x54` (liquor, stolen,
/// counterfeit, supplier, consumer = "open" for goods) and the capacity `+0x4F`.
fn illegal(w: &World, t: &formats::save::city::Kind2) -> ([u8; 5], i32) {
    w.game.economy.illegal.get(usize::from(t.b_54)).map_or(([0; 5], 0), |r| (r.b_50, i32::from(r.b_41[14])))
}

/// The legal record of a kind-3 tile (`[game +0x9E0] + 0x84 type`): flags `+0x4E..+0x50`, capacity `+0x4C`.
fn legal(w: &World, t: &formats::save::city::Kind3) -> ([u8; 5], i32) {
    w.game.economy.businesses.get(usize::from(t.b_44)).map_or(([0; 5], 0), |r| (r.b_4e, i32::from(r.b_3c[16])))
}

/// The stores' capacity (`[game +0x9E0] + 0x84 [game +0x9C8] + 0x4C`).
fn store_cap(w: &World) -> i32 {
    let e = &w.game.economy;
    e.group_first.get(3).and_then(|&i| e.businesses.get(i as usize)).map_or(0, |b| i32::from(b.b_3c[16]))
}

/// Kind-2 business type `+0x54`.
fn kind2_type(w: &World, at: At) -> Option<u8> {
    k2(w, at).map(|t| t.b_54)
}

// kind 2: +0x68 liquor, +0x6A stolen, +0x6C counterfeit (w_62[3..6]), +0x74 (w_62[6])

/// 0x6ED9D0: liquor crates rounded up (liquor flag).
fn k2_liquor_up(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| if illegal(w, t).0[0] != 0 { up(t.w_62[3]) } else { 0 })
}

/// 0x6EDA10: whole liquor crates (liquor flag).
fn k2_liquor(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| if illegal(w, t).0[0] != 0 { i32::from(t.w_62[3] / 100) } else { 0 })
}

/// `Business_liquor_space` 0x40945D: liquor and consumer flags: capacity × 10 − crates(liquor) − [stolen flag]
/// crates(stolen) (u32 arithmetic).
fn k2_liquor_space(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| {
        let (f, cap) = illegal(w, t);
        if f[0] == 0 || f[4] == 0 {
            return 0;
        }
        let mut used = up(t.w_62[3]) as u32;
        if f[1] != 0 {
            used = used.wrapping_add(up(t.w_62[4]) as u32);
        }
        (cap as u32 * 10).wrapping_sub(used) as i32
    })
}

/// 0x6EE030: counterfeit in hundredths (counterfeit flag).
fn k2_cf(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| if illegal(w, t).0[2] != 0 { i32::from(t.w_62[5]) } else { 0 })
}

/// 0x6EDFF0: whole counterfeit crates.
fn k2_cf_crates(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| if illegal(w, t).0[2] != 0 { i32::from(t.w_62[5] / 100) } else { 0 })
}

/// 0x6EE0F0: counterfeit room (counterfeit and consumer flags): capacity × 100 − counterfeit.
fn k2_cf_room(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| {
        let (f, cap) = illegal(w, t);
        if f[2] != 0 && f[4] != 0 {
            (cap as u32 * 100).wrapping_sub(u32::from(t.w_62[5])) as i32
        } else {
            0
        }
    })
}

/// 0x6EDE30: stolen-goods room (stolen and consumer flags): capacity × 1000 − stolen − [liquor] 100 × crates(liquor).
fn k2_stolen_room(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| {
        let (f, cap) = illegal(w, t);
        if f[1] == 0 || f[4] == 0 {
            return 0;
        }
        let used = if f[0] == 0 { u32::from(t.w_62[4]) } else { (up(t.w_62[3]) as u32 * 100).wrapping_add(u32::from(t.w_62[4])) };
        (cap as u32 * 1000).wrapping_sub(used) as i32
    })
}

fn add16(v: &mut u16, n: i32) {
    *v = (*v as i16).wrapping_add(n as i16) as u16;
}

/// 0x6EDC40 (n crates) / 0x6EE1C0 (n crates) / 0x6EE210 (n hundredths): the good's stock `-= n` (× 100 for crates)
/// and `+0x74 +=` the same, when the type deals in it.
fn k2_take(w: &mut World, at: At, good: usize, hundredths: i32) {
    let flag = k2(w, at).map_or(0, |t| illegal(w, t).0[good]);
    if flag == 0 {
        return;
    }
    if let Some(t) = k2_mut(w, at) {
        add16(&mut t.w_62[3 + good], hundredths.wrapping_neg());
        add16(&mut t.w_62[6], hundredths);
    }
}

/// 0x6EE180: counterfeit `+= n` (counterfeit flag).
fn k2_add_cf(w: &mut World, at: At, n: i32) {
    let flag = k2(w, at).map_or(0, |t| illegal(w, t).0[2]);
    if flag != 0 {
        if let Some(t) = k2_mut(w, at) {
            add16(&mut t.w_62[5], n);
        }
    }
}

// legal kinds 3 / 5 / 9: +0x64 liquor, +0x66 stolen, +0x68 counterfeit

/// 0x628910: stolen-goods room (stolen flag): capacity × 1000 − stolen − [liquor] 100 × crates(liquor).
fn legal_stolen_room(w: &World, at: At) -> i32 {
    k3(w, at).map_or(0, |t| {
        let (f, cap) = legal(w, t);
        if f[1] == 0 {
            return 0;
        }
        let used = if f[0] == 0 { u32::from(t.w_64[1]) } else { u32::from(t.w_64[1]).wrapping_add(up(t.w_64[0]) as u32 * 100) };
        (cap as u32 * 1000).wrapping_sub(used) as i32
    })
}

/// 0x628BD0: counterfeit room (counterfeit flag): capacity × 100 − counterfeit.
fn legal_cf_room(w: &World, at: At) -> i32 {
    k3(w, at).map_or(0, |t| {
        let (f, cap) = legal(w, t);
        if f[2] != 0 {
            (cap as u32 * 100).wrapping_sub(u32::from(t.w_64[2])) as i32
        } else {
            0
        }
    })
}

/// 0x6289D0 (stolen, `good` 1) / 0x628C50 (counterfeit, 2): the stock `+= n` when the type deals in it.
fn legal_add(w: &mut World, at: At, good: usize, n: i32) {
    let flag = k3(w, at).map_or(0, |t| legal(w, t).0[good]);
    if flag != 0 {
        if let Some(t) = k3_mut(w, at) {
            add16(&mut t.w_64[good], n);
        }
    }
}

// stores (kind 6): +0x64 liquor, +0x66 stolen, +0x68 counterfeit

/// 0x52CB30.
fn store_liquor_up(w: &World, at: At) -> i32 {
    store(w, at).map_or(0, |s| up(s[0]))
}

/// 0x52CB50.
fn store_liquor(w: &World, at: At) -> i32 {
    store(w, at).map_or(0, |s| i32::from(s[0] / 100))
}

/// `Store_liquor_space` 0x52CB90: capacity × 10 − crates(liquor) − crates(stolen).
fn store_liquor_space(w: &World, at: At) -> i32 {
    store(w, at).map_or(0, |s| (store_cap(w) as u32 * 10).wrapping_sub(up(s[0]) as u32).wrapping_sub(up(s[1]) as u32) as i32)
}

/// 0x52CD00 (stolen) / 0x52CE80 (counterfeit): the stock in hundredths.
fn store_raw(w: &World, at: At, good: usize) -> i32 {
    store(w, at).map_or(0, |s| i32::from(s[good]))
}

/// `Store_counterfeit_space` 0x52CEA0: capacity − crates(counterfeit).
fn store_cf_space(w: &World, at: At) -> i32 {
    store(w, at).map_or(0, |s| (store_cap(w) as u32).wrapping_sub(up(s[2]) as u32) as i32)
}

/// 0x52CC80 (liquor, n crates: × 100) / 0x52CE20 (stolen) / 0x52CF80 (counterfeit): the stock `-= n`.
fn store_take(w: &mut World, at: At, good: usize, hundredths: i32) {
    if let Some(s) = store_mut(w, at) {
        add16(&mut s[good], hundredths.wrapping_neg());
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Cursors
// ---------------------------------------------------------------------------------------------------------------

/// A cursor on one of the gang's lists (`None` = the original's null node).
#[derive(Clone, Copy)]
struct Cur(Option<usize>);

/// How a scan updates its value at a qualifying building (`x` = the building's value).
#[derive(Clone, Copy)]
enum Mode {
    /// `v = v + x` (the scans start at 0, so the first non-zero).
    Sum,
    /// `v = x`: a building that does not qualify keeps the previous value.
    Assign,
    /// 0x41B8A0's first scans: `if x != 0 { v = x }`.
    AssignNonZero,
}

struct Lists {
    l1fc: Vec<Option<At>>,
    l1dc: Vec<Option<At>>,
    l23c: Vec<Option<At>>,
}

impl Lists {
    fn get(&self, which: u16) -> &[Option<At>] {
        match which {
            0x1FC => &self.l1fc,
            0x1DC => &self.l1dc,
            _ => &self.l23c,
        }
    }
}

/// Walks list `which` from `start` (`None`: the cursor is null, nothing is visited) while the value is 0: each
/// qualifying building (and `filter`) updates the value by `mode` and `f`. Stops on the first non-zero value (the
/// cursor stays there) or at the end (null).
fn scan(
    w: &World,
    l: &Lists,
    which: u16,
    start: Option<usize>,
    mut v: i32,
    mode: Mode,
    filter: &dyn Fn(&World, At) -> bool,
    f: &mut dyn FnMut(&World, At) -> i32,
) -> (Cur, i32) {
    let list = l.get(which);
    let Some(mut i) = start else { return (Cur(None), v) };
    while i < list.len() {
        if let Some(at) = list[i] {
            if qualifies(w, at) && filter(w, at) {
                let x = f(w, at);
                v = match mode {
                    Mode::Sum => v.wrapping_add(x),
                    Mode::Assign => x,
                    Mode::AssignNonZero => {
                        if x != 0 {
                            x
                        } else {
                            v
                        }
                    }
                };
            }
        }
        if v != 0 {
            return (Cur(Some(i)), v);
        }
        i += 1;
    }
    (Cur(None), v)
}

fn next(c: Cur) -> Option<usize> {
    c.0.map(|i| i + 1)
}

fn at(l: &Lists, which: u16, c: Cur) -> Option<At> {
    c.0.and_then(|i| l.get(which).get(i).copied().flatten())
}

fn any(_: &World, _: At) -> bool {
    true
}

fn of_type(t: u8) -> impl Fn(&World, At) -> bool {
    move |w, at| kind2_type(w, at) == Some(t)
}

/// The proportional share of 0x41AC70 / 0x41BEA0: `x * supply / room` plus one while the bonus (`room % supply`)
/// lasts; 0 for 0.
fn share(x: i32, supply: i32, room: i32, bonus: &mut i32) -> i32 {
    if x == 0 {
        return 0;
    }
    let mut v = x.wrapping_mul(supply) / room;
    if *bonus != 0 {
        v += 1;
        *bonus -= 1;
    }
    v
}

fn st(w: &World, gi: usize, k: usize) -> i32 {
    w.gangs[gi].stats[k] as i32
}

fn st_add(w: &mut World, gi: usize, k: usize, d: i32) {
    let v = &mut w.gangs[gi].stats[k];
    *v = (*v as i32).wrapping_add(d) as u32;
}

// ---------------------------------------------------------------------------------------------------------------
// GoodsLedger_recalc_capacity 0x41A1D0
// ---------------------------------------------------------------------------------------------------------------

fn recalc(w: &mut World, gi: usize) -> LedgerRun {
    let mut run = LedgerRun::default();
    let t = &w.gangs[gi].tiles;
    let (a, b, c) = (t.tiles_1fc.clone(), t.tiles_1dc.clone(), t.tiles_23c.clone());
    let l = Lists {
        l1fc: a.iter().map(|&p| index(w, p)).collect(),
        l1dc: b.iter().map(|&p| index(w, p)).collect(),
        l23c: c.iter().map(|&p| index(w, p)).collect(),
    };
    // +0x74 of every kind-2 building = 0
    for at in l.l1fc.iter().flatten() {
        if let Some(t) = k2_mut(w, *at) {
            t.w_62[6] = 0;
        }
    }
    let sum = |w: &World, list: &[Option<At>], f: &dyn Fn(&World, At) -> bool, v: &dyn Fn(&World, At) -> i32| {
        list.iter().flatten().filter(|&&at| f(w, at) && qualifies(w, at)).fold(0i32, |s, &at| s.wrapping_add(v(w, at)))
    };
    let v20 = sum(w, &l.l1fc, &of_type(8), &k2_liquor_up);
    let v24 = sum(w, &l.l23c, &any, &store_liquor_up);
    let v28 = sum(w, &l.l1fc, &of_type(0x0C), &k2_liquor_space);
    let v34 = sum(w, &l.l1fc, &of_type(2), &k2_cf);
    let v38 = sum(w, &l.l23c, &any, &|w, at| store_raw(w, at, 2));
    // Goods_capacity_counterfeit 0x403F85 (0x41A860): kind-2 types 1, 4, 6, 7, 9, 11, 12, 14 and the legal list
    let cf_types = |w: &World, at: At| matches!(kind2_type(w, at), Some(1 | 4 | 6 | 7 | 9 | 11 | 12 | 14));
    let v3c = sum(w, &l.l1fc, &cf_types, &k2_cf_room).wrapping_add(sum(w, &l.l1dc, &any, &legal_cf_room));
    let s = &mut w.gangs[gi].stats;
    s[L20] = v20 as u32;
    s[L24] = v24 as u32;
    s[L28] = v28 as u32;
    s[L34] = v34 as u32;
    s[L38] = v38 as u32;
    s[L3C] = v3c as u32;
    liquor_to_speakeasies(w, gi, &l, &mut run);
    counterfeit_to_businesses(w, gi, &l);
    let v2c = sum(w, &l.l23c, &any, &|w, at| store_raw(w, at, 1));
    // Goods_capacity_stolen 0x405353 (0x41A640)
    let v30 = sum(w, &l.l1fc, &cf_types, &k2_stolen_room).wrapping_add(sum(w, &l.l1dc, &any, &legal_stolen_room));
    w.gangs[gi].stats[L2C] = v2c as u32;
    w.gangs[gi].stats[L30] = v30 as u32;
    stolen_to_legal(w, gi, &l);
    liquor_to_stores(w, gi, &l, &mut run);
    counterfeit_to_stores(w, gi, &l, &mut run);
    dispatch(w, gi, &mut run);
    run
}

/// `GoodsLedger_add_deliveries` 0x41DB30(from, to, good, crates, flag 0) on gang `gi`'s ledger.
fn deliver(w: &mut World, gi: usize, from: At, to: At, good: usize, crates: i32, run: &mut LedgerRun) {
    let pos = |w: &World, (bi, k): At| {
        let bw = w.game.city.blocks_w as usize;
        [((bi % bw) * 5 + k % 5) as u16, ((bi / bw) * 5 + k / 5) as u16]
    };
    let (f, t) = (pos(w, from), pos(w, to));
    let before = w.gangs[gi].deliveries.len();
    let mut new = vec![];
    {
        let mut cx = crate::goods_delivery::ExportCtx {
            city: &mut w.game.city,
            trucks: &mut w.lists.trucks,
            deliveries: &mut w.gangs[gi].deliveries,
            new_trucks: &mut new,
        };
        crate::goods_delivery::add_deliveries(&mut cx, &mut w.rng, f, t, good as u8, crates, false);
    }
    crate::goods_delivery::finish_new_trucks(w, gi, &new);
    run.deliveries += w.gangs[gi].deliveries.len() - before;
}

/// 0x41AC70: liquor to the speakeasies (type 0x0C, room [`k2_liquor_space`]) from the distilleries (type 8, whole
/// crates) and then from the stores, by truck. Less liquor than room: each speakeasy's room is scaled to its share.
fn liquor_to_speakeasies(w: &mut World, gi: usize, l: &Lists, run: &mut LedgerRun) {
    let supply = st(w, gi, L24).wrapping_add(st(w, gi, L20));
    let room = st(w, gi, L28);
    if room == 0 || supply == 0 {
        return;
    }
    let prop = supply < room;
    let mut bonus = if prop { room.wrapping_rem(supply) } else { 0 };
    let speak = of_type(0x0C);
    let mut dest = |w: &World, at: At, v: i32, bonus: &mut i32| -> i32 {
        let x = v.wrapping_add(k2_liquor_space(w, at));
        if prop {
            share(x, supply, room, bonus)
        } else {
            x
        }
    };
    // the speakeasy scans sum (`a = a + space`, then the share)
    let dscan = |w: &World, start: Option<usize>, bonus: &mut i32, dest: &mut dyn FnMut(&World, At, i32, &mut i32) -> i32| {
        let list = l.get(0x1FC);
        let Some(mut i) = start else { return (Cur(None), 0) };
        let mut v = 0;
        while i < list.len() {
            if let Some(at) = list[i] {
                if qualifies(w, at) && speak(w, at) {
                    v = dest(w, at, v, bonus);
                }
            }
            if v != 0 {
                return (Cur(Some(i)), v);
            }
            i += 1;
        }
        (Cur(None), v)
    };
    let (mut d, mut a) = dscan(w, Some(0), &mut bonus, &mut dest);
    if d.0.is_none() {
        return;
    }
    // distilleries
    let (mut s, mut b) = scan(w, l, 0x1FC, Some(0), 0, Mode::Sum, &of_type(8), &mut k2_liquor);
    if s.0.is_some() {
        loop {
            let (Some(src), Some(dst)) = (at(l, 0x1FC, s), at(l, 0x1FC, d)) else { break };
            if a < b {
                deliver(w, gi, src, dst, 0, a, run);
                k2_take(w, src, 0, a.wrapping_mul(100));
                b -= a;
                st_add(w, gi, L20, -a);
                st_add(w, gi, L28, -a);
                (d, a) = dscan(w, next(d), &mut bonus, &mut dest);
            } else {
                deliver(w, gi, src, dst, 0, b, run);
                k2_take(w, src, 0, b.wrapping_mul(100));
                a -= b;
                st_add(w, gi, L28, -b);
                st_add(w, gi, L20, -b);
                (s, b) = scan(w, l, 0x1FC, next(s), 0, Mode::Sum, &of_type(8), &mut k2_liquor);
                if a == 0 {
                    (d, a) = dscan(w, next(d), &mut bonus, &mut dest);
                }
            }
            if b == 0 || a == 0 {
                break;
            }
        }
    }
    if a == 0 {
        return;
    }
    // the stores (b is 0 here)
    let (mut s, mut b) = scan(w, l, 0x23C, Some(0), b, Mode::Sum, &any, &mut store_liquor);
    if s.0.is_none() {
        return;
    }
    loop {
        let (Some(src), Some(dst)) = (at(l, 0x23C, s), at(l, 0x1FC, d)) else { break };
        if a < b {
            deliver(w, gi, src, dst, 0, a, run);
            store_take(w, src, 0, a.wrapping_mul(100));
            b -= a;
            st_add(w, gi, L24, -a);
            st_add(w, gi, L28, -a);
            (d, a) = dscan(w, next(d), &mut bonus, &mut dest);
        } else {
            deliver(w, gi, src, dst, 0, b, run);
            store_take(w, src, 0, b.wrapping_mul(100));
            a -= b;
            st_add(w, gi, L28, -b);
            st_add(w, gi, L24, -b);
            (s, b) = scan(w, l, 0x23C, next(s), 0, Mode::Sum, &any, &mut store_liquor);
            if a == 0 {
                (d, a) = dscan(w, next(d), &mut bonus, &mut dest);
            }
        }
        if b == 0 || a == 0 {
            return;
        }
    }
}

/// 0x41BEA0: counterfeit (hundredths) to the kind-2 businesses (room [`k2_cf_room`], any type) and then the legal
/// ones ([`legal_cf_room`]), first from the printers (type 2) and then from the stores; at once, no trucks. Less
/// counterfeit than room (`supply < room`): rooms are scaled to their share, except the first legal room of each
/// pass. Without a printer the stores serve the legal list only (the kind-2 cursor is never set).
fn counterfeit_to_businesses(w: &mut World, gi: usize, l: &Lists) {
    let room = st(w, gi, L3C);
    let supply = st(w, gi, L38).wrapping_add(st(w, gi, L34));
    if supply == 0 || room == 0 {
        return;
    }
    let prop = supply < room;
    let mut bonus = if prop { room.wrapping_rem(supply) } else { 0 };
    // A dest scan: assigns the (scaled) room at a qualifying building, keeps the value elsewhere. In the fill
    // version the scan after a move starts at the current building ("again"), in the proportional one at the next.
    let dscan = |w: &World, which: u16, start: Option<usize>, v: i32, scaled: bool, bonus: &mut i32| -> (Cur, i32) {
        let list = l.get(which);
        let Some(mut i) = start else { return (Cur(None), v) };
        let mut v = v;
        while i < list.len() {
            if let Some(at) = list[i] {
                if qualifies(w, at) {
                    let x = if which == 0x1FC { k2_cf_room(w, at) } else { legal_cf_room(w, at) };
                    v = if scaled { share(x, supply, room, bonus) } else { x };
                }
            }
            if v != 0 {
                return (Cur(Some(i)), v);
            }
            i += 1;
        }
        (Cur(None), v)
    };
    let after = |c: Cur| if prop { next(c) } else { c.0 };
    let printers = of_type(2);
    // B = local_24, A = the dest value
    let mut b = 0i32;
    let mut a = 0i32;
    let mut p;
    let mut d1 = Cur(None);
    let mut entered_1b = false;
    (p, b) = scan(w, l, 0x1FC, Some(0), b, Mode::Assign, &printers, &mut k2_cf);
    if p.0.is_some() {
        // 1a: printers -> kind-2 list
        let (c, v) = dscan(w, 0x1FC, Some(0), a, prop, &mut bonus);
        d1 = c;
        a = v;
        while a != 0 && b != 0 {
            let (Some(src), Some(dst)) = (at(l, 0x1FC, p), at(l, 0x1FC, d1)) else { break };
            if a < b {
                k2_take(w, src, 2, a);
                k2_add_cf(w, dst, a);
                b -= a;
                st_add(w, gi, L3C, -a);
                st_add(w, gi, L34, -a);
                (d1, a) = dscan(w, 0x1FC, after(d1), 0, prop, &mut bonus);
            } else {
                k2_take(w, src, 2, b);
                k2_add_cf(w, dst, b);
                a -= b;
                st_add(w, gi, L3C, -b);
                st_add(w, gi, L34, -b);
                (p, b) = scan(w, l, 0x1FC, next(p), 0, Mode::Assign, &printers, &mut k2_cf);
                if a == 0 {
                    (d1, a) = dscan(w, 0x1FC, if prop { next(d1) } else { d1.0 }, 0, prop, &mut bonus);
                }
            }
        }
        if b != 0 {
            // 1b: printers -> legal list; the first room is not scaled
            entered_1b = true;
            let (mut d2, mut av) = dscan(w, 0x1DC, Some(0), a, false, &mut bonus);
            while av != 0 && b != 0 {
                let (Some(src), Some(dst)) = (at(l, 0x1FC, p), at(l, 0x1DC, d2)) else { break };
                if av < b {
                    k2_take(w, src, 2, av);
                    legal_add(w, dst, 2, av);
                    b -= av;
                    st_add(w, gi, L3C, -av);
                    st_add(w, gi, L34, -av);
                    (d2, av) = dscan(w, 0x1DC, after(d2), 0, prop, &mut bonus);
                } else {
                    k2_take(w, src, 2, b);
                    legal_add(w, dst, 2, b);
                    av -= b;
                    st_add(w, gi, L3C, -b);
                    st_add(w, gi, L34, -b);
                    (p, b) = scan(w, l, 0x1FC, next(p), 0, Mode::Assign, &printers, &mut k2_cf);
                    if av == 0 {
                        (d2, av) = dscan(w, 0x1DC, after(d2), 0, prop, &mut bonus);
                    }
                }
            }
            a = av;
        }
    }
    // phase 2: the stores
    if st(w, gi, L3C) == 0 || l.l23c.is_empty() {
        return;
    }
    // the store scan keeps a leftover B over a store that does not qualify
    let (mut s, sb) = scan(w, l, 0x23C, Some(0), b, Mode::Assign, &any, &mut |w, at| store_raw(w, at, 2));
    b = sb;
    if !entered_1b {
        if b == 0 {
            return;
        }
        // 2a: stores -> kind-2 list, the cursor of 1a (a = 0 without printers: nothing)
        let mut first = true;
        while if first { a != 0 } else { b != 0 } {
            first = false;
            let (Some(src), Some(dst)) = (at(l, 0x23C, s), at(l, 0x1FC, d1)) else { break };
            if a < b {
                store_take(w, src, 2, a);
                k2_add_cf(w, dst, a);
                b -= a;
                st_add(w, gi, L3C, -a);
                st_add(w, gi, L38, -a);
                (d1, a) = dscan(w, 0x1FC, after(d1), 0, prop, &mut bonus);
            } else {
                store_take(w, src, 2, b);
                k2_add_cf(w, dst, b);
                a -= b;
                st_add(w, gi, L3C, -b);
                st_add(w, gi, L38, -b);
                (s, b) = scan(w, l, 0x23C, next(s), 0, Mode::Assign, &any, &mut |w, at| store_raw(w, at, 2));
                if a == 0 {
                    (d1, a) = dscan(w, 0x1FC, next(d1), 0, prop, &mut bonus);
                }
            }
            if a == 0 {
                break;
            }
        }
    }
    if b == 0 {
        return;
    }
    // 2b: stores -> legal list from its head; the first room is not scaled, a building that does not qualify keeps
    // the leftover value
    let (mut d2, mut av) = dscan(w, 0x1DC, Some(0), a, false, &mut bonus);
    while av != 0 && b != 0 {
        let (Some(src), Some(dst)) = (at(l, 0x23C, s), at(l, 0x1DC, d2)) else { break };
        if av < b {
            store_take(w, src, 2, av);
            legal_add(w, dst, 2, av);
            b -= av;
            st_add(w, gi, L3C, -av);
            st_add(w, gi, L38, -av);
            (d2, av) = dscan(w, 0x1DC, after(d2), 0, prop, &mut bonus);
        } else {
            store_take(w, src, 2, b);
            legal_add(w, dst, 2, b);
            av -= b;
            st_add(w, gi, L3C, -b);
            st_add(w, gi, L38, -b);
            (s, b) = scan(w, l, 0x23C, next(s), 0, Mode::Assign, &any, &mut |w, at| store_raw(w, at, 2));
            if av == 0 {
                (d2, av) = dscan(w, 0x1DC, after(d2), 0, prop, &mut bonus);
            }
        }
    }
}

/// 0x41B8A0: stolen goods (hundredths) from the stores to the legal businesses ([`legal_stolen_room`]), at once.
/// (The original divides `+0x30 / +0x2C` when the room is the larger and does not use the result.)
fn stolen_to_legal(w: &mut World, gi: usize, l: &Lists) {
    if st(w, gi, L2C) == 0 || st(w, gi, L30) == 0 {
        return;
    }
    let (mut d, mut a) = scan(w, l, 0x1DC, Some(0), 0, Mode::AssignNonZero, &any, &mut legal_stolen_room);
    if d.0.is_none() {
        return;
    }
    let (mut s, mut b) = scan(w, l, 0x23C, Some(0), 0, Mode::AssignNonZero, &any, &mut |w, at| store_raw(w, at, 1));
    if s.0.is_none() {
        return;
    }
    loop {
        let (Some(src), Some(dst)) = (at(l, 0x23C, s), at(l, 0x1DC, d)) else { break };
        if a < b {
            store_take(w, src, 1, a);
            legal_add(w, dst, 1, a);
            b -= a;
            st_add(w, gi, L30, -a);
            st_add(w, gi, L2C, -a);
            (d, a) = scan(w, l, 0x1DC, next(d), 0, Mode::Sum, &any, &mut legal_stolen_room);
        } else {
            legal_add(w, dst, 1, b);
            store_take(w, src, 1, b);
            a -= b;
            st_add(w, gi, L30, -b);
            st_add(w, gi, L2C, -b);
            (s, b) = scan(w, l, 0x23C, next(s), 0, Mode::Sum, &any, &mut |w, at| store_raw(w, at, 1));
            if a == 0 {
                // from the current legal business again
                (d, a) = scan(w, l, 0x1DC, d.0, 0, Mode::Sum, &any, &mut legal_stolen_room);
            }
        }
        if b == 0 || a == 0 {
            return;
        }
    }
}

/// 0x41A980: the liquor left in the distilleries (type 8, whole crates) to the stores ([`store_liquor_space`]), by
/// truck.
fn liquor_to_stores(w: &mut World, gi: usize, l: &Lists, run: &mut LedgerRun) {
    let (mut d, mut a) = scan(w, l, 0x23C, Some(0), 0, Mode::Sum, &any, &mut store_liquor_space);
    if d.0.is_none() {
        return;
    }
    let (mut s, mut b) = scan(w, l, 0x1FC, Some(0), 0, Mode::Sum, &of_type(8), &mut k2_liquor);
    if s.0.is_none() {
        return;
    }
    loop {
        let (Some(src), Some(dst)) = (at(l, 0x1FC, s), at(l, 0x23C, d)) else { break };
        if a < b {
            deliver(w, gi, src, dst, 0, a, run);
            k2_take(w, src, 0, a.wrapping_mul(100));
            b -= a;
            st_add(w, gi, L20, -a);
            (d, a) = scan(w, l, 0x23C, next(d), 0, Mode::Sum, &any, &mut store_liquor_space);
        } else {
            deliver(w, gi, src, dst, 0, b, run);
            k2_take(w, src, 0, b.wrapping_mul(100));
            a -= b;
            st_add(w, gi, L20, -b);
            (s, b) = scan(w, l, 0x1FC, next(s), 0, Mode::Sum, &of_type(8), &mut k2_liquor);
            if a == 0 {
                (d, a) = scan(w, l, 0x23C, next(d), 0, Mode::Sum, &any, &mut store_liquor_space);
            }
        }
        if a == 0 || b == 0 {
            return;
        }
    }
}

/// 0x41D4F0 (only with counterfeit in the printers, `+0x34`): the printers' whole crates (type 2) to the stores
/// ([`store_cf_space`], a negative space ends it), by truck; `+0x34 -= 100 n`, `+0x38 += 100 n`.
fn counterfeit_to_stores(w: &mut World, gi: usize, l: &Lists, run: &mut LedgerRun) {
    if st(w, gi, L34) == 0 {
        return;
    }
    let (mut s, mut b) = scan(w, l, 0x1FC, Some(0), 0, Mode::Assign, &of_type(2), &mut k2_cf_crates);
    if s.0.is_none() {
        return;
    }
    let (mut d, mut a) = scan(w, l, 0x23C, Some(0), 0, Mode::Assign, &any, &mut store_cf_space);
    if d.0.is_none() {
        return;
    }
    a = a.max(0);
    while a != 0 && b != 0 {
        let (Some(src), Some(dst)) = (at(l, 0x1FC, s), at(l, 0x23C, d)) else { break };
        if a < b {
            k2_take(w, src, 2, a.wrapping_mul(100));
            deliver(w, gi, src, dst, 2, a, run);
            b -= a;
            st_add(w, gi, L34, a.wrapping_mul(-100));
            st_add(w, gi, L38, a.wrapping_mul(100));
            (d, a) = scan(w, l, 0x23C, next(d), 0, Mode::Assign, &any, &mut store_cf_space);
        } else {
            k2_take(w, src, 2, b.wrapping_mul(100));
            deliver(w, gi, src, dst, 2, b, run);
            a -= b;
            st_add(w, gi, L34, b.wrapping_mul(-100));
            st_add(w, gi, L38, b.wrapping_mul(100));
            (s, b) = scan(w, l, 0x1FC, next(s), 0, Mode::Assign, &of_type(2), &mut k2_cf_crates);
            if a != 0 {
                continue;
            }
            (d, a) = scan(w, l, 0x23C, next(d), 0, Mode::Assign, &any, &mut store_cf_space);
        }
        a = a.max(0);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// GoodsLedger_dispatch 0x41FA80 -> Vehicle_dispatch 0x618A20
// ---------------------------------------------------------------------------------------------------------------

fn pos_of(p: &formats::save::objects::Pos) -> Pos {
    Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 }
}

fn sv_pos(p: Pos) -> formats::save::objects::Pos {
    formats::save::objects::Pos { x: p.x, y: p.y, f_4: p.sx as u8, f_5: p.sy as u8 }
}

fn vehicle(w: &World, id: ObjId) -> Option<&formats::save::objects::vehicle::Vehicle> {
    match &w.obj(id).data {
        ObjData::Truck(t) => Some(&t.base),
        ObjData::Car(c) => Some(&c.base),
        _ => None,
    }
}

fn vehicle_mut(w: &mut World, id: ObjId) -> Option<&mut formats::save::objects::vehicle::Vehicle> {
    match &mut w.obj_mut(id).data {
        ObjData::Truck(t) => Some(&mut t.base),
        ObjData::Car(c) => Some(&mut c.base),
        _ => None,
    }
}

/// The template index of a truck (3) or car (its model).
fn model(w: &World, id: ObjId) -> usize {
    match &w.obj(id).data {
        ObjData::Car(c) => usize::from(c.kind),
        _ => 3,
    }
}

/// 0x41FA80: every delivery of gang `gi`'s ledger, in order, gets `Vehicle_dispatch` 0x618A20(from, to, flags bit 2)
/// on its vehicle. The map's tile flags are kept as [`World::tile_marks`] (the week has no tick map).
fn dispatch(w: &mut World, gi: usize, run: &mut LedgerRun) {
    if w.gangs[gi].deliveries.is_empty() {
        return;
    }
    // run 60 b: the base includes the tile part of the vehicles removed so far this week (`vehicle_leave::week_map`),
    // as the tick applies them before these marks; without it a mark computed over a removed vehicle's lane count
    // put that count back on the tick's map (counts no vehicle holds, walkers waiting at the kerb for ever)
    let mut map = crate::tick::vehicle_leave::week_map(w);
    let before = map.flags2c_copy();
    let items: Vec<_> = w.gangs[gi].deliveries.iter().map(|d| (d.vehicle, [d.f_9, d.f_a], [d.f_b, d.f_c], d.bits_4 & 4 != 0)).collect();
    for (v, from, to, flag) in items {
        if v.index() >= w.objects.len() || w.is_removed(v) || vehicle(w, v).is_none() {
            run.stubs.push("delivery without a vehicle (the original calls through it)");
            continue;
        }
        vehicle_dispatch(w, &mut map, v, from, to, flag, run);
        run.dispatched += 1;
    }
    let (bw, bh) = (before.blocks_w as i32 * 5, before.blocks_h as i32 * 5);
    for y in 0..bh {
        for x in 0..bw {
            let (Some(a), Some(b)) = (before.tile(x, y), map.tile(x, y)) else { continue };
            if a.flags2c != b.flags2c {
                w.tile_marks.push(crate::police_car::TileMark { x: x as i16, y: y as i16, clear: a.flags2c & !b.flags2c, set: b.flags2c & !a.flags2c });
            }
        }
    }
}

/// The vehicle's `Vehicle_find_stop` 0x6161E0 near `dest` (avenue stop 1) with its own state and way-point queue
/// (the queue may be cut, as the original does).
fn find_stop(w: &mut World, map: &Map, id: ObjId, dest: Pos) -> crate::vehicle_route::Stop {
    use crate::tick::vehicle_run::{to_wp, unpack_158};
    let dirs = w.values.vehicle_templates.get(model(w, id) * 11).copied().unwrap_or(0);
    let v = vehicle(w, id).unwrap().clone();
    let here = pos_of(&v.base.pos);
    let mut q: Vec<_> = v.waypoints.iter().map(to_wp).collect();
    let n = q.len();
    let sv = crate::vehicle_route::StopVehicle {
        pos: here,
        heading: v.f_48[2],
        dirs,
        tile: map.tile(here.x.into(), here.y.into()),
        flags158: unpack_158(v.bits_158),
    };
    let s = crate::vehicle_route::find_stop(map, &mut w.rng, &mut q, &sv, dest, true);
    if q.len() != n || q.iter().zip(&v.waypoints).any(|(a, b)| b.f_08.is_some_and(|f| f != [a.b8, a.b9])) {
        let v = vehicle_mut(w, id).unwrap();
        v.waypoints.truncate(q.len());
        for (a, b) in q.iter().zip(v.waypoints.iter_mut()) {
            if b.f_08.is_some() {
                b.f_08 = Some([a.b8, a.b9]);
            }
        }
    }
    s
}

/// `Vehicle_dispatch` 0x618A20 (thiscall vehicle, (from x, from y, to x, to y, flag)):
/// 1. a vehicle off the map (`+4` = (−1, −1)) is placed near `from` by vt `+0x30` (truck 0x605FE0: `Vehicle_place_new`
///    0x610F50, speeds 3, facing); one on the map finds a stop near `from` (`+0x12C`) and gets vt `+0x34` (the
///    weekly reset 0x606100, [`crate::vehicle_week::vehicle_week`]: it stands at that stop);
/// 2. its drive plan `[+0x13C]` kind = 4;
/// 3. a stop near `to` → `+0x12C`, that tile's `+0x2C` gets 0x40 (0x60 for an owned vehicle, `+0x54` bit 2);
/// 4. with the flag (an export delivery) a kind-2 way-point at `to` (sub-tile 0x30, 0x30) goes to the queue's front;
/// 5. `+0x60` bit 7 cleared.
fn vehicle_dispatch(w: &mut World, map: &mut Map, id: ObjId, from: [u16; 2], to: [u16; 2], flag: bool, run: &mut LedgerRun) {
    use crate::tick::vehicle_run::{pack_60, unpack_54, unpack_60};
    let from_pos = Pos { x: (from[0] as i16), y: (from[1] as i16), sx: 0x30, sy: 0x30 };
    let to_pos = Pos { x: (to[0] as i16), y: (to[1] as i16), sx: 0x30, sy: 0x30 };
    let off = vehicle(w, id).is_some_and(|v| v.base.pos.x == -1 && v.base.pos.y == -1);
    if off {
        place_new(w, map, id, from_pos, run);
    } else {
        let s = find_stop(w, map, id, from_pos);
        if s.found != 0 {
            vehicle_mut(w, id).unwrap().pos = sv_pos(s.pos);
            if !crate::vehicle_week::vehicle_week(w, map, id) {
                run.stubs.push("dispatch: vehicle weekly branch not modelled");
            }
        }
    }
    match vehicle_mut(w, id).unwrap().drive_plan.as_mut() {
        Some(p) => p.kind = 4,
        None => run.stubs.push("dispatch: vehicle without a drive plan (the original writes through NULL)"),
    }
    let s = find_stop(w, map, id, to_pos);
    if s.found != 0 {
        let v = vehicle_mut(w, id).unwrap();
        v.pos = sv_pos(s.pos);
        let owned = unpack_54(v.b_0) & 4 != 0;
        if let Some(mut t) = map.tile_mut(s.pos.x.into(), s.pos.y.into()) {
            t.flags2c |= if owned { 0x60 } else { 0x40 };
        }
    }
    let v = vehicle_mut(w, id).unwrap();
    if flag {
        use formats::save::objects::vehicle::{Waypoint, WaypointHead};
        // `Waypoint_ctor` 0x5F2270 zeroes `+8..+0xF` (run 50 d decompile); 0x618A20 then writes kind 2, `+8` = 0 and the pos
        v.waypoints.insert(0, Waypoint { head: WaypointHead { pos: sv_pos(to_pos), kind: 2, f_0a: 0, f_0b: 0, f_0c: 0 }, f_08: Some([0, 0]) });
    }
    v.b_1 = pack_60(unpack_60(v.b_1) & !0x80);
}

/// The truck's vt `+0x30` 0x605FE0 at `at`: `Vehicle_place_new` 0x610F50 (the stop near `at` by the spiral, the lane
/// by street kind, the stop tile taken, `+0x80` = game `+0x16F4`++, `rand() % 7 == 0` → `+0x60` bit 7 when not owned)
/// with the speeds 3 and the facing ([`crate::new_city::populate::place_new_base`]).
fn place_new(w: &mut World, map: &mut Map, id: ObjId, at: Pos, run: &mut LedgerRun) {
    use crate::tick::vehicle_run::unpack_54;
    let m = model(w, id);
    let Some(tb) = w.values.vehicle_templates.get(m * 11..m * 11 + 11).map(|t| t.to_vec()) else {
        run.stubs.push("dispatch: no vehicle template");
        return;
    };
    let v = vehicle(w, id).unwrap().clone();
    let f54 = unpack_54(v.b_0);
    let stop_v = crate::vehicle_route::StopVehicle {
        pos: pos_of(&v.base.pos),
        heading: v.f_48[2],
        dirs: tb[0],
        tile: None,
        flags158: crate::tick::vehicle_run::unpack_158(v.bits_158),
    };
    let mut q: Vec<_> = v.waypoints.iter().map(crate::tick::vehicle_run::to_wp).collect();
    let s = crate::vehicle_route::find_stop(map, &mut w.rng, &mut q, &stop_v, at, true);
    let kind = map.tile(s.pos.x.into(), s.pos.y.into()).map_or(0xFF, |t| t.street_kind);
    let (heading, (sx, sy)) = crate::police_car::lane_by_street_kind(kind, tb[0], (s.pos.sx, s.pos.sy));
    if let Some(mut t) = map.tile_mut(s.pos.x.into(), s.pos.y.into()) {
        t.flags2c |= crate::map::flag2c::TAKEN;
    }
    let bit7 = w.rng.next() % 7 == 0 && f54 & 4 == 0;
    let truck = matches!(w.obj(id).data, ObjData::Truck(_));
    let start = crate::new_city::start_vehicles::VehicleStart {
        truck,
        sprite: v.base.f_0c,
        model: if truck { 0 } else { m as u8 },
        colour: ((f54 >> 3) & 0xF) as u8,
        building: None,
        spot: at,
        stop: s.pos,
        at: Pos { sx, sy, ..s.pos },
        heading,
        bit60_7: bit7,
    };
    // the part count of the sprite type (sprite table byte +8): from a vehicle of the same sprite in the World
    let n = w
        .objects
        .iter()
        .filter_map(|o| match &o.data {
            ObjData::Truck(t) if t.base.base.f_0c == v.base.f_0c && !t.base.list_a.is_empty() => Some(t.base.list_a.len()),
            ObjData::Car(c) if c.base.base.f_0c == v.base.f_0c && !c.base.list_a.is_empty() => Some(c.base.list_a.len()),
            _ => None,
        })
        .next()
        .unwrap_or(0);
    let counter = w.game.city.g_16f4;
    w.game.city.g_16f4 = counter.wrapping_add(1);
    if std::env::var_os("NG_TRACE_CARS").is_some() {
        eprintln!("GOODSCAR building={:?} counter={counter}", w.game.city.g_16f4);
    }
    let tables = crate::trig::Tables::build();
    let mut base = v;
    crate::new_city::populate::place_new_base(&mut base, map, &tables, &tb, &start, counter, n);
    *vehicle_mut(w, id).unwrap() = base;
    w.sync_game_id(id);
    w.tile_people.leave(id);
    w.tile_people.join(id, start.at.x, start.at.y);
}

// ---------------------------------------------------------------------------------------------------------------
// GoodsWeek 0x41E260: the storage passes (run 51 i)
// ---------------------------------------------------------------------------------------------------------------

/// 0x6288A0: stolen-goods space of a legal business in crates (stolen flag): capacity × 10 − [liquor flag]
/// crates(liquor) − crates(stolen).
fn legal_stolen_space(w: &World, at: At) -> i32 {
    k3(w, at).map_or(0, |t| {
        let (f, cap) = legal(w, t);
        if f[1] == 0 {
            return 0;
        }
        let mut used = if f[0] != 0 { up(t.w_64[0]) as u32 } else { 0 };
        used = used.wrapping_add(up(t.w_64[1]) as u32);
        (cap as u32 * 10).wrapping_sub(used) as i32
    })
}

/// One good of the building window's stock table: crates, space left in crates, value in dollars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stock {
    pub crates: i32,
    pub space: i32,
    pub value: i32,
}

/// The stock table of the building window (0x6B51C0) for liquor, stolen goods and counterfeit: a business lists the
/// goods it has or has room for, a store all three. `None` when there is nothing to list or the place has no stock.
/// Crates are rounded up; a hundredth of a crate is worth 1 (liquor 0x6285B0), 2 (stolen 0x628870) or 10
/// (counterfeit 0x628B40). The space of a kind-2 place does not ask for the consumer flag here (0x6EE570, 0x6EE5E0,
/// 0x6EE660).
pub fn window_stock(w: &World, at: (usize, usize)) -> Option<[Option<Stock>; 3]> {
    let (flags, cap, raw, is_store) = if let Some(t) = k3(w, at) {
        let (f, cap) = legal(w, t);
        ([f[0], f[1], f[2]], cap, t.w_64, false)
    } else if let Some(t) = k2(w, at) {
        let (f, cap) = illegal(w, t);
        ([f[0], f[1], f[2]], cap, [t.w_62[3], t.w_62[4], t.w_62[5]], false)
    } else {
        ([1; 3], store_cap(w), *store(w, at)?, true)
    };
    let crates = |g: usize| if flags[g] != 0 { up(raw[g]) } else { 0 };
    let table = [0usize, 1, 2].map(|g| {
        let space = match (flags[g], g) {
            (0, _) => 0,
            (_, 2) => cap - crates(2),
            _ => cap * 10 - crates(0) - crates(1),
        };
        (is_store || crates(g) != 0 || space != 0).then(|| Stock { crates: crates(g), space, value: if flags[g] != 0 { i32::from(raw[g]) * [1, 2, 10][g] } else { 0 } })
    });
    table.iter().any(Option::is_some).then_some(table)
}

/// 0x628B80: counterfeit space of a legal business in crates (counterfeit flag): capacity − crates(counterfeit).
fn legal_cf_space(w: &World, at: At) -> i32 {
    k3(w, at).map_or(0, |t| {
        let (f, cap) = legal(w, t);
        if f[2] == 0 {
            return 0;
        }
        (cap as u32).wrapping_sub(up(t.w_64[2]) as u32) as i32
    })
}

/// 0x6EE090: counterfeit space of a kind-2 business in crates (counterfeit and consumer flags): capacity −
/// crates(counterfeit).
fn k2_cf_space(w: &World, at: At) -> i32 {
    k2(w, at).map_or(0, |t| {
        let (f, cap) = illegal(w, t);
        if f[2] == 0 || f[4] == 0 {
            return 0;
        }
        (cap as u32).wrapping_sub(up(t.w_62[5]) as u32) as i32
    })
}

/// The crate adders of `GoodsWeek` (the delivery update's, `goods_delivery::goods_update`): stock `+= i16(n × 100)`;
/// kind 2 (0x6EDBC0 / 0x6EDEB0 / 0x6EE140) and kinds 3 / 5 / 9 (0x6286C0 / 0x628990 / 0x628C10) only when the
/// record deals in the good, kind 6 (0x52CC40 / 0x52CDC0 / 0x52CF20) always.
fn add_crates(w: &mut World, at: At, good: usize, n: i32) {
    let d = i32::from((n as i16).wrapping_mul(100));
    if let Some(f) = k2(w, at).map(|t| illegal(w, t).0[good]) {
        if f != 0 {
            if let Some(t) = k2_mut(w, at) {
                add16(&mut t.w_62[3 + good], d);
            }
        }
    } else if let Some(f) = k3(w, at).map(|t| legal(w, t).0[good]) {
        if f != 0 {
            if let Some(t) = k3_mut(w, at) {
                add16(&mut t.w_64[good], d);
            }
        }
    } else if let Some(s) = store_mut(w, at) {
        add16(&mut s[good], d);
    }
}

static FIX_G6: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Prevent a closed or otherwise ineligible building from receiving the previous allocation.
pub fn set_fix_g6(on: bool) {
    FIX_G6.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// What one `GoodsWeek` storage run carries from pass to pass: `v` = the register EDI (the amount of the last
/// building looked at; a pass starts with the previous pass's value), `rem` = what is left to store
/// (`[ESP + 0x10]`), `bonus` = the remainder of the proportional split (`[ESP + 0x1C]`).
struct Storage {
    gi: usize,
    fix_g6: bool,
    v: i32,
    rem: i32,
    bonus: i32,
}

/// How a storage pass walks its list (disassembly 0x41E260..0x41F152).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walk {
    /// The building's whole space; after a store the walk goes on at the next building and keeps `v`, so a building
    /// that does not qualify right after a store gets the same amount again (original behaviour, kept).
    Fill,
    /// As [`Walk::Fill`], but after a store the same building is looked at again (the legal list `+0x1DC` of the
    /// stolen and counterfeit passes).
    FillAgain,
    /// The share `total × space / sum` (+1 while the bonus lasts); `v` = 0 after each store.
    Share { total: i32, sum: i32 },
}

impl Storage {
    /// One pass over `list` for `good`: `space` of each building that qualifies (0x41FB70) and passes `filter`; a
    /// non-zero amount is stored (the crate adder) and taken from `rem` and from the pending counters `+0x40 + 4 good`
    /// / `+0x64 + 4 good` (the first one first).
    fn pass(
        &mut self,
        w: &mut World,
        list: &[Option<At>],
        good: usize,
        filter: &dyn Fn(&World, At) -> bool,
        space: &dyn Fn(&World, At) -> i32,
        walk: Walk,
    ) {
        let (first, second) = (ledger(0x40) + good, ledger(0x64) + good);
        let n = list.len();
        let mut i = 0;
        // a building looked at again for ever (a store that leaves room, `FillAgain`) would hang the original
        let mut guard = 0u32;
        while i < n {
            // 0x41E260 retains the previous allocation when the next slot fails
            // its eligibility test, even when the next pass is for another good.
            if self.fix_g6 {
                self.v = 0;
            }
            if let Some(at) = list[i] {
                if qualifies(w, at) && filter(w, at) {
                    let x = space(w, at);
                    self.v = match walk {
                        Walk::Share { total, sum } if x != 0 => {
                            let mut s = total.wrapping_mul(x) / sum;
                            if self.bonus != 0 {
                                self.bonus -= 1;
                                s += 1;
                            }
                            s
                        }
                        _ => x,
                    };
                }
            }
            if self.v == 0 {
                i += 1;
                continue;
            }
            // the store at building i
            if let Some(at) = list[i] {
                add_crates(w, at, good, self.v);
            }
            self.rem = self.rem.wrapping_sub(self.v);
            let st = &mut w.gangs[self.gi].stats;
            let p = st[first] as i32;
            if p == 0 {
                st[second] = (st[second] as i32).wrapping_sub(self.v) as u32;
            } else if self.v > p {
                st[first] = 0;
                self.v -= p;
                st[second] = (st[second] as i32).wrapping_sub(self.v) as u32;
            } else {
                st[first] = (p - self.v) as u32;
            }
            match walk {
                Walk::Share { .. } => {
                    self.v = 0;
                    i += 1;
                }
                Walk::Fill => i += 1,
                Walk::FillAgain => {
                    guard += 1;
                    if guard > 1000 {
                        i += 1;
                    }
                }
            }
        }
    }
}

#[test]
fn an_ineligible_slot_does_not_charge_the_previous_fill_again() {
    let Some(dir) = formats::test_game_dir() else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let tables = formats::tables::Tables::load(&dir).unwrap();
    let mut w = World::from_save(save, tables);
    let sites: Vec<_> = w.game.city.blocks.iter().enumerate().flat_map(|(bi, block)| {
        (0..block.tiles.len()).map(move |k| (bi, k))
    }).filter(|&at| k2(&w, at).is_some()).take(2).collect();
    let [open, closed] = sites[..] else { panic!("expected two illegal businesses") };
    let manager = w.gang(0).child_list("t1c")[0];
    for (bi, k) in [open, closed] {
        crate::tile_controller::set_controller(&mut w, bi, k, Some(manager));
        let TileBody::Kind2 { building, k2 } = &mut w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
        k2.b_54 = 12;
        k2.w_62[3] = 0;
        building.bits_38_a = 0;
        building.bits_38_b = if (bi, k) == open { crate::buildings::OPEN } else { 0 };
    }
    w.game.economy.illegal[12].b_50[0] = 1;
    assert!(qualifies(&w, open) && !qualifies(&w, closed));
    for (fix_g6, expected) in [(false, -5), (true, 0)] {
        let mut w = w.clone();
        w.gangs[0].stats[ledger(0x40)] = 5;
        w.gangs[0].stats[ledger(0x64)] = 0;
        let mut storage = Storage { gi: 0, fix_g6, v: 0, rem: 5, bonus: 0 };
        storage.pass(&mut w, &[Some(open), Some(closed)], 0, &any, &|_, _| 5, Walk::Fill);
        assert_eq!(storage.rem, expected);
        assert_eq!(w.gangs[0].stats[ledger(0x64)] as i32, expected);
        assert_eq!(k2(&w, open).unwrap().w_62[3], 500);
        assert_eq!(k2(&w, closed).unwrap().w_62[3], if fix_g6 { 0 } else { 500 });
    }
}

/// The storage passes of `GoodsWeek` 0x41E260 on gang `gi`'s ledger (after the deliveries were counted): the
/// pending goods (`+0x40 / +0x64` liquor, `+0x44 / +0x68` stolen, `+0x48 / +0x6C` counterfeit, in crates) go into
/// the gang's buildings. Per good, with `total` = both pending counters and `sum` = the room (nothing when either
/// is 0); `total < sum`: each building gets its share of `total`, else its whole space:
/// - liquor: `sum` = the liquor space (0x6EDAB0) of the speakeasies (kind-2 type 0x0C) of list `+0x1FC`; then, while
///   something is left, the stores `+0x23C` (whole space 0x52CB90);
/// - stolen: `sum` = `Goods_capacity_stolen` 0x41A640 (rooms in hundredths); the legal list `+0x1DC` (0x6288A0,
///   crates; whole: looked at again after each store), then the stores (0x52CD20);
/// - counterfeit: `sum` = `Goods_capacity_counterfeit` 0x41A860 (hundredths); list `+0x1FC` (0x6EE090, any type)
///   and then `+0x1DC` (0x628B80; whole: again after each store), then the stores (0x52CEA0).
///
/// A store takes its amount from what is left and from the pending counters (first one first; they can go
/// negative: the stores get their whole space, not what is left). The amount of the last building looked at
/// carries over into the next walk and pass (see [`Walk::Fill`]). Disassembly-read (run 51 i).
pub fn goods_week_storage(w: &mut World, gi: usize) {
    let t = &w.gangs[gi].tiles;
    let (a, b, c) = (t.tiles_1fc.clone(), t.tiles_1dc.clone(), t.tiles_23c.clone());
    let l = Lists {
        l1fc: a.iter().map(|&p| index(w, p)).collect(),
        l1dc: b.iter().map(|&p| index(w, p)).collect(),
        l23c: c.iter().map(|&p| index(w, p)).collect(),
    };
    let sum_of = |w: &World, list: &[Option<At>], f: &dyn Fn(&World, At) -> bool, v: &dyn Fn(&World, At) -> i32| {
        list.iter().flatten().filter(|&&at| qualifies(w, at) && f(w, at)).fold(0i32, |s, &at| s.wrapping_add(v(w, at)))
    };
    let total = |w: &World, good: usize| {
        (w.gangs[gi].stats[ledger(0x40) + good] as i32).wrapping_add(w.gangs[gi].stats[ledger(0x64) + good] as i32)
    };
    let cf_types = |w: &World, at: At| matches!(kind2_type(w, at), Some(1 | 4 | 6 | 7 | 9 | 11 | 12 | 14));
    let speak = of_type(0x0C);
    let mut s = Storage { gi, fix_g6: FIX_G6.load(std::sync::atomic::Ordering::Relaxed), v: 0, rem: 0, bonus: 0 };
    let walk = |s: &mut Storage, total: i32, sum: i32, again: bool| {
        if total < sum {
            s.bonus = sum.wrapping_rem(total);
            Walk::Share { total, sum }
        } else if again {
            Walk::FillAgain
        } else {
            Walk::Fill
        }
    };
    // liquor
    let tl = total(w, 0);
    if tl != 0 {
        s.rem = tl;
        let sum = sum_of(w, &l.l1fc, &speak, &k2_liquor_space);
        if sum != 0 {
            let wk = walk(&mut s, tl, sum, false);
            s.pass(w, &l.l1fc, 0, &speak, &k2_liquor_space, wk);
            if s.rem != 0 {
                s.pass(w, &l.l23c, 0, &any, &store_liquor_space, Walk::Fill);
            }
        }
    }
    // goods taken in the crime
    let ts = total(w, 1);
    if ts != 0 {
        s.rem = ts;
        let sum = sum_of(w, &l.l1fc, &cf_types, &k2_stolen_room).wrapping_add(sum_of(w, &l.l1dc, &any, &legal_stolen_room));
        if sum != 0 {
            let wk = walk(&mut s, ts, sum, true);
            s.pass(w, &l.l1dc, 1, &any, &legal_stolen_space, wk);
            if s.rem != 0 {
                s.pass(w, &l.l23c, 1, &any, &store_liquor_space, Walk::Fill);
            }
        }
    }
    // forged-goods case
    let tc = total(w, 2);
    if tc != 0 {
        s.rem = tc;
        let sum = sum_of(w, &l.l1fc, &cf_types, &k2_cf_room).wrapping_add(sum_of(w, &l.l1dc, &any, &legal_cf_room));
        if sum != 0 {
            let wk = walk(&mut s, tc, sum, false);
            s.pass(w, &l.l1fc, 2, &any, &k2_cf_space, wk);
            let wk2 = if wk == Walk::Fill { Walk::FillAgain } else { wk };
            s.pass(w, &l.l1dc, 2, &any, &legal_cf_space, wk2);
            if s.rem != 0 {
                s.pass(w, &l.l23c, 2, &any, &store_cf_space, Walk::Fill);
            }
        }
    }
}
