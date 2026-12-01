// SPDX-License-Identifier: GPL-3.0-or-later
//! `Spot_next` 0x60BAB0: the next free standing spot of a marker's spot iterator (`Spot`, 0x18 bytes at the arrest
//! marker `+0x04`; see [`crate::tick::arrest_marker::Spot`]). Used by the escort (`Detective_escort_step`
//! 0x746950), the wait order 0x4CB0C0, the meeting place 0x4DC340 and more as "where do the people stand".
//!
//! The iterator walks the square ring of side `size` around its centre in steps of 0x10 sub-tile units (`f_10`: 0 =
//! along y, 1 = along x; even `size` goes +x / −y, odd goes −x / +y; a finished side flips `f_10` and a finished
//! pair of sides grows `size` by one). Up to 0x80 steps are tried (counter +2 per step, limit 0x100); a step is
//! accepted when its tile exists, is a street tile (virtual slot `+0x20` = 0), the quarter under the sub-tile
//! position is pavement (game `+0x1220`), the street kind is at most 0x36 and the tile is walkable (`+0x28` bit 0).
//! The accepted spot is jittered by `(rand() & 7) − 4` on x, then y (two draws); the jittered position is kept
//! only when it too passes the tile tests (the quarter is taken from the un-jittered sub-tile position, the street
//! kind from the jittered tile), else the plain spot is returned. When nothing is found in 0x80 steps the current
//! position is returned (no draws).

use crate::behaviour::Pos;
use crate::map::{kind, Map};
use crate::rng::GameRng;
use crate::tick::arrest_marker::Spot;

/// `FUN_00609170`: a sub-tile position outside 0..=0x5F is carried into the tile position (x first, then y).
pub fn normalise(p: &mut Pos) {
    let fix = |t: &mut i16, s: &mut i8| {
        if *s > 0x5F || *s < 0 {
            let v = (i32::from(*t) + 200) * 0x60 + i32::from(*s);
            *t = (v / 0x60 - 200) as i16;
            *s = (v % 0x60) as i8;
        }
    };
    fix(&mut p.x, &mut p.sx);
    fix(&mut p.y, &mut p.sy);
}

/// The tile tests of the accepted spot: the street tile (slot `+0x20` = 0), street kind ≤ 0x36 and walkable.
fn street_ok(map: &Map, x: i16, y: i16) -> bool {
    map.tile(x.into(), y.into()).is_some_and(|t| t.kind == kind::STREET && t.street_kind <= 0x36 && t.flags28 & 1 != 0)
}

/// `Spot_next` 0x60BAB0 on the iterator `s` (it changes); returns the spot.
pub fn next_spot(s: &mut Spot, map: &Map, rng: &mut GameRng) -> Pos {
    let mut n = 0;
    while n <= 0xFF {
        let p = &mut s.pos;
        if s.f_10 == 0 {
            p.sy = if s.size & 1 == 0 { p.sy.wrapping_sub(0x10) } else { p.sy.wrapping_add(0x10) };
        } else {
            p.sx = if s.size & 1 == 0 { p.sx.wrapping_add(0x10) } else { p.sx.wrapping_sub(0x10) };
        }
        normalise(p);
        n += 2;
        if s.size <= n {
            n = 0;
            let old = s.f_10;
            s.f_10 = i32::from(old == 0);
            if old == 0 {
                s.size += 1;
            }
        }
        let p = s.pos;
        let Some(t) = map.tile(p.x.into(), p.y.into()) else { continue };
        if t.kind != kind::STREET || !map.quarter(t.street_kind, i32::from(p.sx / 0x30), i32::from(p.sy / 0x30)) {
            continue;
        }
        if t.street_kind > 0x36 || t.flags28 & 1 == 0 {
            continue;
        }
        let mut j = p;
        j.sx = j.sx.wrapping_add(((rng.next() & 7) - 4) as i8);
        j.sy = j.sy.wrapping_add(((rng.next() & 7) - 4) as i8);
        normalise(&mut j);
        // run 34 A (disassembly 0x60BD2C..0x60BDB0): the street / quarter test is on the SPOT's tile (x / y kept in
        // registers from before the jitter, the spot's sub-tile quarter: the loop's own exit test), only the
        // walkable-street test (`street_ok`) is on the jittered, normalised spot's tile (tick 2620 of the
        // real-set-up golden: spot (58,115,79,3) + (2,-4) -> (58,114,81,95) is taken)
        let ok = map.tile(p.x.into(), p.y.into()).is_some_and(|t| {
            t.kind == kind::STREET && map.quarter(t.street_kind, i32::from(p.sx / 0x30), i32::from(p.sy / 0x30))
        }) && street_ok(map, j.x, j.y);
        return if ok { j } else { p };
    }
    s.pos
}
