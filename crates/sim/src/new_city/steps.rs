// SPDX-License-Identifier: GPL-3.0-or-later
//! `Game_new_city` 0x654C50 after `Economy_new` (docs/systems/new_city.md "Steps 10–22", run 10): the object
//! set-up steps that only need the block plan. Each is draw-exact against the whole emulated `Game_new_city` of
//! seed 1 (`tests/newcity_steps/seed1.txt`, test `new_city_steps`). The objects are returned as plain records;
//! putting them into a `World` is `TODO` (no `World` is built from a new city yet).

use crate::behaviour::Pos;
use crate::rng::GameRng;
use crate::tick::run::birds::{respawn, Bird, Flock};

use super::CityPlan;

/// One tram (type 0x08, `Tram08_ctor` 0x620D80, 0x188 bytes) as `City_spawn_trams` 0x53A520 starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TramStart {
    /// `+0x184`: the avenue index 0..3 (rows and columns both count 0..3).
    pub line: u8,
    /// The line queue it joins: game `+0x2E0 + 0x44·queue` (column avenue i → i, row avenue i → 4 + i).
    pub queue: u8,
    /// Start position (vtable `+0x30`).
    pub pos: Pos,
    /// `+0x6C` / `+0x70`: direction along x / y (−1, 0, 1); `+0x64` (rows) or `+0x68` (columns) = 0x10000.
    pub dx: i8,
    pub dy: i8,
    /// The way-point at the front of its queue `+0x114` (kind 0, straight): the far map edge (`5w` / `5h` or −1),
    /// sub-tile (`+6`, `+7`); a kind-3 way-point follows it.
    pub target: Pos,
    /// `Vehicle_ctor` 0x60FCA0: `rand() & 0xF` → bits 3–6 of `+0x54` (colour).
    pub colour: u8,
}

/// `City_spawn_trams` 0x53A520: 64 trams, 4 per direction on each tram avenue, 40 / 32 tiles apart (`w` / `h`
/// tiles, first at `w / 2` / `h / 2`). Rows (`+0x430`) first: per row avenue i, 4 eastbound (y = `5·row + 2`,
/// sub (0x30, 0x48), target x = `5w`) then 4 westbound (sub (0x30, 0x18), target x = −1); then per column avenue
/// i 4 southbound (x = `5·col + 2`, sub (0x18, 0x30), target y = `5h`) and 4 northbound (sub (0x48, 0x30), target
/// y = −1). One draw each (the `Vehicle_ctor` colour).
///
/// Run 82 f (owner answer Q2, "trams per avenue"): on a large city each avenue keeps the original's spacing, so a
/// longer avenue gets more trams: `4 × (w / 40)` per direction on a row avenue at `20 + 40k`, `4 × (h / 32)` on a
/// column avenue at `16 + 32k` (Huge: 8 per direction, 6 + 6 avenues = 192 trams). A city that is not large keeps
/// the original's 4 at `w / 2 + k·w` / `h / 2 + k·h`.
pub fn spawn_trams(rng: &mut GameRng, p: &CityPlan) -> Vec<TramStart> {
    let mut out = Vec::with_capacity(64);
    let (w, h) = (p.w as i16, p.h as i16);
    let large = crate::map_size::MapSize::new(p.w as u32, p.h as u32).is_large();
    let orig = crate::map_size::MapSize::ORIGINAL;
    // (trams per direction, spacing in tiles) of a row / column avenue
    let (row_n, row_step) = if large { (4 * (w / orig.blocks_w as i16).max(1), orig.blocks_w as i16) } else { (4, w) };
    let (col_n, col_step) = if large { (4 * (h / orig.blocks_h as i16).max(1), orig.blocks_h as i16) } else { (4, h) };
    for (i, &row) in p.tram_rows.iter().enumerate() {
        let y = row as i16 * 5 + 2;
        for (dx, sy, tx) in [(1i8, 0x48i8, w * 5), (-1, 0x18, -1)] {
            for k in 0..row_n {
                let colour = (rng.next() & 0xF) as u8;
                out.push(TramStart {
                    line: i as u8,
                    queue: (p.tram_rows.len() + i) as u8,
                    pos: Pos { x: row_step / 2 + k * row_step, y, sx: 0x30, sy },
                    dx,
                    dy: 0,
                    target: Pos { x: tx, y, sx: 0x30, sy },
                    colour,
                });
            }
        }
    }
    for (i, &col) in p.tram_cols.iter().enumerate() {
        let x = col as i16 * 5 + 2;
        for (dy, sx, ty) in [(1i8, 0x18i8, h * 5), (-1, 0x48, -1)] {
            for k in 0..col_n {
                let colour = (rng.next() & 0xF) as u8;
                out.push(TramStart {
                    line: i as u8,
                    queue: i as u8,
                    pos: Pos { x, y: col_step / 2 + k * col_step, sx, sy: 0x30 },
                    dx: 0,
                    dy,
                    target: Pos { x, y: ty, sx, sy: 0x30 },
                    colour,
                });
            }
        }
    }
    out
}

/// Block types counted by `City_spawn_vehicles` 0x53B0A0 (switch on `+0x64`).
pub fn counts_for_vehicles(kind: u32) -> bool {
    matches!(kind, 1..=4 | 6..=0x12 | 0x27 | 0x2A..=0x39)
}

/// `City_spawn_vehicles` 0x53B0A0(150): the number of start vehicles, (counted blocks) / 5, at most 150. Each one
/// then draws `rand()` (even: truck 0x0C, list game `+0x23C`; odd: car 0x0D), `Pos_random_vehicle_destination` 0x606AF0(none),
/// `Building_street_door`, `Pos_lane_spot` and its constructor: that part needs the tile map (`TODO`).
/// Run 82 f: a large city's cap is `MapSize::start_vehicle_cap` (600 on Huge, owner answer Q2).
pub fn start_vehicle_count(p: &CityPlan) -> usize {
    let cap = crate::map_size::MapSize::new(p.w as u32, p.h as u32).start_vehicle_cap();
    (p.blocks.iter().filter(|b| counts_for_vehicles(b.kind)).count() / 5).min(cap)
}

/// A new bird (`Bird_ctor` 0x6240C0 or a follower made by 0x624220): sprite 0x14, kind byte 6, `+0x20` = 1,
/// `+0x20` (wobble velocity) = 1, frame `rand() % frames(0x14, 0, 0)` (the sprite table game `+0x940`; 0 frames → frame 0, as the emulator,
/// which lacks the table).
fn new_bird(rng: &mut GameRng, frames: &dyn Fn(u16, u8, u8) -> u8) -> Bird {
    let r = rng.next();
    let n = i32::from(frames(0x14, 0, 0));
    Bird {
        pos: Pos { x: 0, y: 0, sx: 0, sy: 0 },
        dir: 0,
        frame: if n > 0 { (r % n) as u8 } else { 0 },
        dir2: 0,
        sprite: 0x14,
        anim: 0,
        wobble: 0,
        wobble_v: 1,
    }
}

/// Step 14: 50 × `Bird_ctor` 0x6240C0 + its init (vtable `+0x0C` = 0x624220, list game `+0xC4`). The init draws
/// `rand() % 3`: 0 → a follower in slot `+0x2C`, 1 → in slot `+0x30`, 2 → both (each a new bird with its own
/// frame draw; its virtual `+0x0C` draws nothing), then `Bird_respawn` 0x624550 (8 draws).
pub fn spawn_birds(rng: &mut GameRng, n: usize, frames: &dyn Fn(u16, u8, u8) -> u8) -> Vec<Flock> {
    (0..n)
        .map(|_| {
            let leader = new_bird(rng, frames);
            let mut f = Flock { leader, dx: 0, dy: 0, followers: [None, None] };
            match rng.next() % 3 {
                0 => f.followers[0] = Some(new_bird(rng, frames)),
                1 => f.followers[1] = Some(new_bird(rng, frames)),
                _ => {
                    f.followers[0] = Some(new_bird(rng, frames));
                    f.followers[1] = Some(new_bird(rng, frames));
                }
            }
            respawn(&mut f, rng);
            f
        })
        .collect()
}

/// What [`mayor_init`] sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MayorInit {
    pub civilian: crate::person::CivilianInit,
    /// `+0x28` bits 0-4 with the sex bit cleared.
    pub flags: u8,
    pub face: (u8, u8),
    pub body: u32,
    pub sprite: i16,
    /// Per gang, after the human-gang adjustment `+0x6C` (`Actor_hostility_add` 0x5A2B10, clamped 0..255).
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    /// The stored attitude `+0x20` (`Actor_set_attitude` of virtual `+0x78` 0x4C31F0 = `hostility − fear +
    /// MAYOR_SQUEAL_BASE` as a byte), computed before the adjustment.
    pub attitude: [u8; 4],
}

/// The mayor (type 0x20, `Type20_ctor` 0x4C2E20, game `+0x2A4`): virtual `+0x0C` of the Civilian part's vtable
/// 0x77EE00 = 0x4C2FD0 (thunk 0x404624), run by `Game_new_city` at 0x655C5A. RNG order: `Civilian_init` 0x5D1FB0
/// (type 0x20); `+0x28 &= ~1`; `Name_pick` (sex 0, 2 draws); `Body_reroll` (6); no draws: position virtual `+4` to
/// the city hall Pos at game `+0x23FC` (and the tile's `+0xAC` when its kind is 8), home `+0x3E/+0x3F` = its low
/// bytes; then `h = MAYOR_HOSTILITY_BASE + rand() % RANGE`, `f = MAYOR_FEAR_BASE + rand() % RANGE` and per gang
/// 0..3: hostility `h - 0x20 + (rand() & 0x3F)` and fear `f - 0x20 + (rand() & 0x3F)`, each clamped to 0..255
/// then `Actor_set_attitude(g, virtual +0x78(g))` and, for a gang with `GangIsAi(g)` 0, `Actor_hostility_add(g, d)`
/// (virtual `+0x6C`, clamped 0..255) with `d` = -0x40 when game `+0x25BD` (`opponents`) is 0 (Passive), +0x40 when
/// it is 2 (Aggressive), nothing otherwise (decompiled 0x4C2FD0, run 20; no draws). 344 draws on seed 1 (emulator;
/// test `new_city_rust_map`).
pub fn mayor_init(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    ai: [bool; 4],
    opponents: u8,
    rng: &mut GameRng,
) -> MayorInit {
    let civilian = crate::person::civilian_init(w, 0x20, rng);
    let flags = civilian.actor.flags & !1;
    let kind = flags >> 1;
    let face = crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x20, rng);
    let h = k.mayor_hostility_base + rng.next() % k.mayor_hostility_range;
    let f = k.mayor_fear_base + rng.next() % k.mayor_fear_range;
    let mut hostility = [0u8; 4];
    let mut fear = [0u8; 4];
    let mut attitude = [0u8; 4];
    for g in 0..4 {
        hostility[g] = (h - 0x20 + (rng.next() & 0x3F)).clamp(0, 255) as u8;
        fear[g] = (f - 0x20 + (rng.next() & 0x3F)).clamp(0, 255) as u8;
        // zero-extended like the chief's call site 0x56D59B: the mayor's 0x4C3137 is `XOR ECX,ECX; MOV CL,AL`
        attitude[g] = hostility[g].wrapping_sub(fear[g]).wrapping_add(k.mayor_squeal_base as u8);
        if !ai[g] {
            hostility[g] = match opponents {
                0 => hostility[g].saturating_sub(0x40),
                2 => hostility[g].saturating_add(0x40),
                _ => hostility[g],
            };
        }
    }
    MayorInit { civilian, flags, face, body, sprite, hostility, fear, attitude }
}

/// `Policeman_init` 0x516240 (Person11 / type 0x11, virtual `+0x0C`) as far as the RNG goes: `Civilian_init`
/// 0x5D1FB0 (person type `civ_type`: the byte `+0x0A` the constructor left, 0x10 from `Civilian_ctor` on seed 1: with 0x11
/// the draws differ; the init sets 0x11 after it); `+0x28 &= ~1`; `Name_pick` (sex 0, 2 draws); `Body_reroll` (type 0x11: 7 draws);
/// `combat::policeman_stats` (3 draws, by difficulty game `+0x25BD`); per gang 0..3 hostility
/// `POLICE_HOSTILITY_BASE + rand() % RANGE` and fear `POLICE_FEAR_BASE + rand() % RANGE`. The values are not stored
/// anywhere yet (`TODO`: a World built from the new city).
pub fn policeman_init(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    difficulty: u8,
    rng: &mut GameRng,
) -> crate::person::CivilianInit {
    policeman_init_full(w, k, civ_type, difficulty, rng).civilian
}

/// What `Policeman_init` 0x516240 leaves in a new policeman besides the `Civilian_init` record (run 35 F, emulator:
/// the five new policemen of the second played week of sadasd.01 dumped at their pool append in `Police_week`).
#[derive(Clone, Debug)]
pub struct PolicemanInit {
    /// The `Civilian_init` record, its hostility / fear replaced by the police ones.
    pub civilian: crate::person::CivilianInit,
    /// `Name_pick` (sex 0): the face `+0x3C` / `+0x3D`.
    pub face: (u8, u8),
    /// `Body_reroll` (sex 0, type 0x11): bits 0-14 of `+0x24` and the sprite `+0x0C` (no facing added).
    pub body: u32,
    pub sprite: i16,
    /// `+0x70` .. `+0x73` (and `+0x58` = the weapon).
    pub stats: crate::combat::LawStats,
}

/// [`policeman_init`] with everything it decides ([`PolicemanInit`]).
pub fn policeman_init_full(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    difficulty: u8,
    rng: &mut GameRng,
) -> PolicemanInit {
    let mut civilian = crate::person::civilian_init(w, civ_type, rng);
    let kind = (civilian.actor.flags & !1) >> 1;
    let face = crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x11, rng);
    let stats = crate::combat::policeman_stats(difficulty, rng);
    // the record's hostility / fear are replaced by these (stored as bytes, no clamp: emulator run 35 F)
    for g in 0..4 {
        civilian.hostility[g] = (k.police_hostility_base + rng.next() % k.police_hostility_range) as u8;
        civilian.fear[g] = (k.police_fear_base + rng.next() % k.police_fear_range) as u8;
    }
    PolicemanInit { civilian, face, body, sprite, stats }
}

/// The chief fields produced alongside its police pool and gang attitudes by `Type21`'s virtual init.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoliceChiefInit {
    pub civilian: crate::person::CivilianInit,
    /// Type21 Garage `+4`: `(rand() & 0x7F) - 0x80`, written as a byte during the virtual init.
    pub garage_b4: u8,
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
}

/// The police chief (type 0x21, `Type21_ctor` 0x56BCD0, game `+0x29C`): virtual `+0x0C` 0x56D040, run by
/// `Game_new_city` at 0x655C95. RNG order: `Civilian_init` (type `civ_type` = 0x21 on seed 1, then `+0x0A` = 0x21); `+0x28 &= ~1`;
/// `Name_pick` (sex 0); `Body_reroll` (6); one draw for Type21 Garage `+4` (`(rand() & 0x7F) - 0x80`, as a byte);
/// position = the police HQ Pos game `+0x23F0` (no draws); then `Constants.police` policemen (`Person11_ctor` +
/// [`policeman_init`], moved to the HQ, added to the chief's list `+0x170`, `+0x8C` = the chief); then per gang
/// 0..3 two draws, the chief's own hostility / fear ([`police_chief_attitudes`], by `ai` = `GangIsAi` per gang and
/// `opponents` = game `+0x25BD`). Returns the policemen and the chief's (hostility, fear) bytes per gang.
pub fn police_chief_init(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    police_type: u8,
    ai: [bool; 4],
    opponents: u8,
    rng: &mut GameRng,
) -> (Vec<crate::person::CivilianInit>, ([u8; 4], [u8; 4])) {
    let (men, att) = police_chief_init_full(w, k, civ_type, police_type, ai, opponents, rng);
    (men.into_iter().map(|p| p.civilian).collect(), att)
}

/// [`police_chief_init`] with everything `Policeman_init` decides for each policeman ([`PolicemanInit`], run 35 K).
pub fn police_chief_init_full(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    police_type: u8,
    ai: [bool; 4],
    opponents: u8,
    rng: &mut GameRng,
) -> (Vec<PolicemanInit>, ([u8; 4], [u8; 4])) {
    let (men, chief) = police_chief_init_complete(w, k, civ_type, police_type, ai, opponents, rng);
    (men, (chief.hostility, chief.fear))
}

/// `police_chief_init_full` retaining the chief's own `Civilian_init` record and its final face/body rerolls.
pub fn police_chief_init_complete(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    police_type: u8,
    ai: [bool; 4],
    opponents: u8,
    rng: &mut GameRng,
) -> (Vec<PolicemanInit>, PoliceChiefInit) {
    let mut civilian = crate::person::civilian_init(w, civ_type, rng);
    civilian.actor.flags &= !1; // `+0x28 &= ~1` in the chief's virtual init.
    let kind = (civilian.actor.flags & !1) >> 1;
    civilian.actor.face = crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x21, rng);
    civilian.body = body;
    civilian.sprite = sprite;
    let garage_b4 = police_chief_garage_byte(rng.next());
    let men = (0..k.police).map(|_| policeman_init_full(w, k, police_type, opponents, rng)).collect();
    let (hostility, fear) = police_chief_attitudes(rng, ai, opponents);
    (men, PoliceChiefInit { civilian, garage_b4, hostility, fear })
}

/// The sign path in `Type21`'s virtual init reduces to `(rand() & 0x7F) - 0x80` because the game's `rand()` is
/// non-negative (0..=32767); the result is stored in the Garage byte.
fn police_chief_garage_byte(rand: i32) -> u8 {
    ((rand as u8) & 0x7F).wrapping_sub(0x80)
}

#[cfg(test)]
mod police_chief_garage_tests {
    use super::police_chief_garage_byte;

    #[test]
    fn garage_byte_matches_virtual_init_range() {
        assert_eq!(police_chief_garage_byte(0), 0x80);
        assert_eq!(police_chief_garage_byte(9), 0x89);
        assert_eq!(police_chief_garage_byte(0x7F), 0xFF);
        assert_eq!(police_chief_garage_byte(0x1234), 0xB4);
    }
}

/// The chief's stored attitude `+0x20` per gang: `Actor_set_attitude(g, virtual +0x78(g))` at the end of each gang's
/// pass of 0x56D040, virtual `+0x78` = 0x5789D0 = `hostility − fear + POLICE_CHIEF_SQUEAL_BASE` as a byte, passed
/// zero-extended (0x56D59B `XOR ECX,ECX; MOV CL,AL`), so the clamp of 0x5A43B0 does nothing.
pub fn police_chief_attitude(hostility: [u8; 4], fear: [u8; 4], squeal_base: i32) -> [u8; 4] {
    std::array::from_fn(|g| hostility[g].wrapping_sub(fear[g]).wrapping_add(squeal_base as u8))
}

/// The end of 0x56D040 (0x56D430..0x56D5B0, run 19): per gang g = 0..3 two draws `r`, hostility (virtual `+0x68`)
/// then fear (`Actor_set_gang_attr2`), as bytes:
/// - gang not AI (`GangIsAi` 0), game `+0x25BD` = 0: `r & 0x7F`, `(r & 0x7F) + 0x40`;
///   = 1: `(r & 0x3F) + 0x80`, `(r & 0x3F) + 0x40`; = 2: `(r & 0x3F) - 0x3C`, `r & 0x3F`;
/// - AI gang (or another value, e.g. 3 = Random): `(r & 0x7F) + 0x80`, `r & 0x7F`.
///
/// Then `Actor_set_attitude(g, virtual +0x78(g))` ([`police_chief_attitude`]). Emulator seed 1 (all
/// four gangs not AI, `+0x25BD` = 0): hostility 3d 7f 20 17, fear 80 5d 73 86 (draws 1141514..1141521).
pub fn police_chief_attitudes(rng: &mut GameRng, ai: [bool; 4], level: u8) -> ([u8; 4], [u8; 4]) {
    let (mut h, mut f) = ([0u8; 4], [0u8; 4]);
    for g in 0..4 {
        let a = rng.next() as u32;
        let b = rng.next() as u32;
        (h[g], f[g]) = match (ai[g], level) {
            (false, 0) => ((a & 0x7F) as u8, ((b & 0x7F) + 0x40) as u8),
            (false, 1) => (((a & 0x3F) + 0x80) as u8, ((b & 0x3F) + 0x40) as u8),
            (false, 2) => (((a & 0x3F) as u8).wrapping_sub(0x3C), (b & 0x3F) as u8),
            _ => (((a & 0x7F) + 0x80) as u8, (b & 0x7F) as u8),
        };
    }
    (h, f)
}


/// `FbiAgent_init` 0x425430 (Person13 / type 0x13, virtual `+0x0C`) as far as the RNG goes: `Civilian_init`
/// (type `civ_type`), `Name_pick` (sex 0), `Body_reroll` (type 0x13: 6), `combat::fbi_agent_stats` (3), then 2
/// draws per gang (hostility / fear; values `TODO`).
pub fn fbi_agent_init(w: &mut crate::person::PersonWorld, civ_type: u8, difficulty: u8, rng: &mut GameRng) -> crate::person::CivilianInit {
    let civilian = crate::person::civilian_init(w, civ_type, rng);
    let kind = (civilian.actor.flags & !1) >> 1;
    crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x13, rng);
    crate::combat::fbi_agent_stats(difficulty, rng);
    for _ in 0..8 {
        rng.next();
    }
    civilian
}

/// [`fbi_agent_init`] with what it sets (run 33 C): the face, body, the law stats `+0x70..+0x73` and per gang
/// hostility `FBI_HOSTILITY_BASE + rand() % RANGE` / fear `FBI_FEAR_BASE + rand() % RANGE` (clamped), attitude
/// h − f + FBI_SQUEAL_BASE as a byte (the agents' attitude virtual 0x429630: gang 0..3 ? `(char)(hostility − fear)
/// + (char)FBI_SQUEAL_BASE` : 0).
pub fn fbi_agent_init_full(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    difficulty: u8,
    rng: &mut GameRng,
) -> (crate::judge::Person15Init, crate::combat::LawStats) {
    let civilian = crate::person::civilian_init(w, civ_type, rng);
    let flags = civilian.actor.flags & !1;
    let kind = flags >> 1;
    let face = crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x13, rng);
    let stats = crate::combat::fbi_agent_stats(difficulty, rng);
    let (mut hostility, mut fear, mut attitude) = ([0u8; 4], [0u8; 4], [0u8; 4]);
    for g in 0..4 {
        hostility[g] = (k.fbi_hostility_base + rng.below(k.fbi_hostility_range.max(1))) as u8;
        fear[g] = (k.fbi_fear_base + rng.below(k.fbi_fear_range.max(1))).clamp(0, 255) as u8;
        attitude[g] = hostility[g].wrapping_sub(fear[g]).wrapping_add(k.fbi_squeal_base as u8);
    }
    (crate::judge::Person15Init { civilian, flags, face, body, sprite, hostility, fear, attitude }, stats)
}

static FIX_NC2: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the NC2 fix (docs/BUGS.md): the new city's FBI head draws his fear from `FBI_HEAD_FEAR_BASE` + `rand() %
/// FBI_HEAD_FEAR_RANGE` (0..127 with the shipped Constants.txt) instead of the range twice (128..255).
pub fn set_fix_nc2(on: bool) {
    FIX_NC2.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The FBI head (type 0x22, `Type22_ctor` 0x4F36C0, game `+0x2A0`): virtual `+0x0C` of vtable 0x77F298 (thunk
/// 0x408A35), run by `Game_new_city` at 0x655CD5. RNG order: `Civilian_init` (type `civ_type`); `Name_pick` (sex 0);
/// `Body_reroll` (6); the FBI byte `+4` = `rand() % 80 - 0x80` (0x80..0xCF; read by the accountant check of
/// `Fbi_investigations`, `super::week_tail`); position (no draws); `Constants.fbi_agents` agents (`Person13_ctor` +
/// [`fbi_agent_init`], moved to the head's position `+0x110`); then per gang `FBI_HEAD_HOSTILITY_BASE + rand() %
/// RANGE` and fear `rand() % FBI_HEAD_FEAR_RANGE` + the range again (disassembly 0x4F42A7..0x4F42B5: `IDIV ECX;
/// ADD ECX, EDX` with ECX = the range 0x902788; the base 0x9027FC is never read: bug NC2), 8 draws.
/// Returns the agents and the byte `+4`.
pub fn fbi_head_init(
    w: &mut crate::person::PersonWorld,
    agents: i32,
    civ_type: u8,
    agent_type: u8,
    difficulty: u8,
    rng: &mut GameRng,
) -> (Vec<crate::person::CivilianInit>, u8) {
    let civilian = crate::person::civilian_init(w, civ_type, rng);
    let kind = (civilian.actor.flags & !1) >> 1;
    crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x22, rng);
    let b4 = (rng.below(0x50) - 0x80) as u8;
    let men = (0..agents).map(|_| fbi_agent_init(w, agent_type, difficulty, rng)).collect();
    for _ in 0..8 {
        rng.next();
    }
    (men, b4)
}

/// What [`fbi_head_init_full`] returns: the head's own init, the byte `+4` and the agents.
#[derive(Clone, Debug, Default)]
pub struct FbiInit {
    pub head: crate::judge::Person15Init,
    pub b4: u8,
    pub agents: Vec<(crate::judge::Person15Init, crate::combat::LawStats)>,
}

/// [`fbi_head_init`] with what it sets (run 33 C): the head's per-gang hostility `128 + rand() % 128` and fear
/// `rand() % 128 + 128` (clamped; emulator seed 1: all eight bytes), attitude h − f + FBI_HEAD_SQUEAL_BASE, and the
/// agents ([`fbi_agent_init_full`]). Same draws as [`fbi_head_init`].
pub fn fbi_head_init_full(
    w: &mut crate::person::PersonWorld,
    k: &formats::tables::constants::Constants,
    civ_type: u8,
    agent_type: u8,
    difficulty: u8,
    rng: &mut GameRng,
) -> FbiInit {
    let civilian = crate::person::civilian_init(w, civ_type, rng);
    let flags = civilian.actor.flags & !1;
    let kind = flags >> 1;
    let face = crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x22, rng);
    let b4 = (rng.below(0x50) - 0x80) as u8;
    let agents = (0..k.fbi_agents).map(|_| fbi_agent_init_full(w, k, agent_type, difficulty, rng)).collect();
    let (mut hostility, mut fear, mut attitude) = ([0u8; 4], [0u8; 4], [0u8; 4]);
    for g in 0..4 {
        hostility[g] = (k.fbi_head_hostility_base + rng.below(k.fbi_head_hostility_range.max(1))) as u8;
        let r = rng.below(k.fbi_head_fear_range.max(1));
        // original bug NC2 (docs/BUGS.md), kept: the range is added instead of the base; `set_fix_nc2` uses the base
        let base = if FIX_NC2.load(std::sync::atomic::Ordering::Relaxed) { k.fbi_head_fear_base } else { k.fbi_head_fear_range };
        fear[g] = (r + base).clamp(0, 255) as u8;
        attitude[g] = hostility[g].wrapping_sub(fear[g]).wrapping_add(k.fbi_head_squeal_base as u8);
    }
    FbiInit { head: crate::judge::Person15Init { civilian, flags, face, body, sprite, hostility, fear, attitude }, b4, agents }
}

/// The four type-0x18 people of step 17 (`Person18_ctor`, list `+0x04`, one per gang at the block `+0x2486 + 6g`),
/// virtual `+0x0C` 0x468C80 run by `Game_new_city` at 0x655D4D, on a set-up whose gangs are all human with
/// Opponents 0 (the emulator runs' default): [`person18_init_with`].
pub fn person18_init(w: &mut crate::person::PersonWorld, civ_type: u8, rng: &mut GameRng) -> crate::judge::Person15Init {
    person18_init_with(w, civ_type, [false; 4], 0, rng)
}

/// `Person18_init` 0x468C80 (decompiled, re/notes/decomp/FUN_00468c80.c): `Civilian_init` (type `civ_type`),
/// `+0x28 &= ~1`, `Name_pick` (sex 0), `Body_reroll`, then per gang 0..3 hostility `(rand() & 0x1F) + h0` and fear
/// `(rand() & 0x3F) + f0` (`Actor_set_gang_attr2`) with (h0, f0) = (118, 86) for an AI gang (`GangIsAi`), else by
/// Opponents game `+0x25BD`: 0 → (70, 100), 2 → (180, 40), 1 / 3 / other → (120, 86); attitude (vt `+0x78`) =
/// h − f + 220. EmuNewCity8: Opponents 0 all human (seed 1) and Opponents 2 gang 0 human (all twelve bytes).
pub fn person18_init_with(
    w: &mut crate::person::PersonWorld,
    civ_type: u8,
    ai: [bool; 4],
    opponents: u8,
    rng: &mut GameRng,
) -> crate::judge::Person15Init {
    let civilian = crate::person::civilian_init(w, civ_type, rng);
    let flags = civilian.actor.flags & !1;
    let kind = flags >> 1;
    let face = crate::new_business::face_pick(&mut w.faces[kind as usize], false, rng);
    let (body, sprite) = crate::person::body_reroll(&w.bodies, &w.sprites, kind, false, 0x18, rng);
    let (mut hostility, mut fear, mut attitude) = ([0u8; 4], [0u8; 4], [0u8; 4]);
    for g in 0..4 {
        let (h0, f0) = match (ai[g], opponents) {
            (true, _) => (118, 86),
            (false, 0) => (70, 100),
            (false, 2) => (180, 40),
            _ => (120, 86),
        };
        hostility[g] = (h0 + (rng.next() & 0x1F)) as u8;
        fear[g] = (f0 + (rng.next() & 0x3F)) as u8;
        attitude[g] = hostility[g].wrapping_sub(fear[g]).wrapping_add(220);
    }
    crate::judge::Person15Init { civilian, flags, face, body, sprite, hostility, fear, attitude }
}
