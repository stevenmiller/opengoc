// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional, session-owned observation of actual outcomes. Nothing here is part of the world,
//! save format, game messages or random stream. An injury is only published after a death.

use crate::world::{ObjData, ObjId, World};
use canonical::Encode;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Encode)]
pub enum Cause {
    Fire,
    Explosion,
    Smash,
    Gunfire,
    Hit,
    Clash,
    Unknown,
}

impl Cause {
    pub(crate) fn impact(code: u8) -> Self {
        match code {
            1 => Self::Explosion,
            2 => Self::Fire,
            3 => Self::Smash,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Attack(Cause),
    Death(Cause),
    Arrest,
    Kidnap,
    Raid,
}

/// Snapshot the name before replacement, promotion or retirement. Only bosses have custom names.
#[derive(Clone, Debug, PartialEq, Eq, Encode)]
enum Name {
    Pool { sex: u8, group: u8, first: u8, last: u8 },
    Boss(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Encode)]
pub struct Person {
    /// Valid in the current world only. Use the name snapshot when displaying past events.
    pub id: ObjId,
    pub game_id: u32,
    pub gang: Option<u8>,
    pub class: u8,
    /// One bit per gang that knew the person at the time of the incident.
    pub known: u8,
    name: Option<Name>,
}

impl Person {
    pub fn from_world(w: &World, id: ObjId) -> Option<Self> {
        let obj = w.objects.get(id.index())?;
        let a = obj.data.actor()?;
        let name = match &obj.data {
            ObjData::Gang(g) => {
                let text = |b: &[u8]| b.iter().copied().take_while(|&c| c != 0).map(char::from).collect::<String>();
                Some(Name::Boss(format!("{} {}", text(&g.first_name), text(&g.second_name))))
            }
            _ => {
                crate::new_game::sex_and_group(w.layout, a).map(|(sex, group)| Name::Pool { sex, group, first: a.face, last: a.face_part })
            }
        };
        let gang = obj.data.hood_base().map(|h| (h.flags & 31) as u8).filter(|&g| usize::from(g) < w.gang_bytes());
        Some(Self { id, game_id: a.game_id, gang, class: a.base.kind, known: crate::gang_bits::hood_known_mask(w, id), name })
    }

    pub fn name(&self, names: Option<&formats::names::Names>) -> Option<String> {
        match self.name.as_ref()? {
            Name::Boss(s) => Some(s.clone()),
            Name::Pool { sex, group, first, last } => {
                let lists = &names?.groups.get(usize::from(*group))?.lists;
                let first = lists.get(usize::from(*sex))?.get(usize::from(*first))?;
                let last = lists[2].get(usize::from(*last))?;
                Some(format!("{first} {last}"))
            }
        }
    }

    fn rebind(&mut self, w: &World) -> bool {
        let Some(id) = w.lookup_live(self.game_id) else { return false };
        let Some(live) = Self::from_world(w, id) else { return false };
        if self.class != live.class || self.name != live.name || self.gang != live.gang {
            return false;
        }
        self.id = id;
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incident {
    /// Zero-based week and raw game clock at confirmation.
    pub week: u32,
    pub tick: u32,
    /// For a death, the site of the injury if observed. A burning victim can move.
    pub x: i16,
    pub y: i16,
    pub kind: Kind,
    pub actor: Option<Person>,
    /// For an attack, the building controller at impact.
    pub victim: Option<Person>,
    pub target_gang: Option<u8>,
}

/// The specific action that first set an address bit. An approach may reveal a
/// business even when the visitor turns back without completing the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoveryMethod {
    Approach { order: Option<u8> },
    Explore,
    /// Exploring the linked front exposed a second site when stealth + rating > threshold.
    Front { x: i32, y: i32, stealth: u8, rating: u8, threshold: u8 },
    /// A takeover report when construction is false.
    Newspaper { construction: bool },
    /// The weekly disclosure test when assault is false.
    Captive { assault: bool },
    Control,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discovery {
    /// The gang that learned the address and its boss at that instant.
    pub slot: usize,
    pub boss: Option<u32>,
    /// Gang running the business at that instant, independent of ownership.
    pub target_gang: usize,
    pub hq: bool,
    pub x: i32,
    pub y: i32,
    pub tick: u32,
    /// The actual visitor, captive who talked or manager who took control, if available.
    pub actor: Option<Person>,
    pub method: DiscoveryMethod,
}

#[derive(Clone, Debug, Encode)]
struct Injury {
    actor: Option<Person>,
    victim: Person,
    site: (i16, i16),
    cause: Cause,
}

/// A shop can change hands between its close and the manager's payment.
/// Keep the two postings separate. The shop's profit alone cannot establish either receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopPosting {
    Close {
        at: (i32, i32),
        gang: Option<usize>,
        profit: i32,
        bank_change: Option<i32>,
        direct: bool,
    },
    Payment { at: (i32, i32), gang: usize, paid: i32, skimmed: i32 },
}

/// Keep one per session. Capturing swaps it in on the simulation thread for just the
/// requested calls. Outside that scope the hooks do no lookups or allocations.
#[derive(Clone, Default, Debug)]
pub struct Recorder {
    events: Vec<Incident>,
    pending: Vec<Injury>,
    discoveries: Vec<Discovery>,
    shops: Vec<ShopPosting>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

fn record(f: impl FnOnce(&mut Recorder)) {
    ACTIVE.with_borrow_mut(|slot| {
        if let Some(r) = slot {
            f(r);
        }
    });
}

pub(crate) fn shop_close(w: &World, bi: usize, k: usize, ctrl: &crate::week::CtrlInfo, profit: i32, bank_change: Option<i32>) {
    record(|r| {
        let (x, y) = crate::tick::building_attack::map_pos(w, bi, k);
        r.shops.push(ShopPosting::Close {
            at: (i32::from(x), i32::from(y)),
            gang: ctrl.gang,
            profit,
            bank_change,
            direct: ctrl.ctrl == crate::business_week::Controller::Gang,
        });
    });
}

pub(crate) fn shop_payment(at: (i32, i32), gang: usize, paid: i32, skimmed: i32) {
    record(|r| r.shops.push(ShopPosting::Payment { at, gang, paid, skimmed }));
}

impl Recorder {
    /// Nested sessions and unwinding both restore the previous observer.
    pub fn capture<T>(&mut self, work: impl FnOnce() -> T) -> T {
        struct Guard<'a>(&'a mut Recorder, Option<Recorder>);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                *self.0 = ACTIVE.replace(self.1.take()).unwrap_or_default();
            }
        }
        let outer = ACTIVE.replace(Some(std::mem::take(self)));
        let _guard = Guard(self, outer);
        work()
    }

    pub fn drain(&mut self) -> std::vec::Drain<'_, Incident> {
        self.events.drain(..)
    }

    pub fn drain_discoveries(&mut self) -> std::vec::Drain<'_, Discovery> {
        self.discoveries.drain(..)
    }

    pub fn drain_shops(&mut self) -> std::vec::Drain<'_, ShopPosting> {
        self.shops.drain(..)
    }

    /// Optional companion data only, for a save made during a fall or fire.
    pub fn pending_bytes(&self) -> Vec<u8> {
        if self.pending.is_empty() {
            return vec![];
        }
        let mut enc = canonical::Encoder::capturing(false);
        enc.bytes(b"INJ1");
        self.pending.encode(&mut enc);
        enc.finish_with_bytes().1
    }

    /// Resolve saved identities again. An obsolete attacker becomes unknown and
    /// a missing or no longer dying victim cannot be matched to a later incident.
    pub fn restore_pending(&mut self, w: &World, bytes: &[u8]) -> bool {
        self.pending.clear();
        if bytes.is_empty() {
            return true;
        }
        if bytes.len() > 256 * 1024 || !bytes.starts_with(b"INJ1") {
            return false;
        }
        let Ok(mut rows) = canonical::decode_all::<Vec<Injury>>(&bytes[4..]) else { return false };
        rows.retain_mut(|r| {
            if !r.victim.rebind(w) || !matches!(w.obj(r.victim.id).data.life_state(), Some(1 | 4)) {
                return false;
            }
            if r.actor.as_mut().is_some_and(|a| !a.rebind(w)) {
                r.actor = None;
            }
            true
        });
        self.pending = rows;
        true
    }

    fn emit(&mut self, w: &World, at: (i16, i16), kind: Kind, actor: Option<Person>, victim: Option<Person>, target_gang: Option<u8>) {
        let (x, y) = at;
        let event = Incident { week: w.week(), tick: w.game.city.g_16dc, x, y, kind, actor, victim, target_gang };
        if self.events.last() != Some(&event) {
            self.events.push(event);
        }
    }
}

/// Called immediately before setting an address bit, after any linked tile
/// forwarding. Protection payments and knowing a hood do not expose a business.
pub(crate) fn discover(w: &World, bi: usize, k: usize, gang: u8, actor: Option<ObjId>, method: DiscoveryMethod) {
    record(|r| {
        let slot = usize::from(gang);
        if slot >= w.gang_bytes() || !crate::week::gang_alive(w, slot) {
            return;
        }
        let Some(observer) = w.gangs.get(slot) else { return };
        let Some(tile) = w.game.city.blocks.get(bi).and_then(|b| b.tiles.get(k)) else { return };
        if !matches!(tile.kind, 2 | 3 | 6 | 7 | 9) || (matches!(tile.kind, 3 | 9) && tile.a != -1) {
            return;
        }
        let Some(b) = crate::buildings::building(&tile.body) else { return };
        if crate::gang_bits::knows(w, bi, k, b.bits_28, slot) {
            return;
        }
        let Some(link) = w.tile_links.find(bi, k) else { return };
        let target_gang = usize::from(crate::gang_ai_handlers7::controller_gang(w, link.f_2c));
        if slot == target_gang || target_gang >= w.gang_count() || !crate::week::gang_alive(w, target_gang) {
            return;
        }
        let (x, y) = crate::tick::building_attack::map_pos(w, bi, k);
        let home = &crate::week::gang_data(w, target_gang).pos_2d0;
        r.discoveries.push(Discovery {
            slot,
            boss: w.obj(observer.boss).data.game_id(),
            target_gang,
            hq: tile.kind == 2 && (home.x, home.y) == (x, y),
            x: i32::from(x),
            y: i32::from(y),
            tick: w.game.city.g_16dc,
            actor: actor.and_then(|id| Person::from_world(w, id)),
            method,
        });
    });
}

/// One notification per anchor before damage can remove the controller.
pub(crate) fn attack(w: &World, bi: usize, k: usize, impact: u8, attacker: Option<ObjId>) {
    record(|r| {
        let at = crate::tick::building_attack::map_pos(w, bi, k);
        let actor = attacker.and_then(|a| Person::from_world(w, a));
        let link = w.tile_links.find(bi, k);
        let victim = link.and_then(|l| l.f_2c.obj()).and_then(|v| Person::from_world(w, v));
        let target = victim.as_ref().and_then(|v| v.gang).or_else(|| {
            let owner = link?.f_30.obj()?;
            w.gangs.iter().position(|s| s.boss == owner).map(|g| g as u8)
        });
        r.emit(w, at, Kind::Attack(Cause::impact(impact)), actor, victim, target);
    });
}

/// Called only for an actual hit, never for an order or a near miss. A further
/// hit on a falling or burning person must not transfer credit.
pub(crate) fn wound(w: &World, who: ObjId, attacker: Option<ObjId>, cause: Cause) {
    record(|r| {
        if w.is_removed(who) || w.obj(who).data.life_state() != Some(0) {
            return;
        }
        let Some(victim) = Person::from_world(w, who) else { return };
        let Some(pos) = crate::message_log::pos_of(w, who) else { return };
        let actor = attacker.and_then(|a| Person::from_world(w, a));
        // Also discard interrupted transitions, e.g. retired people at the week boundary.
        r.pending.retain(|i| {
            !w.is_removed(i.victim.id) && w.objects.get(i.victim.id.index()).is_some_and(|o| matches!(o.data.life_state(), Some(1 | 4)))
        });
        r.pending.push(Injury { actor, victim, site: (pos.x, pos.y), cause });
    });
}

pub(crate) fn death(w: &World, who: ObjId) {
    record(|r| {
        if let Some(index) = r.pending.iter().position(|i| i.victim.id == who && Some(i.victim.game_id) == w.obj(who).data.game_id()) {
            let hit = r.pending.swap_remove(index);
            let gang = hit.victim.gang;
            r.emit(w, hit.site, Kind::Death(hit.cause), hit.actor, Some(hit.victim), gang);
        } else {
            let Some(v) = Person::from_world(w, who) else { return };
            // A lieutenant leaves a second, civilian actor to play his fall. Only report
            // civilians when the actual hit was observed, to avoid counting this copy.
            if v.class == 0x10 {
                return;
            }
            let Some(p) = crate::message_log::pos_of(w, who) else { return };
            let gang = v.gang;
            r.emit(w, (p.x, p.y), Kind::Death(Cause::Unknown), None, Some(v), gang);
        }
    });
}

pub(crate) fn surrender(w: &World, who: ObjId, by: ObjId) {
    record(|r| {
        if w.obj(who).data.hood_base().is_some_and(|h| h.flags & crate::crime_events::flag84::ARRESTED != 0) {
            return;
        }
        let Some(v) = Person::from_world(w, who) else { return };
        let Some(at) = crate::message_log::pos_of(w, who) else { return };
        let Some(actor) = Person::from_world(w, by) else { return };
        let kind = if matches!(actor.class, 0x1C | 0x1F) { Kind::Kidnap } else { Kind::Arrest };
        let gang = v.gang;
        r.emit(w, (at.x, at.y), kind, Some(actor), Some(v), gang);
    });
}

pub(crate) fn raid(w: &World, who: ObjId, by: ObjId, gang: u8, at: crate::behaviour::Pos) {
    record(|r| {
        r.emit(w, (at.x, at.y), Kind::Raid, Person::from_world(w, by), Person::from_world(w, who), Some(gang));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tick::{building_attack, hood_goals, people, TickState};
    use crate::world::{Class, Ref};

    #[test]
    fn observers_work_only_in_scope_and_do_not_share_events() {
        let mut outer = Recorder::default();
        let mut inner = Recorder::default();
        let note = |tick| {
            record(|r| {
                r.events.push(Incident { week: 0, tick, x: 1, y: 2, kind: Kind::Raid, actor: None, victim: None, target_gang: None })
            })
        };
        note(0);
        outer.capture(|| {
            note(1);
            inner.capture(|| note(2));
            std::thread::spawn(move || note(3)).join().unwrap();
            note(4);
        });
        note(5);
        assert_eq!(outer.drain().map(|e| e.tick).collect::<Vec<_>>(), [1, 4]);
        assert_eq!(inner.drain().next().unwrap().tick, 2);
        assert_eq!(outer.drain().count(), 0);
    }

    #[test]
    fn captured_names_do_not_depend_on_live_objects() {
        use formats::names::{NameGroup, Names};
        let mut p = Person {
            id: ObjId(0),
            game_id: 42,
            gang: Some(1),
            class: 0x1C,
            known: 2,
            name: Some(Name::Pool { sex: 1, group: 0, first: 0, last: 0 }),
        };
        let names = Names { groups: vec![NameGroup { lists: [vec![], vec!["First".into()], vec!["Last".into()]] }], nicknames: vec![] };
        assert_eq!(p.name(Some(&names)).as_deref(), Some("First Last"));
        assert_eq!(p.name(None), None);
        p.name = Some(Name::Boss("Custom".into()));
        assert_eq!(p.name(None).as_deref(), Some("Custom"));
    }

    fn scene() -> World {
        let dir = formats::GameDir::locate(&[]).expect("test asset copy");
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load()
    }

    #[test]
    #[ignore = "requires the scenario and tables"]
    fn actual_arrest_kidnap_and_hit_carry_the_correct_participants_once() {
        let mut w = scene();
        let by_class = |class| ObjId(w.objects.iter().position(|o| o.class == class).unwrap() as u32);
        let detective = by_class(Class::T12);
        let lieutenant = by_class(Class::T1F);
        let [first, second, third] = [w.gangs[0].boss, w.gangs[1].boss, w.gangs[2].boss];
        let mut state = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
        let data = people::TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = people::PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        let mut book = Recorder::default();
        book.capture(|| {
            assert!(crate::patrol::answer::answer(detective, &mut w, &mut r, first));
            assert!(!crate::patrol::answer::answer(detective, &mut w, &mut r, first));
            assert!(crate::patrol::answer::answer(lieutenant, &mut w, &mut r, second));
            let mut attacker = r.load(&w, lieutenant).unwrap();
            let mut order = people::new_order(r.next_order_id);
            order.f_10 = 0x1A;
            attacker.order = Some(order);
            crate::tick::order_business::kill_act(&attacker, &mut w, &mut r, third);
        });
        let observed: Vec<_> = book.drain().map(|e| (e.kind, e.actor.unwrap().id, e.victim.unwrap().id)).collect();
        assert_eq!(
            observed,
            [(Kind::Arrest, detective, first), (Kind::Kidnap, lieutenant, second), (Kind::Death(Cause::Hit), lieutenant, third),]
        );
    }

    fn member(w: &World, gang: u8) -> ObjId {
        let i = w
            .objects
            .iter()
            .position(|o| {
                o.class == Class::Hood
                    && o.data.life_state() == Some(0)
                    && o.data.hood_base().is_some_and(|h| h.flags & 31 == u32::from(gang))
            })
            .expect("live crew member");
        ObjId(i as u32)
    }

    #[test]
    #[ignore = "requires the scenario and tables"]
    fn a_fire_records_one_attack_and_one_delayed_casualty_with_identical_game_state() {
        let mut base = scene();
        let (victim, actor) = (member(&base, 0), member(&base, 1));
        let (bi, k) = base
            .tile_links
            .iter()
            .find_map(|l| {
                let (bi, k) = (l.block as usize, l.tile as usize);
                matches!(building_attack::tile_class(&base, bi, k), building_attack::TileClass::Anchor(3 | 9)).then_some((bi, k))
            })
            .unwrap();
        let (x, y) = building_attack::map_pos(&base, bi, k);
        let pos = &mut base.obj_mut(victim).data.actor_mut().unwrap().base.pos;
        (pos.x, pos.y) = (x, y);
        hood_goals::hood_mut(&mut base.obj_mut(victim).data).unwrap().skills[4] = 0;
        base.tile_people.join(victim, x, y);
        base.tile_links.iter_mut().find(|l| l.block as usize == bi && l.tile as usize == k).unwrap().f_2c = Ref::To(victim);
        let run = |mut w: World| {
            let mut state = TickState::new(&w);
            let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut state;
            let data = people::TickData { map, anims, actions, sin, vehicle_anims };
            let mut r = people::PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
            building_attack::attacked_at(&mut w, &mut r, bi, k, 2, Some(actor));
            assert!(matches!(w.obj(victim).data.life_state(), Some(1 | 4)));
            for _ in 0..500 {
                if w.obj(victim).data.life_state() == Some(2) {
                    break;
                }
                w.game.city.g_16dc = w.game.city.g_16dc.wrapping_add(1);
                people::tick_object(&mut w, victim, &mut r);
            }
            assert_eq!(w.obj(victim).data.life_state(), Some(2));
            let mut encoder = canonical::Encoder::new();
            w.encode(&mut encoder);
            state.encode(&mut encoder);
            encoder.finish()
        };
        let control = run(base.clone());
        let mut book = Recorder::default();
        assert_eq!(control, book.capture(|| run(base)));
        let events = book.drain().collect::<Vec<_>>();
        assert_eq!(events.iter().filter(|e| matches!(e.kind, Kind::Attack(_))).count(), 1);
        assert_eq!(events[0].kind, Kind::Attack(Cause::Fire));
        assert_eq!(events[0].target_gang, Some(0));
        let dead: Vec<_> = events.iter().filter(|e| matches!(e.kind, Kind::Death(_)) && e.victim.as_ref().unwrap().id == victim).collect();
        assert_eq!(dead.len(), 1);
        assert_eq!(dead[0].kind, Kind::Death(Cause::Fire));
        assert!(dead[0].tick > events[0].tick);
        assert_eq!((dead[0].x, dead[0].y), (x, y));
        assert_eq!(dead[0].actor.as_ref().unwrap().id, actor);
    }

    #[test]
    #[ignore = "requires the scenario and tables"]
    fn sidecar_rejects_truncation_and_follows_identities_across_a_change_of_slots() {
        let mut w = scene();
        let (victim, actor) = (member(&w, 0), member(&w, 1));
        let mut book = Recorder::default();
        book.capture(|| wound(&w, victim, Some(actor), Cause::Gunfire));
        assert_eq!(book.drain().count(), 0);
        w.obj_mut(victim).data.actor_mut().unwrap().bits_24b = 1;
        book.pending[0].victim.id = ObjId(u32::MAX);
        book.pending[0].actor.as_mut().unwrap().id = ObjId(u32::MAX);
        let bytes = book.pending_bytes();
        assert!(!book.restore_pending(&w, &bytes[..bytes.len() - 1]));
        assert!(book.pending.is_empty());
        assert!(book.restore_pending(&w, &bytes));
        book.capture(|| {
            wound(&w, victim, None, Cause::Explosion);
            death(&w, victim);
        });
        let hit = book.drain().next().unwrap();
        assert_eq!(hit.kind, Kind::Death(Cause::Gunfire));
        assert_eq!(hit.actor.unwrap().id, actor);
        assert_eq!(hit.victim.unwrap().id, victim);
        w.obj_mut(actor).data.actor_mut().unwrap().face ^= 1;
        assert!(book.restore_pending(&w, &bytes));
        book.capture(|| death(&w, victim));
        assert!(book.drain().next().unwrap().actor.is_none());
        w.obj_mut(victim).data.actor_mut().unwrap().bits_24b = 0;
        assert!(book.restore_pending(&w, &bytes));
        assert!(book.pending.is_empty());
    }
}
