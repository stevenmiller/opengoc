// SPDX-License-Identifier: GPL-3.0-or-later
//! Small save chunks that are game-object fields or short lists: 0, 3, 11, 13, 16, 19, 20, 21, 23.
//! Both loaders (`0x657D90`, `0x450F80`) read these the same way. `G+x` = game object offset.

use crate::cur::Cur;
use crate::{Error, Result};

/// One of the 40 records of chunk 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct HistoryEntry {
    /// The river table (docs/systems/map.md, `sim::map`): bit 0 = the river runs diagonally in this block column,
    /// bits 1–7 = its block row (e.g. 0x2E, 0x2F, 0x29, …).
    pub value: u32,
    /// The signed number of block rows the river moves in this column, in the low byte (0, 1, 3, 0xFD = -3,
    /// 0xFF = -1; `Pos_city_side` 0x606540); upper bytes 0 in all files.
    pub step: u32,
}

/// Chunk 0.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk0 {
    /// 320 bytes read as one block into `G+0x1398`: 40 × {u32, u32}, the river table, one entry per block column
    /// (`sim::map::Map::bands`, `sim::behaviour::city_side`).
    pub history: Vec<HistoryEntry>,
    /// `G+0x14D8` (the river area's first tile row); the loader also sets `G+0x2D8 = this / 5`. A byte in the Legacy
    /// layouts, u16 in memory (run 81 g, Fan large city step 3: a large city's river can lie past row 255).
    pub g_14d8: u16,
    /// `G+0x14D9` (the river area's last tile row), as `g_14d8`.
    pub g_14d9: u16,
    /// `G+0x2DC`.
    pub g_2dc: u32,
}

pub fn parse_chunk0(data: &[u8]) -> Result<Chunk0> {
    let mut c = Cur::new(data, "save chunk 0");
    // Fan V2 (run 82 b): `u32 n` entries, one per block column of a large city; the original layouts' 40
    let n = if super::wide() { c.count32()? } else { 40 };
    let history = (0..n).map(|_| Ok(HistoryEntry { value: c.u32()?, step: c.u32()? })).collect::<Result<_>>()?;
    let g_14d8 = c.pos()?;
    let g_14d9 = c.pos()?;
    let g_2dc = c.u32()?;
    super::finish(&c, 0)?;
    Ok(Chunk0 { history, g_14d8, g_14d9, g_2dc })
}

/// Chunk 3: four byte maps with one byte per city block (`blocks_w × blocks_h`, row-major as the block grid),
/// into the buffers at `G+0x988`, `G+0x98C`, `G+0x990`, `G+0x994` (allocated by the loader if missing).
/// One per gang: the edge bytes of the Territory overlay (`G+0x988 + 4g` = gang g's plane, written by 0x5C3C80;
/// `sim::plan_overlay::edge_byte`, checked against these saved maps in `plan_overlay_saves`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct BlockMaps {
    /// Run 82 z: one plane per gang slot of the save ([`super::gang_width`]); the planes past it are empty.
    pub maps: [Vec<u8>; super::objects::MAX_GANGS],
}

/// `blocks` = `blocks_w * blocks_h` from chunk 2.
pub fn parse_block_maps(data: &[u8], blocks: usize) -> Result<BlockMaps> {
    let mut c = Cur::new(data, "save chunk 3");
    let mut m = || -> Result<Vec<u8>> { Ok(c.take(blocks)?.to_vec()) };
    let n = super::gang_width();
    let mut maps: [Vec<u8>; super::objects::MAX_GANGS] = Default::default();
    for p in maps.iter_mut().take(n) {
        *p = m()?;
    }
    super::finish(&c, 3)?;
    Ok(BlockMaps { maps })
}

/// Chunk 11: 376 bytes read as one block into `G+0x1220` (bytes 0/1 in the files): the quarter table, 94 street
/// kinds × 4: byte `4·k + 2·qx + qy` ≠ 0 when quarter (qx, qy) of a street tile of kind k is pavement
/// (docs/systems/map.md, `sim::map::Map::quarter`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk11 {
    pub g_1220: Vec<u8>,
}

pub fn parse_chunk11(data: &[u8]) -> Result<Chunk11> {
    let mut c = Cur::new(data, "save chunk 11");
    let g_1220 = c.take(376)?.to_vec();
    super::finish(&c, 11)?;
    Ok(Chunk11 { g_1220 })
}

/// Chunk 13: street names, each `u8 len; char[len]` (the game appends a NUL). First `blocks_w + 1` names into
/// the pointer array at `G+0x156C` (the vertical streets: "… AVE" / "… RD", picked from `Data\Street.ver` by
/// the new-game code `0x654AD0`), then `blocks_h + 1` names into `G+0x14E8` (horizontal streets, "… ST",
/// from `Data\Street.hor`). One name per street line between the blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct StreetNames {
    /// `G+0x156C`, `blocks_w + 1` entries (Street.ver names).
    pub vertical: Vec<Vec<u8>>,
    /// `G+0x14E8`, `blocks_h + 1` entries (Street.hor names).
    pub horizontal: Vec<Vec<u8>>,
}

pub fn parse_street_names(data: &[u8], blocks_w: u32, blocks_h: u32) -> Result<StreetNames> {
    let mut c = Cur::new(data, "save chunk 13");
    let mut list = |n: u32| -> Result<Vec<Vec<u8>>> {
        (0..=n)
            .map(|_| {
                let len = c.u8()? as usize;
                Ok(c.take(len)?.to_vec())
            })
            .collect()
    };
    let vertical = list(blocks_w)?;
    let horizontal = list(blocks_h)?;
    super::finish(&c, 13)?;
    Ok(StreetNames { vertical, horizontal })
}

/// One 9-byte record of chunk 16 (12-byte object, reader `0x485C40`, then added to a list by `0x45D870`): a court
/// case (`CourtCase_ctor` 0x484500, docs/systems/court_week.md, `sim::court_week`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk16Entry {
    /// `+0` state, `+1` weeks left, `+2` police flag (the crime event's `+0x20` == 0: a police case, else FBI),
    /// `+3` verdict (constructor default 0xFF each).
    pub b: [u8; 4],
    /// `+8` (default 0).
    pub b8: u8,
    /// `+4` the crime event's id (default -1).
    pub v4: u32,
}

/// Chunk 16 (reader `0x485C40`): `u32 n; n × {u8 +0, +1, +2, +3, +8; u32 +4}`: the court-case list at game
/// `+0x6F20` (`Court_cases_week` 0x484CF0; writer 0x485DA0). Empty in all shipped files.
pub fn parse_chunk16(data: &[u8]) -> Result<Vec<Chunk16Entry>> {
    let mut c = Cur::new(data, "save chunk 16");
    let n = c.count32()?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let b = [c.u8()?, c.u8()?, c.u8()?, c.u8()?];
        let b8 = c.u8()?;
        let v4 = c.u32()?;
        out.push(Chunk16Entry { b, b8, v4 });
    }
    super::finish(&c, 16)?;
    Ok(out)
}

/// Chunk 19: three object lists, each `u32 n; n × object`, written by `Game_save` from the game lists `G+0xA4`
/// (count `+0xB0`), `G+0x84` (count `+0x90`) and `G+0x164` (count `+0x170`) and appended to them by the loader
/// (0x657D90; scenario loader 0x450F80 with the legacy readers 0x4463D0 / 0x446550 / 0x44FE20, same bytes):
/// - [`SavedMarker`]: the map markers (0x24-byte objects, `operator new` + ctor 0x51CC50, reader 0x51CE90, writer
///   0x51D010; `sim::map_markers`);
/// - [`SavedEffect`]: their effect entities (0x30 bytes from the pool 0x51DAF0, ctor 0x51D8F0, vtable 0x77F670:
///   load slot `+0x14` 0x51DA40, save slot `+0x10` 0x51D9D0);
/// - [`Type07`](super::objects::chunks::Type07): the type-7 one-shot animations (ctor 0x43E100, which draws one game
///   random number, vtable 0x77E3F8: load 0x43E200, save 0x43E1D0; not modelled by `sim`, kept as read).
///
/// The effects and type-7 objects go onto their tile's entity list as they load (`Entity_load` 0x7126D0). Empty in
/// every shipped file; the layout is from the code (run 34 X) and emulator-checked on a save made after a fire and
/// a bomb (crates/sim/tests/run34_chunk19.rs).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk19 {
    pub markers: Vec<SavedMarker>,
    pub effects: Vec<SavedEffect>,
    pub t07: Vec<super::objects::chunks::Type07>,
}

/// A map marker as saved (writer 0x51D010): `i32 +0; i32 +4; u32 serial; i32 +8; i32 +0x14; i32 +0x1C; u8 +0x20`,
/// then for each tile pointer `+0xC`, `+0x10`, `+0x18`: `u32 present` (the writer stores 1 / 0, the reader tests
/// for non-zero) and, when present, the tile's `u8 +4` (x) and `u8 +5` (y) (`Map_tile_at` 0x664D50 on load).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct SavedMarker {
    /// `+0` / `+4`: the script of each side (−1 = none).
    pub script: [i32; 2],
    /// The effect serial counter (global 0x79CF80) at save time; every marker read sets the global again, so after
    /// a load it holds the last marker's value (unchanged without markers; `Game_ctor` 0x650EE0 sets it to 0).
    pub serial: u32,
    /// `+8`: the next script step.
    pub step: i32,
    /// `+0x14` / `+0x1C`.
    pub f_14: i32,
    pub f_1c: i32,
    /// `+0x20`.
    pub b_20: u8,
    /// `+0xC` (the attacked tile), `+0x10` (side 0's tile), `+0x18` (side 1's tile).
    pub tiles: [Option<(u16, u16)>; 3],
}

/// An effect entity as saved (0x51D9D0): the entity part (`Entity` 0x712650 / 0x7126D0, 13 bytes) then `u32 +0x18;
/// u32 +0x1C; u32 +0x24; u8 +0x20; u8 +0x28`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct SavedEffect {
    pub base: super::objects::Entity,
    /// `+0x18` / `+0x1C`: the drawing offsets.
    pub dx: u32,
    pub dy: u32,
    /// `+0x24`: the serial.
    pub serial: u32,
    /// `+0x20`: the side (0 / 1).
    pub side: u8,
    /// `+0x28`: the marker's `+0x20`.
    pub b_28: u8,
}

fn saved_marker(c: &mut Cur) -> Result<SavedMarker> {
    let script = [c.u32()? as i32, c.u32()? as i32];
    let serial = c.u32()?;
    let step = c.u32()? as i32;
    let f_14 = c.u32()? as i32;
    let f_1c = c.u32()? as i32;
    let b_20 = c.u8()?;
    let mut tiles = [None; 3];
    for t in &mut tiles {
        match c.u32()? {
            0 => {}
            1 => *t = Some((c.pos()?, c.pos()?)),
            v => return Err(Error::Invalid(format!("save chunk 19: marker tile flag {v} (the writer stores 0 / 1)"))),
        }
    }
    Ok(SavedMarker { script, serial, step, f_14, f_1c, b_20, tiles })
}

fn saved_effect(c: &mut Cur) -> Result<SavedEffect> {
    use super::objects::Rd;
    Ok(SavedEffect {
        base: super::objects::Entity::rd(c)?,
        dx: c.u32()?,
        dy: c.u32()?,
        serial: c.u32()?,
        side: c.u8()?,
        b_28: c.u8()?,
    })
}

pub fn parse_chunk19(data: &[u8]) -> Result<Chunk19> {
    use super::objects::Rd;
    let mut c = Cur::new(data, "save chunk 19");
    let n = c.count32()?;
    let markers = (0..n).map(|_| saved_marker(&mut c)).collect::<Result<_>>()?;
    let n = c.count32()?;
    let effects = (0..n).map(|_| saved_effect(&mut c)).collect::<Result<_>>()?;
    let t07 = Vec::<super::objects::chunks::Type07>::rd(&mut c)?;
    super::finish(&c, 19)?;
    Ok(Chunk19 { markers, effects, t07 })
}

/// Writes chunk 19 (the inverse of [`parse_chunk19`]).
pub fn write_chunk19(v: &Chunk19) -> Vec<u8> {
    use super::objects::Wr;
    let mut w = Vec::new();
    (v.markers.len() as u32).wr(&mut w);
    for m in &v.markers {
        for x in [m.script[0] as u32, m.script[1] as u32, m.serial, m.step as u32, m.f_14 as u32, m.f_1c as u32] {
            x.wr(&mut w);
        }
        w.push(m.b_20);
        for t in &m.tiles {
            match t {
                Some((x, y)) => {
                    1u32.wr(&mut w);
                    super::objects::Coord(*x).wr(&mut w);
                    super::objects::Coord(*y).wr(&mut w);
                }
                None => 0u32.wr(&mut w),
            }
        }
    }
    (v.effects.len() as u32).wr(&mut w);
    for e in &v.effects {
        e.base.wr(&mut w);
        for x in [e.dx, e.dy, e.serial] {
            x.wr(&mut w);
        }
        w.extend_from_slice(&[e.side, e.b_28]);
    }
    v.t07.wr(&mut w);
    w
}

/// Chunk 20: `u32 n; n × {u8 kind; object}`, the list at `G+0x2A8` (the arrest markers,
/// `sim::tick::arrest_marker`). `Game_save` 0x65D320 writes per list node the object's byte `+0x24` (the marker's
/// mode: 0, 3 for a body marker) and then always the base writer 0x521530 (a direct call, not a vtable slot): the
/// spot iterator (0x60BFA0: `+0` i16, `+2` i16, `+4` u8, `+5` u8, `+8`, `+0xC`, `+0x10`, `+0x14` u32), `+0x1C`
/// done, `+0x20` serial and the global 0x79D000 (the serial counter, the same value in every entry). The people list
/// is not saved. The reader 0x521580 makes kind 1 a 0x94-byte `0x521F90`, 2 a 0x68-byte `0x5231B0`, any other the
/// 0x68-byte `0x5212C0`. The list is emptied by `World_cleanup_week` 0x663A00 at every week end and the original
/// saves only from the organiser between weeks, so every shipped file has `n` = 0; a mid-week save of the port
/// (or `Game_save` called inside a week in the emulator, run 76 b: 16 entries after tick 24000 of the busy week)
/// holds the live markers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk20 {
    pub entries: Vec<Chunk20Entry>,
    /// Not chunk-20 bytes: the ids of the markers' people (lists `+0x28`, `+0x48`, marker by marker) that
    /// `Save_write_refs` 0x65F460 writes into chunk 12 without counts (0x5215D0; `refs::parse_with_markers`). A save
    /// made with switch GZ3 has two counts of 0 per marker here.
    pub people: Vec<u32>,
}

/// One object of chunk 20 (writer 0x521530 after the kind byte).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk20Entry {
    /// Byte `+0x24` of the object (the marker's mode).
    pub kind: u8,
    /// The spot iterator `+0x04`: position `+0` / `+2` (tile), `+4` / `+5` (sub-tile).
    pub x: i16,
    pub y: i16,
    pub sx: u8,
    pub sy: u8,
    /// Spot `+8`, `+0xC` (size), `+0x10`, `+0x14` (sign).
    pub f_8: u32,
    pub size: u32,
    pub f_10: u32,
    pub sign: u32,
    /// `+0x1C` (done flag).
    pub done: u32,
    /// `+0x20` (serial).
    pub serial: u32,
    /// The global 0x79D000 at the save.
    pub global: u32,
}

pub fn parse_chunk20(data: &[u8]) -> Result<Chunk20> {
    let mut c = Cur::new(data, "save chunk 20");
    let n = c.u32()?;
    let mut entries = Vec::new();
    for _ in 0..n {
        entries.push(Chunk20Entry {
            kind: c.u8()?,
            x: c.i16()?,
            y: c.i16()?,
            sx: c.u8()?,
            sy: c.u8()?,
            f_8: c.u32()?,
            size: c.u32()?,
            f_10: c.u32()?,
            sign: c.u32()?,
            done: c.u32()?,
            serial: c.u32()?,
            global: c.u32()?,
        });
    }
    super::finish(&c, 20)?;
    Ok(Chunk20 { entries, people: Vec::new() })
}

/// One 8-byte object of chunk 21 (stored as read: eight single-byte fields).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk21Entry {
    /// `+0`.
    pub b0: u8,
    /// The 8-byte sub-records (`n` = `+1`).
    pub items: Vec<[u8; 8]>,
}

/// Chunk 21 (`0x5A62A0`, legacy `0x444050` per element): `u8 n` → `G+0x6F40`; array of n 8-byte objects at
/// `G+0x6F6C`; each `u8 +0; u8 m; m × 8 bytes`. Not reachable with shipped data: `n` is 0 in every shipped file
/// and nothing but the loaders writes game `+0x6F40` / `+0x6F6C` (every access by displacement: `Game_ctor` /
/// 0x653317 ctor and dtor, the two loaders, `Game_save`). The entries look like condition lists (hostility, gang
/// `+0x4B8`, `+0x490 + g`, `+0x4BB + g` tests in 0x5A6490), but that evaluator has no caller (run 47 V4).
pub fn parse_chunk21(data: &[u8]) -> Result<Vec<Chunk21Entry>> {
    let mut c = Cur::new(data, "save chunk 21");
    let n = c.u8()?;
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let b0 = c.u8()?;
        let m = c.u8()?;
        let items = (0..m).map(|_| Ok(c.take(8)?.try_into().unwrap())).collect::<Result<_>>()?;
        out.push(Chunk21Entry { b0, items });
    }
    super::finish(&c, 21)?;
    Ok(out)
}

/// Chunk 23 (`0x4BBD30`, this = `G+0x2554`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Chunk23 {
    /// `G+0x2554`.
    pub g_2554: u8,
    /// `G+0x2555`.
    pub g_2555: u8,
    /// Packed byte: bit 7 → `G+0x2558` (0/1), bits 0–6 → `G+0x255C`.
    pub packed: u8,
    /// 24 bytes → `G+0x2578`: 6 × i32 shares of the candidate slots (2 civilians, 4 gangs). The election keeps the
    /// original's four gang candidates with more gangs (docs/fan_eight_gangs.md, run 82 y).
    pub g_2578: [u8; 24],
}

impl Chunk23 {
    pub fn g_2558(&self) -> bool {
        self.packed & 0x80 != 0
    }
    pub fn g_255c(&self) -> u8 {
        self.packed & 0x7F
    }
}

pub fn parse_chunk23(data: &[u8]) -> Result<Chunk23> {
    let mut c = Cur::new(data, "save chunk 23");
    let g_2554 = c.u8()?;
    let g_2555 = c.u8()?;
    let packed = c.u8()?;
    let g_2578 = c.take(24)?.try_into().unwrap();
    super::finish(&c, 23)?;
    Ok(Chunk23 { g_2554, g_2555, packed, g_2578 })
}

#[cfg(test)]
mod chunk19_tests {
    use super::*;
    use crate::save::objects::chunks::Type07;
    use crate::save::objects::{Entity, Pos};

    fn entity(kind: u8) -> Entity {
        Entity { f_0e: 1, f_10: 2, f_0f: 3, f_0c: 0x1F, f_11: 5, kind, pos: Pos { x: 26, y: 27, f_4: 0x34, f_5: 0x2C } }
    }

    /// Chunk 19 with one entry in each list: parse(write(v)) == v and the byte count of each object
    /// (marker 25 + 2 per present tile, effect 13 + 14, type 7 13 + 1).
    #[test]
    fn chunk19_round_trip() {
        let v = Chunk19 {
            markers: vec![SavedMarker {
                script: [1, -1],
                serial: 58,
                step: 4,
                f_14: 1,
                f_1c: 0,
                b_20: 1,
                tiles: [Some((27, 27)), Some((26, 27)), None],
            }],
            effects: vec![SavedEffect { base: entity(4), dx: 47, dy: (-4i32) as u32, serial: 57, side: 1, b_28: 1 }],
            t07: vec![Type07 { base: entity(7), f_18: 9 }],
        };
        let b = write_chunk19(&v);
        assert_eq!(b.len(), 12 + (25 + 6 + 6 + 4) + (13 + 14) + (13 + 1));
        assert_eq!(parse_chunk19(&b).unwrap(), v);
        assert_eq!(write_chunk19(&Chunk19::default()), vec![0; 12]);
        // the reader tests the tile flag for non-zero; the writer only stores 0 / 1, so others are refused
        let mut bad = b.clone();
        bad[4 + 25 + 6] = 2;
        assert!(parse_chunk19(&bad).is_err());
    }
}

#[cfg(test)]
mod chunk20_tests {
    use super::*;

    /// Run 76 b: chunk 20 with two markers: 35 bytes each after the count, parse(write(v)) == v.
    #[test]
    fn chunk20_round_trip() {
        let e = |kind, serial| Chunk20Entry { kind, x: 150, y: 37, sx: 0x7F, sy: 0xC9, f_8: 2, size: 4, f_10: 1, sign: u32::MAX, done: 1, serial, global: 16 };
        let v = Chunk20 { entries: vec![e(0, 0), e(3, 6)], people: Vec::new() };
        let bytes = crate::save::write_chunks::chunk20(&v);
        assert_eq!(bytes.len(), 4 + 2 * 35);
        assert_eq!(parse_chunk20(&bytes).unwrap(), v);
        assert_eq!(parse_chunk20(&[0; 4]).unwrap(), Chunk20::default());
    }
}
