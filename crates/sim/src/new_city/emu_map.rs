// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads the map dump of the emulated `Game_new_city` (`tools/ghidra_scripts/EmuNewCity2.java`, `<prefix>.<addr>.map`)
//! into a [`Map`]: the oracle the new-city steps after `Economy_new` are checked on while the Rust tile layer
//! ([`super::StreetTiles`]) does not yet record every tile's class, building type and flags (run 10).
//!
//! Lines: `size W H`, `rail_col` (on the `river_row` line), `river <hex value>/<step> …`, per block
//! `B x y type f68 f69 f6a f6e f6f f70 f71` then its 25 tiles (`ty` outer, `tx` inner)
//! `T tx ty vt kind b6 b8 t18 t1a b28 b29 b2c x38 x3c x40 x56 x58 x30 <raw 0x60 bytes hex>` or `T tx ty null`;
//! EmuNewCity3 appends `a=x,y` to linked part tiles (vtable 0x781260: the anchor tile, [`Tile::anchor`]).
//! The quarter table (game `+0x1220`) is not in the dump: `quarters` stays empty here. A new game has the table of
//! `Game_ctor` 0x650EE0 (`Game_new_city` does not write it), equal to every shipped file's (test
//! `new_city_vehicles::quarter_table_is_game_ctors`); steps that read pavement quarters need it.

use crate::map::{kind, Band, Block, Map, Tile};

/// Parses an EmuNewCity2 map dump (EmuNewCity's older dumps lack the `x38 …` columns: those fields stay 0).
pub fn parse(text: &str) -> Option<Map> {
    let mut lines = text.lines();
    let mut bw = 0;
    let mut bh = 0;
    let mut g_2dc = 0;
    let mut bands = Vec::new();
    let mut blocks = Vec::new();
    let mut tiles = Vec::new();
    let mut moved_xy = std::collections::BTreeMap::new();
    let mut cur: Option<(i32, i32)> = None;
    let hx = |s: &str| u32::from_str_radix(s, 16).ok();
    while let Some(l) = lines.next() {
        let p: Vec<&str> = l.split_whitespace().collect();
        match p.first().copied() {
            Some("size") => {
                bw = p[1].parse().ok()?;
                bh = p[2].parse().ok()?;
                blocks = vec![Block::default(); (bw * bh) as usize];
                tiles = vec![Tile::default(); (bw * bh * 25) as usize];
            }
            Some("river_row") => {
                g_2dc = p.get(3)?.parse().ok()?;
            }
            Some("river") => {
                for c in &p[1..] {
                    let (v, s) = c.split_once('/')?;
                    bands.push(Band { value: hx(v)?, step: s.parse::<i32>().ok()? as i8 });
                }
            }
            Some("B") => {
                let (x, y): (i32, i32) = (p[1].parse().ok()?, p[2].parse().ok()?);
                cur = Some((x, y));
                if p[3] != "null" {
                    blocks[(y * bw + x) as usize] = Block { kind: hx(p[3])?, density: p[4].parse().ok()? };
                }
            }
            Some("T") => {
                let (bx, by) = cur?;
                let (tx, ty): (i32, i32) = (p[1].parse().ok()?, p[2].parse().ok()?);
                if p[3] == "null" {
                    continue;
                }
                let n = |i: usize| -> Option<u32> { p.get(i)?.parse().ok() };
                let mut t = Tile {
                    kind: n(4)? as u8,
                    b6: n(5)? as u8,
                    b8: n(6)? as u8,
                    building_type: n(7)? as u16,
                    flags28: n(9)? as u8,
                    street_kind: n(10)? as u8,
                    ..Tile::default()
                };
                let (x, y) = (bx * 5 + tx, by * 5 + ty);
                // +4 / +5: the tile's own position bytes (the map position unless the dump says otherwise)
                let mut own = (x as u16, y as u16);
                if t.kind == kind::STREET {
                    t.flags2c = hx(p[11])?;
                    t.bits30 = p.get(17).and_then(|s| hx(s)).unwrap_or(0);
                } else {
                    t.street_kind = 0;
                    if p.len() > 16 {
                        t.bits38 = hx(p[12])?;
                        t.b3c = n(13)? as u8;
                        t.bits40 = hx(p[14])?;
                        if t.kind == kind::CENTRE || t.kind == 4 {
                            t.main = (p[15].parse().ok()?, p[16].parse().ok()?);
                        }
                    }
                    // building tiles' +0x28 is the packed byte bits_28
                }
                // EmuNewCity3: a linked part tile ends with "a=x,y" (its anchor tile).
                if let Some(a) = p.last().and_then(|s| s.strip_prefix("a=")) {
                    if let Some((ax, ay)) = a.split_once(',') {
                        t.anchor = Some((ax.parse().ok()?, ay.parse().ok()?));
                    }
                }
                if let Some(raw) = p.get(18) {
                    // +4 / +5: the tile's own position bytes
                    if raw.len() >= 12 {
                        own = (u16::from(u8::from_str_radix(&raw[8..10], 16).ok()?), u16::from(u8::from_str_radix(&raw[10..12], 16).ok()?));
                    }
                    // +0x44: kind-8 sub-type byte / kind-7 charity type (Tile_anchor 0x5C4610).
                    if (t.kind == 7 || t.kind == 8) && raw.len() >= 0x45 * 2 {
                        t.sub44 = u8::from_str_radix(&raw[0x88..0x8A], 16).ok()?;
                    }
                }
                if own != (x as u16, y as u16) {
                    moved_xy.insert((y * bw * 5 + x) as u32, own);
                }
                tiles[(y * bw * 5 + x) as usize] = t;
            }
            _ => {}
        }
    }
    if bw == 0 {
        return None;
    }
    Some(Map { blocks_w: bw, blocks_h: bh, blocks, tiles, quarters: Vec::new(), bands, g_2dc, doors: Vec::new(), sync: Default::default(), kinds: Default::default(), moved_xy })
}
