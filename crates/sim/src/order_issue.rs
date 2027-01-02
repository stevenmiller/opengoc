// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's "give a lieutenant an order" flow as one API (the Orders page of the organiser):
//! choose a lieutenant, an order kind and its target, turn that into the job card ([`OrderCard`]) and confirm it
//! (job card Confirm 0x5B9C00 = [`world::give_order`]); the plan lands in the lieutenant's `plans_a`
//! (`+0x200`) and the plan check 0x4917D0 spreads it over his week schedule. What the card offers (which kinds,
//! which targets) is the front end's choice; the sim side is exactly [`plans::world`].
//!
//! **Front end only** (decided run 50 d2): the prompts, the target lists, [`MONEY_STEP`], `officials` and
//! [`target_at`] are fallbacks of the game's own pages; the decoded card flow is `game::organiser::{cardsel,
//! targets, jobcard}` (run 34 Q), and the sim side of an order is [`plans::world`]. Their open points are for a UI
//! pass, not sim behaviour (page-state functions 0x416A70 / 0x416B20 / 0x417390 / 0x417780 / 0x417E40 / 0x417EB0 not read
//! in detail): the original picks the target on the City Plan (click a building / block / person); here the
//! candidates are listed by distance from the gang's HQ. The tile target of building orders is saved as a
//! position only (the original stores the tile object in `+0x1C`; the tiles are not objects in the World).

use crate::behaviour::Pos;
use formats::tables::exe_news::News;
use crate::plans::world::{self, Given, OrderCard};
use crate::plans::{self, flag};
use crate::world::{ObjData, ObjId, World};
use formats::save::objects::person::RouteHead;

/// What kind of target an order kind takes on the job card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetClass {
    /// No target (the order is only a card).
    None,
    /// A building tile (goto, guard, own, buy premises, set up business, raid, bomb, smash up, torch).
    Building,
    /// A person (bribe, kidnap, assault, kill).
    Person,
    /// An area of blocks (collect protection, explore, patrol).
    Blocks,
    /// An area of tiles (recruit, extort, intimidate).
    Tiles,
}

/// The order kinds the card offers, in the page's order: (`crime.txt` type, target class).
pub const CARD_KINDS: [(u8, TargetClass); 19] = [
    (0, TargetClass::Building),
    (1, TargetClass::Building),
    (2, TargetClass::Building),
    (6, TargetClass::Building),
    (9, TargetClass::Building),
    (7, TargetClass::Blocks),
    (12, TargetClass::Blocks),
    (14, TargetClass::Blocks),
    (15, TargetClass::Tiles),
    (18, TargetClass::Tiles),
    (19, TargetClass::Tiles),
    (17, TargetClass::Person),
    (20, TargetClass::Person),
    (24, TargetClass::Person),
    (26, TargetClass::Person),
    (21, TargetClass::Building),
    (25, TargetClass::Building),
    (27, TargetClass::Building),
    (28, TargetClass::Building),
];

pub fn target_class(kind: u8) -> TargetClass {
    CARD_KINDS.iter().find(|k| k.0 == kind).map_or(TargetClass::None, |k| k.1)
}

/// A choosable target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Run 81 g: u16 tile positions (a Fan large city).
    Building { x: u16, y: u16, kind: u8 },
    Person(ObjId),
    Block { bx: u8, by: u8 },
}

/// Money on a buy premises / set up business / donate / bribe card per step (UI pass: the card's amount
/// buttons; the price of a building is not looked up).
pub const MONEY_STEP: i32 = 500;

/// Every building tile (kinds 1..=10) of the city, at its map position (run 34 AC: by the block's tile order, not
/// the tiles' position bytes, which bug GX5 sets alike on a big building's inner tiles).
fn building_tiles(w: &World) -> Vec<(u16, u16, u8)> {
    let mut v = Vec::new();
    let bw = (w.game.city.blocks_w as usize).max(1);
    for (bi, b) in w.game.city.blocks.iter().enumerate() {
        for (k, t) in b.tiles.iter().enumerate() {
            let (x, y) = ((bi % bw) * 5 + k % 5, (bi / bw) * 5 + k / 5);
            if (1..=10).contains(&t.kind) && crate::buildings::building_of(&t.body).is_some() {
                v.push((x as u16, y as u16, t.kind));
            }
        }
    }
    v
}

/// The gang's HQ spot (`+0x2D0`) in tiles.
fn hq(w: &World, g: ObjId) -> (i32, i32) {
    match &w.obj(g).data {
        ObjData::Gang(p) => (i32::from(p.pos_2d0.x), i32::from(p.pos_2d0.y)),
        _ => (0, 0),
    }
}

/// The people of the other gangs (targets of kidnap / assault / kill / bribe).
fn rivals(w: &World, g: ObjId) -> Vec<ObjId> {
    let mut v = Vec::new();
    for s in &w.gangs {
        if s.boss == g {
            continue;
        }
        let go = w.obj(s.boss);
        for f in ["t1f_a", "t1f_b", "t1c", "t1a", "hoods_a", "hoods_b"] {
            v.extend(go.child_list(f).iter().copied());
        }
    }
    v
}

/// Bribe targets: the officials the bribe step 0x4D0060 / act 0x4DD6A0 handles (class 0x0F, 0x18, 0x19, 0x23).
/// UI pass: the original card's exact list (the step's approach goal for class 0x10, the police chain, is a
/// stub, so those are left out).
fn officials(w: &World) -> Vec<ObjId> {
    (0..w.objects.len())
        .map(|i| ObjId(i as u32))
        .filter(|&id| !w.is_removed(id))
        .filter(|&id| w.obj(id).data.entity().is_some_and(|e| matches!(e.kind, 0x0F | 0x18 | 0x19 | 0x23)))
        .collect()
}

/// A pick prompt of the City Plan (the install's text; see [`pick_prompt`]).
fn prompt(id: News) -> &'static str {
    formats::tables::exe::ExeTexts::install().news(id)
}

/// The prompt the City Plan shows while the player picks the target of `kind` (0x5B6DA0 the territory prompt,
/// 0x5B6E90 the location prompt, 0x5B6FB0 the person prompt; the plan then shows the overlay flags 0x809 / 0x109 /
/// 0x1009). UI pass: which kind uses which prompt (0x5B6DA0 also has a territory-or-hood form for
/// recruit hoods, and a territory-or-person form when the page mode `+0x2DD0` is not 0xB).
pub fn pick_prompt(kind: u8) -> Option<&'static str> {
    match target_class(kind) {
        TargetClass::None => None,
        TargetClass::Building => Some(prompt(News::SelectLocation)),
        TargetClass::Person => Some(prompt(News::SelectPerson)),
        TargetClass::Blocks | TargetClass::Tiles => Some(prompt(News::SelectTerritory)),
    }
}

/// Whether the person `p` is a valid target for `kind` (bribe: officials; kidnap / assault / kill: rivals).
pub fn person_ok(w: &World, g: ObjId, kind: u8, p: ObjId) -> bool {
    if target_class(kind) != TargetClass::Person || w.is_removed(p) {
        return false;
    }
    if kind == 17 { officials(w).contains(&p) } else { rivals(w, g).contains(&p) }
}

/// The target a click on the City Plan picks for `kind`: `(tx, ty)` = the clicked tile, `person` = the person
/// marker under the click, if any. Buildings need a building tile (kinds 1..=10 with a building), areas take the
/// block of the tile, people must pass [`person_ok`]. UI pass: the original's click handler of the plan's
/// select modes is not decoded (the area orders there may also select several blocks / drag).
pub fn target_at(w: &World, g: ObjId, kind: u8, tx: i32, ty: i32, person: Option<ObjId>) -> Option<Target> {
    match target_class(kind) {
        TargetClass::None => None,
        TargetClass::Building => {
            // a byte position in the original (run 81 g: u16 on a Fan large city; any other city keeps the byte test)
            let large = w.map_size().is_large();
            let fit = |v: i32| if large { u16::try_from(v).ok() } else { u8::try_from(v).ok().map(u16::from) };
            let (x, y) = (fit(tx)?, fit(ty)?);
            let c = &w.game.city;
            let bi = (ty / 5) as usize * c.blocks_w as usize + (tx / 5) as usize;
            // the tile at the click (`Map_tile_at` 0x664D50; run 34 AC: not by the tiles' position bytes)
            let t = c.blocks.get(bi)?.tiles.get(usize::from(y % 5) * 5 + usize::from(x % 5))?;
            ((1..=10).contains(&t.kind) && crate::buildings::building_at(w, x as i16, y as i16).is_some()).then_some(Target::Building { x, y, kind: t.kind })
        }
        TargetClass::Person => person.filter(|&p| person_ok(w, g, kind, p)).map(Target::Person),
        TargetClass::Blocks | TargetClass::Tiles => {
            let c = &w.game.city;
            let (bx, by) = (tx / 5, ty / 5);
            ((0..c.blocks_w as i32).contains(&bx) && (0..c.blocks_h as i32).contains(&by) && tx >= 0 && ty >= 0).then_some(Target::Block { bx: bx as u8, by: by as u8 })
        }
    }
}

/// The targets offered for `kind`, nearest to the gang's HQ first (at most `limit`).
pub fn candidates(w: &World, g: ObjId, kind: u8, limit: usize) -> Vec<Target> {
    let (hx, hy) = hq(w, g);
    let d = |x: i32, y: i32| (x - hx).abs() + (y - hy).abs();
    match target_class(kind) {
        TargetClass::None => vec![],
        TargetClass::Building => {
            let mut v = building_tiles(w);
            v.sort_by_key(|&(x, y, _)| (d(i32::from(x), i32::from(y)), x, y));
            v.into_iter().take(limit).map(|(x, y, kind)| Target::Building { x, y, kind }).collect()
        }
        TargetClass::Person => {
            let pool = if kind == 17 { officials(w) } else { rivals(w, g) };
            let mut v: Vec<(i32, ObjId)> = pool
                .into_iter()
                .filter_map(|p| w.obj(p).data.entity().map(|e| (d(i32::from(e.pos.x), i32::from(e.pos.y)), p)))
                .collect();
            v.sort_by_key(|&(dist, p)| (dist, p.0));
            v.into_iter().take(limit).map(|(_, p)| Target::Person(p)).collect()
        }
        TargetClass::Blocks | TargetClass::Tiles => {
            let c = &w.game.city;
            let (bw, bh) = (c.blocks_w as i32, (c.blocks.len() as i32) / (c.blocks_w as i32).max(1));
            let mut v: Vec<(i32, u8, u8)> = Vec::new();
            for by in 0..bh {
                for bx in 0..bw {
                    v.push((d(bx * 5 + 2, by * 5 + 2), bx as u8, by as u8));
                }
            }
            v.sort();
            v.into_iter().take(limit).map(|(_, bx, by)| Target::Block { bx, by }).collect()
        }
    }
}

/// Builds the job card for `kind` at `target`. `radius` widens an area order by that many blocks on each side;
/// `money` goes on buy premises / set up business / donate / bribe cards; `men` is the manpower button (1..);
/// `flags` are [`flag`] bits.
pub fn card(kind: u8, target: Option<Target>, radius: u8, money: i32, men: u8, flags: u16) -> OrderCard {
    card_in(crate::map_size::MapSize::FIXED, kind, target, radius, money, men, flags)
}

/// [`card`] with the area grids of the rule size `rule` (`World::rule_size`, run 82 f: the exe's 200 × 160 /
/// 40 × 32 unless a Fan large city).
pub fn card_in(rule: crate::map_size::MapSize, kind: u8, target: Option<Target>, radius: u8, money: i32, men: u8, flags: u16) -> OrderCard {
    let mut c = OrderCard::new(kind);
    c.men = men;
    c.flags = flags;
    if matches!(kind, 6 | 8 | 9 | 17) {
        c.money = money;
    }
    match target {
        Some(Target::Building { x, y, .. }) => c.pos = Pos { x: x as i16, y: y as i16, sx: 0x30, sy: 0x30 },
        Some(Target::Person(p)) => c.target = Some(p),
        Some(Target::Block { bx, by }) => {
            let (bx, by, r) = (i32::from(bx), i32::from(by), i32::from(radius));
            if target_class(kind) == TargetClass::Tiles {
                let mut g = rule.tile_grid();
                for y in (by - r).max(0) * 5..((by + r + 1) * 5).min(rule.tiles_h() as i32) {
                    for x in (bx - r).max(0) * 5..((bx + r + 1) * 5).min(rule.tiles_w() as i32) {
                        plans::gset(&mut g, x, y);
                    }
                }
                c.area = Some(g);
            } else {
                let mut g = rule.block_grid();
                for y in (by - r).max(0)..(by + r + 1).min(rule.blocks_h as i32) {
                    for x in (bx - r).max(0)..(bx + r + 1).min(rule.blocks_w as i32) {
                        plans::gset(&mut g, x, y);
                    }
                }
                c.area = Some(g);
            }
        }
        None => {}
    }
    c
}

/// Confirm on the job card (0x5B9C00): gives lieutenant `lt` of gang `g` the order. See [`Given`].
pub fn issue(w: &mut World, g: ObjId, lt: ObjId, card: &OrderCard, next_order_id: &mut i16) -> Given {
    world::give_order(w, g, lt, card, next_order_id)
}

/// A plan as the Orders page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanLine {
    pub id: i32,
    pub kind: u8,
    pub men: u8,
    pub flags: u16,
    pub money: i32,
    /// Route +0x24, the person type on a Recruit card.
    pub recruit_type: u8,
    pub x: i16,
    pub y: i16,
    pub area_cells: u32,
    pub target: Option<ObjId>,
}

/// The lieutenant's plans (`+0x200`), in list order.
pub fn plan_lines(w: &World, lt: ObjId) -> Vec<PlanLine> {
    let ObjData::T1F(f) = &w.obj(lt).data else { return vec![] };
    f.plans_a
        .iter()
        .enumerate()
        .map(|(k, p)| PlanLine {
            id: world::plan_id(p),
            kind: world::plan_kind(p),
            men: p.head.f_11,
            flags: world::plan_flags(p),
            money: crate::tick::order_business::order_money(w, &p.head),
            recruit_type: p.head.f_24,
            x: p.head.pos_14.x,
            y: p.head.pos_14.y,
            area_cells: p.head.grid_28.data.iter().map(|b| b.count_ones()).sum(),
            target: world::plan_link(w, lt, "plans_a.head", k),
        })
        .collect()
}

/// The cancel-order action (0x5BA630): see [`world::cancel_plan`].
pub fn cancel(w: &mut World, g: ObjId, lt: ObjId, id: i32, next_order_id: &mut i16) {
    let _ = world::cancel_plan(w, g, lt, id, next_order_id);
}

/// Flag bit names for the card's option buttons.
pub const OPTIONS: [(&str, u16); 4] = [("Priority", flag::PRIORITY), ("Private", flag::PRIVATE), ("Wait", flag::WAIT), ("Repeat weekly", flag::REPEAT)];

/// The accountant's order kind: Audit (`crime.txt` type 36, 0x24), job card class 0x18.
pub const AUDIT_ORDER: u8 = 36;
/// The job card class of the Audit order (`+0x14D8` / `+0x2DD0` = 0x18, card mode `+0x3170` = 2).
pub const AUDIT_CLASS: u8 = 0x18;

/// The head the accountant's job card makes (`Order_from_card` 0x5B8DC0 case 0x18 and its common tail): type 36,
/// target `+0x1C` = the picked person (`+0x3164`), flag bit 4 cleared, manpower `+0x11` = `+0x2DBA` + 1 = 1 (the
/// card's count `+0x2E30` is 1 for the accountant, 0x5B6900), the option bits Priority (2, `+0x2DB5`) and Wait
/// (0x100, `+0x2DB8`) as given; Private / Repeat (`+0x2DB6` / `+0x2DB7`) are 2 (off) on this card (0x5B1D70), so
/// those bits stay clear. The head is a new order object with the next order id (0x566900(0, 1) in Confirm
/// 0x5B9C00).
pub fn audit_head(flags: u16, next_order_id: &mut i16) -> RouteHead {
    let mut h = crate::tick::people::new_order(next_order_id);
    h.f_10 = AUDIT_ORDER;
    h.f_11 = 1;
    crate::tick::people::set_order_flags(&mut h, flags & (flag::PRIORITY | flag::WAIT));
    h
}

/// Confirm on the accountant's job card (0x5B9C00 with `+0x3170` = 2): `Accountant_give_order` 0x4C0390 on the
/// head of [`audit_head`] with `target`. The order is queued even when an equal one is (the card then asks "You've
/// already got someone doing that this week boss. Sure you wanna do it again?"; its Yes 0x5BC030 confirms again
/// without a second call, its No keeps the card open — the order stays queued either way).
pub fn issue_audit(w: &mut World, acc: ObjId, target: ObjId, flags: u16, next_order_id: &mut i16) -> crate::tick::accountant_orders::Given {
    let mut h = audit_head(flags, next_order_id);
    crate::tick::accountant_orders::give_order(w, acc, &mut h, Some(target), next_order_id)
}

/// The accountant's queued orders (hood base `+0x88`): (type, target `+0x1C`) in queue order.
pub fn accountant_queue(w: &World, acc: ObjId) -> Vec<(u8, Option<ObjId>)> {
    let o = w.obj(acc);
    let Some(hb) = o.data.hood_base() else { return vec![] };
    hb.routes
        .iter()
        .enumerate()
        .map(|(k, r)| (r.head.f_10, o.links.iter().find(|l| l.field == "routes_88.+0x1C" && l.at[0] == k as u32).and_then(|l| l.target.obj())))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// The lawyer's job card (card mode `+0x3170` = 3, classes 0x19..0x1E)

/// The lawyer's job card classes (`+0x2DD0`) and the order types `Org_jobcard_make_head` 0x5B8DC0 gives them:
/// Bribe officials 0x19 → 0x29, Employ police 0x1A → 0x26, Go straight 0x1B → 0x27, Launch campaign (run for
/// office) 0x1C → 0x28, Withdraw from campaign 0x1D → 0x2B, Resume crime (back to crime) 0x1E → 0x2A.
pub const LAWYER_CLASSES: [(u8, u8); 6] = [(0x19, 0x29), (0x1A, 0x26), (0x1B, 0x27), (0x1C, 0x28), (0x1D, 0x2B), (0x1E, 0x2A)];

/// The order type of a lawyer card class (0 for another class).
pub fn lawyer_type(class: u8) -> u8 {
    LAWYER_CLASSES.iter().find(|c| c.0 == class).map_or(0, |c| c.1)
}

/// The head of 0x5B8DC0 for a lawyer class: the type; bribe (0x19) the target `+0x1C` (`+0x3164`, given to
/// [`lawyer_give`]) and the price `+0x20` (`+0x3144`); employ police (0x1A) the block grid `+0x28` made from the
/// card's tile grid `+0x2DD8` (a block is set when any of its tiles is: 0x411D30 / 0x411E80 over `blocks_w · 5` ×
/// `blocks_h · 5` tiles); run for office (0x1C) `+0x20` = the campaign cost `+0x3144`; flag bit 4 cleared;
/// manpower `+0x11` = `+0x2DBA` + 1 = 1; the option bits Priority (2) / Wait (0x100) as given (Private / Repeat
/// are 2 = off on this card, 0x5B1D70). The head is a new order object with the next order id (0x566900(0, 1) in
/// Confirm 0x5B9C00).
pub fn lawyer_head(w: &World, class: u8, money: i32, tiles: Option<&formats::save::objects::BitGrid>, flags: u16, next_order_id: &mut i16) -> RouteHead {
    let mut h = crate::tick::people::new_order(next_order_id);
    h.f_10 = lawyer_type(class);
    h.f_11 = 1;
    if matches!(class, 0x19 | 0x1C) {
        h.f_20 = formats::save::objects::Wide(money as u32);
    }
    if class == 0x1A {
        let c = &w.game.city;
        let bw = c.blocks_w as i32;
        let bh = (c.blocks.len() as i32) / bw.max(1);
        let mut g = plans::galloc(bw, bh);
        if let Some(t) = tiles {
            for y in 0..(bh * 5).min(t.h as i32) {
                for x in 0..(bw * 5).min(t.w as i32) {
                    if plans::gbit(t, x, y) {
                        plans::gset(&mut g, x / 5, y / 5);
                    }
                }
            }
        }
        h.grid_28 = g;
    }
    crate::tick::people::set_order_flags(&mut h, flags & (flag::PRIORITY | flag::WAIT));
    h
}

/// What [`lawyer_give`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LawyerGiven {
    /// The new job's handle (`+0x50`, from the lawyer's counter `+0x124`).
    pub handle: u32,
    /// An equal job (`OrderHead_equal` 0x5671B0) was already in the list (it is added all the same).
    pub duplicate: bool,
}

fn item_target(w: &World, law: ObjId, k: usize) -> Option<ObjId> {
    w.obj(law).links.iter().find(|l| l.field == "items" && l.at[0] == k as u32).and_then(|l| l.target.obj())
}

/// `Lawyer_job_add` 0x760A70(head, &duplicate): the duplicate test over the job list `+0xF0` (head equal: `+0x20`,
/// `+0x14`, target `+0x1C`, `+0x24`, type, grid `+0x28`); a new 0x54-byte job with the handle `+0x50` = lawyer
/// `+0x124` (then + 1), flag bit 5 set on the given head, the head copied (0x567220) and appended (0x45D570). The
/// job's own head (0x566900(0, 1)) takes an order number before it gets the given one's.
pub fn lawyer_give(w: &mut World, law: ObjId, head: &mut RouteHead, target: Option<ObjId>, next_order_id: &mut i16) -> LawyerGiven {
    let ObjData::T1B(p) = &w.obj(law).data else { return LawyerGiven { handle: 0, duplicate: false } };
    let same = |a: &RouteHead, at: Option<ObjId>| {
        a.f_20 == head.f_20 && a.pos_14 == head.pos_14 && at == target && a.f_24 == head.f_24 && a.f_10 == head.f_10 && a.grid_28 == head.grid_28
    };
    let duplicate = p.items.iter().enumerate().any(|(k, it)| same(&it.head, item_target(w, law, k)));
    let f = crate::tick::people::order_flags(head);
    crate::tick::people::set_order_flags(head, f | 0x20);
    let o = w.obj_mut(law);
    let ObjData::T1B(p) = &mut o.data else { unreachable!() };
    let handle = p.f_124;
    p.f_124 = p.f_124.wrapping_add(1);
    *next_order_id = next_order_id.wrapping_add(1);
    let k = p.items.len();
    p.items.push(formats::save::objects::person::Type1BItem { f_50: handle, head: head.clone() });
    if let Some(t) = target {
        o.links.push(crate::world::Link { field: "items", at: [k as u32, 0, 0], target: crate::world::Ref::To(t) });
    }
    LawyerGiven { handle, duplicate }
}

/// `Lawyer_job_remove` 0x760BF0(handle): removes the job whose `+0x50` is `handle` (its target link with it).
/// Returns whether one was removed.
pub fn lawyer_job_remove(w: &mut World, law: ObjId, handle: u32) -> bool {
    let o = w.obj_mut(law);
    let ObjData::T1B(p) = &mut o.data else { return false };
    let Some(k) = p.items.iter().position(|it| it.f_50 == handle) else { return false };
    p.items.remove(k);
    o.links.retain(|l| !(l.field == "items" && l.at[0] == k as u32));
    for l in o.links.iter_mut().filter(|l| l.field == "items" && l.at[0] > k as u32) {
        l.at[0] -= 1;
    }
    true
}

/// The campaign cost of the job card's run for office row (0x6C6C60): the land value byte `+0x68` of every block
/// whose gang byte `+0x6A + g` (g = the player gang's index `+0xF8`) is set, summed, `>> 2`.
pub fn campaign_cost(w: &World, g: usize) -> i32 {
    let s: i32 = w.game.city.blocks.iter().filter(|b| b.v_6a.bytes().get(g).is_some_and(|&v| v != 0)).map(|b| i32::from(b.b_68)).sum();
    s >> 2
}

/// `Lawyer_jobs_check` 0x760880: over the job list `+0xF0` the order times (game `+0x16F8 + 0x20 · type`, the
/// `crime.txt` order time) are summed; per job: 0x26 / 0x2A / 0x2B pass; 0x27 `Lawyer_can_go_straight` 0x761B00
/// ([`crate::gang_week_update::lawyer_can_go_straight`]) < 0 → that code; 0x28 not in an election week (game
/// `+0x2555` = 0) → −9, else unless already a candidate (0x4BCCC0): week > 4 → −1, the territory's blocks
/// (0x4125C0) below the election minimum (0x902894) → −8, cash `+0x514` below the land value / the divisor
/// (0x6DD210 / 0x902814) → −7; 0x29 cash below the job's `+0x20` → −7; any other type → −1. A total above the week
/// (game `+0x86E8`) → −1; else lawyer `+0x120` = the total, which is returned.
pub fn lawyer_check(w: &mut World, gi: usize, law: ObjId) -> i32 {
    lawyer_check_with(w, gi, law, false)
}

/// [`lawyer_check`] for the player's lawyer orders (the job cards): with the Fan rule [`lawyer_multi`] on
/// (docs/fan_orders_qol.md, run 82 m) Bribe officials (0x29) and Employ police (0x26) jobs share one week: the order
/// time of the first of them counts, the others add none (`human_turn::lawyer_week` splits the week between them),
/// and the gang's cash must cover the bribes together (each bribe is still paid when the official accepts). Off: the
/// original's check (one such job a week: each takes the whole week).
pub fn lawyer_check_player(w: &mut World, gi: usize, law: ObjId) -> i32 {
    lawyer_check_with(w, gi, law, lawyer_multi())
}

pub fn lawyer_check_with(w: &mut World, gi: usize, law: ObjId, multi: bool) -> i32 {
    let ObjData::T1B(p) = &w.obj(law).data else { return -1 };
    let jobs: Vec<(u8, i32)> = p.items.iter().map(|it| (it.head.f_10, it.head.f_20.0 as i32)).collect();
    let mut total: u32 = 0;
    let (mut shared, mut bribes) = (false, 0i64);
    for (ty, money) in jobs {
        let week_long = multi && matches!(ty, 0x26 | 0x29);
        if !(week_long && shared) {
            total = total.wrapping_add(w.tables.crimes.get(usize::from(ty)).map_or(0, |c| c.order_time as u32));
        }
        shared |= week_long;
        let money = if multi && ty == 0x29 {
            bribes += i64::from(money);
            bribes.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
        } else {
            money
        };
        match ty {
            0x26 | 0x2A | 0x2B => {}
            0x27 => {
                let r = crate::gang_week_update::lawyer_can_go_straight(w, gi, law);
                if r < 0 {
                    return r;
                }
            }
            0x28 => {
                let week = w.game.chunk23.g_2555;
                if week == 0 {
                    return -9;
                }
                let g = w.gangs[gi].boss;
                if !crate::election_week::load(w).gangs.contains(&Some(g)) {
                    if week > 4 {
                        return -1;
                    }
                    let (eg, _) = crate::gang_ai_handlers9::election_load(w, gi);
                    if eg.blocks < eg.min_blocks {
                        return -8;
                    }
                    if eg.cash < crate::gang_week::campaign_cost(eg.land_value, eg.cost_divisor) {
                        return -7;
                    }
                }
            }
            0x29 => {
                if (crate::week::gang_data(w, gi).cash as i32) < money {
                    return -7;
                }
            }
            _ => return -1,
        }
    }
    if total > plans::WEEK as u32 {
        return -1;
    }
    if let ObjData::T1B(p) = &mut w.obj_mut(law).data {
        p.f_120 = total;
    }
    total as i32
}

/// Fan edition (docs/fan_orders_qol.md, run 82 m): the player's lawyer takes several Bribe Officials / Employ
/// Police orders in one turn. Off by default (Legacy, tests); `main` sets it.
static LAWYER_MULTI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_lawyer_multi(on: bool) {
    LAWYER_MULTI.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn lawyer_multi() -> bool {
    LAWYER_MULTI.load(std::sync::atomic::Ordering::Relaxed)
}

/// A job of the lawyer's list `+0xF0` as the job card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawyerJob {
    pub handle: u32,
    pub kind: u8,
    pub flags: u16,
    pub money: i32,
    pub target: Option<ObjId>,
    /// The block grid `+0x28` (employ police).
    pub grid: formats::save::objects::BitGrid,
}

/// The lawyer's job list `+0xF0` in list order.
pub fn lawyer_jobs(w: &World, law: ObjId) -> Vec<LawyerJob> {
    let ObjData::T1B(p) = &w.obj(law).data else { return vec![] };
    p.items
        .iter()
        .enumerate()
        .map(|(k, it)| LawyerJob {
            handle: it.f_50,
            kind: it.head.f_10,
            flags: crate::tick::people::order_flags(&it.head),
            money: it.head.f_20.0 as i32,
            target: item_target(w, law, k),
            grid: it.head.grid_28.clone(),
        })
        .collect()
}

/// The bribe officials card's price `+0x3144` (0x5B8920): the person's vt `+0x64(player gang)`
/// ([`crate::tick::lawyer_orders::bribe_price`]).
pub fn bribe_price(w: &World, person: ObjId, g: u8) -> i32 {
    crate::tick::lawyer_orders::bribe_price(w, person, g)
}

#[cfg(test)]
mod audit_tests {
    use super::*;

    /// An order for the accountant or the lawyer takes two order numbers: one for the card's head and one for the copy
    /// the queue keeps (0x4C0563 / 0x760B4D). The copy then gets the head's number.
    #[test]
    fn staff_orders_take_two_numbers() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let (mut accountants, mut lawyers) = (0, 0);
        for scene in 1..=10 {
            let save = formats::save::parse(&dir.read(&format!("Scenarios/Scene{scene}.dat")).unwrap()).unwrap();
            let mut w = World::from_save(save, tables.clone());
            let staff = |w: &World, field: &str| (0..w.gangs.len()).find_map(|g| w.obj(w.gangs[g].boss).child_list(field).first().copied());
            if let Some(acc) = staff(&w, "t1a") {
                let mut next = 70;
                assert!(issue_audit(&mut w, acc, acc, 0, &mut next).queued);
                assert_eq!(next, 72, "scene {scene}: accountant");
                assert_eq!(w.obj(acc).data.hood_base().unwrap().routes.last().unwrap().head.f_04, 70);
                accountants += 1;
            }
            if let Some(law) = staff(&w, "t1b") {
                let mut next = 70;
                let mut h = lawyer_head(&w, 0x1E, 0, None, 0, &mut next);
                lawyer_give(&mut w, law, &mut h, None, &mut next);
                assert_eq!(next, 72, "scene {scene}: lawyer");
                let ObjData::T1B(p) = &w.obj(law).data else { unreachable!() };
                assert_eq!(p.items.last().unwrap().head.f_04, 70);
                lawyers += 1;
            }
        }
        assert!(accountants > 0 && lawyers > 0, "{accountants} {lawyers}");
    }

    #[test]
    fn audit_head_fields() {
        let mut id = 7i16;
        let h = audit_head(flag::PRIORITY | flag::WAIT | flag::PRIVATE | flag::REPEAT | flag::PACE, &mut id);
        assert_eq!((h.f_10, h.f_11, h.f_04), (36, 1, 7));
        assert_eq!(id, 8);
        assert_eq!(crate::tick::people::order_flags(&h), flag::PRIORITY | flag::WAIT);
    }
}
