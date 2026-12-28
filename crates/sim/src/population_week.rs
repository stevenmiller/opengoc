// SPDX-License-Identifier: GPL-3.0-or-later
//! `Population_week` 0x661160 on a [`World`] (docs/systems/population.md): the hiring pool (game list `+0x64`)
//! refilled from the predefined hoods of `Hoods.txt`, and the people for hire housed in buildings (game list
//! `+0x124`): a quarter of them leave each week (0x660E60), the missing ones are created (classes 0x1A, 0x1B,
//! 0x1D) with random attributes around the building owner's. Needs the data-file tables ([`World::assets`]) for
//! the person inits and the door bytes of the entrance test.
//!
//! The RNG draws follow the original order (checked against the emulated original on the saved games, see
//! docs/systems/population.md). Field storage of the new people follows `World::create_civilians` (the packed
//! actor bytes are copied from a template): checked field by field against the emulated `Week_end` + `Game_save`
//! on three saves (tests/run35_week_fields.rs, "end" and "proc": no open difference; closed run 50 d5).

use crate::behaviour::{building_enterable, StreetMap, TileView};
use crate::map::Map;
use crate::person::{hoodbase_init, PersonWorld};
use crate::population::roll_attributes;
use crate::rng::GameRng;
use crate::world::{AssetViews, Class, GameList, ObjData, ObjId, PersonKit, Ref, World};
use formats::save::city::TileBody;
use std::collections::HashMap;

/// What [`population_week`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopulationWeek {
    /// Predefined hoods (`Hoods.txt`) added to the pool `+0x64`.
    pub pool_added: u32,
    /// Buildings that house people for hire and passed the entrance test 0x609CF0.
    pub buildings: u32,
    /// Residents marked as leaving (`rand() & 3 == 0`) and removed (0x660E60).
    pub evicted: u32,
    /// Idle hoods of list `+0x124` moved into a building.
    pub reused: u32,
    /// New people created, by class 0x1A, 0x1B, 0x1D.
    pub created: [u32; 3],
    /// Every building anchor of kind 3 / 8 visited, in order: (x, y, kind, business / sub-type, generator seed
    /// before its draws) — for comparing draw positions with a trace of the original.
    pub visited: Vec<(i16, i16, u8, u8, u32)>,
}

/// Why the step could not run in step with the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopulationError {
    /// The data-file tables are not loaded (`World::with_assets`).
    NoAssets,
    /// A new person of this type is needed but the World has no object of that class to copy the saved
    /// bit-field bytes from.
    NoTemplate(u8),
}

// ---------------------------------------------------------------------------------------------------------------
// The map as the step sees it
// ---------------------------------------------------------------------------------------------------------------

/// Kinds 3 and 9 with a linked part (`a != -1`, class 0x6B7540): virtual `+0x11C` returns the anchor tile.
fn linked(t: &formats::save::city::Tile) -> bool {
    (t.kind == 3 || t.kind == 9) && t.a != -1
}

/// `StreetMap` (the entrance tests 0x609CF0 / 0x60A510) on the World's map.
struct Streets<'a>(&'a Map);

impl StreetMap for Streets<'_> {
    fn tile(&self, x: i16, y: i16) -> Option<TileView> {
        let t = self.0.tile(i32::from(x), i32::from(y))?;
        // run 56 a: a linked kind-3 / 9 part answers +0x20 / +0x88 / +0xC8 from its anchor (`Map::virtual_tile`)
        let a = self.0.virtual_tile(i32::from(x), i32::from(y))?;
        Some(TileView {
            kind: a.kind as i8,
            // slot +0x88: (+0x38 >> 3) & 0xFFFF07FF; slot +0xC8: +0x38 & 7 (busy)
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

/// The World's tiles by map position: (block index, tile index in the block's list).
struct TileIndex {
    w: i32,
    at: Vec<Option<(u32, u8)>>,
}

impl TileIndex {
    fn new(world: &World) -> TileIndex {
        let c = &world.game.city;
        let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
        let w = bw * 5;
        let mut at = vec![None; (w * bh * 5) as usize];
        for (bi, b) in c.blocks.iter().enumerate() {
            let (bx, by) = (bi as i32 % bw, bi as i32 / bw);
            for k in 0..b.tiles.len() {
                // the file order of Map::from_game
                let (x, y) = (bx * 5 + k as i32 % 5, by * 5 + k as i32 / 5);
                at[(y * w + x) as usize] = Some((bi as u32, k as u8));
            }
        }
        TileIndex { w, at }
    }
    fn get<'a>(&self, world: &'a World, x: i32, y: i32) -> Option<&'a formats::save::city::Tile> {
        if x < 0 || y < 0 || x >= self.w {
            return None;
        }
        let (b, k) = (*self.at.get((y * self.w + x) as usize)?)?;
        world.game.city.blocks[b as usize].tiles.get(usize::from(k))
    }
    fn key(&self, x: i32, y: i32) -> Option<(u32, u8)> {
        if x < 0 || y < 0 || x >= self.w {
            return None;
        }
        *self.at.get((y * self.w + x) as usize)?
    }
}

/// `Kind8_anchor` 0x5C4A60 for the kind-8 tile at (x, y) with sub-type `sub`: [`crate::path::kind8_anchor`] on
/// the place map (its tiles carry the sub-type `+0x44`).
fn kind8_anchor(_world: &World, _ti: &TileIndex, m: &Streets, x: i32, y: i32, sub: u8) -> (i32, i32) {
    crate::path::kind8_anchor(m.0, x, y, sub)
}

/// What a building houses: (number of people, class type byte), by kind and business type / kind-8 sub-type.
fn housing(kind: u8, business: u8) -> Option<(i32, u8)> {
    match (kind, business) {
        (3, 0) => Some((1, 0x1A)),
        (3, 0x39) | (3, 0x5B) => Some((2, 0x1D)),
        (3, 0x43) => Some((5, 0x1A)),
        (3, 0x46) => Some((1, 0x1B)),
        (3, 0x7C) => Some((5, 0x1D)),
        (8, 1) => Some((5, 0x1B)),
        (8, 2) => Some((5, 0x1D)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// People
// ---------------------------------------------------------------------------------------------------------------

fn is_hood_type(t: u8) -> bool {
    matches!(t, 0x1A | 0x1B | 0x1D)
}

/// The fields the step reads and writes on a person.
fn type_of(w: &World, o: ObjId) -> u8 {
    w.obj(o).data.actor().map_or(0, |a| a.base.kind)
}
fn state_of(w: &World, o: ObjId) -> u32 {
    w.obj(o).data.hood_base().map_or(0, |h| h.flags)
}
fn life_of(w: &World, o: ObjId) -> u8 {
    w.obj(o).data.actor().map_or(0, |a| a.bits_24b)
}

fn hood_base_mut(d: &mut ObjData) -> Option<&mut formats::save::objects::person::HoodBase> {
    match d {
        ObjData::T1A(p) => Some(&mut p.base),
        ObjData::T1B(p) => Some(&mut p.base),
        ObjData::Hood(p) => Some(&mut p.base),
        _ => None,
    }
}

fn actor_mut(d: &mut ObjData) -> Option<&mut formats::save::objects::person::Actor> {
    hood_base_mut(d).map(|h| &mut h.base.base.base)
}

/// The tile lists `+0x20` as this step reads and changes them: the World's own lists ([`World::tile_people`],
/// head first; run 30 C: the original reads the real lists, so people the weekly people cleanup 0x61FD20 took off
/// a building are not counted as its residents, `tests/run30_tile_lists.rs`). Only the hood types 0x1A / 0x1B /
/// 0x1D are returned (the step looks at no one else).
struct Occupants;

impl Occupants {
    fn new(_w: &World) -> Occupants {
        Occupants
    }
    fn list(&self, w: &World, x: i16, y: i16) -> Vec<ObjId> {
        w.tile_people.at(x, y).iter().copied().filter(|&o| is_hood_type(type_of(w, o))).collect()
    }
    fn detach(&mut self, w: &mut World, o: ObjId) {
        w.tile_people.leave(o);
    }
    /// `Entity_set_pos` 0x7125C0 (the position is stored first): detach from the old tile, attach at the head of
    /// the new one.
    fn move_to(&mut self, w: &mut World, o: ObjId) {
        w.place_on_map(o);
    }
}

/// `Building_residents` 0x660E60 (`this` = game, arg the building): the people for hire (types 0x1A / 0x1B /
/// 0x1D, state `+0x84 & 0x1F == 0xF`) on the building's tile. Pass 1: each of them that is in game list `+0x124`
/// is marked as dying (life state bits 27–29 of `+0x24` = 1) when `rand() & 3 == 0`. Pass 2: every one of them
/// in life state 1 is taken out of `+0x124` and removed from the world (virtual `+8`). Returns how many remain.
fn residents(w: &mut World, occ: &mut Occupants, x: i16, y: i16, rep: &mut PopulationWeek) -> i32 {
    let for_hire = |w: &World, o: ObjId| is_hood_type(type_of(w, o)) && state_of(w, o) & 0x1F == 0xF;
    for o in occ.list(w, x, y) {
        if for_hire(w, o) && w.lists.mixed_a.contains(&o) && w.rng.next() & 3 == 0 {
            if let Some(a) = actor_mut(&mut w.obj_mut(o).data) {
                a.bits_24b = 1;
            }
        }
    }
    for o in occ.list(w, x, y) {
        if for_hire(w, o) && life_of(w, o) == 1 {
            w.list_remove(GameList::MixedA, o);
            occ.detach(w, o);
            // virtual +8 = `actions::retire` (life state 3, game list +0x24, not freed: officers' routes that name
            // him stay valid until the weekly fix; run 14, was `remove_object`: sds.02 soak week 2)
            crate::actions::retire(w, o);
            rep.evicted += 1;
        }
    }
    occ.list(w, x, y).into_iter().filter(|&o| for_hire(w, o)).count() as i32
}

/// The constants of the hood inits.
#[derive(Clone, Copy, Debug)]
struct HoodConsts {
    /// HOOD_HOSTILITY_BASE 0x902B44 / _RANGE 0x902830, HOOD_FEAR_BASE 0x9026F4 / _RANGE 0x902778.
    hostility: (i32, i32),
    fear: (i32, i32),
    /// HOOD_SQUEAL_BASE 0x9028B8 (0x1D), ILLEGALPERSON_SQUEAL_BASE 0x9028DC (0x1A, 0x1B).
    hood_squeal: i32,
    illegal_squeal: i32,
}

fn hood_consts(w: &World) -> HoodConsts {
    let c = &w.tables.constants;
    HoodConsts {
        hostility: (c.hood_hostility_base, c.hood_hostility_range),
        fear: (c.hood_fear_base, c.hood_fear_range),
        hood_squeal: c.hood_squeal_base,
        illegal_squeal: c.illegalperson_squeal_base,
    }
}

/// A new person of class 0x1A / 0x1B / 0x1D after its init (virtual `+0x0C`).
#[derive(Clone, Debug, Default)]
pub struct NewHood {
    pub person_type: u8,
    pub id: i32,
    /// `+0x18`, `+0x1C`, `+0x20` per gang.
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    pub attitude: [u8; 4],
    pub b44: u8,
    /// `+0x3C`, `+0x3D`.
    pub face: (u8, u8),
    /// Bits 0–4 of `+0x28`.
    pub flags: u8,
    /// Bits 0–14 of `+0x24`.
    pub body: u32,
    pub sprite: i16,
    pub facing: u8,
    pub home: Option<(i16, i16)>,
    pub pos: Option<(i16, i16)>,
    pub nickname: u8,
    pub loyalty: u8,
    pub intelligence: u8,
    pub skills: [u8; 10],
}

/// The attitude virtual `+0x78` of the hood classes: `squeal base + hostility − fear (+20 outside gang g's
/// area at the person's position)`, stored clamped to 0..255 by 0x5A43B0 (`Hood_squeal` 0x6F9720,
/// `HoodBase_squeal` 0x462A80).
fn squeal(base: i32, h: u8, f: u8, inside: bool) -> u8 {
    (base + i32::from(h) - i32::from(f) + if inside { 0 } else { 20 }) as u8
}

/// The init (virtual `+0x0C`) of a new person of class `t` (0x1A: 0x4BEF00, 0x1B: 0x75C850, 0x1D: 0x6F1BE0).
/// 0x1D: `HoodBase_init` 0x460640; clears `+0x0E..+0x10`; `Body_reroll` 0x666CC0; `HoodGen_roll(-1)` 0x4F2730
/// (type pick, intelligence, the 10 skills); facing `+0x60` = `rand() % 3 + 1` (weapon `+0xC4` = 0 for a new
/// hood) added to the sprite rounded down to a multiple of 4; per gang hostility `HOOD_HOSTILITY_BASE + rand() %
/// RANGE` (a byte) and fear `HOOD_FEAR_BASE + rand() % RANGE` (clamped); attitudes (virtual `+0x9C`).
/// 0x1A (0x4BEF00): `+0xAC` (his car) = 0, `HoodBase_init`; 0x1B (0x75C850): `HoodBase_init`; both then delete the
/// route `+0x54` (its vt 0 with 1) and set it to 0 (decompiles, run 49 d6), so the new accountants / lawyers hold no
/// route although `Person_init` took an order serial.
fn hood_init(w: &mut PersonWorld, cg: &formats::tables::hoods::CharacterGeneration, hc: &HoodConsts, ic: &crate::person::IllegalConsts, nicknames: i32, t: u8, rng: &mut GameRng) -> NewHood {
    trace("create", rng);
    let base = hoodbase_init(w, t, ic, nicknames, None, |_, _, _| 0, rng);
    trace("hoodbase_init done", rng);
    let c = &base.civilian;
    let mut n = NewHood {
        person_type: t,
        id: c.actor.id,
        hostility: base.hostility,
        fear: base.fear,
        b44: c.actor.b44,
        face: base.face,
        flags: base.flags,
        body: base.body,
        sprite: base.sprite,
        facing: c.facing,
        home: c.home,
        pos: c.pos,
        nickname: base.b70,
        loyalty: base.loyalty,
        intelligence: base.b80,
        ..NewHood::default()
    };
    let (px, py) = c.pos.unwrap_or((0, 0));
    let squeal_base = if t == 0x1D { hc.hood_squeal } else { hc.illegal_squeal };
    for g in 0..4 {
        n.attitude[g] = squeal(squeal_base, n.hostility[g], n.fear[g], w.territory.in_area(g, px, py));
    }
    if t == 0x1D {
        let kind = n.flags >> 1;
        let sex = n.flags & 1 != 0;
        let (body, s) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, sex, t, rng);
        n.body = body;
        let r = crate::hoods::roll(cg, None, true, rng);
        n.intelligence = r.intelligence;
        n.skills = r.skills.unwrap_or_default();
        n.facing = (rng.below(3) + 1) as u8;
        n.sprite = s.wrapping_sub(s % 4).wrapping_add(i16::from(n.facing));
        for g in 0..4 {
            n.hostility[g] = hc.hostility.0.wrapping_add(rng.below(hc.hostility.1)) as u8;
            n.fear[g] = (hc.fear.0 + rng.below(hc.fear.1)).clamp(0, 255) as u8;
        }
        for g in 0..4 {
            n.attitude[g] = squeal(squeal_base, n.hostility[g], n.fear[g], w.territory.in_area(g, px, py));
        }
    }
    n
}

thread_local! {
    /// Debug trace of the generator position at the steps of a person's creation (enabled by [`trace_start`]).
    static TRACE: std::cell::RefCell<Option<Vec<(&'static str, u32)>>> = const { std::cell::RefCell::new(None) };
}

fn trace(label: &'static str, rng: &GameRng) {
    TRACE.with(|t| {
        if let Some(v) = t.borrow_mut().as_mut() {
            v.push((label, rng.seed));
        }
    });
}

/// Starts recording the generator position at the steps of each person creation (for comparing with an emulator
/// draw log); [`trace_take`] returns the records.
pub fn trace_start() {
    TRACE.with(|t| *t.borrow_mut() = Some(Vec::new()));
}

/// The records since [`trace_start`] (label, generator seed at that point); recording stops.
pub fn trace_take() -> Vec<(&'static str, u32)> {
    TRACE.with(|t| t.borrow_mut().take().unwrap_or_default())
}

thread_local! {
    /// The people [`store`] wrote since [`people_start`] (debug record for goldens: the body bits are not kept in
    /// the World object, the save's `ActorBits` packing is not decoded).
    static PEOPLE: std::cell::RefCell<Option<Vec<NewHood>>> = const { std::cell::RefCell::new(None) };
}

/// Starts recording every new person (see [`people_take`]).
pub fn people_start() {
    PEOPLE.with(|t| *t.borrow_mut() = Some(Vec::new()));
}

/// The new people since [`people_start`], in creation order; recording stops.
pub fn people_take() -> Vec<NewHood> {
    PEOPLE.with(|t| t.borrow_mut().take().unwrap_or_default())
}

/// Template data of each class (the first person of that type in the game lists).
fn template(w: &World, t: u8) -> Option<ObjData> {
    w.lists.mixed_a.iter().chain(&w.lists.hoods).find(|&&o| type_of(w, o) == t).map(|&o| w.obj(o).data.clone()).or_else(|| {
        // a new city has no person of the type in these lists yet: any object of it (the prototypes the new-city
        // template keeps as removed objects, `new_city::template::keep_prototypes`)
        (0..w.objects.len() as u32).map(ObjId).find(|&o| type_of(w, o) == t).map(|o| w.obj(o).data.clone())
    })
}

/// Stores a new person in the World (a copy of `tmpl` with the init's fields), appended to game list `list`.
fn store(w: &mut World, tmpl: &ObjData, n: &NewHood) -> ObjId {
    PEOPLE.with(|t| {
        if let Some(v) = t.borrow_mut().as_mut() {
            v.push(n.clone());
        }
    });
    let mut d = tmpl.clone();
    if let ObjData::T1A(p) = &mut d {
        clear_new_accountant_state(&mut p.tax_cut_history, &mut p.tax_cut_index, &mut p.f_10c, &mut p.keeps_cut);
    }
    if let ObjData::T1B(p) = &mut d {
        // `Population_week` 0x661160 allocates a fresh type 0x1B with empty bribe/order records.
        clear_new_lawyer_bribes(&mut p.f_124, &mut p.pairs);
    }
    {
        let hb = hood_base_mut(&mut d).expect("hood class");
        // State 0xF = no gang. `HoodBase_ctor` 0x460120 (decompile, run 49 d6) sets `+0x84` = 0x2000F, `+0x70` /
        // `+0x7C` / `+0x7E` / `+0x80` / `+0x9A` / `+0x9C` / `+0x9D` / `+0xA4` / `+0xA8` = 0, `+0x74` / `+0x78` = 0,
        // `+0x98` = 0xF; the saved fields of the new people match the emulated `Week_end` (run35_week_fields: no
        // `flags` difference in its goldens), so the saved flags field of a new person is 0xF as here (bit 17 of the
        // ctor value is not in that saved field or is cleared later).
        hb.flags = 0xF;
        // run 50 c3: the ctor's `+0x98` = 0xF (no territory gang) too; the template's value was kept before (equal in
        // the shipped saves' goldens, where the first person of each type stands in no gang's territory; emulator
        // case succ3 (tests/run50c2_week_cases.rs): the three new hoods 0x0F, the template's 2 in the port)
        hb.f_98 = 0xF;
        hb.nickname = n.nickname;
        hb.loyalty = n.loyalty;
        hb.intelligence = n.intelligence;
        hb.suspicion = 0;
        hb.wage_paid = 0;
        hb.wage_demanded = 0;
        hb.f_9d = 0;
        // the attack counters `+0xA8` too (0x460237): the rivals read them when they choose a target person
        hb.f_a8 = 0;
        // run 35 M3: the new people of the emulated `Week_end` (three shipped saves) have `+0xA0`, the animation
        // `+0x59`, `+0x4C` and the sprite byte `+0x11` = 0 (the template's values were kept before)
        hb.bits_a0 = 0;
        hb.routes.clear();
        let civ = &mut hb.base;
        civ.seen_by_gang = crate::gang_slots::GangBytes::ZERO;
        civ.f_60 = n.facing;
        civ.street_kind = 0x29;
        // `Civilian_ctor` 0x5D1D20 sets the flag word `+0x64` anew; the template can be waiting at a kerb (bit 0)
        civ.bits_64 = crate::tick::people::flags64_to_saved(0x80018);
        // `Person_init` 0x4A4380: a new route (`Order_ctor` 0x568670, one order serial; run 35 K, emulator serial
        // trace of `Week_end` on the second played week of sadasd.01: 16 new people, 16 serials)
        civ.base.route = Some(formats::save::objects::person::Route { head: crate::tick::people::new_order(&mut w.order_serial), steps: Vec::new() });
        // run 35 M3: the new accountants / lawyers (0x1A / 0x1B) of the emulated `Week_end` hold no route: their
        // inits 0x4BEF00 / 0x75C850 delete it after `HoodBase_init` (run 49 d6); the serial is still taken (the
        // serial goldens of run34_week3 pass)
        if matches!(n.person_type, 0x1A | 0x1B) {
            civ.base.route = None;
        }
        reset_person_ctor_fields(&mut civ.base.anim, &mut civ.base.f_58);
        let a = &mut civ.base.base;
        a.base.kind = n.person_type;
        a.base.f_0c = n.sprite as u16;
        a.base.f_0e = 0;
        a.base.f_0f = 0;
        a.base.f_10 = 0;
        a.base.f_11 = 0;
        a.f_4c = 0;
        a.tick_counter = n.b44;
        a.hostility = crate::gang_slots::GangBytes::from_le_bytes(n.hostility);
        a.fear = crate::gang_slots::GangBytes::from_le_bytes(n.fear);
        a.attitude = crate::gang_slots::GangBytes::from_le_bytes(n.attitude);
        a.face = n.face.0;
        a.face_part = n.face.1;
        a.game_id = n.id as u32;
        a.bits_24b = 0;
        // run 35 M4: the saved bit bytes of `+0x24` / `+0x28` from the init (the template's were kept before; field
        // compare of the emulated `Week_end`, three shipped saves): bytes 0-4 = body bits 0-5, 6-7, 8-10, 11, 12-14,
        // the next ones 0, then `+0x28` bit 0 (sex) and bits 1-4 (name group) at the layout's indices
        let b = &mut a.bits_24.0;
        let body = n.body;
        let (si, gi) = if b.len() == 13 { (11, 12) } else { (10, 11) };
        b.iter_mut().for_each(|x| *x = 0);
        for (i, (sh, mask)) in [(0, 0x3F), (6, 3), (8, 7), (11, 1), (12, 7)].into_iter().enumerate() {
            if let Some(x) = b.get_mut(i) {
                *x = ((body >> sh) & mask) as u8;
            }
        }
        if let Some(x) = b.get_mut(si) {
            *x = n.flags & 1;
        }
        if let Some(x) = b.get_mut(gi) {
            *x = (n.flags >> 1) & 0xF;
        }
        if let Some((hx, hy)) = n.home {
            a.f_3e = crate::map_size::coord_of(hx);
            a.f_3f = crate::map_size::coord_of(hy);
        }
        if let Some((px, py)) = n.pos {
            a.base.pos.x = px;
            a.base.pos.y = py;
            a.base.pos.f_4 = 0x30;
            a.base.pos.f_5 = 0x30;
        }
    }
    let class = match n.person_type {
        0x1A => Class::T1A,
        0x1B => Class::T1B,
        _ => Class::Hood,
    };
    // 0x4BEF00: the accountant's car `+0xAC` = 0 (the template may hold one)
    if let ObjData::T1A(a) = &mut d {
        a.vehicle = None;
    }
    if let ObjData::Hood(h) = &mut d {
        h.skills = n.skills;
        h.weapon = 0;
        h.bits_b8 = 0;
    }
    w.add_object(class, d, None)
}

/// The Person constructor's saved fields on a copied template: the animation `+0x59` and the body / weapon byte
/// `+0x58` start at 0 (a template that carries a weapon would otherwise hand it to every new person; Scenario 8
/// week 9: eight new hoods kept the template's 8 where the original saves 0).
fn reset_person_ctor_fields<A: From<u8>, B: From<u8>>(anim: &mut A, f_58: &mut B) {
    *anim = A::from(0);
    *f_58 = B::from(0);
}

/// Clears Type1A_ctor 0x4BED80's history ring and state fields on a copied template.
fn clear_new_accountant_state(history: &mut [u8; 64], index: &mut u8, last_order_week: &mut u32, keeps_cut: &mut u8) {
    *history = [0; 64];
    *index = 0;
    *last_order_week = 0;
    *keeps_cut = 0;
}

/// Initializes the two fields of a new type 0x1B that must not inherit its template's bribe/order state.
fn clear_new_lawyer_bribes(f_124: &mut u32, pairs: &mut Vec<formats::save::objects::person::Type1BPair>) {
    *f_124 = 0;
    pairs.clear();
}


#[cfg(test)]
mod new_lawyer_tests {
    use super::*;

    #[test]
    fn new_person_does_not_inherit_the_templates_weapon_byte() {
        let (mut anim, mut f_58) = (5u8, 8u8);
        reset_person_ctor_fields(&mut anim, &mut f_58);
        assert_eq!((anim, f_58), (0, 0));
    }

    #[test]
    fn new_accountant_has_no_inherited_constructor_state() {
        let mut history = [0xE4; 64];
        let mut index = 6;
        let mut last_order_week = 1234;
        let mut keeps_cut = 1;

        clear_new_accountant_state(&mut history, &mut index, &mut last_order_week, &mut keeps_cut);

        assert_eq!(history, [0; 64]);
        assert_eq!((index, last_order_week, keeps_cut), (0, 0, 0));
    }

    #[test]
    fn new_lawyer_has_no_inherited_bribe_pairs() {
        let mut handle = 7;
        let mut pairs = vec![
            formats::save::objects::person::Type1BPair { f_0: 1, f_8: 2 },
            formats::save::objects::person::Type1BPair { f_0: 3, f_8: 4 },
        ];

        clear_new_lawyer_bribes(&mut handle, &mut pairs);

        assert_eq!(handle, 0);
        assert!(pairs.is_empty());
    }
}

fn set_attrs(w: &mut World, o: ObjId, h: [u8; 4], f: [u8; 4]) {
    if let Some(a) = actor_mut(&mut w.obj_mut(o).data) {
        a.hostility = crate::gang_slots::GangBytes::from_le_bytes(h);
        a.fear = crate::gang_slots::GangBytes::from_le_bytes(f);
    }
}

/// Moves a person to the building (virtual `+4` = 0x5D1E50: position (x, y, 0x30, 0x30), `+0x6C` = 0x29) and
/// makes it his home `+0x3E/+0x3F`.
fn house(w: &mut World, occ: &mut Occupants, o: ObjId, x: i16, y: i16) {
    if let Some(hb) = hood_base_mut(&mut w.obj_mut(o).data) {
        hb.base.street_kind = 0x29;
        let a = &mut hb.base.base.base;
        a.base.pos.x = x;
        a.base.pos.y = y;
        a.base.pos.f_4 = 0x30;
        a.base.pos.f_5 = 0x30;
        a.f_3e = crate::map_size::coord_of(x);
        a.f_3f = crate::map_size::coord_of(y);
    }
    occ.move_to(w, o);
}

struct Ctx<'a> {
    kit: PersonKit,
    views: AssetViews<'a>,
    hc: HoodConsts,
}

/// Creates one person of type `t` for the building at (x, y), with the attribute rolls around `bases`.
fn create(w: &mut World, cx: &mut Ctx, occ: &mut Occupants, t: u8, bases: &([u8; 4], [u8; 4]), x: i16, y: i16) -> Result<ObjId, PopulationError> {
    let tmpl = template(w, t).ok_or(PopulationError::NoTemplate(t))?;
    let cg = w.city_rules.hood_table(&w.tables.character_generation);
    let ic = cx.kit.illegal;
    let nick = cx.kit.nicknames;
    let n = {
        let mut pw = cx.kit.person_world(&cx.views);
        hood_init(&mut pw, &cg, &cx.hc, &ic, nick, t, &mut w.rng)
    };
    let o = store(w, &tmpl, &n);
    if n.pos.is_some() {
        occ.move_to(w, o);
    }
    trace("init done", &w.rng);
    let (h, f) = roll_attributes(&mut w.rng, bases);
    trace("attributes done", &w.rng);
    set_attrs(w, o, h, f);
    house(w, occ, o, x, y);
    w.list_add_unique(GameList::MixedA, o);
    Ok(o)
}

/// The 0x1D reuse test of business buildings 0x39 / 0x5B / 0x7C: a hood of type 0x1D in list `+0x124`, not
/// arrested (`+0x84 & 0x80`), whose home tile exists and does not house hoods itself (kind 3 with business 0x39,
/// 0x5B or 0x7C, kind 8 sub-type 2). The gang state is not looked at.
fn idle_1d(w: &World, ti: &TileIndex, o: ObjId) -> bool {
    if type_of(w, o) != 0x1D || state_of(w, o) & 0x80 != 0 {
        return false;
    }
    let a = w.obj(o).data.actor().unwrap();
    let Some(t) = ti.get(w, i32::from(a.f_3e), i32::from(a.f_3f)) else { return false };
    match &t.body {
        TileBody::Kind3 { k3, .. } => !matches!(k3.b_44, 0x39 | 0x5B | 0x7C),
        TileBody::Kind8 { b_44, .. } => *b_44 != 2,
        _ => true,
    }
}

static FIX_GW1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gw1(enabled: bool) {
    FIX_GW1.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

// Keep the original first choice, including recently released staff. Only
// consider a second pass when the game would otherwise create a professional.
fn displaced_staff(kind: u8, wanted: u8, flags: u32, life: u8, housed: bool) -> bool {
    matches!(wanted, 0x1A | 0x1B) && kind == wanted && life == 0 && flags & 0x9F == 0xF && !housed
}

fn staff_fallback(w: &World, ti: &TileIndex, wanted: u8, enabled: bool) -> Option<ObjId> {
    if !enabled || !matches!(wanted, 0x1A | 0x1B) {
        return None;
    }
    // A move updates both coordinates immediately. Never draw someone
    // back out of a staffed building, including one filled earlier this week.
    let housed = |x: i32, y: i32| match ti.get(w, x, y).map(|t| &t.body) {
        Some(TileBody::Kind3 { k3, .. }) => housing(3, k3.b_44).is_some(),
        Some(TileBody::Kind8 { b_44, .. }) => housing(8, *b_44).is_some(),
        None => true,
        _ => false,
    };
    w.lists.mixed_a.iter().copied().find(|&o| {
        let obj = w.obj(o);
        if obj.class.type_id() != Some(wanted) || w.is_removed(o)
            || obj.link("+0x74").and_then(Ref::obj).is_some()
            || obj.link("+0xA4").and_then(Ref::obj).is_some()
        {
            return false;
        }
        let Some(a) = obj.data.actor() else { return false };
        let home = housed(i32::from(a.f_3e), i32::from(a.f_3f));
        let here = housed(i32::from(a.base.pos.x), i32::from(a.base.pos.y));
        displaced_staff(type_of(w, o), wanted, state_of(w, o), life_of(w, o), home || here)
    })
}

#[test]
fn gw1_a_displaced_professional_can_fill_only_one_vacancy() {
    for kind in [0x1A, 0x1B] {
        assert!(displaced_staff(kind, kind, 15, 0, false));
        assert!(!displaced_staff(kind, kind, 15, 0, true));
        assert!(!displaced_staff(kind, kind, 15, 1, false));
        assert!(!displaced_staff(kind, kind, 0x8F, 0, false));
        assert!(!displaced_staff(kind, kind, 1, 0, false));
        assert!(!displaced_staff(kind, kind ^ 1, 15, 0, false));
    }
    assert!(!displaced_staff(0x1D, 0x1D, 15, 0, false));
}

/// The reuse test of the other buildings: type `t`, **not** for hire (`+0x84 & 0x1F != 0xF`), not arrested.
/// (Every person of list `+0x124` in the saves is for hire, so these buildings create new people; a sacked accountant
/// / lawyer keeps his old gang bits (`Accountant_released` 0x4C0A20 / `Lawyer_released` 0x760170) and is taken: run 34
/// U3, emulator, the second played week of Week 25.011, lawyer 0x14D4 moved into a 0x1B building, BUGS.md GW1.)
fn idle_other(w: &World, o: ObjId, t: u8) -> bool {
    let s = state_of(w, o);
    type_of(w, o) == t && s & 0x1F != 0xF && s & 0x80 == 0
}

/// `Population_week` 0x661160 on the World. Errors leave the World partly updated and the generator behind
/// the original's.
pub fn population_week(w: &mut World) -> Result<PopulationWeek, PopulationError> {
    population_week_with(w, false)
}

/// `Population_week` with the G7 fear-source correction; original mode is available via [`population_week`].
pub fn population_week_with(w: &mut World, fix_g7: bool) -> Result<PopulationWeek, PopulationError> {
    let assets = w.assets.clone().ok_or(PopulationError::NoAssets)?;
    let kit = w.person_kit().ok_or(PopulationError::NoAssets)?;
    let mut cx = Ctx { kit, views: assets.views(), hc: hood_consts(w) };
    let mut rep = PopulationWeek::default();
    let res = run(w, &mut cx, &mut rep, fix_g7);
    w.store_person_kit(&cx.kit);
    res.map(|_| rep)
}

fn run(w: &mut World, cx: &mut Ctx, rep: &mut PopulationWeek, fix_g7: bool) -> Result<(), PopulationError> {
    let mut occ = Occupants::new(w);
    pool_refill(w, cx, &mut occ, rep)?;
    let map = w.place_map_shared();
    let streets = Streets(&map);
    let ti = TileIndex::new(w);
    let (tw, th) = (map.tiles_w(), map.tiles_h());
    let owner_attr = |w: &World, r: Ref| -> Option<([u8; 4], [u8; 4])> {
        match r {
            Ref::To(o) => Some(w.obj(o).data.actor().map_or(([0; 4], [0; 4]), |a| (a.hostility.orig4(), a.fear.orig4()))),
            _ => None,
        }
    };
    let links: HashMap<(u32, u8), Ref> = w.tile_links.iter().map(|l| ((l.block, l.tile), l.f_2c)).collect();
    let consts = &w.tables.constants;
    let (hb, hr, fb, fr) = (consts.hood_hostility_base, consts.hood_hostility_range, consts.hood_fear_base, consts.hood_fear_range);
    for x in 0..tw {
        for y in 0..th {
            let Some(t) = ti.get(w, x, y) else { continue };
            // Tile_anchor 0x5C4610 must leave (x, y) unchanged.
            let (kind, business) = match &t.body {
                TileBody::Kind3 { k3, .. } if !linked(t) => (3u8, k3.b_44),
                TileBody::Kind8 { b_44, .. } => {
                    if kind8_anchor(w, &ti, &streets, x, y, *b_44) != (x, y) {
                        continue;
                    }
                    (8u8, *b_44)
                }
                _ => continue,
            };
            rep.visited.push((x as i16, y as i16, kind, business, w.rng.seed));
            // the building owner: virtual +0xA8 = +0x2C (kind 8: of its anchor, which is this tile)
            let owner = ti.key(x, y).and_then(|k| links.get(&k).copied()).and_then(|r| owner_attr(w, r));
            let bases = crate::population::attribute_bases_with(&mut w.rng, owner, (hb, hr), (fb, fr), fix_g7);
            let Some((need, t)) = housing(kind, business) else { continue };
            let (bx, by) = (x as i16, y as i16);
            if !building_enterable(&mut w.rng, &streets, bx, by) {
                continue;
            }
            rep.buildings += 1;
            trace("residents", &w.rng);
            let have = residents(w, &mut occ, bx, by, rep);
            for _ in have..need {
                let found = if t == 0x1D && kind == 3 {
                    w.lists.mixed_a.iter().copied().find(|&o| idle_1d(w, &ti, o))
                } else {
                    w.lists.mixed_a.iter().copied().find(|&o| idle_other(w, o, t))
                        .or_else(|| staff_fallback(w, &ti, t, FIX_GW1.load(std::sync::atomic::Ordering::Relaxed)))
                };
                match found {
                    Some(o) => {
                        if let Some(hb) = hood_base_mut(&mut w.obj_mut(o).data) {
                            hb.flags = (hb.flags & !0x10) | 0xF;
                        }
                        house(w, &mut occ, o, bx, by);
                        trace("reuse", &w.rng);
                        rep.reused += 1;
                    }
                    None => {
                        trace("create", &w.rng);
                        create(w, cx, &mut occ, t, &bases, bx, by)?;
                        rep.created[match t {
                            0x1A => 0,
                            0x1B => 1,
                            _ => 2,
                        }] += 1;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Step 1: `10 − count(+0x64)` times, `start = rand() % N` (N = game `+0x25E0`, the `Hoods.txt` records) and the
/// first record from there on (cyclic: record `(start + k) % N` for k = 0..N, 22-byte records from game `+0x25E4`;
/// disassembly 0x6611CE..0x6611F0, run 49 d6) whose used byte is 0 becomes a new hood
/// (`Hood_from_record` 0x6A24C0), appended to `+0x64` unless present.
fn pool_refill(w: &mut World, cx: &mut Ctx, occ: &mut Occupants, rep: &mut PopulationWeek) -> Result<(), PopulationError> {
    let missing = 10 - w.lists.hoods.len() as i32;
    let n = w.tables.hoods.len() as i32;
    for _ in 0..missing {
        let start = w.rng.below(n.max(1));
        let Some(k) = (0..n).map(|k| ((start + k) % n) as usize).find(|&k| w.names_used.tail.get(k).copied().unwrap_or(1) == 0) else {
            continue;
        };
        let o = hood_from_record(w, cx, occ, k)?;
        w.list_add_unique(GameList::Hoods, o);
        rep.pool_added += 1;
    }
    Ok(())
}

/// A new plain Hood 0x1D (`Hood_ctor` 0x6F1AC0 + virtual `+0x0C` `Hood_init` 0x6F1BE0, as [`hood_init`]), in no
/// game list and on no tile (the new recruit of `Gang_week_update`, `sim::gang_week_update::new_recruit`).
pub(crate) fn new_hood(w: &mut World) -> Result<ObjId, PopulationError> {
    let assets = w.assets.clone().ok_or(PopulationError::NoAssets)?;
    let kit = w.person_kit().ok_or(PopulationError::NoAssets)?;
    let mut cx = Ctx { kit, views: assets.views(), hc: hood_consts(w) };
    let tmpl = template(w, 0x1D).ok_or(PopulationError::NoTemplate(0x1D))?;
    let cg = w.city_rules.hood_table(&w.tables.character_generation);
    let (ic, nick) = (cx.kit.illegal, cx.kit.nicknames);
    let n = {
        let mut pw = cx.kit.person_world(&cx.views);
        hood_init(&mut pw, &cg, &cx.hc, &ic, nick, 0x1D, &mut w.rng)
    };
    let o = store(w, &tmpl, &n);
    w.store_person_kit(&cx.kit);
    Ok(o)
}

/// `Hood_from_record` 0x6A24C0: a new Hood 0x1D (init as [`hood_init`]) with the record's gender, intelligence,
/// skills, name group, names, nickname and face parts; hostility, fear and loyalty 0x80; flag `+0x84 |=
/// 0x400000`; the record is marked used.
fn hood_from_record(w: &mut World, cx: &mut Ctx, occ: &mut Occupants, k: usize) -> Result<ObjId, PopulationError> {
    let tmpl = template(w, 0x1D).ok_or(PopulationError::NoTemplate(0x1D))?;
    let cg = w.city_rules.hood_table(&w.tables.character_generation);
    let ic = cx.kit.illegal;
    let nick = cx.kit.nicknames;
    let mut n = {
        let mut pw = cx.kit.person_world(&cx.views);
        hood_init(&mut pw, &cg, &cx.hc, &ic, nick, 0x1D, &mut w.rng)
    };
    let r = &w.tables.hoods[k];
    n.flags = (n.flags & !0x1F) | (r.gender & 1) | (r.ethnic_group & 0xF) << 1;
    n.intelligence = r.intelligence;
    n.skills = r.skills;
    n.face = (r.first_name, r.second_name);
    n.nickname = r.nickname;
    n.body = (n.body & !0x7FFF)
        | u32::from(r.head & 0x3F)
        | u32::from(r.hair & 3) << 6
        | u32::from(r.eyes & 7) << 8
        | u32::from(r.nose & 1) << 11
        | u32::from(r.mouth & 7) << 12;
    n.hostility = [0x80; 4];
    n.fear = [0x80; 4];
    n.loyalty = 0x80;
    let o = store(w, &tmpl, &n);
    if let Some(hb) = hood_base_mut(&mut w.obj_mut(o).data) {
        hb.flags |= 0x40_0000;
    }
    if n.pos.is_some() {
        occ.move_to(w, o);
    }
    if let Some(b) = w.names_used.tail.get_mut(k) {
        *b = 1;
    }
    Ok(o)
}

/// The anchors of the kind-8 buildings (`Tile_anchor` 0x5C4610 → `Kind8_anchor` 0x5C4A60) for a whole map, for
/// other weekly steps that visit building anchors (the police's business records).
/// Run 82 s: no tile index any more ([`kind8_anchor`] never read it; building one cost ≈ 1 ms on a Huge city, once
/// per `Gang_ai_meetings` spread: 90 ms per Huge week turn).
pub struct Kind8Anchors {
    map: std::sync::Arc<Map>,
}

impl Kind8Anchors {
    pub fn new(w: &World) -> Kind8Anchors {
        Kind8Anchors { map: w.place_map_shared() }
    }
    /// The place map (with the door table when the World has assets).
    pub fn map(&self) -> &Map {
        &self.map
    }
    /// The anchor of the kind-8 tile at (x, y) with sub-type `sub`.
    pub fn anchor(&self, w: &World, x: i32, y: i32, sub: u8) -> (i32, i32) {
        crate::path::kind8_anchor(&self.map, x, y, sub)
    }
}

#[cfg(test)]
mod new_hood_tests {
    use super::*;

    /// A new hood has not been attacked by any gang (0x460120 sets `+0xA8` to 0), whatever the template went through.
    #[test]
    fn a_new_hood_starts_without_attack_counts() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.list(crate::world::GameList::Hoods).iter().copied().find(|&id| matches!(w.obj(id).data, ObjData::Hood(_))).unwrap();
        let mut tmpl = w.obj(id).data.clone();
        hood_base_mut(&mut tmpl).unwrap().f_a8 = 0b0111;
        let o = store(&mut w, &tmpl, &NewHood { person_type: 0x1D, id: 1, ..Default::default() });
        assert_eq!(w.obj(o).data.hood_base().unwrap().f_a8, 0);
    }

    /// `Civilian_ctor` 0x5D1D20 sets a new person's flag word anew: nothing of the person whose data the port copies.
    #[test]
    fn a_new_hood_does_not_wait_at_the_templates_kerb() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let id = w.list(crate::world::GameList::Hoods).iter().copied().find(|&id| matches!(w.obj(id).data, ObjData::Hood(_))).expect("a free hood");
        let mut tmpl = w.obj(id).data.clone();
        let new = NewHood { person_type: 0x1D, id: 1, ..Default::default() };
        let made = |w: &mut World, tmpl: &ObjData| {
            let o = store(w, tmpl, &new);
            w.obj(o).data.civilian().unwrap().bits_64
        };
        tmpl.civilian_mut().unwrap().bits_64 = crate::tick::people::flags64_to_saved(0);
        let a = made(&mut w, &tmpl);
        tmpl.civilian_mut().unwrap().bits_64 = crate::tick::people::flags64_to_saved(0xFFFF_FFFF);
        assert_eq!(made(&mut w, &tmpl), a);
        assert_eq!(a, crate::tick::people::flags64_to_saved(0x80018));
    }
}
#[test]
fn gw1_moves_an_available_worker_once() {
    let Ok(dir) = formats::GameDir::locate(&[]) else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    let ti = TileIndex::new(&w);
    let mut occ = Occupants::new(&w);
    let Some(id) = w.lists.mixed_a.iter().copied().find(|&o| matches!(type_of(&w, o), 0x1A | 0x1B)) else { return };
    let kind = type_of(&w, id);
    let mut workplace = None;
    let mut outside = None;
    for (i, slot) in ti.at.iter().enumerate() {
        if slot.is_none() { continue; }
        let x = i as i32 % ti.w;
        let y = i as i32 / ti.w;
        match &ti.get(&w, x, y).unwrap().body {
            TileBody::Kind3 { k3, .. } if housing(3, k3.b_44).is_some_and(|(_, k)| k == kind) => workplace = Some((x, y)),
            TileBody::Kind3 { .. } | TileBody::Kind8 { .. } => {}
            _ => outside = Some((x, y)),
        }
    }
    let (Some((x, y)), Some((bx, by))) = (outside, workplace) else { return };
    w.lists.mixed_a = vec![id];
    let obj = w.obj_mut(id);
    obj.links.retain(|l| !matches!(l.field, "+0x74" | "+0xA4"));
    hood_base_mut(&mut obj.data).unwrap().flags = 15;
    actor_mut(&mut obj.data).unwrap().bits_24b = 0;
    house(&mut w, &mut occ, id, x as i16, y as i16);
    assert_eq!(staff_fallback(&w, &ti, kind, false), None);
    assert_eq!(staff_fallback(&w, &ti, kind, true), Some(id));
    house(&mut w, &mut occ, id, bx as i16, by as i16);
    assert_eq!(staff_fallback(&w, &ti, kind, true), None);
}
