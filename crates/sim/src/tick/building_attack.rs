// SPDX-License-Identifier: GPL-3.0-or-later
//! `Building_attacked` 0x524820: tile slot `+0xD0(impact, attacker)` of the building kinds 1, 2, 4, 6, 7, 10;
//! kind 3 / 5 anchors 0x627700 and kind 9 anchors 0x58ED30 also attack their linked parts, a part forwards to its
//! anchor (0x6B7B50), kind 8 0x6FD910 also attacks the other kind-8 tiles of its block with the same `+0x44`
//! ([`attacked_at`], run 9). Called by a projectile that lands on a building tile with its flag set
//! ([`super::projectile::world_step`]) and by the smash-up order step (`order_steps3`). docs/systems/combat.md
//! "Damaged buildings".
//!
//! Impact 1 (bomb): power 40, skill = the hood's explosives `+0xB1`; 2 (fire): power 10, arson `+0xAC`; other
//! (3): power −63, fists `+0xAD` (a sound, nobody hurt: sample 0x4A, `tick::sounds::queue_sample`; impacts 1 / 2 the fire
//! sample 0x2E for 10 s). Skill 0x20 when the attacker is not a hood
//! 0x1C / 0x1D / 0x1F.
//!
//! Modelled: the controller gang's attack counter (tile `+0x3C`, 0x529000), the tile flag `+8` (slot `+0x2C`), the
//! people on the tile below power + skill are set on fire (slot `+0x90`), the controller below it too, the
//! "human gang's hood / gang" bit `+0x40` |= 2, slot `+0x84` of every class ([`slot_84`]: 0x525570, 0x627F90,
//! 0x6EE290, 0x52D0B0, 0x55EFC0, 0x6FD9D0), the random draw of the new-civilian count. Counted stubs: the reports
//! 0x43AB60, the officers' / enemy hoods' answer orders, the new burning civilians (and the 0x0F controller
//! replaced by one), Sounds are not simulated. The map marker of impacts 1 / 2: `crate::map_markers::create` (run 34 S).

use super::people::PeopleRun;
use crate::world::{ObjId, Ref, World};
use formats::save::city::{Building, TileBody};

/// The defence of a person against a burning / exploding building (the switch of 0x524820): police / FBI
/// `+0x70`, hoods 0x1C / 0x1D / 0x1F stealth `+0xB0`, anyone else 0x20.
pub fn defence(w: &World, id: ObjId) -> i32 {
    match class_of(w, id) {
        0x11..=0x14 => i32::from(crate::patrol::officer::law_bytes(w, id)[0]),
        0x1C | 0x1D | 0x1F => i32::from(super::hood_goals::hood(&w.obj(id).data).map_or(0, |h| h.skills[4])),
        _ => 0x20,
    }
}

/// Power of the impact and the attacker skill byte index (`+0xAC` + i) it uses.
pub fn power_and_skill(impact: u8) -> (i32, usize) {
    match impact {
        1 => (40, 5),
        2 => (10, 0),
        _ => (-63, 1),
    }
}

/// 0x529000: the 2-bit attack counter of gang `g` (0..3) in tile byte `+0x3C` (bits 2g..2g+1) goes 0 → 1, any
/// other value → 3 (the original adds 1 to the masked, unshifted field and saturates at 3, ORing the result in).
pub fn bump_counter(b3c: u8, g: u8) -> u8 {
    if g > 3 {
        return b3c;
    }
    let s = 2 * g;
    let v = if (b3c >> s) & 3 == 0 { 1 } else { 3 };
    b3c | v << s
}

/// 0x525570 (slot `+0x84` of kinds 1 and 10): the state `+0x38 & 7` rises to 3 (impact 1, bit 2 cleared),
/// 2 (impact 2, bits 0 / 2 cleared) or 1 (others, from 0; bits 1 / 2 cleared); `+0x38` bit 9 set, bit 11
/// cleared; the damage byte `+0x35` += level · 0x276 + skill) / 0x276 + 1 — with a gang (0x1E) as controller
/// `(skill + 0x3F) · (rand() % 21 + 80) · level' · 10 / 0x19000 + 1` (level 3 → 4) — capped at 5.
/// `gang_roll` = `Some(rand())` when the controller is a gang 0x1E (the only draw).
pub fn damage(b: &mut Building, impact: u8, skill: Option<u8>, gang_roll: Option<i32>) {
    let state = b.bits_38_a & 7;
    let level = match impact {
        1 => {
            if state < 3 {
                b.bits_38_a = (b.bits_38_a & !4) | 3;
            }
            3
        }
        2 => {
            if state < 2 {
                b.bits_38_a = (b.bits_38_a & !5) | 2;
            }
            2
        }
        _ => {
            if state == 0 {
                b.bits_38_a = (b.bits_38_a & !6) | 1;
            }
            1
        }
    };
    // +0x38 bits 3..13 live in bits_38_b: bit 9 → bit 6, bit 11 → bit 8.
    b.bits_38_b = (b.bits_38_b | 1 << 6) & !(1 << 8);
    let skill = i32::from(skill.unwrap_or(0x20));
    let v = if let Some(roll) = gang_roll {
        let level = if level == 3 { 4 } else { level };
        (skill + 0x3F) * (roll % 0x15 + 0x50) * level * 10 / 0x19000
    } else {
        (level * 0x276 + skill) / 0x276
    };
    b.b_35 = (v + 1 + i32::from(b.b_35)).min(5) as u8;
}

/// The two shapes of the "valued" damage handlers (slot `+0x84` of the business / site tiles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Valued {
    /// 0x627F90 (kinds 3 / 5 / 9 anchors) and 0x6EE290 (kinds 2 / 4): level 4 / 2 / 1 for impact 1 / 2 / other,
    /// the first `rand()` always; second-half level 3 / 6 / 10.
    Business,
    /// 0x52D0B0 (kind 6) and 0x55EFC0 (kind 7 with `+0x44` = 0): level 3 / 2 / 1; the 0x525570 formula
    /// `(level · F · 0x3F + skill) / 0x276` unless a gang 0x1E controls the tile (then a draw, level 3 counts 4);
    /// second-half level 1 / 3 / 10.
    Site,
}

/// The size factor `F` of a record's Size byte (`+0x40` legal, illegal `+0x4B`): ≤ 1 → 10, ≤ 3 → 15, else 20.
pub fn size_factor(size: u8) -> i32 {
    match size {
        0 | 1 => 10,
        2 | 3 => 15,
        _ => 20,
    }
}

/// The cap of the damage byte `+0x35` by the Size byte: 1 → 5, 0 / 2 / 3 → 8, else 10.
pub fn damage_cap(size: u8) -> i32 {
    match size {
        1 => 5,
        0 | 2 | 3 => 8,
        _ => 10,
    }
}

/// First half of a valued damage handler: state (slot `+0xCC`: 3 / 2 / 1, set outright), flag word
/// (`& !0x100 | 0x40`), damage byte `+0x35` (slot `+0xC4`) += the roll formula + 1, capped by [`damage_cap`].
/// `skill` = the attacker's skill byte or 0x20. Returns the second-half level.
pub fn valued_first(b: &mut Building, form: Valued, impact: u8, skill: i32, size: u8, gang_ctrl: bool, rng: &mut crate::rng::GameRng) -> i32 {
    let (state, lvl) = match (form, impact) {
        (Valued::Business, 1) => (3, 4),
        (Valued::Site, 1) => (3, 3),
        (_, 2) => (2, 2),
        _ => (1, 1),
    };
    b.bits_38_a = state;
    b.bits_38_b = (b.bits_38_b & !0x100) | 0x40;
    let f = size_factor(size);
    let v = match form {
        Valued::Business => {
            let roll = rng.next();
            (roll % 0x15 + 0x50) * (skill + 0x3F) * lvl * f / 0x19000
        }
        Valued::Site if gang_ctrl => {
            let l = if lvl == 3 { 4 } else { lvl };
            let roll = rng.next();
            (skill + 0x3F) * (roll % 0x15 + 0x50) * l * f / 0x19000
        }
        Valued::Site => (f * lvl * 0x3F + skill) / 0x276,
    };
    b.b_35 = (v + 1 + i32::from(b.b_35)).min(damage_cap(size)) as u8;
    match (form, lvl) {
        (Valued::Business, 1) => 3,
        (Valued::Business, 2) => 6,
        (Valued::Business, _) => 10,
        (Valued::Site, 1) => 1,
        (Valued::Site, 2) => 3,
        (Valued::Site, _) => 10,
    }
}

/// Second half: one `rand()`; `v = skill · (rand() % 21 + 80) · level · value / 63000` (64-bit, signed); the
/// tile's claim field (`+0x60` kinds 3 / 5 / 9, `+0x70` kinds 2 / 4, `+0x6C` kind 6, `+0x4C` kind 7) becomes
/// `v` when it is below it (signed compare): it keeps the largest `v` so far. Run 51 a: only the name was open (read
/// as the largest damage claim); the draw, the formula and the store are exact, so nothing depends on it.
pub fn valued_second(field: &mut u32, skill: i32, level: i32, value: i32, rng: &mut crate::rng::GameRng) {
    let roll = i64::from(rng.next() % 0x15 + 0x50);
    let v = i64::from(skill) * roll * i64::from(level) * i64::from(value) / 63000;
    if i64::from(*field as i32) < v {
        *field = v as u32;
    }
}

/// 0x6FD9D0 (slot `+0x84` of kind 8): state 3 / 2 / 1, flag word `& !0x100 | 0x40`, damage byte = 1. No draw.
pub fn kind8_damage(b: &mut Building, impact: u8) {
    b.bits_38_a = match impact {
        1 => 3,
        2 => 2,
        _ => 1,
    };
    b.bits_38_b = (b.bits_38_b & !0x100) | 0x40;
    b.b_35 = 1;
}

/// 0x5271C0 mode 6 (the site value of kind 6): `((band·5 + 75)·400 / 15 · 3 + 6000) >> 2`, band = block land >> 4.
pub fn kind6_site_value(land: u8) -> i32 {
    let band = i32::from(land >> 4);
    ((band * 5 + 75) * 400 / 15 * 3 + 6000) >> 2
}

/// Slot `+0x84(impact, attacker)` of save tile (bi, k) on its own (as the class's vtable calls it; for the
/// emulator goldens): the attacker's skill byte for this impact when he is a hood 0x1C / 0x1D / 0x1F, the
/// tile's own controller field `+0x2C`.
pub fn damage_slot(w: &mut World, bi: usize, k: usize, impact: u8, attacker: Option<ObjId>) {
    let kind = w.game.city.blocks[bi].tiles[k].kind;
    let class = tile_class(w, bi, k);
    let actor = w.tile_links.find(bi, k).and_then(|l| match l.f_2c {
        Ref::To(c) => Some(c),
        _ => None,
    });
    let (_, si) = power_and_skill(impact);
    let sk = attacker
        .filter(|&a| matches!(class_of(w, a), 0x1C | 0x1D | 0x1F))
        .and_then(|a| super::hood_goals::hood(&w.obj(a).data).map(|h| h.skills[si]));
    slot_84(w, bi, k, kind, class, impact, sk, actor);
}
/// Slot `+0x84(impact, attacker)` of save tile (bi, k): kinds 1 / 10 and linked parts 0x525570 ([`damage`]),
/// kinds 3 / 5 / 9 anchors 0x627F90, 2 / 4 0x6EE290, 6 0x52D0B0, 7 0x55EFC0 (0x525570 when `+0x44` != 0),
/// 8 0x6FD9D0. `sk` = the hood attacker's skill byte for this impact.
#[allow(clippy::too_many_arguments)]
fn slot_84(w: &mut World, bi: usize, k: usize, kind: u8, class: TileClass, impact: u8, sk: Option<u8>, actor: Option<ObjId>) {
    let gang_ctrl = actor.is_some_and(|a| class_of(w, a) == 0x1E);
    let skill = sk.map_or(0x20, i32::from);
    let (x, y) = (i32::from(tile_pos(w, bi, k).0), i32::from(tile_pos(w, bi, k).1));
    let land = w.game.city.blocks[bi].b_68;
    // the Size bytes: legal record `+0x40` (anchors: their type `+0x44`; kind 6: type game `+0x9C8` =
    // group_first[3]; kind 7: game `+0x9D0` = group_first[5]), illegal record `+0x4B` (kinds 2 / 4: type `+0x54`)
    let size = {
        let e = &w.game.economy;
        let legal = |i: usize| e.businesses.get(i).map_or(0, |r| r.b_3c[4]);
        match &w.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } => legal(usize::from(k3.b_44)),
            // a type past the 15 records would read other game memory (size 0 here); run 49 a3: not reachable, the
            // type `+0x54` comes from the saves (max 14 in all 4) or a build order's `+0x49` = the set-up panel's entry
            // (game organiser cardsel, a table row)
            TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => e.illegal.get(usize::from(k2.b_54)).map_or(0, |r| r.b_41[10]),
            TileBody::Kind6 { .. } => legal(e.group_first[3] as usize),
            TileBody::Kind7 { .. } => legal(e.group_first[5] as usize),
            _ => 0,
        }
    };
    let simple = |w: &mut World| {
        let roll = gang_ctrl.then(|| w.rng.next());
        if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
            damage(b, impact, sk, roll);
        }
    };
    let first = |w: &mut World, form: Valued| {
        building_mut(&mut w.game.city.blocks[bi].tiles[k].body).map(|b| valued_first(b, form, impact, skill, size, gang_ctrl, &mut w.rng))
    };
    match (class, kind) {
        (TileClass::Part { .. }, _) | (_, 1 | 10) => simple(w),
        (TileClass::Anchor(_), _) => {
            let Some(lvl) = first(w, Valued::Business) else { return };
            // LegalBusiness_earning_value 0x627DE0 (with its +0x56 side effect) × 6 / 5
            let (ctrl, _, has_owner, share) = crate::week::tile_controller(w, bi, k);
            let mut parts = crate::net_worth::NetWorthParts::default();
            let ev = crate::net_worth::legal_earning_value(w, bi, k, ctrl, has_owner, share, &mut parts).unwrap_or(0);
            let value = ev.wrapping_mul(6) / 5;
            if let TileBody::Kind3 { k3, .. } | TileBody::Kind5 { k3, .. } | TileBody::Kind9 { k3, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                valued_second(&mut k3.v_60, skill, lvl, value, &mut w.rng);
            }
        }
        (_, 2 | 4) => {
            let Some(lvl) = first(w, Valued::Business) else { return };
            let ty = match &w.game.city.blocks[bi].tiles[k].body {
                TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.b_54,
                _ => return,
            };
            // 0x5271C0(2, +0x54)
            let value = crate::gang_ai_handlers6::setup_price(w, x, y, 2, ty).unwrap_or(0);
            if let TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                valued_second(&mut k2.v_70, skill, lvl, value, &mut w.rng);
            }
        }
        (_, 6) => {
            let Some(lvl) = first(w, Valued::Site) else { return };
            // 0x5271C0(6, 0)
            if let TileBody::Kind6 { v_6c, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                valued_second(v_6c, skill, lvl, kind6_site_value(land), &mut w.rng);
            }
        }
        (_, 7) => {
            let sub = match &w.game.city.blocks[bi].tiles[k].body {
                TileBody::Kind7 { v_44, .. } => v_44[0],
                _ => return,
            };
            if sub != 0 {
                simple(w);
                return;
            }
            let Some(lvl) = first(w, Valued::Site) else { return };
            // 0x5271C0(2, +0x44 = 0)
            let value = crate::gang_ai_handlers6::setup_price(w, x, y, 2, 0).unwrap_or(0);
            if let TileBody::Kind7 { v_44, .. } = &mut w.game.city.blocks[bi].tiles[k].body {
                valued_second(&mut v_44[2], skill, lvl, value, &mut w.rng);
            }
        }
        (TileClass::Kind8, _) => {
            if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
                kind8_damage(b, impact);
            }
        }
        _ => {}
    }
}
fn class_of(w: &World, id: ObjId) -> u8 {
    w.obj(id).data.entity().map_or(0, |e| e.kind)
}

fn alive(w: &World, id: ObjId) -> bool {
    !w.is_removed(id) && w.obj(id).data.life_state() == Some(0)
}

/// The gang index of a controller of type 0x1C..0x1F (`+0x84 & 0x1F`; a gang object 0x1E: its player slot, which
/// is what its saved `+0x84 & 0x1F` holds in all four saves, run 49 a probe), else 0xF (slot `+0x68` 0x61FC30).
/// Whether an attack of `impact` on a tile whose controller has class `ctrl_class` and a computer-controlled gang
/// (`GangIsAi` != 0) turns the tile's repair switch (`+0x40` bit 1) on: the tail of 0x524820 before slot `+0x84`.
fn repair_switch_set(impact: u8, ctrl_class: u8, gang_is_ai: bool) -> bool {
    impact != 1 && matches!(ctrl_class, 0x1C | 0x1E) && gang_is_ai
}

fn controller_gang(w: &World, c: Option<ObjId>) -> u8 {
    crate::gang_ai_handlers7::controller_gang(w, c.map_or(Ref::Null, Ref::To))
}

/// The save tile (block index, file index) of map tile (x, y), as `Map_tile_at` 0x664D50 finds it: by the block's
/// pointer array (file index `5 · (y % 5) + x % 5`), not by the tile's own position bytes `+4` / `+5` (run 34 AA:
/// it searched those, which differ on the inner tiles of a building made by `Building_construct` 0x556110 with its
/// reproduced position bug GX5, docs/BUGS.md).
pub fn save_tile(w: &World, x: i16, y: i16) -> Option<(usize, usize)> {
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as i32, c.blocks_h as i32);
    let (x, y) = (i32::from(x), i32::from(y));
    if x < 0 || y < 0 || x >= bw * 5 || y >= bh * 5 {
        return None;
    }
    let bi = ((y / 5) * bw + x / 5) as usize;
    let k = ((y % 5) * 5 + x % 5) as usize;
    c.blocks.get(bi)?.tiles.get(k).map(|_| (bi, k))
}

/// The anchor `+0x6C` of a linked kind-3 / 9 part (save tile (bi, k) with `a != -1`): the tile at in-block (`a`, `b`)
/// of the same block (`Block_read` 0x54EE90's pointer slot `5 · a + b`; file index `5 · b + a`). `None` when `a` / `b`
/// are out of 0..5 (the original would index outside the block's 25 pointers; run 49 a3: not reachable, every
/// linked tile of the 4 saves has `a`, `b` in 0..5 and the port only ever writes −1 there).
pub fn part_anchor(w: &World, bi: usize, k: usize) -> Option<(usize, usize)> {
    let t = w.game.city.blocks.get(bi)?.tiles.get(k)?;
    if !(0..5).contains(&t.a) || !(0..5).contains(&t.b) {
        return None;
    }
    let ak = (t.b * 5 + t.a) as usize;
    w.game.city.blocks[bi].tiles.get(ak).map(|_| (bi, ak))
}

fn building_mut(b: &mut TileBody) -> Option<&mut Building> {
    use TileBody::*;
    match b {
        Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. } | Kind4 { building, .. } | Kind5 { building, .. }
        | Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. } | Kind10 { building } => {
            Some(building)
        }
        _ => None,
    }
}

/// The class of a building tile as the slots `+0xD0` / `+0x84` see it (vtables checked with VtSlot, run 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileClass {
    /// Kinds 1 / 2 / 4 / 6 / 7 / 10: `+0xD0` = `Building_attacked` 0x524820 itself.
    Plain(u8),
    /// Kind 3 / 5 anchor (vtables 0x780AC0 / 0x77E140, `+0xD0` 0x627700) or kind 9 anchor (0x77FF68, 0x58ED30):
    /// itself, then every linked part of that kind in its block whose anchor it is.
    Anchor(u8),
    /// Linked part of a kind 3 / 9 business (`a != -1`, vtable 0x781260): `+0xD0` 0x6B7B50 forwards to the
    /// anchor's `+0xD0`; its `+0x68`, `+0x2C`, `+0x88` / `+0x8C`, `+0xC8`, `+0xCC`, `+0xC0` / `+0xC4` forward to
    /// the anchor (`+0x6C`), but its `+0x84` is `Building_damage` 0x525570 on its own fields (0x6B7C30).
    Part { kind: u8, anchor: (usize, usize) },
    /// Kind 8 (vtable 0x781A10, `+0xD0` 0x6FD910): itself, then every other kind-8 tile of its block with the same
    /// byte `+0x44`.
    Kind8,
    /// Kinds 0, 12, 13 (no building).
    None,
}

/// The [`TileClass`] of the save tile (bi, k). A part's anchor `+0x6C` is not saved: `Block_read` 0x54EE90 sets it
/// after reading the block to the block's tile pointer `5 · a + b`, i.e. the tile at in-block (`a`, `b`) of the
/// part's own block (run 34 AC: not through the part's position bytes `+4` / `+5`, which bug GX5 can move to
/// another block).
pub fn tile_class(w: &World, bi: usize, k: usize) -> TileClass {
    let t = &w.game.city.blocks[bi].tiles[k];
    match t.kind {
        1 | 2 | 4 | 6 | 7 | 10 => TileClass::Plain(t.kind),
        3 | 9 if t.a != -1 => match part_anchor(w, bi, k) {
            Some(a) if a != (bi, k) => TileClass::Part { kind: t.kind, anchor: a },
            _ => TileClass::None,
        },
        3 | 5 | 9 => TileClass::Anchor(t.kind),
        8 => TileClass::Kind8,
        _ => TileClass::None,
    }
}

/// The map position of save tile (bi, k) (where `Map_tile_at` finds it; its list `+0x20` is the World's tile list
/// there).
pub fn map_pos(w: &World, bi: usize, k: usize) -> (i16, i16) {
    let bw = (w.game.city.blocks_w as usize).max(1);
    (((bi % bw) * 5 + k % 5) as i16, ((bi / bw) * 5 + k / 5) as i16)
}

fn tile_pos(w: &World, bi: usize, k: usize) -> (i16, i16) {
    let b = &w.game.city.blocks[bi].tiles[k].base;
    ((b.b_4 as i16), (b.b_5 as i16))
}

/// Tile slot `+0xD0(impact, attacker)` of the building tile (x, y).
pub fn attacked(w: &mut World, r: &mut PeopleRun, x: i16, y: i16, impact: u8, attacker: Option<ObjId>) {
    let Some((bi, k)) = save_tile(w, x, y) else { return };
    attacked_at(w, r, bi, k, impact, attacker);
}

/// The save tiles of block `bi` in the order of the block's 25 tile pointers (block `+0`, slot `x · 5 + y` of the
/// in-block position: column by column, as `Map_tile_at` 0x664D50 indexes them), which the whole-building loops of
/// slot `+0xD0` (0x627700, 0x58ED30, 0x6FD910) and 0x5560B0 walk; the save stores the tiles row by row.
pub fn block_slot_order(w: &World, bi: usize) -> Vec<usize> {
    // by the file index (5 · y + x), not the tiles' position bytes (run 34 AC: bug GX5 sets those alike)
    let n = w.game.city.blocks.get(bi).map_or(0, |b| b.tiles.len());
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&j| (j % 5, j / 5));
    order
}

/// The block whose tiles the whole-building loops of slot `+0xD0` (0x627700, 0x58ED30, 0x6FD910) walk: the block of
/// the attacked tile's own position bytes `+4` / `+5` (`Map_width_blocks`, `(+5 / 5) · w + +4 / 5`), not the block
/// it is in (run 34 AC, emulator `run34_tilelookup` gx5_b2: after a GX5 build the anchor's bytes point at another
/// block, so its parts are not attacked). `None` when the bytes are off the map: the original then reads past the
/// block pointer array and crashes (docs/BUGS.md GX6, emulator gx5_b7: a call through a garbage vtable after the
/// anchor's own `Building_attacked`); here the loop is skipped (the anchor alone is attacked, as far as the
/// original got).
fn bytes_block(w: &World, bi: usize, k: usize) -> Option<usize> {
    let (x, y) = tile_pos(w, bi, k);
    let c = &w.game.city;
    let (bw, bh) = (c.blocks_w as usize, c.blocks_h as usize);
    let (bx, by) = (x as usize / 5, y as usize / 5);
    (bx < bw && by < bh).then_some(by * bw + bx).filter(|&b| b < c.blocks.len())
}

/// Tile slot `+0xD0` of save tile (bi, k) by class: 0x524820, 0x627700 / 0x58ED30 (anchors), 0x6B7B50 (parts),
/// 0x6FD910 (kind 8).
pub fn attacked_at(w: &mut World, r: &mut PeopleRun, bi: usize, k: usize, impact: u8, attacker: Option<ObjId>) {
    let class = tile_class(w, bi, k);
    if !matches!(class, TileClass::Part { .. } | TileClass::None) {
        crate::incidents::attack(w, bi, k, impact, attacker);
    }
    match class {
        TileClass::Plain(_) => building_attacked(w, r, bi, k, impact, attacker),
        TileClass::Part { anchor, .. } => attacked_at(w, r, anchor.0, anchor.1, impact, attacker),
        TileClass::Anchor(kind) => {
            building_attacked(w, r, bi, k, impact, attacker);
            // the block's 25 tile pointers in order (column by column, `block_slot_order`; run 34 X2: the marker
            // list order showed it): tiles whose kind (slot +0x20) is 3 (0x627700) / 9 (0x58ED30) and whose anchor
            // (+0x11C) is this tile get 0x6B7B70 = Building_attacked on the part (ECX kept). A linked part's +0x20
            // (0x6B79A0) is its anchor's (+0x6C), not its saved kind (run 46 n: the kind-3 parts of a kind-9 anchor
            // are all attacked, 8 markers in the original), so this is every part of a kind-3 or kind-9 anchor and
            // none of a kind-5 anchor
            let part_kind = if kind == 9 { 9 } else { 3 };
            if kind != part_kind {
                return;
            }
            let Some(ab) = bytes_block(w, bi, k) else { return };
            for j in block_slot_order(w, ab) {
                if matches!(tile_class(w, ab, j), TileClass::Part { anchor, .. } if anchor == (bi, k)) {
                    building_attacked(w, r, ab, j, impact, attacker);
                }
            }
        }
        TileClass::Kind8 => {
            building_attacked(w, r, bi, k, impact, attacker);
            let sub = |t: &formats::save::city::Tile| match t.body {
                TileBody::Kind8 { b_44, .. } => Some(b_44),
                _ => None,
            };
            let mine = sub(&w.game.city.blocks[bi].tiles[k]);
            // the block's 25 tile pointers in order (`block_slot_order`), as 0x58ED30 (the block of the bytes)
            let Some(ab) = bytes_block(w, bi, k) else { return };
            for j in block_slot_order(w, ab) {
                let t = &w.game.city.blocks[ab].tiles[j];
                if (ab, j) != (bi, k) && t.kind == 8 && sub(t) == mine {
                    building_attacked(w, r, ab, j, impact, attacker);
                }
            }
        }
        TileClass::None => r.stubs.hit("tile slot +0xD0 on a tile without a building"),
    }
}

/// `Building_attacked` 0x524820 with `this` = save tile (bi, k) (a linked part forwards its slots `+0x68`,
/// `+0x2C`, `+0xC8` to its anchor, see [`TileClass::Part`]).
fn building_attacked(w: &mut World, r: &mut PeopleRun, bi: usize, k: usize, impact: u8, attacker: Option<ObjId>) {
    let (x, y) = tile_pos(w, bi, k);
    let kind = w.game.city.blocks[bi].tiles[k].kind;
    let class = tile_class(w, bi, k);
    // the tile the forwarded slots act on
    let (fb, fk) = match class {
        TileClass::Part { anchor, .. } => anchor,
        _ => (bi, k),
    };
    let link_ctrl = |w: &World, bi: usize, k: usize| {
        w.tile_links.find(bi, k).and_then(|l| match l.f_2c {
            Ref::To(c) => Some(c),
            _ => None,
        })
    };
    // the controller field +0x2C read directly (people part, +0x40 bit, 0x525570)
    let actor = link_ctrl(w, bi, k);
    let attacker_hood = attacker.is_some_and(|a| matches!(class_of(w, a), 0x1C | 0x1D | 0x1F));
    let (power, si) = power_and_skill(impact);
    let skill_byte = attacker.filter(|_| attacker_hood).and_then(|a| super::hood_goals::hood(&w.obj(a).data).map(|h| h.skills[si]));
    let skill = skill_byte.map_or(0x20, i32::from);
    let sum = power + skill;

    // slot +0x68 (forwarded) → 0x529000 on this tile: the controller gang's attack counter
    let g = controller_gang(w, link_ctrl(w, fb, fk));
    if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
        b.b_3c = bump_counter(b.b_3c, g);
        crate::gang_bits::tile_attack_bump(w, bi, k, usize::from(g));
    }
    // impact 3 (fists, smash up): `Sound_bomb` 0x6ABBE0 = sample 0x4A at the tile (despite its name; tick::sounds)
    if !matches!(impact, 1 | 2) {
        super::sounds::queue_sample(w, i32::from(x) * 0x60, i32::from(y) * 0x60, super::sounds::SAMPLE_SMASH, 0);
    }
    // slot +0x2C (forwarded)(slot +0x28 of this | bit): Tile_set_hot_spot 0x61F7F0, tile +8 and the block's
    // trouble counter +0x76 (World::set_hot_spot)
    let own8 = w.game.city.blocks[bi].tiles[k].base.b_8;
    match impact {
        1 => w.set_hot_spot(fb, fk, own8 | 1),
        2 => w.set_hot_spot(fb, fk, own8 | 4),
        _ => {}
    }

    if power > 0 {
        // the tile's own list +0x20 (iterator 0x61EF40 on the tile; run 34 AC: the list of its map position, not of
        // its position bytes, which bug GX5 moves; the new civilians below do take the bytes)
        let (lx, ly) = map_pos(w, bi, k);
        let people: Vec<ObjId> = w.tile_people.at(lx, ly).to_vec();
        for id in people {
            if w.is_removed(id) {
                continue;
            }
            let c = class_of(w, id);
            if defence(w, id) < sum {
                if c > 0x0F {
                    if alive(w, id) {
                        crate::incidents::wound(w, id, attacker, crate::incidents::Cause::impact(impact));
                        report_burned(w, r, id, impact);
                    }
                    super::hood_goals::set_on_fire(w, r, id);
                }
            } else if attacker.is_none() {
                // the original reads the attacker's type unchecked here (docs/BUGS.md GC4)
            } else if attacker_hood {
                let other_gang = || {
                    let fa = w.obj(attacker.unwrap()).data.hood_base().map_or(0, |h| h.flags);
                    let fp = w.obj(id).data.hood_base().map_or(0, |h| h.flags);
                    (fa ^ fp) & 0x1F != 0
                };
                let gangster = matches!(c, 0x1C | 0x1F) && other_gang();
                if matches!(c, 0x12 | 0x14) || gangster {
                    answer_order(w, r, id, attacker.unwrap(), gangster);
                }
            }
        }
        // slot +0xC8 (forwarded; state +0x38 & 7) == 0: rand() % 3 new burning civilians on the tile
        let state = building_mut(&mut w.game.city.blocks[fb].tiles[fk].body).map_or(0, |b| b.bits_38_a & 7);
        if state == 0 {
            let n = w.rng.next() % 3;
            for _ in 0..n {
                new_burning_civilian(w, r, x, y, impact, attacker);
            }
        }
        if let Some(a) = actor {
            let c = class_of(w, a);
            if c == 0x0F && alive(w, a) {
                if sum > 0x20 {
                    replace_actor_controller(w, r, a, x, y, impact, attacker);
                }
            } else if defence(w, a) < sum && c > 0x0F && c != 0x1E {
                if alive(w, a) {
                    crate::incidents::wound(w, a, attacker, crate::incidents::Cause::impact(impact));
                    report_burned(w, r, a, impact);
                }
                super::hood_goals::set_on_fire(w, r, a);
            }
        }
    }

    // the controller may have changed (0x0F replaced: +0x2C cleared by its slot +8)
    let actor = link_ctrl(w, bi, k);
    // impacts other than 1: a hood / gang boss whose gang `GangIsAi` 0x46C4B0 reports as computer-controlled as the
    // controller → +0x40 |= 2 (bits_40_lo bit 6, the repair switch: a computer gang's repairs run by themselves,
    // the player switches his own on with the window's button). Native comparison (exact-orders lane): a player's own
    // building smashed up keeps the switch as it was.
    if let Some(a) = actor {
        if repair_switch_set(impact, class_of(w, a), {
            let g = controller_gang(w, Some(a));
            usize::from(g) < w.gang_bytes() && crate::week::gang_is_ai(w, usize::from(g))
        }) {
            if let Some(b) = building_mut(&mut w.game.city.blocks[bi].tiles[k].body) {
                b.bits_40_lo |= 1 << 6;
            }
        }
    }

    // slot +0x84(impact, attacker)
    let sk = if attacker_hood { skill_byte } else { None };
    slot_84(w, bi, k, kind, class, impact, sk, actor);
    if matches!(impact, 1 | 2) {
        // `Sound_fire` 0x6ABC40(x, y, 10 000 ms): sample 0x2E
        super::sounds::queue_sample(w, i32::from(x) * 0x60, i32::from(y) * 0x60, super::sounds::SAMPLE_FIRE, 10_000);
        // a map marker on the tile (`MapMarker_ctor_on_tile` 0x51CC80 with the tile's state, slot +0xC8 forwarded),
        // appended to game list +0xA4 (0x52AF30): crate::map_markers
        let state = building_mut(&mut w.game.city.blocks[fb].tiles[fk].body).map_or(0, |b| b.bits_38_a & 7);
        crate::map_markers::create(w, x, y, state);
    }
}

/// `LastWeekReport_burned` 0x43AB60(person, flag) on the report (global 0x7C0038), called for a living person set
/// on fire by a building attack (flag = impact != 1): unless an entry of kind 6 for his id (`+0x40`) is already in
/// the list (`+0x43C`), a kind-6 entry {`+0` id, `+0xD/+0xE` his x / y bytes, `+8` a `ReportKind6` object: `+0`
/// sex (`+0x28` bit 0) with bit 7 for a boss, `+1` name group (`+0x28` bits 1–4), `+2/+3` face `+0x3C/+0x3D`,
/// `+4` the flag, `+5` nickname `+0x70` (0x1C / 0x1D / 0x1F, else 0), `+8` class, `+0xC` bits 0–14 of `+0x24`
/// with bit 15 for 0x1C / 0x1D / 0x1E / 0x1F, `+0x10` id (not saved)} is appended. No draws.
/// A boss (0x1E) also gets his three name strings: [`super::death_report::report_kind6`].
pub fn report_burned(w: &mut World, _r: &mut PeopleRun, id: ObjId, impact: u8) {
    super::death_report::report_kind6(w, id, u8::from(impact != 1));
}

/// The answer of a person on the attacked tile who withstood it (defence >= power + skill) to a hood attacker
/// (0x524C9C..): a heap order (`Order_ctor` 0x568670: one order id) of type 0x1A, place `+0x14` = the attacker's
/// position (`+4..+9`), target `+0x1C` = the attacker, flags as constructed; given with `Detective_take_order`
/// 0x74A4C0 (0x12) / `FbiLeader_take_order` 0x587310 (0x14) ([`crate::patrol::messages::take_order`]) or
/// `Gangster_take_order` 0x4C8A70 (0x1C / 0x1F of another gang, [`super::gangster_orders::take_order`]); both
/// copy it into a new order object (a second order id is drawn, but `Order_copy` keeps the heap order's ids: emulator,
/// `spot_order_golden`). The heap order is then deleted. The person's life state
/// is not tested.
fn answer_order(w: &mut World, r: &mut PeopleRun, id: ObjId, attacker: ObjId, gangster: bool) {
    let Some(e) = w.obj(attacker).data.entity().map(|e| e.pos.clone()) else { return };
    let mut head = super::people::new_order(r.next_order_id);
    head.f_10 = 0x1A;
    head.pos_14 = e;
    let Some(mut q) = r.load(w, id) else { return };
    if gangster {
        let new = super::gangster_orders::NewOrder { head, goals: Default::default(), target: Some(attacker) };
        super::gangster_orders::take_order(&mut q, w, r, new);
    } else {
        let st = crate::patrol::officer::Street::build(w);
        crate::patrol::messages::take_order(&mut q, w, r, &st, head, Some(attacker));
    }
    r.store(w, &q);
}

/// The 0x0F controller (an independent owner, alive) replaced by a burning civilian when power + skill > 0x20
/// (0x5250F0..): `new Civilian` (0x5D1D20, no `Civilian_init`), `Civilian_from_actor` 0x5DC300 (0x5A1730 copies
/// the actor fields, type 0x10), position = the tile (sub-tile 0x30 / 0x30, slot `+4`), the report 0x43AB60 (not
/// modelled), slot `+0x90` (set on fire), `List_add_unique` on game list `+0x04`; the actor leaves list `+0x27C` and
/// its slot `+8` 0x5A3830 runs: when its home tile (`+0x3E` / `+0x3F`) is a building it controls,
/// `Tile_set_controller(0)` (tile `+0x34` = 4, flag 0x10 of `+0x28`), life state 3.
///
/// Run 51 g (decompiles of 0x5DC300, `Actor_copy_fields` 0x5A1730, `Entity_assign` 0x712850, `Civilian_ctor`): the new
/// civilian is the constructed one ([`crate::world::ctor_civilian`]: no route, `+0x58` / `+0x59` / `+0x5C` / `+0x60`
/// = 0, `+0x64` = 0x80018) with the actor part assigned: the whole entity (type, `+4..+0x11`; its slot `+4` =
/// `Civilian_set_pos` at the actor's place first, overwritten by the tile's below), `+0x18..+0x23`, `+0x3C..+0x3F`,
/// the id `+0x40` (the retired actor keeps the same id), `+0x44`, `+0x48` / `+0x4C`, `+0x24` bits 0-29 (life state
/// included), `+0x28` bits 0-6 and the seen slots `+0x2C..` of that count; `+0x24` bits 30-31 and `+0x28` bit 7 stay
/// the constructor's 0 (saved bytes 9 and 10 of the save layout). Before: the first resident's Civilian fields and
/// every actor bit, without the `+0x2C` / `+0x48` links.
fn replace_actor_controller(w: &mut World, r: &mut PeopleRun, actor: ObjId, x: i16, y: i16, impact: u8, attacker: Option<ObjId>) {
    use crate::world::{Class, GameList, ObjData};
    let Some(src) = w.obj(actor).data.actor().cloned() else {
        r.stubs.hit("Building_attacked: controller 0x0F replaced without an actor part");
        return;
    };
    let mut c = crate::world::ctor_civilian(w.layout);
    c.base.base = src;
    c.base.base.base.kind = 0x10;
    let (sex_i, _) = crate::new_game::sex_group_index(w.layout);
    let b = &mut c.base.base.bits_24.0;
    if let Some(v) = b.get_mut(9) {
        *v = 0;
    }
    if sex_i == 11 {
        if let Some(v) = b.get_mut(10) {
            *v = 0;
        }
    }
    let links = crate::actions::copied_links(w, actor, &[]);
    let id = w.add_object(Class::Civilian, ObjData::Civilian(Box::new(c)), None);
    w.obj_mut(id).links.extend(links);
    w.reindex();
    if let Some(mut p) = r.load(w, id) {
        super::people::civilian_set_pos(&mut p.body, r.d.map, crate::behaviour::Pos { x, y, sx: 0x30, sy: 0x30 });
        r.store(w, &p);
    }
    if alive(w, id) {
        crate::incidents::wound(w, id, attacker, crate::incidents::Cause::impact(impact));
        report_burned(w, r, id, impact);
    }
    super::hood_goals::set_on_fire(w, r, id);
    w.list_add_unique(GameList::Residents, id);
    // the actor's slot +8 0x5A3830: `retire` runs its home-tile release (`actor_release_home`, run 50 d6; run 51 d:
    // the extra call here before it is gone, it found nothing the second time)
    crate::actions::retire(w, actor);
}

/// The tile whose controller `+0x2C` the slots `+0xA8` / `+0xAC` of save tile (bi, k) read / set: a linked kind-3 / 9
/// part forwards both to its anchor `+0x6C` (0x6B7880 / 0x6B7890, [`part_anchor`]); kinds 6 / 7 / 8 (`+0xA8`
/// 0x52D030 / 0x55ED70 / 0x6FDAD0, `+0xAC` 0x52CFA0 / 0x55ECE0 / 0x6FDA40) take `Tile_anchor` 0x5C4610 of the
/// tile's **own** `+4` / `+5`: the same position = the tile itself (0x525700 / `Tile_set_controller` 0x525710), else
/// the slot of the tile `Map_tile_at` 0x664D50 gives there (run 34 AC). The chain is cut after 8 steps (the original
/// recurses as long as the anchors lead on; an anchor off the map would be a NULL call): not reached, run 50 a2 probe
/// `run50a2_probe::controller_chain_lengths` over 525 saves (shipped + kept, with the door records): every kind 1..11
/// tile settles after at most 1 step (3.9 M tiles: 1.63 M at once, 2.28 M after one step), never off the map, never a
/// loop.
pub fn controller_slot_tile(w: &World, map: &crate::map::Map, bi: usize, k: usize) -> (usize, usize) {
    use super::tile_virtuals::TileView;
    let mut cur = (bi, k);
    for _ in 0..8 {
        let t = &w.game.city.blocks[cur.0].tiles[cur.1];
        match t.kind {
            3 | 9 if t.a != -1 => match part_anchor(w, cur.0, cur.1) {
                Some(a) if a != cur => cur = a,
                _ => return cur,
            },
            6..=8 => {
                let (x, y) = (i32::from(t.base.b_4), i32::from(t.base.b_5));
                let a = super::tile_virtuals::WorldTiles { w, map }.anchor(x, y);
                if a == (x, y) {
                    return cur;
                }
                match save_tile(w, a.0 as i16, a.1 as i16) {
                    Some(n) => cur = n,
                    None => return cur,
                }
            }
            _ => return cur,
        }
    }
    cur
}

/// The home-tile part of the actor's slot `+8` (`Actor_retire` 0x5A3830): the tile at its home `+0x3E` / `+0x3F`
/// (`Map_tile_at`), when of kind 1..11 (vt `+0x20`) and its slot `+0xA8` names the actor, gets slot `+0xAC(0)`
/// ([`controller_slot_tile`], `Tile_set_controller(0)`: tile `+0x34` = 4, flag 0x10 of `+0x28`). Run 34 AA: a linked
/// kind-3 / 9 part forwards to its anchor (emulator: the kind-9 anchor (13, 27) of Week 25.011, whose actor lives on
/// its part (13, 28), gets +0x28 = 0x10, +0x34 = 4 after a bomb); run 34 AC: kinds 6 / 7 / 8 forward to their
/// `Tile_anchor` (emulator: the kind-7 actor 0x46 of Week 25.011, home (138, 98), anchor (136, 96)). Returns the tile.
pub fn actor_release_home(w: &mut World, map: &crate::map::Map, actor: ObjId) -> Option<(usize, usize)> {
    let home = w.obj(actor).data.actor().map(|a| (i16::from(a.f_3e), i16::from(a.f_3f)));
    let tile = home.and_then(|(hx, hy)| save_tile(w, hx, hy)).filter(|&(hb, hk)| (1..12).contains(&(w.game.city.blocks[hb].tiles[hk].kind as i8)));
    let tile = tile.map(|(hb, hk)| controller_slot_tile(w, map, hb, hk)).filter(|&(hb, hk)| {
        w.tile_links.find(hb, hk).and_then(|l| l.f_2c.obj()) == Some(actor)
    });
    // Tile_set_controller(0) calls the actor's slot +8 itself (retire); the outer call finishes it (retire is
    // idempotent). Retired, not freed (life state 3, game list +0x24; run 15, was `remove_object`).
    if let Some((hb, hk)) = tile {
        crate::tile_controller::set_controller(w, hb, hk, None);
    }
    tile
}

/// One new burning civilian of 0x524820 (0x524F6B..): `new Civilian` (0x5D1D20), `Civilian_init` 0x5D1FB0
/// (vtable `+0x0C`, the random set-up of [`World::create_civilians`]), position = the attacked tile with sub-tile
/// 0x30 / 0x30 (`Pos_ctor` 0x606340 + slot `+4` = `Civilian_set_pos` 0x5D1E50), the report 0x43AB60 (alive: always;
/// no draws, not modelled), slot `+0x90` (set on fire) and appended to game list `+0x04` (residents).
/// The fields are [`World::create_civilians`]'s (since run 51 d the constructed object's plus the init's, no
/// resident template). Run 51 g: `Person_init` (in `Civilian_init`) gives him a new empty route (`Order_ctor`: the
/// next order serial, place (-1, -1)), so slot `+0x90` finds an order and makes none (before: the route was dropped
/// and slot `+0x90` made one at his position, same serial count); the serial is the tick's counter
/// ([`PeopleRun::next_order_id`]), not the World's copy `create_civilians` advances outside a tick. Without the
/// data-file tables a counted stub (the RNG then goes out of step).
fn new_burning_civilian(w: &mut World, r: &mut PeopleRun, x: i16, y: i16, impact: u8, attacker: Option<ObjId>) {
    let serial = w.order_serial;
    let made = w.create_civilians(1);
    w.order_serial = serial;
    let Some(&id) = made.first() else {
        r.stubs.hit("Building_attacked: new burning civilian without data-file tables");
        return;
    };
    let Some(mut p) = r.load(w, id) else { return };
    p.body.life = 0;
    p.order = Some(super::people::new_order(r.next_order_id));
    p.goals.clear();
    super::people::civilian_set_pos(&mut p.body, r.d.map, crate::behaviour::Pos { x, y, sx: 0x30, sy: 0x30 });
    r.store(w, &p);
    crate::incidents::wound(w, id, attacker, crate::incidents::Cause::impact(impact));
    report_burned(w, r, id, impact);
    super::hood_goals::set_on_fire(w, r, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The repair switch is set for a computer gang's hood / boss only, never by a bomb (impact 1).
    #[test]
    fn repair_switch_follows_gang_is_ai() {
        for impact in [2u8, 3] {
            assert!(repair_switch_set(impact, 0x1C, true));
            assert!(repair_switch_set(impact, 0x1E, true));
            assert!(!repair_switch_set(impact, 0x1C, false), "a player's own building is left alone");
            assert!(!repair_switch_set(impact, 0x1E, false));
            assert!(!repair_switch_set(impact, 0x0F, true), "a civilian controller");
        }
        assert!(!repair_switch_set(1, 0x1C, true), "a bomb never sets it");
    }

    #[test]
    fn counter() {
        assert_eq!(bump_counter(0, 0), 1);
        assert_eq!(bump_counter(1, 0), 3);
        assert_eq!(bump_counter(2, 0), 3);
        assert_eq!(bump_counter(0, 1), 4);
        assert_eq!(bump_counter(4, 1), 12);
        assert_eq!(bump_counter(0x80, 3), 0xC0);
        assert_eq!(bump_counter(0, 0xF), 0);
    }

    /// Emulator golden rows of 0x525570 (EmuCall, tile at 0x20000000 without a controller): (impact, attacker skill
    /// byte or None for a non-hood / no attacker, +0x38 before, +0x35 before, +0x38 after, +0x35 after).
    #[test]
    fn damage_golden() {
        let rows: [(u8, Option<u8>, u32, u8, u32, u8); 4] =
            [(1, Some(0x50), 1, 2, 515, 5), (2, None, 0, 0, 514, 3), (3, Some(0xC8), 0x800, 1, 513, 3), (1, None, 4, 0, 516, 4)];
        for (impact, skill, v38, b35, want38, want35) in rows {
            let mut b = Building {
                bits_28: 0,
                b_34: 0,
                b_35: b35,
                bits_40_hi: 0,
                bits_38_a: (v38 & 7) as u8,
                bits_38_b: ((v38 >> 3) & 0x7FF) as u16,
                bits_38_c: 0,
                b_3c: 0,
                bits_40_lo: 0,
            };
            damage(&mut b, impact, skill, None);
            assert_eq!(u32::from(b.bits_38_a) | u32::from(b.bits_38_b) << 3, want38, "impact {impact}");
            assert_eq!(b.b_35, want35, "impact {impact}");
        }
    }
}
