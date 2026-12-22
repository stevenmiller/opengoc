// SPDX-License-Identifier: GPL-3.0-or-later
//! Chunk 12 (the references between objects) rebuilt from the live world: the inverse of the reference half of
//! the world builder (`super::build`, which turns `formats::save::refs::Refs` into [`Link`]s).
//!
//! The original writer is `0x65F460` (called by the game-state writer `0x65D320` for chunk 12). It walks the same
//! lists in the same order as the loader `0x65EBC0` and calls each object's vtable slot **`+0x1C`** (the loader
//! uses `+0x18`), which writes for every pointer `u32 present; u32 id` (`present` = 1, the id read from the
//! target: `+0x40` for actors, `+0x80` for vehicles, `+0x88` for the civilian part of types 0x20–0x22, `+0x08` for
//! crime events). So the chunk is a function of the current pointers; here the pointers are the objects'
//! [`Link`]s and the structure (which steps, plans, slots … have a reference) comes from the objects' data, as in
//! the parser `formats::save::refs::parse`, so the written chunk always matches the written object chunks.
//!
//! Differences of the writer from a plain mirror of the loader (docs/formats/save_write.md, "Chunk 12"):
//! - Civilian `+0x68` (`0x5D2560`): always written as "not present" (the writer also clears the field).
//! - Actor (`0x5A3760`): `+0x48` only while the actor is alive (life bits 27–29 of `+0x24` zero); then
//!   its vt `+0x48` (`Actor_drop_dead_links` 0x5A3F10, with the class's vt `+0x44` can-see test and vt `+0x94` on
//!   the dropped) prunes the seen slots `+0x2C…` before they are written: done on the live world by
//!   `save_out::save_prune_seen` in [`World::game_save`] (run 50 b), so this writer writes the slots as stored; a
//!   dead actor writes count 0. The count byte is `(+0x28 >> 5) & 3`.
//! - Crime event link lists: `u8; u32 present; u32 id`. The writer leaves out the id when the pointer is NULL, the
//!   loader always reads it (original bug, docs/BUGS.md); NULL entries are left out here.
//!
//! References to removed objects keep the removed object's id: the original pointer still points to the object, which
//! a retire (vt `+8`, `Actor_retire` 0x5A3830 → `Entity_leave_tile_list` 0x7127B0) keeps on game list `+0x24` until
//! `World_cleanup_week` (gang-0xF squad members on the graveyard `+0x1C4`), and `Week_fix_references` repairs the
//! pointers only at the week end (run 49 b3: names.csv rows of both functions, run 14 retire golden).

use super::object::*;
use super::{GangTiles, World};
use formats::save::city::TileBody;
use formats::save::header::Layout;
use formats::save::objects::person::*;
use formats::save::refs::*;
use formats::save::report::EntryData;
use std::collections::HashMap;

/// The links of one object (or of the game), with the id lookups of the writer.
struct Lk<'a> {
    w: &'a World,
    links: &'a [Link],
}

impl Lk<'_> {
    fn get(&self, field: &str, at: [u32; 3]) -> Option<Ref> {
        self.links.iter().find(|l| l.field == field && l.at == at).map(|l| l.target)
    }
    /// `Opt`: the id of the target, `None` = not present.
    fn opt(&self, field: &str, at: [u32; 3]) -> Option<u32> {
        self.get(field, at).and_then(|r| self.w.ref_id(r))
    }
    fn opt0(&self, field: &str) -> Option<u32> {
        self.opt(field, [0; 3])
    }
    /// The links of `field` whose `at` starts with `prefix`, sorted by `at`.
    fn all(&self, field: &str, prefix: &[u32]) -> Vec<&Link> {
        let mut v: Vec<&Link> = self.links.iter().filter(|l| l.field == field && l.at[..prefix.len()] == *prefix).collect();
        v.sort_by_key(|l| l.at);
        v
    }
    /// `Ids`: the present targets of `field` with `at[0] == i`, by `at[1]`.
    fn ids(&self, field: &str, i: u32) -> Vec<u32> {
        self.all(field, &[i]).into_iter().filter_map(|l| self.w.ref_id(l.target)).collect()
    }
}

/// Building tiles (kinds 1–10) read / write two references (`0x524500` / `0x5245B0`).
fn is_building_tile(b: &TileBody) -> bool {
    !matches!(b, TileBody::Kind0 { .. } | TileBody::Kind0B { .. } | TileBody::Plain)
}

impl World {
    /// The id the writer stores for a reference: the target's id, `None` for NULL.
    ///
    /// An id that did not resolve on load through an id lookup (`0x664E30` by id, the crime event lookups) is
    /// NULL in the original: its loaders store the lookup result, NULL when nothing is found, and the writers then
    /// write "not present" (route steps `0x562650`, tree nodes `0x675040`, …) or id 0 (report `+8`). Emulator
    /// golden (run 19, EmuSave12 on the played Week 26.012): the reload drops 6 dead-hood report ids and the
    /// gang-member route step targets that no longer resolve. Ids of the other lookups (court cases, not modelled
    /// yet; plain numbers; the unidentified kind-19 lookup) are written back unchanged.
    pub(super) fn ref_id(&self, r: Ref) -> Option<u32> {
        match r {
            Ref::Null => None,
            Ref::To(o) => self.obj(o).game_id,
            Ref::Unresolved { lookup: Lookup::ById | Lookup::EventOf21 | Lookup::EventOf22 | Lookup::AnyEvent | Lookup::Chunk20, .. } => None,
            Ref::Unresolved { id, .. } => Some(id),
        }
    }

    fn lk(&self, id: ObjId) -> Lk<'_> {
        Lk { w: self, links: &self.obj(id).links }
    }

    /// The live (not removed) objects of `id`'s child list `field` (as `save_out` writes them).
    fn live_kids(&self, id: ObjId, field: &str) -> Vec<ObjId> {
        self.obj(id).children.iter().filter(|c| c.field == field).flat_map(|c| c.ids.iter().copied()).filter(|k| !self.removed.contains(k)).collect()
    }

    // ---- per class (the vtable slot +0x1C writers) ----

    /// Actor part (`0x5A3760`).
    fn r_actor(&self, id: ObjId, a: &Actor) -> ActorRefs {
        let lk = self.lk(id);
        if a.bits_24b != 0 {
            return ActorRefs { f_48: None, count: 0, f_2c: Vec::new() };
        }
        let f_2c: Vec<u32> = lk
            .all("+0x2C", &[0])
            .into_iter()
            // as stored: the prune before the write is `save_out::save_prune_seen` (`World::game_save`), which can
            // leave a dead person in the slot after a dropped one (run 50 b)
            .filter(|l| !matches!(l.target, Ref::Null))
            .filter_map(|l| self.ref_id(l.target))
            .take(3)
            .collect();
        ActorRefs { f_48: lk.opt0("+0x48"), count: f_2c.len() as u8, f_2c }
    }

    /// One route (`0x568C60`; steps `0x562650`).
    fn r_route(&self, lk: &Lk, names: (&str, &str), i: u32, r: &Route) -> RouteRefs {
        let steps = r
            .steps
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.kind, 3 | 5 | 6 | 10 | 11 | 13 | 12 | 15))
            .map(|(k, _)| StepRefs { step: k, target: lk.opt(names.0, [i, k as u32, 0]) })
            .collect();
        // Route `+0x1C` (`Route_load_refs` 0x568BE0 stores the `Game_object_by_id` result, NULL when the lookup (age
        // filter) finds nothing; `Route_write_refs` 0x568C60 then writes "none"): an unresolved id is dropped.
        let f_1c = match lk.get(names.1, [i, 0, 0]) {
            Some(Ref::Unresolved { .. }) | None => None,
            Some(r) => self.ref_id(r),
        };
        RouteRefs { steps, f_1c }
    }

    /// A route list (`0x5695A0`).
    fn r_routes(&self, lk: &Lk, names: (&str, &str), rs: &[Route]) -> Vec<RouteRefs> {
        rs.iter().enumerate().map(|(i, r)| self.r_route(lk, names, i as u32, r)).collect()
    }

    /// Civilian part (`0x5D2560`): person (`0x4A45A0`), then `+0x68`, which the writer always stores as NULL.
    fn r_civ(&self, id: ObjId, p: &Civilian) -> CivRefs {
        let lk = self.lk(id);
        let route = p.base.route.as_ref().map(|r| self.r_route(&lk, ("route.step", "route.+0x1C"), 0, r));
        CivRefs { person: PersonRefs { actor: self.r_actor(id, &p.base.base), route }, f_68: None }
    }

    /// Types 0x11 (`0x5197C0`) / 0x13 (`0x427D20`).
    fn r_t11_parts(&self, id: ObjId, civ: &Civilian, routes: &[Route]) -> Type11Refs {
        let lk = self.lk(id);
        Type11Refs {
            civ: self.r_civ(id, civ),
            routes: self.r_routes(&lk, ("routes_78.step", "routes_78.+0x1C"), routes),
            f_88: lk.opt0("+0x88"),
            f_8c: lk.opt0("+0x8C"),
        }
    }

    fn r_t11(&self, id: ObjId) -> Type11Refs {
        match &self.obj(id).data {
            ObjData::T11(p) => self.r_t11_parts(id, &p.base, &p.routes),
            ObjData::T13(p) => self.r_t11_parts(id, &p.base, &p.routes),
            d => panic!("refs_out: {id:?} is not type 0x11 / 0x13: {d:?}"),
        }
    }

    /// Any vehicle (`0x610A60`).
    fn r_vehicle(&self, id: ObjId) -> VehicleRefs {
        let lk = self.lk(id);
        VehicleRefs { ids_28: lk.ids("+0x28", 0), f_134: lk.opt0("+0x134"), f_138: lk.opt0("+0x138"), f_148: lk.opt0("+0x148") }
    }

    fn r_vehicles(&self, id: ObjId, field: &str) -> Vec<VehicleRefs> {
        self.live_kids(id, field).into_iter().map(|k| self.r_vehicle(k)).collect()
    }

    /// Types 0x12 (`0x748650`) / 0x14 (`0x585680`).
    fn r_t12(&self, id: ObjId) -> Type12Refs {
        let (base, fa, fb) = match &self.obj(id).data {
            ObjData::T12(p) => (self.r_t11_parts(id, &p.base.base, &p.base.routes), "+0xBC", "+0xC0"),
            ObjData::T14(p) => (self.r_t11_parts(id, &p.base.base, &p.base.routes), "+0xB8", "+0xBC"),
            d => panic!("refs_out: {id:?} is not type 0x12 / 0x14: {d:?}"),
        };
        let lk = self.lk(id);
        Type12Refs {
            base,
            members: self.live_kids(id, "members").into_iter().map(|k| self.r_t11(k)).collect(),
            f_a: lk.opt0(fa),
            vehicle: self.live_kids(id, "vehicle").first().map(|&k| self.r_vehicle(k)),
            f_b: lk.opt0(fb),
        }
    }

    /// Type 0x19 (`0x702940`).
    fn r_t19(&self, id: ObjId) -> Type19Refs {
        let ObjData::T19(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x19") };
        Type19Refs { civ: self.r_civ(id, &p.base), f_70: self.lk(id).opt0("+0x70") }
    }

    /// Type 0x23 (`0x6EF8D0`): civilian, members, the event list `+0x9C` (`which`, event id).
    fn r_t23(&self, id: ObjId) -> Type23Refs {
        let ObjData::T23(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x23") };
        let lk = self.lk(id);
        let events = lk.all("+0x9C", &[]).into_iter().filter_map(|l| Some((l.at[1], self.ref_id(l.target)?))).collect();
        Type23Refs { civ: self.r_civ(id, &p.base.base), members: self.live_kids(id, "members").into_iter().map(|k| self.r_t19(k)).collect(), events }
    }

    /// Hood base (`0x460F10`).
    fn r_hood_base(&self, id: ObjId, p: &HoodBase) -> HoodBaseRefs {
        let lk = self.lk(id);
        HoodBaseRefs {
            civ: self.r_civ(id, &p.base),
            routes: self.r_routes(&lk, ("routes_88.step", "routes_88.+0x1C"), &p.routes),
            f_74: lk.opt0("+0x74"),
            f_78: lk.opt0("+0x78"),
            f_a4: lk.opt0("+0xA4"),
        }
    }

    /// Hood part, type 0x1D (`0x6F7F90`).
    fn r_hood_parts(&self, id: ObjId, p: &Hood) -> HoodRefs {
        let lk = self.lk(id);
        HoodRefs { base: self.r_hood_base(id, &p.base), f_bc: lk.opt0("+0xBC"), f_c0: lk.opt0("+0xC0") }
    }

    fn r_hood(&self, id: ObjId) -> HoodRefs {
        let ObjData::Hood(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not a hood") };
        self.r_hood_parts(id, p)
    }

    fn r_hoods(&self, id: ObjId, field: &str) -> Vec<HoodRefs> {
        self.live_kids(id, field).into_iter().map(|k| self.r_hood(k)).collect()
    }

    /// Type 0x1A (`0x4BF550`; its car has no references).
    fn r_t1a(&self, id: ObjId) -> Type1ARefs {
        let ObjData::T1A(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x1A") };
        let lk = self.lk(id);
        Type1ARefs { base: self.r_hood_base(id, &p.base), routes: self.r_routes(&lk, ("routes_fc.step", "routes_fc.+0x1C"), &p.routes), f_f4: lk.opt0("+0xF4") }
    }

    /// Type 0x1B (`0x75D260`).
    fn r_t1b(&self, id: ObjId) -> Type1BRefs {
        let ObjData::T1B(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x1B") };
        let lk = self.lk(id);
        Type1BRefs {
            base: self.r_hood_base(id, &p.base),
            ids_ac: lk.ids("+0xAC", 0),
            items: (0..p.items.len() as u32).map(|k| lk.opt("items", [k, 0, 0])).collect(),
            // No present flag: the writer reads the id through the element's pointer (a NULL one would crash the
            // original; not reachable in play, run 49 b3: see `police_week::fbi_purge`); 0 here.
            pairs: (0..p.pairs.len() as u32).map(|k| lk.opt("pairs.+4", [k, 0, 0]).unwrap_or(0)).collect(),
            routes: self.r_routes(&lk, ("routes_110.step", "routes_110.+0x1C"), &p.routes),
        }
    }

    /// Type 0x1C part (`0x4D82A0`).
    fn r_t1c_parts(&self, id: ObjId, p: &Type1C) -> Type1CRefs {
        let lk = self.lk(id);
        Type1CRefs {
            base: self.r_hood_parts(id, &p.base),
            hoods: self.r_hoods(id, "hoods"),
            f_154: lk.opt0("+0x154"),
            routes: self.r_routes(&lk, ("routes_140.step", "routes_140.+0x1C"), &p.routes),
        }
    }

    fn r_t1c(&self, id: ObjId) -> Type1CRefs {
        let ObjData::T1C(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x1C") };
        self.r_t1c_parts(id, p)
    }

    /// Type 0x1F (`0x4993E0`; plans `0x5670E0` + 2 × `Opt`, slots `0x49CF40`).
    fn r_t1f(&self, id: ObjId) -> Type1FRefs {
        let ObjData::T1F(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x1F") };
        let lk = self.lk(id);
        Type1FRefs {
            base: self.r_t1c_parts(id, &p.base),
            plans_a: (0..p.plans_a.len() as u32)
                .map(|k| PlanRefs { head: Some(lk.opt("plans_a.head", [k, 0, 0])), f_58: lk.opt("plans_a.+0x58", [k, 0, 0]), f_6c: lk.opt("plans_a.+0x6C", [k, 0, 0]) })
                .collect(),
            plans_b: (0..p.plans_b.len() as u32)
                .map(|k| PlanRefs { head: None, f_58: lk.opt("plans_b.+0x58", [k, 0, 0]), f_6c: lk.opt("plans_b.+0x6C", [k, 0, 0]) })
                .collect(),
            slots: (0..p.slots.len() as u32).map(|k| (lk.opt("slots.+0", [k, 0, 0]), lk.opt("slots.+0x14", [k, 0, 0]))).collect(),
            hoods_a: self.r_hoods(id, "hoods_a"),
            hoods_b: self.r_hoods(id, "hoods_b"),
            type1c: self.live_kids(id, "type1c").into_iter().map(|k| self.r_t1c(k)).collect(),
            vehicles: self.r_vehicles(id, "vehicles"),
        }
    }

    fn r_any_hood(&self, id: ObjId) -> AnyHoodRefs {
        match self.obj(id).class {
            Class::T1A => AnyHoodRefs::T1A(Box::new(self.r_t1a(id))),
            Class::T1B => AnyHoodRefs::T1B(Box::new(self.r_t1b(id))),
            Class::T1C => AnyHoodRefs::T1C(Box::new(self.r_t1c(id))),
            Class::Hood => AnyHoodRefs::T1D(Box::new(self.r_hood(id))),
            Class::T1F => AnyHoodRefs::T1F(Box::new(self.r_t1f(id))),
            c => panic!("refs_out: {id:?} ({c:?}) is not a hood class"),
        }
    }

    /// A mixed-list entry as [`World::mixed_saved`] writes it: a gangster or lieutenant as a plain hood.
    fn r_mixed(&self, id: ObjId) -> AnyHoodRefs {
        match &self.obj(id).data {
            ObjData::T1C(p) => AnyHoodRefs::T1D(Box::new(self.r_hood_parts(id, &p.base))),
            ObjData::T1F(p) => AnyHoodRefs::T1D(Box::new(self.r_hood_parts(id, &p.base.base))),
            _ => self.r_any_hood(id),
        }
    }

    /// Gang tree node (`0x675040`), numbered in pre-order like the builder (the links move with their nodes when
    /// the sim stores the tree, `tree_links`). A node made by the sim has no links: its `+0x10` is the gang (node
    /// ctor 0x674590 stores its gang argument there), written as the gang's id.
    fn r_tree_node(&self, gang: ObjId, lk: &Lk, n: &TreeNode, next: &mut u32) -> TreeNodeRefs {
        let me = *next;
        *next += 1;
        let f_10 = match lk.get("tree.node.+0x10", [me, 0, 0]) {
            Some(r) => self.ref_id(r),
            None => self.obj(gang).game_id,
        };
        let children = n.children.iter().map(|c| self.r_tree_node(gang, lk, c, next)).collect();
        // `+0x20` holds plain numbers (no lookup): written as stored.
        let ids_20 = lk.all("tree.node.+0x20", &[me]).into_iter().filter_map(|l| self.ref_id(l.target)).collect();
        // Bribe `+0x8`: the link (none = NULL; `tree_links`: sim-made nodes get theirs when the tree is stored).
        let f_8 = (n.head.f_04 == 0x24).then(|| lk.opt("tree.node.+0x8", [me, 0, 0]));
        let court_case = (n.head.f_04 == 0x28 && self.layout != Layout::Scenario).then(|| lk.opt("tree.node.+0xC", [me, 0, 0]));
        TreeNodeRefs { f_10, children, ids_20, f_8, court_case }
    }

    /// The gang tile lists as the original writes them: each entry (a tile's map position here, the tile pointer in
    /// the original, `crate::tile_controller::list_pos`) as that tile's own bytes `+4` / `+5`. The same except after
    /// a GX5 build (docs/BUGS.md), whose inner tiles all carry the bytes (x0 + click x % 5, x0 + click y % 5): the
    /// reloaded entry then names the tile at those bytes, in the original too (its loader takes `Map_tile_at`).
    pub fn tile_lists_out(&self, mut t: GangTiles) -> GangTiles {
        let out = |p: [u16; 2]| {
            crate::gang_ai_recruit::saved_tile(self, i32::from(p[0]), i32::from(p[1])).map_or(p, |t| [crate::map_size::pos16(t.base.b_4), crate::map_size::pos16(t.base.b_5)])
        };
        for l in [&mut t.tiles_1dc, &mut t.tiles_1fc, &mut t.tiles_21c, &mut t.tiles_23c, &mut t.tiles_25c] {
            for p in l.iter_mut() {
                *p = out(*p);
            }
        }
        t
    }

    /// Gang, type 0x1E (`0x6CF840`). Tile lists belong to the gang object, including retired gangs outside
    /// the live slots; each tile is written through its own position bytes `+4`, `+5`.
    fn r_gang(&self, id: ObjId) -> GangRefs {
        let ObjData::Gang(g) = &self.obj(id).data else { panic!("refs_out: {id:?} is not a gang") };
        let lk = self.lk(id);
        let tiles = self.gang_tile_lists(id).cloned().unwrap_or_default();
        let tiles = self.tile_lists_out(tiles);
        GangRefs {
            base: self.r_hood_base(id, &g.base),
            tiles_1dc: tiles.tiles_1dc,
            tiles_1fc: tiles.tiles_1fc,
            tiles_21c: tiles.tiles_21c,
            t1a: self.live_kids(id, "t1a").first().map(|&k| self.r_t1a(k)),
            t1b: self.live_kids(id, "t1b").first().map(|&k| self.r_t1b(k)),
            t1f_a: self.live_kids(id, "t1f_a").into_iter().map(|k| self.r_t1f(k)).collect(),
            t1f_b: self.live_kids(id, "t1f_b").into_iter().map(|k| self.r_t1f(k)).collect(),
            t1c: self.live_kids(id, "t1c").into_iter().map(|k| self.r_t1c(k)).collect(),
            hoods_a: self.r_hoods(id, "hoods_a"),
            hoods_b: self.r_hoods(id, "hoods_b"),
            any: self.live_kids(id, "any").into_iter().map(|k| self.r_any_hood(k)).collect(),
            vehicles: self.r_vehicles(id, "vehicles"),
            paths: (0..g.paths.len() as u32).map(|k| GangPathRefs { f_4: lk.opt("paths.+0x4", [k, 0, 0]), ids_c: lk.ids("paths.+0xC", k) }).collect(),
            tree: TreeRefs { f_4: lk.opt0("tree.+0x4"), root: g.tree.root.as_ref().map(|n| self.r_tree_node(id, &lk, n, &mut 0)) },
            tiles_23c: tiles.tiles_23c,
            tiles_25c: tiles.tiles_25c,
        }
    }

    /// Crime event (`0x723700`).
    fn r_event(&self, id: ObjId) -> CrimeEventRefs {
        let lk = self.lk(id);
        let list = |field: &str| -> Vec<EventLink> {
            lk.all(field, &[]).into_iter().filter_map(|l| Some(EventLink { b: l.at[1] as u8, unused: 1, id: self.ref_id(l.target)? })).collect()
        };
        CrimeEventRefs {
            f_2c: lk.opt0("+0x2C"),
            f_30: lk.opt0("+0x30"),
            f_34: lk.opt0("+0x34"),
            links_3c: list("+0x3C"),
            f_44: lk.opt0("+0x44"),
            ids_10: lk.ids("+0x10", 0),
            links_1c: list("+0x1C"),
        }
    }

    fn r_events(&self, id: ObjId) -> Vec<CrimeEventRefs> {
        self.live_kids(id, "events").into_iter().map(|k| self.r_event(k)).collect()
    }

    /// Type 0x21 (`0x572940`, on its civilian part).
    fn r_t21(&self, id: ObjId) -> Type21Refs {
        let ObjData::T21(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x21") };
        let lk = self.lk(id);
        let n = self.obj(id).children.iter().filter(|c| c.field.starts_with("type12.")).count();
        let lists = ["type12.0", "type12.1", "type12.2", "type12.3", "type12.4"];
        Type21Refs {
            civ: self.r_civ(id, &p.base),
            events: self.r_events(id),
            type12: (0..n).map(|k| self.live_kids(id, lists[k.min(4)]).into_iter().map(|x| self.r_t12(x)).collect()).collect(),
            type11: self.live_kids(id, "type11").into_iter().map(|k| self.r_t11(k)).collect(),
            ids_70: lk.ids("+0x70", 0),
            vehicles: self.r_vehicles(id, "vehicles"),
            grid: (0..80).map(|i| lk.ids("grid", i)).collect(),
            items: p
                .items
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    (0..l.len() as u32).map(|k| lk.all("items.+8", &[i as u32, k]).into_iter().filter_map(|x| self.ref_id(x.target)).collect()).collect()
                })
                .collect(),
        }
    }

    /// Type 0x22 (`0x4F5650`, on its civilian part).
    fn r_t22(&self, id: ObjId) -> Type22Refs {
        let ObjData::T22(p) = &self.obj(id).data else { panic!("refs_out: {id:?} is not type 0x22") };
        let lk = self.lk(id);
        Type22Refs {
            civ: self.r_civ(id, &p.base),
            events: self.r_events(id),
            type14: self.live_kids(id, "type14").into_iter().map(|k| self.r_t12(k)).collect(),
            type13: self.live_kids(id, "type13").into_iter().map(|k| self.r_t11(k)).collect(),
            ids_b0: lk.ids("+0xB0", 0),
            vehicles: self.r_vehicles(id, "vehicles"),
        }
    }

    /// Classes whose method is the civilian part's (0x10, 0x15, 0x16, 0x18, 0x24, 0x20).
    fn r_civ_of(&self, id: ObjId) -> CivRefs {
        let d = &self.obj(id).data;
        let c = match d {
            ObjData::T20(p) => &p.base,
            _ => d.civilian().unwrap_or_else(|| panic!("refs_out: {id:?} has no civilian part")),
        };
        self.r_civ(id, c)
    }

    /// The references of a chunk-15 object (`None` for classes with type ≤ 0x0E, which the walk skips).
    fn r_object(&self, id: ObjId) -> Option<ObjectRefs> {
        use ObjectRefs as R;
        Some(match &self.obj(id).data {
            ObjData::Actor(a) => R::Actor(self.r_actor(id, a)),
            ObjData::Civilian(_) | ObjData::T15(_) | ObjData::T16(_) | ObjData::T18(_) | ObjData::T24(_) | ObjData::T20(_) => R::Civ(Box::new(self.r_civ_of(id))),
            ObjData::T11(_) => R::T11(Box::new(self.r_t11(id))),
            ObjData::T13(_) => R::T13(Box::new(self.r_t11(id))),
            ObjData::T12(_) => R::T12(Box::new(self.r_t12(id))),
            ObjData::T14(_) => R::T14(Box::new(self.r_t12(id))),
            ObjData::T19(_) => R::T19(Box::new(self.r_t19(id))),
            ObjData::T1A(_) | ObjData::T1B(_) | ObjData::T1C(_) | ObjData::Hood(_) | ObjData::T1F(_) => R::Hood(Box::new(self.r_any_hood(id))),
            ObjData::Gang(_) => R::Gang(Box::new(self.r_gang(id))),
            ObjData::T21(_) => R::T21(Box::new(self.r_t21(id))),
            ObjData::T22(_) => R::T22(Box::new(self.r_t22(id))),
            ObjData::T23(_) => R::T23(Box::new(self.r_t23(id))),
            _ => return None,
        })
    }

    fn live_of(&self, v: &[ObjId]) -> Vec<ObjId> {
        v.iter().copied().filter(|k| !self.removed.contains(k)).collect()
    }

    /// Chunk 12 of the live world, in the order of the writer `0x65F460` (= the loader's order; spec:
    /// docs/formats/save_objects.md "Chunk 12", docs/formats/save_write.md).
    pub fn to_refs(&self) -> Refs {
        // run 73 d: in save form (a clone writes the live table's entries into its objects)
        if self.objects.live().any_dirty() {
            return self.clone().to_refs();
        }
        let l = &self.lists;
        let live = |v: &[ObjId]| self.live_of(v);

        // 1. The map: per block (`0x54F660`) the 25 tiles in pointer-slot order.
        let tl: HashMap<(u32, u8), &super::TileLink> = self.tile_links.iter().map(|t| ((t.block, t.tile), t)).collect();
        let mut tiles = Vec::new();
        for (bi, b) in self.game.city.blocks.iter().enumerate() {
            for s in 0..25 {
                let k = 5 * (s % 5) + s / 5;
                if is_building_tile(&b.tiles[k].body) {
                    let t = tl.get(&(bi as u32, k as u8));
                    tiles.push(TileRefs {
                        block: bi as u32,
                        tile: k as u8,
                        f_2c: t.and_then(|t| self.ref_id(t.f_2c)),
                        f_30: t.and_then(|t| self.ref_id(t.f_30)),
                    });
                }
            }
        }

        // 2. The chunk 5 / 22 / 15 lists.
        let objects = live(&l.objects)
            .into_iter()
            .enumerate()
            .filter(|(_, o)| self.obj(*o).class.type_id().is_some_and(|t| t > 0x0E))
            .filter_map(|(k, o)| Some((k as u32, self.r_object(o)?)))
            .collect();

        // 3. The gangs and their statistics blocks (`0x41A0C0`: the delivery vehicles, `+0x88`).
        let gangs = self
            .gangs
            .iter()
            .map(|s| {
                let st = StatsRefs { deliveries: s.deliveries.iter().map(|d| self.r_vehicle(d.vehicle)).collect(), f_88: self.ref_id(s.stats_88) };
                (self.r_gang(s.boss), st)
            })
            .collect();

        // 6.–12. The game's own references.
        let g = Lk { w: self, links: &self.game_links };
        let report = self
            .game
            .report
            .entries
            .iter()
            .enumerate()
            .map(|(k, e)| {
                let k = k as u32;
                match e.kind {
                    0 | 4 | 7 => ReportRefs::Object(g.opt("report.object", [k, 0, 0])),
                    2 => match &e.data {
                        EntryData::OptObject { object: Some(_), .. } => ReportRefs::Object(g.opt("report.object", [k, 0, 0])),
                        _ => ReportRefs::None,
                    },
                    1 | 10 | 11 | 20 => ReportRefs::Id(g.opt("report.+8", [k, 0, 0]).unwrap_or(0)),
                    9 => ReportRefs::Kind9(g.opt("report.kind9", [k, 0, 0]).unwrap_or(0)),
                    19 => ReportRefs::Pair(g.opt("report.pair", [k, 0, 0]).unwrap_or(0), g.opt("report.pair", [k, 1, 0]).unwrap_or(0)),
                    _ => ReportRefs::None,
                }
            })
            .collect();
        let g_1e4 = g.all("g_1e4", &[]).into_iter().filter_map(|x| self.ref_id(x.target)).take(6).collect();
        let t7219 = live(&l.t7219).into_iter().map(|o| self.lk(o).opt0("+0x28")).collect();
        let g_2554 = std::array::from_fn(|k| g.opt("g_2554", [k as u32, 0, 0]));
        let slots = self
            .game
            .city
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_some())
            .map(|(i, _)| (i as u16, g.opt("slots.+0x18", [i as u32, 0, 0]), g.opt("slots.+0x1C", [i as u32, 0, 0])))
            .collect();
        let lines = 4 + self.game.city.avenues_more.len() as u32;
        let players = (0..lines).map(|p| std::array::from_fn(|li| g.all("players", &[p, li as u32]).into_iter().filter_map(|x| self.ref_id(x.target)).collect())).collect();

        Refs {
            tiles,
            residents: live(&l.residents).into_iter().map(|o| self.r_civ_of(o)).collect(),
            t24: live(&l.t24).into_iter().map(|o| self.r_civ_of(o)).collect(),
            actors: live(&l.actors)
                .into_iter()
                .map(|o| match &self.obj(o).data {
                    ObjData::Actor(a) => self.r_actor(o, a),
                    d => panic!("refs_out: actor list holds {d:?}"),
                })
                .collect(),
            t15: live(&l.t15).into_iter().map(|o| self.r_civ_of(o)).collect(),
            t16: live(&l.t16).into_iter().map(|o| self.r_civ_of(o)).collect(),
            t23: live(&l.t23).into_iter().map(|o| self.r_t23(o)).collect(),
            hoods: live(&l.hoods).into_iter().map(|o| self.r_hood(o)).collect(),
            mixed_a: self.mixed_saved(&l.mixed_a).into_iter().map(|o| self.r_mixed(o)).collect(),
            mixed_b: match self.layout {
                Layout::Scenario => Vec::new(),
                _ => self.mixed_saved(&l.mixed_b).into_iter().map(|o| self.r_mixed(o)).collect(),
            },
            objects,
            gangs,
            t22: l.t22.map(|o| self.r_t22(o)),
            t21: l.t21.map(|o| self.r_t21(o)),
            t20: l.t20.map(|o| self.r_civ_of(o)),
            train: self.r_vehicle(l.train),
            trams: live(&l.trams).into_iter().map(|o| self.r_vehicle(o)).collect(),
            trucks: live(&l.trucks).into_iter().map(|o| self.r_vehicle(o)).collect(),
            cars: live(&l.cars).into_iter().map(|o| self.r_vehicle(o)).collect(),
            report,
            g_1e4,
            t7219,
            g_2554,
            slots,
            players,
        }
    }
}
