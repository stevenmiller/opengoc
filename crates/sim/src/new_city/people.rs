// SPDX-License-Identifier: GPL-3.0-or-later
//! Steps 13-18 of `Game_new_city` 0x654C50 (between the start vehicles 0x53B0A0 and the HQ pass 0x6566A0) as one
//! library call: the people the original creates before the gangs have HQs, with their init records. Draw-exact on
//! seed 1 against the emulated `Game_new_city` (test `new_city_people`, which checks the end seed and every step's
//! draw count of `tests/newcity_steps/seed1.txt`).
//!
//! Only the records the init functions return are kept; the police chief / policemen, the FBI head / agents and the
//! four Person18s (`steps::police_chief_init`, `fbi_head_init`, `person18_init`) return nothing yet, so they are
//! draws only (`TODO`: their objects for the World).

use crate::judge::{court_person_init, JudgeConsts, Person15Init};
use crate::person::{civilian_init, hoodbase_init, CivilianInit, HoodBaseInit, IllegalConsts, PersonWorld};
use crate::regroup::{person19_init, Person19Init};
use crate::rng::GameRng;
use crate::tick::run::birds::Flock;
use formats::tables::constants::Constants;

use super::steps::{mayor_init, spawn_birds, MayorInit};


/// What steps 13-18 create, in creation order per kind.
#[derive(Debug, Clone, Default)]
pub struct People {
    /// Step 13: 4 Person23 groups, `Group23_regroup_home` 0x6EFA50 each = leader + 8 members (36 `Person19_init`).
    pub groups: Vec<Person19Init>,
    /// Step 14: 50 bird flocks (`spawn_birds`, frames not read here: 0).
    pub birds: Vec<Flock>,
    /// Step 15: `Constants.civilians` civilians (type 0x10).
    pub civilians: Vec<CivilianInit>,
    /// Step 16a: `Court_staff_top_up` 0x663080 from empty lists: judges (0x15), then attorneys (0x16) with their
    /// extra `+0x70` draw (second field).
    pub judges: Vec<Person15Init>,
    pub attorneys: Vec<(Person15Init, u8)>,
    /// Step 16b: the mayor (type 0x20).
    pub mayor: MayorInit,
    /// Step 16c: the `Constants.police` policemen of the chief (`Civilian_init` part; moved to the police HQ).
    pub policemen: Vec<CivilianInit>,
    /// Step 16c: the same policemen with everything `Policeman_init` decides (run 35 K, for `police::place_police`).
    pub policemen_full: Vec<super::steps::PolicemanInit>,
    /// Step 16c: the chief's `Civilian_init` result, face/body rerolls, and own hostility/fear.
    pub chief: super::steps::PoliceChiefInit,
    /// Step 16d: the `Constants.fbi_agents` agents of the FBI head (`Civilian_init` part; moved to the head).
    pub agents: Vec<CivilianInit>,
    /// The FBI byte `+4` (`fbi_head_init`: `rand() % 80 - 0x80`).
    pub fbi_b4: u8,
    /// Step 16d: the FBI head and his agents with their values (run 33 C, [`super::steps::fbi_head_init_full`]).
    pub fbi: super::steps::FbiInit,
    /// Step 17: the four Person18 (type 0x18) of gang 0..3 ([`super::steps::person18_init`]).
    pub person18: Vec<Person15Init>,
    /// Step 18: `Gang_ctor` 0x6CAB20 profile draw of gang 0..3 (Fan: of every gang slot, run 82 y).
    pub profiles: Vec<u8>,
    /// Step 18: `Gang_init` 0x6CBE10 = `HoodBase_init` type 0x1E, hostility floor 0x6A, of gang 0..3.
    pub gangs: Vec<HoodBaseInit>,
}

/// Steps 13-18 in the original order: groups, birds, civilians, court staff, mayor, police chief (type bytes
/// 0x21 / 0x10), FBI head (0x22 / 0x10), 4 x Person18 (0x18), 4 gang profiles, 4 gang inits. The generator is
/// left where the HQ pass ([`super::start::hq_pass`]) starts. `settings`: `GangIsAi` per gang and game `+0x25BD`
/// (Opponents), read by the mayor, the police chief (and his policemen's stats), the FBI agents' stats and the gang
/// profiles (run 20; before, a fixed 1 for the stats / profiles and 0 for the chief).
pub fn people(
    pw: &mut PersonWorld,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    settings: &super::build::NewGameSettings,
    rng: &mut GameRng,
) -> People {
    people_with(pw, k, ic, nicknames, settings, 0, rng)
}

/// [`people`] with the birds' frame count `frames(0x14, 0, 0)` of the vehicle sprite table (0: no table, frame 0 as
/// the emulator without it; run 32 I).
pub fn people_with(
    pw: &mut PersonWorld,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    settings: &super::build::NewGameSettings,
    bird_frames: u8,
    rng: &mut GameRng,
) -> People {
    let (ai, level) = (settings.ai, settings.opponents);
    let mut out = People::default();
    // the group members' squeal base is the reporter's constant, as the weekly's re-grouping uses it
    // (`regroup::person19_init` callers); the build passed 0, which left their stored attitude 56 high (measured on
    // the emulated seed-1 city: the members' attitudes differed by exactly 56 per gang)
    // the rolls use `GangIsAi` (`+0x5FC + g`) and game `+0x25BD` (Opponents) as `person19_gang_rolls` does: a human
    // gang at Opponents 1 rolls `0x78 + (r & 31)` where an AI gang rolls `0x76 + (r & 31)`, i.e. the port's fixed
    // `[true; 4], 0` left gang 0's hostility 2 low (and its attitude with it) on every group person and leader
    // (emulated seed 1: 133 against 131, 140 / 138, ...; the draws are the same 8 per person either way)
    for _ in 0..4 * 9 {
        out.groups.push(person19_init(pw, ai, level, k.reporter_squeal_base, rng));
    }
    out.birds = spawn_birds(rng, 50, &|_, _, _| bird_frames);
    for _ in 0..k.civilians {
        out.civilians.push(civilian_init(pw, 0x10, rng));
    }
    let (jc, ac) = (JudgeConsts::from_tables(k), JudgeConsts::attorney_from_tables(k));
    for _ in 0..k.judges {
        out.judges.push(court_person_init(pw, 0x15, &jc, rng));
    }
    for _ in 0..k.attorneys {
        let p = court_person_init(pw, 0x16, &ac, rng);
        out.attorneys.push((p, crate::judge::attorney_f70(rng)));
    }
    out.mayor = mayor_init(pw, k, ai, level, rng);
    (out.policemen_full, out.chief) = super::steps::police_chief_init_complete(pw, k, 0x21, 0x10, ai, level, rng);
    out.policemen = out.policemen_full.iter().map(|p| p.civilian.clone()).collect();
    let fbi = super::steps::fbi_head_init_full(pw, k, 0x22, 0x10, level, rng);
    out.agents = fbi.agents.iter().map(|a| a.0.civilian.clone()).collect();
    out.fbi_b4 = fbi.b4;
    out.fbi = fbi;
    for _ in 0..4 {
        out.person18.push(super::steps::person18_init_with(pw, 0x18, ai, level, rng));
    }
    // Fan (run 81 f): each gang slot's own difficulty, the same one draw per slot (`gang_difficulty`)
    let n = settings.gang_slots();
    for slot in 0..n {
        out.profiles.push(crate::succession::gang_profile(crate::gang_difficulty::level_in(&settings.gang_difficulty, slot, level), rng));
    }
    for _ in 0..n {
        out.gangs.push(hoodbase_init(pw, 0x1E, ic, nicknames, Some(0x6A), |_, _, _| 0, rng));
    }
    out
}

/// Stand-ins for the people of steps 16b-16d that become building controllers (`owners::people_sites`): the mayor
/// (type 0x20, with the hostility / fear of its init), the police chief (0x21) and the FBI head (0x22) (the four
/// Person18 (0x18) are real objects since run 33 C), as Actor objects on their tiles (not in a list), made the tiles' controllers with
/// [`super::owners::set_person_controller`]. `Population_week` only asks whether a building has a controller (no
/// attribute draws then) and reads its hostility bytes. `TODO`: the real objects (classes 0x20-0x22 / 0x18 with
/// their lists and fields); call after [`super::owners::place_owners`] (which rebuilds the tile links).
pub fn place_site_people(
    w: &mut crate::world::World,
    proto: &formats::save::objects::person::Actor,
    sites: &super::owners::PeopleSites,
    mayor: &MayorInit,
    ids: &[i32; 2],
) -> Vec<crate::world::ObjId> {
    use crate::world::{Class, ObjData};
    // the mayor is a real object: populate::place_mayor (run 33 C)
    let list: Vec<((i32, i32), u8)> = vec![(sites.chief, 0x21), (sites.fbi_head, 0x22)];
    // the four Person18 are real objects: populate::place_person18 (run 33 C)
    let mut out = vec![];
    for (pos, kind) in list {
        let mut a = super::owners::blank_actor(proto);
        a.base.kind = kind;
        a.base.pos.x = pos.0 as i16;
        a.base.pos.y = pos.1 as i16;
        a.f_3e = w.coord(i32::from(pos.0));
        a.f_3f = w.coord(i32::from(pos.1));
        if kind == 0x20 {
            a.hostility = crate::gang_slots::GangBytes::from_le_bytes(mayor.hostility);
            a.fear = crate::gang_slots::GangBytes::from_le_bytes(mayor.fear);
            a.attitude = crate::gang_slots::GangBytes::from_le_bytes(mayor.attitude);
        }
        a.game_id = ids[out.len()] as u32;
        let id = w.add_object(Class::Actor, ObjData::Actor(Box::new(a)), None);
        super::owners::set_person_controller(w, pos, id);
        out.push(id);
    }
    w.reindex();
    out
}

/// One gang's start of `Gang_new_city_members` 0x6CC190 (called for gang 0..3 after `Population_week` with
/// `n = +0x25C4 − 1`, the set-up's hoods clamped to 2..=50; [`start_member_arg`]).
#[derive(Debug, Clone, Default)]
pub struct GangMembers {
    /// `Constants.start_vehicles` cars (`Car0D_ctor` 0x5FA0D0: the `Vehicle_ctor` colour draw `rand() & 0xF`;
    /// `Car0D_set_model(0)`; virtual `+0x3C` = `Vehicle_place_at` 0x614E10 at the gang's `+0x2D0`, `+0x60` bit 7
    /// draw). The cars themselves are objects of the World, made by the build's car hook of [`gang_members`].
    pub car_colours: Vec<u8>,
    /// The boss (Hood1F, `Hood1F_ctor` + virtual `+0x0C` 0x4C3D60 = [`super::hq::hood_init`] type 0x1F), then
    /// `+0x28 &= ~1`, `Body_reroll`, `Name_pick`, `+0x9C = (rand() & 0x7F) + 0x40` and the fixed skills.
    pub boss: super::hq::HoodInit,
    /// The second member (Hood 0x1D, virtual `+0x0C` 0x6F1BE0), same sequence; `+0xC0` = the boss.
    pub second: super::hq::HoodInit,
    /// The `n − 2` further hoods (Hood 0x1D): `Hood_init_type` 0x6F1CD0 with the generation types of
    /// [`TYPED_HOODS`] for the first seven, then virtual `+0x0C` (`Hood_init`, random type); no sex clear, body
    /// re-roll, name pick or loyalty draw after it; `+0xBC` = `+0xC0` = 0.
    pub hoods: Vec<super::hq::HoodInit>,
    /// The generator seed after this gang's call.
    pub seed_after: u32,
}

/// The fixed intelligence `+0x80` and skills `+0xAC..+0xB5` of 0x6CC190's boss (Hood1F, the gang's first
/// lieutenant, list `+0xFC`) and second (Hood 0x1D under him).
pub const BOSS_INTELLIGENCE: u8 = 0xA0;
pub const BOSS_SKILLS: [u8; 10] = [8, 0x14, 0x14, 4, 0x23, 0xC, 0x14, 0x20, 0x20, 0x28];
pub const SECOND_INTELLIGENCE: u8 = 0x70;
pub const SECOND_SKILLS: [u8; 10] = [0xC, 0x20, 0x20, 4, 0xC, 0xC, 0x28, 0x14, 0x14, 0xC];

/// The wage bill `+0x4FC` (`Gang_wage_bill` 0x6D3B20) of new-city gang `g` at its first week end: every member was
/// hired by `Gang_add_member` 0x6D8D10 with wage `+0x7E` = demand (`HoodBase_set_demand` 0x460A20 =
/// [`crate::hoods::wage_demand`] with the attitudes towards `g` at that time) and nothing changes the wage before
/// `Gang_pay_wages`: the HQ lieutenant (type 0x1C, 50 base; `lieutenant` = its record), the boss (0x1F, 100), the
/// second and the hoods (0x1D, 50). Run 29: 1280 / 1309 / 1387 / 1305 = EmuNewCity5/6 set1 `+0x4FC`.
pub fn start_wage_bill(m: &GangMembers, lieutenant: &super::hq::HoodInit, g: usize) -> i32 {
    use crate::hoods::{wage_demand, Abilities, HoodClass, WageInputs};
    let d = |class, p: &super::hq::HoodInit| {
        wage_demand(&WageInputs {
            class,
            abilities: Abilities { intelligence: p.intelligence, skills: Some(p.skills) },
            hostility: p.hostility[g & 3],
            fear: p.fear[g & 3],
        })
    };
    d(HoodClass::Gangster, lieutenant)
        + d(HoodClass::Lieutenant, &m.boss)
        + d(HoodClass::Hood, &m.second)
        + m.hoods.iter().map(|h| d(HoodClass::Hood, h)).sum::<i32>()
}

/// The `Character Generation` types of the third, fourth, ... member of 0x6CC190 (switch on the loop index; from
/// the eighth on `Hood_init`'s random type).
pub const TYPED_HOODS: [usize; 7] = [10, 9, 6, 9, 7, 0x10, 5];

/// The argument `n` of 0x6CC190: game `+0x25C4` (the set-up's starting hoods, launch dword 7) clamped to 2..=50
/// by `Game_new_city` (written back), minus 1. The gang then has `max(n, 2)` members besides its boss object.
pub fn start_member_arg(hoods: i32) -> i32 {
    hoods.clamp(2, 50) - 1
}

/// A gang member of 0x6CC190: `hood_init(type)`, sex cleared, body re-roll (sex 0), name pick, loyalty draw (the
/// same sequence as the HQ pass's lieutenant, [`super::hq::lieutenant_init`]).
fn member(
    pw: &mut PersonWorld,
    cg: &formats::tables::hoods::CharacterGeneration,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    person_type: u8,
    rng: &mut GameRng,
) -> super::hq::HoodInit {
    let mut n = super::hq::hood_init(pw, cg, k, ic, nicknames, person_type, rng);
    n.flags &= !1;
    let kind = n.flags >> 1;
    let (body, sprite) = crate::person::body_reroll(&pw.bodies, &pw.sprites, kind, false, person_type, rng);
    n.body = body;
    n.sprite = sprite;
    n.face = crate::new_business::face_pick(&mut pw.faces[(kind & 0xF) as usize], false, rng);
    n.loyalty = ((rng.next() & 0x7F) + 0x40) as u8;
    n
}

/// `Gang_new_city_members` 0x6CC190 for gang 0..3 with argument `n` ([`start_member_arg`]): the start cars, the
/// boss (0x1F) and the second (0x1D), then `n − 2` hoods (`Hood_init_type` [`TYPED_HOODS`], then `Hood_init`).
/// Always `Some` (run 26: the typed hoods are ported; `n = 1` and `n = 2` give the same two members).
#[allow(clippy::too_many_arguments)]
pub fn gang_members(
    pw: &mut PersonWorld,
    cg: &formats::tables::hoods::CharacterGeneration,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    n: i32,
    rng: &mut GameRng,
    car: &mut dyn FnMut(usize, &mut PersonWorld, &mut GameRng) -> Option<u8>,
) -> Option<[GangMembers; 4]> {
    gang_members_n(pw, cg, k, ic, nicknames, n, 4, rng, car)?.try_into().ok()
}

/// [`gang_members`] for `gangs` gang slots (run 82 y; gangs 4.. after gang 3, as the original's four in order).
#[allow(clippy::too_many_arguments)]
pub fn gang_members_n(
    pw: &mut PersonWorld,
    cg: &formats::tables::hoods::CharacterGeneration,
    k: &Constants,
    ic: &IllegalConsts,
    nicknames: i32,
    n: i32,
    gangs: usize,
    rng: &mut GameRng,
    car: &mut dyn FnMut(usize, &mut PersonWorld, &mut GameRng) -> Option<u8>,
) -> Option<Vec<GangMembers>> {
    let mut one = |gang: usize, pw: &mut PersonWorld, rng: &mut GameRng| {
        let mut g = GangMembers::default();
        for _ in 0..k.start_vehicles {
            // the car object (`car(gang)`: colour, placement, `+0x60` bit 7), or its two draws without one
            match car(gang, pw, rng) {
                Some(c) => g.car_colours.push(c),
                None => {
                    g.car_colours.push((rng.next() & 0xF) as u8);
                    rng.next();
                }
            }
        }
        // after each init (no draws): vt `+0x68(i, 0x80)` hostility and `Actor_set_gang_attr2(i, 0x80)` fear with
        // `i` = the car loop's counter (`max(start_vehicles, 0)`), not the gang index (original quirk, disassembly
        // 0x6CC4A6..0x6CC5F0); then the fixed intelligence and skills
        let i = k.start_vehicles.max(0) as usize;
        g.boss = member(pw, cg, k, ic, nicknames, 0x1F, rng);
        g.second = member(pw, cg, k, ic, nicknames, 0x1D, rng);
        for (m, int, skills) in [(&mut g.boss, BOSS_INTELLIGENCE, BOSS_SKILLS), (&mut g.second, SECOND_INTELLIGENCE, SECOND_SKILLS)] {
            if i < 4 {
                m.hostility[i] = 0x80;
                m.fear[i] = 0x80;
            } // not reachable with the shipped data: Constants.txt start_vehicles = 1 (i >= 4 would write past the
              // four attitude bytes in the original)
            m.intelligence = int;
            m.skills = skills;
        }
        for i in 0..(n - 2).max(0) as usize {
            let t = TYPED_HOODS.get(i).copied();
            g.hoods.push(super::hq::hood_init_type(pw, cg, k, ic, nicknames, 0x1D, t, rng));
        }
        g.seed_after = rng.seed;
        g
    };
    Some((0..gangs).map(|g| one(g, pw, rng)).collect())
}
