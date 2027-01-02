// SPDX-License-Identifier: GPL-3.0-or-later
//! The police chief and the F.B.I. head die (run 34 N; docs/systems/police_fbi.md "A new chief"): slot `+0x30` (die)
//! of the police / F.B.I. objects' civilian parts (vtables 0x77FC20 / 0x77F298) is not `Person_die` but
//! `PoliceChief_die` 0x578B40 / `FbiHead_die` 0x4F80D0. While the old one is alive (life state 0) a new object takes
//! his place at once: `new` + `Type21_ctor` 0x56BCD0 / `Type22_ctor` 0x4F36C0, game `+0x29C` / `+0x2A0` = it, its
//! init ([`police_chief_init`] 0x56CE80 / [`fbi_head_init`] 0x4F3CE0, all the draws), then the old object's lists
//! move to it in a fixed order, a few fields are copied, the week report gets a kind-10 / kind-11 entry (0x438DA0 /
//! 0x438E80: entry `+8` = the new civilian part, "The new police chief / F.B.I. head, %s, was sworn in ..."), and the
//! old one gets life state 2 and its vt `+8` (Civilian 0x5DC040: retired, life state 3, game list `+0x24`).
//!
//! Lists that stay with the old object: the Garage parts (cars, trucks), the vehicle list and (police) the 24 item
//! lists; the new one starts without them (the ctor's empty lists).

use crate::judge::{court_civilian, Person15Init};
use crate::new_business::face_pick;
use crate::person::{body_reroll, civilian_init, PersonWorld};
use crate::rng::GameRng;
use crate::world::{ChildList, Class, Link, ObjData, ObjId, Ref, World};
use formats::save::objects::person::{Type21, Type22};
use formats::save::objects::vehicle::Garage;
use formats::save::objects::Pos;
use formats::save::report::{Entry, EntryData};
use formats::tables::constants::Constants;

/// What a new chief's init sets: the person (civilian init, flags, face, body, hostility / fear / attitude) and the
/// Garage byte `+4`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChiefInit {
    pub person: Person15Init,
    pub b4: u8,
}

/// `Type21_init` 0x56CE80 (the police chief that `PoliceChief_die` makes; the new city's chief is 0x56D040 instead,
/// `new_city::steps::police_chief_init`). RNG order: `Civilian_init` (type 0x21; its placements and per-gang rolls
/// included), then `+0x0A` = 0x21, `+0x28 &= ~1`, `Name_pick` (sex 0), `Body_reroll` (type 0x21), `+0x0E` / `+0x0F` =
/// 0, the Garage byte `+4` = `(rand() & 0x7F) − 0x80`; the position (no draws: the police HQ Pos game `+0x23F0`,
/// done by the caller); `h0 = POLICE_CHIEF_HOSTILITY_BASE + rand() % RANGE`, `f0 = POLICE_CHIEF_FEAR_BASE + rand() %
/// RANGE`; per gang 0..3 hostility (vt `+0x68`) = `h0 + (rand() & 0x3F) − 0x20` and fear (`Actor_set_gang_attr2`) =
/// `f0 + (rand() & 0x3F) − 0x20`, both clamped to 0..255, attitude = vt `+0x78` 0x5789D0 = `hostility − fear +
/// POLICE_CHIEF_SQUEAL_BASE` as a byte.
pub fn police_chief_init(w: &mut PersonWorld, k: &Constants, rng: &mut GameRng) -> ChiefInit {
    let (civilian, flags, face, body, sprite) = chief_person(w, 0x21, rng);
    let b4 = 0x80 | (rng.next() & 0x7F) as u8;
    let h0 = k.police_chief_hostility_base + rng.below(k.police_chief_hostility_range.max(1));
    let f0 = k.police_chief_fear_base + rng.below(k.police_chief_fear_range.max(1));
    let (mut hostility, mut fear, mut attitude) = ([0u8; 4], [0u8; 4], [0u8; 4]);
    for g in 0..4 {
        hostility[g] = (h0 + (rng.next() & 0x3F) - 0x20).clamp(0, 255) as u8;
        fear[g] = (f0 + (rng.next() & 0x3F) - 0x20).clamp(0, 255) as u8;
        attitude[g] = hostility[g].wrapping_sub(fear[g]).wrapping_add(k.police_chief_squeal_base as u8);
    }
    ChiefInit { person: Person15Init { civilian, flags, face, body, sprite, hostility, fear, attitude }, b4 }
}

/// `Type22_init` 0x4F3CE0 (the F.B.I. head that `FbiHead_die` makes; the new city's head is vt `+0x0C` 0x408A35
/// with its agents, `new_city::steps::fbi_head_init_full`). RNG order: `Civilian_init` (type 0x22), `+0x0A` = 0x22,
/// `+0x28 &= ~1`, `Name_pick`, `Body_reroll`, `+0x0E` / `+0x0F` = 0, the Garage byte `+4` = `rand() % 80 − 0x80`, the
/// position (game `+0x23F6`, the caller), `a = rand() & 0x7F`, `b = rand() & 0x7F`, per gang hostility = `a + 0x60 +
/// (rand() & 0x3F)` and fear = `b − 0x20 + (rand() & 0x3F)` (clamped to 0..255), attitude = `hostility − fear +
/// FBI_HEAD_SQUEAL_BASE` as a byte (vt `+0x78`, as the new city's head).
pub fn fbi_head_init(w: &mut PersonWorld, k: &Constants, rng: &mut GameRng) -> ChiefInit {
    let (civilian, flags, face, body, sprite) = chief_person(w, 0x22, rng);
    let b4 = (rng.next() % 0x50 - 0x80) as u8;
    let a = rng.next() & 0x7F;
    let b = rng.next() & 0x7F;
    let (mut hostility, mut fear, mut attitude) = ([0u8; 4], [0u8; 4], [0u8; 4]);
    for g in 0..4 {
        hostility[g] = (a + 0x60 + (rng.next() & 0x3F)).clamp(0, 255) as u8;
        fear[g] = (b - 0x20 + (rng.next() & 0x3F)).clamp(0, 255) as u8;
        attitude[g] = hostility[g].wrapping_sub(fear[g]).wrapping_add(k.fbi_head_squeal_base as u8);
    }
    ChiefInit { person: Person15Init { civilian, flags, face, body, sprite, hostility, fear, attitude }, b4 }
}

/// The shared head of both inits: `Civilian_init`, the sex bit cleared, `Name_pick` and `Body_reroll`.
fn chief_person(w: &mut PersonWorld, kind_id: u8, rng: &mut GameRng) -> (crate::person::CivilianInit, u8, (u8, u8), u32, i16) {
    let civilian = civilian_init(w, kind_id, rng);
    let flags = civilian.actor.flags & !1;
    let kind = (flags >> 1) & 0xF;
    let face = face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = body_reroll(&w.bodies, &w.sprites, kind, false, kind_id, rng);
    (civilian, flags, face, body, sprite)
}

/// The new object's Civilian part (from the old chief's as the template for the ctor defaults, as the judges are
/// made) at the HQ Pos `rec` (game `+0x23F0` / `+0x23F6`). Run 49 d5 (decompile of `Type21_ctor` 0x56BCD0 /
/// `Type22_ctor` 0x4F36C0): both run `Garage_ctor`, then `Civilian_ctor` 0x5D1D20 on the part `+0x48` (TileSub
/// 0x712580 → Actor 0x5A1580 → Person 0x4A4270 → Civilian, the chain the judges' emulator dump covers; TileSub
/// already clears `+0x0E` / `+0x0F` / `+0x10`, so `Person15_ctor`'s own writes add nothing to the part) and write
/// only past the part (`+0xB8` on); so `judge::court_civilian`'s defaults are the chief's too. vt `+4`
/// sets the position, home `+0x3E` / `+0x3F` = its low bytes; when the HQ tile is of kind 8 its controller (tile vt
/// `+0xAC`) becomes the new chief (done by [`set_hq_controller`]).
fn new_civilian(w: &mut World, old: ObjId, init: &ChiefInit, kind_id: u8, rec: usize) -> Option<(formats::save::objects::person::Civilian, Pos)> {
    let template = w.obj(old).data.civilian()?.clone();
    let hq = w.game.city.recs_23f0.get(rec).cloned().unwrap_or_default();
    let pos = Pos { x: hq.a as i16, y: hq.b as i16, f_4: hq.c, f_5: hq.d };
    let on_map = crate::gang_ai_recruit::saved_tile(w, pos.x.into(), pos.y.into()).is_some();
    let mut serial = w.order_serial; // global 0x79D59C (the new route)
    let c = court_civilian(template, &init.person, kind_id, w.layout, &mut serial, pos.clone(), on_map);
    w.order_serial = serial;
    Some((c, pos))
}

/// Tile vt `+0xAC` (set controller) of the HQ tile when its kind is 8.
fn set_hq_controller(w: &mut World, pos: &Pos, new: ObjId) {
    let (x, y) = (i32::from(pos.x), i32::from(pos.y));
    if crate::gang_ai_recruit::saved_tile(w, x, y).map(|t| t.kind) != Some(8) {
        return;
    }
    let bw = w.game.city.blocks_w as i32;
    let key = (((y / 5) * bw + x / 5) as u32, ((y % 5) * 5 + x % 5) as u8);
    if let Some(t) = w.tile_links.iter_mut().find(|t| (t.block, t.tile) == key) {
        t.f_2c = Ref::To(new);
    }
}

/// The new object with the old one's child-list fields (empty) and no links.
fn add_chief(w: &mut World, old: ObjId, class: Class, data: ObjData) -> ObjId {
    let new = w.add_object(class, data, None);
    let fields: Vec<&'static str> = w.obj(old).children.iter().map(|c| c.field).collect();
    w.obj_mut(new).children = fields.into_iter().map(|field| ChildList { field, ids: Vec::new() }).collect();
    new
}

/// Moves every object of `old`'s child list `field` to the end of `new`'s (the remove + `List_add_unique` pairs of
/// the die functions; the old list ends empty).
fn move_kids(w: &mut World, old: ObjId, new: ObjId, field: &'static str) -> Vec<ObjId> {
    let ids = match w.obj_mut(old).children.iter_mut().find(|c| c.field == field) {
        Some(c) => std::mem::take(&mut c.ids),
        None => return Vec::new(),
    };
    for &k in &ids {
        w.obj_mut(k).owner = Some((new, field));
    }
    let o = w.obj_mut(new);
    match o.children.iter_mut().find(|c| c.field == field) {
        Some(c) => {
            for &k in &ids {
                if !c.ids.contains(&k) {
                    c.ids.push(k);
                }
            }
        }
        None => o.children.push(ChildList { field, ids: ids.clone() }),
    }
    ids
}

/// Moves `old`'s links `field` (an id list, at = [list, element, 0]) to `new`, keeping the order and dropping a
/// target already in the same list (`List_add_unique`).
fn move_links(w: &mut World, old: ObjId, new: ObjId, field: &'static str, keep_old: bool) {
    let links: Vec<Link> = w.obj(old).links.iter().filter(|l| l.field == field).cloned().collect();
    if !keep_old {
        w.obj_mut(old).links.retain(|l| l.field != field);
    }
    let mut out: Vec<Link> = Vec::new();
    for l in links {
        let list = l.at[0];
        if out.iter().any(|o| o.at[0] == list && o.target == l.target) {
            continue;
        }
        let k = out.iter().filter(|o| o.at[0] == list).count() as u32;
        out.push(Link { field, at: [list, k, 0], target: l.target });
    }
    w.obj_mut(new).links.extend(out);
}

/// Sets the plain link `field` of `id` to `target` (added when missing).
fn set_link(w: &mut World, id: ObjId, field: &'static str, target: ObjId) {
    let o = w.obj_mut(id);
    match o.links.iter_mut().find(|l| l.field == field && l.at == [0; 3]) {
        Some(l) => l.target = Ref::To(target),
        None => o.links.push(Link { field, at: [0; 3], target: Ref::To(target) }),
    }
}

/// The week report's kind-10 / kind-11 entry (0x438DA0 / 0x438E80): `+8` = the new chief's civilian part. The chunk-12
/// writer saves the id (`+0x40`) of the object that `+8` names, so the game link `report.+8` is the new chief (measured
/// against the native original, docs/status/chief-prohibition.md: the saved reference is his id, not 0).
fn report_entry(w: &mut World, kind: u32, new: ObjId) {
    w.game.report.entries.push(Entry { kind, v0: 0, data: EntryData::Empty });
    let k = (w.game.report.entries.len() - 1) as u32;
    w.game_links.push(Link { field: "report.+8", at: [k, 0, 0], target: Ref::To(new) });
}

/// The old chief's end: life state 2 (`+0x24 & 0xD7FFFFFF | 0x10000000`), then his vt `+8` (Civilian 0x5DC040,
/// [`crate::actions::retire`]: life state 3, off the map, game list `+0x24`).
fn bury(w: &mut World, old: ObjId) {
    crate::incidents::death(w, old);
    if let Some(a) = w.obj_mut(old).data.actor_mut() {
        a.bits_24b = 2;
    }
    crate::actions::retire(w, old);
}

fn alive(w: &World, id: ObjId) -> bool {
    w.obj(id).data.actor().is_some_and(|a| a.bits_24b == 0)
}

/// `PoliceChief_die` 0x578B40 (police civilian part vt `+0x30`) on the police object `old` (game `+0x29C`). Only
/// while he is alive; returns the new police object (`None`: nothing done, also without the data-file assets).
///
/// Order: the new object and its init ([`police_chief_init`]); game `+0x29C` = it; the lists of the old civilian part
/// move to the new one's: `+0x70` (custody, link `+0x70`), `+0x90` (not in the World), `+0xB0` (crime events),
/// `+0xD0 .. +0x150` (the five detective lists `type12.k`: each detective's `+0x8C` and the `+0x8C` of each of his
/// members `+0x98` = the new police object), `+0x170` (the policemen `type11`, `+0x8C` likewise); the 16 bytes
/// `+0xED8` are copied; the 80 grid lists `+0x190 + 0x20 i` are copied (the old ones are kept); the Pos `+0xEE8` is
/// the old one's; report entry kind 10; the old one buried ([`bury`]).
pub fn police_chief_die(w: &mut World, old: ObjId) -> Option<ObjId> {
    if !alive(w, old) || !matches!(w.obj(old).data, ObjData::T21(_)) {
        return None;
    }
    let (Some(mut kit), Some(assets)) = (w.person_kit(), w.assets.clone()) else { return None };
    let views = assets.views();
    let consts = w.tables.constants.clone();
    let init = police_chief_init(&mut kit.person_world(&views), &consts, &mut w.rng);
    w.store_person_kit(&kit);
    let (civ, hq) = new_civilian(w, old, &init, 0x21, 0)?;
    let ObjData::T21(o) = &w.obj(old).data else { return None };
    let t21 = Type21 {
        garage: Garage { f_4: init.b4, cars: vec![], trucks: vec![] },
        base: civ,
        pos: o.pos.clone(),
        f_ed8: o.f_ed8,
        events: vec![],
        type12: vec![],
        type11: vec![],
        vehicles: vec![],
        items: vec![vec![]; formats::save::objects::person::TYPE21_LISTS],
    };
    let new = add_chief(w, old, Class::T21, ObjData::T21(Box::new(t21)));
    w.lists.t21 = Some(new);
    set_hq_controller(w, &hq, new);
    move_links(w, old, new, "+0x70", false);
    move_kids(w, old, new, "events");
    for field in ["type12.0", "type12.1", "type12.2", "type12.3", "type12.4"] {
        for d in move_kids(w, old, new, field) {
            set_link(w, d, "+0x8C", new);
            for m in w.obj(d).child_list("members").to_vec() {
                set_link(w, m, "+0x8C", new);
            }
        }
    }
    for p in move_kids(w, old, new, "type11") {
        set_link(w, p, "+0x8C", new);
    }
    move_links(w, old, new, "grid", true);
    report_entry(w, 10, new);
    bury(w, old);
    w.reindex();
    Some(new)
}

/// `FbiHead_die` 0x4F80D0 (F.B.I. civilian part vt `+0x30`) on the F.B.I. object `old` (game `+0x2A0`), as
/// [`police_chief_die`]: the new object and its init ([`fbi_head_init`], HQ Pos game `+0x23F6`); game `+0x2A0` = it;
/// the lists move: `+0xB0` (link `+0xB0`), `+0xD0` (not in the World), `+0xF0` (crime events), `+0x70` (the leaders
/// `type14`: each leader's `+0x8C` and his members' `+0x94` `+0x8C` = the new object), `+0x90` (the agents `type13`,
/// `+0x8C`); copied: `+0x166` (dword), the bytes `+0x15E + g` and `+0x162 + g`, and every gang's `+0x7C` (suspicion)
/// = 0; the Pos `+0x158` is the old one's; report entry kind 11; the old one buried. The prosecution records
/// `+0x170` / `+0x16C` / `+0x190` start as the ctor's (zero).
pub fn fbi_head_die(w: &mut World, old: ObjId) -> Option<ObjId> {
    if !alive(w, old) || !matches!(w.obj(old).data, ObjData::T22(_)) {
        return None;
    }
    let (Some(mut kit), Some(assets)) = (w.person_kit(), w.assets.clone()) else { return None };
    let views = assets.views();
    let consts = w.tables.constants.clone();
    let init = fbi_head_init(&mut kit.person_world(&views), &consts, &mut w.rng);
    w.store_person_kit(&kit);
    let (civ, hq) = new_civilian(w, old, &init, 0x22, 1)?;
    let ObjData::T22(o) = &w.obj(old).data else { return None };
    let t22 = Type22 {
        garage: Garage { f_4: init.b4, cars: vec![], trucks: vec![] },
        base: civ,
        pos: o.pos.clone(),
        f_15e: o.f_15e,
        f_162: o.f_162,
        f_166: o.f_166,
        f_190: Default::default(),
        f_170: Default::default(),
        f_16c: 0,
        events: vec![],
        type14: vec![],
        type13: vec![],
        vehicles: vec![],
    };
    let new = add_chief(w, old, Class::T22, ObjData::T22(Box::new(t22)));
    w.lists.t22 = Some(new);
    set_hq_controller(w, &hq, new);
    move_links(w, old, new, "+0xB0", false);
    move_kids(w, old, new, "events");
    for l in move_kids(w, old, new, "type14") {
        set_link(w, l, "+0x8C", new);
        for m in w.obj(l).child_list("members").to_vec() {
            set_link(w, m, "+0x8C", new);
        }
    }
    for a in move_kids(w, old, new, "type13") {
        set_link(w, a, "+0x8C", new);
    }
    for g in 0..w.gang_count() {
        let boss = w.gangs[g].boss;
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            d.base.suspicion = 0;
        }
    }
    report_entry(w, 11, new);
    bury(w, old);
    w.reindex();
    Some(new)
}
