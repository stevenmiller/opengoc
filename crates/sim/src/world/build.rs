// SPDX-License-Identifier: GPL-3.0-or-later
//! Turning the parsed save objects (and their chunk-12 references) into world objects.
//!
//! Objects are registered in the order the original loader `0x657D90` constructs them: chunk by chunk in its read
//! order (5, 22, 15, 6–9, 10, 14), each object before the objects it owns, those in read order. References are
//! first stored as [`Ref::Unresolved`] and resolved afterwards (`super::resolve`).

use super::object::*;
use formats::save::objects::vehicle::{RoadVehicle, Garage, Train};
use formats::save::objects::chunks::Object as SaveObject;
use formats::save::objects::person::*;
use formats::save::refs::*;

/// Names of the five lists of type 0x12 in type 0x21 (four in scenarios).
const T12_LISTS: [&str; 5] = ["type12.0", "type12.1", "type12.2", "type12.3", "type12.4"];

#[derive(Default)]
pub(super) struct Builder {
    slots: Vec<Option<Object>>,
    pub(super) gang_tiles: std::collections::HashMap<ObjId, GangTiles>,
}

/// Collects the links of one object.
#[derive(Default)]
struct L(Vec<Link>);

impl L {
    fn push(&mut self, field: &'static str, at: [u32; 3], target: Ref) {
        self.0.push(Link { field, at, target });
    }
    fn opt(&mut self, field: &'static str, at: [u32; 3], v: Option<u32>, lookup: Lookup) {
        self.push(field, at, match v {
            Some(id) => Ref::Unresolved { id, lookup },
            None => Ref::Null,
        });
    }
    fn id(&mut self, field: &'static str, at: [u32; 3], id: u32, lookup: Lookup) {
        self.push(field, at, Ref::Unresolved { id, lookup });
    }
    fn ids(&mut self, field: &'static str, i: u32, v: &[u32]) {
        for (j, &id) in v.iter().enumerate() {
            self.id(field, [i, j as u32, 0], id, Lookup::ById);
        }
    }

    fn actor(&mut self, r: &ActorRefs) {
        self.opt("+0x48", [0; 3], r.f_48, Lookup::ById);
        self.ids("+0x2C", 0, &r.f_2c);
    }
    /// One route: `step` links (at = [route, step index, 0]) and the route's `+0x1C`.
    fn route(&mut self, names: (&'static str, &'static str), i: u32, r: &RouteRefs) {
        for s in &r.steps {
            self.opt(names.0, [i, s.step as u32, 0], s.target, Lookup::ById);
        }
        self.opt(names.1, [i, 0, 0], r.f_1c, Lookup::ById);
    }
    fn routes(&mut self, names: (&'static str, &'static str), rs: &[RouteRefs]) {
        for (i, r) in rs.iter().enumerate() {
            self.route(names, i as u32, r);
        }
    }
    fn civ(&mut self, r: &CivRefs) {
        self.actor(&r.person.actor);
        if let Some(rt) = &r.person.route {
            self.route(("route.step", "route.+0x1C"), 0, rt);
        }
        self.opt("+0x68", [0; 3], r.f_68, Lookup::Chunk20);
    }
    fn t11(&mut self, r: &Type11Refs) {
        self.civ(&r.civ);
        self.routes(("routes_78.step", "routes_78.+0x1C"), &r.routes);
        self.opt("+0x88", [0; 3], r.f_88, Lookup::ById);
        self.opt("+0x8C", [0; 3], r.f_8c, Lookup::ById);
    }
    fn hood_base(&mut self, r: &HoodBaseRefs) {
        self.civ(&r.civ);
        self.routes(("routes_88.step", "routes_88.+0x1C"), &r.routes);
        self.opt("+0x74", [0; 3], r.f_74, Lookup::ById);
        self.opt("+0x78", [0; 3], r.f_78, Lookup::ById);
        self.opt("+0xA4", [0; 3], r.f_a4, Lookup::ById);
    }
    fn hood(&mut self, r: &HoodRefs) {
        self.hood_base(&r.base);
        self.opt("+0xBC", [0; 3], r.f_bc, Lookup::ById);
        self.opt("+0xC0", [0; 3], r.f_c0, Lookup::ById);
    }
    fn vehicle(&mut self, r: &VehicleRefs) {
        self.ids("+0x28", 0, &r.ids_28);
        self.opt("+0x134", [0; 3], r.f_134, Lookup::ById);
        self.opt("+0x138", [0; 3], r.f_138, Lookup::ById);
        self.opt("+0x148", [0; 3], r.f_148, Lookup::ById);
    }
    /// Crime event (`0x723300`). `f_20` = the event's `+0x20` (its `+0x2C` id is looked up only when 0 or 1).
    /// Link lists: at = [element, its byte `+0`, 0].
    fn event(&mut self, r: &CrimeEventRefs, f_20: u32) {
        let lk = if f_20 <= 1 { Lookup::ById } else { Lookup::Ignored };
        self.opt("+0x2C", [0; 3], r.f_2c, lk);
        self.opt("+0x30", [0; 3], r.f_30, Lookup::ById);
        self.opt("+0x34", [0; 3], r.f_34, Lookup::ById);
        for (k, l) in r.links_3c.iter().enumerate() {
            self.id("+0x3C", [k as u32, l.b as u32, 0], l.id, Lookup::ById);
        }
        self.opt("+0x44", [0; 3], r.f_44, Lookup::ById);
        self.ids("+0x10", 0, &r.ids_10);
        for (k, l) in r.links_1c.iter().enumerate() {
            self.id("+0x1C", [k as u32, l.b as u32, 0], l.id, Lookup::ById);
        }
    }
}

type Owner = Option<(ObjId, &'static str)>;

/// Gang data that is not an object field: chunk 12's tile lists (`u8 x, u8 y` map tiles).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct GangTiles {
    /// → list `+0x1DC` (tiles of kind 3 or 9).
    pub tiles_1dc: Vec<[u16; 2]>,
    /// → list `+0x1FC` (tiles of kind 2).
    pub tiles_1fc: Vec<[u16; 2]>,
    /// → list `+0x21C` (tiles of kind 3 or 9).
    pub tiles_21c: Vec<[u16; 2]>,
    /// → list `+0x23C` (tiles of kind 6).
    pub tiles_23c: Vec<[u16; 2]>,
    /// → list `+0x25C` (tiles of kind 7).
    pub tiles_25c: Vec<[u16; 2]>,
}

impl Builder {
    pub fn into_objects(self) -> Vec<Object> {
        self.slots.into_iter().map(|o| o.expect("world: object slot never filled")).collect()
    }

    pub fn reserve(&mut self) -> ObjId {
        self.slots.push(None);
        ObjId(self.slots.len() as u32 - 1)
    }

    fn put(&mut self, id: ObjId, class: Class, owner: Owner, data: ObjData, children: Vec<ChildList>, links: L) {
        let game_id = data.game_id();
        self.slots[id.index()] = Some(Object { class, game_id, owner, data, children, links: links.0 });
    }

    /// An object without owned objects.
    fn leaf(&mut self, class: Class, owner: Owner, data: ObjData, links: L) -> ObjId {
        let id = self.reserve();
        self.put(id, class, owner, data, Vec::new(), links);
        id
    }

    fn list<T, R>(
        &mut self,
        parent: ObjId,
        field: &'static str,
        items: Vec<T>,
        refs: Option<&[R]>,
        mut f: impl FnMut(&mut Self, T, Option<&R>, Owner) -> ObjId,
    ) -> ChildList {
        let ids = items.into_iter().enumerate().map(|(k, x)| f(self, x, refs.and_then(|r| r.get(k)), Some((parent, field)))).collect();
        ChildList { field, ids }
    }

    // ---- vehicles ----

    pub fn road_vehicle(&mut self, o: RoadVehicle, r: Option<&VehicleRefs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.vehicle(r);
        }
        match o {
            RoadVehicle::Truck(b) => self.leaf(Class::Truck, owner, ObjData::Truck(b), l),
            RoadVehicle::Car(b) => self.leaf(Class::Car, owner, ObjData::Car(b), l),
        }
    }

    /// A vehicle of the game lists (types 0x08, 0x0B, 0x0C, 0x0D; 0x09 see [`Builder::train`]).
    pub fn vehicle(&mut self, class: Class, data: ObjData, r: Option<&VehicleRefs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.vehicle(r);
        }
        self.leaf(class, owner, data, l)
    }

    pub fn train(&mut self, mut b: Train, r: Option<&VehicleRefs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.vehicle(r);
        }
        let carriages = std::mem::take(&mut b.carriages.0);
        let ids = carriages.into_iter().map(|p| self.leaf(Class::TrainCarriage, Some((id, "carriages")), ObjData::TrainCarriage(Box::new(p)), L::default())).collect();
        self.put(id, Class::Train, owner, ObjData::Train(Box::new(b)), vec![ChildList { field: "carriages", ids }], l);
        id
    }

    /// The vehicles of a `Garage` part (no references of their own in chunk 12).
    fn garage(&mut self, p: &mut Garage, parent: ObjId) -> [ChildList; 2] {
        let d = std::mem::take(&mut p.cars);
        let c = std::mem::take(&mut p.trucks);
        let cars = d.into_iter().map(|b| self.leaf(Class::Car, Some((parent, "garage.cars")), ObjData::Car(Box::new(b)), L::default())).collect();
        let trucks = c.into_iter().map(|b| self.leaf(Class::Truck, Some((parent, "garage.trucks")), ObjData::Truck(Box::new(b)), L::default())).collect();
        [ChildList { field: "garage.cars", ids: cars }, ChildList { field: "garage.trucks", ids: trucks }]
    }

    // ---- people ----

    pub fn actor(&mut self, a: Actor, r: Option<&ActorRefs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.actor(r);
        }
        self.leaf(Class::Actor, owner, ObjData::Actor(Box::new(a)), l)
    }

    /// Classes whose references are just the civilian part: 0x10, 0x15, 0x16, 0x18, 0x24.
    pub fn civ(&mut self, class: Class, mut data: ObjData, r: Option<&CivRefs>, owner: Owner) -> ObjId {
        if let ObjData::T24(p) = &mut data {
            // The scenario loader has its own level initialization; this byte is saved-game-only.
            if p.f_9a.0.is_some() {
                p.f_90 = loaded_informer_flags(p.f_90);
            }
        }
        let mut l = L::default();
        if let Some(r) = r {
            l.civ(r);
        }
        self.leaf(class, owner, data, l)
    }

    pub fn t11(&mut self, p: Type11, r: Option<&Type11Refs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.t11(r);
        }
        self.leaf(Class::T11, owner, ObjData::T11(Box::new(p)), l)
    }

    pub fn t13(&mut self, p: Type13, r: Option<&Type11Refs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.t11(r);
        }
        self.leaf(Class::T13, owner, ObjData::T13(Box::new(p)), l)
    }

    pub fn t12(&mut self, mut p: Type12, r: Option<&Type12Refs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.t11(&r.base);
            l.opt("+0xBC", [0; 3], r.f_a, Lookup::ById);
            l.opt("+0xC0", [0; 3], r.f_b, Lookup::EventOf21);
        }
        let members = self.list(id, "members", std::mem::take(&mut p.members), r.map(|r| r.members.as_slice()), |b, x, r, o| b.t11(x, r, o));
        let vehicle = p.vehicle.take().map(|o| self.road_vehicle(o, r.and_then(|r| r.vehicle.as_ref()), Some((id, "vehicle"))));
        let children = vec![members, ChildList { field: "vehicle", ids: vehicle.into_iter().collect() }];
        self.put(id, Class::T12, owner, ObjData::T12(Box::new(p)), children, l);
        id
    }

    pub fn t14(&mut self, mut p: Type14, r: Option<&Type12Refs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.t11(&r.base);
            l.opt("+0xB8", [0; 3], r.f_a, Lookup::ById);
            l.opt("+0xBC", [0; 3], r.f_b, Lookup::EventOf22);
        }
        let members = self.list(id, "members", std::mem::take(&mut p.members), r.map(|r| r.members.as_slice()), |b, x, r, o| b.t13(x, r, o));
        let vehicle = p.vehicle.take().map(|o| self.road_vehicle(o, r.and_then(|r| r.vehicle.as_ref()), Some((id, "vehicle"))));
        let children = vec![members, ChildList { field: "vehicle", ids: vehicle.into_iter().collect() }];
        self.put(id, Class::T14, owner, ObjData::T14(Box::new(p)), children, l);
        id
    }

    pub fn t19(&mut self, p: Type19, r: Option<&Type19Refs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.civ(&r.civ);
            l.opt("+0x70", [0; 3], r.f_70, Lookup::ById);
        }
        self.leaf(Class::T19, owner, ObjData::T19(Box::new(p)), l)
    }

    pub fn t23(&mut self, mut p: Type23, r: Option<&Type23Refs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.civ(&r.civ);
            // List +0x9C: `which` 0 = an event of type 0x21 (0x5785E0), else of type 0x22 (0x4F79D0);
            // at = [element, which, 0].
            for (k, &(which, ev)) in r.events.iter().enumerate() {
                let lk = if which == 0 { Lookup::EventOf21 } else { Lookup::EventOf22 };
                l.id("+0x9C", [k as u32, which, 0], ev, lk);
            }
        }
        let members = self.list(id, "members", std::mem::take(&mut p.members), r.map(|r| r.members.as_slice()), |b, x, r, o| b.t19(x, r, o));
        self.put(id, Class::T23, owner, ObjData::T23(Box::new(p)), vec![members], l);
        id
    }

    // ---- hoods ----

    pub fn hood(&mut self, p: Hood, r: Option<&HoodRefs>, owner: Owner) -> ObjId {
        let mut l = L::default();
        if let Some(r) = r {
            l.hood(r);
        }
        self.leaf(Class::Hood, owner, ObjData::Hood(Box::new(p)), l)
    }

    pub fn t1a(&mut self, mut p: Type1A, r: Option<&Type1ARefs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.hood_base(&r.base);
            l.routes(("routes_fc.step", "routes_fc.+0x1C"), &r.routes);
            l.opt("+0xF4", [0; 3], r.f_f4, Lookup::ById);
        }
        // The car has no references of its own in chunk 12 (`0x4BF4E0` does not walk it).
        let vehicle = p.vehicle.take().map(|o| self.road_vehicle(o, None, Some((id, "vehicle"))));
        self.put(id, Class::T1A, owner, ObjData::T1A(Box::new(p)), vec![ChildList { field: "vehicle", ids: vehicle.into_iter().collect() }], l);
        id
    }

    pub fn t1b(&mut self, mut p: Type1B, r: Option<&Type1BRefs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.hood_base(&r.base);
            // Only objects with type > 0x0E are kept by the game; the others (and failed lookups) are skipped
            // after the resolution (`Hood1B_load_refs` 0x75D0F0, `World::resolve_all`).
            l.ids("+0xAC", 0, &r.ids_ac);
            for (k, v) in r.items.iter().enumerate() {
                l.opt("items", [k as u32, 0, 0], *v, Lookup::ById);
            }
            for (k, &v) in r.pairs.iter().enumerate() {
                l.id("pairs.+4", [k as u32, 0, 0], v, Lookup::ById);
            }
            l.routes(("routes_110.step", "routes_110.+0x1C"), &r.routes);
        }
        let vehicle = p.vehicle.take().map(|o| self.road_vehicle(o, None, Some((id, "vehicle"))));
        self.put(id, Class::T1B, owner, ObjData::T1B(Box::new(p)), vec![ChildList { field: "vehicle", ids: vehicle.into_iter().collect() }], l);
        id
    }

    /// Links and children of the type 0x1C part (shared by 0x1C and 0x1F).
    fn t1c_parts(&mut self, p: &mut Type1C, r: Option<&Type1CRefs>, id: ObjId, l: &mut L) -> Vec<ChildList> {
        if let Some(r) = r {
            l.hood(&r.base);
            l.opt("+0x154", [0; 3], r.f_154, Lookup::ById);
            l.routes(("routes_140.step", "routes_140.+0x1C"), &r.routes);
        }
        let [d, c] = self.garage(&mut p.garage, id);
        let hoods = self.list(id, "hoods", std::mem::take(&mut p.hoods), r.map(|r| r.hoods.as_slice()), |b, x, r, o| b.hood(x, r, o));
        vec![d, c, hoods]
    }

    pub fn t1c(&mut self, mut p: Type1C, r: Option<&Type1CRefs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        let children = self.t1c_parts(&mut p, r, id, &mut l);
        self.put(id, Class::T1C, owner, ObjData::T1C(Box::new(p)), children, l);
        id
    }

    pub fn t1f(&mut self, mut p: Type1F, r: Option<&Type1FRefs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        let mut children = self.t1c_parts(&mut p.base, r.map(|r| &r.base), id, &mut l);
        if let Some(r) = r {
            for (k, pl) in r.plans_a.iter().enumerate() {
                l.opt("plans_a.head", [k as u32, 0, 0], pl.head.flatten(), Lookup::ById);
                l.opt("plans_a.+0x58", [k as u32, 0, 0], pl.f_58, Lookup::ById);
                l.opt("plans_a.+0x6C", [k as u32, 0, 0], pl.f_6c, Lookup::ById);
            }
            for (k, pl) in r.plans_b.iter().enumerate() {
                l.opt("plans_b.+0x58", [k as u32, 0, 0], pl.f_58, Lookup::ById);
                l.opt("plans_b.+0x6C", [k as u32, 0, 0], pl.f_6c, Lookup::ById);
            }
            for (k, (a, b)) in r.slots.iter().enumerate() {
                l.opt("slots.+0", [k as u32, 0, 0], *a, Lookup::ById);
                l.opt("slots.+0x14", [k as u32, 0, 0], *b, Lookup::ById);
            }
        }
        children.push(self.list(id, "hoods_a", std::mem::take(&mut p.hoods_a), r.map(|r| r.hoods_a.as_slice()), |b, x, r, o| b.hood(x, r, o)));
        children.push(self.list(id, "hoods_b", std::mem::take(&mut p.hoods_b), r.map(|r| r.hoods_b.as_slice()), |b, x, r, o| b.hood(x, r, o)));
        children.push(self.list(id, "type1c", std::mem::take(&mut p.type1c), r.map(|r| r.type1c.as_slice()), |b, x, r, o| b.t1c(x, r, o)));
        children.push(self.list(id, "vehicles", std::mem::take(&mut p.vehicles), r.map(|r| r.vehicles.as_slice()), |b, x, r, o| b.road_vehicle(x, r, o)));
        self.put(id, Class::T1F, owner, ObjData::T1F(Box::new(p)), children, l);
        id
    }

    pub fn any_hood(&mut self, h: AnyHood, r: Option<&AnyHoodRefs>, owner: Owner) -> ObjId {
        // A refs record of another class than the object would be a parser bug; it is then ignored.
        match h {
            AnyHood::T1A(p) => self.t1a(*p, r.and_then(|r| if let AnyHoodRefs::T1A(x) = r { Some(&**x) } else { None }), owner),
            AnyHood::T1B(p) => self.t1b(*p, r.and_then(|r| if let AnyHoodRefs::T1B(x) = r { Some(&**x) } else { None }), owner),
            AnyHood::T1C(p) => self.t1c(*p, r.and_then(|r| if let AnyHoodRefs::T1C(x) = r { Some(&**x) } else { None }), owner),
            AnyHood::T1D(p) => self.hood(*p, r.and_then(|r| if let AnyHoodRefs::T1D(x) = r { Some(&**x) } else { None }), owner),
            AnyHood::T1F(p) => self.t1f(*p, r.and_then(|r| if let AnyHoodRefs::T1F(x) = r { Some(&**x) } else { None }), owner),
        }
    }

    /// Tree node links, nodes numbered in pre-order (at = [node, …]).
    fn tree_node(l: &mut L, r: &TreeNodeRefs, n: &mut u32) {
        let me = *n;
        *n += 1;
        l.opt("tree.node.+0x10", [me, 0, 0], r.f_10, Lookup::ById);
        for c in &r.children {
            Self::tree_node(l, c, n);
        }
        // `0x674C80` keeps these as plain numbers in the list `+0x20` (no lookup).
        for (j, &v) in r.ids_20.iter().enumerate() {
            l.id("tree.node.+0x20", [me, j as u32, 0], v, Lookup::Ignored);
        }
        if let Some(v) = r.f_8 {
            l.opt("tree.node.+0x8", [me, 0, 0], v, Lookup::ById);
        }
        if let Some(v) = r.court_case {
            l.opt("tree.node.+0xC", [me, 0, 0], v, Lookup::CourtCase);
        }
    }

    pub fn gang(&mut self, mut g: Gang, r: Option<&GangRefs>, owner: Owner) -> (ObjId, GangTiles) {
        let id = self.reserve();
        let mut l = L::default();
        let mut tiles = GangTiles::default();
        if let Some(r) = r {
            l.hood_base(&r.base);
            for (k, p) in r.paths.iter().enumerate() {
                l.opt("paths.+0x4", [k as u32, 0, 0], p.f_4, Lookup::ById);
                l.ids("paths.+0xC", k as u32, &p.ids_c);
            }
            l.opt("tree.+0x4", [0; 3], r.tree.f_4, Lookup::ById);
            if let Some(root) = &r.tree.root {
                Self::tree_node(&mut l, root, &mut 0);
            }
            tiles = GangTiles {
                tiles_1dc: r.tiles_1dc.clone(),
                tiles_1fc: r.tiles_1fc.clone(),
                tiles_21c: r.tiles_21c.clone(),
                tiles_23c: r.tiles_23c.clone(),
                tiles_25c: r.tiles_25c.clone(),
            };
        }
        // Read order of 0x6CCD60: t1a, t1b, …, Garage, HoodBase, the lists.
        let t1a = g.t1a.take().map(|p| self.t1a(p, r.and_then(|r| r.t1a.as_ref()), Some((id, "t1a"))));
        let t1b = g.t1b.take().map(|p| self.t1b(p, r.and_then(|r| r.t1b.as_ref()), Some((id, "t1b"))));
        let [d, c] = self.garage(&mut g.garage, id);
        let mut children = vec![
            ChildList { field: "t1a", ids: t1a.into_iter().collect() },
            ChildList { field: "t1b", ids: t1b.into_iter().collect() },
            d,
            c,
        ];
        children.push(self.list(id, "t1f_a", std::mem::take(&mut g.t1f_a), r.map(|r| r.t1f_a.as_slice()), |b, x, r, o| b.t1f(x, r, o)));
        children.push(self.list(id, "t1f_b", std::mem::take(&mut g.t1f_b), r.map(|r| r.t1f_b.as_slice()), |b, x, r, o| b.t1f(x, r, o)));
        children.push(self.list(id, "t1c", std::mem::take(&mut g.t1c), r.map(|r| r.t1c.as_slice()), |b, x, r, o| b.t1c(x, r, o)));
        children.push(self.list(id, "hoods_a", std::mem::take(&mut g.hoods_a), r.map(|r| r.hoods_a.as_slice()), |b, x, r, o| b.hood(x, r, o)));
        children.push(self.list(id, "hoods_b", std::mem::take(&mut g.hoods_b), r.map(|r| r.hoods_b.as_slice()), |b, x, r, o| b.hood(x, r, o)));
        children.push(self.list(id, "any", std::mem::take(&mut g.any.0), r.map(|r| r.any.as_slice()), |b, x, r, o| b.any_hood(x, r, o)));
        children.push(self.list(id, "vehicles", std::mem::take(&mut g.vehicles), r.map(|r| r.vehicles.as_slice()), |b, x, r, o| b.road_vehicle(x, r, o)));
        self.put(id, Class::Gang, owner, ObjData::Gang(Box::new(g)), children, l);
        self.gang_tiles.insert(id, tiles.clone());
        (id, tiles)
    }

    // ---- the three singletons (types 0x20–0x22) ----

    pub fn t20(&mut self, mut p: Type20, r: Option<&CivRefs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.civ(r);
        }
        let children = self.garage(&mut p.garage, id).into();
        self.put(id, Class::T20, owner, ObjData::T20(Box::new(p)), children, l);
        id
    }

    fn events(&mut self, parent: ObjId, evs: Vec<CrimeEvent>, refs: Option<&[CrimeEventRefs]>) -> ChildList {
        self.list(parent, "events", evs, refs, |b, e, r, o| {
            let mut l = L::default();
            if let Some(r) = r {
                l.event(r, e.owner);
            }
            b.leaf(Class::CrimeEvent, o, ObjData::CrimeEvent(Box::new(e)), l)
        })
    }

    pub fn t21(&mut self, mut p: Type21, r: Option<&Type21Refs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.civ(&r.civ);
            l.ids("+0x70", 0, &r.ids_70);
            // 80 id lists (10 × 8) → civ part `+0x190 + 0x20·i`: at = [list, element, 0].
            for (i, g) in r.grid.iter().enumerate() {
                l.ids("grid", i as u32, g);
            }
            // Per element of the 24 item lists: an id list → element `+8`: at = [list, element, id index].
            for (i, list) in r.items.iter().enumerate() {
                for (k, v) in list.iter().enumerate() {
                    for (j, &x) in v.iter().enumerate() {
                        l.id("items.+8", [i as u32, k as u32, j as u32], x, Lookup::ById);
                    }
                }
            }
        }
        let [d, c] = self.garage(&mut p.garage, id);
        let mut children = vec![d, c];
        children.push(self.events(id, std::mem::take(&mut p.events), r.map(|r| r.events.as_slice())));
        let lists = std::mem::take(&mut p.type12);
        for (k, list) in lists.into_iter().enumerate() {
            let refs = r.and_then(|r| r.type12.get(k)).map(|v| v.as_slice());
            children.push(self.list(id, T12_LISTS[k.min(4)], list, refs, |b, x, r, o| b.t12(x, r, o)));
        }
        children.push(self.list(id, "type11", std::mem::take(&mut p.type11), r.map(|r| r.type11.as_slice()), |b, x, r, o| b.t11(x, r, o)));
        children.push(self.list(id, "vehicles", std::mem::take(&mut p.vehicles), r.map(|r| r.vehicles.as_slice()), |b, x, r, o| b.road_vehicle(x, r, o)));
        self.put(id, Class::T21, owner, ObjData::T21(Box::new(p)), children, l);
        id
    }

    pub fn t22(&mut self, mut p: Type22, r: Option<&Type22Refs>, owner: Owner) -> ObjId {
        let id = self.reserve();
        let mut l = L::default();
        if let Some(r) = r {
            l.civ(&r.civ);
            l.ids("+0xB0", 0, &r.ids_b0);
        }
        let [d, c] = self.garage(&mut p.garage, id);
        let mut children = vec![d, c];
        children.push(self.events(id, std::mem::take(&mut p.events), r.map(|r| r.events.as_slice())));
        children.push(self.list(id, "type14", std::mem::take(&mut p.type14), r.map(|r| r.type14.as_slice()), |b, x, r, o| b.t14(x, r, o)));
        children.push(self.list(id, "type13", std::mem::take(&mut p.type13), r.map(|r| r.type13.as_slice()), |b, x, r, o| b.t13(x, r, o)));
        children.push(self.list(id, "vehicles", std::mem::take(&mut p.vehicles), r.map(|r| r.vehicles.as_slice()), |b, x, r, o| b.road_vehicle(x, r, o)));
        self.put(id, Class::T22, owner, ObjData::T22(Box::new(p)), children, l);
        id
    }

    // ---- chunk 5 map objects ----

    /// Junction (no references in chunk 12).
    pub fn junction(&mut self, j: formats::save::objects::chunks::Junction) -> ObjId {
        self.leaf(Class::Junction, None, ObjData::Junction(Box::new(j)), L::default())
    }

    /// `Type7219` with its chunk-12 reference (`0x7228C0`: → `+0x28`).
    pub fn t7219(&mut self, t: formats::save::objects::chunks::Type7219, r: Option<Option<u32>>) -> ObjId {
        let mut l = L::default();
        if let Some(v) = r {
            l.opt("+0x28", [0; 3], v, Lookup::ById);
        }
        self.leaf(Class::T7219, None, ObjData::T7219(Box::new(t)), l)
    }

    // ---- chunk 15 ----

    /// An object of chunk 15 (`r` = its refs; only classes with type > 0x0E have any).
    pub fn object(&mut self, o: SaveObject, r: Option<&ObjectRefs>) -> ObjId {
        use SaveObject as S;
        match o {
            S::Plain(e) => self.leaf(Class::Plain, None, ObjData::Plain(e), L::default()),
            S::T07(e) => self.leaf(Class::T07, None, ObjData::T07(e), L::default()),
            S::Tram(b) => self.vehicle(Class::Tram, ObjData::Tram(b), None, None),
            S::Train(b) => self.train(*b, None, None),
            S::Vehicle0B(b) => self.vehicle(Class::Vehicle0B, ObjData::Vehicle0B(b), None, None),
            S::Truck(b) => self.vehicle(Class::Truck, ObjData::Truck(b), None, None),
            S::Car(b) => self.vehicle(Class::Car, ObjData::Car(b), None, None),
            S::Actor(a) => self.actor(*a, if let Some(ObjectRefs::Actor(x)) = r { Some(x) } else { None }, None),
            S::Civilian(p) => self.civ(Class::Civilian, ObjData::Civilian(p), civr(r), None),
            S::T15(p) => self.civ(Class::T15, ObjData::T15(p), civr(r), None),
            S::T16(p) => self.civ(Class::T16, ObjData::T16(p), civr(r), None),
            S::T18(p) => self.civ(Class::T18, ObjData::T18(p), civr(r), None),
            S::T24(p) => self.civ(Class::T24, ObjData::T24(p), civr(r), None),
            S::T20(p) => self.t20(*p, civr(r), None),
            S::T11(p) => self.t11(*p, if let Some(ObjectRefs::T11(x)) = r { Some(x) } else { None }, None),
            S::T12(p) => self.t12(*p, if let Some(ObjectRefs::T12(x)) = r { Some(x) } else { None }, None),
            S::T13(p) => self.t13(*p, if let Some(ObjectRefs::T13(x)) = r { Some(x) } else { None }, None),
            S::T14(p) => self.t14(*p, if let Some(ObjectRefs::T14(x)) = r { Some(x) } else { None }, None),
            S::T19(p) => self.t19(*p, if let Some(ObjectRefs::T19(x)) = r { Some(x) } else { None }, None),
            S::T23(p) => self.t23(*p, if let Some(ObjectRefs::T23(x)) = r { Some(x) } else { None }, None),
            S::T1A(p) => self.any_hood(AnyHood::T1A(p), hood_refs(r), None),
            S::T1B(p) => self.any_hood(AnyHood::T1B(p), hood_refs(r), None),
            S::T1C(p) => self.any_hood(AnyHood::T1C(p), hood_refs(r), None),
            S::Hood(p) => self.any_hood(AnyHood::T1D(p), hood_refs(r), None),
            S::T1F(p) => self.any_hood(AnyHood::T1F(p), hood_refs(r), None),
            S::Gang(g) => self.gang(*g, if let Some(ObjectRefs::Gang(x)) = r { Some(x) } else { None }, None).0,
            S::T21(p) => self.t21(*p, if let Some(ObjectRefs::T21(x)) = r { Some(x) } else { None }, None),
            S::T22(p) => self.t22(*p, if let Some(ObjectRefs::T22(x)) = r { Some(x) } else { None }, None),
        }
    }
}

fn civr(r: Option<&ObjectRefs>) -> Option<&CivRefs> {
    match r {
        Some(ObjectRefs::Civ(c)) => Some(c),
        _ => None,
    }
}

fn hood_refs(r: Option<&ObjectRefs>) -> Option<&AnyHoodRefs> {
    match r {
        Some(ObjectRefs::Hood(h)) => Some(h),
        _ => None,
    }
}

/// 0x630D80 loads the low word and one level byte separately, replacing a zero level with one.
/// 0x630E50 writes those fields back without the discarded upper byte.
fn loaded_informer_flags(value: u32) -> u32 {
    (value & 0xFFFF) | (((value >> 16) & 0xFF).max(1) << 16)
}

#[cfg(test)]
mod informer_load_tests {
    #[test]
    fn informer_load_normalizes_level_and_preserves_low_word() {
        for (input, expected) in [
            (0, 0x0001_0000),
            (0x0000_1234, 0x0001_1234),
            (0x0001_5678, 0x0001_5678),
            (0x00FF_ABCD, 0x00FF_ABCD),
            (0xA500_5678, 0x0001_5678),
            (0x7F42_7654, 0x0042_7654),
        ] {
            assert_eq!(super::loaded_informer_flags(input), expected);
        }
    }
}
