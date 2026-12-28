// SPDX-License-Identifier: GPL-3.0-or-later
//! Map markers (game list `+0xA4`, 0x24-byte objects) and their effect entities (game list `+0x84`, 0x30-byte
//! entities of type byte 4, vtable 0x77F670): the fire / smoke animations on an attacked building (run 34 S).
//!
//! - `Building_attacked` 0x524820, impacts 1 (bomb) and 2 (fire), after the tile's damage slot `+0x84`: a new marker
//!   `MapMarker_ctor_on_tile` 0x51CC80 on the tile, appended to list `+0xA4` (0x52AF30, unique) — [`create`].
//! - `Game_tick`'s slow half: B4 every effect entity (`Effect04_tick` 0x51DAB0, [`crate::tick::effect_step`] with the
//!   frame count of its `Damage.dat` overlay bank, game `+0x7F0`; finished: off the map and deleted), then B5 every
//!   marker (`MapMarker_tick` 0x51D1A0; finished: `MapMarker_remove` 0x51CE40 and freed) — [`tick`].
//! - `Week_end`: every marker removed (0x51CE40) and list `+0x84` deleted — [`week_clear`].
//!
//! A marker counts itself in its tile's block (`u8` block `+0x78`, saved), and the street view does not cut away a
//! block with markers (`StreetDraw_tile` 0x5C7430; `game::street`). No game random numbers anywhere here; the
//! marker's sound draws the CRT `rand` (`Sound_marker` 0x6ABB70).
//!
//! A script step with its flag set refreshes the damaged-building looks of the marked tile's block
//! (`Block_refresh_damage_looks` 0x5560B0, [`crate::damage_looks`]; game random numbers for destroyed tiles), run 34 X.
//! Lists `+0xA4` / `+0x84` are saved in chunk 19 ([`Markers::from_saved`] / [`Markers::to_saved`], run 34 X).
//!
//! Not modelled: the effect entities in the tile entity lists (tile slot `+0x30`, `Entity_load` on a load; every
//! Rust reader of the tile lists filters by type, only the street view draws type 4, from this list).

use crate::world::World;

/// One step of a marker script (`Damage.dat` part, 0x14 bytes in game `+0x7E8`: count `+0`, overlay banks `+4`,
/// x offsets `+8`, y offsets `+0xC`, flag `+0x10`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct ScriptStep {
    pub banks: Vec<u32>,
    pub dx: Vec<u16>,
    pub dy: Vec<u16>,
    pub flag: u8,
}

/// The marker scripts (`Damage.dat` sets, game `+0x7E8`, 0xC bytes each: step count `i16 +0`, steps `+4`) and the
/// frame counts of the overlay banks (game `+0x7F0`, 8 bytes per bank: count byte `+0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct MarkerData {
    pub scripts: Vec<Vec<ScriptStep>>,
    pub bank_frames: Vec<u8>,
}

impl MarkerData {
    /// The marker scripts of a pack's `world/damage.json`.
    pub fn from_pack(d: &formats::locations::PackDamage) -> MarkerData {
        MarkerData {
            scripts: d
                .scripts
                .iter()
                .map(|s| s.iter().map(|p| ScriptStep { banks: p.banks.clone(), dx: p.dx.clone(), dy: p.dy.clone(), flag: u8::from(p.refresh) }).collect())
                .collect(),
            bank_frames: d.bank_frames.clone(),
        }
    }

    pub fn from_damage(d: &formats::locations::DamageDat) -> MarkerData {
        MarkerData {
            scripts: d
                .sets
                .iter()
                .map(|s| s.parts.iter().map(|p| ScriptStep { banks: p.a.clone(), dx: p.b.clone(), dy: p.c.clone(), flag: p.flag }).collect())
                .collect(),
            bank_frames: d.overlays.iter().map(|o| o.len().min(255) as u8).collect(),
        }
    }
}

/// A map marker (0x24 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct MapMarker {
    /// `+0` / `+4`: the script of each side (−1 = none).
    pub script: [i32; 2],
    /// `+8`: the next step (both sides).
    pub step: i32,
    /// `+0xC`: the attacked tile (its block counts the marker; `None` only from a save that stored no tile).
    pub tile: Option<(i16, i16)>,
    /// `+0x10` / `+0x18`: the tile each side's effects stand on (`None`: no side / no tile there).
    pub at: [Option<(i16, i16)>; 2],
    /// `+0x14` / `+0x1C`.
    pub f_14: i32,
    pub f_1c: i32,
    /// `+0x20`: copied into the effects' `+0x28`.
    pub b_20: u8,
}

/// An effect entity (0x30 bytes, type byte 4).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Effect {
    /// `+4` / `+6`: the tile; `+8` / `+9`: the sub-tile (side 0: 0x34 / 0x2C, side 1: 0x2C / 0x34).
    pub x: i16,
    pub y: i16,
    pub sx: u8,
    pub sy: u8,
    /// `+0xC`: the `Damage.dat` overlay bank.
    pub bank: i16,
    /// `+0xF`: the frame.
    pub frame: u8,
    /// `+0xA`: the type byte (4; kept as loaded).
    pub kind: u8,
    /// `+0xE`, `+0x10`, `+0x11`: entity bytes the effects never set (0 from the ctors 0x712580 / 0x51D8F0; kept as
    /// loaded).
    pub f_0e: u8,
    pub f_10: u8,
    pub f_11: u8,
    /// `+0x18` / `+0x1C`: the drawing offsets (the step's x, the step's y − 0x30).
    pub dx: i32,
    pub dy: i32,
    /// `+0x20`: 1 for side 1.
    pub side: u8,
    /// `+0x24`: the serial (global 0x79CF80, post-incremented).
    pub serial: u32,
    /// `+0x28`: the marker's `+0x20`.
    pub b_28: u8,
}

/// The markers, the effects and the serial counter, kept on the World ([`World::map_markers`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct Markers {
    /// Game list `+0xA4`.
    pub markers: Vec<MapMarker>,
    /// Game list `+0x84`.
    pub effects: Vec<Effect>,
    /// Global 0x79CF80.
    pub serial: u32,
}

impl Markers {
    /// The loader's part of save chunk 19 (0x657D90): the markers (0x51CE90) and effects (0x51DA40) in file order;
    /// every marker read sets the serial global, so it ends as the last marker's (0, `Game_ctor` 0x650EE0's value,
    /// without markers). The type-7 list stays in `game.chunk19` ([`crate::load_draws`] counts its ctor draws).
    pub fn from_saved(c: &formats::save::misc::Chunk19) -> Markers {
        let t = |p: Option<(u16, u16)>| p.map(|(x, y)| (x as i16, y as i16));
        Markers {
            markers: c
                .markers
                .iter()
                .map(|m| MapMarker {
                    script: m.script,
                    step: m.step,
                    tile: t(m.tiles[0]),
                    at: [t(m.tiles[1]), t(m.tiles[2])],
                    f_14: m.f_14,
                    f_1c: m.f_1c,
                    b_20: m.b_20,
                })
                .collect(),
            effects: c
                .effects
                .iter()
                .map(|e| Effect {
                    x: e.base.pos.x,
                    y: e.base.pos.y,
                    sx: e.base.pos.f_4,
                    sy: e.base.pos.f_5,
                    bank: e.base.f_0c as i16,
                    frame: e.base.f_0f,
                    kind: e.base.kind,
                    f_0e: e.base.f_0e,
                    f_10: e.base.f_10,
                    f_11: e.base.f_11,
                    dx: e.dx as i32,
                    dy: e.dy as i32,
                    side: e.side,
                    serial: e.serial,
                    b_28: e.b_28,
                })
                .collect(),
            serial: c.markers.last().map_or(0, |m| m.serial),
        }
    }

    /// `Game_save`'s part of chunk 19: the markers (0x51D010, each with the current serial global) and effects
    /// (0x51D9D0) into `c` (its type-7 list is left as it is). The original stores the tiles' own `u8` x / y.
    pub fn to_saved(&self, c: &mut formats::save::misc::Chunk19) {
        use formats::save::misc::{SavedEffect, SavedMarker};
        use formats::save::objects::{Entity, Pos};
        let t = |p: Option<(i16, i16)>| p.map(|(x, y)| (crate::map_size::coord_of(x).0, crate::map_size::coord_of(y).0));
        c.markers = self
            .markers
            .iter()
            .map(|m| SavedMarker {
                script: m.script,
                serial: self.serial,
                step: m.step,
                f_14: m.f_14,
                f_1c: m.f_1c,
                b_20: m.b_20,
                tiles: [t(m.tile), t(m.at[0]), t(m.at[1])],
            })
            .collect();
        c.effects = self
            .effects
            .iter()
            .map(|e| SavedEffect {
                base: Entity {
                    f_0e: e.f_0e,
                    f_10: e.f_10,
                    f_0f: e.frame,
                    f_0c: e.bank as u16,
                    f_11: e.f_11,
                    kind: e.kind,
                    pos: Pos { x: e.x, y: e.y, f_4: e.sx, f_5: e.sy },
                },
                dx: e.dx as u32,
                dy: e.dy as u32,
                serial: e.serial,
                side: e.side,
                b_28: e.b_28,
            })
            .collect();
    }
}

fn on_map(w: &World, x: i32, y: i32) -> Option<(i16, i16)> {
    let c = &w.game.city;
    (x >= 0 && y >= 0 && x < c.blocks_w as i32 * 5 && y < c.blocks_h as i32 * 5).then_some((x as i16, y as i16))
}

fn block_of(w: &World, x: i16, y: i16) -> Option<usize> {
    let (c, s) = (&w.game.city, w.map_size());
    // the original's byte positions (run 81 g: the full value on a Fan large city)
    (x >= 0 && y >= 0)
        .then(|| crate::lifecycle::block_index(s.wrap_pos(x.into()), s.wrap_pos(y.into()), c.blocks_w as i32) as usize)
        .filter(|&b| b < c.blocks.len())
}

/// `Sound_marker` 0x6ABB70(x · 0x60, y · 0x60): sample 0x27 + (CRT `rand() & 1`), queued like the other one-shot
/// sounds (only while the sound system is on, as `tick::sounds`).
fn sound_marker(w: &mut World, x: i16, y: i16) {
    if !w.sound_on {
        return;
    }
    let s = 0x27 + (w.crt.next() & 1) as u8;
    crate::tick::sounds::queue_sample(w, i32::from(x) * 0x60, i32::from(y) * 0x60, s, 0);
}

/// `MapMarker_ctor_on_tile` 0x51CC80 on tile (x, y) with the tile's state `state` (slot `+0xC8` = `Building_state`
/// 0x5268B0, `+0x38 & 7`; a linked part forwards to its anchor, 0x6B7940), then appended to list `+0xA4`:
/// - state 2 (burning): `Sound_marker`, side 0 plays script 0 on the tile itself, block `+0x78` + 1;
/// - state 3 (destroyed): `Sound_marker`, block `+0x78` + 1, both sides play script 1, on the tiles left (x − 1) and
///   right (x + 1) of it (`Map_tile_at`: none off the map), `+0x20` = 1;
/// - any other state: no script, **no count**, but the tile is kept in `+0xC`, so the removal one slow tick later
///   (0x51CE40) takes one from the block's counter all the same: it wraps below 0 (the block is then never cut away
///   in the street view until 255 more markers). Code-read. Reachable (run 50 d4, from the damage slots in
///   `tick::building_attack`): the valued slots (anchors of kinds 3 / 5 / 9, kinds 2 / 4 / 6 / 8, kind 7 of type 0)
///   set the state outright to 3 / 2, and the parts are attacked after their anchor (the marker reads the anchor's
///   state), but the simple slot 0x525570 (`damage`: kinds 1 / 10, kind 7 of type 1 / 2) only raises a state below
///   3 / 2, so a building under construction (state 4: a player-built charity of type 1 / 2) keeps state 4 under
///   impacts 1 and 2 and its marker takes this branch. No such tile in the 539 probed saves (simple-damage tiles:
///   states 0 and 3 only).
pub fn create(w: &mut World, x: i16, y: i16, state: u8) {
    let mut m = MapMarker { script: [-1, -1], step: 0, tile: Some((x, y)), at: [None, None], f_14: 0, f_1c: 0, b_20: 1 };
    match state {
        2 => {
            sound_marker(w, x, y);
            m.f_14 = 1;
            m.at[0] = Some((x, y));
            m.script = [0, -1];
            m.b_20 = 0;
            count(w, x, y, 1);
        }
        3 => {
            sound_marker(w, x, y);
            count(w, x, y, 1);
            m.at = [on_map(w, i32::from(x) - 1, y.into()), on_map(w, i32::from(x) + 1, y.into())];
            m.f_14 = 1;
            m.script = [1, 1];
            m.f_1c = 0;
            m.b_20 = 1;
        }
        _ => {}
    }
    w.map_markers.markers.push(m);
}

fn count(w: &mut World, x: i16, y: i16, d: i8) {
    if let Some(b) = block_of(w, x, y) {
        let c = &mut w.game.city.blocks[b].b_78;
        *c = c.wrapping_add(d as u8);
    }
}

static FIX_GW8: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fix_gw8(enabled: bool) {
    FIX_GW8.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

// The constructor increments only when assigning a script. The script ids
// survive save/load and do not change as the marker advances.
fn count_after_marker(counter: u8, script: [i32; 2], fixed: bool) -> u8 {
    if fixed && script == [-1, -1] {
        return counter;
    }
    crate::lifecycle::remove_marker(counter)
}

#[test]
fn gw8_only_balances_markers_that_were_counted() {
    for count in [0u8, 1, 2, 255] {
        assert_eq!(count_after_marker(count, [-1, -1], false), count.wrapping_sub(1));
        assert_eq!(count_after_marker(count, [-1, -1], true), count);
        for scripts in [[0, -1], [1, 1]] {
            for fixed in [false, true] {
                assert_eq!(count_after_marker(count.wrapping_add(1), scripts, fixed), count);
            }
        }
    }
}

/// `MapMarker_remove` 0x51CE40: the marker's block counter `+0x78` − 1 (wrapping; [`crate::lifecycle::remove_marker`]).
fn remove(w: &mut World, m: &MapMarker) {
    if let Some(b) = m.tile.and_then(|(x, y)| block_of(w, x, y)) {
        let c = &mut w.game.city.blocks[b].b_78;
        *c = count_after_marker(*c, m.script, FIX_GW8.load(std::sync::atomic::Ordering::Relaxed));
    }
}

/// `MapMarker_tick` 0x51D1A0 on marker `m` without the damage looks (see [`marker_tick_refresh`]).
pub fn marker_tick(data: &MarkerData, mk: &mut Markers, m: &mut MapMarker) -> bool {
    marker_tick_refresh(data, mk, m, &mut Vec::new())
}

/// `MapMarker_tick` 0x51D1A0 on marker `m`. For each side with a tile whose script has a step `m.step`: when the
/// step's flag is set and the marker has a tile, 0x5560B0 on the block of the marker's tile `+0xC` (pushed to
/// `refresh` for the caller, [`crate::damage_looks::refresh_block_of`]: it reads and changes only city tiles, so
/// running it after the effects are made keeps the order of its draws); then one effect per entry of the step (bank,
/// x offset, y offset − 0x30, the side's sub-tile and `+0x20`, the marker's `+0x20` in `+0x28`, the next serial),
/// put on the side's tile (slot `+0x30`) and appended to list `+0x84`. The step counter goes up when either side ran
/// a step; returns false when neither did (the marker is then removed).
pub fn marker_tick_refresh(data: &MarkerData, mk: &mut Markers, m: &mut MapMarker, refresh: &mut Vec<(i16, i16)>) -> bool {
    let mut ran = false;
    for side in 0..2 {
        let Some((x, y)) = m.at[side] else { continue };
        let Some(script) = usize::try_from(m.script[side]).ok().and_then(|s| data.scripts.get(s)) else { continue };
        let Some(step) = usize::try_from(m.step).ok().and_then(|k| script.get(k)) else { continue };
        ran = true;
        if step.flag != 0 {
            if let Some(t) = m.tile {
                refresh.push(t);
            }
        }
        for k in 0..step.banks.len() {
            let (sx, sy) = if side == 0 { (0x34, 0x2C) } else { (0x2C, 0x34) };
            mk.effects.push(Effect {
                x,
                y,
                sx,
                sy,
                bank: step.banks[k] as i16,
                frame: 0,
                kind: 4,
                f_0e: 0,
                f_10: 0,
                f_11: 0,
                dx: i32::from(step.dx.get(k).copied().unwrap_or(0) as i16),
                dy: i32::from(step.dy.get(k).copied().unwrap_or(0) as i16) - 0x30,
                side: side as u8,
                serial: mk.serial,
                b_28: m.b_20,
            });
            mk.serial = mk.serial.wrapping_add(1);
        }
    }
    if ran {
        m.step += 1;
    }
    ran
}

/// B4 and B5 of `Game_tick`'s slow half: every effect (`Effect04_tick` 0x51DAB0: frame + 1; at the bank's frame
/// count it stays on the last frame, leaves the map and is deleted), then every marker ([`marker_tick_refresh`] with
/// its damage-look refreshes; finished: removed from its block's count and freed). Without the marker data (no
/// `Damage.dat`) the markers end at once.
pub fn tick(w: &mut World) {
    let data: std::sync::Arc<MarkerData> = w.assets.as_ref().and_then(|a| a.markers.clone()).unwrap_or_default();
    let mut mk = std::mem::take(&mut w.map_markers);
    let mut keep = Vec::with_capacity(mk.effects.len());
    mk.effects.retain_mut(|e| {
        let n = data.bank_frames.get(e.bank as u16 as usize).copied().unwrap_or(0);
        let k = !crate::tick::effect_step(&mut e.frame, n);
        keep.push(k);
        k
    });
    // run 68 h: the effects that ended left their tiles' lists; the new ones (appended below, in creation order)
    // join the heads of theirs (slot `+0x30`)
    w.tile_people.retain_effects(&keep);
    let kept = mk.effects.len();
    let mut done = Vec::new();
    let mut refresh = Vec::new();
    let mut markers = std::mem::take(&mut mk.markers);
    markers.retain_mut(|m| {
        let keep = marker_tick_refresh(&data, &mut mk, m, &mut refresh);
        if !keep {
            done.push(m.clone());
        }
        keep
    });
    mk.markers = markers;
    for _ in kept..mk.effects.len() {
        w.tile_people.add_effect();
    }
    w.map_markers = mk;
    for (x, y) in refresh {
        crate::damage_looks::refresh_block_of(w, x, y);
    }
    for m in &done {
        remove(w, m);
    }
}

/// `Week_end`: every marker removed (0x51CE40, its block's count − 1) and list `+0xA4` emptied; list `+0x84` (the
/// effects) deleted. Returns the number of markers.
pub fn week_clear(w: &mut World) -> usize {
    let mk = std::mem::take(&mut w.map_markers.markers);
    for m in &mk {
        remove(w, m);
    }
    let n = w.map_markers.effects.len();
    w.map_markers.effects.clear();
    w.tile_people.retain_effects(&vec![false; n]);
    mk.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> MarkerData {
        let st = |n: usize, flag| ScriptStep { banks: (0..n as u32).collect(), dx: vec![5; n], dy: vec![0x40; n], flag };
        MarkerData { scripts: vec![vec![st(2, 0), st(1, 1)], vec![st(1, 0)]], bank_frames: vec![3, 2] }
    }

    #[test]
    fn marker_runs_its_script_then_ends() {
        let d = data();
        let mut mk = Markers::default();
        let mut m = MapMarker { script: [0, -1], step: 0, tile: Some((7, 8)), at: [Some((7, 8)), None], f_14: 1, f_1c: 0, b_20: 0 };
        assert!(marker_tick(&d, &mut mk, &mut m));
        assert_eq!(mk.effects.len(), 2);
        assert_eq!((mk.effects[1].bank, mk.effects[1].dx, mk.effects[1].dy, mk.effects[1].sx, mk.effects[1].sy), (1, 5, 0x10, 0x34, 0x2C));
        assert!(marker_tick(&d, &mut mk, &mut m));
        assert!(!marker_tick(&d, &mut mk, &mut m));
        assert_eq!((m.step, mk.serial), (2, 3));
        // side 1 of a destroyed building: both sides, sub-tile swapped
        let mut m = MapMarker { script: [1, 1], step: 0, tile: Some((7, 8)), at: [Some((6, 8)), Some((8, 8))], f_14: 1, f_1c: 0, b_20: 1 };
        assert!(marker_tick(&d, &mut mk, &mut m));
        let e = &mk.effects[mk.effects.len() - 1];
        assert_eq!((e.x, e.sx, e.sy, e.side, e.b_28), (8, 0x2C, 0x34, 1, 1));
    }
}
