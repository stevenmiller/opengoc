// SPDX-License-Identifier: GPL-3.0-or-later
//! `Graphics/Map Graphics/locations.dat` (street-view building layouts) and `Graphics/Damage.dat`
//! (docs/formats/locations.md). Loaders 0x727660 and 0x727450, mapped by emulating them (tools/EmuCall.java).

use crate::{Error, GameDir, Result};
use serde::Deserialize;

/// Pack files that replace `locations.dat` and the simulation part of `Damage.dat` (stage 5 step 10,
/// docs/status/stage5-step10.md).
pub const PACK_LOCATIONS: &str = "world/locations.json";
pub const PACK_DAMAGE: &str = "world/damage.json";

/// Little-endian cursor; every read is bounds-checked.
struct Cur<'a> {
    d: &'a [u8],
    p: usize,
    what: &'static str,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = self
            .d
            .get(self.p..self.p + n)
            .ok_or(Error::Truncated { what: self.what, need: self.p + n, have: self.d.len() })?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u16s(&mut self, n: usize) -> Result<Vec<u16>> {
        (0..n).map(|_| self.u16()).collect()
    }
    fn u32s(&mut self, n: usize) -> Result<Vec<u32>> {
        (0..n).map(|_| self.u32()).collect()
    }
    fn done(&self) -> Result<()> {
        if self.p == self.d.len() {
            Ok(())
        } else {
            Err(Error::Invalid(format!("{}: {} bytes left over", self.what, self.d.len() - self.p)))
        }
    }
}

/// Staggered isometric grid of tile references (0x712290): even rows hold `cols - 1` entries, odd rows `cols`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub rows: u32,
    pub cols: u32,
    pub cells: Vec<Vec<u32>>,
}

fn grid(c: &mut Cur) -> Result<Grid> {
    let rows = c.u32()?;
    let cols = c.u32()?;
    let cells = (0..rows).map(|r| c.u32s((cols - if r % 2 == 0 { 1 } else { 0 }) as usize)).collect::<Result<_>>()?;
    Ok(Grid { rows, cols, cells })
}

/// One building/location graphic: four grids and a byte. `StreetDraw_tile` 0x5C7430 draws grid 0 in the normal
/// view, grid 1 in the flipped view, and for the ground level of a building tile (kind 1..10, `+0x2C` bit 14) in
/// state 1 / 2 grid 2 / 3 (`game::street_draw::draw_tile`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub grids: [Grid; 4],
    pub flag: u8,
    /// Pack-only: this ground picture already includes all storeys.
    #[serde(default)]
    pub whole_building: bool,
}

/// Record read by 0x726890.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedRecord {
    pub bytes: Vec<u8>,
    pub a: u16,
    pub b: u32,
    pub c: u16,
    pub d: u16,
    pub e: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationsDat {
    pub table: Vec<u32>,
    pub locations: Vec<Location>,
    pub records: Vec<NamedRecord>,
    /// Three u16 lists per entry.
    pub sequences: Vec<[Vec<u16>; 3]>,
    /// Three lists of 32-byte records = 16 u16 location indices each, indexed by a 4-bit neighbour mask (8 tile
    /// above, 4 right, 2 left, 1 below: that neighbour building has a piece at this level). Game `+0x7F8` / `+0x800`
    /// / `+0x808` (counts `+0x7F4` / `+0x7FC` / `+0x804`): `Tile_damage_look` 0x528170 builds the look of a
    /// destroyed building (tile state 3) from a random record per level: list 0 for the ground level, list 2 for
    /// the level under the roof when the look's last-level byte has bit 0, list 1 for the others (`sim::damage_looks`).
    pub blocks: [Vec<[u8; 32]>; 3],
    pub words: [u16; 4],
    pub lists: [Vec<u16>; 3],
}

pub fn parse_locations(data: &[u8]) -> Result<LocationsDat> {
    let mut c = Cur { d: data, p: 0, what: "locations.dat" };
    let n = c.u32()? as usize;
    let table = c.u32s(n)?;
    let n = c.u16()? as usize;
    let mut locations = Vec::with_capacity(n);
    for _ in 0..n {
        let grids = [grid(&mut c)?, grid(&mut c)?, grid(&mut c)?, grid(&mut c)?];
        locations.push(Location { grids, flag: c.u8()?, whole_building: false });
    }
    let n = c.u16()? as usize;
    let mut records = Vec::with_capacity(n);
    for _ in 0..n {
        let len = c.u8()? as usize;
        records.push(NamedRecord {
            bytes: c.take(len)?.to_vec(),
            a: c.u16()?,
            b: c.u32()?,
            c: c.u16()?,
            d: c.u16()?,
            e: c.u8()?,
        });
    }
    let n = c.u8()? as usize;
    let mut sequences = Vec::with_capacity(n);
    for _ in 0..n {
        let mut s: [Vec<u16>; 3] = Default::default();
        for v in &mut s {
            let k = c.u8()? as usize;
            *v = c.u16s(k)?;
        }
        sequences.push(s);
    }
    let mut blocks: [Vec<[u8; 32]>; 3] = Default::default();
    for b in &mut blocks {
        let k = c.u32()? as usize;
        *b = (0..k).map(|_| Ok(c.take(32)?.try_into().unwrap())).collect::<Result<_>>()?;
    }
    let words = [c.u16()?, c.u16()?, c.u16()?, c.u16()?];
    let mut lists: [Vec<u16>; 3] = Default::default();
    for l in &mut lists {
        let k = c.u32()? as usize;
        *l = c.u16s(k)?;
    }
    c.done()?;
    Ok(LocationsDat { table, locations, records, sequences, blocks, words, lists })
}

/// What a pack's `world/locations.json` holds: [`LocationsDat`] plus a `provenance` line.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackLocations {
    provenance: String,
    table: Vec<u32>,
    locations: Vec<Location>,
    records: Vec<NamedRecord>,
    sequences: Vec<[Vec<u16>; 3]>,
    blocks: [Vec<[u8; 32]>; 3],
    words: [u16; 4],
    lists: [Vec<u16>; 3],
}

/// Limits of a pack's location set (structure only; the engine's own bounds).
pub mod limits {
    /// Locations, records and sequences are counted by 16-bit and 8-bit fields.
    pub const MAX_LOCATIONS: usize = 65535;
    pub const MAX_SEQUENCES: usize = 255;
    /// Building categories: the engine addresses a record as `table[category] + type` for 14 categories.
    pub const CATEGORIES: usize = 14;
    /// A grid is the building's tile window: rows by columns of pieces.
    pub const MAX_GRID: u32 = 32;
}

/// Parses and validates a pack's `world/locations.json` (rule locations-v1, tools/make_data_pack.py). Checks
/// structure only: the table is 14 ascending record numbers inside the record list, every grid has the staggered
/// row shape, every index names something that exists, and every list a random pick draws from has an entry.
pub fn parse_pack_locations(bytes: &[u8]) -> Result<LocationsDat> {
    let bad = |m: String| Error::Invalid(m);
    let p: PackLocations = serde_json::from_slice(bytes).map_err(|e| bad(format!("locations: {e}")))?;
    let provenance = p.provenance;
    let dat = LocationsDat { table: p.table, locations: p.locations, records: p.records, sequences: p.sequences, blocks: p.blocks, words: p.words, lists: p.lists };
    if provenance.trim().is_empty() {
        return Err(bad("locations: provenance must say where the data comes from".into()));
    }
    let n = dat.locations.len();
    if !(1..=limits::MAX_LOCATIONS).contains(&n) {
        return Err(bad(format!("locations: {n} locations, expected 1 to {}", limits::MAX_LOCATIONS)));
    }
    let loc = |what: String, v: u32| -> Result<()> {
        if v as usize >= n { Err(bad(format!("locations: {what} is {v} but there are {n} locations"))) } else { Ok(()) }
    };
    if dat.table.len() != limits::CATEGORIES || dat.table[0] != 0 || dat.table.windows(2).any(|w| w[0] > w[1]) || dat.table[limits::CATEGORIES - 1] as usize >= dat.records.len().max(1) {
        return Err(bad(format!("locations: the category table needs {} ascending record numbers from 0, the last inside the {} records", limits::CATEGORIES, dat.records.len())));
    }
    for (i, l) in dat.locations.iter().enumerate() {
        for (g, grid) in l.grids.iter().enumerate() {
            if !(1..=limits::MAX_GRID).contains(&grid.rows) || !(2..=limits::MAX_GRID).contains(&grid.cols) || grid.cells.len() != grid.rows as usize {
                return Err(bad(format!("locations: location {i} grid {g} is not 1 to {0} rows of 2 to {0} columns", limits::MAX_GRID)));
            }
            for (r, row) in grid.cells.iter().enumerate() {
                let want = grid.cols as usize - usize::from(r % 2 == 0);
                if row.len() != want {
                    return Err(bad(format!("locations: location {i} grid {g} row {r} has {} cells, expected {want} (even rows one fewer than the columns)", row.len())));
                }
            }
        }
    }
    if dat.sequences.len() > limits::MAX_SEQUENCES {
        return Err(bad(format!("locations: {} sequences, expected at most {}", dat.sequences.len(), limits::MAX_SEQUENCES)));
    }
    for (i, r) in dat.records.iter().enumerate() {
        loc(format!("record {i} ground piece"), u32::from(r.a))?;
        if r.bytes.len() > 255 || r.bytes.iter().any(|&s| s as usize >= dat.sequences.len()) {
            return Err(bad(format!("locations: record {i} names a sequence that does not exist")));
        }
    }
    for (i, s) in dat.sequences.iter().enumerate() {
        if s[0].is_empty() || s[2].is_empty() {
            return Err(bad(format!("locations: sequence {i} needs at least one middle piece and one top piece")));
        }
        for v in s.iter().flatten() {
            loc(format!("sequence {i} piece"), u32::from(*v))?;
        }
    }
    for (b, list) in dat.blocks.iter().enumerate() {
        if list.is_empty() {
            return Err(bad(format!("locations: rubble list {b} is empty")));
        }
        for rec in list {
            for k in 0..16 {
                loc(format!("rubble list {b} piece"), u32::from(u16::from_le_bytes([rec[2 * k], rec[2 * k + 1]])))?;
            }
        }
    }
    for w in dat.words {
        loc("special location".into(), u32::from(w))?;
    }
    for (c, list) in dat.lists.iter().enumerate() {
        if (c < 2 && list.len() < 2) || list.is_empty() {
            return Err(bad(format!("locations: list {c} has {} entries, expected {}", list.len(), if c < 2 { "at least 2 (entry 0 is never chosen)" } else { "at least 1" })));
        }
        for v in list {
            loc(format!("list {c} entry"), u32::from(*v))?;
        }
    }
    Ok(dat)
}

/// The locations of the pack (`world/locations.json`) when it has them, else the install's `locations.dat`. In
/// independent mode a missing pack file is an error.
pub fn load_locations(g: &GameDir) -> Result<LocationsDat> {
    if let Some(bytes) = g.pack_file(PACK_LOCATIONS)? {
        return parse_pack_locations(&bytes).map_err(|e| Error::Invalid(format!("pack locations ({PACK_LOCATIONS}): {e}")));
    }
    if g.is_independent() {
        return Err(Error::Invalid(format!("independent mode: LOCATIONS is required from the pack and {PACK_LOCATIONS} is missing")));
    }
    parse_locations(&g.read("Graphics/Map Graphics/locations.dat")?)
}

/// One effect step of a pack's marker script: overlay banks and their offsets, and whether the step refreshes the
/// damaged-building looks (`DamagePart` without its numbers' original layout).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackStep {
    pub banks: Vec<u32>,
    pub dx: Vec<u16>,
    pub dy: Vec<u16>,
    pub refresh: bool,
}

/// What a pack's `world/damage.json` holds for the simulation: the marker scripts (index 0 plays on a burning
/// building, index 1 on both sides of a destroyed one) and the frame count of each overlay bank. The overlay pictures
/// are art (`Graphics/Damage.dat` of the pack, presentation); the simulation needs only their frame counts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackDamage {
    pub provenance: String,
    pub scripts: Vec<Vec<PackStep>>,
    pub bank_frames: Vec<u8>,
}

/// Limits of a pack's marker data.
pub mod damage_limits {
    pub const SCRIPTS: usize = 2;
    pub const MAX_STEPS: usize = 255;
    pub const MAX_EFFECTS: usize = 8;
    pub const MAX_BANKS: usize = 255;
    /// A step's offsets are below this (the effect is drawn near the tile: offsets are in sub-tile units).
    pub const MAX_OFFSET: u16 = 0x100;
}

/// Parses and validates a pack's `world/damage.json` (rule damage-v1): two scripts, each 1 to 255 steps of at most 8
/// effects; every bank number names a bank with 1 to 255 frames; every effect has both offsets.
pub fn parse_pack_damage(bytes: &[u8]) -> Result<PackDamage> {
    let bad = |m: String| Error::Invalid(m);
    let d: PackDamage = serde_json::from_slice(bytes).map_err(|e| bad(format!("damage: {e}")))?;
    if d.provenance.trim().is_empty() {
        return Err(bad("damage: provenance must say where the data comes from".into()));
    }
    if d.scripts.len() != damage_limits::SCRIPTS {
        return Err(bad(format!("damage: {} scripts, expected {}", d.scripts.len(), damage_limits::SCRIPTS)));
    }
    if d.bank_frames.is_empty() || d.bank_frames.len() > damage_limits::MAX_BANKS || d.bank_frames.contains(&0) {
        return Err(bad("damage: bank_frames needs 1 to 255 banks of 1 to 255 frames".into()));
    }
    for (s, script) in d.scripts.iter().enumerate() {
        if !(1..=damage_limits::MAX_STEPS).contains(&script.len()) {
            return Err(bad(format!("damage: script {s} has {} steps, expected 1 to {}", script.len(), damage_limits::MAX_STEPS)));
        }
        for (i, st) in script.iter().enumerate() {
            let k = st.banks.len();
            if k > damage_limits::MAX_EFFECTS || st.dx.len() != k || st.dy.len() != k {
                return Err(bad(format!("damage: script {s} step {i} needs 0 to {} effects with an x and a y offset each", damage_limits::MAX_EFFECTS)));
            }
            if st.banks.iter().any(|&b| b as usize >= d.bank_frames.len()) || st.dx.iter().chain(&st.dy).any(|&o| o >= damage_limits::MAX_OFFSET) {
                return Err(bad(format!("damage: script {s} step {i} names a bank that does not exist or an offset out of range")));
            }
        }
    }
    Ok(d)
}

/// The marker data of the pack (`world/damage.json`) when it has it; `Ok(None)` when it does not (the caller reads
/// the install's `Damage.dat`). In independent mode a missing pack file is an error.
pub fn load_pack_damage(g: &GameDir) -> Result<Option<PackDamage>> {
    if let Some(bytes) = g.pack_file(PACK_DAMAGE)? {
        return parse_pack_damage(&bytes).map(Some).map_err(|e| Error::Invalid(format!("pack damage ({PACK_DAMAGE}): {e}")));
    }
    if g.is_independent() {
        return Err(Error::Invalid(format!("independent mode: DAMAGE_DAT is required from the pack and {PACK_DAMAGE} is missing")));
    }
    Ok(None)
}

/// Part of a damage set (0x7282D0): `k` entries in three parallel arrays plus a byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamagePart {
    pub a: Vec<u32>,
    pub b: Vec<u16>,
    pub c: Vec<u16>,
    pub flag: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageSet {
    pub parts: Vec<DamagePart>,
    pub value: u16,
}

/// Inline sprite (same header fields as a `.spr` entry, then the pixels).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageSprite {
    pub w: i16,
    pub h: i16,
    pub x: i16,
    pub y: i16,
    pub frame_w: i16,
    pub frame_h: i16,
    pub extra: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageDat {
    pub sets: Vec<DamageSet>,
    pub overlays: Vec<Vec<DamageSprite>>,
}

pub fn parse_damage(data: &[u8]) -> Result<DamageDat> {
    let mut c = Cur { d: data, p: 0, what: "Damage.dat" };
    let n = c.u32()? as usize;
    let mut sets = Vec::with_capacity(n);
    for _ in 0..n {
        let m = c.u16()? as usize;
        let mut parts = Vec::with_capacity(m);
        for _ in 0..m {
            let k = c.u8()? as usize;
            parts.push(DamagePart { a: c.u32s(k)?, b: c.u16s(k)?, c: c.u16s(k)?, flag: c.u8()? });
        }
        sets.push(DamageSet { parts, value: c.u16()? });
    }
    let n = c.u8()? as usize;
    let mut overlays = Vec::with_capacity(n);
    for _ in 0..n {
        let q = c.u8()? as usize;
        let mut v = Vec::with_capacity(q);
        for _ in 0..q {
            let (w, h, x, y, frame_w, frame_h) = (c.i16()?, c.i16()?, c.i16()?, c.i16()?, c.i16()?, c.i16()?);
            let extra = c.u32()?;
            let pixels = c.take(w.max(0) as usize * h.max(0) as usize)?.to_vec();
            v.push(DamageSprite { w, h, x, y, frame_w, frame_h, extra, pixels });
        }
        overlays.push(v);
    }
    c.done()?;
    Ok(DamageDat { sets, overlays })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc_json(edit: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let grid = serde_json::json!({"rows": 2, "cols": 3, "cells": [[1, 2], [3, 4, 5]]});
        let mut table = vec![0u32; 14];
        table[13] = 1;
        let mut v = serde_json::json!({
            "provenance": "test rule",
            "table": table,
            "locations": (0..6).map(|i| serde_json::json!({"grids": [grid, grid, grid, grid], "flag": i})).collect::<Vec<_>>(),
            "records": [{"bytes": [0], "a": 1, "b": 808464432u32, "c": 65535, "d": 65535, "e": 255}, {"bytes": [], "a": 2, "b": 4294967295u32, "c": 65535, "d": 65535, "e": 255}],
            "sequences": [[[2, 3], [], [4]]],
            "blocks": [[vec![0u8; 32]], [vec![0u8; 32]], [vec![0u8; 32]]],
            "words": [1, 2, 3, 4],
            "lists": [[1, 2], [3, 4], [5]],
        });
        edit(&mut v);
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn pack_locations_accept_a_valid_file_and_reject_each_fault() {
        let d = parse_pack_locations(&loc_json(&|_| {})).unwrap();
        assert_eq!((d.locations.len(), d.records.len(), d.sequences.len(), d.table[13]), (6, 2, 1, 1));
        assert_eq!(d.locations[0].grids[3].cells, vec![vec![1, 2], vec![3, 4, 5]]);
        assert!(!d.locations[0].whole_building);
        let station = parse_pack_locations(&loc_json(&|v| v["locations"][0]["whole_building"] = true.into())).unwrap();
        assert!(station.locations[0].whole_building);
        assert!(!station.locations[1].whole_building);
        assert_eq!(d.records[0].b.to_le_bytes().map(|b| b as i8), [48; 4]);
        assert_eq!(d.records[1].b.to_le_bytes().map(|b| b as i8), [-1; 4]);
        let err = |edit: &dyn Fn(&mut serde_json::Value)| parse_pack_locations(&loc_json(edit)).unwrap_err().to_string();
        assert!(err(&|v| v["provenance"] = " ".into()).contains("provenance"));
        assert!(err(&|v| v["extra"] = 1.into()).contains("unknown field"));
        assert!(err(&|v| v["locations"] = serde_json::json!([])).contains("0 locations"));
        assert!(err(&|v| v["table"][3] = 9.into()).contains("category table"));
        assert!(err(&|v| v["table"] = serde_json::json!([0, 1])).contains("category table"));
        assert!(err(&|v| v["locations"][2]["grids"][1]["cells"][0] = serde_json::json!([1, 2, 3])).contains("location 2 grid 1 row 0 has 3 cells, expected 2"));
        assert!(err(&|v| v["locations"][2]["grids"][1]["rows"] = 3.into()).contains("location 2 grid 1 is not"));
        assert!(err(&|v| v["locations"][2]["grids"][0]["cols"] = 40.into()).contains("location 2 grid 0 is not"));
        assert!(err(&|v| v["records"][1]["a"] = 6.into()).contains("record 1 ground piece is 6 but there are 6 locations"));
        assert!(err(&|v| v["records"][0]["bytes"] = serde_json::json!([1])).contains("record 0 names a sequence"));
        assert!(err(&|v| v["sequences"][0][0] = serde_json::json!([])).contains("sequence 0 needs"));
        assert!(err(&|v| v["sequences"][0][2] = serde_json::json!([])).contains("sequence 0 needs"));
        assert!(err(&|v| v["sequences"][0][1] = serde_json::json!([6])).contains("sequence 0 piece is 6"));
        assert!(err(&|v| v["blocks"][1] = serde_json::json!([])).contains("rubble list 1 is empty"));
        assert!(err(&|v| v["blocks"][2][0][4] = 9.into()).contains("rubble list 2 piece is 9"));
        assert!(err(&|v| v["words"][2] = 7.into()).contains("special location is 7"));
        assert!(err(&|v| v["lists"][1] = serde_json::json!([3])).contains("list 1 has 1 entries"));
        assert!(err(&|v| v["lists"][2] = serde_json::json!([])).contains("list 2 has 0 entries"));
        assert!(err(&|v| v["lists"][0][1] = 6.into()).contains("list 0 entry is 6"));
    }

    #[test]
    fn pack_locations_and_damage_replace_the_install_files_and_independent_mode_requires_them() {
        let root = std::env::temp_dir().join(format!("opengoc-loc-{}", std::process::id()));
        let pack = root.join("pack");
        std::fs::create_dir_all(pack.join("world")).unwrap();
        let base = GameDir::new(&root).with_pack(&pack, false);
        let strict = base.clone().with_independent(vec![]);
        let e = load_locations(&strict).unwrap_err().to_string();
        assert!(e.contains("independent mode") && e.contains("LOCATIONS") && e.contains(PACK_LOCATIONS), "{e}");
        let e = load_pack_damage(&strict).unwrap_err().to_string();
        assert!(e.contains("independent mode") && e.contains("DAMAGE_DAT") && e.contains(PACK_DAMAGE), "{e}");
        assert!(load_locations(&base).is_err()); // no install file either
        assert!(load_pack_damage(&base).unwrap().is_none()); // the caller reads the install's
        std::fs::write(pack.join(PACK_LOCATIONS), loc_json(&|_| {})).unwrap();
        std::fs::write(pack.join(PACK_DAMAGE), damage_json(&|_| {})).unwrap();
        for g in [&base, &strict] {
            assert_eq!(load_locations(g).unwrap().locations.len(), 6);
            assert_eq!(load_pack_damage(g).unwrap().unwrap().scripts.len(), 2);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    fn damage_json(edit: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let step = |k: usize, refresh: bool| serde_json::json!({"banks": vec![0; k], "dx": vec![8; k], "dy": vec![64; k], "refresh": refresh});
        let mut v = serde_json::json!({"provenance": "test rule", "scripts": [[step(1, false), step(2, true)], [step(0, false)]], "bank_frames": [16, 4]});
        edit(&mut v);
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn pack_damage_accepts_a_valid_file_and_rejects_each_fault() {
        let d = parse_pack_damage(&damage_json(&|_| {})).unwrap();
        assert_eq!((d.scripts[0].len(), d.scripts[0][1].banks.len(), d.scripts[0][1].refresh, d.bank_frames.clone()), (2, 2, true, vec![16, 4]));
        let err = |edit: &dyn Fn(&mut serde_json::Value)| parse_pack_damage(&damage_json(edit)).unwrap_err().to_string();
        assert!(err(&|v| v["provenance"] = "".into()).contains("provenance"));
        assert!(err(&|v| v["extra"] = 1.into()).contains("unknown field"));
        assert!(err(&|v| { v["scripts"].as_array_mut().unwrap().pop(); }).contains("1 scripts, expected 2"));
        assert!(err(&|v| v["scripts"][1] = serde_json::json!([])).contains("script 1 has 0 steps"));
        assert!(err(&|v| v["bank_frames"] = serde_json::json!([])).contains("bank_frames"));
        assert!(err(&|v| v["bank_frames"][1] = 0.into()).contains("bank_frames"));
        assert!(err(&|v| v["scripts"][0][0]["banks"][0] = 2.into()).contains("script 0 step 0 names a bank that does not exist"));
        assert!(err(&|v| v["scripts"][0][0]["dx"][0] = 256.into()).contains("offset out of range"));
        assert!(err(&|v| v["scripts"][0][0]["dy"] = serde_json::json!([])).contains("script 0 step 0 needs"));
        assert!(err(&|v| v["scripts"][0][0]["banks"] = serde_json::json!(vec![0; damage_limits::MAX_EFFECTS + 1])).contains("script 0 step 0 needs"));
    }

    #[test]
    fn game_files_parse_exactly() {
        let Some(g) = crate::test_game_dir() else { return };
        let l = parse_locations(&g.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        assert_eq!(l.table.len(), 14);
        assert!(l.locations.iter().all(|x| x.grids.iter().all(|gr| gr.cells.len() == gr.rows as usize)));
        let d = parse_damage(&g.read("Graphics/Damage.dat").unwrap()).unwrap();
        assert_eq!(d.sets.len(), 2);
    }
}
