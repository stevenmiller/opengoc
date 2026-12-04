// SPDX-License-Identifier: GPL-3.0-or-later
//! `Vehicle_leave_world` 0x618CD0 (vtable slot `+8` of all 7 vehicle vtables, "remove from the world") on the
//! tick's map: the vehicles [`crate::world::World::remove_object`] queued in `World::vehicle_leaves` (the weekly
//! turn and the people tick have no `&mut Map`) get the tile part ([`super::vehicle::slots::leave_world`]: slot 0
//! released, the lane counters of the counted slots down, the destination tile `+0x12C / +0x12E` loses
//! `+0x2C & 0xE0`) at the start of the next [`super::run_tick`], from their record that the World keeps after the
//! removal and the unsaved turn bits (`TickState::slot_turns`, dropped). Run 9 helper "run9_tick".
//!
//! `run_tick` also drains the queue after the slow half, so a vehicle deleted during a tick frees its tiles in that
//! tick (no longer one tick late). The original runs it at the deletion itself; the difference (later vehicles /
//! people of the same tick seeing the tiles still held) is not reached: run 50 a2, every caller of slot `+8` on a
//! vehicle is weekly or planning code (`crate::vehicle_retire` list: `Gang_end` 0x6E01B0 only from
//! `Gang_succession` 0x6D1410, `OrgMsg_sell_vehicle` 0x686080, `Detective_week`, `Leader_week`, the police / FBI
//! weeklies, `GoodsWeek`), the tick never deletes a truck / car / tram (the port's only in-tick `remove_object` is a
//! projectile's), and the per-vehicle `Vehicle_tick` / `Tram08_tick` seed probes of `run30_tick_draws`,
//! `run34_busy_week` and `run35_chain` match the original tick by tick (a vehicle retired in a tick would drop out of
//! its list there). The weekly turn uses [`week_map`]. 0x7127B0 (tile list / `Tile_remove_body`) is the World's own
//! unlink.

use super::run::TickState;
use crate::behaviour::Pos;
use crate::path::Waypoint;
use crate::world::{ObjData, World};

/// Applies and empties `w.vehicle_leaves`.
pub fn apply(w: &mut World, st: &mut TickState) {
    for id in std::mem::take(&mut w.vehicle_leaves) {
        let turns = st.slot_turns.remove(&id).unwrap_or([0; 12]);
        leave_on_map(w, id, turns, &mut st.map);
    }
}

/// The weekly turn's view of the map (run 35 M3): the World's tiles with the tile part of the vehicles retired so far
/// (`w.vehicle_leaves`, not emptied; the turn bits taken as 0) and then the pending tile marks applied. The original
/// frees a retired vehicle's tiles at once (0x618CD0), so a car placed later in `Week_end` (e.g. the police cars at
/// the station) can stop where a deleted one stood.
pub(crate) fn apply_week_map_changes(
    map: &mut crate::map::Map,
    leaves: impl FnOnce(&mut crate::map::Map),
    marks: &[crate::police_car::TileMark],
) {
    leaves(map);
    for m in marks {
        if let Some(mut t) = map.tile_mut(m.x.into(), m.y.into()) {
            t.flags2c = (t.flags2c & !m.clear) | m.set;
        }
    }
}

pub fn week_map(w: &World) -> crate::map::Map {
    let mut map = crate::map::Map::from_world(w);
    apply_week_map_changes(
        &mut map,
        |map| {
            for &id in &w.vehicle_leaves {
                leave_on_map(w, id, [0; 12], map);
            }
        },
        &w.tile_marks,
    );
    map
}

/// Run 82 t: [`week_map`] kept between calls that only add tile marks (the police cars of `Week_end` made one
/// after the other at the station: each car's placement adds a mark, and the next car asked for a new copy of a
/// Huge map). The kept map is used again when the game's blocks (id and every block's version), the street quarter
/// table, the bands, `+0x2DC`, the door table, the retired vehicles (ids and their objects' versions) and the marks
/// it applied are as they were; then only the marks added since are applied, in order (as `week_map` applies them
/// after the vehicles, the result is the same map). Anything else changed: a new [`week_map`].
#[derive(Default)]
pub struct WeekMapCache {
    kept: Option<(crate::map::Map, Vec<u64>, u64, Vec<(crate::world::ObjId, u64)>, Vec<crate::police_car::TileMark>)>,
}

impl WeekMapCache {
    /// [`week_map`] of `w`.
    pub fn get(&mut self, w: &World) -> &crate::map::Map {
        let blocks = &w.game.city.blocks;
        let leaves = || w.vehicle_leaves.iter().map(|&id| (id, w.objects.version(id.index()))).collect::<Vec<_>>();
        let reuse = match &self.kept {
            Some((map, ver, src, lv, marks)) => {
                let probe = crate::map::Map::from_world_inputs_equal(map, w);
                *src == blocks.id()
                    && ver.as_slice() == blocks.versions()
                    && probe
                    && *lv == leaves()
                    && w.tile_marks.len() >= marks.len()
                    && w.tile_marks[..marks.len()] == marks[..]
                    && map.blocks_w == w.game.city.blocks_w as i32
                    && map.blocks_h == w.game.city.blocks_h as i32
            }
            None => false,
        };
        if reuse {
            let (map, _, _, _, marks) = self.kept.as_mut().expect("checked");
            for m in &w.tile_marks[marks.len()..] {
                if let Some(mut t) = map.tile_mut(m.x.into(), m.y.into()) {
                    t.flags2c = (t.flags2c & !m.clear) | m.set;
                }
            }
            marks.extend_from_slice(&w.tile_marks[marks.len()..]);
        } else {
            self.kept = Some((week_map(w), blocks.versions().to_vec(), blocks.id(), leaves(), w.tile_marks.clone()));
        }
        let map = &self.kept.as_ref().expect("set").0;
        if crate::map::mapcache_verify() {
            assert!(*map == week_map(w), "GX_MAPCACHE_VERIFY: the kept week map differs from week_map");
        }
        map
    }
}

/// The tile part of 0x618CD0 for vehicle `id` on `map`.
fn leave_on_map(w: &World, id: crate::world::ObjId, turns: [u8; 12], map: &mut crate::map::Map) {
    {
        let o = &w.objects[id.index()];
        let v = match &o.data {
            ObjData::Tram(b) => &b.base,
            ObjData::Truck(b) => &b.base,
            ObjData::Car(b) => &b.base,
            _ => return,
        };
        let s = super::vehicle_slots_run::load_slots(v, &o.links, map, turns);
        let e = &v.base;
        let pos = Pos { x: e.pos.x, y: e.pos.y, sx: e.pos.f_4 as i8, sy: e.pos.f_5 as i8 };
        let queue: Vec<Waypoint> = v
            .waypoints
            .iter()
            .map(|x| {
                let h = &x.head;
                let [b8, b9] = x.f_08.unwrap_or([0, 0]);
                Waypoint { kind: h.kind, pos: Pos { x: h.pos.x, y: h.pos.y, sx: h.pos.f_4 as i8, sy: h.pos.f_5 as i8 }, b8, b9, dx: h.f_0a as i8, dy: h.f_0b as i8 }
            })
            .collect();
        let dest = (i32::from(v.pos.x), i32::from(v.pos.y));
        super::vehicle::slots::leave_world(&s, pos, &queue, dest, map);
    }
}

/// Run 60 b (owner report R3): clears the lane counters (`+0x2C` bits 8-23) of every street tile on which no vehicle
/// has a tile slot (`+0x84 + 12 i`), in the World's tiles; returns the number of tiles cleared. A lane count is a
/// count of vehicles' slots on the tile, so such a count is held by nobody: the original's own saves have none
/// (Week 25.011, Week 26.012, sds.02, sadasd.01: 0 tiles), the port's saves of the owner's play-test 2 had 2 / 44 /
/// 110 (weeks 2 / 3 / 4), left by the weekly marks the first tick applied after its vehicles ([`super::run`]).
/// Walkers wait at such a kerb for ever (`walk_rules::kerb_busy`), so the game repairs a loaded save with it.
pub fn clear_orphan_lanes(w: &mut World) -> usize {
    use formats::save::city::TileBody;
    let mut held = std::collections::HashSet::new();
    for o in &w.objects {
        if let Some(v) = o.data.vehicle() {
            held.extend(v.tiles.0.iter().filter(|t| !t.x.is_none()).map(|t| (usize::from(t.x), usize::from(t.y))));
        }
    }
    let bw = w.game.city.blocks_w as usize;
    let mut n = 0;
    for (bi, b) in w.game.city.blocks.iter_mut().enumerate() {
        for (ti, t) in b.tiles.iter_mut().enumerate() {
            let (x, y) = ((bi % bw) * 5 + ti % 5, (bi / bw) * 5 + ti / 5);
            if let TileBody::Kind0 { bits_2c, .. } | TileBody::Kind0B { bits_2c, .. } = &mut t.body {
                if (bits_2c[1] != 0 || bits_2c[2] != 0) && !held.contains(&(x, y)) {
                    bits_2c[1] = 0;
                    bits_2c[2] = 0;
                    n += 1;
                }
            }
        }
    }
    n
}

/// Run 61 a (owner report R3 rest): lowers each street tile's four lane counters (`+0x2C` bits 8-23) to the number
/// of vehicles' counted tile slots on it (the slots before `+0x144`, at least slot 0, up to the first empty one, by
/// their lane mask: lane 4 -> bits 8-11, 1 -> 12-15, 2 -> 16-19, 8 -> 20-23, as `slots::count_slots`); returns the
/// number of tiles lowered. A vehicle at a kind-2 stop has counted its slots down when it took its tile (0x80 on its
/// own tile, `vehicle_stop`), so its slots count only while that tile is not taken yet. Never raises a counter.
///
/// [`clear_orphan_lanes`] clears only tiles where no vehicle has any slot; the owner's port-written `Week 3.011`
/// also held surplus counts on tiles that a tram held at the load ((74, 62), (110, 27) on tram rows 62 / 27, and
/// (85, 62)): they turned into orphan counts only when the tram moved on, which looked like an in-week leak (run 60
/// b's car obj 5469 at tick 23468). The original's four saves have no counter above its slots' sum (test
/// `run61a_lane_trim.rs`), so the repair changes nothing there; the current port leaks none in a played week and
/// over the week change (run 61 a, `game --script` `lanecount` on the owner's Week 2.012 / Week 3.011).
pub fn trim_lane_counts(w: &mut World) -> usize {
    use formats::save::city::TileBody;
    let bw = w.game.city.blocks_w as usize;
    let at = |x: usize, y: usize| (y / 5) * bw + x / 5;
    let street_2c = |w: &World, x: usize, y: usize| -> Option<[u8; 3]> {
        match &w.game.city.blocks.get(at(x, y))?.tiles.get((y % 5) * 5 + x % 5)?.body {
            TileBody::Kind0 { bits_2c, .. } | TileBody::Kind0B { bits_2c, .. } => Some(*bits_2c),
            _ => None,
        }
    };
    // per tile: counts of lane 4, 1, 2, 8 (the nibbles of bytes 1 and 2, low first)
    let mut want: std::collections::HashMap<(usize, usize), [u32; 4]> = std::collections::HashMap::new();
    for o in &w.objects {
        let (Some(v), Some(e)) = (o.data.vehicle(), o.data.entity()) else { continue };
        if v.waypoints.first().is_some_and(|wp| wp.head.kind == 2) {
            let own = (e.pos.x >= 0 && e.pos.y >= 0).then(|| street_2c(w, e.pos.x as usize, e.pos.y as usize)).flatten();
            if own.is_some_and(|b| b[0] & 0x80 != 0) {
                continue;
            }
        }
        for (i, t) in v.tiles.0.iter().enumerate() {
            if i > 0 && i >= usize::from(v.f_144) || t.x.is_none() {
                break;
            }
            let (x, y) = (usize::from(t.x), usize::from(t.y));
            if street_2c(w, x, y).is_none() {
                continue;
            }
            let lanes = super::vehicle_slots_run::unpack_slot_bits(t.bits) & 0xF;
            let c = want.entry((x, y)).or_default();
            for (k, bit) in [4u32, 1, 2, 8].into_iter().enumerate() {
                if lanes & bit != 0 {
                    c[k] += 1;
                }
            }
        }
    }
    let mut n = 0;
    for (bi, b) in w.game.city.blocks.iter_mut().enumerate() {
        for (ti, t) in b.tiles.iter_mut().enumerate() {
            let (x, y) = ((bi % bw) * 5 + ti % 5, (bi / bw) * 5 + ti / 5);
            let (TileBody::Kind0 { bits_2c, .. } | TileBody::Kind0B { bits_2c, .. }) = &mut t.body else { continue };
            let c = want.get(&(x, y)).copied().unwrap_or_default();
            let mut nib = [bits_2c[1] & 0xF, bits_2c[1] >> 4, bits_2c[2] & 0xF, bits_2c[2] >> 4];
            let old = nib;
            for k in 0..4 {
                nib[k] = nib[k].min(c[k].min(15) as u8);
            }
            if nib != old {
                bits_2c[1] = nib[0] | nib[1] << 4;
                bits_2c[2] = nib[2] | nib[3] << 4;
                n += 1;
            }
        }
    }
    n
}
