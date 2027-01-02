// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gang_net_worth` 0x6DD2A0 and the property values it adds up (docs/systems/net_worth.md), plus the per-gang
//! column of `History_week` 0x43B370 that needs it. No random numbers.
//!
//! Net worth = cash `+0x514`
//!   + value (tile virtual `+0xE0`) of every tile in the gang's lists `+0x1DC` (kinds 3/9), `+0x23C` (kind 6),
//!     `+0x25C` (kind 7) — **not** the second kind-3/9 list `+0x21C`
//!   + land price (0x6ED5A0 → 0x527530) of every tile in `+0x1FC` (kind 2)
//!   + for every lieutenant of `+0xFC` (only that list, not `+0x11C`): half the price of his weapons
//!     `+0x184..+0x198` and of his vehicles `+0x220`
//!   + half the price of the gang's weapons `+0x32C..+0x340` and vehicles `+0x19C`
//!   + half the price of the accountant's (`+0x488`, his `+0xAC`) and the lawyer's (`+0x48C`, his `+0xEC`) car.

use crate::business_week::{self as bw, Controller};
use crate::world::{ObjData, ObjId, World};
use formats::save::city::{Building, Kind3, TileBody};

/// The price table game `u16 +0x2542 + 2k`, set by the game constructor 0x650EE0 (gang_ai_goals.rs): six weapons,
/// then car model 0 (`+0x254E`), truck (`+0x2550`), car model 1 (`+0x2552`). No loader changes them (they are
/// not in any save chunk; run 48 d: the only stores to `+0x2542..+0x2553` in the exported decompile are the
/// constructor's, 0x650EE0).
pub const PRICES: [u16; 9] = [3000, 2000, 750, 750, 100, 500, 3000, 3000, 5000];

/// Value of a weapon stock of six `i32` counters (a lieutenant's `+0x184..+0x198`, the gang's `+0x32C..+0x340`),
/// each paired with its price as the original does: counter k × price `[0, 4, 3, 2, 1, 5][k]`, every product
/// halved on its own (C division, `i32 × u16` wrapping).
pub fn weapons_value(stock: [i32; 6]) -> i32 {
    const PRICE_OF: [usize; 6] = [0, 4, 3, 2, 1, 5];
    stock.iter().zip(PRICE_OF).fold(0i32, |s, (&n, p)| s.wrapping_add(n.wrapping_mul(i32::from(PRICES[p])) / 2))
}

/// A vehicle as the net worth sees it: its type byte `+0x0A` and, for a car, the model byte `+0x164`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    /// Type 0x0C.
    Truck,
    /// Type 0x0D with its model byte.
    Car(u8),
    /// Anything else (worth nothing).
    Other,
}

/// Half the price of a vehicle (`price >> 1`): truck `+0x2550`, car model 0 `+0x254E`, model 1 `+0x2552`, other
/// models and types 0.
pub fn vehicle_value(v: VehicleKind) -> i32 {
    match v {
        VehicleKind::Truck => i32::from(PRICES[7] >> 1),
        VehicleKind::Car(0) => i32::from(PRICES[6] >> 1),
        VehicleKind::Car(1) => i32::from(PRICES[8] >> 1),
        _ => 0,
    }
}

/// 0x527530 (the base value of any building, virtual `+0xE0` of kinds 1, 8, 10): `cell × 6 / 5` with `cell` =
/// first `i16` of the row of the Empty Land Cost table (game `+0x9F8`) for the land value of the tile's block.
pub fn land_price(row0: i16) -> i32 {
    i32::from(row0) * 6 / 5
}

/// Virtual `+0xE0` of kind 6 (0x52C8D0), `land` = block land value, `closed` = virtual `+0xDC` (bit 4 of `+0x28`).
pub fn kind6_value(land: u8, closed: bool) -> i32 {
    let i = u32::from(land >> 4) * 5 + 75;
    let base = i * 400 / 15;
    if closed {
        ((base * 3 + 6000) >> 2) as i32
    } else {
        (base + 2000) as i32
    }
}

/// Virtual `+0xE0` of kind 7 (0x55EBF0).
pub fn kind7_value(land: u8, closed: bool) -> i32 {
    let u = (u32::from(land >> 4) * 4 + 60) * 125;
    if closed {
        (((u / 15) * 3 + 1500) >> 2) as i32
    } else {
        (u / 15 + 500) as i32
    }
}

/// Inputs of 0x627DE0 (the earning value of a legal business, kinds 3/9).
#[derive(Debug, Clone, Copy)]
pub struct LegalValueIn {
    /// Tile `i16 +0x56` (last week's profit) before the call.
    pub profit_56: i16,
    /// `LegalBusiness_income(L', 1)` and `LegalBusiness_costs(L')` at `L' = (record +0x36 + record +0x37) >> 1`.
    pub income: i16,
    pub costs: i16,
    /// Business type `+0x44` (type 9 is valued at 8 × the land price).
    pub business: u8,
    /// Record `+0x40` (size).
    pub size: u8,
    /// 0x527530 of the tile.
    pub land_price: i32,
}

/// 0x627DE0: `max((profit_56 + 2 × (i16)(income − costs)) × 3, floor)`, `floor` = 8 × land price for business type
/// 9, else size × land price. (The original computes income and costs into the tile and puts the old `+0x5C` /
/// `+0x5E` back, leaving `+0x56 = old +0x5C − old +0x5E`; see [`legal_tile_value`].)
pub fn legal_value(i: &LegalValueIn) -> i32 {
    let p = i.income.wrapping_sub(i.costs);
    let v = (i32::from(i.profit_56) + i32::from(p) * 2) * 3;
    let floor = if i.business == 9 { i.land_price.wrapping_mul(8) } else { i32::from(i.size).wrapping_mul(i.land_price) };
    v.max(floor)
}

/// Virtual `+0xE0` of kinds 3/9 (0x626CA0): state 3 → the land price; else 0x627DE0, × 6 / 5 unless closed.
pub fn kind3_value(state: u8, closed: bool, legal: i32, land_price: i32) -> i32 {
    if state & 7 == 3 {
        land_price
    } else if closed {
        legal
    } else {
        legal.wrapping_mul(6) / 5
    }
}

/// Counts of what the World adapter met (for reports and tests).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetWorthParts {
    pub cash: i32,
    pub legal: i32,
    pub kind6: i32,
    pub kind7: i32,
    pub illegal: i32,
    pub lieutenants: i32,
    pub gang_stock: i32,
    pub advisors: i32,
    /// List entries whose tile could not be found or has an unexpected kind (valued 0).
    pub unknown_tiles: u32,
    /// Linked business parts in `+0x1DC` valued through their anchor.
    pub linked_parts: u32,
    /// Legal records with `+0x64 == 0` (the original would divide by zero; valued with income 0).
    pub div_zero: u32,
}

impl NetWorthParts {
    pub fn total(&self) -> i32 {
        [self.cash, self.legal, self.kind6, self.kind7, self.illegal, self.lieutenants, self.gang_stock, self.advisors]
            .iter()
            .fold(0i32, |s, &v| s.wrapping_add(v))
    }
}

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

/// (tile x, tile y) → (block, tile index), as `Map_tile_at` 0x664D50 (run 34 AC: not by the tiles' position bytes).
fn tile_index(w: &World) -> crate::week::TilePositions {
    crate::week::tile_positions(w)
}

/// Land value byte `+0x68` of the block holding tile (x, y).
fn block_land(w: &World, x: u16, y: u16) -> u8 {
    let bw = w.game.city.blocks_w as usize;
    w.game.city.blocks.get(usize::from(y / 5) * bw + usize::from(x / 5)).map_or(0, |b| b.b_68)
}

pub(crate) fn tile_land_price(w: &World, x: u16, y: u16) -> i32 {
    let land = block_land(w, x, y);
    let row0 = w.game.economy.empty_land_cost.get(usize::from(land >> 4)).and_then(|r| r.first()).copied().unwrap_or(0);
    land_price(row0)
}

/// Virtual `+0xE0` of a kind-3/9 tile at (bi, k): 0x626CA0 with 0x627DE0, including its side effect
/// `+0x56 = +0x5C − +0x5E` (old values). `ctrl` / `share` = the tile's controller as `LegalBusiness_income` /
/// `_costs` see it.
pub fn legal_tile_value(
    w: &mut World,
    bi: usize,
    k: usize,
    ctrl: Controller,
    has_owner: bool,
    share: i16,
    parts: &mut NetWorthParts,
) -> i32 {
    legal_tile_value_with(w, bi, k, ctrl, has_owner, share, parts, false)
}

/// [`legal_tile_value`], with `kind5` = a kind-5 tile gets the value too (as its vtable does).
#[allow(clippy::too_many_arguments)]
pub fn legal_tile_value_with(
    w: &mut World,
    bi: usize,
    k: usize,
    ctrl: Controller,
    has_owner: bool,
    share: i16,
    parts: &mut NetWorthParts,
    kind5: bool,
) -> i32 {
    let t = &w.game.city.blocks[bi].tiles[k];
    let (x, y) = (t.base.b_4, t.base.b_5);
    let lp = tile_land_price(w, x, y);
    let building = match &t.body {
        TileBody::Kind3 { building, .. } | TileBody::Kind9 { building, .. } => building,
        // kind 5 (vtable 0x77E140) has the same vt +0xE0 0x626CA0; only the building window asks for it here
        // (run 49 d3), the AI's `tile_value` keeps 0 (gang AI, not changed in this sweep)
        TileBody::Kind5 { building, .. } if kind5 => building,
        _ => return 0,
    };
    let state = building.bits_38_a & 7;
    // Virtual +0xDC = `Building_is_closed` 0x527520 `(+0x28 & 0x10) >> 4`; the saved byte `bits_28` is +0x28 bits
    // 0..7 as is (reader 0x5241B0; run 48 d).
    let closed = building.bits_28 & 0x10 != 0;
    if state == 3 {
        return kind3_value(state, closed, 0, lp);
    }
    match legal_earning_value(w, bi, k, ctrl, has_owner, share, parts) {
        Some(v) => kind3_value(state, closed, v, lp),
        None => 0,
    }
}

/// `LegalBusiness_earning_value` 0x627DE0 of the kind-3 / 5 / 9 tile at (bi, k) (also called by the damage of a
/// legal business 0x627F90), with its side effect `+0x56 = old +0x5C − old +0x5E`. `None` for another tile body
/// or an unknown business type (counted in `parts.unknown_tiles`).
pub fn legal_earning_value(
    w: &mut World,
    bi: usize,
    k: usize,
    ctrl: Controller,
    has_owner: bool,
    share: i16,
    parts: &mut NetWorthParts,
) -> Option<i32> {
    let t = &w.game.city.blocks[bi].tiles[k];
    let (x, y) = (t.base.b_4, t.base.b_5);
    let lp = tile_land_price(w, x, y);
    let (building, k3): (&Building, &Kind3) = match &t.body {
        TileBody::Kind3 { building, k3 } | TileBody::Kind5 { building, k3, .. } | TileBody::Kind9 { building, k3, .. } => {
            (building, k3)
        }
        _ => return None,
    };
    let state = building.bits_38_a & 7;
    let e = &w.game.economy;
    let Some(r) = e.businesses.get(usize::from(k3.b_44)) else {
        parts.unknown_tiles += 1;
        return None;
    };
    let l = ((u32::from(r.lv_min) + u32::from(r.lv_max)) >> 1) as u8;
    let cell = |t: &[Vec<i16>], col: u8| t.get(usize::from(l >> 4)).and_then(|row| row.get(usize::from(col))).copied().unwrap_or(0);
    let div = r.i_58[3] as i32;
    let income = if div == 0 {
        parts.div_zero += 1;
        0
    } else {
        let li = bw::LegalIncomeIn {
            land_income: cell(&e.income_groups, r.profit_group),
            size: k3.b_4c,
            mult: r.i_58[0] as i32,
            div,
            add: r.b_3c[8],
            econ_pct: e.e_6c,
            stock68: k3.w_64[2],
            stock66: k3.w_64[1],
        };
        let active = bw::income_active(state, building.bits_38_b, ctrl);
        bw::legal_income(active, true, ctrl, &li).income
    };
    let costs = bw::legal_costs(ctrl, has_owner, cell(&e.running_costs, r.b_3c[9]), r.b_3c[6], state, share, &e.market_share);
    let li = LegalValueIn { profit_56: k3.w_56 as i16, income, costs, business: k3.b_44, size: r.b_3c[4], land_price: lp };
    let v = legal_value(&li);
    let new_56 = k3.w_58[2].wrapping_sub(k3.w_58[3]);
    // run 82 aj: written only when it changes (a write moves the block's version: the shared map then copies the
    // block's tiles again at its next request; the gang AI's price scans value hundreds of businesses per call)
    if k3.w_56 == new_56 {
        return Some(v);
    }
    match &mut w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => k3.w_56 = new_56,
        _ => {}
    }
    Some(v)
}

fn vehicle_kind(w: &World, id: ObjId) -> VehicleKind {
    match &w.obj(id).data {
        ObjData::Truck(_) => VehicleKind::Truck,
        ObjData::Car(c) => VehicleKind::Car(c.kind),
        _ => VehicleKind::Other,
    }
}

fn vehicles_value(w: &World, ids: &[ObjId]) -> i32 {
    ids.iter().fold(0i32, |s, &v| s.wrapping_add(vehicle_value(vehicle_kind(w, v))))
}

/// The controller of a tile as the business functions see it (provided by `sim::week`).
pub type CtrlOf<'a> = &'a dyn Fn(&World, usize, usize) -> (Controller, bool, i16);

/// `Gang_net_worth` 0x6DD2A0 of gang slot `i` on the World. Mutates the kind-3/9 tiles' `+0x56` like the original.
/// `ctrl_of(w, block, tile)` gives (controller, has owner, record share) for the legal-business formulas.
pub fn gang_net_worth(w: &mut World, i: usize, ctrl_of: CtrlOf) -> NetWorthParts {
    let mut p = NetWorthParts::default();
    let boss = w.gangs[i].boss;
    let ObjData::Gang(g) = &w.obj(boss).data else { return p };
    p.cash = g.cash as i32;
    let stock = [g.stock_weapon10, g.stock_weapon9, g.stock_weapon2, g.stock_weapon1, g.stock_weapon3, g.stock_explosives].map(|v| v as i32);
    let pos = tile_index(w);
    let tiles = w.gangs[i].tiles.clone();
    // +0x1DC: kinds 3/9.
    for t in &tiles.tiles_1dc {
        let Some((bi, k)) = pos.get(&(u16::from(t[0]), u16::from(t[1]))) else {
            p.unknown_tiles += 1;
            continue;
        };
        // A construction order can put a part in the property list. Its value virtual (0x6B77C0)
        // forwards to the anchor, including the controller lookup and the profit cache write.
        let (ab, ak) = crate::tile_sale::virtual_tile(w, bi, k);
        if (ab, ak) != (bi, k) {
            p.linked_parts += 1;
        }
        let v = match w.game.city.blocks[ab].tiles[ak].kind {
            3 | 9 => {
                let (c, owner, share) = ctrl_of(w, ab, ak);
                legal_tile_value(w, ab, ak, c, owner, share, &mut p)
            }
            _ => other_value(w, ab, ak, &mut p),
        };
        p.legal = p.legal.wrapping_add(v);
    }
    for t in &tiles.tiles_23c {
        let v = match pos.get(&(u16::from(t[0]), u16::from(t[1]))) {
            Some((bi, k)) => other_value(w, bi, k, &mut p),
            None => {
                p.unknown_tiles += 1;
                0
            }
        };
        p.kind6 = p.kind6.wrapping_add(v);
    }
    for t in &tiles.tiles_25c {
        let v = match pos.get(&(u16::from(t[0]), u16::from(t[1]))) {
            Some((bi, k)) => other_value(w, bi, k, &mut p),
            None => {
                p.unknown_tiles += 1;
                0
            }
        };
        p.kind7 = p.kind7.wrapping_add(v);
    }
    // +0x1FC: 0x6ED5A0 = the land price, whatever the kind.
    for t in &tiles.tiles_1fc {
        p.illegal = p.illegal.wrapping_add(tile_land_price(w, u16::from(t[0]), u16::from(t[1])));
    }
    let gang = w.obj(boss);
    for &l in gang.child_list("t1f_a") {
        if let ObjData::T1F(f) = &w.obj(l).data {
            let s = [f.f_184, f.f_188, f.f_18c, f.f_190, f.f_194, f.f_198].map(|v| v as i32);
            p.lieutenants = p.lieutenants.wrapping_add(weapons_value(s));
        }
        p.lieutenants = p.lieutenants.wrapping_add(vehicles_value(w, w.obj(l).child_list("vehicles")));
    }
    p.gang_stock = weapons_value(stock).wrapping_add(vehicles_value(w, gang.child_list("vehicles")));
    for adv in ["t1a", "t1b"] {
        for &a in gang.child_list(adv) {
            p.advisors = p.advisors.wrapping_add(vehicles_value(w, w.obj(a).child_list("vehicle")));
        }
    }
    p
}

/// Virtual `+0xE0` of a tile that is not a legal business.
fn other_value(w: &World, bi: usize, k: usize, p: &mut NetWorthParts) -> i32 {
    let t = &w.game.city.blocks[bi].tiles[k];
    let (x, y) = (t.base.b_4, t.base.b_5);
    let land = block_land(w, x, y);
    let closed = building(&t.body).is_some_and(|b| b.bits_28 & 0x10 != 0);
    match t.kind {
        6 => kind6_value(land, closed),
        7 => kind7_value(land, closed),
        // kinds 1, 8, 10 (0x527530) and 2 (0x6ED570: 0x527530 either way).
        1 | 2 | 8 | 10 => tile_land_price(w, x, y),
        _ => {
            p.unknown_tiles += 1;
            0
        }
    }
}

/// `Gang_avg_9c` 0x43B990: average (C division) of byte `+0x9C` over the gang's hoods `+0x13C`, `+0x15C`; each
/// lieutenant of `+0xFC` and `+0x11C` with his lists `+0x1A0`, `+0x1E0` and his gangsters `+0x1C0` with their
/// `+0x114` hoods; and the gang's gangsters `+0x1BC` (not their hoods). The boss and the advisors are not counted.
pub fn gang_avg_9c(w: &World, gang: ObjId) -> i32 {
    let (mut sum, mut n) = (0i32, 0i32);
    let mut add = |id: ObjId| {
        if let Some(h) = w.obj(id).data.hood_base() {
            sum += i32::from(h.loyalty);
            n += 1;
        }
    };
    let g = w.obj(gang);
    for f in ["hoods_a", "hoods_b"] {
        g.child_list(f).iter().for_each(|&h| add(h));
    }
    for f in ["t1f_a", "t1f_b"] {
        for &l in g.child_list(f) {
            add(l);
            let lo = w.obj(l);
            lo.child_list("hoods_a").iter().for_each(|&h| add(h));
            lo.child_list("hoods_b").iter().for_each(|&h| add(h));
            for &c in lo.child_list("type1c") {
                add(c);
                w.obj(c).child_list("hoods").iter().for_each(|&h| add(h));
            }
        }
    }
    g.child_list("t1c").iter().for_each(|&c| add(c));
    if n != 0 {
        sum / n
    } else {
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn net_worth_values_a_linked_business_at_its_anchor() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables);
        let (block, part, anchor) = w.game.city.blocks.iter().enumerate().find_map(|(bi, b)| {
            b.tiles.iter().enumerate().find_map(|(k, t)| {
                let (_, anchor) = crate::tile_sale::virtual_tile(&w, bi, k);
                (matches!(t.kind, 3 | 9) && k != anchor).then_some((bi, k, anchor))
            })
        }).expect("multi-tile business");
        // Isolate last week's profit in the valuation. Old income and costs also make the cache write observable.
        let e = &mut w.game.economy;
        let record = &mut e.businesses[0];
        record.lv_min = 0;
        record.lv_max = 0;
        record.i_58[0] = 0;
        record.i_58[3] = 1;
        record.b_3c[4] = 0;
        record.b_3c[6] = 0;
        record.b_3c[8] = 0;
        record.b_3c[9] = 0;
        e.running_costs[0][0] = 0;
        for (k, profit) in [(part, 10), (anchor, 1000)] {
            match &mut w.game.city.blocks[block].tiles[k].body {
                TileBody::Kind3 { building, k3 } | TileBody::Kind9 { building, k3, .. } => {
                    building.bits_28 |= 0x10;
                    building.bits_38_a = 0;
                    k3.b_44 = 0;
                    k3.w_56 = profit;
                    k3.w_58[2] = 80;
                    k3.w_58[3] = 25;
                }
                _ => panic!("expected business tiles"),
            }
        }
        let entry = crate::tile_controller::list_pos(&w, block, part);
        w.gangs[0].tiles.tiles_1dc = vec![entry];
        let worth = crate::week::net_worth(&mut w, 0);
        assert_eq!(worth.linked_parts, 1);
        assert_eq!(worth.legal, 3000);
        for (k, expected) in [(part, 10), (anchor, 55)] {
            match &w.game.city.blocks[block].tiles[k].body {
                TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } => assert_eq!(k3.w_56, expected),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn values() {
        assert_eq!(weapons_value([1, 1, 1, 1, 1, 1]), 1500 + 50 + 375 + 375 + 1000 + 250);
        assert_eq!(weapons_value([-1, 0, 0, 0, 0, 0]), -1500);
        assert_eq!(vehicle_value(VehicleKind::Car(1)), 2500);
        assert_eq!(vehicle_value(VehicleKind::Car(2)), 0);
        assert_eq!(land_price(-7), -8);
        assert_eq!(kind6_value(0, false), 4000);
        assert_eq!(kind6_value(0xF0, true), ((150 * 400 / 15) * 3 + 6000) >> 2);
        assert_eq!(kind7_value(0x30, false), 72 * 125 / 15 + 500);
        let li = LegalValueIn { profit_56: 100, income: 50, costs: 80, business: 2, size: 3, land_price: 10 };
        assert_eq!(legal_value(&li), (100 - 60) * 3);
        assert_eq!(kind3_value(0, false, 125, 9), 150);
        assert_eq!(kind3_value(3, false, 125, 9), 9);
    }
}
