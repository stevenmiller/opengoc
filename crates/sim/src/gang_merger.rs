// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan "Gang merger" (run 82 ah, docs/fan_gang_merger.md; owner's request 2026-11-23): a computer gang that goes
//! bankrupt (cash `+0x514` below 0 at the week end) asks the strongest other gang to join forces. That gang takes
//! over the bankrupt gang's hoods, businesses (legal and illegal), territory, vehicles and weapon stocks, and pays a
//! one-time price equal to the value it receives ([`price_of`]: `Gang_net_worth` 0x6DD2A0 without the cash). The
//! debts die with the bankrupt gang.
//!
//! - Asked: the strongest surviving gang ([`rank`]: gang size, territory, cash, as `Gang_succession` 0x6D1410
//!   compares gangs) that has the cash to pay ([`choose`]); if it declines, nobody else is asked.
//! - A computer gang accepts when it can still pay half of a week's wages after paying ([`ai_accepts`]).
//! - The player's gang, when asked, gets a dialog (front end); the bankrupt gang's elimination waits for the answer
//!   ([`GangMerger::pending`], [`resolve`]). The player's own gang is never absorbed (only computer gangs are asked
//!   about, in `Week_end` step 14).
//! - No merger (nobody can pay, or a decline): the bankrupt gang goes out exactly as in the original
//!   (`Gang_succession` 0x6D1410 -> `Gang_end` 0x6E01B0).
//!
//! The merger itself ([`absorb`]) runs before the original's `Gang_succession` on the bankrupt gang, which then finds
//! little left to end (its accountant, lawyer, jailed hoods, candidates and captives go as in the original).
//!
//! Fan only and off unless the new game turned it on (the Fan New Game default is on); a game with the option off
//! runs and saves exactly as before (no record [`TAG_GANG_MERGER`] in the Fan block).

use crate::gang_slots::MAX_GANGS;
use crate::gang_split::Standing;
use crate::world::{ObjData, ObjId, World};

/// The Fan block record.
/// (0x23 is run 82 am's message log filters, `message_log::TAG_LOG_FILTERS`.)
pub const TAG_GANG_MERGER: u8 = 0x24;

/// A merger offered to the player's gang, waiting for the answer (front-end dialog).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Offer {
    /// The bankrupt gang's slot.
    pub from: u8,
    /// The asked (player's) gang's slot.
    pub to: u8,
    /// The one-time price.
    pub price: i32,
}

/// The option and its state (World field `gang_merger`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct GangMerger {
    /// The New Game option.
    pub on: bool,
    /// An offer to the player waiting for the answer.
    pub pending: Option<Offer>,
    /// Mergers so far in this game.
    pub count: u32,
    /// The last step-14 decision (bankrupt slot, outcome; not saved: for reports and soaks).
    pub last: Option<(u8, Outcome)>,
}

/// The price of the property a gang leaves (`Gang_net_worth` 0x6DD2A0 parts, docs/systems/net_worth.md) without its
/// cash (the debts are not taken over) and without the accountant's and lawyer's cars (they are not taken over):
/// legal businesses, casinos (kind 6), kind-7 sites, illegal businesses (land price), the lieutenants' weapons and
/// cars, the gang's weapon stocks and vehicles. Hoods and territory have no price in the game (hiring is free; the
/// territory is worth the buildings in it). Never below 0.
pub fn price_of(p: &crate::net_worth::NetWorthParts) -> i32 {
    let v = [p.legal, p.kind6, p.kind7, p.illegal, p.lieutenants, p.gang_stock].iter().map(|&v| i64::from(v)).sum::<i64>();
    v.clamp(0, i64::from(i32::MAX)) as i32
}

/// [`price_of`] for gang slot `i` of the World. `Gang_net_worth` writes the legal businesses' `+0x56` as a side
/// effect (its weekly caller `History_week` does that every week); the asking leaves the World as it was.
pub fn price(w: &mut World, i: usize) -> i32 {
    let blocks = w.game.city.blocks.clone();
    let p = crate::week::net_worth(w, i);
    w.game.city.blocks = blocks;
    price_of(&p)
}

/// The strength score of each candidate (per mille of the best candidate's value, summed over gang size, territory
/// and cash; negative cash counts 0).
pub fn scores(c: &[(usize, Standing)]) -> Vec<i64> {
    let max = |f: fn(&Standing) -> i32| c.iter().map(|(_, s)| i64::from(f(s).max(0))).max().unwrap_or(0);
    let (ms, mt, mc) = (max(|s| s.size), max(|s| s.territory), max(|s| s.cash));
    let part = |v: i32, m: i64| if m > 0 { i64::from(v.max(0)) * 1000 / m } else { 0 };
    c.iter().map(|(_, s)| part(s.size, ms) + part(s.territory, mt) + part(s.cash, mc)).collect()
}

/// The candidates' slots, strongest first (equal scores: the lower slot first).
pub fn rank(c: &[(usize, Standing)]) -> Vec<usize> {
    let sc = scores(c);
    let mut order: Vec<usize> = (0..c.len()).collect();
    order.sort_by(|&a, &b| sc[b].cmp(&sc[a]).then(c[a].0.cmp(&c[b].0)));
    order.into_iter().map(|k| c[k].0).collect()
}

/// The gang that is asked: the strongest candidate whose cash covers the price.
pub fn choose(c: &[(usize, Standing)], price: i32) -> Option<usize> {
    rank(c).into_iter().find(|&g| c.iter().any(|(s, st)| *s == g && st.cash >= price))
}

/// A computer gang accepts when, after paying, it can still pay at least half of next week's wages (the level at
/// which `Gang_pay_wages` 0x6D3D20 pays half instead of nothing: `bill / 2 <= cash`).
pub fn ai_accepts(cash: i32, price: i32, wage_bill: i32) -> bool {
    i64::from(cash) - i64::from(price) >= i64::from(wage_bill.max(0) / 2)
}

fn gang(w: &World, i: usize) -> Option<&formats::save::objects::person::Gang> {
    match &w.obj(w.gangs.get(i)?.boss).data {
        ObjData::Gang(d) => Some(d),
        _ => None,
    }
}

fn gang_mut(w: &mut World, i: usize) -> Option<&mut formats::save::objects::person::Gang> {
    let b = w.gangs.get(i)?.boss;
    match &mut w.obj_mut(b).data {
        ObjData::Gang(d) => Some(d),
        _ => None,
    }
}

fn cash(w: &World, i: usize) -> i32 {
    gang(w, i).map_or(0, |d| d.cash as i32)
}

/// `Week_end`'s elimination test (`game_end::gang_must_go`) on slot `i`.
pub fn must_go(w: &World, i: usize) -> bool {
    gang(w, i).is_some_and(|g| crate::game_end::gang_must_go(if crate::week::gang_out_flags(g) { 0x0800_0000 } else { 0 }, g.out_of_game != 0, g.cash as i32))
}

/// Whether slot `i` went bankrupt (negative cash).
pub fn bankrupt(w: &World, i: usize) -> bool {
    gang(w, i).is_some_and(|g| (g.cash as i32) < 0)
}

fn standing(w: &World, i: usize) -> Option<Standing> {
    let d = gang(w, i)?;
    let territory = d.grid_b.data.iter().map(|b| b.count_ones() as i32).sum();
    Some(Standing { size: crate::hoods::gang_size(w, w.gangs[i].boss), territory, cash: d.cash as i32 })
}

/// The surviving gangs that may take over slot `from`: in play, not going out themselves.
pub fn candidates(w: &World, from: usize) -> Vec<(usize, Standing)> {
    (0..w.gang_count())
        .filter(|&j| j != from && crate::week::gang_alive(w, j) && !must_go(w, j))
        .filter_map(|j| Some((j, standing(w, j)?)))
        .collect()
}

/// What `Week_end` step 14 does about a computer gang that must go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum Outcome {
    /// Not a merger case (option off, not bankrupt, nothing to take over, or nobody can pay).
    None,
    /// Bankrupt, but no candidate's cash covers the price.
    NobodyCanPay { price: i32 },
    /// The asked computer gang took it over.
    Absorbed { to: usize, price: i32 },
    /// The asked computer gang declined (nobody else is asked).
    Declined { to: usize, price: i32 },
    /// The player's gang is asked; the bankrupt gang stays until [`resolve`].
    Offered { to: usize, price: i32 },
}

/// Whether the gang has anything to take over (hoods, lieutenants, gangsters, property).
fn has_assets(w: &World, i: usize) -> bool {
    let g = w.obj(w.gangs[i].boss);
    let t = &w.gangs[i].tiles;
    ["hoods_a", "t1f_a", "t1f_b", "t1c"].iter().any(|f| !g.child_list(f).is_empty())
        || !(t.tiles_1dc.is_empty() && t.tiles_1fc.is_empty() && t.tiles_21c.is_empty() && t.tiles_23c.is_empty() && t.tiles_25c.is_empty())
}

/// `Week_end` step 14, for the computer gang of slot `from` that must go, before the original's `Gang_succession`:
/// the merger when it is bankrupt. Returns what happened; [`Outcome::Offered`] means the caller leaves the gang in
/// play (no succession, alive byte kept) until the player answers.
pub fn week_end(w: &mut World, from: usize) -> Outcome {
    let o = decide(w, from);
    if o != Outcome::None || bankrupt(w, from) {
        w.gang_merger.last = Some((from as u8, o));
    }
    o
}

fn decide(w: &mut World, from: usize) -> Outcome {
    if !w.gang_merger.on || !bankrupt(w, from) || !has_assets(w, from) {
        return Outcome::None;
    }
    let c = candidates(w, from);
    if c.is_empty() {
        return Outcome::None;
    }
    let p = price(w, from);
    let Some(to) = choose(&c, p) else { return Outcome::NobodyCanPay { price: p } };
    if !crate::week::gang_is_ai(w, to) {
        if w.gang_merger.pending.is_some() {
            // one offer at a time: a second one this week counts as declined
            return Outcome::Declined { to, price: p };
        }
        w.gang_merger.pending = Some(Offer { from: from as u8, to: to as u8, price: p });
        return Outcome::Offered { to, price: p };
    }
    let bill = crate::hoods::wage_bill(w, w.gangs[to].boss);
    if !ai_accepts(cash(w, to), p, bill) {
        return Outcome::Declined { to, price: p };
    }
    absorb(w, from, to, p);
    Outcome::Absorbed { to, price: p }
}

/// The player's answer to the pending offer: on yes (and the offer still valid: both gangs in play, the cash still
/// covers the price) the merger; then, either way, the bankrupt gang goes out as the original's step 14 would have
/// ended it (`Gang_succession` 0x6D1410, alive byte cleared). Returns whether the merger was made.
pub fn resolve(w: &mut World, accept: bool) -> bool {
    let Some(o) = w.gang_merger.pending.take() else { return false };
    let (from, to) = (usize::from(o.from), usize::from(o.to));
    if from >= w.gang_count() || !crate::week::gang_alive(w, from) {
        return false;
    }
    let ok = accept && to < w.gang_count() && crate::week::gang_alive(w, to) && cash(w, to) >= o.price;
    if ok {
        absorb(w, from, to, o.price);
    }
    let _ = crate::succession::world_succession(w, from);
    if must_go(w, from) {
        w.game.city.g_20c[from] = 0;
    }
    ok
}

/// The answer given without the dialog (front end `--merger-answer`): 0 none, 1 yes, 2 no.
static AUTO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Sets the answer to an offer to the player given without the dialog (`None`: the front end asks).
pub fn set_auto_answer(v: Option<bool>) {
    AUTO.store(v.map_or(0, |a| if a { 1 } else { 2 }), std::sync::atomic::Ordering::Relaxed);
}

/// After the week end: [`set_auto_answer`]'s answer to a waiting offer, if one is set. Returns whether it answered.
pub fn auto_answer(w: &mut World) -> bool {
    let a = match AUTO.load(std::sync::atomic::Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => return false,
    };
    w.gang_merger.pending.is_some() && {
        resolve(w, a);
        true
    }
}

/// What [`absorb`] moved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Absorbed {
    /// Tiles handed over as controller (businesses, sites, offices).
    pub tiles: u32,
    /// Tiles of the owner list handed over as owner.
    pub owned: u32,
    /// Hoods that joined (lieutenants and gangsters as plain hoods).
    pub hoods: u32,
    pub vehicles: u32,
}

/// The merger: everything of slot `from` worth taking goes to slot `to`, which pays `price`.
/// 1. Each tile of the bankrupt gang's controller lists (`+0x1DC`, `+0x1FC`, `+0x23C`, `+0x25C`) run by the gang or
///    one of its people gets the new gang as controller (`Tile_set_controller` virtual `+0xAC`: owner, presence,
///    territory grid and the lists follow); the owner list `+0x21C` gets it as owner (virtual `+0xB4`).
/// 2. Lieutenants dissolved (0x6D6DA0, their squads to the pool, their weapons and cars to the gang), gangsters
///    `+0x1BC` made plain hoods (0x6F8B60, as `Gang_succession` does); every pool hood joins the new gang as a hired
///    hood does (`Gang_add_member`: gang bits, wage demand, home at its headquarters, attitudes).
/// 3. Vehicles `+0x19C` and the weapon stocks `+0x32C..+0x340` go over; the price leaves the new gang's cash.
/// 4. A message in every gang's log.
pub fn absorb(w: &mut World, from: usize, to: usize, price: i32) -> Absorbed {
    let mut r = Absorbed::default();
    let (g, ng) = (w.gangs[from].boss, w.gangs[to].boss);
    let map = w.place_map_shared();
    let t = w.gangs[from].tiles.clone();
    let of_gang = |w: &World, c: Option<ObjId>| c.is_some_and(|c| c == g || crate::actions::gang_of(w, c) == Some(g));
    for xy in t.tiles_1dc.iter().chain(&t.tiles_1fc).chain(&t.tiles_23c).chain(&t.tiles_25c) {
        let Some((bi, k)) = crate::tick::building_attack::save_tile(w, xy[0] as i16, xy[1] as i16) else { continue };
        let ctrl = w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
        if of_gang(w, ctrl) && crate::tile_controller::set_controller_on(w, Some(&map), bi, k, Some(ng)) {
            r.tiles += 1;
        }
    }
    for xy in &t.tiles_21c {
        let Some((bi, k)) = crate::tick::building_attack::save_tile(w, xy[0] as i16, xy[1] as i16) else { continue };
        if w.tile_links.find(bi, k).and_then(|l| l.f_30.obj()) == Some(g) {
            crate::tile_controller::set_owner(w, bi, k, Some(ng));
            r.owned += 1;
        }
    }
    crate::gang_ai_turn::dissolve_lieutenants(w, g);
    for c in w.obj(g).child_list("t1c").to_vec() {
        if let Some(h) = crate::actions::convert_to_hood(w, c) {
            crate::actions::attach(w, h, g, "hoods_a");
        }
    }
    for h in w.obj(g).child_list("hoods_a").to_vec() {
        crate::actions::detach(w, h);
        // no current order and no squad links (as `Gang_succession` does for the hoods it hands on)
        for f in ["+0xBC", "+0xC0"] {
            crate::patrol::officer::set_link(w, h, f, None);
        }
        if let ObjData::Hood(p) = &mut w.obj_mut(h).data {
            p.base.routes.clear();
        }
        w.obj_mut(h).links.retain(|l| !l.field.starts_with("routes") && !l.field.starts_with("route."));
        if let Some(c) = w.obj_mut(h).data.civilian_mut() {
            c.base.route = None;
        }
        crate::actions::add_member(w, ng, h);
        crate::actions::attach(w, h, ng, "hoods_a");
        crate::patrol::officer::set_link(w, h, "+0x74", Some(ng));
        r.hoods += 1;
    }
    for v in w.obj(g).child_list("vehicles").to_vec() {
        crate::actions::attach(w, v, ng, "vehicles");
        r.vehicles += 1;
    }
    let stock = gang_mut(w, from).map(|d| {
        let s = [d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3, d.stock_explosives];
        (d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3, d.stock_explosives) = (0, 0, 0, 0, 0, 0);
        s
    });
    if let (Some(s), Some(d)) = (stock, gang_mut(w, to)) {
        let slots = [&mut d.stock_weapon10, &mut d.stock_weapon9, &mut d.stock_weapon2, &mut d.stock_weapon1, &mut d.stock_weapon3, &mut d.stock_explosives];
        for (x, v) in slots.into_iter().zip(s) {
            *x = x.wrapping_add(v);
        }
        d.cash = (d.cash as i32).wrapping_sub(price) as u32;
    }
    w.gang_merger.count += 1;
    tell_all(w, ng, g);
    w.reindex();
    r
}

/// "The bankrupt gang of <boss> has joined forces with mine!" from the new gang's boss, at its headquarters, in
/// every gang's log.
fn tell_all(w: &mut World, ng: ObjId, g: ObjId) {
    let pos = match &w.obj(ng).data {
        ObjData::Gang(d) => crate::behaviour::Pos { x: d.pos_2d0.x, y: d.pos_2d0.y, sx: d.pos_2d0.f_4 as i8, sy: d.pos_2d0.f_5 as i8 },
        _ => return,
    };
    let mut logs = std::mem::take(&mut w.message_log);
    for k in 0..w.gang_bytes().min(MAX_GANGS) {
        if crate::week::gang_alive(w, k) {
            logs.merger(w, k as u8, ng, g, pos);
        }
    }
    w.message_log = logs;
}

/// How much the offer hands over (for the dialog): hoods (with lieutenants, their squads and gangsters) and
/// buildings (controller and owner lists).
pub fn preview(w: &World, from: usize) -> (u32, u32) {
    let g = w.obj(w.gangs[from].boss);
    let mut hoods = g.child_list("hoods_a").len() + g.child_list("t1c").len();
    for f in ["t1f_a", "t1f_b"] {
        for &l in g.child_list(f) {
            let lo = w.obj(l);
            hoods += 1 + lo.child_list("hoods_a").len();
            hoods += lo.child_list("type1c").iter().map(|&c| 1 + w.obj(c).child_list("hoods").len()).sum::<usize>();
        }
    }
    let t = &w.gangs[from].tiles;
    let buildings = t.tiles_1dc.len() + t.tiles_1fc.len() + t.tiles_23c.len() + t.tiles_25c.len() + t.tiles_21c.len();
    (hoods as u32, buildings as u32)
}

/// The Fan block record (`None` with the option off): `u8 on`, `u8 pending`, `u8 from`, `u8 to`, `i32 price`,
/// `u32 count`.
pub fn fan_records(w: &World) -> Option<Vec<u8>> {
    let m = &w.gang_merger;
    if !m.on {
        return None;
    }
    let o = m.pending.unwrap_or(Offer { from: 0, to: 0, price: 0 });
    let mut d = vec![1, u8::from(m.pending.is_some()), o.from, o.to];
    d.extend_from_slice(&o.price.to_le_bytes());
    d.extend_from_slice(&m.count.to_le_bytes());
    let mut out = vec![TAG_GANG_MERGER];
    out.extend_from_slice(&(d.len() as u32).to_le_bytes());
    out.extend_from_slice(&d);
    Some(out)
}

/// Reads [`fan_records`] from a save's Fan block (other records skipped; a short record is ignored).
pub fn load_fan_records(w: &mut World, b: &[u8]) {
    let mut p = 0usize;
    while p + 5 <= b.len() {
        let tag = b[p];
        let n = u32::from_le_bytes(b[p + 1..p + 5].try_into().unwrap()) as usize;
        let Some(d) = b.get(p + 5..p + 5 + n) else { return };
        p += 5 + n;
        if tag == TAG_GANG_MERGER && d.len() >= 12 {
            let price = i32::from_le_bytes(d[4..8].try_into().unwrap());
            let count = u32::from_le_bytes(d[8..12].try_into().unwrap());
            let pending = (d[1] != 0).then_some(Offer { from: d[2], to: d[3], price });
            w.gang_merger = GangMerger { on: d[0] & 1 != 0, pending, count, last: None };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net_worth::NetWorthParts;

    fn s(size: i32, territory: i32, cash: i32) -> Standing {
        Standing { size, territory, cash }
    }

    #[test]
    fn price_leaves_out_cash_and_advisors() {
        let p = NetWorthParts { cash: -5000, legal: 12_000, kind6: 3000, kind7: 2000, illegal: 1200, lieutenants: 900, gang_stock: 4500, advisors: 1500, ..Default::default() };
        assert_eq!(price_of(&p), 12_000 + 3000 + 2000 + 1200 + 900 + 4500);
        // a gang with nothing left costs nothing (never a negative price)
        let p = NetWorthParts { cash: -100, legal: -50, ..Default::default() };
        assert_eq!(price_of(&p), 0);
    }

    #[test]
    fn strongest_first() {
        // slot 1: the largest gang; slot 3: most territory and cash; slot 2: weak
        let c = [(1, s(40, 10, 10_000)), (2, s(5, 2, 500)), (3, s(30, 20, 50_000))];
        // scores: 1 = 1000 + 500 + 200 = 1700; 3 = 750 + 1000 + 1000 = 2750; 2 = 125 + 100 + 10 = 235
        assert_eq!(scores(&c), [1700, 235, 2750]);
        assert_eq!(rank(&c), [3, 1, 2]);
        // equal scores: the lower slot first; negative cash counts 0
        let c = [(5, s(10, 10, -3)), (4, s(10, 10, -9))];
        assert_eq!(rank(&c), [4, 5]);
    }

    #[test]
    fn asked_gang_is_the_strongest_that_can_pay() {
        let c = [(1, s(40, 10, 10_000)), (2, s(5, 2, 500)), (3, s(30, 20, 50_000))];
        assert_eq!(choose(&c, 20_000), Some(3));
        assert_eq!(choose(&c, 60_000), None);
        // the strongest (3) cannot pay 8000 here, the next (1) can
        let c = [(1, s(40, 10, 10_000)), (3, s(30, 30, 7000))];
        assert_eq!(rank(&c), [3, 1]);
        assert_eq!(choose(&c, 8000), Some(1));
        assert_eq!(choose(&c, 0), Some(3));
    }

    #[test]
    fn ai_keeps_half_a_week_of_wages() {
        assert!(ai_accepts(10_000, 8000, 4000));
        assert!(!ai_accepts(10_000, 8001, 4000));
        assert!(ai_accepts(10_000, 8000, 4001));
        assert!(!ai_accepts(10_000, 8000, 4002));
        assert!(ai_accepts(100, 0, -5));
        assert!(!ai_accepts(i32::MIN, i32::MAX, 0));
    }
}
