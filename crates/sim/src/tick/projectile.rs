// SPDX-License-Identifier: GPL-3.0-or-later
//! Projectiles (`Type7219`, game list `+0x23CC`; combat.md "Projectiles"): `Projectile_spawn` 0x6651D0 /
//! `Projectile_setup` 0x721AC0 and `Projectile_tick` 0x721DD0 (slow half, B15), with their effects on the impact
//! tile: `Projectile_burn_people` 0x7224D0 (slot `+0x90`, set on fire) and `Projectile_blast_people` 0x722610
//! (slot `+0x30`, die), the building's slot `+0xD0` ([`super::building_attack`], `Building_attacked` 0x524820).
//!
//! Kinds: 0 thrown fire bomb (sprite type 10, burns), 1 thrown at a building only (11), 2 a burning patch without
//! a target (12, scattered, animation only), 3 a thrown bomb (11, blast). The live projectiles are kept in
//! `World::projectiles` (not written back to chunk 5 yet; every shipped save has none).

use super::goals;
use crate::behaviour::Pos;
use crate::rng::GameRng;
use crate::world::{Class, Link, ObjData, ObjId, Ref, World};
use formats::save::objects::chunks::Type7219;
use formats::save::objects::{Entity, Pos as SavePos};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projectile {
    /// `+0x18`.
    pub kind: u8,
    /// `+0x04`.
    pub pos: Pos,
    /// `+0x0C` sprite type (vehicle / street-furniture sprites).
    pub sprite: u16,
    /// `+0x0E`, `+0x0F`, `+0x10`, `+0x11`: facing, frame, second facing, animation (0 flying, 1 impact).
    pub dir: u8,
    pub frame: u8,
    pub dir2: u8,
    pub anim: u8,
    /// `+0x1A`, `+0x1C`: step per speed unit (sub-units).
    pub vx: i16,
    pub vy: i16,
    /// `+0x1E`: height above the ground, from the arc table 0x7BFC20 ([`arc_height`]; run 48 a, exe bytes).
    pub height: u8,
    /// `+0x20` duration, `+0x24` progress.
    pub duration: i32,
    pub progress: i32,
    /// `+0x28` the thrower (passed to the building's slot `+0xD0`).
    pub owner: Option<ObjId>,
    /// `+0x2C`: may damage a building.
    pub flag: u8,
}

/// What a projectile does on a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Flying,
    /// Over: delete it (and take it off its tile).
    Done(Option<Impact>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Impact {
    /// Kind 0 on a non-building tile: people near the impact get slot `+0x90` (set on fire).
    Burn,
    /// Kind 3 on a non-building tile: people near get slot `+0x30` (die).
    Blast,
    /// On a building tile (kinds 1..11) with the flag: the tile's slot `+0xD0(code, owner)` (2 fire bomb, 3 kind 1
    /// plus a sound on the block, 1 bomb).
    Building(u8),
}

fn sign(v: i32) -> i32 {
    v.signum()
}

/// `Projectile_setup` 0x721AC0. `to` = the target position (the throw goal's `+8`); `None` for the burning patch
/// (kind 2: 4 draws for a scatter of up to ±14 sub-units, duration `rand() % 25 + 20`, start frame
/// `rand() % frames`) and the target-less kinds 0 / 3 (duration 0xA6). With a target: the start moves 10
/// sub-units towards it along the larger axis (x unless the target is in the same column), the step vector has
/// length 12 at the angle to the target, the duration = the remaining distance / the larger step, the facings
/// from the game's facing tables (`+0x94C` / `+0x955`) by the signs of the offset.
pub fn setup(kind: u8, from: Pos, to: Option<Pos>, owner: Option<ObjId>, flag: u8, sin: &[i32], frames: &dyn Fn(u16, u8, u8) -> u8, rng: &mut GameRng) -> Projectile {
    let mut p = Projectile {
        kind,
        pos: from,
        sprite: 0,
        dir: 0,
        frame: 0,
        dir2: 0,
        anim: 0,
        vx: 0,
        vy: 0,
        height: 0,
        duration: 0,
        progress: 0,
        owner,
        flag,
    };
    let Some(to) = to else {
        p.sprite = match kind {
            0 => 10,
            2 => 12,
            3 => 11,
            _ => 0,
        };
        if kind != 2 {
            p.duration = 0xA6;
            return p;
        }
        let a = rng.next();
        let b = rng.next();
        let c = rng.next();
        let d = rng.next();
        let sx = if b % 2 == 0 { 1 } else { -1 };
        let sy = if d % 2 == 0 { 1 } else { -1 };
        p.pos.sx = p.pos.sx.wrapping_add((sx * (a % 15)) as i8);
        p.pos.sy = p.pos.sy.wrapping_add((sy * (c % 15)) as i8);
        p.pos = goals::pos_add(p.pos, 0, 0);
        p.duration = rng.next() % 25 + 20;
        let n = i32::from(frames(p.sprite, p.anim, p.dir)).max(1);
        p.frame = (rng.next() % n) as u8;
        return p;
    };
    let sx = sign(goals::sub_dx(from, to));
    let sy = sign(goals::sub_dy(from, to));
    if to.x == from.x {
        p.pos.sy = p.pos.sy.wrapping_add((sy * 10) as i8);
    } else {
        p.pos.sx = p.pos.sx.wrapping_add((sx * 10) as i8);
    }
    p.pos = goals::pos_add(p.pos, 0, 0);
    p.sprite = match kind {
        0 => 10,
        1 | 3 => 11,
        _ => 0,
    };
    let ang = goals::angle_to(sin, p.pos, to) as u8;
    let dxs = goals::sub_dx(p.pos, to);
    let dys = goals::sub_dy(p.pos, to);
    p.vx = goals::vec_x(sin, ang, 0xC) as i16;
    p.vy = goals::vec_y(sin, ang, 0xC) as i16;
    let (ax, ay) = (i32::from(p.vx).abs(), i32::from(p.vy).abs());
    p.duration = if ay < ax {
        if p.vx == 0 { 1 } else { dxs / i32::from(p.vx) }
    } else if p.vy == 0 {
        1
    } else {
        dys / i32::from(p.vy)
    };
    p.dir = goals::FACING[(0x94C - 0x948 + sx * 3 + sy) as usize];
    p.dir2 = goals::FACING[(0x955 - 0x948 + sx * 3 + sy) as usize];
    p
}

/// `Projectile_arc` 0x7BFC20: 35 bytes (indices 0..=34) of the throw's height, then zeros (0x7BFC43..0x7BFC4F).
const ARC: [u8; 35] = [
    0x00, 0x04, 0x08, 0x0C, 0x0F, 0x12, 0x15, 0x17, 0x19, 0x1B, 0x1D, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x24, 0x24,
    0x24, 0x25, 0x24, 0x24, 0x24, 0x24, 0x23, 0x22, 0x21, 0x20, 0x1F, 0x1D, 0x1B, 0x19, 0x17, 0x15,
];

/// `+0x1E` = `Projectile_arc[progress * 0x22 / duration]` (0x721E96 / 0x7220D4 / 0x72239E, signed division).
/// An index past 34 happens only on the tick the throw ends (progress past the duration: the projectile is done
/// or its height is reset to 0 in the same tick), so the bytes after the table (zeros, then a string at index 48)
/// are never seen. A duration of 0 (a kind-1 target within one step) is an integer division by zero in the
/// original (crash); 0 here.
pub fn arc_height(progress: i32, duration: i32) -> u8 {
    if duration == 0 {
        return 0;
    }
    usize::try_from(progress.wrapping_mul(0x22) / duration).ok().and_then(|i| ARC.get(i)).copied().unwrap_or(0)
}

fn wrap(frame: u8, n: u8) -> u8 {
    if n == 0 {
        frame
    } else {
        frame % n
    }
}

fn fly(p: &mut Projectile, speed: u8) {
    let step = if p.progress < p.duration { i32::from(speed) } else { i32::from(speed) - p.progress + p.duration };
    p.pos = goals::pos_add(p.pos, (i32::from(p.vx) * step) as i16, (i32::from(p.vy) * step) as i16);
}

/// `Projectile_tick` 0x721DD0. `frames(sprite, anim, dir)` = the vehicle sprite table's frame counts;
/// `tile_kind` = the kind (slot `+0x20`) of the tile at a position (None off the map).
pub fn tick(p: &mut Projectile, speed: u8, frames: &dyn Fn(u16, u8, u8) -> u8, tile_kind: &dyn Fn(Pos) -> Option<i8>) -> Outcome {
    let building = |k: Option<i8>| k.is_some_and(|k| (1..12).contains(&k));
    match p.kind {
        0 | 3 => {
            p.progress += i32::from(speed);
            let moving = p.vx != 0 || p.vy != 0;
            if moving && (p.kind == 3 || p.anim == 0) {
                p.frame = wrap(p.frame.wrapping_add(speed), frames(p.sprite, p.anim, p.dir));
                p.height = arc_height(p.progress, p.duration);
                fly(p, speed);
            }
            if p.duration > p.progress {
                if p.kind == 0 {
                    p.frame = wrap(p.frame, frames(p.sprite, p.anim, p.dir));
                }
                return Outcome::Flying;
            }
            if p.kind == 3 {
                let k = tile_kind(p.pos);
                return Outcome::Done(if k.is_none() {
                    None
                } else if !building(k) {
                    Some(Impact::Blast)
                } else if p.flag != 0 {
                    Some(Impact::Building(1))
                } else {
                    None
                });
            }
            if p.anim == 0 && moving {
                p.anim = 1;
                p.dir = 0;
                p.dir2 = 0;
                p.frame = 0;
                p.height = 0;
                return Outcome::Flying;
            }
            p.frame = p.frame.wrapping_add(speed);
            let n = frames(p.sprite, p.anim, p.dir);
            if n > p.frame {
                return Outcome::Flying;
            }
            p.frame = wrap(p.frame, n);
            let k = tile_kind(p.pos);
            Outcome::Done(if k.is_none() {
                None
            } else if !building(k) {
                Some(Impact::Burn)
            } else if p.flag != 0 {
                Some(Impact::Building(2))
            } else {
                None
            })
        }
        1 => {
            p.progress += i32::from(speed);
            p.frame = wrap(p.frame.wrapping_add(speed), frames(p.sprite, p.anim, p.dir));
            p.height = arc_height(p.progress, p.duration);
            let step = if p.duration <= p.progress { i32::from(speed) - p.progress + p.duration } else { i32::from(speed) };
            p.pos = goals::pos_add(p.pos, (i32::from(p.vx) * step) as i16, (i32::from(p.vy) * step) as i16);
            if p.progress <= p.duration {
                return Outcome::Flying;
            }
            let k = tile_kind(p.pos);
            Outcome::Done((building(k) && p.flag != 0).then_some(Impact::Building(3)))
        }
        2 => {
            if p.anim == 0 {
                let n = frames(p.sprite, 0, p.dir);
                p.frame = wrap(p.frame.wrapping_add(speed), n);
                if p.duration <= p.progress {
                    p.anim = 1;
                    p.frame = 0;
                    p.dir = 0;
                    p.dir2 = 0;
                }
                p.progress += i32::from(speed);
                return Outcome::Flying;
            }
            p.frame = p.frame.wrapping_add(speed);
            if p.frame < frames(p.sprite, p.anim, p.dir) {
                return Outcome::Flying;
            }
            Outcome::Done(None)
        }
        _ => Outcome::Done(None),
    }
}

/// The people the impact reaches (0x7224D0 / 0x722610): every entity of type ≥ 0x10 within 0x28 sub-units on
/// both axes of the impact point — looked for 9 times on the **impact tile** only (the loops over the 3 × 3
/// tiles pass the centre tile each time, BUGS.md GC1; a person is hit up to 9 times). With `fix_gc1` the 3 × 3
/// tiles, each once. Returns the hits in order.
pub fn reached(at: Pos, fix_gc1: bool, tile: &dyn Fn(i16, i16) -> Vec<(ObjId, u8, Pos)>) -> Vec<ObjId> {
    let mut v = Vec::new();
    for dx in -1i16..=1 {
        for dy in -1i16..=1 {
            let (x, y) = if fix_gc1 { (at.x + dx, at.y + dy) } else { (at.x, at.y) };
            for (id, class, p) in tile(x, y) {
                if class > 0xF && goals::sub_dx(at, p).abs() < 0x28 && goals::sub_dy(at, p).abs() < 0x28 {
                    v.push(id);
                }
            }
        }
    }
    v
}

impl Projectile {
    /// The saved object (`Type7219_load` 0x7227D0: entity, `+0x1A`, `+0x1C`, `+0x18`, `+0x1E`, `+0x24`, `+0x20`;
    /// type byte `+0x0A` = 5).
    pub fn to_object(&self) -> Type7219 {
        Type7219 {
            base: Entity {
                f_0e: self.dir,
                f_10: self.dir2,
                f_0f: self.frame,
                f_0c: self.sprite,
                f_11: self.anim,
                kind: 5,
                pos: SavePos { x: self.pos.x, y: self.pos.y, f_4: self.pos.sx as u8, f_5: self.pos.sy as u8 },
            },
            f_1a: self.vx as u16,
            f_1c: self.vy as u16,
            f_18: self.kind,
            f_1e: self.height,
            f_24: self.progress as u32,
            f_20: self.duration as u32,
        }
    }

    /// A projectile from its saved object, the thrower and the unsaved flag `+0x2C`.
    pub fn from_object(t: &Type7219, owner: Option<ObjId>, flag: u8) -> Projectile {
        let e = &t.base;
        Projectile {
            kind: t.f_18,
            pos: Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 },
            sprite: e.f_0c,
            dir: e.f_0e,
            frame: e.f_0f,
            dir2: e.f_10,
            anim: e.f_11,
            vx: t.f_1a as i16,
            vy: t.f_1c as i16,
            height: t.f_1e,
            duration: t.f_20 as i32,
            progress: t.f_24 as i32,
            owner,
            flag,
        }
    }
}

/// The projectile of a `Type7219` object of the world.
pub fn load(w: &World, id: ObjId) -> Option<Projectile> {
    let ObjData::T7219(t) = &w.obj(id).data else { return None };
    let owner = w.obj(id).link("+0x28").and_then(Ref::obj);
    Some(Projectile::from_object(t, owner, w.projectile_flags.get(&id).copied().unwrap_or(0)))
}

/// Writes a projectile back into its object (fields, thrower link `+0x28`, flag).
pub fn store(w: &mut World, id: ObjId, p: &Projectile) {
    let o = w.obj_mut(id);
    o.data = ObjData::T7219(Box::new(p.to_object()));
    o.links.retain(|l| l.field != "+0x28");
    o.links.push(Link { field: "+0x28", at: [0; 3], target: p.owner.map_or(Ref::Null, Ref::To) });
    if p.flag != 0 {
        w.projectile_flags.insert(id, p.flag);
    } else {
        w.projectile_flags.remove(&id);
    }
}

/// `Projectile_spawn` 0x6651D0 after `Projectile_setup`: a new `Type7219` at the tail of game list `+0x23CC`,
/// joined to the tile it starts on (tile slot `+0x30`, done by the set-up).
pub fn spawn(w: &mut World, p: Projectile) -> ObjId {
    let id = w.add_object(Class::T7219, ObjData::T7219(Box::new(p.to_object())), None);
    store(w, id, &p);
    w.lists.t7219.push(id);
    w.sync_tile(id);
    id
}

/// B15 of the slow half: every projectile of list `+0x23CC` ticks (moving ones leave / join their tiles); the
/// finished ones leave their tile and are deleted, and their impact applied ([`reached`] people:
/// [`super::hood_goals::set_on_fire`] / [`super::hood_goals::die`]; buildings: [`super::building_attack::attacked`]).
pub fn world_step(w: &mut World, r: &mut super::people::PeopleRun, frames: &dyn Fn(u16, u8, u8) -> u8, fix_gc1: bool) {
    let speed = w.game.city.g_16d8.max(1);
    for id in w.lists.t7219.clone() {
        if w.is_removed(id) {
            continue;
        }
        let Some(mut p) = load(w, id) else { continue };
        let map = r.d.map;
        let out = tick(&mut p, speed, frames, &|q| map.tile(q.x.into(), q.y.into()).map(|t| t.kind as i8));
        store(w, id, &p);
        let Outcome::Done(imp) = out else {
            w.sync_tile(id);
            continue;
        };
        let near = |w: &World| {
            reached(p.pos, fix_gc1, &|x, y| {
                w.tile_people
                    .at(x, y)
                    .iter()
                    .filter_map(|&id| {
                        let e = w.obj(id).data.entity()?;
                        Some((id, e.kind, Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 }))
                    })
                    .collect()
            })
        };
        match imp {
            Some(Impact::Burn) => {
                for t in near(w) {
                    crate::incidents::wound(w, t, p.owner, crate::incidents::Cause::Fire);
                    super::hood_goals::set_on_fire(w, r, t);
                }
            }
            Some(Impact::Blast) => {
                for t in near(w) {
                    crate::incidents::wound(w, t, p.owner, crate::incidents::Cause::Explosion);
                    super::hood_goals::die(w, r, t);
                }
            }
            Some(Impact::Building(code)) => {
                super::building_attack::attacked(w, r, p.pos.x, p.pos.y, code, p.owner);
                if code == 3 {
                    // 0x722212 (run 34 X): after the code-3 hit, `Block_refresh_damage_looks` 0x5560B0 on the block
                    // of the projectile's tile (x / 5, y / 5, signed 16-bit division)
                    crate::damage_looks::refresh_block_of(w, p.pos.x, p.pos.y);
                }
            }
            None => {}
        }
        w.tile_people.leave(id);
        w.projectile_flags.remove(&id);
        w.remove_object(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_height_reads_the_table() {
        assert_eq!(arc_height(0, 0xA6), 0);
        assert_eq!(arc_height(0x53, 0xA6), 0x24); // index 17
        assert_eq!(arc_height(0xA6 * 20 / 34 + 1, 0xA6), 0x25); // index 20, the top
        assert_eq!(arc_height(0xA6, 0xA6), 0x15); // index 34
        assert_eq!(arc_height(0xA6 + 10, 0xA6), 0); // index 36
        assert_eq!(arc_height(3, 0), 0);
    }

    #[test]
    fn gc1_corrects_neighbor_tile_scan_while_original_keeps_repeated_center_hits() {
        let at = Pos { x: 1, y: 1, sx: 80, sy: 48 };
        let tile = |x, y| match (x, y) {
            (1, 1) => vec![(ObjId(1), 0x1D, at)],
            (2, 1) => vec![(ObjId(2), 0x1D, Pos { x: 2, y: 1, sx: 10, sy: 48 })],
            _ => Vec::new(),
        };
        assert_eq!(reached(at, false, &tile), vec![ObjId(1); 9]);
        assert_eq!(reached(at, true, &tile), vec![ObjId(1), ObjId(2)]);
    }

    #[test]
    fn patch_burns_out() {
        let mut p = Projectile {
            kind: 2,
            pos: Pos { x: 3, y: 3, sx: 48, sy: 48 },
            sprite: 12,
            dir: 0,
            frame: 0,
            dir2: 0,
            anim: 0,
            vx: 0,
            vy: 0,
            height: 0,
            duration: 4,
            progress: 0,
            owner: None,
            flag: 0,
        };
        let f = |_: u16, _: u8, _: u8| 4u8;
        let k = |_: Pos| Some(0i8);
        let mut n = 0;
        while tick(&mut p, 1, &f, &k) == Outcome::Flying {
            n += 1;
            assert!(n < 100);
        }
        assert_eq!(p.anim, 1);
    }
}
