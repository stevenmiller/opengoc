// SPDX-License-Identifier: GPL-3.0-or-later
//! Real-time combat: weapon kinds, hit chance, damage, shooting, the melee hit check and the melee result pick
//! (docs/systems/combat.md). Pure functions over the parsed tables (`formats::tables::combat`) and the game RNG;
//! every random draw is made in the original's order.

use crate::rng::GameRng;
use formats::tables::combat::{Cart, CartResult, WeaponTable};

/// Weapon / carried-item kinds. The same code is the person's carry state `+0x58` (= row of
/// `graphics\actions.txt`), the hood's own weapon `+0xC4` and the police / FBI weapon `+0x73`.
pub mod kind {
    pub const NONE: u8 = 0;
    pub const RIFLE: u8 = 1;
    pub const SHOTGUN: u8 = 2;
    pub const TOMMY_GUN: u8 = 3;
    pub const BASEBALL_BAT: u8 = 4;
    pub const CLUB: u8 = 5;
    pub const CAMERA: u8 = 6;
    pub const WOUNDED: u8 = 7;
    pub const NEWSPAPER: u8 = 8;
    pub const PISTOL: u8 = 9;
    pub const TWO_PISTOLS: u8 = 10;
    pub const KNIFE: u8 = 11;
    pub const ON_FIRE: u8 = 12;
}

/// Rows of the Hit / Damage tables (file order).
pub mod row {
    pub const PISTOL: usize = 0;
    pub const TOMMY_GUN: usize = 1;
    pub const RIFLE: usize = 2;
    pub const SHOTGUN: usize = 3;
    pub const FIST: usize = 4;
    pub const BAT_OR_CROWBAR: usize = 5;
    pub const KNIFE: usize = 6;
    pub const KICK: usize = 7;
    /// Optional firearm row for the GC2 experiment.
    pub const TWIN_PISTOLS: usize = 8;
}

/// Damage-table results.
pub mod result {
    pub const NONE: i32 = 0;
    pub const WINDED: i32 = 1;
    pub const LIGHTLY_WOUNDED: i32 = 2;
    pub const BADLY_WOUNDED: i32 = 3;
    pub const DEAD: i32 = 4;
}

/// Weapon kind → table row for firearms (`0x5A80A0` / `0x5A8140`): 1 rifle, 2 shotgun, 3 tommy gun, 4/5 bat or
/// club, 9/10 pistol (both!), 11 knife. Kind 0 (bare hands) and 6–8, 12 have no row (hit chance 0, no draw).
pub fn gun_row(weapon: u8) -> Option<usize> {
    match weapon {
        1 => Some(row::RIFLE),
        2 => Some(row::SHOTGUN),
        3 => Some(row::TOMMY_GUN),
        4 | 5 => Some(row::BAT_OR_CROWBAR),
        9 | 10 => Some(row::PISTOL),
        11 => Some(row::KNIFE),
        _ => None,
    }
}

static FIX_GC2: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gc2(on: bool) {
    FIX_GC2.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// GC2 applies to ranged combat only. Keep both lookups on the pistol row
/// when a pack or another installation lacks a usable pair of extra rows.
pub(crate) fn firearm_row(hit: &WeaponTable, dmg: &WeaponTable, weapon: u8) -> Option<usize> {
    select_firearm_row(hit, dmg, weapon, FIX_GC2.load(std::sync::atomic::Ordering::Relaxed))
}

fn select_firearm_row(hit: &WeaponTable, dmg: &WeaponTable, weapon: u8, enabled: bool) -> Option<usize> {
    if enabled && weapon == kind::TWO_PISTOLS {
        let last_hit = hit.rows.get(row::TWIN_PISTOLS).and_then(|r| r.iter().rposition(|&chance| chance > 0));
        if let (Some(last), Some(damage)) = (last_hit, dmg.rows.get(row::TWIN_PISTOLS)) {
            if damage.len() >= (last + 1) * 8 {
                return Some(row::TWIN_PISTOLS);
            }
        }
    }
    gun_row(weapon)
}

/// Carry kind → row for the melee hit check (`0x465150`; same map as the unused `0x466580`): like
/// [`gun_row`] plus bare hands (0) → fist.
pub fn melee_row(carry: u8) -> Option<usize> {
    if carry == kind::NONE {
        Some(row::FIST)
    } else {
        gun_row(carry)
    }
}

/// `table[row][index]` when `index < len(row)`, else 0 (`0x5A8400`). `index` is a byte in the original.
fn lookup(t: &WeaponTable, row: usize, index: u8) -> i32 {
    // Callers validate the optional row before selecting it.
    let r = &t.rows[row];
    if (index as usize) < r.len() {
        r[index as usize]
    } else {
        0
    }
}

/// Hit chance (percent-like, 0..105 in the shipped table) of `row` at `range` tiles (`0x5A8400`; `0x5A80A0` maps
/// the weapon first). The range is passed as a **byte**: 256 tiles and more wrap around.
pub fn hit_chance(hit: &WeaponTable, row: usize, range: i32) -> i32 {
    lookup(hit, row, range as u8)
}

/// Damage result of a hit (`0x5A8140` / `0x5A8440`): index `range·8 + (rand() & 7)` in byte arithmetic. One draw,
/// only when `(u8)(range·8)` is inside the row; otherwise 0 without a draw.
pub fn damage(dmg: &WeaponTable, row: usize, range: i32, rng: &mut GameRng) -> i32 {
    let base = (range as u8).wrapping_mul(8);
    if (base as usize) < dmg.rows[row].len() {
        let r = rng.next();
        lookup(dmg, row, base.wrapping_add((r & 7) as u8))
    } else {
        0
    }
}

/// A map position: tile `x`, `y` and the sub-tile offsets (0..95; 96 sub-units per tile).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub x: i16,
    pub y: i16,
    pub sub_x: i8,
    pub sub_y: i8,
}

/// Straight-line distance in sub-units (`0x60ACF0`, `this` = from): `(int) sqrt(dx² + dy²)` (x87 `fsqrt`, then
/// `__ftol` = truncation; exact in f64 for every reachable value).
pub fn distance(from: Pos, to: Pos) -> i32 {
    let dx = ((to.x as i32 - from.x as i32) * 96 - from.sub_x as i32 + to.sub_x as i32).abs();
    let dy = ((to.y as i32 - from.y as i32) * 96 - from.sub_y as i32 + to.sub_y as i32).abs();
    let sq = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    (sq as f64).sqrt() as i32
}

/// Range in tiles ("locations" in the table files): `distance / 0x60` (C division).
pub fn range_tiles(from: Pos, to: Pos) -> i32 {
    distance(from, to) / 0x60
}

/// What the defender brings to a hit roll, by its class (type byte `+0x0A`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Defender {
    /// 0x11 policeman / 0x13 FBI agent: `f70` (rank-like roll from the set-up) and `dodge` (`+0x72`).
    Law { f70: u8, dodge: u8 },
    /// 0x1C, 0x1D, 0x1F hoods: `stealth` (skill `+0xB0`).
    Hood { stealth: u8 },
    /// Everyone else — civilians, but also the detective 0x12, the FBI leader 0x14, the gang bosses and the
    /// 0x1A / 0x1B hoods: a random factor.
    Other,
}

/// Defence factor of a shot (`0x6F7490` & co.): `(dodge >> 3) + 1` / `(stealth >> 3) + 1`, else
/// `(rand() & 3) + 1` (one draw).
pub fn shot_defence(d: Defender, rng: &mut GameRng) -> i32 {
    match d {
        Defender::Law { dodge, .. } => (dodge >> 3) as i32 + 1,
        Defender::Hood { stealth } => (stealth >> 3) as i32 + 1,
        Defender::Other => (rng.next() & 3) + 1,
    }
}

/// Defence factor in melee (`0x465150`): police / FBI use `+0x70 >> 5` (not the dodge byte), hoods the same
/// stealth, others `(rand() & 3) + 1`.
pub fn melee_defence(d: Defender, rng: &mut GameRng) -> i32 {
    match d {
        Defender::Law { f70, .. } => (f70 >> 5) as i32 + 1,
        Defender::Hood { stealth } => (stealth >> 3) as i32 + 1,
        Defender::Other => (rng.next() & 3) + 1,
    }
}

/// The hit roll shared by shooting and melee: two draws, `v = rand() % 40 + 80` then `roll = rand() % 100 + 1`;
/// hit when `roll < chance·v·attack / (defence·100)` (int32, C division).
pub fn hit_roll(chance: i32, attack: i32, defence: i32, rng: &mut GameRng) -> bool {
    let v = rng.next() % 40 + 80;
    let threshold = chance.wrapping_mul(v).wrapping_mul(attack) / (defence * 100);
    let roll = rng.next() % 100 + 1;
    roll < threshold
}

/// Outcome of one shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shot {
    /// The hit roll succeeded.
    pub hit: bool,
    /// Damage-table result (0 when missed or outside the table).
    pub damage: i32,
    /// Result 3 or 4: the shot function returns 1 and the caller kills the target (slot `+0x30`). Results 1 and
    /// 2 have no effect at all (BUGS.md GC3).
    pub down: bool,
    /// Otherwise: the sub-tile spot of the bullet-impact puff (a type-7 effect, `0x6201F0`) on the target's tile.
    pub puff: Option<Puff>,
}

/// One shot by a hood (`0x6F7490`: weapon `+0xC4`, firearms skill `+0xB3`), policeman (`0x516860`) or FBI agent
/// (`0x425880`: weapon `+0x73`, shooting `+0x71`). `target_sub` = the target's sub-tile offsets.
/// The caller first notifies the target (its slot `+0x5C(shooter, 4)`, which may draw on its own — not here).
pub fn shoot(
    hit: &WeaponTable,
    dmg: &WeaponTable,
    weapon: u8,
    skill: u8,
    target: Defender,
    range: i32,
    target_sub: (i8, i8),
    rng: &mut GameRng,
) -> Shot {
    let attack = (skill >> 3) as i32 + 1;
    let defence = shot_defence(target, rng);
    let row = firearm_row(hit, dmg, weapon);
    let chance = row.map_or(0, |r| hit_chance(hit, r, range));
    let mut shot = Shot { hit: false, damage: 0, down: false, puff: None };
    if hit_roll(chance, attack, defence, rng) {
        shot.hit = true;
        shot.damage = row.map_or(0, |r| damage(dmg, r, range, rng));
        if shot.damage == result::BADLY_WOUNDED || shot.damage == result::DEAD {
            shot.down = true;
            return shot;
        }
    }
    shot.puff = Some(impact_puff(target_sub, rng));
    shot
}

/// The bullet-impact puff (`0x6201F0`): a type-7 effect (sprite type 0x20, constructor 0x43E100) on the target's
/// tile. Three draws: the effect's animation `+0x11 = rand() % 3` (constructor), then each sub-coordinate
/// `target + rand() % 48 − 24` (byte arithmetic), clamped to 0..95, x first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Puff {
    pub anim: u8,
    pub sub_x: u8,
    pub sub_y: u8,
}

pub fn impact_puff(target_sub: (i8, i8), rng: &mut GameRng) -> Puff {
    let anim = (rng.next() % 3) as u8;
    let mut f = |s: i8| {
        let v = s.wrapping_add((rng.next() % 48) as i8).wrapping_sub(24);
        v.clamp(0, 0x5F) as u8
    };
    let sub_x = f(target_sub.0);
    let sub_y = f(target_sub.1);
    Puff { anim, sub_x, sub_y }
}

/// After a shot that did not bring the target down, a hood keeps firing from where he stands when the target is
/// within his weapon's reach in tiles (`Hood_tick` 0x6F22D0 around 0x6F2C40), else he moves closer.
/// Rifle and tommy gun 4, shotgun 2, pistol 1, two pistols 3; other kinds never.
pub fn keeps_shooting(weapon: u8, range: i32) -> bool {
    match weapon {
        1 | 3 => range <= 4,
        2 => range <= 2,
        9 => range <= 1,
        10 => range <= 3,
        _ => false,
    }
}

/// Melee hit check (`0x465150`, attacker = a person with carry kind `+0x58`). Attack factor: bare hands, bat,
/// club → `(fists >> 3) + 1` (fists skill `+0xAD`); knife → `(knives >> 3) + 1` (`+0xB4`); anything else 1.
/// Draws: defender (maybe 1), then the two of [`hit_roll`].
pub fn melee_hit(hit: &WeaponTable, carry: u8, fists: u8, knives: u8, target: Defender, range: i32, rng: &mut GameRng) -> bool {
    let attack = match carry {
        0 | 4 | 5 => (fists >> 3) as i32 + 1,
        11 => (knives >> 3) as i32 + 1,
        _ => 1,
    };
    let defence = melee_defence(target, rng);
    let chance = melee_row(carry).map_or(0, |r| hit_chance(hit, r, range));
    hit_roll(chance, attack, defence, rng)
}

/// Whether a blow lands "from the front" (bit 0 of the fight-step flags, `0x465C20`): the two facings (0..7)
/// differ by 2..6.
pub fn from_front(attacker_facing: u8, defender_facing: u8) -> bool {
    let d = attacker_facing.abs_diff(defender_facing);
    (2..=6).contains(&d)
}

/// The defender's reaction to one melee blow (`0x465C20`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeleeResult {
    /// Index into the chosen result list.
    pub index: u8,
    pub result: CartResult,
    /// `rand() % result.damage + 1`, or 0 when the result has no damage.
    pub damage: u8,
    /// The defender's fight health (bits 10–13 of the step flags) afterwards.
    pub health: u8,
}

/// Pick the defender's reaction from `CART.txt` attack type `attack` (`0x465C20`, `this` = game `+0x6F70`):
/// list by hit / front (hit-from-front, hit-from-behind, miss-from-front, miss-from-behind); draw 1:
/// `index = rand() % count`; draw 2 only if the result has damage: `rand() % damage + 1`; on a hit the health
/// drops by that much, to 0 at most. A list with count 0 would divide by zero in the original.
pub fn melee_result(cart: &Cart, attack: usize, hit: bool, front: bool, health: u8, rng: &mut GameRng) -> MeleeResult {
    let a = &cart.attacks[attack];
    let list = match (hit, front) {
        (false, false) => &a.miss_behind,
        (false, true) => &a.miss_front,
        (true, false) => &a.hit_behind,
        (true, true) => &a.hit_front,
    };
    let index = (rng.next() % list.len() as i32) as u8;
    let result = list[index as usize];
    let damage = if result.damage != 0 { (rng.next() % result.damage as i32 + 1) as u8 } else { 0 };
    let health = if hit { if damage < health { health - damage } else { 0 } } else { health };
    MeleeResult { index, result, damage, health }
}

/// The combat bytes of a new policeman / FBI agent (`+0x70..+0x73`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LawStats {
    /// `+0x70`: the roll that decides the weapon; also the melee defence (`>> 5`).
    pub f70: u8,
    /// `+0x71`: shooting skill.
    pub shooting: u8,
    /// `+0x72`: dodge (shot defence).
    pub dodge: u8,
    /// `+0x73`: weapon kind.
    pub weapon: u8,
}

/// Policeman 0x11 set-up (`0x516240`, after `Civilian_init`, `0x58DD20` and `Body_reroll`), by difficulty
/// (game `+0x25BD`): three draws; then 2 draws × 4 for other attributes, and carry `+0x58` = weapon.
pub fn policeman_stats(difficulty: u8, rng: &mut GameRng) -> LawStats {
    let (f70, m, add) = match difficulty {
        0 => ((rng.next() % 0xC0) as u8, 26, 5),
        2 => (rng.next() as u8, 41, 15),
        _ => ((rng.next() % 0xDC) as u8, 36, 5),
    };
    let weapon = if f70 < 0x3F {
        kind::PISTOL
    } else if f70 < 0x9F {
        kind::SHOTGUN
    } else {
        kind::RIFLE
    };
    let shooting = (rng.next() % m + add) as u8;
    let dodge = (rng.next() % m + add) as u8;
    LawStats { f70, shooting, dodge, weapon }
}

/// FBI agent 0x13 set-up (`0x425430`): three draws; carry `+0x58` = weapon; then 2 draws × 4 for other
/// further traits.
pub fn fbi_agent_stats(difficulty: u8, rng: &mut GameRng) -> LawStats {
    let base: u8 = match difficulty {
        0 => 0x50,
        2 => 0x80,
        _ => 100,
    };
    let f70 = ((rng.next() & 0x7F) as u8).wrapping_add(base);
    let shooting = (rng.next() % 36 + 20) as u8;
    let dodge = (rng.next() % 36 + 20) as u8;
    let weapon = if f70 < 0xAA {
        kind::PISTOL
    } else if f70 < 0xD2 {
        kind::SHOTGUN
    } else {
        kind::TOMMY_GUN
    };
    LawStats { f70, shooting, dodge, weapon }
}

/// Index of a firearm in the weapon stocks: gang `+0x32C + 4·i`, lieutenant (0x1F) `+0x184 + 4·i`
/// (two pistols, pistol, shotgun, rifle, tommy gun).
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

/// A dying hood's weapon `+0xC4` leaves the stocks (`0x6F84B0`): his lieutenant's stock (if he has one) when it
/// is positive — then the weapon is cleared; then the gang's stock (if he is in a gang) when positive, and the
/// weapon is cleared in any case.
pub fn lose_weapon(weapon: &mut u8, lieutenant: Option<&mut [i32; 5]>, gang: Option<&mut [i32; 5]>) {
    if let Some(s) = lieutenant {
        if let Some(i) = stock_index(*weapon) {
            if s[i] > 0 {
                s[i] -= 1;
                *weapon = 0;
            }
        }
    }
    if let Some(s) = gang {
        if let Some(i) = stock_index(*weapon) {
            if s[i] > 0 {
                s[i] -= 1;
            }
        }
        *weapon = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The install's `Hit Table` and `Damage Table` (rows as the game loads them): the goldens below were recorded
    /// with them, so they come from the player's install rather than a copy in this file. `None` without one.
    fn tables() -> Option<(WeaponTable, WeaponTable)> {
        let g = formats::GameDir::locate(&[]).ok()?;
        let t = formats::tables::Tables::load(&g).ok()?;
        Some((t.hit_table, t.damage_table))
    }

    /// The one-line skip of the tests that need [`tables`].
    fn no_tables() {
        eprintln!("skipped: missing input: the install's Hit and Damage tables");
    }

    fn p(x: i16, y: i16, sx: i8, sy: i8) -> Pos {
        Pos { x, y, sub_x: sx, sub_y: sy }
    }

    /// One shot as the original functions take it: (return value, seed afterwards).
    fn shot(h: &WeaponTable, d: &WeaponTable, seed: u32, from: Pos, to: Pos, weapon: u8, skill: u8, ttype: u8, tbyte: u8) -> (u32, u32) {
        let target = match ttype {
            0x11 | 0x13 => Defender::Law { f70: 0, dodge: tbyte },
            0x1C | 0x1D | 0x1F => Defender::Hood { stealth: tbyte },
            _ => Defender::Other,
        };
        let mut rng = GameRng::new(seed);
        let s = shoot(&h, &d, weapon, skill, target, range_tiles(from, to), (to.sub_x, to.sub_y), &mut rng);
        (s.down as u32, rng.seed)
    }

    /// Golden values: the original functions run in the emulator (EmuCall oracle mode) on fabricated objects
    /// with the shipped tables: return value and the RNG seed (0x9008E4) afterwards.
    #[test]
    fn oracle_shots() {
        let Some((h, d)) = tables() else { return no_tables() };
        let c = p(10, 10, 48, 48);
        // Hood_shoot 0x6F7490
        assert_eq!(shot(&h, &d, 1, c, p(12, 10, 48, 48), 9, 80, 0x1D, 16), (0, 3403800452));
        assert_eq!(shot(&h, &d, 777, p(10, 10, 20, 48), p(10, 10, 70, 30), 3, 200, 0x10, 0), (1, 3580880541));
        assert_eq!(shot(&h, &d, 4242, c, p(11, 10, 40, 48), 2, 255, 0x11, 40), (1, 568177647));
        assert_eq!(shot(&h, &d, 99, c, p(13, 11, 48, 0), 1, 120, 0x12, 200), (0, 3562159336));
        assert_eq!(shot(&h, &d, 5, c, p(11, 10, 48, 48), 0, 120, 0x1D, 0), (0, 1812736952));
        assert_eq!(shot(&h, &d, 600, c, p(10, 10, 50, 48), 1, 255, 0x1F, 0), (1, 1612528653));
        // Police_shoot 0x516860, Fbi_shoot 0x425880
        assert_eq!(shot(&h, &d, 31337, p(20, 20, 0, 0), p(20, 20, 95, 95), 2, 30, 0x1C, 0), (1, 3606806082));
        assert_eq!(shot(&h, &d, 2, p(20, 20, 0, 0), p(21, 20, 10, 10), 3, 250, 0x13, 8), (1, 1585885983));
    }

    #[test]
    fn oracle_puffs() {
        let Some((h, d)) = tables() else { return no_tables() };
        let c = p(10, 10, 48, 48);
        let hood = Defender::Hood { stealth: 16 };
        // (seed, target, weapon) -> puff (effect +0x11, +8, +9 read back from the emulator) and seed
        for (seed, to, weapon, puff, after) in [
            (1, p(12, 10, 48, 48), 9, Puff { anim: 1, sub_x: 28, sub_y: 41 }, 3403800452u32),
            (99, p(13, 11, 48, 0), 9, Puff { anim: 0, sub_x: 41, sub_y: 6 }, 929966718),
            (5, p(11, 10, 90, 3), 0, Puff { anim: 0, sub_x: 83, sub_y: 0 }, 1812736952),
        ] {
            let mut rng = GameRng::new(seed);
            let s = shoot(&h, &d, weapon, 80, hood, range_tiles(c, to), (to.sub_x, to.sub_y), &mut rng);
            assert_eq!((s.down, s.puff, rng.seed), (false, Some(puff), after));
        }
    }

    #[test]
    fn oracle_melee_and_damage() {
        let Some((h, d)) = tables() else { return no_tables() };
        let m = |seed: u32, from: Pos, to: Pos, carry: u8, fists: u8, knives: u8, t: Defender| {
            let mut rng = GameRng::new(seed);
            (melee_hit(&h, carry, fists, knives, t, range_tiles(from, to), &mut rng), rng.seed)
        };
        let a = p(5, 5, 48, 48);
        // Melee_hit_check 0x465150
        assert_eq!(m(2024, a, p(5, 5, 60, 48), 0, 100, 0, Defender::Other), (true, 2308007389));
        assert_eq!(m(8, a, p(5, 5, 60, 48), 11, 0, 200, Defender::Law { f70: 0xC0, dodge: 0 }), (true, 1846202050));
        assert_eq!(m(13, a, p(6, 5, 60, 48), 9, 0, 0, Defender::Hood { stealth: 50 }), (false, 3220756207));
        assert_eq!(m(70, a, p(5, 6, 48, 48), 4, 255, 0, Defender::Hood { stealth: 255 }), (false, 2569797872));
        // DamageTable_gun 0x5A8140 (weapon, range)
        for (seed, weapon, range, r, after) in
            [(12345, 9, 1, 1, 2644521496u32), (54321, 2, 5, 0, 3037996592), (3, 3, 6, 1, 3173050)]
        {
            let mut rng = GameRng::new(seed);
            assert_eq!((damage(&d, gun_row(weapon).unwrap(), range, &mut rng), rng.seed), (r, after));
        }
    }

    #[test]
    fn twin_pistols_require_both_rows_and_explicit_opt_in() {
        let hit = WeaponTable { rows: vec![vec![1, 2]; 9] };
        let mut dmg = WeaponTable { rows: vec![vec![1; 16]; 8] };
        let twin = kind::TWO_PISTOLS;
        assert_eq!(select_firearm_row(&hit, &dmg, twin, true), Some(row::PISTOL));
        dmg.rows.push(vec![2; 8]);
        assert_eq!(select_firearm_row(&hit, &dmg, twin, true), Some(row::PISTOL));
        dmg.rows[8].resize(16, 2);
        assert_eq!(select_firearm_row(&hit, &dmg, twin, false), Some(row::PISTOL));
        assert_eq!(select_firearm_row(&hit, &dmg, twin, true), Some(row::TWIN_PISTOLS));
        assert_eq!(select_firearm_row(&hit, &dmg, kind::PISTOL, true), Some(row::PISTOL));
        assert_eq!(melee_row(twin), Some(row::PISTOL));
        let Some((h, d)) = tables() else { return no_tables() };
        if d.rows.len() > row::TWIN_PISTOLS {
            assert_eq!(select_firearm_row(&h, &d, twin, true), Some(row::TWIN_PISTOLS));
        }
    }

    #[test]
    fn lookups_and_rules() {
        let Some((h, d)) = tables() else { return no_tables() };
        // byte range: 256 tiles wraps to 0
        assert_eq!(hit_chance(&h, row::PISTOL, 256), 50);
        assert_eq!(hit_chance(&h, row::PISTOL, 8), 0);
        // damage outside the row: no draw
        let mut rng = GameRng::new(7);
        assert_eq!(damage(&d, row::PISTOL, 7, &mut rng), 0);
        assert_eq!(rng.seed, 7);
        assert_eq!(gun_row(kind::TWO_PISTOLS), Some(row::PISTOL));
        assert_eq!(melee_row(kind::NONE), Some(row::FIST));
        assert_eq!(gun_row(kind::NONE), None);
        assert_eq!(distance(p(0, 0, 0, 0), p(1, 1, 0, 0)), 135); // sqrt(2 * 96^2) = 135.76
        assert!(from_front(0, 4) && !from_front(0, 1) && !from_front(7, 0) && from_front(1, 7));
        assert!(keeps_shooting(kind::RIFLE, 4) && !keeps_shooting(kind::PISTOL, 2) && keeps_shooting(kind::TWO_PISTOLS, 3));
        // a hood's weapon leaves the lieutenant's stock first, the gang's only if still set
        let (mut lt, mut gang) = ([0, 1, 0, 0, 0], [0, 1, 0, 0, 0]);
        let mut w = kind::PISTOL;
        lose_weapon(&mut w, Some(&mut lt), Some(&mut gang));
        assert_eq!((w, lt[1], gang[1]), (0, 0, 1));
        let mut w = kind::PISTOL;
        lose_weapon(&mut w, Some(&mut lt), Some(&mut gang));
        assert_eq!((w, lt[1], gang[1]), (0, 0, 0));
    }

    /// `Melee_receive` 0x465C20 emulated with a fabricated one-attack CART: result id (step `+0xD`), index
    /// (`+0xF`), health (flag bits 10–13) and seed agree.
    #[test]
    fn oracle_melee_result() {
        use formats::tables::combat::AttackType;
        let r = |id, dmg| CartResult { id, trigger_frame: 3, wait_time: 0, miss_turns: 1, damage: dmg };
        let cart = Cart {
            attacks: vec![AttackType {
                id: 0,
                miss_behind: vec![r(7, 0)],
                miss_front: vec![r(7, 0), r(0, 0)],
                hit_behind: vec![r(1, 3), r(2, 3), r(8, 3)],
                hit_front: vec![r(0, 2), r(10, 0)],
            }],
        };
        // (seed, defender facing, attacker facing, hit, health) -> (id, index, health, seed)
        for (c, want) in [
            ((1u32, 0u8, 4u8, true, 5u8), (10u8, 1u8, 5u8, 2745024u32)),
            ((1, 1, 0, true, 2), (8, 2, 0, -937167229i32 as u32)),
            ((777, 0, 3, false, 9), (0, 1, 9, 168819112)),
            ((4242, 7, 0, true, 15), (2, 1, 13, -694455396i32 as u32)),
            ((31, 2, 6, true, 1), (10, 1, 1, 9165414)),
        ] {
            let mut rng = GameRng::new(c.0);
            let m = melee_result(&cart, 0, c.3, from_front(c.2, c.1), c.4, &mut rng);
            assert_eq!((m.result.id, m.index, m.health, rng.seed), want);
        }
    }

    /// `Policeman_init` 0x516240 / `FbiAgent_init` 0x425430 emulated (surrounding calls stubbed): the three
    /// combat draws, then 8 more (other attributes).
    #[test]
    fn oracle_law_stats() {
        let run = |f: fn(u8, &mut GameRng) -> LawStats, d: u8, seed: u32| {
            let mut g = GameRng::new(seed);
            let s = f(d, &mut g);
            for _ in 0..8 {
                g.next();
            }
            (s.f70, s.shooting, s.dodge, s.weapon, g.seed)
        };
        assert_eq!(run(policeman_stats, 0, 1), (41, 12, 21, kind::PISTOL, 373929026));
        assert_eq!(run(policeman_stats, 1, 4242), (31, 36, 34, kind::PISTOL, 67346199));
        assert_eq!(run(policeman_stats, 2, 99), (105, 44, 39, kind::SHOTGUN, -576002516i32 as u32));
        assert_eq!(run(fbi_agent_stats, 0, 1), (121, 55, 54, kind::PISTOL, 373929026));
        assert_eq!(run(fbi_agent_stats, 1, 777), (115, 27, 23, kind::PISTOL, 1441956714));
        assert_eq!(run(fbi_agent_stats, 2, 31337), (228, 34, 39, kind::TOMMY_GUN, 1571149898));
    }
}
