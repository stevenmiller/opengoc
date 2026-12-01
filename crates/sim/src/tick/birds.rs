// SPDX-License-Identifier: GPL-3.0-or-later
//! The birds (game list `+0xC4`, the "Junction" objects of the save, slot `+0x30` = `Bird_tick` 0x624CE0): a
//! leader and up to two followers (the type-6 "Marker" objects `+0x2C`, `+0x30`) fly in a straight line
//! (`+0x24`, `+0x28` = −1 / 1 each) by `4 × speed` sub-units per slow tick, wobbling (`Bird_wobble` 0x624020,
//! `tick::bird_wobble`); when all of them have left the map the flock starts again somewhere else
//! (`Bird_respawn` 0x624550, 8 random numbers). **Verified** in the emulator (`tools/birdcases.py`).

use crate::tick::bird_wobble;
use crate::behaviour::Pos;
use crate::rng::GameRng;

/// One bird: the entity fields the flight uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bird {
    pub pos: Pos,
    /// `+0x0E`, `+0x0F`, `+0x10`: facing, frame, second facing.
    pub dir: u8,
    pub frame: u8,
    pub dir2: u8,
    /// `+0x0C` sprite type, `+0x11` animation (the vehicle / street furniture sprite table, game `+0x940`).
    pub sprite: u16,
    pub anim: u8,
    /// `+0x1C` wobble, `+0x20` its velocity.
    pub wobble: i32,
    pub wobble_v: i32,
}

/// A flock: the leader with its direction and the two followers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flock {
    pub leader: Bird,
    /// `+0x24`, `+0x28`.
    pub dx: i32,
    pub dy: i32,
    pub followers: [Option<Bird>; 2],
}

/// The facing bytes `+0x94C` / `+0x955` of a unit direction (game constructor constants).
fn facing(dx: i32, dy: i32) -> (u8, u8) {
    crate::tick::goals::facing8(dx, dy)
}

/// Moves one bird by (`ddx`, `ddy`) sub-units: the tile it ends on exists or is the old one → still on the map.
fn fly(b: &mut Bird, ddx: i16, ddy: i16, on_map: &dyn Fn(i16, i16) -> bool) -> bool {
    let np = crate::tick::goals::pos_add(b.pos, ddx, ddy);
    let stays = (np.x == b.pos.x && np.y == b.pos.y) || on_map(np.x, np.y);
    b.pos = np;
    stays
}

/// `Bird_tick` 0x624CE0 on a flock: wobble the leader, move it; for each follower its own wobble (slot `+0x30` =
/// 0x624020) and the same move. When none of them is still on the map: [`respawn`]. Returns whether it respawned.
/// The tile lists are not touched here ([`bird_fly`] for the order the tick adapter keeps).
pub fn bird_tick(f: &mut Flock, speed: u8, frames: &dyn Fn(u16, u8, u8) -> u8, on_map: &dyn Fn(i16, i16) -> bool, rng: &mut GameRng) -> bool {
    let gone = bird_fly(f, speed, frames, on_map, rng);
    if gone {
        respawn(f, rng);
    }
    gone
}

/// The flight part of [`bird_tick`] (everything before `Bird_respawn`): true when none of the birds is still on the
/// map (the caller then calls [`respawn`]). Run 68 h, decompiled 0x624CE0: each bird changes tile list as it moves
/// (when its new position is on another tile: slot `+0x34` of the old tile, then slot `+0x30` of the new one, before
/// the position is written), leader, then `+0x2C`, then `+0x30`; `Bird_respawn` 0x624550 then places them through
/// `Entity_set_pos` 0x7125C0 (vt `+4` of both classes, 0x7809C8 / 0x780988) in the same order. The tick adapter
/// (`tick::run::birds_step`) does those list moves after each part.
pub fn bird_fly(f: &mut Flock, speed: u8, frames: &dyn Fn(u16, u8, u8) -> u8, on_map: &dyn Fn(i16, i16) -> bool, rng: &mut GameRng) -> bool {
    let step = |d: i32| (i16::from(speed)).wrapping_mul(d as i16).wrapping_mul(4);
    let (ddx, ddy) = (step(f.dx), step(f.dy));
    let mut gone = true;
    {
        let b = &mut f.leader;
        let n = frames(b.sprite, b.anim, b.dir);
        bird_wobble(&mut b.frame, &mut b.wobble, &mut b.wobble_v, n, speed, rng);
        if fly(b, ddx, ddy, on_map) {
            gone = false;
        }
    }
    for b in f.followers.iter_mut().flatten() {
        let n = frames(b.sprite, b.anim, b.dir);
        bird_wobble(&mut b.frame, &mut b.wobble, &mut b.wobble_v, n, speed, rng);
        if fly(b, ddx, ddy, on_map) {
            gone = false;
        }
    }
    gone
}

/// The marker objects of a flock in the order `Junction_load` 0x624980 attaches them to their tiles (right after the
/// leader's `Entity_load`): the chain `+0x18`, then `+0x2C` and its chain, then `+0x30` and its chain (each marker's
/// own `+0x18` after it). The index into this list is the follower number `k` of the bird entries of
/// `World::tile_people` and of the street view.
pub fn markers(j: &formats::save::objects::chunks::Junction) -> Vec<&formats::save::objects::chunks::Marker> {
    let mut out = Vec::new();
    for head in [&j.a, &j.b, &j.c] {
        let mut m = head.as_deref();
        while let Some(mk) = m {
            out.push(mk);
            m = mk.next.as_deref();
        }
    }
    out
}

/// The follower numbers ([`markers`]) of the two birds that fly, `+0x2C` and `+0x30` (`None` when absent).
pub fn follower_numbers(j: &formats::save::objects::chunks::Junction) -> [Option<u8>; 2] {
    let len = |h: &Option<Box<formats::save::objects::chunks::Marker>>| {
        let mut n = 0usize;
        let mut m = h.as_deref();
        while let Some(mk) = m {
            n += 1;
            m = mk.next.as_deref();
        }
        n
    };
    let (na, nb) = (len(&j.a), len(&j.b));
    [j.b.as_ref().map(|_| na as u8), j.c.as_ref().map(|_| (na + nb) as u8)]
}

/// `Bird_respawn` 0x624550: x = `rand() % 200`, y = `rand() % 160` (sub-tile 0x30, 0x30), dx / dy = 1 when
/// `rand() & 1`, else −1; the facing from (dx, dy); the followers on the same tile with sub-tile positions behind
/// the leader (4 more draws: `rand() % 14` and `rand() & 7` offsets by direction).
pub fn respawn(f: &mut Flock, rng: &mut GameRng) {
    respawn_in(crate::map_size::MapSize::FIXED, f, rng)
}

/// [`respawn`] on the rule size `rule` (run 82 f: the same draws; the moduli are a Fan large city's tiles, 200 / 160
/// otherwise).
pub fn respawn_in(rule: crate::map_size::MapSize, f: &mut Flock, rng: &mut GameRng) {
    let x = (rng.next() % rule.tiles_w() as i32) as i16;
    let y = (rng.next() % rule.tiles_h() as i32) as i16;
    let dir = |r: i32| if r & 1 != 0 { 1 } else { -1 };
    f.dx = dir(rng.next());
    f.dy = dir(rng.next());
    let (d, d2) = facing(f.dx, f.dy);
    f.leader.dir = d;
    f.leader.dir2 = d2;
    f.leader.pos = Pos { x, y, sx: 0x30, sy: 0x30 };
    let r14 = |rng: &mut GameRng| (rng.next() % 14) as u8;
    let r7 = |rng: &mut GameRng| (rng.next() & 7) as u8;
    let (s1, s2): ((u8, u8), (u8, u8)) = match (f.dx, f.dy) {
        (1, 1) => {
            let a = 0x28 - r14(rng);
            let b = r7(rng) + 0x2C;
            let c = r7(rng) + 0x2C;
            let d = r14(rng) + 0x38;
            ((a, b), (c, d))
        }
        (1, _) => {
            let a = r7(rng) + 0x2C;
            let b = 0x28 - r14(rng);
            let c = 0x28 - r14(rng);
            let d = r7(rng) + 0x2C;
            ((a, b), (c, d))
        }
        (_, 1) => {
            let a = r14(rng) + 0x38;
            let b = r7(rng) + 0x2C;
            let c = r7(rng) + 0x2C;
            let d = 0x28 - r14(rng);
            ((a, b), (c, d))
        }
        _ => {
            let a = r7(rng) + 0x2C;
            let b = r14(rng) + 0x38;
            let c = r14(rng) + 0x38;
            let d = r7(rng) + 0x2C;
            ((a, b), (c, d))
        }
    };
    for (b, (sx, sy)) in f.followers.iter_mut().zip([s1, s2]) {
        if let Some(b) = b {
            b.pos = Pos { x, y, sx: sx as i8, sy: sy as i8 };
            b.dir = d;
            b.dir2 = d2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bird(s: &str) -> Bird {
        let v: Vec<i32> = s.split(',').map(|x| x.parse().unwrap()).collect();
        Bird {
            pos: Pos { x: v[0] as i16, y: v[1] as i16, sx: v[2] as i8, sy: v[3] as i8 },
            dir: v[4] as u8,
            frame: v[5] as u8,
            dir2: v[6] as u8,
            sprite: v[7] as u16,
            anim: v[8] as u8,
            wobble: v[9],
            wobble_v: v[10],
        }
    }

    /// `tick/birds_gold.txt` (tools/birdcases.py: the original Bird_tick on the grid3 map in the emulator).
    #[test]
    fn birds_match_the_original() {
        let map = crate::map::Map::from_spec(include_str!("../path_maps/grid3.txt"));
        let on_map = |x: i16, y: i16| map.tile(x.into(), y.into()).is_some();
        let frames = |t: u16, a: u8, d: u8| 3 + ((t as u32 + u32::from(a) + u32::from(d)) % 5) as u8;
        let text = include_str!(concat!(env!("OUT_DIR"), "/fixtures/src/tick/birds_gold.txt"));
        if text.trim().is_empty() {
            eprintln!("skipped: no bird goldens here (tools/birdcases.py)");
            return;
        }
        let mut n = 0;
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let p: Vec<&str> = line.split_whitespace().collect();
            let seed = u32::from_str_radix(p[1], 16).unwrap();
            let speed: u8 = p[2].parse().unwrap();
            let birds: Vec<Bird> = p[5].split(';').map(bird).collect();
            let mut f = Flock {
                leader: birds[0],
                dx: p[3].parse().unwrap(),
                dy: p[4].parse().unwrap(),
                followers: [birds.get(1).copied(), birds.get(2).copied()],
            };
            let mut rng = GameRng::new(seed);
            bird_tick(&mut f, speed, &frames, &on_map, &mut rng);
            let mut want = GameRng::new(seed);
            if p[6] != "-" {
                for d in p[6].split(',') {
                    assert_eq!(want.next(), d.parse::<i32>().unwrap(), "{}: draw", p[0]);
                }
            }
            assert_eq!(rng.seed, want.seed, "{}: draws", p[0]);
            assert_eq!((f.dx, f.dy), (p[7].parse().unwrap(), p[8].parse().unwrap()), "{}", p[0]);
            let out: Vec<Bird> = p[9].split(';').map(bird).collect();
            assert_eq!(f.leader, out[0], "{}: leader", p[0]);
            for (k, o) in out.iter().enumerate().skip(1) {
                assert_eq!(f.followers[k - 1].as_ref(), Some(o), "{}: follower {k}", p[0]);
            }
            n += 1;
        }
        assert_eq!(n, 52);
    }
}
