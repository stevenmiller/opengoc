// SPDX-License-Identifier: GPL-3.0-or-later
//! The tram's own tick `Tram08_tick` 0x621020 around `Vehicle_tick` ([`super::vehicle_run::drive`]):
//! docs/systems/vehicles.md "The tram". Trams run along the four avenues of a line (`+0x184`, 0..3): headings 0
//! (up), n/2 (down), n/4 (right), 3n/4 (left). Per line and heading the game keeps a queue of the trams that run
//! that way (game `+0x2E0 + 0x44·line`: heading 0, `+0x300` n/2, `+0x3F0` n/4, `+0x410` 3n/4; saved in chunk 12 as
//! the lists `players[line][list]`, kept here as the world's game links `"players"`: list 0 heading 0, 1 heading
//! n/2, 2 heading n/4, 3 heading 3n/4; checked on a saved file: each tram sits in the list of its heading).
//!
//! 1. **Entry** (before `Vehicle_tick`): a tram outside the map whose first way-point points into it waits (the
//!    whole tick is skipped) until the tram ahead of it in its queue is at least 0x20 tiles (heading 0 / n/2, along
//!    y) or 0x28 tiles (n/4 / 3n/4, along x) away.
//! 2. **After `Vehicle_tick`**: facing `+0x0E` = heading + 1, `+0x10` the opposite, frame 0.
//! 3. **Turn** at the far edge: when the first way-point has kind 3 the tram leaves its queue, joins the queue of the
//!    opposite heading, is moved to the other lane (sub-tile 0x18 / 0x48), turns round and gets a new kind-0
//!    way-point (pushed in front) to the other edge.
//!
//! Not modelled: the passenger list `+0x164` (`{person, stop}`, head / tail / cursor / count `+0x164..+0x170`, free
//! pool `+0x174..+0x17C`): the tick's walk after `Vehicle_tick` only takes out dead entries and lets people off, and
//! nothing ever puts one in. Run 50 a2: the list is not saved (`Tram08_load` 0x620F30), and the decompile dump has no
//! inline append to it (every `+0x170` / `[0x5c]` count increment is another list: game `+0x164` in `Game_load`
//! 0x450F80 / the loader 0x657D90 / `Tile_impact_puff` 0x6201F0, `+0x158` lists in 0x516A70 / `Detective_week`
//! 0x7425E0) and no call takes a tram's `+0x164` as argument; 0x5DD910 (once thought "tram boarding") is
//! `Civilian_board_object`, a walker joining a body's marker. The walk is a no-op.
//!
//! Run 51 a: the entry test's 200 / 160 are literals of 0x621020 (`!= 200`, `!= 0xA0`), not the map size; the queue
//! joined by the turn is the opposite heading's (emulator golden [`tests::turns_match_the_original`]: the list
//! that holds the tram afterwards); a tram that is not in its queue compares with the element before the last one
//! (the walk's trailing pointer, decompile 0x621100..), as [`pre`] does.

use super::run::TickState;
use crate::world::{Class, Link, ObjData, ObjId, Ref, World};
use formats::save::objects::vehicle as sv;

/// Queue list of a heading: 0 heading 0, 1 heading n/2, 2 heading n/4, 3 heading 3n/4 (`n` = the template's
/// direction count, 4 for the tram).
pub fn list_of(heading: u8, n: u8) -> Option<usize> {
    if heading == 0 {
        Some(0)
    } else if heading == n >> 2 {
        Some(2)
    } else if heading == n >> 1 {
        Some(1)
    } else if u32::from(heading) == (u32::from(n) * 3) >> 2 {
        Some(3)
    } else {
        None
    }
}

/// Whether the entry of a tram at `me` is blocked by the tram ahead at `ahead` (tile coordinates).
pub fn entry_blocked(list: usize, me: (i16, i16), ahead: (i16, i16)) -> bool {
    match list {
        0 => i32::from(me.1) - i32::from(ahead.1) < 0x20,
        1 => i32::from(ahead.1) - i32::from(me.1) < 0x20,
        2 => i32::from(ahead.0) - i32::from(me.0) < 0x28,
        _ => i32::from(me.0) - i32::from(ahead.0) < 0x28,
    }
}

/// The direction the entry test expects of the first way-point (`+0x0A`, `+0x0B`): into the map from where the tram
/// stands (x 200 → −1, x −1 → +1, else 0; y 160 → −1, y −1 → +1, else 0).
pub fn entry_direction(x: i16, y: i16) -> (i8, i8) {
    entry_direction_in(crate::map_size::MapSize::FIXED, x, y)
}

/// [`entry_direction`] with the far edge of `size` (the rule size: the exe's 200 / 160 on every city but a Fan
/// large one, whose trams enter at its own far edge; run 82 c).
pub fn entry_direction_in(size: crate::map_size::MapSize, x: i16, y: i16) -> (i8, i8) {
    let f = |v: i16, hi: i16| if v == hi { -1 } else { i8::from(v == -1) };
    (f(x, size.tiles_w() as i16), f(y, size.tiles_h() as i16))
}

/// Facing `+0x0E` = heading + 1 and its opposite `+0x10` (modulo the direction count `n`).
pub fn facing(heading: u8, n: u8) -> (u8, u8) {
    let f = heading.wrapping_add(1);
    let f = if n <= f { f - n } else { f };
    let o = (n >> 1).wrapping_add(f);
    (f, if n <= o { o - n } else { o })
}

/// What the turn at the far edge changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    /// The tram's sub-tile x (`+8`) and y (`+9`) afterwards.
    pub sub: (u8, u8),
    /// The new heading `+0x4A`.
    pub heading: u8,
    /// New first way-point (kind 0): tile x, y, direction dx, dy.
    pub wp: (i16, i16, i8, i8),
    /// Direction signs `+0x6C`, `+0x70` that are written (x, y; `None` = unchanged).
    pub dir: (Option<i32>, Option<i32>),
    /// Queue list left and joined.
    pub from: usize,
    pub to: usize,
}

/// The turn of a tram of heading `heading` (template direction count `n`) standing on tile `(x, y)` with sub-tile
/// `sub`, on a map `w5` x `h5` tiles.
pub fn turn(heading: u8, n: u8, x: i16, y: i16, sub: (u8, u8), w5: i16, h5: i16) -> Option<Turn> {
    let l = list_of(heading, n)?;
    Some(match l {
        0 => Turn { sub: (0x18, sub.1), heading: n >> 1, wp: (x, h5, 0, 1), dir: (None, Some(1)), from: 0, to: 1 },
        2 => Turn { sub: (sub.0, 0x18), heading: ((u32::from(n) * 3) >> 2) as u8, wp: (-1, y, -1, 0), dir: (Some(-1), None), from: 2, to: 3 },
        1 => Turn { sub: (0x48, sub.1), heading: 0, wp: (x, -1, 0, -1), dir: (None, Some(-1)), from: 1, to: 0 },
        _ => Turn { sub: (sub.0, 0x48), heading: n >> 2, wp: (w5, y, 1, 0), dir: (Some(1), None), from: 3, to: 2 },
    })
}

fn tram_line(w: &World, id: ObjId) -> Option<u8> {
    match &w.obj(id).data {
        ObjData::Tram(t) => Some(t.f_184),
        _ => None,
    }
}

/// The trams of queue `list` of `line`, in queue order.
pub fn queue(w: &World, line: u8, list: usize) -> Vec<ObjId> {
    w.game_links
        .iter()
        .filter(|l| l.field == "players" && l.at[0] == u32::from(line) && l.at[1] == list as u32)
        .filter_map(|l| l.target.obj())
        .collect()
}

fn queue_remove(w: &mut World, line: u8, list: usize, id: ObjId) {
    if let Some(i) = w
        .game_links
        .iter()
        .position(|l| l.field == "players" && l.at[0] == u32::from(line) && l.at[1] == list as u32 && l.target.obj() == Some(id))
    {
        w.game_links.remove(i);
    }
}

/// `0x435ED0`: append when not in the list yet.
fn queue_append(w: &mut World, line: u8, list: usize, id: ObjId) {
    if queue(w, line, list).contains(&id) {
        return;
    }
    let k = w
        .game_links
        .iter()
        .filter(|l| l.field == "players" && l.at[0] == u32::from(line) && l.at[1] == list as u32)
        .map(|l| l.at[2] + 1)
        .max()
        .unwrap_or(0);
    w.game_links.push(Link { field: "players", at: [u32::from(line), list as u32, k], target: Ref::To(id) });
}

/// Before `Vehicle_tick`: false = the tram waits at the map edge and skips the whole tick.
pub fn pre(w: &World, id: ObjId, st: &TickState) -> bool {
    let (Some(line), ObjData::Tram(t)) = (tram_line(w, id), &w.obj(id).data) else { return true };
    let v = &t.base;
    let (x, y) = (v.base.pos.x, v.base.pos.y);
    if st.map.tile(x.into(), y.into()).is_some() {
        return true;
    }
    let Some(wp) = v.waypoints.first() else { return true };
    if (wp.head.f_0a as i8, wp.head.f_0b as i8) != entry_direction_in(st.map.rule_size(), x, y) {
        return true;
    }
    let Some(list) = list_of(v.f_48[2], 4) else { return true };
    let q = queue(w, line, list);
    // the walk keeps the element before the one it looks at: the tram ahead of me, or (I am not in the queue) the
    // element before the last one (0x621100..0x621160; none for a queue of one, nothing for an empty one)
    let ahead = match q.iter().position(|&o| o == id) {
        Some(0) => return true,
        Some(i) => q[i - 1],
        None if q.len() >= 2 => q[q.len() - 2],
        None => return true,
    };
    let Some(ahead) = w.obj(ahead).data.vehicle().map(|a| (a.base.pos.x, a.base.pos.y)) else { return true };
    !entry_blocked(list, (x, y), ahead)
}

/// After `Vehicle_tick` / `Vehicle_move`: facing, frame, and the turn at the far edge.
pub fn post(w: &mut World, id: ObjId, st: &TickState) {
    if w.obj(id).class != Class::Tram {
        return;
    }
    let Some(line) = tram_line(w, id) else { return };
    let (w5, h5) = (st.map.tiles_w() as i16, st.map.tiles_h() as i16);
    let ObjData::Tram(t) = &mut w.obj_mut(id).data else { return };
    let v = &mut t.base;
    let n = 4u8; // template model 4: byte 0
    (v.base.f_0e, v.base.f_10) = facing(v.f_48[2], n);
    v.base.f_0f = 0;
    if v.waypoints.first().map(|x| x.head.kind) != Some(3) {
        return;
    }
    let Some(tr) = turn(v.f_48[2], n, v.base.pos.x, v.base.pos.y, (v.base.pos.f_4, v.base.pos.f_5), w5, h5) else { return };
    v.base.pos.f_4 = tr.sub.0;
    v.base.pos.f_5 = tr.sub.1;
    v.f_48[2] = tr.heading;
    if let Some(d) = tr.dir.0 {
        v.f_64.0[2] = d as u32;
    }
    if let Some(d) = tr.dir.1 {
        v.f_64.0[3] = d as u32;
    }
    v.waypoints.insert(
        0,
        sv::Waypoint {
            head: sv::WaypointHead {
                pos: formats::save::objects::Pos { x: tr.wp.0, y: tr.wp.1, f_4: tr.sub.0, f_5: tr.sub.1 },
                kind: 0,
                f_0a: tr.wp.2 as u8,
                f_0b: tr.wp.3 as u8,
                f_0c: 0,
            },
            f_08: Some([0, 0]),
        },
    );
    queue_remove(w, line, tr.from, id);
    queue_append(w, line, tr.to, id);
}

#[cfg(test)]
mod tests {
    use super::*;


    /// Golden values: `Tram08_tick` 0x621020 in the emulator (`tools/tramcase.py`: fabricated tram + game queues,
    /// `Vehicle_tick` stubbed out; the fake map has height / width 0, so the new way-point's far coordinate is 0).
    /// Per case: tram `+4` (u32), `+8` (u16 sub-tile), heading `+0x4A`, `+0x6C` / `+0x70` (u64), facing `+0x0E`
    /// / `+0x10`, the new way-point's first 8 bytes and bytes `+8..+0xC`, and the queue list that holds the tram.
    #[test]
    fn turns_match_the_original() {
        // (heading, x, y, sub, [+4, +8, +0x4A, +0x6C, +0xE, +0x10, wp8, wp+8], from, to)
        #[rustfmt::skip]
        let cases: [(u8, i16, i16, (u8, u8), [i64; 8], usize, usize); 4] = [
            (0, 22, -1, (72, 48), [-65514, 12312, 2, 4_294_967_296, 1, 3, 3_465_519_913_263_038_464, 16_777_216], 0, 1),
            (1, 200, 52, (48, 72), [3_408_072, 6192, 3, 4_294_967_295, 2, 0, 1_742_893_283_425_583_104, 16_711_680], 2, 3),
            (2, 67, 160, (24, 48), [10_485_827, 12360, 0, -4_294_967_296, 3, 1, 3_479_312_182_829_842_432, -16_777_216], 1, 0),
            (3, -1, 137, (24, 48), [9_043_967, 18456, 1, 1, 0, 2, 5_194_902_758_582_386_688, 65_536], 3, 2),
        ];
        for (h, x, y, sub, g, from, to) in cases {
            let t = turn(h, 4, x, y, sub, 0, 0).unwrap();
            let (e, o) = facing(h, 4);
            assert_eq!((from, to), (t.from, t.to), "queues of heading {h}");
            assert_eq!(g[0], (u32::from(x as u16) | u32::from(y as u16) << 16) as i32 as i64, "+4");
            assert_eq!(g[1], i64::from(t.sub.0) | i64::from(t.sub.1) << 8, "+8 of heading {h}");
            assert_eq!(g[2], i64::from(t.heading), "+0x4A of heading {h}");
            let dirs = (t.dir.0.unwrap_or(0) as u32 as u64) | (t.dir.1.unwrap_or(0) as u32 as u64) << 32;
            assert_eq!(g[3], dirs as i64, "+0x6C / +0x70 of heading {h}");
            assert_eq!((g[4], g[5]), (i64::from(e), i64::from(o)), "facing of heading {h}");
            // way-point: kind 0, tile x, y, sub-tile (the tram's new one), then b8 = b9 = 0, dx, dy
            let wp8 = u64::from(t.wp.0 as u16) << 16 | u64::from(t.wp.1 as u16) << 32 | u64::from(t.sub.0) << 48 | u64::from(t.sub.1) << 56;
            assert_eq!(g[6], wp8 as i64, "way-point of heading {h}");
            let wpb = u32::from(t.wp.2 as u8) << 16 | u32::from(t.wp.3 as u8) << 24;
            assert_eq!(g[7] as i32 as u32, wpb, "dx / dy of heading {h}");
        }
        // entry wait: tram at y 160, the tram ahead at 140 (waits) / 100 (goes): facing stays 0x55 / becomes 1
        assert!(entry_blocked(0, (22, 160), (22, 140)));
        assert!(!entry_blocked(0, (22, 160), (22, 100)));
    }

    #[test]
    fn lists_and_turns_follow_the_decompilation() {
        assert_eq!([0, 1, 2, 3].map(|h| list_of(h, 4)), [Some(0), Some(2), Some(1), Some(3)]);
        let t = turn(0, 4, 22, -1, (72, 48), 200, 160).unwrap();
        assert_eq!((t.sub, t.heading, t.wp, t.from, t.to), ((0x18, 48), 2, (22, 160, 0, 1), 0, 1));
        let t = turn(1, 4, 200, 52, (48, 72), 200, 160).unwrap();
        assert_eq!((t.sub, t.heading, t.wp, t.dir), ((48, 0x18), 3, (-1, 52, -1, 0), (Some(-1), None)));
        let t = turn(2, 4, 67, 160, (24, 48), 200, 160).unwrap();
        assert_eq!((t.sub, t.heading, t.wp, t.from, t.to), ((0x48, 48), 0, (67, -1, 0, -1), 1, 0));
        let t = turn(3, 4, -1, 137, (24, 48), 200, 160).unwrap();
        assert_eq!((t.sub, t.heading, t.wp, t.dir), ((24, 0x48), 1, (200, 137, 1, 0), (Some(1), None)));
        assert_eq!(entry_direction(200, 22), (-1, 0));
        assert_eq!(entry_direction(-1, 160), (1, -1));
        assert_eq!(entry_direction(10, -1), (0, 1));
        assert!(entry_blocked(0, (22, 160), (22, 140)));
        assert!(!entry_blocked(0, (22, 160), (22, 128)));
        assert!(entry_blocked(3, (200, 22), (170, 22)));
    }
}
