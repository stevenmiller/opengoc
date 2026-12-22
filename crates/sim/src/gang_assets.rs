// SPDX-License-Identifier: GPL-3.0-or-later
//! The upkeep steps of the AI goal Assets (41, `GangGoal_assets` 0x4B3C50, docs/systems/gang_ai_handlers9.md
//! "Follow-up 4") that run on the World: the reporter / religious bribe prices and people list, the business
//! open / close step `GangAssets_run_businesses` 0x4B5AF0 with its virtuals, and the wage step `GangAssets_wages`
//! 0x4B4D40.
//!
//! Verified: goldens `run9_assets_price` (vt `+0x64` of types 0x18 / 0x23) and `run9_assets_wages` (0x4B4D40),
//! crates/sim/tests/run9_assets.rs, emulator oracle `tools/run9_assets_cases.py price|wages`.

use crate::gang_ai_handlers9::{AssetsPerson, RunBusiness};
use crate::world::{Class, ObjData, ObjId, Ref, World};
use formats::save::city::TileBody;
use formats::tables::constants::Constants;

// ---------------------------------------------------------------------------------------------------------------
// Bribe prices and the people of the bribe step

/// Vt `+0x64(g)` of type 0x18 (0x469250, the religious leader):
/// `attitude × RELIGIOUS_LEADER_BRIBE_MULTIPLIER / 255 + RELIGIOUS_LEADER_BRIBE_BASE` (C division).
pub fn religious_price(attitude: u8, c: &Constants) -> i32 {
    bribe_price(attitude, c.religious_leader_bribe_multiplier, c.religious_leader_bribe_base)
}

/// Vt `+0x64(g)` of type 0x23 (0x702F30, the reporter): the same with REPORTER_BRIBE_MULTIPLIER / _BASE.
pub fn reporter_price(attitude: u8, c: &Constants) -> i32 {
    bribe_price(attitude, c.reporter_bribe_multiplier, c.reporter_bribe_base)
}

/// `attitude × mult / 255 + base` (`imul`, `idiv` truncating, then `add`).
pub fn bribe_price(attitude: u8, mult: i32, base: i32) -> i32 {
    (i32::from(attitude).wrapping_mul(mult) / 0xFF).wrapping_add(base)
}

/// `Actor_attitude` 0x5A4400 of a person towards gang index `g` (128 for g > 3 or a non-actor).
pub fn attitude(w: &World, p: ObjId, g: usize) -> u8 {
    match w.obj(p).data.actor() {
        Some(a) if g < crate::gang_slots::MAX_GANGS => crate::election::attitude(a.hostility[g], a.fear[g]),
        _ => 128,
    }
}

fn pos6(p: &formats::save::objects::Pos) -> [u8; 6] {
    let (x, y) = (p.x.to_le_bytes(), p.y.to_le_bytes());
    [x[0], x[1], y[0], y[1], p.f_4, p.f_5]
}

/// The people of Assets' bribe step for gang index `g`: game list `+0x44` (`lists.t23`; place `+0xCC`), then the
/// type-0x18 people of list `+0x04` (`lists.residents`; place `+0x70`) not already listed. Tag = the `ObjId`
/// index (`h3.targets` convention); hostility = `Actor_hostility` byte `+0x18 + g`; price = vt `+0x64(g)`.
/// List `+0x44` holds only type 0x23 in the World; the original reads any type there, but the list is filled only
/// by `Person23_ctor` (new city step 13) and saved as type-0x23 records (chunk 5), so it is type 0x23 there too
/// (run 49 c3, code-read).
pub fn assets_people(w: &World, g: usize) -> Vec<AssetsPerson> {
    let c = &w.tables.constants;
    let mut out: Vec<AssetsPerson> = vec![];
    let host = |p: ObjId| w.obj(p).data.actor().map_or(0, |a| if g < crate::gang_slots::MAX_GANGS { a.hostility[g] } else { 0 });
    for &p in &w.lists.t23 {
        if w.is_removed(p) {
            continue;
        }
        let ObjData::T23(t) = &w.obj(p).data else { continue };
        out.push(AssetsPerson { tag: p.0, kind: 0x23, pos: pos6(&t.pos), hostility: host(p), price: reporter_price(attitude(w, p, g), c) });
    }
    for &p in &w.lists.residents {
        if w.is_removed(p) || out.iter().any(|q| q.tag == p.0) {
            continue;
        }
        let ObjData::T18(t) = &w.obj(p).data else { continue };
        out.push(AssetsPerson { tag: p.0, kind: 0x18, pos: pos6(&t.pos_70), hostility: host(p), price: religious_price(attitude(w, p, g), c) });
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// Run businesses on the World

pub(crate) fn tile_at(w: &World, x: i32, y: i32) -> Option<(usize, usize)> {
    if !w.tile_exists(x as i16, y as i16) {
        return None;
    }
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = (x as usize, y as usize);
    Some(((y / 5) * bw + x / 5, (y % 5) * 5 + x % 5))
}

fn controller(w: &World, bi: usize, k: usize) -> Option<ObjId> {
    w.tile_links
        .find(bi, k)
        .and_then(|t| t.f_2c.obj())
        .filter(|&o| o.index() < w.objects.len() && !w.is_removed(o))
}

fn building(b: &TileBody) -> Option<&formats::save::city::Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

fn building_mut(b: &mut TileBody) -> Option<&mut formats::save::city::Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

/// Flag word (vt `+0x88`, `BuildingTile_flags`: `+0x38` bits 3..13 = `bits_38_b`).
fn flags(w: &World, bi: usize, k: usize) -> u32 {
    building(&w.game.city.blocks[bi].tiles[k].body).map_or(0, |b| u32::from(b.bits_38_b))
}

fn set_flags(w: &mut World, bi: usize, k: usize, v: u32) {
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        b.bits_38_b = (v & 0x7FF) as u16;
    }
}

/// The inputs of `IllegalBusiness_profit_estimate` 0x6EC840.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EstimateIn {
    /// `i32 +0x64` of the **legal** record (game `+0x9E0`)[`t`] — indexed with the illegal type `t` = tile
    /// `+0x54` (emulator-verified; `Economy::businesses[t].i_58[3]`, "NP").
    pub np: i32,
    /// Income cell (game `+0x9F0`)[land `>> 4`][illegal record `+0x41`] (`income_groups[land >> 4][b_41[0]]`).
    pub income: i16,
    /// `IllegalProfit_lookup` 0x4FB880(`t`): profit cell [`+0x42` × rows + min(`+0x6C >> 6`, rows − 1)].
    pub profit: i32,
    /// The controller's type byte (`None` = no controller) and skills `+0xAF` / `+0xB5` (business, `skills[3]` /
    /// `[9]`).
    pub controller: Option<u8>,
    pub skills: [u8; 2],
}

/// 0x6EC840's formula: 0 when `np` is 0 or the controller is no gangster (0x1C); else `(skill +0xAF + skill +0xB5)
/// × profit × income / 6300` (i32, wrapping products, truncating division), which the caller also **adds** to the
/// gangster's `+0x138`. Emulator golden `run9_export2::run9_export2_estimate`.
pub fn profit_estimate(e: &EstimateIn) -> i32 {
    estimate_with(e, false).unwrap_or(0)
}

static FIX_GA25: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Opt into evaluating an illegal business independently of the legal record at the same index.
pub fn set_fix_ga25(on: bool) {
    FIX_GA25.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn estimate_with(e: &EstimateIn, fix: bool) -> Option<i32> {
    if (!fix && e.np == 0) || e.controller != Some(0x1C) {
        return None;
    }
    let s = i32::from(e.skills[0]) + i32::from(e.skills[1]);
    Some(s.wrapping_mul(e.profit).wrapping_mul(i32::from(e.income)) / 0x189C)
}

/// `IllegalBusiness_profit_estimate` 0x6EC840 on the kind-2 / 4 tile (bi, k) ([`profit_estimate`]): `t` = tile
/// `+0x54`, the gate is the legal record `businesses[t]` `+0x64` (the full `i32` is saved), the income cell is
/// `income_groups[land >> 4][illegal[t].b_41[0]]` (block `+0x68` land), the profit cell as `Illegal_business_week`.
/// Returns the estimate and the gangster to credit (`+0x138`).
pub fn illegal_profit_estimate(w: &World, bi: usize, k: usize) -> (i32, Option<ObjId>) {
    let e = &w.game.economy;
    let t = match &w.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.b_54,
        _ => return (0, None),
    };
    let Some(r) = e.illegal.get(usize::from(t)) else { return (0, None) };
    let np = e.businesses.get(usize::from(t)).map_or(0, |b| b.i_58[3] as i32);
    let land = w.game.city.blocks[bi].b_68;
    let income = e.income_groups.get(usize::from(land >> 4)).and_then(|row| row.get(usize::from(r.b_41[0]))).copied().unwrap_or(0);
    let rows = e.profit_rows as i32;
    // run 82 ae, FL2: the count / the area on a Fan large city
    let idx = i32::from(r.b_41[1]) * rows + w.map_size().illegal_column(r.u_6c).min(rows - 1);
    let profit = e.profit.get(idx.max(0) as usize).copied().unwrap_or(0) as i32;
    let c = controller(w, bi, k);
    let (ty, skills) = match c.map(|c| &w.obj(c).data) {
        Some(ObjData::T1C(h)) => (Some(0x1C), [h.base.skills[3], h.base.skills[9]]),
        Some(d) => (Some(d.entity().map_or(0, |e| e.kind)), [0, 0]),
        None => (None, [0, 0]),
    };
    let input = EstimateIn { np, income, profit, controller: ty, skills };
    match estimate_with(&input, FIX_GA25.load(std::sync::atomic::Ordering::Relaxed)) {
        Some(value) => (value, c),
        None => (0, None),
    }
}

#[test]
fn illegal_estimates_can_ignore_an_unrelated_legal_record() {
    let mut input = EstimateIn { np: 0, income: 210, profit: 30, controller: Some(0x1C), skills: [20, 10] };
    assert_eq!(estimate_with(&input, false), None);
    assert_eq!(estimate_with(&input, true), Some(30));
    input.np = 1;
    assert_eq!(estimate_with(&input, false), estimate_with(&input, true));
    input.controller = None;
    assert_eq!(estimate_with(&input, true), None);
    input.controller = Some(0x1E);
    assert_eq!(estimate_with(&input, true), None);
}

/// Close of a business (legal vt `+0x120` 0x627F10, kind 2 0x6ED950 — the same code): flag 0x100 cleared; a
/// gangster (0x1C) controller gets `+0x150` bit 0 cleared and the tile's controller becomes his `+0x74` (vt `+0xAC`,
/// `Tile_set_controller`).
fn close_business(w: &mut World, bi: usize, k: usize) {
    let f = flags(w, bi, k);
    set_flags(w, bi, k, f & !0x100);
    if let Some(c) = controller(w, bi, k) {
        if w.obj(c).class == Class::T1C {
            if let ObjData::T1C(t) = &mut w.obj_mut(c).data {
                t.b_0 &= !1;
            }
            let to = w.obj(c).link("+0x74").and_then(Ref::obj);
            crate::tile_controller::set_controller(w, bi, k, to);
        }
    }
}

/// Open (legal vt `+0x124` 0x627F70, kind 2 0x6ED9B0): flag 0x100 set.
fn open_business(w: &mut World, bi: usize, k: usize) {
    let f = flags(w, bi, k);
    set_flags(w, bi, k, f | 0x100);
}

/// `GangAssets_run_businesses` 0x4B5AF0 on the World for gang `gi`: [`crate::gang_ai_handlers9::run_businesses`]
/// on the legal list `+0x1DC` (profit = vt `+0x154` = 0x626D90 = tile `i16 +0x56`; kinds 3 / 5 / 9) and the
/// kind-2 list `+0x1FC` (profit [`illegal_profit_estimate`], its `+0x138` side effect applied), then the closes,
/// opens, and the own-business orders (2) at the tiles' `+4` / `+5`, returned in order.
/// A linked part (kind 3 / 9 with `a != -1`, class 0x6B7540) would forward to its anchor `+0x6C`; not reachable
/// (run 49 c3, code-read): `+0x1DC` / `+0x1FC` are rebuilt by `Gang_rebuild_property_lists` 0x6E0890 (week step
/// before `Gang_ai_plan`, which skips linked parts) and otherwise only get the new-city HQ or succession's moved
/// entries.
pub fn run_businesses_world(w: &mut World, gi: usize) -> Vec<(u16, u16)> {
    let gang = w.gangs[gi].boss;
    let read = |w: &World, list: &[[u16; 2]], k2: bool| -> Vec<(usize, usize, RunBusiness)> {
        list.iter()
            .filter_map(|p| {
                let (bi, k) = tile_at(w, i32::from(p[0]), i32::from(p[1]))?;
                let t = &w.game.city.blocks[bi].tiles[k];
                let (profit, btype) = match (&t.body, k2) {
                    (TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. }, false) => (i32::from(k3.w_56 as i16), 0),
                    (TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. }, true) => (0, k2.b_54),
                    _ => return None,
                };
                let rb = RunBusiness {
                    x: t.base.b_4,
                    y: t.base.b_5,
                    profit,
                    flags: flags(w, bi, k),
                    ours: controller(w, bi, k) == Some(gang),
                    btype,
                };
                Some((bi, k, rb))
            })
            .collect()
    };
    let legal = read(w, &w.gangs[gi].tiles.tiles_1dc.clone(), false);
    let mut kind2 = read(w, &w.gangs[gi].tiles.tiles_1fc.clone(), true);
    // 0x6EC840 runs for every kind-2 tile except business type 10, in list order (its side effect included)
    for (bi, k, rb) in kind2.iter_mut() {
        if rb.btype == 10 {
            continue;
        }
        let (est, who) = illegal_profit_estimate(w, *bi, *k);
        rb.profit = est;
        if let Some(c) = who {
            if let ObjData::T1C(t) = &mut w.obj_mut(c).data {
                t.f_138 = t.f_138.wrapping_add(est as u32);
            }
        }
    }
    let a = crate::gang_ai_handlers9::run_businesses(
        &legal.iter().map(|x| x.2).collect::<Vec<_>>(),
        &kind2.iter().map(|x| x.2).collect::<Vec<_>>(),
    );
    let at = |k2: bool, i: usize| if k2 { (kind2[i].0, kind2[i].1) } else { (legal[i].0, legal[i].1) };
    for &(k2, i) in &a.closed {
        let (bi, k) = at(k2, i);
        close_business(w, bi, k);
    }
    for &(k2, i) in &a.opened {
        let (bi, k) = at(k2, i);
        open_business(w, bi, k);
    }
    a.orders
}

// ---------------------------------------------------------------------------------------------------------------
// Wages (0x4B4D40)

/// A gang member as the wage step reads him.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WagePerson {
    /// `+0x84` flags (0x80 arrested).
    pub flags: u32,
    /// `i16 +0x9A` demanded, `i16 +0x7E` paid, `i16 +0x7C` suspicion.
    pub demanded: i16,
    pub paid: i16,
    pub suspicion: i16,
    /// Business runners: `+0x150` (bit 1 tested, bit 0 cleared), `i32 +0x13C` / `i32 +0x138`, home `+0x3E/+0x3F`.
    pub f_150: u32,
    pub f_13c: i32,
    pub f_138: i32,
    pub home: [u16; 2],
}

/// The gang lists the wage step walks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WageList {
    /// `+0x13C` pool.
    Pool,
    /// `+0x1BC` business runners.
    Runners,
    /// `+0xFC` / `+0x11C` lieutenants.
    Lieutenants1,
    Lieutenants2,
    /// `+0x15C` second pool.
    Pool2,
}

/// A person's own lists: lieutenant `+0x1C0` gangsters, `+0x114` hoods, `+0x1A0` hoods; gangster `+0x114` hoods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WageSub {
    Gangsters1C0,
    Hoods114,
    Hoods1A0,
}

/// What the wage step needs from the game (`P` = a person handle).
pub trait WagesWorld {
    type P: Copy + PartialEq;
    /// `+0x4BA` temper, `+0x518` allowance.
    fn temper(&self) -> u8;
    fn allowance(&self) -> i32;
    fn set_allowance(&mut self, v: i32);
    /// `+0x48C` lawyer, `+0x488` accountant.
    fn lawyer(&self) -> Option<Self::P>;
    fn accountant(&self) -> Option<Self::P>;
    fn list(&self, l: WageList) -> Vec<Self::P>;
    fn sub(&self, p: Self::P, l: WageSub) -> Vec<Self::P>;
    fn person(&self, p: Self::P) -> WagePerson;
    /// `Hood_set_wage` 0x4633B0 (`+0x7E`).
    fn set_paid(&mut self, p: Self::P, v: i16);
    fn or_flags(&mut self, p: Self::P, v: u32);
    fn clear_150_bit0(&mut self, p: Self::P);
    /// `Gang_remove_member` 0x6D87A0 / `Gang_kill_member` 0x6D8360.
    fn remove(&mut self, p: Self::P);
    fn kill(&mut self, p: Self::P);
    /// `Map_tile_at` + vt `+0x20` (kind, signed) and "vt `+0xA8` (controller) is `p`"; `None` off the map.
    fn tile(&self, x: u16, y: u16, p: Self::P) -> Option<(i8, bool)>;
    /// vt `+0xAC(gang)`: the tile's controller becomes the gang object.
    fn tile_to_gang(&mut self, x: u16, y: u16);
    /// vt `+0x10C` (skill average) of a `+0x15C` member.
    fn skill_average(&self, p: Self::P) -> i32;
}

fn pay<W: WagesWorld>(h: &mut W, p: W::P) {
    let x = h.person(p);
    let d = i32::from(x.demanded) - i32::from(x.paid);
    let a = h.allowance();
    if d < a {
        h.set_allowance(a - d);
        h.set_paid(p, x.demanded);
    }
}

fn pay_mark<W: WagesWorld>(h: &mut W, p: W::P, limit: i32) {
    pay(h, p);
    if limit < i32::from(h.person(p).suspicion) {
        h.or_flags(p, 0x40000);
    }
}

fn release_business<W: WagesWorld>(h: &mut W, p: W::P) {
    h.clear_150_bit0(p);
    let home = h.person(p).home;
    if let Some((kind, ctrl)) = h.tile(home[0], home[1], p) {
        if kind > 0 && kind < 12 && ctrl {
            h.tile_to_gang(home[0], home[1]);
        }
    }
}

/// `GangAssets_wages` 0x4B4D40. `pay(p)`: `d = demanded − paid`; `d < allowance` (signed) → allowance −= d, paid =
/// demanded. `mark(p)`: suspicion `> (temper × 4 + 32) × 5` → `+0x84 |= 0x40000`.
/// 1. lawyer, then accountant: arrested (`+0x84 & 0x80`) → `Gang_remove_member`, else pay;
/// 2. pool `+0x13C`: pay + mark;
/// 3. runners `+0x1BC`: pay; with `+0x150` bit 1: `r = +0x13C × 100 / +0x138` (C division; `+0x138` = 0 divides
///    by zero in the original, skipped here; not reachable, see below): r < 11 → temper 2 kills; r < 21 → temper 1 releases
///    the business (`+0x150` bit 0 cleared; the home tile `+0x3E/+0x3F` of kind 1..11 controlled by him goes to the
///    gang), temper 2 kills; r < 31 → temper 0 releases, 1 removes, 2 kills; else temper 0 removes, 1 / 2 kill;
/// 4. lieutenants `+0xFC`, then `+0x11C`: pay + mark him, each gangster `+0x1C0` (pay + mark, then his `+0x114`
///    hoods), his `+0x114` hoods, his `+0x1A0` hoods (all pay + mark);
/// 5. pool `+0x15C`: a member with vt `+0x10C` < 32 is killed and the walk restarts at the head.
pub fn wages<W: WagesWorld>(h: &mut W) {
    let temper = h.temper();
    let limit = (i32::from(temper) * 4 + 0x20) * 5;
    for p in [h.lawyer(), h.accountant()].into_iter().flatten() {
        if h.person(p).flags & 0x80 != 0 {
            h.remove(p);
        } else {
            pay(h, p);
        }
    }
    for p in h.list(WageList::Pool) {
        pay_mark(h, p, limit);
    }
    for p in h.list(WageList::Runners) {
        pay(h, p);
        let x = h.person(p);
        if x.f_150 & 2 == 0 {
            continue;
        }
        if x.f_138 == 0 {
            // Not reachable (run 48 C): bit 1 of a 0x1C / 0x1F's `+0x150` is only ever copied from a save byte
            // (Hood1C_load 0x4D80F1, the scenario loader); Hood1C_ctor clears it and no game code sets it, and no
            // 0x1C / 0x1F of the four shipped saves has it, so this branch (and its IDIV 0x4B4FBD) is dead.
            continue;
        }
        let r = x.f_13c.wrapping_mul(100).wrapping_div(x.f_138);
        match (r, temper) {
            (r, 2) if r < 11 => h.kill(p),
            (r, _) if r < 11 => {}
            (r, 1) if r < 21 => release_business(h, p),
            (r, 2) if r < 21 => h.kill(p),
            (r, _) if r < 21 => {}
            (r, 0) if r < 31 => release_business(h, p),
            (r, 1) if r < 31 => h.remove(p),
            (r, 2) if r < 31 => h.kill(p),
            (r, _) if r < 31 => {}
            (_, 0) => h.remove(p),
            (_, 1 | 2) => h.kill(p),
            _ => {}
        }
    }
    for l in [WageList::Lieutenants1, WageList::Lieutenants2] {
        for lt in h.list(l) {
            pay_mark(h, lt, limit);
            for g in h.sub(lt, WageSub::Gangsters1C0) {
                pay_mark(h, g, limit);
                for x in h.sub(g, WageSub::Hoods114) {
                    pay_mark(h, x, limit);
                }
            }
            for x in h.sub(lt, WageSub::Hoods114) {
                pay_mark(h, x, limit);
            }
            for x in h.sub(lt, WageSub::Hoods1A0) {
                pay_mark(h, x, limit);
            }
        }
    }
    'restart: loop {
        for p in h.list(WageList::Pool2) {
            if h.skill_average(p) < 0x20 {
                h.kill(p);
                continue 'restart;
            }
        }
        break;
    }
}

/// [`WagesWorld`] on the World (gang `gi`).
pub struct WagesOnWorld<'a> {
    pub w: &'a mut World,
    pub gi: usize,
}

impl WagesOnWorld<'_> {
    fn gang(&self) -> ObjId {
        self.w.gangs[self.gi].boss
    }
}

impl WagesWorld for WagesOnWorld<'_> {
    type P = ObjId;
    fn temper(&self) -> u8 {
        crate::week::gang_data(self.w, self.gi).personality[6]
    }
    fn allowance(&self) -> i32 {
        crate::week::gang_data(self.w, self.gi).allowance as i32
    }
    fn set_allowance(&mut self, v: i32) {
        crate::week::gang_data_mut(self.w, self.gi).allowance = v as u32;
    }
    fn lawyer(&self) -> Option<ObjId> {
        self.w.obj(self.gang()).child_list("t1b").first().copied()
    }
    fn accountant(&self) -> Option<ObjId> {
        self.w.obj(self.gang()).child_list("t1a").first().copied()
    }
    fn list(&self, l: WageList) -> Vec<ObjId> {
        let f = match l {
            WageList::Pool => "hoods_a",
            WageList::Runners => "t1c",
            WageList::Lieutenants1 => "t1f_a",
            WageList::Lieutenants2 => "t1f_b",
            WageList::Pool2 => "hoods_b",
        };
        self.w.obj(self.gang()).child_list(f).to_vec()
    }
    fn sub(&self, p: ObjId, l: WageSub) -> Vec<ObjId> {
        let f = match l {
            WageSub::Gangsters1C0 => "type1c",
            WageSub::Hoods114 => "hoods",
            WageSub::Hoods1A0 => "hoods_a",
        };
        self.w.obj(p).child_list(f).to_vec()
    }
    fn person(&self, p: ObjId) -> WagePerson {
        let o = self.w.obj(p);
        let mut x = WagePerson::default();
        if let Some(h) = o.data.hood_base() {
            x.flags = h.flags;
            x.demanded = h.wage_demanded as i16;
            x.paid = h.wage_paid as i16;
            x.suspicion = h.suspicion as i16;
        }
        if let Some(a) = o.data.actor() {
            x.home = [a.f_3e.0, a.f_3f.0];
        }
        if let ObjData::T1C(t) = &o.data {
            x.f_150 = u32::from(t.b_0);
            x.f_13c = t.f_13c as i32;
            x.f_138 = t.f_138 as i32;
        }
        x
    }
    fn set_paid(&mut self, p: ObjId, v: i16) {
        crate::actions::set_wage(self.w, p, v);
    }
    fn or_flags(&mut self, p: ObjId, v: u32) {
        if let Some(h) = crate::actions::hb_mut(&mut self.w.obj_mut(p).data) {
            h.flags |= v;
        }
    }
    fn clear_150_bit0(&mut self, p: ObjId) {
        if let ObjData::T1C(t) = &mut self.w.obj_mut(p).data {
            t.b_0 &= !1;
        }
    }
    fn remove(&mut self, p: ObjId) {
        let g = self.gang();
        crate::actions::sack(self.w, g, p);
    }
    fn kill(&mut self, p: ObjId) {
        let g = self.gang();
        crate::actions::kill(self.w, g, p);
    }
    fn tile(&self, x: u16, y: u16, p: ObjId) -> Option<(i8, bool)> {
        let (bi, k) = tile_at(self.w, i32::from(x), i32::from(y))?;
        let kind = self.w.game.city.blocks[bi].tiles[k].base.b_7 as i8;
        Some((kind, controller(self.w, bi, k) == Some(p)))
    }
    fn tile_to_gang(&mut self, x: u16, y: u16) {
        if let Some((bi, k)) = tile_at(self.w, i32::from(x), i32::from(y)) {
            let g = self.gang();
            crate::tile_controller::set_controller(self.w, bi, k, Some(g));
        }
    }
    fn skill_average(&self, p: ObjId) -> i32 {
        crate::hoods::abilities(self.w, p).map_or(0, |(_, a)| a.average())
    }
}

/// [`wages`] on the World for gang `gi`.
pub fn wages_world(w: &mut World, gi: usize) {
    wages(&mut WagesOnWorld { w, gi });
}
