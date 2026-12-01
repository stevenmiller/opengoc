// SPDX-License-Identifier: GPL-3.0-or-later
//! New judges (type 0x15, game list `+0xE4`): `Person15_ctor` 0x486F90 and its init `Person15_init` 0x4870E0
//! (Type15 vtable 0x77E6F8 slot `+0x0C`), made by `Election_start` 0x4BCD00 when its judge search meets a judge
//! already used in an election (docs/systems/election.md). Golden: crates/sim/tests/judge_golden.rs
//! (`tools/judgecase.py`).

use crate::new_business::face_pick;
use crate::person::{body_reroll, civilian_init, CivilianInit, PersonWorld};
use crate::rng::GameRng;
use crate::world::{Class, GameList, ObjData, ObjId, World};
use formats::save::objects::person::{Civilian, Type15, Type16};

/// The judge constants of Constants.txt read by 0x4870E0 / 0x4871C0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JudgeConsts {
    /// JUDGE_HOSTILITY_BASE 0x902868 / _RANGE 0x9028C0.
    pub hostility_base: i32,
    pub hostility_range: i32,
    /// JUDGE_FEAR_BASE 0x902ABC / _RANGE 0x902AB4.
    pub fear_base: i32,
    pub fear_range: i32,
    /// JUDGE_SQUEAL_BASE 0x90280C.
    pub squeal_base: i32,
}

impl JudgeConsts {
    pub fn from_tables(c: &formats::tables::constants::Constants) -> Self {
        JudgeConsts {
            hostility_base: c.judge_hostility_base,
            hostility_range: c.judge_hostility_range,
            fear_base: c.judge_fear_base,
            fear_range: c.judge_fear_range,
            squeal_base: c.judge_squeal_base,
        }
    }

    /// The attorney constants read by `Person16_init` 0x4FBDC0 / vt `+0x78` 0x4FBEC0: ATTORNEY_HOSTILITY_BASE
    /// 0x90285C / _RANGE 0x902870, ATTORNEY_FEAR_BASE 0x9027D4 / _RANGE 0x902744, ATTORNEY_SQUEAL_BASE 0x9027F0.
    pub fn attorney_from_tables(c: &formats::tables::constants::Constants) -> Self {
        JudgeConsts {
            hostility_base: c.attorney_hostility_base,
            hostility_range: c.attorney_hostility_range,
            fear_base: c.attorney_fear_base,
            fear_range: c.attorney_fear_range,
            squeal_base: c.attorney_squeal_base,
        }
    }
}

/// The last draw of `Person16_init` 0x4FBDC0: byte `+0x70` = `rand() % 128 - 0x80` (C remainder; the game draw is
/// never negative, so 0x80..=0xFF).
pub fn attorney_f70(rng: &mut GameRng) -> u8 {
    ((rng.next() % 128) - 0x80) as u8
}

/// Type15 virtual `+0x78` 0x4871C0 (gang 0..3): `hostility − fear + JUDGE_SQUEAL_BASE` as a byte (no area bonus,
/// unlike the civilian's); stored by `Actor_set_attitude` (a zero-extended byte, so its clamp does nothing).
pub fn judge_attitude(hostility: u8, fear: u8, squeal_base: i32) -> u8 {
    hostility.wrapping_sub(fear).wrapping_add(squeal_base as u8)
}

/// The per-gang loop of 0x4870E0, gangs 0..3, two game draws each: hostility = the low byte of
/// `BASE + rand() % RANGE` (virtual `+0x68` 0x5A2C50, no clamp), fear = `BASE + rand() % RANGE` clamped to 0..255
/// (`Actor_set_gang_attr2` 0x5A42E0), attitude = [`judge_attitude`].
pub fn judge_gang_rolls(c: &JudgeConsts, rng: &mut GameRng) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (mut h, mut f, mut a) = ([0u8; 4], [0u8; 4], [0u8; 4]);
    for g in 0..4 {
        h[g] = (c.hostility_base + rng.below(c.hostility_range)) as u8;
        f[g] = (c.fear_base + rng.below(c.fear_range)).clamp(0, 255) as u8;
        a[g] = judge_attitude(h[g], f[g], c.squeal_base);
    }
    (h, f, a)
}

/// What [`person15_init`] sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person15Init {
    /// `Civilian_init` 0x5D1FB0 (type 0x15; its hostility / fear / attitude are overwritten).
    pub civilian: CivilianInit,
    /// Bits 0–4 of `+0x28`: the civilian's with the sex bit 0 cleared.
    pub flags: u8,
    /// `+0x3C`, `+0x3D`: `Name_pick` 0x58DD20 (kind = flags >> 1 & 0xF, sex 0).
    pub face: (u8, u8),
    /// `Body_reroll` 0x666CC0 (sex 0, type 0x15): bits 0–14 of `+0x24` and the sprite `+0x0C`.
    pub body: u32,
    pub sprite: i16,
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    pub attitude: [u8; 4],
}

/// `Person15_init` 0x4870E0. RNG order: [`civilian_init`] (type 0x15); `+0x28 &= ~1`; face pick (sex 0); body re-roll;
/// then (no draws) virtual `+4` `Civilian_set_pos` 0x5D1E50 to the Pos at game `+0x2402` (civic slot k1, the
/// court house: `city.recs_23f0[3]`) and home `+0x3E/+0x3F` = the low bytes of its x / y; [`judge_gang_rolls`] (8).
/// Golden (tests/judge_golden.rs): everything after `Civilian_init` with the face pick, the body re-roll and the
/// position write stubbed (each verified on its own).
pub fn person15_init(w: &mut PersonWorld, c: &JudgeConsts, rng: &mut GameRng) -> Person15Init {
    court_person_init(w, 0x15, c, rng)
}

/// `Person15_init` 0x4870E0 (kind 0x15, judge constants) and `Person16_init` 0x4FBDC0 (kind 0x16, attorney
/// constants) are the same code; the attorney's adds one draw at the end ([`attorney_f70`], not done here).
/// Golden for 0x16: tests/attorney_golden.rs (`tools/attorneycase.py`).
pub fn court_person_init(w: &mut PersonWorld, kind_id: u8, c: &JudgeConsts, rng: &mut GameRng) -> Person15Init {
    let civilian = civilian_init(w, kind_id, rng);
    let flags = civilian.actor.flags & !1;
    let kind = (flags >> 1) & 0xF;
    let face = face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = body_reroll(&w.bodies, &w.sprites, kind, false, kind_id, rng);
    let (hostility, fear, attitude) = judge_gang_rolls(c, rng);
    Person15Init { civilian, flags, face, body, sprite, hostility, fear, attitude }
}

/// Writes an init into a Civilian part (the fields `World::create_civilians` stores). The packed actor bytes `+0x24`
/// / `+0x28` (body, sex, name group) are written by [`ctor_defaults`] from the same init (the bytes 5..11 checked
/// against the real new judge of Week 26.012 by `attorney_golden`); run 51 d.
fn store(c: &mut Civilian, i: &Person15Init) {
    let a = &mut c.base.base;
    a.base.f_0c = i.sprite as u16;
    a.tick_counter = i.civilian.actor.b44;
    a.hostility = crate::gang_slots::GangBytes::from_le_bytes(i.hostility);
    a.fear = crate::gang_slots::GangBytes::from_le_bytes(i.fear);
    a.attitude = crate::gang_slots::GangBytes::from_le_bytes(i.attitude);
    a.face = i.face.0;
    a.face_part = i.face.1;
    a.game_id = i.civilian.actor.id as u32;
    c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
    c.f_60 = i.civilian.facing;
}

/// The saved fields a new judge / attorney gets from the constructors (`Civilian_ctor` 0x5D1D20 under
/// `Person15_ctor` / `Person16_ctor`; emulator dump of the three ctors on a 0xEE-filled block, helper run9_court)
/// and from the init, instead of the template's: `+0x4C` = 0, `+0x58` = 0, `+0x10` = 0, `+0x5C` = 0; the actor bit
/// bytes: `+0x24` bits 0–14 = the body of the init, bits 15–31 and `+0x28` bit 7 = 0, `+0x28` bits 0–4 = the
/// init's flags (sex 0, name group); `+0x64` = 0x00080018 (bytes `[0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 1, 0]`). The new
/// judge of Week 26.012 (id 7821, made in the week from 25.011) has exactly these bit bytes, `+0x4C` = 0 and
/// `+0x58` = 0, while the older judges of that save have `+0x4C` = 9.
///
/// Anim `+0x59` and `+0x11` = 0 (Person / Entity ctors; `Actor_init` 0x4095A7 does not touch them; the judge /
/// attorney weekly 0x487310 / 0x4FC010 later sets `+0x11` = 2 and anim `Sprite_anim_index(+0x58, 2)` = 15, as on every
/// saved judge). The route `+0x54` is a new one: `Person_init` 0x402B80 (under `Civilian_init`) finds it null (ctor)
/// and makes `Order_ctor` 0x568670 (`ReportObject_ctor(0, 1)`: id = the order serial 0x79D59C, post-incremented;
/// the head defaults of `tick::people::new_order`, no steps) (helper run10_ai, decompiler; the new judge 7821 of
/// Week 26.012 has a route of its own with no steps).
fn ctor_defaults(c: &mut Civilian, i: &Person15Init, layout: formats::save::header::Layout, serial: &mut i16) {
    c.base.anim = 0;
    c.base.base.base.f_11 = 0;
    c.base.route = Some(formats::save::objects::person::Route { head: crate::tick::people::new_order(serial), steps: vec![] });
    c.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
    c.bits_64 = [0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    c.base.f_58 = 0;
    let a = &mut c.base.base;
    a.f_4c = 0;
    a.base.f_10 = 0;
    let (sex_i, group_i) = crate::new_game::sex_group_index(layout);
    let b = &mut a.bits_24.0;
    b.iter_mut().for_each(|x| *x = 0);
    if b.len() > group_i {
        let f = i.body;
        b[0] = (f & 0x3F) as u8;
        b[1] = (f >> 6 & 3) as u8;
        b[2] = (f >> 8 & 7) as u8;
        b[3] = (f >> 11 & 1) as u8;
        b[4] = (f >> 12 & 7) as u8;
        b[sex_i] = i.flags & 1;
        b[group_i] = i.flags >> 1 & 0xF;
    }
}

impl World {
    /// `new` 0x84 bytes + `Person15_ctor` 0x486F90 + virtual `+0x0C` ([`person15_init`]) + the append to game list
    /// `+0xE4` (0x45F370), as `Election_start` / `Court_staff_top_up` make a judge. The ctor clears `+0x0E`, `+0x0F`,
    /// `+0x10`, the 16 bytes `+0x70` and `+0x80` (emulator: the rest is the Civilian ctor's). Returns `None` without
    /// assets (nothing is created then).
    ///
    /// Run 50 d6: the Civilian part starts as [`crate::world::ctor_civilian`] (the ctor chain's values, every other
    /// saved field zero; was a template copy: the first judge, else the first civilian). The position is the whole
    /// court-house Pos (x, y and the two bytes `+4/+5` of `recs_23f0[3]`), home = its x / y, `+0x6C` = 0x29 (a
    /// building tile; 0x36 off the map): run 51 d, every judge (6177) and attorney (6072) of 506 saves (the
    /// install's and the emulator-written ones among them) has exactly that Pos, home and `+0x6C`.
    pub fn create_judge(&mut self) -> Option<ObjId> {
        let consts = JudgeConsts::from_tables(&self.tables.constants);
        let (c, _) = self.court_person(0x15, &consts)?;
        let id = self.add_object(Class::T15, ObjData::T15(Box::new(Type15 { base: c, f_70: Default::default(), f_80: 0 })), None);
        self.list_add_unique(GameList::T15, id);
        Some(id)
    }

    /// The attorney half of `Court_staff_top_up` 0x663080: `new` 0x84 + `Person16_ctor` 0x4FBC70 (clears `+0x0C`
    /// word, `+0x0E`, `+0x0F`, `+0x70` and the 16 bytes `+0x74`) + virtual `+0x0C` `Person16_init` 0x4FBDC0
    /// ([`court_person_init`] with the attorney constants, then [`attorney_f70`]) + `List_add_unique` 0x45F670 to game
    /// list `+0x104`. Same constructed Civilian and court-house position as [`World::create_judge`].
    pub fn create_attorney(&mut self) -> Option<ObjId> {
        let consts = JudgeConsts::attorney_from_tables(&self.tables.constants);
        let (c, f_70) = self.court_person(0x16, &consts)?;
        let id = self.add_object(Class::T16, ObjData::T16(Box::new(Type16 { base: c, f_70, f_74: Default::default() })), None);
        self.list_add_unique(GameList::T16, id);
        Some(id)
    }

    /// Shared part of [`World::create_judge`] / [`World::create_attorney`]: the constructed Civilian, the init draws
    /// and the court-house position. Returns the Civilian part and (attorneys only) the `+0x70` byte.
    fn court_person(&mut self, kind_id: u8, consts: &JudgeConsts) -> Option<(Civilian, u8)> {
        let (Some(mut kit), Some(assets)) = (self.person_kit(), self.assets.clone()) else { return None };
        // run 50 d6: a freshly constructed Civilian (`crate::world::ctor_civilian`) instead of a template copy
        let template = crate::world::ctor_civilian(self.layout);
        let views = assets.views();
        let init = court_person_init(&mut kit.person_world(&views), kind_id, consts, &mut self.rng);
        let f_70 = if kind_id == 0x16 { attorney_f70(&mut self.rng) } else { 0 };
        self.store_person_kit(&kit);
        let court = self.game.city.recs_23f0.get(3).cloned().unwrap_or_default();
        let pos = formats::save::objects::Pos { x: court.a as i16, y: court.b as i16, f_4: court.c, f_5: court.d };
        let on_map = crate::gang_ai_recruit::saved_tile(self, pos.x.into(), pos.y.into()).is_some();
        let mut serial = self.order_serial; // global 0x79D59C
        let c = court_civilian(template, &init, kind_id, self.layout, &mut serial, pos, on_map);
        self.order_serial = serial;
        Some((c, f_70))
    }
}

/// The Civilian part of a new judge / attorney (and of the new city's Person18, run 33 C) from a template, its init
/// and its position: [`store`], the ctor defaults, type byte `kind_id`, position `pos` and home `+0x3E/+0x3F` = its
/// low bytes, `+0x6C` = 0x29 (`on_map`, a building tile) or 0x36. `serial` is the order serial 0x79D59C (the new
/// route).
pub fn court_civilian(
    template: Civilian,
    init: &Person15Init,
    kind_id: u8,
    layout: formats::save::header::Layout,
    serial: &mut i16,
    pos: formats::save::objects::Pos,
    on_map: bool,
) -> Civilian {
    let mut c = template;
    store(&mut c, init);
    ctor_defaults(&mut c, init, layout, serial);
    {
        let a = &mut c.base.base;
        a.base.kind = kind_id;
        a.base.f_0e = 0;
        a.base.f_0f = 0;
        a.base.pos = pos.clone();
        a.f_3e = crate::map_size::coord_of(pos.x);
        a.f_3f = crate::map_size::coord_of(pos.y);
        a.bits_24b = 0;
    }
    c.street_kind = if on_map { 0x29 } else { 0x36 };
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attitude_wraps() {
        assert_eq!(judge_attitude(3, 9, 3), 253);
        assert_eq!(judge_attitude(200, 10, 0x80), 62);
    }
}
