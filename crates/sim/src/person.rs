// SPDX-License-Identifier: GPL-3.0-or-later
//! Random set-up of new people: the civilian init `Civilian_init` 0x5D1FB0 (run for every civilian the weekly
//! turn creates, and as the first step of the illegal-person / gang-boss init 0x460640), the body re-roll 0x666CC0
//! and the random map placement 0x606FF0 / 0x606DC0 (docs/systems/person_init.md).

use crate::new_business::{actor_init, body_draw, ActorInit, BodyTables, FaceSlot, OwnerConsts};
use crate::rng::GameRng;

/// The map queries the placement needs (tile coordinates; 5 × 5 tiles per block).
pub trait PlaceMap {
    /// Map size in blocks (game `+0x2C8`, `+0x2CC`).
    fn blocks(&self) -> (i32, i32);
    /// Kind of the tile at (x, y) (`Map_tile_at` 0x664D50, virtual `+0x20`); `None` outside the map / no tile.
    fn tile_kind(&self, x: i32, y: i32) -> Option<i8>;
    /// Land value byte `+0x68` of the block of (x, y).
    fn land_value(&self, x: i32, y: i32) -> u8;
    /// `Building_street_door` 0x6071E0 run on a copy of (x, y) (its position changes are discarded): whether the
    /// building tile has a street door. It draws random numbers itself — implement it with [`street_door`].
    fn street_door(&self, x: i32, y: i32, rng: &mut GameRng) -> bool;
}

/// 0x6071E0 as far as the RNG goes, for [`PlaceMap::street_door`]: only a tile of kind 1..10 draws — the start
/// direction `rand() & 3`, then `door(start)` searches the four directions from it (0..3 = west, south, north,
/// east: offsets (−1, 0), (0, 1), (0, −1), (1, 0)) for a look-record door byte (game `+0x7BC` record of the
/// tile's look, bytes `+0x0A + dir`) that is not −1 next to a street tile (kind 0, flag `+0x28` bit 0, one of the
/// four bytes game `+0x1220 + 4 * tile +0x29` set); when found one more draw (the sub-tile offset along the door
/// direction). A centre tile (x % 5 == 2 and y % 5 == 2) is first moved (kind 2: to its `+0x56/+0x58`, else
/// x − 1) and anchored (0x5C4610). Kind 1 would first run the path search 0x60AD60; neither placement passes kind 1.
/// This RNG-only sketch has no callers: the World's [`PlaceMap`] (`world::assets`) runs the full
/// `path::street_door` on the real map, which the draw-exact goldens on real maps cover (`staff_week_golden`'s new
/// recruit placement, `population_week`, the week goldens; run 49 d6).
pub fn street_door(kind: Option<i8>, door: impl FnOnce(u8) -> bool, rng: &mut GameRng) -> bool {
    match kind {
        Some(k) if (1..=10).contains(&k) => {
            let start = (rng.next() & 3) as u8;
            let found = door(start);
            if found {
                rng.next();
            }
            found
        }
        _ => false,
    }
}

/// The land-value threshold of the placement from `rand() % 10` (a fall-through switch): 0 → 10, 9 → 20, 8 → 30,
/// 7 → 50, 6 → 70, 5 → 90, 4 → 110, 3 → 130, 1 and 2 → 160.
pub fn place_threshold(r10: i32) -> u8 {
    const T: [u8; 10] = [10, 160, 160, 130, 110, 90, 70, 50, 30, 20];
    T[r10 as usize]
}

/// What a placement looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// 0x606FF0(kind): a tile of exactly this kind (civilians: 9, homes).
    Kind(i8),
    /// 0x606DC0: a building tile of kind 2..11 (1..11 but not 1).
    Building,
}

/// `Place_random` 0x606FF0 / 0x606DC0 (`this` = a position: i16 x, i16 y, u8 sub-x, u8 sub-y).
///
/// ```text
/// threshold = place_threshold(rand() % 10)
/// tries = 0 (u8), found = false
/// loop:
///     if tries >= 100 and found: stop
///     x = rand() % (blocks_w * 5); y = rand() % (blocks_h * 5)
///     if the tile matches and street_door(x, y) (on a copy of the position):
///         lv = land value; if threshold < lv and (rand() & 0xFF) < lv: done
///         position = (x, y, 0x30, 0x30); found = true
///     tries += 1; stop when done
/// ```
/// So it takes the first candidate that passes the land-value test, or after 100 tries the last candidate. The
/// original loops for ever (u8 `tries` wraps) when nothing matches; this returns `None` after 100 000 tries.
pub fn place_random(map: &dyn PlaceMap, want: Want, rng: &mut GameRng) -> Option<(i16, i16)> {
    let threshold = place_threshold(rng.below(10));
    let (bw, bh) = map.blocks();
    let mut pos = None;
    let mut tries: u8 = 0;
    for _ in 0..100_000 {
        if tries >= 100 && pos.is_some() {
            return pos;
        }
        let x = rng.below(bw * 5) as i16;
        let y = rng.below(bh * 5) as i16;
        let (xi, yi) = (i32::from(x), i32::from(y));
        let ok = match (map.tile_kind(xi, yi), want) {
            (Some(k), Want::Kind(w)) => k == w,
            (Some(k), Want::Building) => k > 0 && k < 12 && k != 1,
            (None, _) => false,
        };
        if ok && map.street_door(xi, yi, rng) {
            let lv = map.land_value(xi, yi);
            let done = threshold < lv && (rng.next() & 0xFF) < i32::from(lv);
            pos = Some((x, y));
            if done {
                return pos;
            }
        }
        tries = tries.wrapping_add(1);
    }
    None
}

/// The walking-sprite tables of `Body_reroll` 0x666CC0.
#[derive(Clone, Copy, Debug)]
pub struct SpriteTables<'a> {
    /// Game `+0x930`, 16-byte entries: two u16 lists (`+0` count, `+4`; `+8` count, `+0xC`).
    pub sets: &'a [[&'a [u16]; 2]],
    /// Per body (`g_people +0x24`, stride 0x18): the `i16 +0x14` index into `sets`.
    pub body_set: &'a [i16],
}

/// `Body_reroll` 0x666CC0 (`this` = game; arg person): the 5 body draws again (with the person's kind and sex),
/// then the sprite `+0x0C = set.0[rand() % n] << 2`; person types 0x11 and 0x12 draw once more from the second
/// list. Returns (bits 0–14 of `+0x24`, `+0x0C`).
pub fn body_reroll(
    t: &BodyTables,
    s: &SpriteTables,
    kind: u8,
    sex: bool,
    person_type: u8,
    rng: &mut GameRng,
) -> (u32, i16) {
    let body = body_draw(t, kind, sex, rng);
    let set = &s.sets[s.body_set[(body & 0x3F) as usize] as usize];
    let mut sprite = (set[0][rng.below(set[0].len() as i32) as usize] as i16).wrapping_shl(2);
    if person_type == 0x11 || person_type == 0x12 {
        sprite = (set[1][rng.below(set[1].len() as i32) as usize] as i16).wrapping_shl(2);
    }
    (body, sprite)
}

/// Civilian constants (Constants.txt).
#[derive(Clone, Copy, Debug)]
pub struct CivilianConsts {
    /// CIVILIAN_HOSTILITY_BASE 0x9027C8 (20) / _RANGE 0x9027E0 (130).
    pub hostility_base: i32,
    pub hostility_range: i32,
    /// CIVILIAN_FEAR_BASE 0x9028A0 (−20) / _RANGE 0x902774 (100).
    pub fear_base: i32,
    pub fear_range: i32,
}

/// The gangs' territory test 0x6096B0 used by the attitudes: gang g exists (game `+0x1FC + 4g`) and its territory
/// bit grid (`+0x54C`) has the block (x / 5, y / 5) of the person's position.
pub trait Territory {
    fn in_area(&self, gang: usize, x: i16, y: i16) -> bool;
}

/// Everything a person init reads besides the RNG.
pub struct PersonWorld<'a> {
    pub owner: OwnerConsts,
    pub civilian: CivilianConsts,
    pub faces: &'a mut [FaceSlot],
    pub bodies: BodyTables<'a>,
    pub sprites: SpriteTables<'a>,
    pub map: &'a dyn PlaceMap,
    pub territory: &'a dyn Territory,
    /// Game `+0x16F4`.
    pub next_id: &'a mut i32,
}

/// What `Civilian_init` sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CivilianInit {
    /// The `Actor_init` part (its hostility/fear/attitude and body are overwritten below).
    pub actor: ActorInit,
    /// `u8 +0x60` = `rand() & 3` (facing); also added to the sprite.
    pub facing: u8,
    /// Bits 0–14 of `+0x24` after the body re-roll.
    pub body: u32,
    /// `i16 +0x0C`: sprite − (sprite % 4) + facing.
    pub sprite: i16,
    /// Home (`+0x3E`, `+0x3F` = low bytes of the kind-9 placement) and position `+4` (a building placement,
    /// sub-tile bytes 0x30, 0x30). `None` where the original would loop for ever.
    pub home: Option<(i16, i16)>,
    pub pos: Option<(i16, i16)>,
    /// Per gang: hostility `+0x18+g`, fear `+0x1C+g`, attitude `+0x20+g` (and `+0x5C+g` = 0).
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    pub attitude: [u8; 4],
}

/// `Civilian_init` 0x5D1FB0 (Civilian vtable 0x7803C0 `+0x0C`), `person_type` = byte `+0x0A` (0x10 for a
/// civilian). RNG order: `Actor_init` (18), facing (1), `Body_reroll` (6, or 7 for types 0x11/0x12), home
/// placement, position placement, then per gang 0..3 hostility and fear (2 each).
///
/// Between the placements the original sets the position through virtual `+4` (0x5D1E50: no RNG; `+0x6C` =
/// the street tile's `+0x29`, 0x29 for other tiles, 0x36 off the map). The attitude is the Civilian virtual
/// `+0x78` (0x5DD730): `hostility − fear − 76 (+20 outside gang g's territory)`, as a byte.
pub fn civilian_init(w: &mut PersonWorld, person_type: u8, rng: &mut GameRng) -> CivilianInit {
    let actor = actor_init(&w.owner, w.faces, &w.bodies, [true; 4], w.next_id, rng);
    let facing = (rng.next() & 3) as u8;
    let kind = actor.flags >> 1;
    let sex = actor.flags & 1 != 0;
    let (body, s) = body_reroll(&w.bodies, &w.sprites, kind, sex, person_type, rng);
    let sprite = s.wrapping_sub(s % 4).wrapping_add(i16::from(facing));
    let home = place_random(w.map, Want::Kind(9), rng);
    let pos = place_random(w.map, Want::Building, rng);
    let (px, py) = pos.unwrap_or((0, 0));
    let mut out = CivilianInit { actor, facing, body, sprite, home, pos, ..CivilianInit::default() };
    let c = w.civilian;
    for g in 0..4 {
        out.hostility[g] = c.hostility_base.wrapping_add(rng.below(c.hostility_range)) as u8;
        let f = i32::from(out.hostility[g]) + rng.below(c.fear_range) + c.fear_base;
        out.fear[g] = f.clamp(0, 255) as u8;
        let bonus = if w.territory.in_area(g, px, py) { 0 } else { 20 };
        out.attitude[g] = (bonus - i32::from(out.fear[g]) + i32::from(out.hostility[g]) - 0x4C) as u8;
    }
    out
}

/// The illegal-person constants (Constants.txt) used by `HoodBase_init`.
#[derive(Clone, Copy, Debug)]
pub struct IllegalConsts {
    /// ILLEGALPERSON_HOSTILITY_BASE 0x9027C4 (0) / _RANGE 0x902850 (256).
    pub hostility_base: i32,
    pub hostility_range: i32,
    /// ILLEGALPERSON_FEAR_BASE 0x902720 (0) / _RANGE 0x902858 (128).
    pub fear_base: i32,
    pub fear_range: i32,
    /// LOYALTY_BASE 0x9028BC (64) / LOYALTY_RANGE 0x902784 (192).
    pub loyalty_base: i32,
    pub loyalty_range: i32,
}

/// What `HoodBase_init` sets on top of [`civilian_init`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoodBaseInit {
    pub civilian: CivilianInit,
    /// Bits 0–4 of `+0x28` (sex re-drawn: 1 when `rand() % 10 < 1`; kind unchanged).
    pub flags: u8,
    /// Bits 0–14 of `+0x24` and the sprite `+0x0C` from the second `Body_reroll` (no facing added).
    pub body: u32,
    pub sprite: i16,
    /// Per gang: hostility `+0x18+g`, fear `+0x1C+g`, attitude `+0x20+g` (clamped to 0..255).
    pub hostility: [u8; 4],
    pub fear: [u8; 4],
    pub attitude: [u8; 4],
    /// `+0x3C`, `+0x3D`: a second face (0x58DD20 with the new sex).
    pub face: (u8, u8),
    /// `u8 +0x70` = `rand() % count` (0x58DD00, count = game `+0x1210 +0x0C`).
    pub b70: u8,
    /// `u8 +0x9C` (loyalty) = `(u8)(LOYALTY_BASE + rand() % LOYALTY_RANGE)` (byte addition, wraps).
    pub loyalty: u8,
    /// `u8 +0x80` = `rand() & 0xFF` (intelligence; the hood init overwrites it).
    pub b80: u8,
}

/// `HoodBase_init` 0x460640 (vtable `+0x0C` base of the hood classes 0x1A/0x1B/0x1D and of the gang 0x1E).
/// RNG order: [`civilian_init`]; sex (1); [`body_reroll`] (6–7); per gang hostility and fear (2 each); face (2);
/// `+0x70` (1); loyalty (1); `+0x80` (1). Also clears `+0x0E`, `+0x0F`, `+0x10`, `+0x7C`, `+0x7E`, `+0x9A`,
/// `+0x9D` and bits 6, 7, 8–11 of `+0x84`.
///
/// The class decides two virtuals: `hostility_floor` — the gang's virtual `+0x68` (0x6DF6C0) raises hostility to
/// at least 0x6A, the others store the byte as is (`None`); `attitude(g, hostility, fear)` = virtual `+0x78`
/// (gang 0x6DA1B0: 0; civilian 0x5DD730; hoods: their squeal values), stored clamped by 0x5A43B0.
pub fn hoodbase_init(
    w: &mut PersonWorld,
    person_type: u8,
    ic: &IllegalConsts,
    face_count: i32,
    hostility_floor: Option<u8>,
    attitude: impl Fn(usize, u8, u8) -> i32,
    rng: &mut GameRng,
) -> HoodBaseInit {
    let civilian = civilian_init(w, person_type, rng);
    let sex = rng.below(10) < 1;
    let flags = (civilian.actor.flags & !1) | sex as u8;
    let kind = flags >> 1;
    let (body, sprite) = body_reroll(&w.bodies, &w.sprites, kind, sex, person_type, rng);
    let mut out = HoodBaseInit { civilian, flags, body, sprite, ..HoodBaseInit::default() };
    for g in 0..4 {
        let h = ic.hostility_base.wrapping_add(rng.below(ic.hostility_range)) as u8;
        out.hostility[g] = hostility_floor.map_or(h, |f| h.max(f));
        let f = ic.fear_base + rng.below(ic.fear_range);
        out.fear[g] = f.clamp(0, 255) as u8;
        out.attitude[g] = attitude(g, out.hostility[g], out.fear[g]).clamp(0, 255) as u8;
    }
    out.face = crate::new_business::face_pick(&mut w.faces[kind as usize], sex, rng);
    out.b70 = rng.below(face_count) as u8;
    out.loyalty = (ic.loyalty_base as u8).wrapping_add(rng.below(ic.loyalty_range) as u8);
    out.b80 = (rng.next() & 0xFF) as u8;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-row map of blocks with the given land values where every tile is a kind-9 building with a door
    /// (the emulator runs stubbed `Map_tile_at` to one kind-9 tile and 0x6071E0 to "found", without draws).
    struct Flat(Vec<u8>);

    impl PlaceMap for Flat {
        fn blocks(&self) -> (i32, i32) {
            (self.0.len() as i32, 1)
        }
        fn tile_kind(&self, _x: i32, _y: i32) -> Option<i8> {
            Some(9)
        }
        fn land_value(&self, x: i32, _y: i32) -> u8 {
            self.0[(x / 5) as usize]
        }
        fn street_door(&self, _x: i32, _y: i32, _rng: &mut GameRng) -> bool {
            true
        }
    }

    struct NoGangs;

    impl Territory for NoGangs {
        fn in_area(&self, _gang: usize, _x: i16, _y: i16) -> bool {
            false
        }
    }

    #[test]
    fn thresholds() {
        let t: Vec<u8> = (0..10).map(place_threshold).collect();
        assert_eq!(t, [10, 160, 160, 130, 110, 90, 70, 50, 30, 20]);
    }

    /// Golden values: the original 0x5D1FB0 run in the emulator on a Civilian from its constructor 0x5D1D20, with
    /// the owner/body tables of `new_business::golden_owner` (empty face grids, ids from 40), sprite sets
    /// [7, 8, 9]/[100], [20]/[200, 201], [30, 31]/[300] (body b uses set b % 3), and the `Flat` map.
    #[test]
    fn golden_civilian() {
        let owner = OwnerConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100, squeal_base: 125 };
        let std = CivilianConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100 };
        let bodies: [[&[u32]; 2]; 14] = [[&[5, 70, 2], &[1, 3]]; 14];
        let parts: Vec<[i32; 4]> = (0..8).map(|b| [3 + b % 2, 5, 2, 7]).collect();
        let sets: [[&[u16]; 2]; 3] = [[&[7, 8, 9], &[100]], [&[20], &[200, 201]], [&[30, 31], &[300]]];
        let body_set: Vec<i16> = (0..8).map(|b| b % 3).collect();
        // (seed, land values, civilian consts, type) -> (+0x18, +0x1C, +0x20 as LE i32, +0x60, +0x24, +0x0C, home,
        // pos, +0x28, seed after)
        type Case = (u32, Vec<u8>, CivilianConsts, u8, [i32; 3], u8, u32, i16, (i16, i16), (i16, i16), u8, i32);
        let cases: [Case; 4] = [
            (12345, vec![40, 200], std, 0x10, [1_178_374_949, -1_889_431_275, 2_141_440_728], 3, 12419, 39, (8, 4), (9, 4), 9, -922_366_196),
            (999, vec![250, 5], std, 0x10, [372_322_855, 574_960_215, -1_129_002_856], 1, 19011, 33, (0, 3), (2, 0), 25, -821_498_698),
            (
                4242,
                vec![9, 9],
                CivilianConsts { hostility_base: 200, hostility_range: 100, fear_base: 50, fear_range: 30 },
                0x10,
                [-318_897_140, -48_561, -1_245_214_075],
                0,
                3077,
                120,
                (5, 2),
                (9, 4),
                26,
                -1_776_056_993,
            ),
            (77, vec![40, 200], std, 0x11, [459_306_791, 1_166_185_508, -1_633_244_213], 2, 2566, 402, (1, 1), (8, 4), 0, -269_050_370),
        ];
        for (seed, lvs, civ, typ, hfa, facing, body, sprite, home, pos, flags, after) in cases {
            let mut faces = vec![FaceSlot { cols: [3, 2], rows: 2, used: Default::default() }; 14];
            let mut id = 40;
            let map = Flat(lvs);
            let mut w = PersonWorld {
                owner,
                civilian: civ,
                faces: &mut faces,
                bodies: BodyTables { bodies: &bodies, parts: &parts },
                sprites: SpriteTables { sets: &sets, body_set: &body_set },
                map: &map,
                territory: &NoGangs,
                next_id: &mut id,
            };
            let mut rng = GameRng::new(seed);
            let c = civilian_init(&mut w, typ, &mut rng);
            assert_eq!(c.hostility, hfa[0].to_le_bytes(), "seed {seed}");
            assert_eq!(c.fear, hfa[1].to_le_bytes(), "seed {seed}");
            assert_eq!(c.attitude, hfa[2].to_le_bytes(), "seed {seed}");
            assert_eq!((c.facing, c.body, c.sprite, c.actor.flags), (facing, body, sprite, flags), "seed {seed}");
            let low = |p: (i16, i16)| (p.0 & 0xFF, p.1 & 0xFF);
            assert_eq!((c.home.map(low), c.pos), (Some(home), Some(pos)), "seed {seed}");
            assert_eq!(rng.seed as i32, after, "seed {seed}");
            assert_eq!(id, 41);
        }
    }

    /// Golden values: the original 0x460640 run in the emulator on a Civilian (so the civilian virtuals `+0x68`
    /// and `+0x78` apply), world as in `golden_civilian` (land values 40 / 200).
    #[test]
    fn golden_hoodbase() {
        let owner = OwnerConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100, squeal_base: 125 };
        let civ = CivilianConsts { hostility_base: 20, hostility_range: 130, fear_base: -20, fear_range: 100 };
        let bodies: [[&[u32]; 2]; 14] = [[&[5, 70, 2], &[1, 3]]; 14];
        let parts: Vec<[i32; 4]> = (0..8).map(|b| [3 + b % 2, 5, 2, 7]).collect();
        let sets: [[&[u16]; 2]; 3] = [[&[7, 8, 9], &[100]], [&[20], &[200, 201]], [&[30, 31], &[300]]];
        let body_set: Vec<i16> = (0..8).map(|b| b % 3).collect();
        let std = IllegalConsts { hostility_base: 0, hostility_range: 256, fear_base: 0, fear_range: 128, loyalty_base: 64, loyalty_range: 192 };
        let odd = IllegalConsts { hostility_base: 10, hostility_range: 50, fear_base: 100, fear_range: 40, loyalty_base: 250, loyalty_range: 30 };
        // (seed, consts, face count, type) -> (+0x18, +0x1C, +0x20, +0x24, +0x0C, +0x28, face, +0x70, +0x9C, +0x80,
        // seed after)
        type Case = (u32, IllegalConsts, i32, u8, [i32; 3], u32, i16, u8, (u8, u8), u8, u8, u8, i32);
        let cases: [Case; 3] = [
            (12345, std, 7, 0x10, [-1_858_950_364, 73_298_703, 1_436_287_197], 4801, 80, 9, (0, 1), 4, 0xE4, 0x9F, 564_099_616),
            (31337, odd, 3, 0x10, [406_529_571, 2_137_941_099, 1_637_190_272], 11142, 28, 12, (1, 1), 0, 13, 80, 1_448_128_452),
            (8, std, 7, 0x12, [1_317_877_073, 539_691_646, -164_957_285], 19334, 400, 0, (0, 0), 1, 0x8B, 0xC1, 499_204_492),
        ];
        for (seed, ic, count, typ, hfa, body, sprite, flags, face, b70, loyalty, b80, after) in cases {
            let mut faces = vec![FaceSlot { cols: [3, 2], rows: 2, used: Default::default() }; 14];
            let mut id = 40;
            let map = Flat(vec![40, 200]);
            let mut w = PersonWorld {
                owner,
                civilian: civ,
                faces: &mut faces,
                bodies: BodyTables { bodies: &bodies, parts: &parts },
                sprites: SpriteTables { sets: &sets, body_set: &body_set },
                map: &map,
                territory: &NoGangs,
                next_id: &mut id,
            };
            let mut rng = GameRng::new(seed);
            // the Civilian's virtual +0x78 (0x5DD730), outside every gang's area
            let att = |_g: usize, h: u8, f: u8| i32::from((20 - i32::from(f) + i32::from(h) - 0x4C) as u8);
            let r = hoodbase_init(&mut w, typ, &ic, count, None, att, &mut rng);
            assert_eq!(r.hostility, hfa[0].to_le_bytes(), "seed {seed}");
            assert_eq!(r.fear, hfa[1].to_le_bytes(), "seed {seed}");
            assert_eq!(r.attitude, hfa[2].to_le_bytes(), "seed {seed}");
            assert_eq!((r.body, r.sprite, r.flags, r.face, r.b70, r.loyalty, r.b80), (body, sprite, flags, face, b70, loyalty, b80));
            assert_eq!(rng.seed as i32, after, "seed {seed}");
        }
    }
}
