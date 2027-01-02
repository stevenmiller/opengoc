// SPDX-License-Identifier: GPL-3.0-or-later
//! How an arrested person answers on the world (virtual `+0x104(arrester)`; helper "officers2", session 4):
//! `Hood_arrest` 0x6F8F90 (plain hoods: the gangster answers, or the hood is promoted first; the base of every
//! hood class), `Gangster_answer_arrest` 0x4D9FB0 (gangsters 0x1C) / 0x49A530 (lieutenants 0x1F, the same rules
//! without the business and slot `+0x160` parts), `HoodBase_arrest` 0x4616D0 (the gang boss 0x1E and the base of
//! the staff), 0x4C0EC0 / 0x761E00 (accountants / lawyers). docs/systems/patrols.md "Stopping a hood".
//!
//! The arrested people hang on to the arrester's arrest marker `+0x68` and walk to its spots ([`follow_arrester`]).
//! Stubs (counted): the player's message log (0x480E30 / 0x4808C0), speech (slot `+0x88`), sounds, the
//! business a gangster runs (its building's runner slots `+0xA8` / `+0xAC`), slot `+0x160` of gangsters, the cars
//! given up (gangster / lieutenant `+0x154` out of the lieutenant's list `+0x220`, accountant / lawyer `+0xAC`,
//! into the game list `+0x24`), the lieutenant's reschedule flag `+0x17A` (not saved), the attack slot `+0x14C`.

use super::arrest::{self, Answer, AnswerInput};
use super::officer;
use crate::tick::people::{self, Person, PeopleRun};
use crate::world::{Class, Link, ObjData, ObjId, World};

fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn hood_flags_or(w: &mut World, id: ObjId, v: u32) {
    if let Some(h) = people::hood_base_mut(&mut w.obj_mut(id).data) {
        h.flags |= v;
    }
}

/// `+0x150` bits of a gangster / lieutenant (`b_0`, bits 0–4).
fn flags_150_mut(d: &mut ObjData) -> Option<&mut u8> {
    match d {
        ObjData::T1C(t) => Some(&mut t.b_0),
        ObjData::T1F(t) => Some(&mut t.base.b_0),
        _ => None,
    }
}

/// The tile is a block centre (kind 2) whose byte `+0x54` is 10: decided (run 48 b), `+0x54` is the illegal type
/// (`TileKind2_set_type` 0x6EC500, `IllegalBusiness_income` 0x6ED5C0) and type 10 is the gang HQ (new_city/hq.rs);
/// the session-3 code read the building type `+0x18` instead.
pub fn on_type10(w: &World, x: i16, y: i16) -> bool {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    let (x, y) = (i32::from(x), i32::from(y));
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return false;
    }
    let t = c.blocks[((y / 5) * bw + x / 5) as usize].tiles.get(((y % 5) * 5 + x % 5) as usize);
    matches!(t.map(|t| &t.body), Some(formats::save::city::TileBody::Kind2 { k2, .. }) if k2.b_54 == 10)
}

/// The arrester's squad size as `Gangster_answer_arrest` reads it: detective `+0xA4`, FBI leader `+0xA0`,
/// gangster / lieutenant `+0x120` (his hoods). Other classes: `None` (the call returns 0 at once).
pub fn their_count(w: &World, arr: ObjId) -> Option<i32> {
    match class_of(w, arr) {
        0x12 | 0x14 => Some(super::squad::members(w, arr).len() as i32),
        0x1C | 0x1F => Some(w.obj(arr).child_list("hoods").len() as i32),
        _ => None,
    }
}

/// The stock slot of a weapon kind in 0x6F8D70's order (lieutenant `+0x184`, `+0x188`, `+0x18C`, `+0x190`,
/// `+0x194`; gang `+0x32C` … `+0x33C`): kinds 10, 9, 2, 1, 3.
pub fn stock_index(weapon: u8) -> Option<usize> {
    match weapon {
        10 => Some(0),
        9 => Some(1),
        2 => Some(2),
        1 => Some(3),
        3 => Some(4),
        _ => None,
    }
}

/// The stock part of 0x6F8D70: the lieutenant's slot when it is positive, else the gang's when positive.
pub fn drop_stock(k: usize, lt: Option<&mut [u32; 5]>, gang: Option<&mut [u32; 5]>) {
    if let Some(l) = lt {
        if (l[k] as i32) > 0 {
            l[k] -= 1;
            return;
        }
    }
    if let Some(g) = gang {
        if (g[k] as i32) > 0 {
            g[k] -= 1;
        }
    }
}

/// The low two bits of `+0x0C` cleared (signed remainder, as 0x6F8D70).
pub fn clear_low2(v: u16) -> u16 {
    let v = v as i16;
    v.wrapping_sub(v % 4) as u16
}

/// `Hood_drop_weapon_stock` 0x6F8D70 (verified, `tools/patrolcase.py weapondrop`): the hood's weapon `+0xC4`
/// leaves his lieutenant's stock (`+0xC0`) when that is positive, else the gang's (`+0x74`) when positive
/// ([`drop_stock`]); then the weapon and the person's `+0x60` are 0 and the low 2 bits of `+0x0C` are cleared
/// (the closing jump table has only one reachable entry; no draw).
pub fn drop_weapon_stock(w: &mut World, id: ObjId) {
    let Some(wp) = crate::tick::hood_goals::hood(&w.obj(id).data).map(|h| h.weapon) else { return };
    if let Some(k) = stock_index(wp) {
        let lt = officer::link_obj(w, id, "+0xC0");
        let gang = officer::link_obj(w, id, "+0x74");
        let mut ls = lt.and_then(|l| match &w.obj(l).data {
            ObjData::T1F(t) => Some([t.f_184, t.f_188, t.f_18c, t.f_190, t.f_194]),
            _ => None,
        });
        let mut gs = gang.and_then(|g| match &w.obj(g).data {
            ObjData::Gang(d) => Some([d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3]),
            _ => None,
        });
        drop_stock(k, ls.as_mut(), gs.as_mut());
        if let (Some(l), Some(s)) = (lt, ls) {
            if let ObjData::T1F(t) = &mut w.obj_mut(l).data {
                [t.f_184, t.f_188, t.f_18c, t.f_190, t.f_194] = s;
            }
        }
        if let (Some(g), Some(s)) = (gang, gs) {
            if let ObjData::Gang(d) = &mut w.obj_mut(g).data {
                [d.stock_weapon10, d.stock_weapon9, d.stock_weapon2, d.stock_weapon1, d.stock_weapon3] = s;
            }
        }
    }
    let o = w.obj_mut(id);
    if let Some(h) = crate::tick::hood_goals::hood_mut(&mut o.data) {
        h.weapon = 0;
    }
    if let Some(c) = people::civ_mut(&mut o.data) {
        c.f_60 = 0;
        let e = &mut c.base.base.base;
        e.f_0c = clear_low2(e.f_0c);
    }
}

/// The base of `Hood_arrest` 0x6F8F90 (every hood class but the plain hood's own branch): `+0x84 |= 0x80`, the
/// weapon leaves the stocks ([`drop_weapon_stock`]); a member of a lieutenant's group (`+0xC0` and `+0xB8` bit
/// 0) sets the lieutenant's `+0x17A` = 1 (unsaved, [`World::lieutenant_week_flags`]). Returns 1.
fn base_arrest(w: &mut World, _r: &mut PeopleRun, id: ObjId) -> bool {
    hood_flags_or(w, id, 0x80);
    drop_weapon_stock(w, id);
    w.lt_flag_from_hood(id);
    true
}

/// The arrested person walks with the arrester (the shared tail of 0x4D9FB0 0x4DA6B0..0x4DA830 / 0x4616D0; run 28 A,
/// emulator golden `tests/run28_arrest_golden.rs`):
/// 1. his order (made when missing: `Order_ctor`, one order id) becomes type 0, `GoalList_clear`;
/// 2. an old marker `+0x68` loses him (its slot `+4`); a gangster / lieutenant also `+0x150 &= ~0xC`;
/// 3. `+0x68` = the arrester's marker (the arrest has just made it), whose slot `+8` adds him;
/// 4. the next spot of the marker's iterator (`Pos_spiral_spot` 0x60BAB0, [`crate::spot::next_spot`]), a watch goal
///    (0x565790: mode 0, 12000 ticks, the arrester) and in front of it the path from him to the spot (`Path_plan`, run
///    0, look 0);
/// 5. (gangster only, `members` = his squad `+0x114` in list order) each member gets the same marker `+0x68` (no slot
///    `+8`, his old marker is not left), his order type 0 (the original assumes he has one), `GoalList_clear`, the
///    next spot of the same iterator, the watch goal and the path, then his slot `+0x80`;
/// 6. only then his own slot `+0x80`.
fn follow_arrester(q: &mut Person, arr: ObjId, w: &mut World, r: &mut PeopleRun, members: &[ObjId]) {
    if q.order.is_none() {
        q.order = Some(people::new_order(r.next_order_id));
    }
    if let Some(o) = q.order.as_mut() {
        o.f_10 = 0;
    }
    q.goals.clear();
    w.obj_mut(q.id).links.retain(|l| l.field != "route.step");
    if let Some(old) = r.markers.at_68.get(&q.id).copied() {
        r.markers.slot_remove(w, r.stubs, old, q.id);
        if let Some(b) = flags_150_mut(&mut w.obj_mut(q.id).data) {
            *b &= !0xC;
        }
    }
    let Some(k) = r.markers.at_68.get(&arr).copied() else {
        r.markers.at_68.remove(&q.id);
        r.stubs.hit("arrest follow: the arrester has no marker +0x68 (the original calls slot +8 of a null marker)");
        crate::tick::messages::start_goal(q, w, r);
        return;
    };
    r.markers.at_68.insert(q.id, k);
    r.markers.slot_add(w, r.stubs, k, q.id);
    let walk = |p: &mut Person, w: &mut World, r: &mut PeopleRun| {
        let spot = crate::spot::next_spot(&mut r.markers.list[k].spot, r.d.map, &mut w.rng);
        officer::push_watch(p, 0, 12000, arr);
        let from = p.body.pos;
        people::plan_path(r.d.map, &mut w.rng, &mut p.goals, from, spot, 0, 0);
    };
    walk(q, w, r);
    for &m in members {
        let Some(mut mp) = r.load(w, m) else { continue };
        r.markers.at_68.insert(m, k);
        match mp.order.as_mut() {
            Some(o) => o.f_10 = 0,
            None => {
                r.stubs.hit("arrest follow: a squad member without an order (the original writes type 0 to a null order)");
                let mut o = people::new_order(r.next_order_id);
                o.f_10 = 0;
                mp.order = Some(o);
            }
        }
        mp.goals.clear();
        w.obj_mut(m).links.retain(|l| l.field != "route.step");
        walk(&mut mp, w, r);
        crate::tick::messages::start_goal(&mut mp, w, r);
        r.store(w, &mp);
    }
    crate::tick::messages::start_goal(q, w, r);
}

/// `OrderList_clear` 0x569230 on the order queue `+0x88` of a hood-base person (`HoodBase_arrest` 0x46173C, the
/// surrender of `Gangster_answer_arrest` 0x4DA66A / lieutenant 0x49AB52, the pace release 0x4DB15F): the hood-base
/// `routes_88` (run 23; was the 0x1C / 0x1F list `+0x140`).
pub(crate) fn clear_queue(w: &mut World, id: ObjId) {
    crate::tick::order_steps4::clear_queue_88(w, id);
}

/// The flee branch's queues (gangster 0x4DA885..0x4DA8AA, lieutenant `0x4C3D90` at 0x49AD6F): `OrderList_clear`
/// on `+0x88`, then (after the order is deleted) on the 0x1C / 0x1F list `+0x140` (`routes_140`).
fn clear_queues_flee(w: &mut World, id: ObjId) {
    clear_queue(w, id);
    clear_queue_140(w, id);
}

pub(crate) fn clear_queue_140(w: &mut World, id: ObjId) {
    let o = w.obj_mut(id);
    match &mut o.data {
        ObjData::T1C(t) => t.routes.clear(),
        ObjData::T1F(t) => t.base.routes.clear(),
        _ => {}
    }
    o.links.retain(|l| !l.field.starts_with("routes_140."));
}

/// `HoodBase_arrest` 0x4616D0 (gang boss 0x1E; the start of the staff's 0x4C0EC0 / 0x761E00): already arrested →
/// 0. Else `+0xA4` = the arrester, `+0x84 |= 0x80`, the player's log; except for the boss: his order queue is
/// cleared and he follows the arrester ([`follow_arrester`]). Returns 1.
fn hoodbase_arrest(arr: ObjId, w: &mut World, r: &mut PeopleRun, h: ObjId) -> bool {
    let Some(mut q) = r.load(w, h) else { return false };
    if q.body.f_84 & 0x80 != 0 {
        return false;
    }
    if w.surveys.status == Some(crate::block_survey::Status::Pending) && crate::block_survey::available(w,h) {
        w.surveys.status = Some(crate::block_survey::Status::Arrested);
    }
    officer::set_link(w, h, "+0xA4", Some(arr));
    crate::incidents::surrender(w, h, arr);
    q.body.f_84 |= 0x80;
    if q.body.f_84 & 0x1F != 0xF {
        crate::message_log::simple(w, crate::message_log::KIND_ARRESTED, h, q.body.f_84, q.body.pos);
    }
    if q.body.class != 0x1E {
        clear_queue(w, h);
        follow_arrester(&mut q, arr, w, r, &[]);
    }
    r.store(w, &q);
    true
}

/// A plain hood promoted on arrest: the new object (type 0x1C made by `Hood1C_ctor` + 0x4D9C20, or 0x1F by
/// `Hood1F_ctor` + 0x499F80) keeps the hood part, the id and the references; the old one is removed.
fn promote(w: &mut World, r: &mut PeopleRun, h: ObjId, lt: Option<ObjId>) -> Option<ObjId> {
    let links: Vec<Link> = w.obj(h).links.iter().filter(|l| l.field != "+0xBC").cloned().collect();
    let new = match lt {
        Some(l) => {
            // 0x4D9C20: hood part copied (0x6F8A70), type 0x1C, +0xBC = 0, attitudes (slot +0x9C), an empty
            // order (type 0 with target x = -1) dropped; into the lieutenant's gangsters (0x45C970, `type1c`),
            // out of his squad +0x1A0 (`hoods_a`)
            let ObjData::Hood(hood) = &w.obj(h).data else { return None };
            let mut hood = (**hood).clone();
            hood.base.base.base.base.base.kind = 0x1C;
            let empty = hood.base.base.base.route.as_ref().is_some_and(|rt| rt.head.f_10 == 0 && rt.head.pos_14.x == -1);
            if empty {
                hood.base.base.base.route = None;
            }
            let t = formats::save::objects::person::Type1C {
                garage: formats::save::objects::vehicle::Garage { f_4: 0, cars: vec![], trucks: vec![] },
                base: hood,
                f_134: 0,
                f_138: 0,
                f_13c: 0,
                hoods: vec![],
                routes: vec![],
                b_0: 0,
            };
            // 0x6F8A70 -> 0x461300: gang +0x74, old gang +0x78 and +0xC0 copied (+0xBC = 0)
            let links = crate::actions::copied_links(w, h, &["+0x74", "+0x78", "+0xC0"]);
            // Hood_arrest 0x6F8F90: `List_remove` then the old hood's vtable +8: retired, not freed (life state
            // 3, game list +0x24; run 14, was `remove_object`)
            crate::actions::detach(w, h);
            crate::actions::retire(w, h);
            let new = w.add_object(Class::T1C, ObjData::T1C(Box::new(t)), None);
            crate::actions::copy_flags64(w, new);
            w.obj_mut(new).links.extend(links);
            w.reindex();
            crate::actions::refresh_attitudes(w, new);
            crate::actions::attach(w, new, l, "type1c");
            new
        }
        None => {
            // 0x499F80 (`actions::make_lieutenant`), into the gang's `+0x11C` (`t1f_b`; run 31 A disassembly: 0x68BE60
            // = add unique with ECX = gang + 0x11C at 0x6F9239)
            let g = officer::link_obj(w, h, "+0x74")?;
            let new = crate::actions::make_lieutenant(w, h)?;
            crate::actions::attach(w, new, g, "t1f_b");
            new
        }
    };
    let keep: Vec<Link> = links.into_iter().filter(|l| !w.obj(new).links.iter().any(|k| k.field == l.field && k.at == l.at)).collect();
    w.obj_mut(new).links.extend(keep);
    w.sync_tile(new);
    // run 30 M: the copy keeps the marker +0x68 (civilian copy 0x5DC7C0), the old hood's vt +8 leaves it
    r.markers.retired_into(h, new);
    r.stubs.hit("promotion on arrest: the hood's game-list places (0x4F3B70 List_remove) taken by object removal");
    Some(new)
}

/// Virtual `+0x104(arrester)` of the arrested person `h`; returns 1 when he is arrested. The arrester (`arr`) is
/// the officer being ticked (stored) or a gangster.
pub fn answer(arr: ObjId, w: &mut World, r: &mut PeopleRun, h: ObjId) -> bool {
    match class_of(w, h) {
        0x1D => {
            // Hood_arrest 0x6F8F90, the plain hood's branch
            let gangster = officer::link_obj(w, h, "+0xBC");
            let lt = officer::link_obj(w, h, "+0xC0");
            let gang = officer::link_obj(w, h, "+0x74");
            match arrest::hood_arrest(true, gangster.is_some(), lt.is_some(), gang.is_some()) {
                arrest::HoodArrest::ByHisGangster => answer(arr, w, r, gangster.unwrap()),
                arrest::HoodArrest::Nothing => false,
                arrest::HoodArrest::PromotedToGangster => promote(w, r, h, lt).is_some_and(|n| answer(arr, w, r, n)),
                _ => promote(w, r, h, None).is_some_and(|n| answer(arr, w, r, n)),
            }
        }
        0x1C | 0x1F => gangster_answer(arr, w, r, h),
        0x1A | 0x1B => {
            if !hoodbase_arrest(arr, w, r, h) {
                return false;
            }
            // 0x4C0EF2.. / 0x761E32..: the car (+0xAC / +0xEC, the World's `vehicle` child) to game list +0x24
            // (inline List_append_unique), the field = 0
            if let Some(car) = w.obj(h).child_list("vehicle").first().copied() {
                crate::tick::order_steps4::car_to_game_list(w, h, "vehicle", car);
            }
            true
        }
        0x1E => hoodbase_arrest(arr, w, r, h),
        _ => false,
    }
}

/// The business branch of `Gangster_answer_arrest` 0x4D9FB0 (gangsters only): the building at his `+0x3E/+0x3F`
/// (tile slot `+0x20` kind 1..10, `0 < k < 11`) whose controller (slot `+0xA8`) is he gets slot `+0xAC(+0x74)` =
/// `Tile_set_controller` 0x525710 with his gang ([`crate::tile_controller::set_controller_on`], which moves him to
/// the gang's `+0x2D0`). A linked part of a kind-3 / 9 business (vtable 0x781260) forwards all three slots to its
/// anchor `+0x6C` (0x6B79A0, 0x6B7880, 0x6B7890: `MOV ECX,[ECX+0x6C]` + the same slot; run 49 b), so the anchor
/// tile is used ([`crate::tick::building_attack::part_anchor`]).
fn release_business(w: &mut World, r: &mut PeopleRun, h: ObjId) {
    let Some(a) = w.obj(h).data.civilian().map(|c| &c.base.base) else { return };
    let (x, y) = (i16::from(a.f_3e), i16::from(a.f_3f));
    let Some((bi, k)) = crate::tick::building_attack::save_tile(w, x, y) else { return };
    let (bi, k) = {
        let t = &w.game.city.blocks[bi].tiles[k];
        if matches!(t.kind, 3 | 9) && t.a != -1 {
            crate::tick::building_attack::part_anchor(w, bi, k).unwrap_or((bi, k))
        } else {
            (bi, k)
        }
    };
    let kind = w.game.city.blocks[bi].tiles[k].kind as i8;

    if !(1..=10).contains(&kind) {
        return;
    }
    let ctrl = w.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
    if ctrl != Some(h) {
        return;
    }
    let gang = officer::link_obj(w, h, "+0x74");
    crate::tile_controller::set_controller_on(w, Some(r.d.map), bi, k, gang);
}

/// `Gangster_answer_arrest` 0x4D9FB0 / lieutenant 0x49A530 on the world: the value ([`arrest::answer_value`],
/// one draw; armed = slot `+0x148` [`crate::tick::messages::armed`]) and its effects:
/// - fight (< 0x14): the attack slot `+0x14C` on the arrester (a stub), the speech "NoArrest" for the local player; 0;
/// - otherwise a gangster running a business gives it up ([`release_business`]: he goes to the gang's `+0x2D0`;
///   `+0x150` bit 0 cleared);
/// - flee (≤ 0x80): his queue is cleared, the order deleted, a new order type 0xD with the run flag (0x10) to
///   the gang's HQ tile `+0x2D6`, his squad copies it (slot `+0xC8`, a stub), slot `+0x80`, the speech "GotMe" for the local player; 0;
/// - surrender (> 0x80): `+0xA4` = the arrester, the car given up (a stub), he is arrested (the base of
///   `Hood_arrest`: `+0x84 |= 0x80`, weapons), every hood `+0x114` too (`+0x84 |= 0x80`, weapons), his queue is
///   cleared, the order becomes type 0 without goals, and he and his hoods follow the arrester; 1.
fn gangster_answer(arr: ObjId, w: &mut World, r: &mut PeopleRun, h: ObjId) -> bool {
    let Some(their) = their_count(w, arr) else { return false };
    let Some(mut q) = r.load(w, h) else { return false };
    let hoods = w.obj(h).child_list("hoods").to_vec();
    let shooting = q.order.is_some() && q.goals.front().is_some_and(|g| g.kind() == 3);
    let stat_80 = w.obj(h).data.hood_base().map_or(0, |b| b.intelligence);
    let on10 = on_type10(w, q.body.pos.x, q.body.pos.y);
    let i = AnswerInput { their_count: their, own_count: hoods.len() as i32, shooting, stat_80, on_type10_business: on10, can_resist: crate::tick::messages::armed(w, h) };
    let v = arrest::answer_value(&mut w.rng, &i);
    let a = arrest::answer(v);
    if a == Answer::Fight {
        // virtual +0x14C (Gangster_attack) with the arrester as the target
        crate::tick::attack::gangster_attack(&mut q, w, r, Some(arr));
        r.store(w, &q);
        // "NoArrest" for the local player
        let local = crate::tick::sounds::is_local(w, h);
        crate::tick::sounds::human_say1(w, local, h, q.body.pos, crate::tick::sounds::Ph::Fixed(0x40));
        return false;
    }
    if a == Answer::Surrender {
        // Record the arrest site before a business manager is moved back to headquarters.
        crate::incidents::surrender(w, h, arr);
    }
    if q.body.class == 0x1C {
        let b = flags_150_mut(&mut w.obj_mut(h).data).map_or(0, |b| *b);
        if b & 1 != 0 {
            // the tile at his `+0x3E/+0x3F`, slot `+0x20` kind 1..10 and controller slot `+0xA8` = he: slot
            // `+0xAC(+0x74)` = `Tile_set_controller` 0x525710 with his gang, which sends him home to the gang's
            // `+0x2D0` (virtual +4). Written back first: the release moves him in the world.
            r.store(w, &q);
            release_business(w, r, h);
            if let Some(b) = flags_150_mut(&mut w.obj_mut(h).data) {
                *b &= !1;
            }
            if let Some(q2) = r.load(w, h) {
                q = q2;
            }
        }
    }
    if a == Answer::Flee {
        clear_queues_flee(w, h);
        let mut head = people::new_order(r.next_order_id);
        head.f_10 = 0xD;
        let f = people::order_flags(&head) | 0x10;
        people::set_order_flags(&mut head, f);
        let hq = officer::link_obj(w, h, "+0x74").and_then(|g| match &w.obj(g).data {
            ObjData::Gang(d) => Some(d.pos_2d6.clone()),
            _ => None,
        });
        if let Some(p) = hq {
            head.pos_14 = p;
        }
        q.order = Some(head);
        q.goals.clear();
        w.obj_mut(h).links.retain(|l| !l.field.starts_with("route."));
        crate::tick::gangster_orders::copy_order_to_squad(&q, w, r);
        crate::tick::messages::start_goal(&mut q, w, r);
        r.store(w, &q);
        // after slot +0x80: "GotMe" for the local player (0x4DA0xx / 0x49A530)
        let local = crate::tick::sounds::is_local(w, h);
        crate::tick::sounds::human_say1(w, local, h, q.body.pos, crate::tick::sounds::Ph::Fixed(0x30));
        return false;
    }
    // surrender
    if q.body.class == 0x1C {
        // the report writes his current order's `+0x4A` (the buy price, `order_report::set_route_4a`) in the
        // world: written back first and read again, or the store below would overwrite it (run 24 R)
        // run 78 c (decompile 0x4D9FB0, emulator busy week variant 1: the report entry's result 7, the port had 2):
        // the original sets `+0x84 |= 0x80` first, calls slot `+0x160` (the report, whose default result is 7 for a
        // person with that bit, 2 without) and clears the bit again afterwards (`Hood_arrest` sets it later)
        q.body.f_84 |= 0x80;
        r.store(w, &q);
        crate::tick::gangster_die::report_serial_to_tick(w, r.next_order_id, |w| {
            crate::tick::order_report::gangster_report_orders(w, r.stubs, &q)
        });
        if let Some(q2) = r.load(w, h) {
            q = q2;
        }
        q.body.f_84 &= !0x80;
    }
    // the player's log by the arrester's class (0x4DA1C9..0x4DA27C): detective / FBI leader 0x480E30 "arrested",
    // gangster / lieutenant 0x4808C0 "kidnapped"; after each (logged or not) slot +0x88(5, 2, code, 0) =
    // `Person_alarm_area` 0x5DD630 round him (mode 0, posted; street tiles only): code 0x18 for an arrest, 0x19 for
    // a kidnapping (run 29; the old comment called it a speech)
    let logged = q.body.f_84 & 0x1F != 0xF;
    let arr_class = w.obj(arr).data.entity().map_or(0, |e| e.kind);
    let first = match arr_class {
        0x12 | 0x14 => Some(crate::message_log::KIND_ARRESTED),
        0x1C | 0x1F => Some(crate::message_log::KIND_KIDNAPPED),
        _ => None,
    };
    if let (true, Some(k)) = (logged, first) {
        crate::message_log::simple(w, k, h, q.body.f_84, q.body.pos);
    }
    if let Some(k) = first {
        let code = if k == crate::message_log::KIND_ARRESTED { 0x18 } else { 0x19 };
        crate::tick::squad_enter::alarm_area(w, r, h, q.body.pos, 5, 2, code);
    }
    officer::set_link(w, h, "+0xA4", Some(arr));
    // the car +0x154 leaves the lieutenant's vehicles [+0xC0] + 0x220 (inline List_remove; the lieutenant
    // 0x49A75D uses his own +0x220), goes to game list +0x24, +0x154 = 0 (0x4DA27F..0x4DA607)
    if let Some(car) = officer::link_obj(w, h, "+0x154") {
        let lt = if q.body.class == 0x1F { Some(h) } else { officer::link_obj(w, h, "+0xC0") };
        match lt {
            Some(lt) => crate::tick::order_steps4::car_to_game_list(w, lt, "vehicles", car),
            None => {
                // the original reads [0 + 0x220]: a crash
                r.stubs.hit("Gangster_answer_arrest: car +0x154 without a lieutenant +0xC0 (the original crashes)");
                w.list_add_unique(crate::world::GameList::Objects, car);
            }
        }
        officer::set_link(w, h, "+0x154", None);
    }
    r.store(w, &q);
    // the gangster calls `Hood_arrest` 0x6F8F90 (his weapon leaves the stocks); the lieutenant 0x49AB52 only sets
    // `+0x84 |= 0x80` (run 29: no weapon drop, no `+0x17A`, no second log)
    let lieutenant = q.body.class == 0x1F;
    if lieutenant {
        hood_flags_or(w, h, 0x80);
    } else {
        base_arrest(w, r, h);
    }
    for &m in &hoods {
        crate::incidents::surrender(w, m, arr);
        hood_flags_or(w, m, 0x80);
        drop_weapon_stock(w, m);
    }
    // 0x4DA649: "arrested" once more after the squad (kind 6 is not merged by the duplicate filter, so a police
    // arrest leaves two entries and a kidnapping "kidnapped" + "arrested": 0x481E20 filters kinds 0 / 2 / 7 only,
    // `message_log::MessageLogs::add`; code-read, run 49 b4). Gangster only.
    if logged && !lieutenant {
        crate::message_log::simple(w, crate::message_log::KIND_ARRESTED, h, q.body.f_84, q.body.pos);
    }
    let Some(mut q) = r.load(w, h) else { return true };
    clear_queue(w, h);
    follow_arrester(&mut q, arr, w, r, &hoods);
    r.store(w, &q);
    true
}
