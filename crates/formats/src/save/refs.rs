// SPDX-License-Identifier: GPL-3.0-or-later
//! Save chunk 12: the references between objects (docs/formats/save_objects.md, "Chunk 12").
//!
//! After all objects exist, the loader walks the game's object lists in memory and lets every object read the
//! ids of the objects it points to (saved games: `0x65EBC0`, each object's vtable slot `+0x18`; scenarios:
//! `0x432780`, slot `+0x28`). The ids are turned into pointers with `0x664E30` (people / objects by id) and
//! a few other lookups. Nothing in the chunk says which object comes next: the layout follows the lists
//! filled from the other chunks, so this parser takes the already parsed [`Objects`] and [`GameState`].
//!
//! Every object is represented by a `…Refs` struct in the same order as the object it belongs to (the
//! field docs name the source list); the referenced objects are kept as the stored ids. Two forms recur:
//! `Option<u32>` = `u32 present; if present != 0: u32 id`, and `Vec<u32>` = `i32 n; n × u32 id`
//! (a negative count reads nothing).

use super::city::{City, TileBody};
use super::game::GameState;
use super::header::Layout;
use super::objects::vehicle::RoadVehicle;
use super::objects::chunks::{GangStats, Object, Objects, Resident};
use super::objects::person::*;
use super::report::{EntryData, LastWeekReport};
use crate::cur::Cur;
use crate::{Error, Result};

fn scenario() -> bool {
    super::objects::format() == super::objects::Format::Scenario
}

/// `u32 present; if present != 0: u32 id`.
fn opt(c: &mut Cur) -> Result<Option<u32>> {
    Ok(if c.u32()? != 0 { Some(c.u32()?) } else { None })
}

/// `i32 n; n × u32 id` (a count ≤ 0 reads nothing).
fn ids(c: &mut Cur) -> Result<Vec<u32>> {
    let n = c.u32()? as i32;
    if n <= 0 {
        return Ok(Vec::new());
    }
    if n as usize > (c.d.len() - c.p) / 4 {
        return Err(Error::Invalid(format!("{}: id count {n} at byte {} is too large", c.what, c.p - 4)));
    }
    c.u32s(n as usize)
}

/// Actor part (`0x5A3680`): the base `Entity` reads nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorRefs {
    /// → `+0x48`.
    pub f_48: Option<u32>,
    /// Byte whose low two bits (→ bits 5–6 of `+0x28`) give the number of ids that follow.
    pub count: u8,
    /// → `+0x2C …` (`count & 3` ids, no present flags).
    pub f_2c: Vec<u32>,
}

fn actor(c: &mut Cur) -> Result<ActorRefs> {
    let f_48 = opt(c)?;
    let count = c.u8()?;
    let f_2c = c.u32s((count & 3) as usize)?;
    Ok(ActorRefs { f_48, count, f_2c })
}

/// Reference of one route step (`0x562490`); only step kinds 3, 5, 6, 10, 11, 13 (→ step `+8`) and 12, 15
/// (→ step `+0xC`) store one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRefs {
    /// Index of the step in [`Route::steps`] (top-level steps only; nested steps of kind 6 read nothing).
    pub step: usize,
    pub target: Option<u32>,
}

/// Route (`0x568BE0`; lists of routes `0x569500`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteRefs {
    pub steps: Vec<StepRefs>,
    /// → route `+0x1C`.
    pub f_1c: Option<u32>,
}

fn route(c: &mut Cur, r: &Route) -> Result<RouteRefs> {
    let mut steps = Vec::new();
    for (i, s) in r.steps.iter().enumerate() {
        if matches!(s.kind, 3 | 5 | 6 | 10 | 11 | 13 | 12 | 15) {
            steps.push(StepRefs { step: i, target: opt(c)? });
        }
    }
    Ok(RouteRefs { steps, f_1c: opt(c)? })
}

fn routes(c: &mut Cur, rs: &[Route]) -> Result<Vec<RouteRefs>> {
    rs.iter().map(|r| route(c, r)).collect()
}

/// Person part (`0x4A4570`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRefs {
    pub actor: ActorRefs,
    /// Present when the person has a route (`+0x54`).
    pub route: Option<RouteRefs>,
}

/// Civilian part (`0x5D2500`); also the whole method of types 0x10, 0x15, 0x16, 0x18, 0x24 and the civilian
/// part of 0x20.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CivRefs {
    pub person: PersonRefs,
    /// → `+0x68` (looked up with `0x665660`).
    pub f_68: Option<u32>,
}

fn civ(c: &mut Cur, p: &Civilian) -> Result<CivRefs> {
    let actor = actor(c)?;
    let route = match &p.base.route {
        Some(r) => Some(route(c, r)?),
        None => None,
    };
    Ok(CivRefs { person: PersonRefs { actor, route }, f_68: opt(c)? })
}

/// Types 0x11 (`0x5196F0`) and 0x13 (`0x427C50`), same layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type11Refs {
    pub civ: CivRefs,
    /// Route list `+0x78`.
    pub routes: Vec<RouteRefs>,
    pub f_88: Option<u32>,
    /// → `+0x8C` (the object's `+0x48` part, i.e. a civilian part).
    pub f_8c: Option<u32>,
}

fn t11(c: &mut Cur, p: &Type11) -> Result<Type11Refs> {
    Ok(Type11Refs { civ: civ(c, &p.base)?, routes: routes(c, &p.routes)?, f_88: opt(c)?, f_8c: opt(c)? })
}
fn t13(c: &mut Cur, p: &Type13) -> Result<Type11Refs> {
    Ok(Type11Refs { civ: civ(c, &p.base)?, routes: routes(c, &p.routes)?, f_88: opt(c)?, f_8c: opt(c)? })
}

/// Types 0x12 (`0x748740`) and 0x14 (`0x585770`), same layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type12Refs {
    pub base: Type11Refs,
    /// The `members` list (type 0x11 / 0x13).
    pub members: Vec<Type11Refs>,
    /// 0x12: → `+0xBC`; 0x14: → `+0xB8`.
    pub f_a: Option<u32>,
    pub vehicle: Option<VehicleRefs>,
    /// 0x12: → `+0xC0` (an event of the police department, `0x5785E0`); 0x14: → `+0xBC` (FBI, `0x4F79D0`).
    pub f_b: Option<u32>,
}

fn road_vehicle(c: &mut Cur, o: &Option<RoadVehicle>) -> Result<Option<VehicleRefs>> {
    Ok(match o {
        Some(_) => Some(vehicle(c)?),
        None => None,
    })
}

fn t12(c: &mut Cur, p: &Type12) -> Result<Type12Refs> {
    let base = t11(c, &p.base)?;
    let members = p.members.iter().map(|m| t11(c, m)).collect::<Result<_>>()?;
    let f_a = opt(c)?;
    let vehicle = road_vehicle(c, &p.vehicle)?;
    Ok(Type12Refs { base, members, f_a, vehicle, f_b: opt(c)? })
}
fn t14(c: &mut Cur, p: &Type14) -> Result<Type12Refs> {
    let base = t13(c, &p.base)?;
    let members = p.members.iter().map(|m| t13(c, m)).collect::<Result<_>>()?;
    let f_a = opt(c)?;
    let vehicle = road_vehicle(c, &p.vehicle)?;
    Ok(Type12Refs { base, members, f_a, vehicle, f_b: opt(c)? })
}

/// Type 0x19 (`0x7028E0`; scenarios `0x4321E0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type19Refs {
    pub civ: CivRefs,
    /// → `+0x70`. Scenarios store the id without a present flag (always `Some` there).
    pub f_70: Option<u32>,
}

fn t19(c: &mut Cur, p: &Type19) -> Result<Type19Refs> {
    let civ = civ(c, &p.base)?;
    let f_70 = if scenario() { Some(c.u32()?) } else { opt(c)? };
    Ok(Type19Refs { civ, f_70 })
}

/// Type 0x23 (`0x6EF7F0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type23Refs {
    pub civ: CivRefs,
    pub members: Vec<Type19Refs>,
    /// `i32 n; n × {u32 which; u32 id}` → list `+0x9C`: `which` 0 = an event of the police (type 0x21,
    /// `0x5785E0`), otherwise of the FBI (type 0x22, `0x4F79D0`).
    pub events: Vec<(u32, u32)>,
}

fn t23(c: &mut Cur, p: &Type23) -> Result<Type23Refs> {
    let civ = civ(c, &p.base.base)?;
    let members = p.members.iter().map(|m| t19(c, m)).collect::<Result<_>>()?;
    let n = c.u32()? as i32;
    let mut events = Vec::new();
    for _ in 0..n.max(0) {
        events.push((c.u32()?, c.u32()?));
    }
    Ok(Type23Refs { civ, members, events })
}

/// Hood base (`0x460E20`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoodBaseRefs {
    pub civ: CivRefs,
    /// Route list `+0x88`.
    pub routes: Vec<RouteRefs>,
    pub f_74: Option<u32>,
    pub f_78: Option<u32>,
    pub f_a4: Option<u32>,
}

fn hood_base(c: &mut Cur, p: &HoodBase) -> Result<HoodBaseRefs> {
    Ok(HoodBaseRefs { civ: civ(c, &p.base)?, routes: routes(c, &p.routes)?, f_74: opt(c)?, f_78: opt(c)?, f_a4: opt(c)? })
}

/// Hood, type 0x1D (`0x6F7ED0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoodRefs {
    pub base: HoodBaseRefs,
    pub f_bc: Option<u32>,
    pub f_c0: Option<u32>,
}

fn hood(c: &mut Cur, p: &Hood) -> Result<HoodRefs> {
    Ok(HoodRefs { base: hood_base(c, &p.base)?, f_bc: opt(c)?, f_c0: opt(c)? })
}

/// Type 0x1A (`0x4BF4E0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type1ARefs {
    pub base: HoodBaseRefs,
    /// Route list `+0xFC`.
    pub routes: Vec<RouteRefs>,
    pub f_f4: Option<u32>,
}

fn t1a(c: &mut Cur, p: &Type1A) -> Result<Type1ARefs> {
    Ok(Type1ARefs { base: hood_base(c, &p.base)?, routes: routes(c, &p.routes)?, f_f4: opt(c)? })
}

/// Type 0x1B (`0x75D0F0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type1BRefs {
    pub base: HoodBaseRefs,
    /// → list `+0xAC` (only ids of objects with type > 0x0E are kept).
    pub ids_ac: Vec<u32>,
    /// One per `items` element (list `+0xF0`, `0x567150` on the element's route head).
    pub items: Vec<Option<u32>>,
    /// One id per `pairs` element (list `+0xCC`, → element `+4`; no present flag).
    pub pairs: Vec<u32>,
    /// Route list `+0x110`.
    pub routes: Vec<RouteRefs>,
}

fn t1b(c: &mut Cur, p: &Type1B) -> Result<Type1BRefs> {
    let base = hood_base(c, &p.base)?;
    let ids_ac = ids(c)?;
    let items = p.items.iter().map(|_| opt(c)).collect::<Result<_>>()?;
    let pairs = c.u32s(p.pairs.len())?;
    Ok(Type1BRefs { base, ids_ac, items, pairs, routes: routes(c, &p.routes)? })
}

/// Type 0x1C (`0x4D8340`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type1CRefs {
    pub base: HoodRefs,
    /// List `+0x114`.
    pub hoods: Vec<HoodRefs>,
    pub f_154: Option<u32>,
    /// Route list `+0x140`.
    pub routes: Vec<RouteRefs>,
}

fn t1c(c: &mut Cur, p: &Type1C) -> Result<Type1CRefs> {
    let base = hood(c, &p.base)?;
    let hoods = p.hoods.iter().map(|h| hood(c, h)).collect::<Result<_>>()?;
    Ok(Type1CRefs { base, hoods, f_154: opt(c)?, routes: routes(c, &p.routes)? })
}

/// A [`Plan`] of type 0x1F.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRefs {
    /// Plans of the first list only: the route head (`0x567150`, → plan `+0x1C`).
    pub head: Option<Option<u32>>,
    pub f_58: Option<u32>,
    pub f_6c: Option<u32>,
}

/// Type 0x1F (`0x499070`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type1FRefs {
    pub base: Type1CRefs,
    /// List `+0x200`.
    pub plans_a: Vec<PlanRefs>,
    /// List `+0x258`.
    pub plans_b: Vec<PlanRefs>,
    /// Per element of the `+0x248` array: → `+0`, → `+0x14`.
    pub slots: Vec<(Option<u32>, Option<u32>)>,
    /// List `+0x1A0`.
    pub hoods_a: Vec<HoodRefs>,
    /// List `+0x1E0`.
    pub hoods_b: Vec<HoodRefs>,
    /// List `+0x1C0`.
    pub type1c: Vec<Type1CRefs>,
    /// List `+0x220`.
    pub vehicles: Vec<VehicleRefs>,
}

fn t1f(c: &mut Cur, p: &Type1F) -> Result<Type1FRefs> {
    let base = t1c(c, &p.base)?;
    let plans_a = p.plans_a.iter().map(|_| Ok(PlanRefs { head: Some(opt(c)?), f_58: opt(c)?, f_6c: opt(c)? })).collect::<Result<_>>()?;
    let plans_b = p.plans_b.iter().map(|_| Ok(PlanRefs { head: None, f_58: opt(c)?, f_6c: opt(c)? })).collect::<Result<_>>()?;
    let slots = p.slots.iter().map(|_| Ok((opt(c)?, opt(c)?))).collect::<Result<_>>()?;
    let hoods_a = p.hoods_a.iter().map(|h| hood(c, h)).collect::<Result<_>>()?;
    let hoods_b = p.hoods_b.iter().map(|h| hood(c, h)).collect::<Result<_>>()?;
    let type1c = p.type1c.iter().map(|h| t1c(c, h)).collect::<Result<_>>()?;
    let vehicles = p.vehicles.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    Ok(Type1FRefs { base, plans_a, plans_b, slots, hoods_a, hoods_b, type1c, vehicles })
}

/// References of one hood of any class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnyHoodRefs {
    T1A(Box<Type1ARefs>),
    T1B(Box<Type1BRefs>),
    T1C(Box<Type1CRefs>),
    T1D(Box<HoodRefs>),
    T1F(Box<Type1FRefs>),
}

fn any_hood(c: &mut Cur, h: &AnyHood) -> Result<AnyHoodRefs> {
    Ok(match h {
        AnyHood::T1A(p) => AnyHoodRefs::T1A(Box::new(t1a(c, p)?)),
        AnyHood::T1B(p) => AnyHoodRefs::T1B(Box::new(t1b(c, p)?)),
        AnyHood::T1C(p) => AnyHoodRefs::T1C(Box::new(t1c(c, p)?)),
        AnyHood::T1D(p) => AnyHoodRefs::T1D(Box::new(hood(c, p)?)),
        AnyHood::T1F(p) => AnyHoodRefs::T1F(Box::new(t1f(c, p)?)),
    })
}

/// Any vehicle, types 0x08–0x0D (`0x610BB0`; the base `Entity` reads nothing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleRefs {
    /// → list `+0x28`.
    pub ids_28: Vec<u32>,
    pub f_134: Option<u32>,
    pub f_138: Option<u32>,
    pub f_148: Option<u32>,
}

fn vehicle(c: &mut Cur) -> Result<VehicleRefs> {
    Ok(VehicleRefs { ids_28: ids(c)?, f_134: opt(c)?, f_138: opt(c)?, f_148: opt(c)? })
}

/// Element of the gang's `paths` list (`0x4A7490`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GangPathRefs {
    pub f_4: Option<u32>,
    /// → list `+0xC`.
    pub ids_c: Vec<u32>,
}

/// A node of the gang's tree (`0x674C80`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNodeRefs {
    pub f_10: Option<u32>,
    pub children: Vec<TreeNodeRefs>,
    /// → list `+0x20`.
    pub ids_20: Vec<u32>,
    /// Only for nodes with `f_04 == 0x24`: → `+8`.
    pub f_8: Option<Option<u32>>,
    /// Only for nodes with `f_04 == 0x28`, saved games only: → `+0xC` (a court case, looked up in game
    /// `+0x6F20`). The scenario method `0x42DA80` has no such case.
    /// Was `f_c`.
    pub court_case: Option<Option<u32>>,
}

fn tree_node(c: &mut Cur, n: &TreeNode) -> Result<TreeNodeRefs> {
    let f_10 = opt(c)?;
    let children = super::objects::nested(c, |c| n.children.iter().map(|ch| tree_node(c, ch)).collect::<Result<_>>())?;
    let ids_20 = ids(c)?;
    let f_8 = if n.head.f_04 == 0x24 { Some(opt(c)?) } else { None };
    let f_c = if n.head.f_04 == 0x28 && !scenario() { Some(opt(c)?) } else { None };
    Ok(TreeNodeRefs { f_10, children, ids_20, f_8, court_case: f_c })
}

/// The gang's tree object (`0x6786E0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRefs {
    pub f_4: Option<u32>,
    pub root: Option<TreeNodeRefs>,
}

/// Gang boss, type 0x1E (`0x6CF120`). The tile lists hold map tile coordinates (`u8 x; u8 y`); the game keeps
/// only the tiles of the right kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GangRefs {
    pub base: HoodBaseRefs,
    /// `i32 n; n × {u8 x; u8 y}` → list `+0x1DC` (tiles of kind 3 or 9).
    pub tiles_1dc: Vec<[u16; 2]>,
    /// → list `+0x1FC` (tiles of kind 2).
    pub tiles_1fc: Vec<[u16; 2]>,
    /// → list `+0x21C` (tiles of kind 3 or 9).
    pub tiles_21c: Vec<[u16; 2]>,
    /// `+0x488`.
    pub t1a: Option<Type1ARefs>,
    /// `+0x48C`.
    pub t1b: Option<Type1BRefs>,
    /// List `+0xFC`.
    pub t1f_a: Vec<Type1FRefs>,
    /// List `+0x11C`.
    pub t1f_b: Vec<Type1FRefs>,
    /// List `+0x1BC`.
    pub t1c: Vec<Type1CRefs>,
    /// List `+0x13C`.
    pub hoods_a: Vec<HoodRefs>,
    /// List `+0x15C`.
    pub hoods_b: Vec<HoodRefs>,
    /// List `+0x27C`.
    pub any: Vec<AnyHoodRefs>,
    /// List `+0x19C`.
    pub vehicles: Vec<VehicleRefs>,
    /// List `+0x17C`.
    pub paths: Vec<GangPathRefs>,
    /// `+0x344`.
    pub tree: TreeRefs,
    /// → list `+0x23C` (tiles of kind 6).
    pub tiles_23c: Vec<[u16; 2]>,
    /// → list `+0x25C` (tiles of kind 7).
    pub tiles_25c: Vec<[u16; 2]>,
}

fn tiles(c: &mut Cur) -> Result<Vec<[u16; 2]>> {
    let n = c.u32()? as i32;
    if n > 0 && n as usize > (c.d.len() - c.p) / 2 {
        return Err(Error::Invalid(format!("{}: tile count {n} at byte {} is too large", c.what, c.p - 4)));
    }
    (0..n.max(0)).map(|_| Ok([c.pos()?, c.pos()?])).collect()
}

fn gang(c: &mut Cur, g: &Gang) -> Result<GangRefs> {
    let base = hood_base(c, &g.base)?;
    let tiles_1dc = tiles(c)?;
    let tiles_1fc = tiles(c)?;
    let tiles_21c = tiles(c)?;
    let t1a = match &g.t1a {
        Some(p) => Some(t1a(c, p)?),
        None => None,
    };
    let t1b = match &g.t1b {
        Some(p) => Some(t1b(c, p)?),
        None => None,
    };
    let t1f_a = g.t1f_a.iter().map(|p| t1f(c, p)).collect::<Result<_>>()?;
    let t1f_b = g.t1f_b.iter().map(|p| t1f(c, p)).collect::<Result<_>>()?;
    let t1c = g.t1c.iter().map(|p| t1c(c, p)).collect::<Result<_>>()?;
    let hoods_a = g.hoods_a.iter().map(|p| hood(c, p)).collect::<Result<_>>()?;
    let hoods_b = g.hoods_b.iter().map(|p| hood(c, p)).collect::<Result<_>>()?;
    let any = g.any.0.iter().map(|p| any_hood(c, p)).collect::<Result<_>>()?;
    let vehicles = g.vehicles.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    let paths = g.paths.iter().map(|_| Ok(GangPathRefs { f_4: opt(c)?, ids_c: ids(c)? })).collect::<Result<_>>()?;
    let f_4 = opt(c)?;
    let root = match &g.tree.root {
        Some(n) => Some(tree_node(c, n)?),
        None => None,
    };
    let tree = TreeRefs { f_4, root };
    Ok(GangRefs { base, tiles_1dc, tiles_1fc, tiles_21c, t1a, t1b, t1f_a, t1f_b, t1c, hoods_a, hoods_b, any, vehicles, paths, tree, tiles_23c: tiles(c)?, tiles_25c: tiles(c)? })
}

/// The gang statistics block (`0x41A150`, at game `+0x84A4 + 0x8C·i`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsRefs {
    /// One per goods delivery (its vehicle).
    pub deliveries: Vec<VehicleRefs>,
    /// → `+0x88` of the block.
    pub f_88: Option<u32>,
}

fn stats(c: &mut Cur, s: &GangStats) -> Result<StatsRefs> {
    let deliveries = s.deliveries.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    Ok(StatsRefs { deliveries, f_88: opt(c)? })
}

/// Element of the two link lists of a crime event: `u8 → +0; u32; u32 id → +4` (always 9 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventLink {
    pub b: u8,
    /// Read and ignored.
    pub unused: u32,
    pub id: u32,
}

/// A crime event (`0x723300`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrimeEventRefs {
    /// → `+0x2C` (only used when `+0x20` is 0 or 1).
    pub f_2c: Option<u32>,
    pub f_30: Option<u32>,
    pub f_34: Option<u32>,
    /// `u8 n` (→ `+0x38`), n links (array `+0x3C`).
    pub links_3c: Vec<EventLink>,
    pub f_44: Option<u32>,
    /// `u8 n` (→ `+0xC`), n ids (array `+0x10`; no present flags).
    pub ids_10: Vec<u32>,
    /// `u8 n` (→ `+0x18`), n links (array `+0x1C`).
    pub links_1c: Vec<EventLink>,
}

fn links(c: &mut Cur) -> Result<Vec<EventLink>> {
    let n = c.u8()?;
    (0..n).map(|_| Ok(EventLink { b: c.u8()?, unused: c.u32()?, id: c.u32()? })).collect()
}

fn event(c: &mut Cur) -> Result<CrimeEventRefs> {
    let f_2c = opt(c)?;
    let f_30 = opt(c)?;
    let f_34 = opt(c)?;
    let links_3c = links(c)?;
    let f_44 = opt(c)?;
    let n = c.u8()?;
    let ids_10 = c.u32s(n as usize)?;
    Ok(CrimeEventRefs { f_2c, f_30, f_34, links_3c, f_44, ids_10, links_1c: links(c)? })
}

/// Type 0x21 (`0x571D90`, called on its civilian part at `+0x48`; offsets below are relative to that part).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type21Refs {
    pub civ: CivRefs,
    /// List `+0xB0`.
    pub events: Vec<CrimeEventRefs>,
    /// Lists `+0xD0`, `+0xF0`, … (one per stored list of type 0x12).
    pub type12: Vec<Vec<Type12Refs>>,
    /// List `+0x170`.
    pub type11: Vec<Type11Refs>,
    /// → list `+0x70`.
    pub ids_70: Vec<u32>,
    /// List `+0x90`.
    pub vehicles: Vec<VehicleRefs>,
    /// 80 id lists (10 × 8) → `+0x190 + 0x20·i`.
    pub grid: Vec<Vec<u32>>,
    /// Per element of the 24 item lists (`+0xB90 + 0x20·i`): an id list → element `+8`.
    pub items: Vec<Vec<Vec<u32>>>,
}

fn t21(c: &mut Cur, p: &Type21) -> Result<Type21Refs> {
    let civ = civ(c, &p.base)?;
    let events = p.events.iter().map(|_| event(c)).collect::<Result<_>>()?;
    let type12 = p.type12.iter().map(|l| l.iter().map(|x| t12(c, x)).collect::<Result<Vec<_>>>()).collect::<Result<_>>()?;
    let type11 = p.type11.iter().map(|x| t11(c, x)).collect::<Result<_>>()?;
    let ids_70 = ids(c)?;
    let vehicles = p.vehicles.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    let grid = (0..80).map(|_| ids(c)).collect::<Result<_>>()?;
    let items = p.items.iter().map(|l| l.iter().map(|_| ids(c)).collect::<Result<Vec<_>>>()).collect::<Result<_>>()?;
    Ok(Type21Refs { civ, events, type12, type11, ids_70, vehicles, grid, items })
}

/// Type 0x22 (`0x4F5550`, called on its civilian part at `+0x48`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type22Refs {
    pub civ: CivRefs,
    /// List `+0xF0`.
    pub events: Vec<CrimeEventRefs>,
    /// List `+0x70`.
    pub type14: Vec<Type12Refs>,
    /// List `+0x90`.
    pub type13: Vec<Type11Refs>,
    /// → list `+0xB0`.
    pub ids_b0: Vec<u32>,
    /// List `+0xD0`.
    pub vehicles: Vec<VehicleRefs>,
}

fn t22(c: &mut Cur, p: &Type22) -> Result<Type22Refs> {
    let civ = civ(c, &p.base)?;
    let events = p.events.iter().map(|_| event(c)).collect::<Result<_>>()?;
    let type14 = p.type14.iter().map(|x| t14(c, x)).collect::<Result<_>>()?;
    let type13 = p.type13.iter().map(|x| t13(c, x)).collect::<Result<_>>()?;
    let ids_b0 = ids(c)?;
    let vehicles = p.vehicles.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    Ok(Type22Refs { civ, events, type14, type13, ids_b0, vehicles })
}

/// References of a map object of chunk 15 (only classes with type > 0x0E read anything).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectRefs {
    Actor(ActorRefs),
    /// Types 0x10, 0x15, 0x16, 0x18, 0x24 and the civilian part of 0x20.
    Civ(Box<CivRefs>),
    T11(Box<Type11Refs>),
    T12(Box<Type12Refs>),
    T13(Box<Type11Refs>),
    T14(Box<Type12Refs>),
    T19(Box<Type19Refs>),
    Hood(Box<AnyHoodRefs>),
    Gang(Box<GangRefs>),
    T21(Box<Type21Refs>),
    T22(Box<Type22Refs>),
    T23(Box<Type23Refs>),
}

fn object(c: &mut Cur, o: &Object) -> Result<Option<ObjectRefs>> {
    use ObjectRefs as R;
    Ok(Some(match o {
        Object::Plain(_) | Object::T07(_) | Object::Tram(_) | Object::Train(_) | Object::Vehicle0B(_) | Object::Truck(_) | Object::Car(_) => return Ok(None),
        Object::Actor(_) => R::Actor(actor(c)?),
        Object::Civilian(p) => R::Civ(Box::new(civ(c, p)?)),
        Object::T15(p) => R::Civ(Box::new(civ(c, &p.base)?)),
        Object::T16(p) => R::Civ(Box::new(civ(c, &p.base)?)),
        Object::T18(p) => R::Civ(Box::new(civ(c, &p.base)?)),
        Object::T24(p) => R::Civ(Box::new(civ(c, &p.base)?)),
        Object::T20(p) => R::Civ(Box::new(civ(c, &p.base)?)),
        Object::T11(p) => R::T11(Box::new(t11(c, p)?)),
        Object::T12(p) => R::T12(Box::new(t12(c, p)?)),
        Object::T13(p) => R::T13(Box::new(t13(c, p)?)),
        Object::T14(p) => R::T14(Box::new(t14(c, p)?)),
        Object::T19(p) => R::T19(Box::new(t19(c, p)?)),
        Object::T1A(p) => R::Hood(Box::new(AnyHoodRefs::T1A(Box::new(t1a(c, p)?)))),
        Object::T1B(p) => R::Hood(Box::new(AnyHoodRefs::T1B(Box::new(t1b(c, p)?)))),
        Object::T1C(p) => R::Hood(Box::new(AnyHoodRefs::T1C(Box::new(t1c(c, p)?)))),
        Object::Hood(p) => R::Hood(Box::new(AnyHoodRefs::T1D(Box::new(hood(c, p)?)))),
        Object::T1F(p) => R::Hood(Box::new(AnyHoodRefs::T1F(Box::new(t1f(c, p)?)))),
        Object::Gang(p) => R::Gang(Box::new(gang(c, p)?)),
        Object::T21(p) => R::T21(Box::new(t21(c, p)?)),
        Object::T22(p) => R::T22(Box::new(t22(c, p)?)),
        Object::T23(p) => R::T23(Box::new(t23(c, p)?)),
    }))
}

/// A building tile of the city map (tile classes derived from `0x523FD0`, vtable slot `+0x10` = `0x524500`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileRefs {
    /// Index in [`City::blocks`].
    pub block: u32,
    /// Index in [`super::city::Block::tiles`] (file order).
    pub tile: u8,
    /// → tile `+0x2C`.
    pub f_2c: Option<u32>,
    /// → tile `+0x30`.
    pub f_30: Option<u32>,
}

fn is_building_tile(b: &TileBody) -> bool {
    !matches!(b, TileBody::Kind0 { .. } | TileBody::Kind0B { .. } | TileBody::Plain)
}

fn map(c: &mut Cur, city: &City) -> Result<Vec<TileRefs>> {
    let mut out = Vec::new();
    for (bi, b) in city.blocks.iter().enumerate() {
        // The block keeps its tiles in pointer slot `i + 5 j` for file tile `5 i + j`; the walk goes by slot.
        for s in 0..25 {
            let k = 5 * (s % 5) + s / 5;
            if is_building_tile(&b.tiles[k].body) {
                out.push(TileRefs { block: bi as u32, tile: k as u8, f_2c: opt(c)?, f_30: opt(c)? });
            }
        }
    }
    Ok(out)
}

/// References of one entry of the last-week report (`0x437150`): a `u32` kind (the entry's kind again) and
/// then by kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportRefs {
    /// Kinds 0, 4, 7 (and 2 with its object): the report object's route head (`0x567150`).
    Object(Option<u32>),
    /// Kinds 1, 10, 11, 20: → data `+8`.
    Id(u32),
    /// Kind 9: → buffer `+4` (looked up with `0x666B80`).
    Kind9(u32),
    /// Kind 19: → buffer `+0`, `+4`.
    Pair(u32, u32),
    /// Kinds 3, 5, 6, 8, 12–18, 21 and kind 2 without object.
    None,
}

fn report(c: &mut Cur, r: &LastWeekReport) -> Result<Vec<ReportRefs>> {
    if scenario() && !r.entries.is_empty() {
        // The scenario method `0x42DF00` uses another kind table (kinds up to 0x14); no shipped scenario has
        // report entries, so it is not implemented.
        return Err(Error::Invalid("save chunk 12: report entries in the scenario layout are not supported".into()));
    }
    let mut out = Vec::new();
    for e in &r.entries {
        let k = c.u32()?;
        if k != e.kind {
            return Err(Error::Invalid(format!("save chunk 12: report entry kind {k}, expected {}", e.kind)));
        }
        out.push(match k {
            0 | 4 | 7 => ReportRefs::Object(opt(c)?),
            2 => match &e.data {
                EntryData::OptObject { object: Some(_), .. } => ReportRefs::Object(opt(c)?),
                _ => ReportRefs::None,
            },
            1 | 10 | 11 | 20 => ReportRefs::Id(c.u32()?),
            9 => ReportRefs::Kind9(c.u32()?),
            19 => ReportRefs::Pair(c.u32()?, c.u32()?),
            0..=21 => ReportRefs::None,
            _ => return Err(Error::Invalid(format!("save chunk 12: report entry kind {k}"))),
        });
    }
    Ok(out)
}

/// Chunk 12.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refs {
    /// The building tiles of the map, block by block (row by row), each block's tiles in pointer-slot order.
    pub tiles: Vec<TileRefs>,
    /// Game list `+0x04` = chunk 5 `residents`, same order.
    pub residents: Vec<CivRefs>,
    /// Game list `+0x144` = chunk 5 `t24`.
    pub t24: Vec<CivRefs>,
    /// Game list `+0x27C` = chunk 5 `actors`. (List `+0xC4`, the junctions, reads nothing.)
    pub actors: Vec<ActorRefs>,
    /// Game list `+0xE4` = chunk 22 `t15`.
    pub t15: Vec<CivRefs>,
    /// Game list `+0x104` = chunk 22 `t16`.
    pub t16: Vec<CivRefs>,
    /// Game list `+0x44` = chunk 5 `t23`.
    pub t23: Vec<Type23Refs>,
    /// Game list `+0x64` = chunk 5 `hoods`.
    pub hoods: Vec<HoodRefs>,
    /// Game list `+0x124` = chunk 5 `mixed_a`.
    pub mixed_a: Vec<AnyHoodRefs>,
    /// Game list `+0x1A4` = chunk 5 `mixed_b` (saved games only).
    pub mixed_b: Vec<AnyHoodRefs>,
    /// Game list `+0x24` = chunk 15 `objects`: (index in that list, refs) for the objects with type > 0x0E.
    pub objects: Vec<(u32, ObjectRefs)>,
    /// Gangs 0–3 (chunks 6–9) and their statistics blocks.
    pub gangs: Vec<(GangRefs, StatsRefs)>,
    /// Game `+0x2A0` = chunk 10 `t22`.
    pub t22: Option<Type22Refs>,
    /// Game `+0x29C` = chunk 10 `t21`.
    pub t21: Option<Type21Refs>,
    /// Game `+0x2A4` = chunk 5 `t20` (its civilian part).
    pub t20: Option<CivRefs>,
    /// Game `+0x218` = chunk 14 `train`.
    pub train: VehicleRefs,
    /// Game lists `+0x21C`, `+0x23C`, `+0x25C` = chunk 14 `trams`, `trucks`, `cars`.
    pub trams: Vec<VehicleRefs>,
    pub trucks: Vec<VehicleRefs>,
    pub cars: Vec<VehicleRefs>,
    /// One per entry of the last-week report (chunk 18), via `0x437A20`.
    pub report: Vec<ReportRefs>,
    /// `u32 n; n × u32` → the six slots at game `+0x1E4` (count → `+0x2EE4`).
    pub g_1e4: Vec<u32>,
    /// Game list `+0x23CC` = chunk 5 `t7219` (`0x7228C0`: → `+0x28`). (List `+0x2A8` of chunk 20 is empty in
    /// every file.)
    pub t7219: Vec<Option<u32>>,
    /// The sub-object at game `+0x2554` (the one chunk 23 fills; `0x4BBEA0`, scenarios `0x42E150`):
    /// → its `+0xC`, `+0x10`, `+0x14`, `+0x18`, `+0x1C`, `+0x20`.
    pub g_2554: [Option<u32>; 6],
    /// The present slots of game `+0x6F78` (chunk 2 `slots`, `0x47C720`): (slot index, → `+0x18`, → `+0x1C`).
    pub slots: Vec<(u16, Option<u32>, Option<u32>)>,
    /// Per player (game `+0x2E0 + 0x44·i`): four id lists (the first goes to a set at `+0x2E0`, the other
    /// three are added with `0x435ED0`).
    pub players: Vec<[Vec<u32>; 4]>,
}

/// Parses chunk 12 (saved games / tutorials: `0x65EBC0`; scenarios: `0x432780`, which walks the same lists
/// except that there is no second mixed hood list).
fn parse_lists(c: &mut Cur, g: &GameState, o: &Objects) -> Result<(Refs, Vec<u32>)> {
    let tiles = map(c, &g.city)?;
    let c5 = &o.chunk5;
    let residents = c5
        .residents
        .iter()
        .map(|r| match r {
            Resident::Civilian(p) => civ(c, p),
            Resident::T18(p) => civ(c, &p.base),
        })
        .collect::<Result<_>>()?;
    let t24 = c5.t24.iter().map(|p| civ(c, &p.base)).collect::<Result<_>>()?;
    let actors = c5.actors.iter().map(|_| actor(c)).collect::<Result<_>>()?;
    let t15 = o.chunk22.t15.iter().map(|p| civ(c, &p.base)).collect::<Result<_>>()?;
    let t16 = o.chunk22.t16.iter().map(|p| civ(c, &p.base)).collect::<Result<_>>()?;
    let t23 = c5.t23.iter().map(|p| t23(c, p)).collect::<Result<_>>()?;
    let hoods = c5.hoods.iter().map(|p| hood(c, p)).collect::<Result<_>>()?;
    let mixed_a = c5.mixed_a.iter().map(|h| any_hood(c, &h.0)).collect::<Result<_>>()?;
    let mixed_b = match &c5.mixed_b.0 {
        Some(l) => l.iter().map(|h| any_hood(c, &h.0)).collect::<Result<_>>()?,
        None => Vec::new(),
    };
    let mut objects = Vec::new();
    for (i, ob) in o.chunk15.objects.iter().enumerate() {
        if let Some(r) = object(c, ob)? {
            objects.push((i as u32, r));
        }
    }
    let mut gangs = Vec::new();
    for (gg, st) in [(&o.chunk6.gang, &o.chunk6.stats), (&o.chunk7.gang, &o.chunk7.stats)]
    .into_iter()
    // a Fan V2 file of 2..3 gangs has no gang 2 / 3 (run 82 ab)
    .chain(o.chunk8.iter().chain(&o.chunk9.gang3).map(|m| (&m.gang, &m.stats)))
    .chain(o.more_gangs.iter().map(|m| (&m.gang, &m.stats)))
    {
        let a = gang(c, gg)?;
        gangs.push((a, stats(c, st)?));
    }
    let t22 = match &o.chunk10.t22 {
        Some(p) => Some(t22(c, p)?),
        None => None,
    };
    let t21 = match &o.chunk10.t21 {
        Some(p) => Some(t21(c, p)?),
        None => None,
    };
    let t20 = match &c5.t20 {
        Some(p) => Some(civ(c, &p.base)?),
        None => None,
    };
    let train = vehicle(c)?;
    let c14 = &o.chunk14;
    let trams = c14.trams.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    let trucks = c14.trucks.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    let cars = c14.cars.iter().map(|_| vehicle(c)).collect::<Result<_>>()?;
    let report = report(c, &g.report)?;
    let g_1e4 = ids(c)?;
    let (marker_people, Tail { t7219, g_2554, slots, players }) = markers_then_tail(c, g, o)?;
    let refs = Refs {
        tiles,
        residents,
        t24,
        actors,
        t15,
        t16,
        t23,
        hoods,
        mixed_a,
        mixed_b,
        objects,
        gangs,
        t22,
        t21,
        t20,
        train,
        trams,
        trucks,
        cars,
        report,
        g_1e4,
        t7219,
        g_2554,
        slots,
        players,
    };
    Ok((refs, marker_people))
}

/// The part of chunk 12 after the markers of game list `+0x2A8`.
struct Tail {
    t7219: Vec<Option<u32>>,
    g_2554: [Option<u32>; 6],
    slots: Vec<(u16, Option<u32>, Option<u32>)>,
    players: Vec<[Vec<u32>; 4]>,
}

fn tail(c: &mut Cur, g: &GameState, o: &Objects) -> Result<Tail> {
    let t7219 = o.chunk5.t7219.iter().map(|_| opt(c)).collect::<Result<_>>()?;
    let g_2554 = [opt(c)?, opt(c)?, opt(c)?, opt(c)?, opt(c)?, opt(c)?];
    let mut slots = Vec::new();
    for (i, s) in g.city.slots.iter().enumerate() {
        if s.is_some() {
            slots.push((i as u16, opt(c)?, opt(c)?));
        }
    }
    // the tram lines' queues: one per avenue pair (4; a Fan V2 large city's 4 + its `avenues_more`, run 82 c)
    let lines = 4 + g.city.avenues_more.len();
    let players = (0..lines).map(|_| Ok([ids(c)?, ids(c)?, ids(c)?, ids(c)?])).collect::<Result<_>>()?;
    Ok(Tail { t7219, g_2554, slots, players })
}

/// Game list `+0x2A8` (the markers of chunk 20), then the [`Tail`]. `Save_write_refs` 0x65F460 writes for each
/// marker (0x5215D0) the ids (`+0x40`) of its people list `+0x28` and of its second list `+0x48`, with **no
/// counts**; the loader's reader 0x5216E0 (called at 0x65EFD0) reads a count and its ids for each of the two, so the
/// original cannot read back a file with a marker (docs/tick-compare.md E; only a mid-week save has markers:
/// `World_cleanup_week` 0x663A00 empties the list at every week end). The number of ids is not in the file: it is the
/// smallest for which the rest of the chunk parses exactly to its end without a present reference to id 0 (0 without
/// markers). The ids are returned flat, marker by marker. A save made with switch GZ3 has two counts of 0 per marker
/// instead; they fit in the same way and come back as they are.
fn markers_then_tail(c: &mut Cur, g: &GameState, o: &Objects) -> Result<(Vec<u32>, Tail)> {
    if g.chunk20.entries.is_empty() {
        return Ok((Vec::new(), tail(c, g, o)?));
    }
    let start = c.p;
    for k in 0..=(c.d.len() - start) / 4 {
        let mut t = Cur { d: c.d, p: start + 4 * k, what: c.what, wide: c.wide };
        if let Ok(r) = tail(&mut t, g, o) {
            // a length that fits but reads a person id as a present flag gives a reference to id 0: not the file
            // (a shipped save with markers: 1 and 2 ids both fit, 2 is right)
            let zero = r.t7219.iter().chain(&r.g_2554).chain(r.slots.iter().flat_map(|s| [&s.1, &s.2])).any(|v| *v == Some(0));
            if t.p == t.d.len() && !zero {
                let people = c.u32s(k)?;
                c.p = t.p;
                return Ok((people, r));
            }
        }
    }
    Err(Error::Invalid(format!("{}: the markers' people at byte {start}: no length fits the rest", c.what)))
}

/// Parses chunk 12; it must be consumed exactly.
pub fn parse(data: &[u8], g: &GameState, o: &Objects) -> Result<Refs> {
    Ok(parse_with_markers(data, g, o)?.0)
}

/// [`parse`], and the people ids of the chunk-20 markers it holds ([`markers_then_tail`]; `Chunk20::people`).
pub fn parse_with_markers(data: &[u8], g: &GameState, o: &Objects) -> Result<(Refs, Vec<u32>)> {
    let mut c = Cur::new(data, "save chunk 12");
    let fmt = match g.layout {
        Layout::Saved => super::objects::Format::Save,
        Layout::Scenario => super::objects::Format::Scenario,
    };
    let r = super::objects::with_format(fmt, || parse_lists(&mut c, g, o))?;
    super::finish(&c, 12)?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    /// Spot checks on `Week 25.011` (counts cross-checked with the emulator log: 7442 tile reads of
    /// `0x524500`, 217 report entries, 1062 slots) and one scenario.
    #[test]
    fn known_values() {
        let Some(g) = crate::test_game_dir() else { return };
        let Ok(bytes) = std::fs::read(g.path("Saved Games/Week 25.011")) else {
            eprintln!("skipped: the install has no Saved Games/Week 25.011");
            return;
        };
        let s = super::super::parse(&bytes).unwrap();
        let r = &s.refs;
        assert_eq!(r.tiles.len(), 7442);
        assert_eq!(r.report.len(), 217);
        assert_eq!(r.slots.len(), 1062);
        assert_eq!(r.gangs.len(), 4);
        assert_eq!(r.players.len(), 4);
        assert_eq!(r.residents.len(), s.objects.chunk5.residents.len());
        assert!(r.t21.is_some() && r.t22.is_some());
        assert_eq!(r.t21.as_ref().unwrap().grid.len(), 80);
        let scene = super::super::parse(&std::fs::read(g.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        assert!(scene.refs.mixed_b.is_empty());
        assert!(scene.refs.report.is_empty());
    }

    /// Chunk 12 with two markers in chunk 20: the original's reader 0x5216E0 takes a count and ids twice per marker,
    /// so only counted people let it end where the rest begins. The flat ids it writes itself and a file without them
    /// do not; two counts of 0 per marker (switch GZ3) do. This crate reads each of them back.
    #[test]
    fn only_counted_marker_people_suit_the_original_reader() {
        use super::{ids, parse_with_markers, tail, Cur};
        use crate::save::write_chunks::refs;
        let Some(g) = crate::test_game_dir() else { return };
        let mut s = super::super::parse(&std::fs::read(g.path("Tutorials/Tutorial1.dat")).unwrap()).unwrap();
        s.game.chunk20.entries = vec![Default::default(); 2];
        // where the markers' people start
        s.game.chunk20.people = vec![0xDEAD_BEEF];
        let start = refs(&s.refs, &s.game).windows(4).position(|w| w == 0xDEAD_BEEFu32.to_le_bytes()).unwrap();
        for (people, readable) in [(vec![5, 6], false), (vec![], false), (vec![0; 4], true), (vec![1, 5, 0, 1, 6, 0], true)] {
            s.game.chunk20.people = people.clone();
            let d = refs(&s.refs, &s.game);
            let mut c = Cur::new(&d, "chunk 12");
            c.p = start;
            let whole = (0..4).all(|_| ids(&mut c).is_ok()) && tail(&mut c, &s.game, &s.objects).is_ok() && c.p == d.len();
            assert_eq!(whole, readable, "{people:?}");
            let (back, same) = parse_with_markers(&d, &s.game, &s.objects).unwrap();
            assert!(back == s.refs && same == people, "{people:?} read back as {same:?}");
        }
    }

    /// Debugging aid: compares the read offsets of [`super::parse`] with the emulator log of the real loader
    /// (`$EMU_LOG`, default `re/extract/emu_week25.tsv`, columns chunk, chunk_off, size, …, caller) for
    /// `$EMU_FILE` (default `Saved Games/Week 25.011`), read by read.
    #[test]
    #[ignore]
    fn compare_with_emulator() {
        let Some(g) = crate::test_game_dir() else { return };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let log = std::env::var("EMU_LOG").map(Into::into).unwrap_or(root.join("re/extract/emu_week25.tsv"));
        let file = std::env::var("EMU_FILE").unwrap_or("Saved Games/Week 25.011".into());
        let Ok(t) = std::fs::read_to_string(&log) else { return };
        let emu: Vec<(usize, String)> = t
            .lines()
            .skip(1)
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                (f[0] == "12").then(|| (f[1].parse().unwrap(), f[6].to_string()))
            })
            .collect();
        let raw = crate::chunks::load_packed(&std::fs::read(g.path(&file)).unwrap()).unwrap();
        let find = |id: u8| Ok(raw.iter().find(|c| c.id == id).unwrap().data.as_slice());
        let game = super::super::game::GameState::parse(find).unwrap();
        let objects = super::super::objects::chunks::Objects::parse(find, game.layout).unwrap();
        crate::cur::TRACE.with(|t| *t.borrow_mut() = Some(Vec::new()));
        let r = super::parse(find(12).unwrap(), &game, &objects);
        let mine = crate::cur::TRACE.with(|t| t.borrow_mut().take().unwrap());
        let bad = (0..mine.len().max(emu.len())).find(|&i| mine.get(i) != emu.get(i).map(|e| &e.0));
        match bad {
            Some(i) => {
                let lo = i.saturating_sub(6);
                eprintln!("first difference at read {i} of {} (emulator {}):", mine.len(), emu.len());
                for j in lo..(i + 4) {
                    eprintln!("  {j}: mine {:?}  emu {:?}", mine.get(j), emu.get(j));
                }
            }
            None => eprintln!("all {} reads match", mine.len()),
        }
        eprintln!("result: {:?}", r.as_ref().map(|_| ()));
        assert!(bad.is_none());
    }
}

