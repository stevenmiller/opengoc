// SPDX-License-Identifier: GPL-3.0-or-later
//! Changing the world: new objects (with game ids), list insertion in the original order, removal of dead
//! objects. Used by the weekly steps that create or delete objects (`crate::week`). Spec: docs/systems/world.md.
//!
//! Object slots are never reused: a removed object keeps its [`ObjId`] (so stored ids stay valid) and is listed in
//! [`World::removed`]; it is taken out of every game list and of its owner's child list, and the id lookup no
//! longer finds it. References to it are left as they are, as in the original until `Week_fix_references`
//! 0x6635D0 repairs them.

use super::object::*;
use super::resolve::first_by_id;
use super::World;

/// A game list of [`super::GameLists`] that holds several objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameList {
    /// `+0x04`.
    Residents,
    /// `+0x144`.
    T24,
    /// `+0xC4`.
    Junctions,
    /// `+0x44`.
    T23,
    /// `+0x64`.
    Hoods,
    /// `+0x124`.
    MixedA,
    /// `+0x1A4`.
    MixedB,
    /// `+0x23CC`.
    T7219,
    /// `+0x27C`.
    Actors,
    /// `+0xE4`.
    T15,
    /// `+0x104`.
    T16,
    /// `+0x24`.
    Objects,
    /// `+0x21C`.
    Trams,
    /// `+0x23C`.
    Trucks,
    /// `+0x25C`.
    Cars,
    /// `+0x1C4` (not saved).
    Graveyard,
}

impl World {
    fn list_mut(&mut self, l: GameList) -> &mut Vec<ObjId> {
        self.index.stale = true;
        let x = &mut self.lists;
        match l {
            GameList::Residents => &mut x.residents,
            GameList::T24 => &mut x.t24,
            GameList::Junctions => &mut x.junctions,
            GameList::T23 => &mut x.t23,
            GameList::Hoods => &mut x.hoods,
            GameList::MixedA => &mut x.mixed_a,
            GameList::MixedB => &mut x.mixed_b,
            GameList::T7219 => &mut x.t7219,
            GameList::Actors => &mut x.actors,
            GameList::T15 => &mut x.t15,
            GameList::T16 => &mut x.t16,
            GameList::Objects => &mut x.objects,
            GameList::Trams => &mut x.trams,
            GameList::Trucks => &mut x.trucks,
            GameList::Cars => &mut x.cars,
            GameList::Graveyard => &mut x.graveyard,
        }
    }

    /// The objects of a game list, in order.
    pub fn list(&self, l: GameList) -> &[ObjId] {
        let x = &self.lists;
        match l {
            GameList::Residents => &x.residents,
            GameList::T24 => &x.t24,
            GameList::Junctions => &x.junctions,
            GameList::T23 => &x.t23,
            GameList::Hoods => &x.hoods,
            GameList::MixedA => &x.mixed_a,
            GameList::MixedB => &x.mixed_b,
            GameList::T7219 => &x.t7219,
            GameList::Actors => &x.actors,
            GameList::T15 => &x.t15,
            GameList::T16 => &x.t16,
            GameList::Objects => &x.objects,
            GameList::Trams => &x.trams,
            GameList::Trucks => &x.trucks,
            GameList::Cars => &x.cars,
            GameList::Graveyard => &x.graveyard,
        }
    }

    /// The person / object id counter game `+0x16F4` (`Actor_init` 0x5A2CD0, train re-entry …): returns the
    /// current value and increments it.
    pub fn new_game_id(&mut self) -> u32 {
        let id = self.game.city.g_16f4;
        self.game.city.g_16f4 = id.wrapping_add(1);
        id
    }

    /// Adds a new object (no references yet). With an owner it is appended to the owner's child list `field`
    /// (created if missing), like the game's list appends. The id index is updated (a new id is found only if no
    /// earlier object of the search order has it, as with the game's first-match lookup). Until the next
    /// [`World::reindex`] / [`World::refresh_index`] (the index is marked stale here) the new object counts as
    /// "after all loaded objects"; the reindex walks [`World::id_search_order`] over the live lists, which is the
    /// game's real order (0x664E30), and [`World::lookup_live`] does so at once (run 49 b).

    pub fn add_object(&mut self, class: Class, data: ObjData, owner: Option<(ObjId, &'static str)>) -> ObjId {
        let id = ObjId(self.objects.len() as u32);
        let game_id = data.game_id();
        self.objects.push(Object { class, game_id, owner, data, children: Vec::new(), links: Vec::new() });
        self.tile_people.dirty.mark(id);
        if let Some((o, field)) = owner {
            let obj = &mut self.objects[o.index()];
            match obj.children.iter_mut().find(|c| c.field == field) {
                Some(c) => c.ids.push(id),
                None => obj.children.push(ChildList { field, ids: vec![id] }),
            }
        }
        if let Some(g) = game_id {
            self.index.by_id.insert_first(g, id);
            self.index.stale = true;
        }
        id
    }

    /// Re-reads the cached [`Object::game_id`] of `o` after its id field was changed in place (a vehicle's `+0x80`
    /// renumbered by `Vehicle_place_at` 0x614E10, the train's re-entry id) and marks the id index out of date when
    /// it changed. Without it the save writes the old id for references to `o` (`refs_out`), which the reload no
    /// longer finds (run 26: the lieutenants' slot cars `+0x14` on Week 25.011).
    pub fn sync_game_id(&mut self, o: ObjId) {
        let g = self.objects[o.index()].data.game_id();
        if self.objects[o.index()].game_id != g {
            self.objects[o.index()].game_id = g;
            self.index.stale = true;
        }
    }

    /// Marks the id index out of date (see [`World::refresh_index`]); `actions::retire` and list edits call it.
    pub fn mark_index_stale(&mut self) {
        self.index.stale = true;
    }

    /// The game's `Game_object_by_id` 0x664E30 walks the live lists on every call; the World keeps an index that
    /// goes out of date when an object is added (a copy with the same id that the game would find first, e.g. a
    /// new detective in a police list before his retired policeman in list `+0x24`) or retired (moved to list
    /// `+0x24`). This rebuilds it when it is out of date; callers that look up ids after such changes in the same
    /// pass (the weekly `Week_fix_references`, arrests / kidnaps in the tick) call it first.
    pub fn refresh_index(&mut self) {
        if self.index.stale {
            self.reindex();
        }
    }

    /// `List_add_unique` 0x434660 (and the game's other "append if not present" list adds): appends `id` to the
    /// end of the list unless it is already in it. Returns whether it was added.
    pub fn list_add_unique(&mut self, l: GameList, id: ObjId) -> bool {
        let v = self.list_mut(l);
        if v.contains(&id) {
            return false;
        }
        v.push(id);
        true
    }

    /// Removes `id` from a game list (keeping the order of the others). Returns whether it was there.
    pub fn list_remove(&mut self, l: GameList, id: ObjId) -> bool {
        let v = self.list_mut(l);
        match v.iter().position(|&x| x == id) {
            Some(i) => {
                v.remove(i);
                true
            }
            None => false,
        }
    }

    /// Whether the object was removed.
    pub fn is_removed(&self, id: ObjId) -> bool {
        self.removed.contains(&id)
    }

    /// Removes an object and everything it owns from the world: out of every game list, its owner's child list,
    /// the gang delivery lists and the id indexes; marked in [`World::removed`].
    pub fn remove_object(&mut self, id: ObjId) {
        let mut stack = vec![id];
        let mut all = Vec::new();
        while let Some(o) = stack.pop() {
            if self.removed.insert(o) {
                self.detached_gang_tiles.remove(&o);
                // CrimeEvent_dtor 0x723040: a deleted police event clears its investigator's +0xC0
                // (an FBI event clears +0xBC). The detective stays in his list.
                let investigator = match &self.objects[o.index()].data {
                    ObjData::CrimeEvent(d) => Some((d.owner, self.objects[o.index()].link("+0x2C").and_then(Ref::obj))),
                    _ => None,
                };
                if let Some((owner, Some(investigator))) = investigator {
                    clear_crime_event_investigator(owner, &mut self.objects[investigator.index()]);
                }
                self.tile_people.dirty.mark(o);
                all.push(o);
                let detached_vehicles = dtor_vehicle_children(&mut self.objects[o.index()]);
                for vehicle in detached_vehicles {
                    crate::vehicle_retire::retire_vehicle(self, vehicle, false);
                }
                stack.extend(self.objects[o.index()].children.iter().flat_map(|c| c.ids.iter().copied()));
                // a truck / car / tram leaves the map first (vtable slot +8, 0x618CD0); not again for one already
                // retired into game list +0x24 (`crate::vehicle_retire`, deleted by World_cleanup_week). Run 50 b
                // (disassembly): the vehicle destructors 0x61B500 / 0x5FA510 (-> 0x60FF40) do not leave the map, but
                // the owners' do it first: detective 0x74D360 (car +0xB8) and FBI leader 0x589810 (car +0xB4) call
                // the car's vt +8 and drop the pointer; the accountant 0x1A / lawyer 0x1B give their car to the gang at
                // retire (`actions::retire`) and their destructors 0x4C2060 / 0x763C50 never touch it.
                // The old gang of a succession (`succession::retire_gang`, aged out of list +0x24 here) owns no
                // vehicle by then (run 50 b2, code-read): `Gang_end` 0x6E01B0 first releases the accountant /
                // lawyer (their car to +0x19C), then retires every +0x19C vehicle (`vehicle_retire`, off the list
                // and into +0x24), so its destructor finds +0x19C empty.
                if matches!(self.objects[o.index()].class, Class::Truck | Class::Car | Class::Tram) && !self.lists.objects.contains(&o) {
                    self.vehicle_leaves.push(o);
                }
            }
        }
        if let Some((owner, field)) = self.objects[id.index()].owner {
            if let Some(c) = self.objects[owner.index()].children.iter_mut().find(|c| c.field == field) {
                c.ids.retain(|&x| x != id);
            }
        }
        let l = &mut self.lists;
        for v in [
            &mut l.residents,
            &mut l.t24,
            &mut l.junctions,
            &mut l.t23,
            &mut l.hoods,
            &mut l.mixed_a,
            &mut l.mixed_b,
            &mut l.t7219,
            &mut l.actors,
            &mut l.t15,
            &mut l.t16,
            &mut l.objects,
            &mut l.trams,
            &mut l.trucks,
            &mut l.cars,
        ] {
            v.retain(|x| !all.contains(x));
        }
        for opt in [&mut l.t20, &mut l.t21, &mut l.t22] {
            if opt.is_some_and(|x| all.contains(&x)) {
                *opt = None;
            }
        }
        for g in &mut self.gangs {
            g.deliveries.retain(|d| !all.contains(&d.vehicle));
        }
        // the place `+0x15C` of a deleted vehicle goes with it (the side table is the port's, not saved; ids are never
        // reused, so a left-over entry only grew the table: 80 entries after 21 weeks of an independent city)
        for o in &all {
            self.vehicle_targets.remove(o);
        }
        // run 82 s: an up-to-date index holds an object only under its own id (`first_by_id` of the current ids;
        // every change of a list or an id marks it stale), so only those keys are looked at; a stale one is walked
        // whole as before (a Huge city's index has ~40 000 entries; `World_cleanup_week` removes objects one by one)
        if self.index.stale {
            for m in [&mut self.index.by_id, &mut self.index.events_21, &mut self.index.events_22] {
                m.retain(|v| !all.contains(&v));
            }
        } else {
            for &o in &all {
                if let Some(g) = self.objects[o.index()].game_id {
                    for m in [&mut self.index.by_id, &mut self.index.events_21, &mut self.index.events_22] {
                        m.remove_if(g, o);
                    }
                }
            }
        }
    }

    /// A multiplayer checkpoint read back (`canonical::Decode`): the id index is not part of the checkpoint, so it
    /// is rebuilt from the lists. The sessions refresh the index before every checkpoint, so the live world's index
    /// was this one too.
    pub(crate) fn decoded(&mut self) {
        self.reindex();
    }

    /// Rebuilds the id indexes from the current lists (the game's search order, removed objects left out).
    /// Stored references are not touched.
    pub fn reindex(&mut self) {
        self.index.stale = false;
        let mut events = std::mem::take(&mut self.index.events);
        let order = self.id_search_order_with(Some(events.refresh(&self.objects)));
        self.index.events = events;
        let (objects, removed) = (&self.objects, &self.removed);
        first_by_id(objects, order.into_iter().filter(|o| !removed.contains(o)), &mut self.index.by_id);
        self.index_events();
    }

    /// The indexes of the crime events of the lists of type 0x21 / 0x22 (`0x5785E0` / `0x4F79D0`).
    pub(super) fn index_events(&mut self) {
        let mut t = std::mem::take(&mut self.index.events_21);
        match self.lists.t21 {
            Some(p) => first_by_id(&self.objects, self.objects[p.index()].child_list("events").iter().copied(), &mut t),
            None => t.clear(),
        }
        self.index.events_21 = t;
        let mut t = std::mem::take(&mut self.index.events_22);
        match self.lists.t22 {
            Some(p) => first_by_id(&self.objects, self.objects[p.index()].child_list("events").iter().copied(), &mut t),
            None => t.clear(),
        }
        self.index.events_22 = t;
    }
}

/// `Detective_dtor` 0x74D360 / `FbiLeader_dtor` 0x589810 call the owned car's virtual `+8` and clear its pointer;
/// they do not delete the car. These references are represented as `vehicle` child lists in the World.
fn dtor_vehicle_children(owner: &mut Object) -> Vec<ObjId> {
    if !matches!(owner.class, Class::T12 | Class::T14) {
        return Vec::new();
    }
    owner.children.iter_mut().find(|c| c.field == "vehicle").map_or_else(Vec::new, |c| std::mem::take(&mut c.ids))
}

/// The back-link cleared by `CrimeEvent_dtor` 0x723040 (`owner` is +0x20: 0 police, nonzero FBI).
fn clear_crime_event_investigator(owner: u32, investigator: &mut Object) {
    let field = if owner == 0 { "+0xC0" } else { "+0xBC" };
    investigator.links.retain(|l| l.field != field);
}

#[cfg(test)]
mod crime_event_dtor_tests {
    use super::*;
    use formats::save::objects::{Entity, Pos};

    fn object() -> Object {
        Object { class: Class::Plain, game_id: None, owner: None, data: ObjData::Plain(Box::new(Entity { f_0e: 0, f_10: 0, f_0f: 0, f_0c: 0, f_11: 0, kind: 1, pos: Pos { x: 0, y: 0, f_4: 0, f_5: 0 } })), children: vec![], links: vec![] }
    }

    #[test]
    fn detective_destructors_retire_owned_cars_instead_of_deleting_them() {
        let mut detective = object();
        detective.class = Class::T12;
        detective.children = vec![ChildList { field: "vehicle", ids: vec![ObjId(9)] }, ChildList { field: "events", ids: vec![ObjId(10)] }];
        assert_eq!(dtor_vehicle_children(&mut detective), [ObjId(9)]);
        assert!(detective.child_list("vehicle").is_empty());
        assert_eq!(detective.child_list("events"), [ObjId(10)]);

        let mut leader = object();
        leader.class = Class::T14;
        leader.children = vec![ChildList { field: "vehicle", ids: vec![ObjId(11)] }];
        assert_eq!(dtor_vehicle_children(&mut leader), [ObjId(11)]);

        let mut other = object();
        other.children = vec![ChildList { field: "vehicle", ids: vec![ObjId(12)] }];
        assert!(dtor_vehicle_children(&mut other).is_empty());
        assert_eq!(other.child_list("vehicle"), [ObjId(12)]);
    }

    #[test]
    fn clears_only_the_investigators_case_link_for_the_event_owner() {
        let link = |field: &'static str| Link { field, at: [0; 3], target: Ref::To(ObjId(7)) };
        let mut police = object();
        police.links = vec![link("+0xC0"), link("+0xBC"), link("+0x8C")];
        clear_crime_event_investigator(0, &mut police);
        assert_eq!(police.links.iter().map(|l| l.field).collect::<Vec<_>>(), ["+0xBC", "+0x8C"]);

        let mut fbi = object();
        fbi.links = vec![link("+0xC0"), link("+0xBC"), link("+0x8C")];
        clear_crime_event_investigator(1, &mut fbi);
        assert_eq!(fbi.links.iter().map(|l| l.field).collect::<Vec<_>>(), ["+0xC0", "+0x8C"]);
    }
}

#[cfg(test)]
mod vehicle_target_tests {
    use crate::world::{Class, World};

    /// A deleted car loses its re-plan place `+0x15C` (`World::vehicle_targets`); other cars keep theirs. Skips
    /// without an installation (it starts from the install's first scenario).
    #[test]
    fn removed_car_drops_its_vehicle_target() {
        let Ok(dir) = formats::GameDir::locate(&[]) else {
            eprintln!("skip: no game installation");
            return;
        };
        let (Ok(bytes), Ok(tables)) = (dir.read("Scenarios/Scene1.dat"), formats::tables::Tables::load(&dir)) else {
            eprintln!("skip: no scenario or tables");
            return;
        };
        let mut w = World::from_save(formats::save::parse(&bytes).unwrap(), tables);
        let cars: Vec<_> = (0..w.objects.len() as u32).map(crate::world::ObjId).filter(|&id| w.obj(id).class == Class::Car).take(2).collect();
        let [gone, kept] = cars[..] else { panic!("the scenario has two cars") };
        let place = crate::behaviour::Pos { x: 10, y: 12, sx: 0x30, sy: 0x30 };
        w.vehicle_targets.insert(gone, place);
        w.vehicle_targets.insert(kept, place);
        w.remove_object(gone);
        assert!(w.removed.contains(&gone));
        assert!(!w.vehicle_targets.contains_key(&gone));
        assert_eq!(w.vehicle_targets.get(&kept), Some(&place));
    }
}
