// SPDX-License-Identifier: GPL-3.0-or-later
//! One world object: its class, its fields, the objects it owns and its references (docs/systems/world.md).

use formats::save::objects::vehicle::{Tram, Train, TrainCarriage, Vehicle0B, Truck, Car};
use formats::save::objects::chunks::{Junction, Type07, Type7219};
use formats::save::objects::person::*;
use formats::save::objects::Entity;

/// Index of an object in [`super::World::objects`]. Stable for the life of the `World` (objects are never
/// moved; a removed object would keep its slot).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[derive(canonical::Encode)]
pub struct ObjId(pub u32);

impl ObjId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// The class of an object. `type_id` = byte `+0x0A` of the game object (the type byte of the save lists);
/// classes without one are containers the game creates directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[derive(canonical::Encode)]
pub enum Class {
    /// Types 1–3: plain map objects (chunk 15).
    Plain,
    /// Type 7 (not in the shipped files).
    T07,
    /// Chunk 5 junction (with its marker chains as data).
    Junction,
    /// Chunk 5 `Type7219` list (game `+0x23CC`).
    T7219,
    Tram,
    Train,
    /// The four carriages of the train (type 0x09).
    TrainCarriage,
    Vehicle0B,
    Truck,
    Car,
    /// Type 0x0F.
    Actor,
    /// Type 0x10.
    Civilian,
    T11,
    T12,
    T13,
    T14,
    T15,
    T16,
    T18,
    T19,
    T1A,
    T1B,
    T1C,
    /// Type 0x1D.
    Hood,
    /// Type 0x1E: a gang (its boss).
    Gang,
    T1F,
    /// Type 0x20 (game `+0x2A4`): the mayor (decided run 48 b: `Election_start` 0x4BCD00 tests game `+0x2A4`'s life
    /// state, the election winner becomes a new type 0x20 there, `election_week`).
    T20,
    /// Type 0x21 (game `+0x29C`): the police (decided run 48 b: its lists hold the detectives / policemen and the
    /// police crime events, `patrol`, `police_week`).
    T21,
    /// Type 0x22 (game `+0x2A0`): the FBI (decided run 48 b: leaders `+0xB8`, agents `+0xD8`, FBI crime events,
    /// `patrol::fbi`).
    T22,
    T23,
    T24,
    /// A crime event of type 0x21 / 0x22 (0x48 bytes, no type byte).
    CrimeEvent,
}

impl Class {
    /// The game's type id (`+0x0A`), when the class has one. Plain map objects keep theirs in the entity.
    pub fn type_id(self) -> Option<u8> {
        use Class::*;
        Some(match self {
            Plain | Junction | T7219 | CrimeEvent => return None,
            T07 => 0x07,
            Tram => 0x08,
            Train => 0x09,
            TrainCarriage => 0x0A,
            Vehicle0B => 0x0B,
            Truck => 0x0C,
            Car => 0x0D,
            Actor => 0x0F,
            Civilian => 0x10,
            T11 => 0x11,
            T12 => 0x12,
            T13 => 0x13,
            T14 => 0x14,
            T15 => 0x15,
            T16 => 0x16,
            T18 => 0x18,
            T19 => 0x19,
            T1A => 0x1A,
            T1B => 0x1B,
            T1C => 0x1C,
            Hood => 0x1D,
            Gang => 0x1E,
            T1F => 0x1F,
            T20 => 0x20,
            T21 => 0x21,
            T22 => 0x22,
            T23 => 0x23,
            T24 => 0x24,
        })
    }

    /// Vehicles: id at `+0x80`.
    pub fn is_vehicle(self) -> bool {
        use Class::*;
        matches!(self, Tram | Train | TrainCarriage | Vehicle0B | Truck | Car)
    }

    /// Classes derived from the actor (type 0x0F): id at `+0x40`.
    pub fn is_actor(self) -> bool {
        matches!(self.type_id(), Some(t) if t >= 0x0F)
    }
}

/// The fields of an object as the save stores them (the `formats` structs). Nested objects that the class owns
/// (members, vehicles, garages, hoods …) are **moved out** into [`Object::children`]: their list fields
/// here are left empty (`Vec`) / `None` (`Option`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum ObjData {
    Plain(Box<Entity>),
    T07(Box<Type07>),
    Junction(Box<Junction>),
    T7219(Box<Type7219>),
    Tram(Box<Tram>),
    Train(Box<Train>),
    TrainCarriage(Box<TrainCarriage>),
    Vehicle0B(Box<Vehicle0B>),
    Truck(Box<Truck>),
    Car(Box<Car>),
    Actor(Box<Actor>),
    Civilian(Box<Civilian>),
    T11(Box<Type11>),
    T12(Box<Type12>),
    T13(Box<Type13>),
    T14(Box<Type14>),
    T15(Box<Type15>),
    T16(Box<Type16>),
    T18(Box<Type18>),
    T19(Box<Type19>),
    T1A(Box<Type1A>),
    T1B(Box<Type1B>),
    T1C(Box<Type1C>),
    Hood(Box<Hood>),
    Gang(Box<Gang>),
    T1F(Box<Type1F>),
    T20(Box<Type20>),
    T21(Box<Type21>),
    T22(Box<Type22>),
    T23(Box<Type23>),
    T24(Box<Type24>),
    CrimeEvent(Box<CrimeEvent>),
}

impl ObjData {
    /// The actor part (type 0x0F and every class derived from it).
    pub fn actor(&self) -> Option<&Actor> {
        match self {
            ObjData::Actor(a) => Some(a),
            _ => self.civilian().map(|c| &c.base.base),
        }
    }

    /// The civilian part (type 0x10 and every class derived from it; for types 0x20–0x22 the part at `+0x48`).
    pub fn civilian(&self) -> Option<&Civilian> {
        use ObjData::*;
        Some(match self {
            Civilian(p) => p,
            T11(p) => &p.base,
            T12(p) => &p.base.base,
            T13(p) => &p.base,
            T14(p) => &p.base.base,
            T15(p) => &p.base,
            T16(p) => &p.base,
            T18(p) => &p.base,
            T19(p) => &p.base,
            T23(p) => &p.base.base,
            T24(p) => &p.base,
            T1A(p) => &p.base.base,
            T1B(p) => &p.base.base,
            T1C(p) => &p.base.base.base,
            Hood(p) => &p.base.base,
            Gang(p) => &p.base.base,
            T1F(p) => &p.base.base.base.base,
            T20(p) => &p.base,
            T21(p) => &p.base,
            T22(p) => &p.base,
            _ => return None,
        })
    }

    /// Mutable [`ObjData::actor`].
    pub fn actor_mut(&mut self) -> Option<&mut Actor> {
        match self {
            ObjData::Actor(a) => Some(a),
            _ => self.civilian_mut().map(|c| &mut c.base.base),
        }
    }

    /// Mutable [`ObjData::civilian`].
    pub fn civilian_mut(&mut self) -> Option<&mut Civilian> {
        use ObjData::*;
        Some(match self {
            Civilian(p) => p,
            T11(p) => &mut p.base,
            T12(p) => &mut p.base.base,
            T13(p) => &mut p.base,
            T14(p) => &mut p.base.base,
            T15(p) => &mut p.base,
            T16(p) => &mut p.base,
            T18(p) => &mut p.base,
            T19(p) => &mut p.base,
            T23(p) => &mut p.base.base,
            T24(p) => &mut p.base,
            T1A(p) => &mut p.base.base,
            T1B(p) => &mut p.base.base,
            T1C(p) => &mut p.base.base.base,
            Hood(p) => &mut p.base.base,
            Gang(p) => &mut p.base.base,
            T1F(p) => &mut p.base.base.base.base,
            T20(p) => &mut p.base,
            T21(p) => &mut p.base,
            T22(p) => &mut p.base,
            _ => return None,
        })
    }

    /// The hood-base part (types 0x1A–0x1F).
    pub fn hood_base(&self) -> Option<&HoodBase> {
        use ObjData::*;
        Some(match self {
            T1A(p) => &p.base,
            T1B(p) => &p.base,
            T1C(p) => &p.base.base,
            Hood(p) => &p.base,
            Gang(p) => &p.base,
            T1F(p) => &p.base.base.base,
            _ => return None,
        })
    }

    /// The vehicle base part (types 0x08–0x0D).
    pub fn vehicle(&self) -> Option<&formats::save::objects::vehicle::Vehicle> {
        use ObjData::*;
        Some(match self {
            Tram(b) => &b.base,
            Train(b) => &b.base,
            TrainCarriage(b) => &b.base,
            Vehicle0B(b) => &b.base,
            Truck(b) => &b.base,
            Car(b) => &b.base,
            _ => return None,
        })
    }

    /// The map entity part, if the class has one.
    pub fn entity(&self) -> Option<&Entity> {
        use ObjData::*;
        match self {
            Plain(e) => Some(e),
            T07(e) => Some(&e.base),
            Junction(e) => Some(&e.base),
            T7219(e) => Some(&e.base),
            CrimeEvent(_) => None,
            _ => self.vehicle().map(|b| &b.base).or_else(|| self.actor().map(|a| &a.base)),
        }
    }

    /// The game's object id: `+0x40` for actors and everything derived from them (for 0x20–0x22 the id of the
    /// civilian part, game `+0x88`), `+0x80` for vehicles (`f_64[7]`), `+0x08` for crime events. Other classes
    /// are never looked up by id.
    pub fn game_id(&self) -> Option<u32> {
        if let ObjData::CrimeEvent(e) = self {
            return Some(e.event_id);
        }
        if let Some(b) = self.vehicle() {
            return Some(b.f_64.0[7]);
        }
        self.actor().map(|a| a.game_id)
    }

    /// Life state (bits 27–29 of `+0x24`, see `crate::lifecycle`): the save stores them as the byte
    /// `bits_24b`, the 3-bit value itself (decided run 48 b: the actor reader 0x44CC60 ends with
    /// `+0x24 = byte << 27 & 0x38000000 | rest`). `None` for classes without an
    /// actor part.
    pub fn life_state(&self) -> Option<u8> {
        self.actor().map(|a| a.bits_24b)
    }
}

/// Which lookup the game uses to turn a stored id into a pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[derive(canonical::Encode)]
pub enum Lookup {
    /// `0x664E30`: any object by id (search order: [`super::World::id_search_order`]). Also both ids of a report
    /// entry of kind 19 (`ReportEntry_load_refs` 0x437150, run 49 b3).
    ById,
    /// `0x665660`: an object of the chunk 20 list (game `+0x2A8`) by its `+0x20`. That list is empty in every
    /// shipped file, so these ids never resolve (the game stores NULL).
    Chunk20,
    /// `0x5785E0`: a crime event of type 0x21 by its `+0x08`.
    EventOf21,
    /// `0x4F79D0`: a crime event of type 0x22 by its `+0x08`.
    EventOf22,
    /// `0x666B80`: a crime event of type 0x21, else of type 0x22.
    AnyEvent,
    /// `0x485800` (`CourtCases_find`): a court case of game list `+0x6F20` by its `+4` (crime event id). The list
    /// is `World::game.chunk16` (no world objects), so [`super::World::find`] leaves the ref unresolved and the
    /// gang AI turns it into the case's index (`World::a_case_node_tag`, the original's pointer); ids are unique per
    /// case (`court_week`: a case is added only when none has the event's id).
    CourtCase,
    /// The value is read but not looked up: crime event `+0x2C` when the event's `+0x20` is not 0 or 1 (the
    /// pointer is not set), and the gang tree nodes' list `+0x20` (`0x674C80` keeps the plain numbers).
    Ignored,
}

/// A stored reference after loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[derive(canonical::Encode)]
pub enum Ref {
    /// No reference stored (`present` flag 0): the game's NULL pointer.
    Null,
    /// The referenced object.
    To(ObjId),
    /// An id that the lookup did not find (the game would store NULL / leave the field untouched).
    Unresolved { id: u32, lookup: Lookup },
}

impl Ref {
    pub fn obj(self) -> Option<ObjId> {
        match self {
            Ref::To(o) => Some(o),
            _ => None,
        }
    }
}

/// One reference of an object (chunk 12). `field` names the game field (offset) or the sub-record, as in
/// docs/formats/save_objects.md; `at` indexes the sub-record (route, step, list element …) where needed,
/// unused positions are 0. Field names and `at` per class: docs/systems/world.md.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Link {
    pub field: &'static str,
    pub at: [u32; 3],
    pub target: Ref,
}

/// Nested objects owned by an object, in load order (= the order of the game's list).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct ChildList {
    /// Name of the field in the `formats` struct they came from (e.g. `members`, `garage.cars`, `type12.2`).
    pub field: &'static str,
    pub ids: Vec<ObjId>,
}

/// One world object.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Object {
    pub class: Class,
    /// [`ObjData::game_id`], cached.
    pub game_id: Option<u32>,
    /// The object that owns this one and the field of its list, or `None` for objects of the game's lists.
    pub owner: Option<(ObjId, &'static str)>,
    pub data: ObjData,
    pub children: Vec<ChildList>,
    pub links: Vec<Link>,
}

impl Object {
    /// The owned objects of one list field (empty if there is none).
    pub fn child_list(&self, field: &str) -> &[ObjId] {
        self.children.iter().find(|c| c.field == field).map(|c| c.ids.as_slice()).unwrap_or(&[])
    }

    /// The first link with this field name.
    pub fn link(&self, field: &str) -> Option<Ref> {
        self.links.iter().find(|l| l.field == field).map(|l| l.target)
    }
}
