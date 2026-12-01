// SPDX-License-Identifier: GPL-3.0-or-later
//! Id lookups (the game's `0x664E30` and friends) and the resolution of every stored reference.

use super::object::*;
use super::World;

/// First object per id, in a given search order (the game's lookups return the first match).
pub(super) fn first_by_id(objects: &[Object], order: impl IntoIterator<Item = ObjId>, into: &mut super::id_table::IdTable) {
    into.clear();
    for o in order {
        if let Some(id) = objects[o.index()].game_id {
            into.insert_first(id, o);
        }
    }
}

impl World {
    fn kids(&self, o: ObjId, field: &str) -> &[ObjId] {
        self.objects[o.index()].child_list(field)
    }

    /// `0x4D93B0` (type 0x1C / 0x1F): the object, then its hoods `+0x114`.
    fn order_1c(&self, o: ObjId, out: &mut Vec<ObjId>) {
        out.push(o);
        out.extend_from_slice(self.kids(o, "hoods"));
    }

    /// `0x49A470` (type 0x1F): the object, `0x4D93B0` on itself, lists `+0x1A0`, `+0x1E0` (hoods), `+0x1C0`
    /// (0x1C, each `0x4D93B0`), `+0x220` (vehicles, by `+0x80`).
    fn order_1f(&self, o: ObjId, out: &mut Vec<ObjId>) {
        out.push(o);
        self.order_1c(o, out);
        out.extend_from_slice(self.kids(o, "hoods_a"));
        out.extend_from_slice(self.kids(o, "hoods_b"));
        for &c in self.kids(o, "type1c") {
            self.order_1c(c, out);
        }
        out.extend_from_slice(self.kids(o, "vehicles"));
    }

    /// `0x6D7F20` (a gang): itself; its 0x1A and that one's car; its 0x1B and that one's car; hoods
    /// `+0x13C`, `+0x15C`; 0x1F lists `+0xFC`, `+0x11C` (`0x49A470`); 0x1C list `+0x1BC` (`0x4D93B0`); the mixed
    /// list `+0x27C` (top level only); vehicles `+0x19C`.
    fn order_gang(&self, g: ObjId, out: &mut Vec<ObjId>) {
        out.push(g);
        for f in ["t1a", "t1b"] {
            for &h in self.kids(g, f) {
                out.push(h);
                out.extend_from_slice(self.kids(h, "vehicle"));
            }
        }
        out.extend_from_slice(self.kids(g, "hoods_a"));
        out.extend_from_slice(self.kids(g, "hoods_b"));
        for f in ["t1f_a", "t1f_b"] {
            for &h in self.kids(g, f) {
                self.order_1f(h, out);
            }
        }
        for &h in self.kids(g, "t1c") {
            self.order_1c(h, out);
        }
        out.extend_from_slice(self.kids(g, "any"));
        out.extend_from_slice(self.kids(g, "vehicles"));
    }

    /// Lists of type 0x12 / 0x14 inside 0x21 / 0x22: each element, its members, its car.
    fn order_squads(&self, list: &[ObjId], out: &mut Vec<ObjId>) {
        for &e in list {
            out.push(e);
            out.extend_from_slice(self.kids(e, "members"));
            out.extend_from_slice(self.kids(e, "vehicle"));
        }
    }

    /// The objects in the order `0x664E30` (find an object by id) tests them. An id resolves to the **first**
    /// object of this order that has it. Actors and derived classes are matched by `+0x40`, vehicles by `+0x80`.
    ///
    /// Game list `+0x1C4` ([`GameLists::graveyard`], empty after a load) is searched after the gangs' deliveries
    /// (run 49 b3, decompiled 0x664E30). Game list `+0x2EC4`
    /// ([`World::dying_hoods`]; run 49 b2: its only appender is `Hood_die` 0x6F84B0 for a 0x1D, 0x6F84F0 inline
    /// unique append; removals in `Hood_tick`, freed by `Week_end`; not saved) comes after `+0x1C4`, just before the
    /// `+0x24` list (`Game_object_by_id` 0x664E30, 0x665127). For the chunk 15 list (`+0x24`) the game also requires
    /// `(+0x50 != 0) || (+0x24 & 0xC0000000) != 0x80000000` ([`id_lookup_findable`]; the victim counter is 0 during a
    /// load).
    pub fn id_search_order(&self) -> Vec<ObjId> {
        self.id_search_order_with(None)
    }

    /// [`World::id_search_order`] with the crime events given (`World::reindex`: [`super::id_table::EventList`]) for
    /// the victim counts instead of a scan of every object.
    pub(super) fn id_search_order_with(&self, events: Option<&[ObjId]>) -> Vec<ObjId> {
        let l = &self.lists;
        let mut out = Vec::with_capacity(self.objects.len());
        out.extend_from_slice(&l.residents);
        out.extend_from_slice(&l.t24);
        for &t in &l.t23 {
            // The element, then `0x6F02E0` on it: itself and its members `+0x7C`.
            out.push(t);
            out.push(t);
            out.extend_from_slice(self.kids(t, "members"));
        }
        out.extend_from_slice(&l.hoods);
        out.extend_from_slice(&l.mixed_a);
        out.extend_from_slice(&l.mixed_b);
        out.extend_from_slice(&l.t15);
        out.extend_from_slice(&l.t16);
        for g in &self.gangs {
            self.order_gang(g.boss, &mut out);
        }
        if let Some(p) = l.t21 {
            // `0x573430`: itself, the five 0x12 lists, the 0x11 list, the vehicles.
            out.push(p);
            for f in ["type12.0", "type12.1", "type12.2", "type12.3", "type12.4"] {
                self.order_squads(self.kids(p, f), &mut out);
            }
            out.extend_from_slice(self.kids(p, "type11"));
            out.extend_from_slice(self.kids(p, "vehicles"));
        }
        if let Some(p) = l.t22 {
            // `0x4F5740`: itself, the 0x14 list, the 0x13 list, the vehicles.
            out.push(p);
            self.order_squads(self.kids(p, "type14"), &mut out);
            out.extend_from_slice(self.kids(p, "type13"));
            out.extend_from_slice(self.kids(p, "vehicles"));
        }
        out.extend(l.t20);
        out.extend_from_slice(&l.actors);
        out.push(l.train);
        out.extend_from_slice(self.kids(l.train, "carriages"));
        out.extend_from_slice(&l.trams);
        out.extend_from_slice(&l.trucks);
        out.extend_from_slice(&l.cars);
        for g in &self.gangs {
            out.extend(g.deliveries.iter().map(|h| h.vehicle));
        }
        // Game list `+0x1C4` (graveyard, by `+0x40`), then `+0x2EC4` (0x664E30 after the four gangs' buildings).
        out.extend_from_slice(&l.graveyard);
        out.extend_from_slice(&self.dying_hoods);
        // The `+0x24` list: type > 0x0E and (`Actor_is_active` 0x5A4710, the victim counter `+0x50`, or age bits
        // 30-31 of `+0x24` != 2) ([`id_lookup_findable`]). While a load resolves the references no event link is
        // resolved yet, so the derived victim count is 0 there, as the original's counter (`CrimeEvent_load_refs`
        // counts only what its own filtered lookups find).
        // The victims are counted once (one pass over the events), and only when some entry has age 2.
        let mut victims: Option<Vec<u32>> = None;
        for &o in &l.objects {
            let obj = &self.objects[o.index()];
            let t = obj.class.type_id().unwrap_or(0);
            let age = obj.data.actor().and_then(|a| a.bits_24.0.get(9).copied()).unwrap_or(0) & 3;
            let found = id_lookup_findable(t, age, || {
                let m = victims.get_or_insert_with(|| match events {
                    Some(ev) => {
                        let m = crate::fix_refs::victim_counts_of(self, ev.iter().copied());
                        if super::id_table::idx_verify() {
                            assert!(m == crate::fix_refs::victim_counts_by_index(self), "GX_IDX_VERIFY: victim counts of the kept events differ");
                        }
                        m
                    }
                    None => crate::fix_refs::victim_counts_by_index(self),
                });
                m.get(o.index()).map_or(0, |&n| n.min(0xFF) as u8)
            });
            if found {
                out.push(o);
            }
        }
        out
    }

    /// `0x664E30`: the object with this id, or `None` (the game's NULL).
    pub fn lookup(&self, id: u32) -> Option<ObjId> {
        self.index.by_id.get(id)
    }

    /// `0x664E30` like the game: from the index when it is up to date, otherwise by walking the live lists in the
    /// game's search order (for readers on `&World` that cannot call [`World::refresh_index`], e.g. `news::build`
    /// from the front end after a tick added or retired objects).
    pub fn lookup_live(&self, id: u32) -> Option<ObjId> {
        if !self.index.stale {
            return self.lookup(id);
        }
        self.id_search_order().into_iter().find(|o| !self.removed.contains(o) && self.objects[o.index()].game_id == Some(id))
    }

    /// Whether the id index is out of date (see [`World::refresh_index`]).
    pub fn index_is_stale(&self) -> bool {
        self.index.stale
    }

    /// The crime event with this `+0x08` in the list of type 0x21 (`0x5785E0`).
    pub fn event_of_21(&self, id: u32) -> Option<ObjId> {
        self.index.events_21.get(id)
    }

    /// The crime event with this `+0x08` in the list of type 0x22 (`0x4F79D0`).
    pub fn event_of_22(&self, id: u32) -> Option<ObjId> {
        self.index.events_22.get(id)
    }

    /// Resolves an id with the given lookup.
    pub fn find(&self, id: u32, lookup: Lookup) -> Option<ObjId> {
        match lookup {
            Lookup::ById => self.lookup(id),
            Lookup::EventOf21 => self.event_of_21(id),
            Lookup::EventOf22 => self.event_of_22(id),
            Lookup::AnyEvent => self.event_of_21(id).or_else(|| self.event_of_22(id)),
            Lookup::Chunk20 | Lookup::CourtCase | Lookup::Ignored => None,
        }
    }

    /// Builds the indexes and resolves every [`Ref::Unresolved`] that the lookups find.
    pub(super) fn resolve_all(&mut self) {
        let order = self.id_search_order();
        first_by_id(&self.objects, order, &mut self.index.by_id);
        self.index_events();
        let fix = |w: &World, r: &mut Ref| {
            if let Ref::Unresolved { id, lookup } = *r {
                if let Some(o) = w.find(id, lookup) {
                    *r = Ref::To(o);
                }
            }
        };
        // `find` only reads the indexes, so the objects can be taken out while their links are fixed.
        let mut objects = std::mem::take(&mut self.objects);
        for o in objects.iter_mut() {
            for l in o.links.iter_mut() {
                fix(self, &mut l.target);
            }
        }
        self.objects = objects;
        let mut links = std::mem::take(&mut self.game_links);
        for l in links.iter_mut() {
            fix(self, &mut l.target);
        }
        self.game_links = links;
        let mut tiles = std::mem::take(&mut self.tile_links);
        for t in tiles.iter_mut() {
            fix(self, &mut t.f_2c);
            fix(self, &mut t.f_30);
        }
        self.tile_links = tiles;
        let mut gangs = std::mem::take(&mut self.gangs);
        for g in gangs.iter_mut() {
            fix(self, &mut g.stats_88);
        }
        self.gangs = gangs;
        // `Hood1B_load_refs` 0x75D0F0: an id of the 0x1B list `+0xAC` is appended (0x434660) only when 0x664E30
        // finds it and the object's type is > 0x0E; the others are skipped (run 49 b3).
        for i in 0..self.objects.len() {
            if !matches!(self.objects[i].data, ObjData::T1B(_)) {
                continue;
            }
            let keep: Vec<bool> = self.objects[i]
                .links
                .iter()
                .map(|l| {
                    l.field != "+0xAC"
                        || matches!(l.target, Ref::To(o) if self.objects[o.index()].class.type_id().is_some_and(|t| t > 0x0E))
                })
                .collect();
            if keep.iter().all(|&k| k) {
                continue;
            }
            let mut k = keep.into_iter();
            let o = &mut self.objects[i];
            o.links.retain(|_| k.next().unwrap_or(true));
            let mut j = 0;
            for l in o.links.iter_mut().filter(|l| l.field == "+0xAC") {
                l.at[1] = j;
                j += 1;
            }
        }
    }
}

/// The list `+0x24` test of `Game_object_by_id` 0x664E30 (0x66514A..0x665176): type byte `+0x0A` > 3 and >= 0x0F,
/// then `Actor_is_active` 0x5A4710 (victim counter byte `+0x50` != 0) or age bits 30-31 of `+0x24` != 2 (age 3 is
/// findable again). The age bits are saved actor bit byte 9 (`Actor_load` 0x5A3140 reads it after bytes 0-8 and
/// shifts it by 30; `Actor_save` 0x5A3440 writes `+0x24 >> 30 & 3` in the same place). `victims` is only called for
/// age 2. Emulator golden: `tests/id_lookup_age_golden.txt` (`tools/agecases.py`).
pub fn id_lookup_findable(type_id: u8, age: u8, victims: impl FnOnce() -> u8) -> bool {
    type_id > 0x0E && (age & 3 != 2 || victims() != 0)
}
