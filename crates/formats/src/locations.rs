// SPDX-License-Identifier: GPL-3.0-or-later
//! `Graphics/Map Graphics/locations.dat` (street-view building layouts) and `Graphics/Damage.dat`
//! (docs/formats/locations.md). Loaders 0x727660 and 0x727450, mapped by emulating them (tools/EmuCall.java).

use crate::{Error, Result};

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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub grids: [Grid; 4],
    pub flag: u8,
}

/// Record read by 0x726890.
#[derive(Debug, Clone, PartialEq, Eq)]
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
        locations.push(Location { grids, flag: c.u8()? });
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
