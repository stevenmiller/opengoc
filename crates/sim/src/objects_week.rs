// SPDX-License-Identifier: GPL-3.0-or-later
//! `Objects_week` 0x660B70 on a [`World`] (docs/systems/weekly_turn_B.md): the weekly virtual `+0x50` of the
//! residents (game list `+0x04`), the type-0x24 objects (`+0x144`), the type-0x23 objects (`+0x44`) and the
//! hiring pool (`+0x64`); dead ones (life state 2) are taken out of their list instead.
//!
//! The civilian weekly 0x5D1EC0 (also reached by the hoods without a gang and by type 0x24) draws random numbers:
//! the entrance test 0x609CF0 of the person's home and, when it fails, a new home (`Place_random` 0x606FF0(9)).
//! Spec: docs/systems/week_run.md.

use crate::behaviour::{building_enterable, StreetMap, TileView};
use crate::map::Map;
use crate::person::{place_random, Territory, Want};
use crate::world::{GameList, ObjData, ObjId, World};
use formats::save::objects::person::{Actor, Civilian};

/// `StreetMap` of the entrance test on the World's map (the same as in `sim::population_week`).
pub(crate) struct Streets<'a>(pub &'a Map);

impl StreetMap for Streets<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<TileView> {
        let t = self.0.tile(i32::from(x), i32::from(y))?;
        // run 56 a: a linked kind-3 / 9 part answers +0x20 / +0x88 / +0xC8 from its anchor (`Map::virtual_tile`)
        let a = self.0.virtual_tile(i32::from(x), i32::from(y))?;
        Some(TileView {
            kind: a.kind as i8,
            flags: (a.bits38 >> 3) & 0xFFFF_07FF,
            busy: (a.bits38 & 7) as u8,
            building_type: t.building_type as i16,
            main: t.main,
            street_ok: t.flags28 & 1 != 0,
            street_kind: t.street_kind,
        })
    }
    fn door_on_side(&self, building_type: i16, side: u8) -> bool {
        self.0.doors.get(building_type as usize).is_some_and(|d| d[usize::from(side)] != -1)
    }
    fn street_kind_used(&self, kind: u8) -> bool {
        self.0.kind_has_pavement(kind)
    }
}

/// What [`objects_week`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectsWeek {
    /// Dead people taken out of their list.
    pub dead_unlisted: u32,
    /// Civilian weeklies run (0x5D1EC0, directly or through a subclass).
    pub civilian_weeklies: u32,
    /// Of those, people who got a new home (their home failed the entrance test).
    pub rehomed: u32,
    /// Type-0x23 objects removed (home not a kind-3 business 0x8B).
    pub t23_removed: u32,
    /// Objects whose weekly virtual is not implemented (by type).
    pub not_done: Vec<(u8, u32)>,
}

fn civ_mut(d: &mut ObjData) -> Option<&mut Civilian> {
    use ObjData::*;
    Some(match d {
        Civilian(p) => p,
        T18(p) => &mut p.base,
        T24(p) => &mut p.base,
        T23(p) => &mut p.base.base,
        T19(p) => &mut p.base,
        Hood(p) => &mut p.base.base,
        T1A(p) => &mut p.base.base,
        T1B(p) => &mut p.base.base,
        T15(p) => &mut p.base,
        T16(p) => &mut p.base,
        _ => return None,
    })
}

/// `Actor_week` 0x5A40E0: each attitude `+0x20 + g` moves a quarter of the way (C division) towards the
/// person's squeal value (virtual `+0x78`, as a byte), clamped to 0..255. `squeal(g, h, f)` is the class's
/// virtual. It also clears `+0x51`, `+0x48` and bits 5–6 of `+0x28`: the World's links, [`actor_week_links`].
pub fn actor_week(a: &mut Actor, squeal: impl Fn(usize, u8, u8) -> i32) {
    let (h, f) = (a.hostility, a.fear);
    let mut att = a.attitude;
    // the original's four gangs; a Fan game of more gangs the columns its people hold (run 82 y)
    for g in 0..crate::gang_slots::GangBytes::used(&[h, f, att]) {
        let s = squeal(g, h[g], f[g]) & 0xFF;
        let d = (s - i32::from(att[g])) / 4;
        att[g] = (d + i32::from(att[g])).clamp(0, 255) as u8;
    }
    a.attitude = att;
}

/// The rest of `Actor_week` 0x5A40E0 (decompile: `+0x51` = 0, `+0x48` = 0, `+0x28 &= ~0x60`) on the World: the
/// tags (`World::actor_tags`), the pending message's sender `+0x48` (its code `+0x4C` stays) and the seen list
/// `+0x2C` (count 0) go. Every weekly that runs `Civilian_week` 0x5D1EC0 (or 0x5A40E0 itself) calls it. Run 50 c2:
/// a gang's members released by `Gang_end` 0x6E01B0 run the civilian weekly in the for-hire list `+0x124`
/// (`Week_end` step 21) and lose their senders; emulator `r50c_wd_elim.bin` (tests/run50c_withdraw.rs, X probes
/// with the sender of civilian 4867 watched: cleared in its own vt `+0x50`, `Accountant_week` 0x4BEF30).
pub fn actor_week_links(w: &mut World, o: ObjId) {
    w.actor_tags.remove(&o);
    w.wide_bits.seen_tags.remove(&o);
    w.obj_mut(o).links.retain(|l| l.field != "+0x2C" && !(l.field == "+0x48" && l.at == [0; 3]));
}

/// The civilian's squeal virtual `+0x78` (0x5DD730): `hostility − fear − 76`, +20 outside gang g's territory
/// at the person's position.
fn civilian_squeal(t: &dyn Territory, x: i16, y: i16) -> impl Fn(usize, u8, u8) -> i32 + '_ {
    move |g, h, f| i32::from(h) - i32::from(f) - 76 + if t.in_area(g, x, y) { 0 } else { 20 }
}

/// The squeal virtual `+0x78` of the hood classes (VtSlot, run 29): `Hood_squeal` 0x6F9720 (0x1D) with
/// HOOD_SQUEAL_BASE, `HoodBase_squeal` 0x462A80 (0x1A / 0x1B) with ILLEGALPERSON_SQUEAL_BASE: `hostility − fear +
/// base`, +20 outside gang g's territory at the person's position (the civilian's 0x5DD730 adds −76 instead); the
/// gangster 0x1C (0x4DB6A0) and the lieutenant 0x1F (0x49B4A0) have the same formula with the literal bases 50 / 10
/// (run 30 B, EmuWeek golden `run30_weekly::squeal_golden`); the religious leader 0x18 (`Person18_squeal` 0x468E30,
/// vtable 0x77E5B8 `+0x78`) with RELIGIOUS_LEADER_SQUEAL_BASE (run 35 M4: field compare of the emulated `Week_end`,
/// the four leaders of the three shipped saves; before, the civilian's -76 was used). The value is returned as a
/// byte (it wraps). `None` for the other classes.
pub fn hood_squeal_base(w: &World, class: u8) -> Option<i32> {
    match class {
        0x1D => Some(w.tables.constants.hood_squeal_base),
        0x1A | 0x1B => Some(w.tables.constants.illegalperson_squeal_base),
        0x1C => Some(50),
        0x1F => Some(10),
        0x18 => Some(w.tables.constants.religious_leader_squeal_base),
        _ => None,
    }
}

/// [`hood_squeal_base`]'s formula as the squeal closure of [`actor_week`].
pub fn hood_squeal(t: &dyn Territory, base: i32, x: i16, y: i16) -> impl Fn(usize, u8, u8) -> i32 + '_ {
    move |g, h, f| i32::from(h) - i32::from(f) + base + if t.in_area(g, x, y) { 0 } else { 20 }
}

/// `Civilian_week` 0x5D1EC0: [`actor_week`]; the route is reset (0x5631B0) and `+0x68` = 0 (not in the World);
/// position = home (`+0x3E`, `+0x3F`, sub-tile 0x30, 0x30); if the home fails the entrance test 0x609CF0
/// (`rand() % 4` for a usable building) a new home is drawn with `Place_random(9)` 0x606FF0 and stored; the
/// person moves there (virtual `+4`: `+0x6C` = 0x29 on a building, the street kind on a street, 0x36 off the
/// map); life state 0; `+0x11` = 2, `+0x59` = 0x48A750(`+0x58`, 2) (not here: [`week_anim`], needs the tables),
/// `+0x0E`, `+0x0F`, `+0x10` = 0. Returns whether the person got a new home.
pub fn civilian_week(c: &mut Civilian, map: &Map, territory: &dyn Territory, rng: &mut crate::rng::GameRng) -> bool {
    let (x, y) = (c.base.base.base.pos.x, c.base.base.base.pos.y);
    civilian_week_with(c, map, rng, civilian_squeal(territory, x, y))
}

/// [`civilian_week`] with another class's squeal virtual `+0x78` (e.g. policemen and detectives,
/// `sim::police_week`).
pub fn civilian_week_with(c: &mut Civilian, map: &Map, rng: &mut crate::rng::GameRng, squeal: impl Fn(usize, u8, u8) -> i32) -> bool {
    // `+0x68` = 0; the current route `+0x54`: `GoalList_clear` 0x5631B0, and a civilian (type 0x10) sets its flags
    // `+0x0C` to (flags & 0xFFFF8FFF) | 0xC00 (bits 10-14 = 3) (decomp 0x5D1EC0, every class that calls it; run 35 K:
    // the police / FBI weeklies, emulator dump; run 35 K3: moved here for every class). Run 35 K4: the flag word
    // `+0x64` loses its bits 17 and 18 (`v & 0xFFFDFFFF`, then `v & 0xFFF9FFFF`: the second store wins; saved bytes
    // 8 and 9 of `bits_64`, tick::people FLAGS64); emulator tests/run35_civbits.rs.
    c.bits_64[8] = 0;
    c.bits_64[9] = 0;
    let civ = c.base.base.base.kind == 0x10;
    if let Some(r) = c.base.route.as_mut() {
        r.steps.clear();
        if civ {
            r.head.bits_0c[1] = (r.head.bits_0c[1] & !0x7C) | 0x0C;
        }
    }
    let a = &mut c.base.base;
    actor_week(a, squeal);
    // vt +4 `Civilian_set_pos` 0x5D1E50 does nothing in life state 3 (tested before the state is cleared below)
    let set_pos = a.bits_24b != 3;
    let (mut hx, mut hy) = (i16::from(a.f_3e), i16::from(a.f_3f));
    let mut moved = false;
    if !building_enterable(rng, &Streets(map), hx, hy) {
        if let Some((nx, ny)) = place_random(map, Want::Kind(9), rng) {
            (hx, hy) = (nx, ny);
        }
        a.f_3e = crate::map_size::coord_of(hx);
        a.f_3f = crate::map_size::coord_of(hy);
        (hx, hy) = (i16::from(a.f_3e), i16::from(a.f_3f));
        moved = true;
    }
    if set_pos {
        // off the map only `+0x6C` = 0x36 (the position stays)
        if map.tile(i32::from(hx), i32::from(hy)).is_some() {
            a.base.pos.x = hx;
            a.base.pos.y = hy;
            a.base.pos.f_4 = 0x30;
            a.base.pos.f_5 = 0x30;
        }
        c.street_kind = street_kind(map, hx, hy);
    }
    let a = &mut c.base.base;
    a.bits_24b = 0;
    a.base.f_0e = 0;
    a.base.f_0f = 0;
    a.base.f_10 = 0;
    moved
}

/// The tile part of the weekly move (vt `+4` `Civilian_set_pos` 0x5D1E50 → `Entity_set_pos` 0x7125C0) of
/// `Civilian_week` 0x5D1EC0 and the judge / attorney weeklies: unless the person was in life state 3 (`life` = his
/// state before the weekly) or stands off the map, he leaves his tile's list and joins it again **at the head**
/// ([`World::place_on_map`]), so after `Objects_week` the people of a tile are in reverse weekly order (run 30 C,
/// emulator `tests/run30_tile_lists.rs`).
pub fn week_relink(w: &mut World, o: ObjId, life: u8) {
    let on_map = w.obj(o).data.entity().is_some_and(|e| w.tile_exists(e.pos.x, e.pos.y));
    if life != 3 && on_map {
        w.place_on_map(o);
    }
}

/// The end of `Civilian_week` 0x5D1EC0 and of the judge / attorney weeklies: `+0x11` = 2, anim `+0x59` =
/// `Sprite_anim_index` 0x48A750(`+0x58`, 2) (decompiler, helper run10_ai). The policemen's / FBI weeklies in
/// `sim::police_week` call it after [`civilian_week_with`] (helper run10_week2).
pub fn week_anim(c: &mut Civilian, actions: &formats::tables::combat::Actions) {
    c.base.anim = crate::tick::people::anim_index(actions, c.base.f_58, 2);
    c.base.base.base.f_11 = 2;
}

/// `+0x6C` after the move virtual `+4`: the street kind on a street tile, 0x29 on a building, 0x36 off the map.
fn street_kind(map: &Map, x: i16, y: i16) -> u8 {
    match map.tile(i32::from(x), i32::from(y)) {
        Some(t) if t.kind == 0 => t.street_kind,
        Some(_) => 0x29,
        None => 0x36,
    }
}

fn life(w: &World, o: ObjId) -> u8 {
    w.obj(o).data.actor().map_or(0, |a| a.bits_24b)
}

fn kind(w: &World, o: ObjId) -> u8 {
    w.obj(o).data.actor().map_or(0, |a| a.base.kind)
}

/// `Objects_week` 0x660B70. Needs the door bytes of the data files for the entrance test (`World::assets`);
/// without them the result is out of step with the original (`None`).
pub fn objects_week(w: &mut World) -> Option<ObjectsWeek> {
    w.assets.as_ref()?;
    let map = w.place_map_shared();
    let grids = w.person_kit()?.territory;
    let mut rep = ObjectsWeek::default();
    let mut not_done = std::collections::BTreeMap::new();
    for (list, l) in [(GameList::Residents, 0), (GameList::T24, 1), (GameList::T23, 2), (GameList::Hoods, 3)] {
        for o in w.list(list).to_vec() {
            let t = kind(w, o);
            if l != 2 && life(w, o) == 2 {
                w.list_remove(list, o);
                rep.dead_unlisted += 1;
                continue;
            }
            match t {
                0x23 => {
                    if !t23_week(w, o, &map, &mut rep) {
                        *not_done.entry(t).or_insert(0) += 1;
                    }
                    // Objects_week: kept only while its home tile is a kind-3 business of type 0x8B.
                    let a = w.obj(o).data.actor().unwrap();
                    let (hx, hy) = (i32::from(a.f_3e), i32::from(a.f_3f));
                    let church = tile_business(w, hx, hy) == Some(0x8B);
                    // Otherwise (0x660B70, decomp/all/0x00660000.c l.262-295): out of the list (0x670790), each
                    // follower `+0x7C` out (0x6702B0) and vt +8, then the leader's vt +8; both slots are 0x702F60
                    // (`+0x70` = 0, Civilian 0x5DC040): retired, not freed (run 15, was `remove_object`).
                    if !church {
                        w.list_remove(GameList::T23, o);
                        for m in w.obj(o).child_list("members").to_vec() {
                            crate::actions::clear_links(w, m, &["+0x70"]);
                            crate::actions::retire(w, m);
                        }
                        crate::actions::clear_links(w, o, &["+0x70"]);
                        crate::actions::retire(w, o);
                        rep.t23_removed += 1;
                    }
                }
                _ => {
                    if !weekly_virtual(w, o, &map, &grids, &mut rep) {
                        *not_done.entry(t).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    rep.not_done = not_done.into_iter().collect();
    Some(rep)
}

/// The weekly virtual `+0x50` of one person (the classes the game lists hold). Returns false when the class's
/// weekly is not implemented. Hoods are taken as having no gang (`+0x74 == 0`: true for the game lists `+0x64`,
/// `+0x124`).
pub fn weekly_virtual(w: &mut World, o: ObjId, map: &Map, grids: &crate::world::GangGrids, rep: &mut ObjectsWeek) -> bool {
    let t = kind(w, o);
    match t {
        // Actor 0x5A40E0: the attitude drift towards hostility + OWNER_SQUEAL_BASE − fear (+20 outside), 0x5A4520.
        0x0F => {
            let base = w.tables.constants.owner_squeal_base;
            if let ObjData::Actor(a) = &mut w.obj_mut(o).data {
                let (x, y) = (a.base.pos.x, a.base.pos.y);
                actor_week(a, |g, h, f| i32::from(h) - i32::from(f) + base + if grids.in_area(g, x, y) { 0 } else { 20 });
            }
            actor_week_links(w, o);
            true
        }
        // Civilian 0x5D1EC0; type 0x18: 0x4692D0 = the civilian weekly, then for the building anchors within ±50
        // tiles of +0x70 owned by an Actor 0x0F: the owner's hostility += (the person's − the owner's) / 10
        // ([`owner_hostility_drift`]; run 34 E: the two reads are on different objects, not "always 0").
        // Hoods 0x1D (0x6F9950), 0x1A (0x4BEF30), 0x1B (0x75C870): HoodBase 0x460300 → (no gang) the civilian weekly.
        // `Accountant_week` 0x4BEF30 then only empties his order lists (`+0x74` test); `Lawyer_week` 0x75C870 has no
        // gang test: it frees its `+0xF0` list (the saved `items`, vtable 0x7826E8 as the loader 0x75CB60), zeroes
        // `+0xF0..+0xFC` and `+0x120`, then reports / clears his orders (none in the pool) (run 49 d2). His car `+0xEC`
        // would get vt `+0x3C`(gang `+0x2D0`), a read at 0x2D0 without a gang: not done. Not reached: none of the
        // 11 281 lawyers without a gang in 517 saves has a car (run 49 d6 probe).
        0x10 | 0x18 | 0x1A | 0x1B | 0x1D => {
            let hood = matches!(t, 0x1A | 0x1B | 0x1D);
            let life0 = life(w, o);
            if hood {
                hood_week_before(w, o);
            }
            let mut rng = w.rng;
            let actions = w.tables.actions.clone();
            let base = hood_squeal_base(w, t);
            if let Some(c) = civ_mut(&mut w.obj_mut(o).data) {
                rep.civilian_weeklies += 1;
                let (x, y) = (c.base.base.base.pos.x, c.base.base.base.pos.y);
                rep.rehomed += match base {
                    // run 29: the hood classes' own squeal virtual +0x78 (VtSlot)
                    Some(b) => civilian_week_with(c, map, &mut rng, hood_squeal(grids, b, x, y)),
                    None => civilian_week(c, map, grids, &mut rng),
                } as u32;
                week_anim(c, &actions);
            }
            w.rng = rng;
            // the goals were cleared (0x5631B0), so their links go
            w.obj_mut(o).links.retain(|l| l.field != "route.step");
            actor_week_links(w, o);
            week_relink(w, o, life0);
            if t == 0x18 {
                if let ObjData::T18(p) = &w.obj(o).data {
                    let (x, y) = (p.pos_70.x, p.pos_70.y);
                    owner_hostility_drift(w, map, o, x, y);
                }
            }
            if hood {
                hood_week_after(w, o);
            }
            if t == 0x1A {
                crate::gang_week_update::accountant_week_end(w, o);
            }
            if t == 0x1B {
                let ob = w.obj_mut(o);
                if let ObjData::T1B(p) = &mut ob.data {
                    p.items.clear();
                    p.f_120 = 0;
                    // `Lawyer_week` also clears the finished-order list at +0x110.
                    p.routes.clear();
                }
                ob.links.retain(|l| l.field != "items" && !l.field.starts_with("routes_110."));
            }
            true
        }
        // Judge 0x487310 / attorney 0x4FC010: back to their position (virtual +4 = `Civilian_set_pos` 0x5D1E50 of
        // their own position: vtables 0x77E6F8 / 0x77F400, run 50 d2; in life state 3 it does nothing, else `+0x6C`
        // from the tile and the tile-list relink of `Entity_set_pos` 0x7125C0, [`week_relink`]), life state 0,
        // +0x11 = 2, anim +0x59 = Sprite_anim_index(+0x58, 2), +0x0E, +0x10 = 0 (+0x0F is not written by
        // either); their four case counters are cleared when no
        // event names them (judge: the police events `+0xF8` 0x579610, then the FBI's `+0x138` 0x4F87C0, by the
        // event's `+0x30`; attorney: 0x5796C0 / 0x4F8870 by `+0x34`; decompile of 0x487310 / 0x4FC010, run 49 d7).
        // No random numbers.
        0x15 | 0x16 => {
            let actions = w.tables.actions.clone();
            let life0 = life(w, o);
            if let Some(c) = civ_mut(&mut w.obj_mut(o).data) {
                let (x, y) = (c.base.base.base.pos.x, c.base.base.base.pos.y);
                if life0 != 3 {
                    c.street_kind = street_kind(map, x, y);
                }
                week_anim(c, &actions);
                let a = &mut c.base.base;
                a.bits_24b = 0;
                a.base.f_0e = 0;
                a.base.f_10 = 0;
            }
            let field = if t == 0x15 { "+0x30" } else { "+0x34" };
            let named = |w: &World, owner: Option<ObjId>| {
                owner.is_some_and(|ow| {
                    w.obj(ow).child_list("events").iter().any(|&e| {
                        !w.is_removed(e) && crate::court_week::linked(w, e, field).first() == Some(&o)
                    })
                })
            };
            if !named(w, w.lists.t21) && !named(w, w.lists.t22) {
                match &mut w.obj_mut(o).data {
                    ObjData::T15(j) => j.f_70 = Default::default(),
                    ObjData::T16(j) => j.f_74 = Default::default(),
                    _ => {}
                }
            }
            week_relink(w, o, life0);
            true
        }
        // Type24_week 0x631130: +0x98 = +0x9A = 0, 0x631190 (one draw), then the civilian weekly.
        0x24 => {
            let life0 = life(w, o);
            // Person24_pick_waypoints 0x631190 (`informer::pick_waypoints`, EmuCall golden there): the HQ doors of
            // the living gangs into +0x76 + 6·k in the order of permutation `T24_ORDER[r % 24]`.
            let doors = crate::informer::hq_doors(w);
            let [a, b, c, d] = crate::informer::pick_waypoints(doors, &mut w.rng);
            if let ObjData::T24(p) = &mut w.obj_mut(o).data {
                p.f_98 = 0;
                p.f_9a = formats::save::objects::SaveOnly(p.f_9a.0.map(|_| 0));
                (p.pos_a, p.pos_b, p.pos_c, p.pos_d) = (a, b, c, d);
            }
            let mut rng = w.rng;
            let actions = w.tables.actions.clone();
            if let Some(c) = civ_mut(&mut w.obj_mut(o).data) {
                rep.civilian_weeklies += 1;
                rep.rehomed += civilian_week(c, map, grids, &mut rng) as u32;
                week_anim(c, &actions);
            }
            w.rng = rng;
            // the goals were cleared (0x5631B0), so their links go
            w.obj_mut(o).links.retain(|l| l.field != "route.step");
            actor_week_links(w, o);
            week_relink(w, o, life0);
            true
        }
        _ => false,
    }
}

/// `Week_end` step 21 (code 0x65FA00): the weekly virtual `+0x50` of every object of the given game lists, in list
/// order (no dead check here). `None` without the data-file tables.
pub fn lists_weekly(w: &mut World, lists: &[GameList]) -> Option<ObjectsWeek> {
    w.assets.as_ref()?;
    let map = w.place_map_shared();
    let grids = w.person_kit()?.territory;
    let mut rep = ObjectsWeek::default();
    let mut not_done = std::collections::BTreeMap::new();
    for &l in lists {
        for o in w.list(l).to_vec() {
            if !weekly_virtual(w, o, &map, &grids, &mut rep) {
                *not_done.entry(kind(w, o)).or_insert(0) += 1;
            }
        }
    }
    rep.not_done = not_done.into_iter().collect();
    Some(rep)
}

fn hood_base_mut(d: &mut ObjData) -> Option<&mut formats::save::objects::person::HoodBase> {
    match d {
        ObjData::T1A(p) => Some(&mut p.base),
        ObjData::T1B(p) => Some(&mut p.base),
        ObjData::Hood(p) => Some(&mut p.base),
        _ => None,
    }
}


fn hood_mut(d: &mut ObjData) -> Option<&mut formats::save::objects::person::Hood> {
    match d {
        ObjData::Hood(h) => Some(h),
        _ => None,
    }
}

/// The weekly virtual `+0x50` of a hood class (0x1A / 0x1B / 0x1D) without a gang (`+0x74` NULL) outside the game
/// lists: the candidates `+0x27C` of a gang (`Gang_week_update` 0x6CFB30, run 29: the emulator draws their civilian
/// weeklies, 48 draws for gang 2 of Week 25.011): [`hood_week_before`], `Civilian_week` 0x5D1EC0 ([`civilian_week`]
/// with the territory of the moment, then [`week_anim`]), [`hood_week_after`]. Returns whether he got a new home.
pub fn hood_week_no_gang(w: &mut World, o: ObjId, map: &Map, territory: &dyn Territory) -> bool {
    let life0 = life(w, o);
    hood_week_before(w, o);
    let mut rng = w.rng;
    let actions = w.tables.actions.clone();
    let base = hood_squeal_base(w, kind(w, o));
    let mut moved = false;
    if let Some(c) = civ_mut(&mut w.obj_mut(o).data) {
        let (x, y) = (c.base.base.base.pos.x, c.base.base.base.pos.y);
        moved = match base {
            Some(b) => civilian_week_with(c, map, &mut rng, hood_squeal(territory, b, x, y)),
            None => civilian_week(c, map, territory, &mut rng),
        };
        week_anim(c, &actions);
    }
    w.rng = rng;
    actor_week_links(w, o);
    // the move of 0x5D1EC0 is virtual +4 (`Entity_set_pos` 0x7125C0): off the old tile, at the head of the new one
    week_relink(w, o, life0);
    hood_week_after(w, o);
    crate::gang_week_update::accountant_week_end(w, o);
    moved
}

/// `Hood_week` 0x6F9950 for a hood without a gang (`+0x74 == 0`: the hiring pool): `HoodBase_week` 0x460300
/// first clears `+0x5C..+0x5F`, bits 0x20, 0x40000, 0x800000 of `+0x84`, `+0xA4`, deletes the current route and
/// the route list, ages `+0xA0` ([`crate::hoods::age_a0`]), then (no gang)
/// runs the civilian weekly; see [`hood_week_after`].
fn hood_week_before(w: &mut World, o: ObjId) {
    // 0x460300 step 1 also clears `+0x28` bits 5-6, the seen-list count: the list is empty from here on (its
    // `+0x2C` entries stay stale in the original but nothing reads them with a count of 0). The port keeps the
    // list as links, so they are dropped (the saved count and ids come from them): without this a hood retired
    // later in the same week still told every seen target "gang g lost me" (the ticked loop, week 2 end: one
    // gangster's list held one id, the original's none, and one gang's `+0x520` was 4 lower).
    let obj = w.obj_mut(o);
    crate::patrol::officer::week_clears_seen_links(&mut obj.links);
    obj.links.retain(|l| l.field != "+0xA4");
    if let Some(hb) = hood_base_mut(&mut obj.data) {
        hb.base.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
        hb.flags &= !(0x20 | 0x4_0000 | 0x80_0000);
        hb.bits_a0 = crate::hoods::age_a0(hb.bits_a0);
        hb.routes.clear();
        hb.base.base.route = None;
    }
    // the deleted orders take their targets and steps with them (as `takings::clear_orders`): a kept current-order
    // target was later read as the target of a newly started order (private issue #1, seed 393: a lawyer's target
    // kept from this weekly at the week-21 close replaced the target of his queued bribe of a detective in week 25)
    obj.links.retain(|l| !l.field.starts_with("route.") && !l.field.starts_with("routes_88."));
}

/// After the civilian weekly: `+0x9D` += 1 unless 0xFF; suspicion `+0x7C` −= `+0x7C / 10` (C division, not below
/// 0); bit 0x100000 of `+0x84` cleared; then (0x6F9950) weapon `+0xC4` = 0 and bit 0 of `+0xB8` cleared.
fn hood_week_after(w: &mut World, o: ObjId) {
    if let Some(hb) = hood_base_mut(&mut w.obj_mut(o).data) {
        if hb.f_9d != 0xFF {
            hb.f_9d += 1;
        }
        let s = hb.suspicion as i16;
        let s = s.wrapping_add(s / -10);
        hb.suspicion = s.max(0) as u16;
        hb.flags &= !0x10_0000;
    }
    if let Some(h) = hood_mut(&mut w.obj_mut(o).data) {
        h.weapon = 0;
        h.bits_b8 &= !1;
    }
}

/// The slot order table of 0x631190 (`rand() & 0x1F` picks a row; rows 24..31 repeat rows 0..7).
pub const T24_ORDER: [[u8; 4]; 24] = [
    [0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 1, 3], [0, 2, 3, 1], [0, 3, 1, 2], [0, 3, 2, 1],
    [1, 0, 2, 3], [1, 0, 3, 2], [1, 2, 0, 3], [1, 2, 3, 0], [1, 3, 0, 2], [1, 3, 2, 0],
    [2, 0, 1, 3], [2, 0, 3, 1], [2, 1, 0, 3], [2, 1, 3, 0], [2, 3, 0, 1], [2, 3, 1, 0],
    [3, 0, 1, 2], [3, 0, 2, 1], [3, 1, 0, 2], [3, 1, 2, 0], [3, 2, 0, 1], [3, 2, 1, 0],
];

/// Business type of the kind-3 tile at (x, y) (`Map_tile_at` 0x664D50, virtual `+0x20` == 3, virtual `+0x12C` =
/// `+0x44`; 0x660B70). A linked kind-3 / 9 part forwards both to its anchor `+0x6C` (class 0x781260: `+0x20`
/// 0x6B79A0, `+0x12C` 0x6B7600 `mov ecx,[ecx+0x6C]; jmp [eax+0x12C]`), so the anchor's kind and byte are read
/// ([`crate::gang_intel::slot_anchor`]); the part's own `+0x44` is `TileKind3_ctor`'s 0x80.
fn tile_business(w: &World, x: i32, y: i32) -> Option<u8> {
    let (x, y) = crate::gang_intel::slot_anchor(w, x, y);
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    let b = &c.blocks[((y / 5) * bw + x / 5) as usize];
    let t = b.tiles.get(((y % 5) * 5 + x % 5) as usize)?;
    match &t.body {
        formats::save::city::TileBody::Kind3 { k3, .. } if t.kind == 3 => Some(k3.b_44),
        _ => None,
    }
}

/// The hostility loop of `Type18_week` 0x4692D0 and `Type23_week` 0x6F0320 (run 34 E; the earlier reading "both
/// `Actor_hostility` calls take the same byte" was wrong: the first is on the person, the second on the owner): for
/// every tile within ±50 of (cx, cy) (x outer, y inner) whose kind (virtual `+0x20`) is 1..=10 and that is its own
/// `Tile_anchor`, with an owner (virtual `+0xA8` = `+0x2C`) of type 0x0F, for each gang 0..3 the owner's
/// virtual `+0x6C` (`Actor_hostility_add` 0x5A2B10) adds `(person − owner) / 10` (C division) to its hostility byte.
/// The block hostility overlay 0x5A2B10 also refreshes is not kept by the World. No random numbers.
fn owner_hostility_drift(w: &mut World, map: &Map, person: ObjId, cx: i16, cy: i16) {
    let Some(h) = w.obj(person).data.actor().map(|a| a.hostility) else { return };
    let nb = w.gang_bytes();
    let bw = w.game.city.blocks_w as i32;
    let links: std::collections::HashMap<(u32, u8), crate::world::Ref> = w.tile_links.iter().map(|l| ((l.block, l.tile), l.f_2c)).collect();
    for x in i32::from(cx) - 50..=i32::from(cx) + 50 {
        for y in i32::from(cy) - 50..=i32::from(cy) + 50 {
            let Some(t) = map.tile(x, y) else { continue };
            if !(1..=10).contains(&t.kind) || crate::tick::crime_commit::tile_anchor(map, x as i16, y as i16) != (x as i16, y as i16) {
                continue;
            }
            let key = (((y / 5) * bw + x / 5) as u32, ((y % 5) * 5 + x % 5) as u8);
            let Some(crate::world::Ref::To(owner)) = links.get(&key).copied() else { continue };
            if kind(w, owner) != 0x0F {
                continue;
            }
            for g in 0..nb as u8 {
                let oh = crate::tick::plan_finish::hostility(&w.obj(owner).data, g);
                let d = (i32::from(h[usize::from(g)]) - i32::from(oh)) / 10;
                crate::tick::plan_finish::hostility_add(&mut w.obj_mut(owner).data, g, d as i16);
            }
        }
    }
}

/// `Type23_week` 0x6F0320 (no random numbers when the leader lives and has his 8 followers, as in every save):
/// 0x702E70 on itself (life state 0, `+0x11` = 2, `+0x0E..+0x10` = 0, a new empty route); followers (list
/// `+0x7C`): dead ones deleted, the others 0x702E70 and moved to the leader's position `+0xCC`; the hostility
/// loop over the owners within ±50 tiles ([`owner_hostility_drift`], as in type 0x18); the leader moves to `+0xCC`; then new
/// followers until there are 8 (0x702640 + `Person19_init` 0x702710, draws: [`crate::regroup::fill_members`]).
/// The opening reset (0x702E70) clears the leader's life state before the later succession check.
/// Dead followers are still tested before their own resets.
fn t23_week(w: &mut World, o: ObjId, map: &Map, _rep: &mut ObjectsWeek) -> bool {
    let members = w.obj(o).child_list("members").to_vec();
    let dead = |w: &World, m: ObjId| w.obj(m).data.actor().is_some_and(|a| a.bits_24b == 2);
    let alive: Vec<ObjId> = members.iter().copied().filter(|&m| !dead(w, m)).collect();
    if alive.len() < 8 && w.assets.is_none() {
        return false;
    }
    // dead followers: 0x6702B0 (out of the members list) and virtual +8: for the 0x19 follower (vtable 0x781E58)
    // slot +8 is 0x702F60: `+0x70` = 0, then Civilian 0x5DC040 -> Actor 0x5A3830 -> Entity 0x7127B0, i.e. retired
    // (life state 3, game list +0x24, not freed; run 14, was `remove_object`). Run 49 d5 (decompile of the four):
    // no rand() call in them; besides the tile / list work they call only the `+0x68` object's vt +4 (Civilian
    // ctor: 0) and the route's deleting dtor `+0x54`. The `+0x68` object is the person's map marker (game list
    // `+0x2A8`, `tick::arrest_marker`): its vt +4 0x5219D0 only takes him off the marker's people list (no draws);
    // the port does that for every retired person in `Markers::week_before` / `week_after` (run 49 d6).
    // 0x6F0347..0x6F03A3 empties the group's pending scene list. The police and FBI still own the cases.
    crate::actions::clear_links(w, o, &["+0x9C"]);
    for &m in &members {
        if dead(w, m) {
            crate::actions::clear_links(w, m, &["+0x70"]);
            crate::actions::retire(w, m);
        }
    }
    let ObjData::T23(p) = &w.obj(o).data else { return false };
    let target = p.pos.clone();
    // run 51 m (emulator sds52, a played week's church group walked the streets): 0x702E70 also sets `+0x11` = 2 and
    // the animation `+0x59` = `Sprite_anim_index(+0x58, 2)`; the move (vt +4 = `Civilian_set_pos` 0x5D1E50) sets
    // the street kind `+0x6C` of the target tile (a street's `+0x29`, else 0x29; 0x36 off the map)
    let actions = w.tables.actions.clone();
    let kind = match crate::gang_ai_recruit::saved_tile(w, target.x.into(), target.y.into()) {
        Some(t) => {
            let m = crate::map::Tile::from_saved(t);
            if m.kind == 0 { m.street_kind } else { 0x29 }
        }
        None => 0x36,
    };
    for m in std::iter::once(o).chain(alive.iter().copied()) {
        if let Some(c) = civ_mut(&mut w.obj_mut(m).data) {
            c.street_kind = kind;
            c.base.anim = crate::tick::people::anim_index(&actions, c.base.f_58, 2);
            let a = &mut c.base.base;
            a.bits_24b = 0;
            a.base.f_0e = 0;
            a.base.f_0f = 0;
            a.base.f_10 = 0;
            a.base.f_11 = 2;
            a.base.pos = target.clone();
        }
        // 0x702E70: the route `+0x54` deleted and a new one made (`Order_ctor` 0x568670: one order serial; run 35
        // K, emulator serial trace of `Week_end` on the second played week of sadasd.01: 36 = 4 leaders + 32)
        let head = crate::tick::people::new_order(&mut w.order_serial);
        w.obj_mut(m).links.retain(|l| !l.field.starts_with("route."));
        if let Some(c) = civ_mut(&mut w.obj_mut(m).data) {
            c.base.route = Some(formats::save::objects::person::Route { head, steps: Vec::new() });
        }
    }
    // 0x6F040D: every living follower gets his leader `+0x70` again (one who was hit in the week had lost it)
    for &m in &alive {
        crate::patrol::officer::set_link(w, m, "+0x70", Some(o));
    }
    // the hostility loop of 0x6F0320 (same as type 0x18's, around the leader's `+0xCC`)
    owner_hostility_drift(w, map, o, target.x, target.y);
    // the tiles (0x6F0320): each living follower in list order gets vt +4 to `+0xCC`, then the leader is unlinked
    // (0x712810) and gets vt +4 to `+0xCC`: the leader heads the tile, the followers after him in reverse list order
    // (run 30 C, emulator tile lists after Objects_week, tests/run30_tile_lists.rs)
    for &m in &alive {
        w.place_on_map(m);
    }
    w.place_on_map(o);
    // the tail of 0x6F0320: the member loop of 0x6EFA50
    crate::regroup::fill_members(w, o).is_some()
}

#[cfg(test)]
mod scene_queue_tests {
    use super::*;
    use crate::tick::crime_commit::announce;
    use crate::world::Class;
    use formats::save::objects::{person::CrimeEvent, BitGrid, Pos};

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn weekly_regroup_drops_pending_scenes_but_keeps_the_cases() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables).with_assets(crate::world::GameAssets::default());
        let leader = w.lists.t23[0];
        assert_eq!(life(&w, leader), 0);
        assert_eq!(w.obj(leader).child_list("members").len(), 8);
        let ObjData::T23(group) = &mut w.obj_mut(leader).data else { unreachable!() };
        group.grid = BitGrid { w: 1, h: 1, data: vec![0x80].into() };
        let police = w.lists.t21.unwrap();
        let scenes = [91, 92].map(|event_id| {
            let event = CrimeEvent {
                pos: Pos { x: 2, y: 2, f_4: 32, f_5: 32 }, crime_type: 0x17, event_id,
                bits_14a: 0, bits_14b: 2, bits_14c: 0, evidence: 8, weeks_left: 3,
                owner: 0, f_07: 0, room: 15,
            };
            let id = w.add_object(Class::CrimeEvent, ObjData::CrimeEvent(Box::new(event)), Some((police, "events")));
            assert!(announce(&mut w, leader, id));
            id
        });
        let pending = |w: &World| w.obj(leader).links.iter()
            .filter(|l| l.field == "+0x9C").filter_map(|l| l.target.obj()).collect::<Vec<_>>();
        assert_eq!(pending(&w), scenes);

        let map = w.place_map_shared();
        assert!(t23_week(&mut w, leader, &map, &mut ObjectsWeek::default()));
        assert!(pending(&w).is_empty(), "old scenes would be assigned again on the next group tick");
        for id in scenes {
            assert!(w.obj(police).child_list("events").contains(&id));
            let ObjData::CrimeEvent(e) = &w.obj(id).data else { unreachable!() };
            assert_eq!((e.bits_14c, e.evidence, e.weeks_left), (1, 8, 3));
        }
    }
}

/// The tram's weekly (vtable `+0x34` of type 0x08 = 0x622790, `Week_end` step 23 on game list `+0x21C`): the vehicle
/// ahead `+0x148` = 0 (a saved reference) and the passenger list `+0x164` freed (rebuilt by the tick); the way-points
/// at the front of the queue `+0x114` are dropped while their kind is 4 (0x5F22A0 is an empty destructor); target,
/// current and stride speed `+0x48` / `+0x49` / `+0x50` = template byte 4 (`+0x120`, model 4) + bit 2 of `+0x158`;
/// the junction-queue links `+0x134` / `+0x138` = 0, the junction index `+0x128` = −1, the lane bits `+0x140` = 0 and
/// `+0x144` = 0x0C. No RNG. Returns the number of trams. Golden: 0x622790 in the emulator (test
/// `tram_week_golden`, week_processing_golden.rs).
pub fn tram_week(w: &mut World) -> u32 {
    let top = w.values.vehicle_templates.get(4 * 11 + 4).copied().unwrap_or(3);
    let trams = w.lists.trams.clone();
    for &t in &trams {
        let o = w.obj_mut(t);
        if let ObjData::Tram(tr) = &mut o.data {
            tram_reset(&mut tr.base, top);
        }
        // run 51 i: the vehicle ahead +0x148 too (saved as a reference: a played week's trams kept it)
        for l in o.links.iter_mut().filter(|l| l.field == "+0x134" || l.field == "+0x138" || l.field == "+0x148") {
            l.target = crate::world::Ref::Null;
        }
    }
    trams.len() as u32
}

/// The fields of the vehicle part that [`tram_week`] resets (`top` = template byte 4).
pub fn tram_reset(v: &mut formats::save::objects::vehicle::Vehicle, top: u8) {
    let n = v.waypoints.iter().take_while(|p| p.head.kind == 4).count();
    v.waypoints.drain(..n);
    // bit 2 of the live `+0x158` (the saved byte is packed: run 35 M3, the trams' saved speeds after `Week_end`)
    let speed = top.wrapping_add(((crate::tick::vehicle_run::unpack_158(v.bits_158) >> 2) & 1) as u8);
    v.f_48[0] = speed;
    v.f_48[1] = speed;
    v.f_48[8] = speed;
    v.f_128 = u32::MAX;
    v.bits_140 = 0;
    v.f_144 = 0x0C;
}

#[cfg(test)]
mod accountant_tests {
    use super::*;
    use crate::world::{Link, Ref};
    use formats::save::objects::person::Route;

    /// 0x4BEF43 skips only the gang's part: the lists `+0x88` / `+0xFC` and `+0x10C` are emptied for an accountant
    /// without a gang too, in the game lists' weekly and as a gang's hiring candidate. Skipped without the install.
    #[test]
    fn an_accountant_without_a_gang_keeps_no_orders() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped the accountant test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).with_assets(crate::world::GameAssets::default());
        let a = *w.list(GameList::MixedA).iter().find(|&&o| kind(&w, o) == 0x1A).expect("an accountant for hire");
        assert!(w.obj(a).link("+0x74").and_then(Ref::obj).is_none(), "he has no gang");
        for candidate in [false, true] {
            let order = Route { head: crate::tick::people::new_order(&mut w.order_serial), steps: vec![] };
            let boss = w.gangs[0].boss;
            let ob = w.obj_mut(a);
            let ObjData::T1A(p) = &mut ob.data else { unreachable!() };
            p.base.routes = vec![order.clone()];
            p.routes = vec![order.clone(), order];
            p.f_10c = 9;
            for field in ["routes_88.+0x1C", "routes_fc.+0x1C"] {
                ob.links.push(Link { field, at: [0; 3], target: Ref::To(boss) });
            }
            if candidate {
                let kit = w.person_kit().unwrap();
                hood_week_no_gang(&mut w, a, &kit.map, &kit.territory);
            } else {
                lists_weekly(&mut w, &[GameList::MixedA]).unwrap();
            }
            let ob = w.obj(a);
            let ObjData::T1A(p) = &ob.data else { unreachable!() };
            assert_eq!((p.base.routes.len(), p.routes.len(), p.f_10c), (0, 0, 0), "candidate {candidate}");
            assert!(ob.links.iter().all(|l| !l.field.starts_with("routes_")), "candidate {candidate}");
        }
    }

    /// `HoodBase_week` 0x460300 deletes a gangless hood's current order and its queue: their targets go too, so a
    /// later order cannot start with the old target (private issue #1, seed 393 week 25). Skipped without the install.
    #[test]
    fn a_hood_without_a_gang_keeps_no_order_targets() {
        let Some(dir) = formats::test_game_dir() else {
            eprintln!("skipped the order target test without the installed scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).with_assets(crate::world::GameAssets::default());
        let l = *w.list(GameList::MixedA).iter().find(|&&o| kind(&w, o) == 0x1B).expect("a lawyer for hire");
        assert!(w.obj(l).link("+0x74").and_then(Ref::obj).is_none(), "he has no gang");
        for candidate in [false, true] {
            let order = Route { head: crate::tick::people::new_order(&mut w.order_serial), steps: vec![] };
            let boss = w.gangs[0].boss;
            let ob = w.obj_mut(l);
            if let Some(c) = ob.data.civilian_mut() {
                c.base.route = Some(order.clone());
            }
            hood_base_mut(&mut ob.data).unwrap().routes = vec![order];
            for field in ["route.+0x1C", "routes_88.+0x1C"] {
                ob.links.push(Link { field, at: [0; 3], target: Ref::To(boss) });
            }
            if candidate {
                let kit = w.person_kit().unwrap();
                hood_week_no_gang(&mut w, l, &kit.map, &kit.territory);
            } else {
                lists_weekly(&mut w, &[GameList::MixedA]).unwrap();
            }
            let ob = w.obj(l);
            assert!(ob.data.civilian().is_some_and(|c| c.base.route.is_none()), "candidate {candidate}");
            assert!(ob.links.iter().all(|x| !x.field.starts_with("route.") && !x.field.starts_with("routes_88.")), "candidate {candidate}");
        }
    }
}

#[cfg(test)]
mod church_tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed Scene1 scenario"]
    fn dead_church_leader_runs_the_group_week() {
        let dir = formats::GameDir::locate(&[]).expect("game installation");
        let tables = formats::tables::Tables::load(&dir).unwrap();
        let save = formats::save::parse(&std::fs::read(dir.path("Scenarios/Scene1.dat")).unwrap()).unwrap();
        let mut w = World::from_save(save, tables).with_assets(crate::world::GameAssets::default());
        let leader = *w.list(GameList::T23).first().expect("church group");
        let members = w.obj(leader).child_list("members").to_vec();
        assert_eq!(members.len(), 8);
        let home = match &w.obj(leader).data {
            ObjData::T23(p) => p.pos.clone(),
            _ => panic!("expected a church leader"),
        };
        for &id in members.iter().chain([&leader]) {
            let actor = w.obj_mut(id).data.actor_mut().unwrap();
            actor.bits_24b = if id == leader { 2 } else { 0 };
            actor.base.f_11 = 9;
            actor.base.pos.x = home.x + 1;
        }
        // one was hit in the week and is still dying at its end
        crate::actions::clear_links(&mut w, members[2], &["+0x70"]);
        w.obj_mut(members[2]).data.actor_mut().unwrap().bits_24b = 1;

        let serial = w.order_serial;
        let rng = w.rng.seed;
        let map = w.place_map_shared();
        assert!(t23_week(&mut w, leader, &map, &mut ObjectsWeek::default()));
        assert_eq!(w.obj(leader).child_list("members"), members);
        assert!(w.list(GameList::T23).contains(&leader));
        for &m in &members {
            assert_eq!(crate::patrol::officer::link_obj(&w, m, "+0x70"), Some(leader), "0x6F040D");
        }
        for &id in members.iter().chain([&leader]) {
            let c = w.obj(id).data.civilian().unwrap();
            assert_eq!(c.base.base.bits_24b, 0);
            assert_eq!(c.base.base.base.f_11, 2);
            assert_eq!(c.base.base.base.pos, home);
            assert!(c.base.route.as_ref().unwrap().steps.is_empty());
        }
        assert_eq!(w.order_serial, serial.wrapping_add(9));
        assert_eq!(w.rng.seed, rng);
    }
}
