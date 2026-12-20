// SPDX-License-Identifier: GPL-3.0-or-later
//! Saved games, scenarios and tutorials (docs/formats/save.md): packed file → 25 chunks → one typed parser per
//! chunk. Every chunk parser must consume its chunk exactly; layouts come from running the game's own loader
//! (`0x657D90`) in the emulator (`tools/ghidra_scripts/EmuLoad.java`, `tools/savemap.py`, `tools/objchunk.py`).

pub mod city;
pub mod economy;
pub mod game;
pub mod header;
pub mod misc;
pub mod names_used;
pub mod report;
pub mod objects;
pub mod refs;
pub mod write;
pub mod write_chunks;

use crate::chunks::Chunk;
use crate::{Error, Result};

/// A parsed save. Chunks without a typed parser yet stay as raw bytes in `raw`.
///
/// `PartialEq` compares the whole model (every typed chunk, the raw chunk list and the parsed references), which the
/// read -> write -> read property test uses (`crates/formats/tests/chunk_round_trip.rs`).
#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    pub raw: Vec<Chunk>,
    /// Chunk 4.
    pub names_used: names_used::NamesUsed,
    /// Chunks 0, 1, 2, 3, 11, 13, 16, 18, 19, 20, 21, 23, 24, 25 (game object, city map, …).
    pub game: game::GameState,
    /// Chunks 5, 6, 7, 8, 9, 10, 14, 15, 22 (people, gangs, vehicles, map objects).
    pub objects: objects::chunks::Objects,
    /// Chunk 12: the references between the objects (its layout follows `game` and `objects`).
    pub refs: refs::Refs,
}

impl Save {
    /// Whether this save is written in the Fan V2 layout: its city is [large](is_large_city) or it has a gang count
    /// other than the original's four (run 82 y).
    pub fn is_wide(&self) -> bool {
        is_large_city(self.game.city.blocks_w, self.game.city.blocks_h) || self.gang_count() != objects::ORIGINAL_GANGS
    }

    /// The gang slots (chunks 6..9 and the Fan [`objects::chunks::GANG_CHUNK_MORE`] chunks; a Fan V2 file of 2..3
    /// gangs has no gang 2 / gang 3, run 82 ab).
    pub fn gang_count(&self) -> usize {
        let o = &self.objects;
        2 + usize::from(o.chunk8.is_some()) + usize::from(o.chunk9.gang3.is_some()) + o.more_gangs.len()
    }

    pub fn chunk(&self, id: u8) -> Result<&[u8]> {
        self.raw
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.data.as_slice())
            .ok_or_else(|| Error::Invalid(format!("save: chunk {id} missing")))
    }
}

/// Independent scenario seeds are uncompressed chunk containers, not packed saves.
pub fn parse_template(file: &[u8]) -> Result<Save> {
    let raw = crate::chunks::parse(file)?;
    if raw.len() != 25 || !(0..26).filter(|&id| id != 17).all(|id| raw.iter().any(|c| c.id == id)) {
        return Err(Error::Invalid("scenario template needs chunks 0–16 and 18–25".into()));
    }
    let s = with_gangs(objects::ORIGINAL_GANGS, || with_wide(false, || parse_chunks(raw)))?;
    if s.game.layout != header::Layout::Scenario || (s.game.city.blocks_w, s.game.city.blocks_h) != (40, 32) {
        return Err(Error::Invalid("expected a 40 by 32 scenario template".into()));
    }
    Ok(s)
}

/// Parses a save/scenario/tutorial file as stored on disk.
pub fn parse(file: &[u8]) -> Result<Save> {
    parse_fan(file).map(|(s, _)| s)
}

/// [`parse`] and the file's Fan edition block (`chunks::fan_block`; `None` in every original file). The layout comes
/// from the file: a Fan block with a [`FanFormat`] record of version 2 is the Fan V2 layout (a large city, chunk 2
/// stored as [`CHUNK2_V2`], chunk 0 as [`CHUNK0_V2`] or, in files of builds before run 82 v, as 0), anything else
/// the original layouts.
pub fn parse_fan(file: &[u8]) -> Result<(Save, Option<Vec<u8>>)> {
    let (mut raw, fan) = crate::chunks::load_packed_fan(file)?;
    let format = fan.as_deref().and_then(FanFormat::find);
    let wide = match format {
        None => false,
        Some(f) if f.version == FanFormat::V2 && f.flags == 0 && (objects::MIN_GANGS..=objects::MAX_GANGS).contains(&usize::from(f.gangs)) => true,
        Some(f) => return Err(Error::Invalid(format!("save: Fan format version {} gangs {} flags {:#x} is not known (this build reads version 2, 2..8 gangs, flags 0): saved by a newer Fan Edition", f.version, f.gangs, f.flags))),
    };
    let gangs = format.map_or(objects::ORIGINAL_GANGS, |f| usize::from(f.gangs));
    if wide {
        if raw.iter().any(|c| c.id == CHUNK0_V2) && raw.iter().any(|c| c.id == 0) {
            return Err(Error::Invalid("save: Fan V2 file has chunk 0 under both ids 0 and 0x80".into()));
        }
        for c in &mut raw {
            c.id = v2_id_to_original(c.id);
        }
    }
    let save = with_gangs(gangs, || with_wide(wide, || parse_chunks(raw)))?;
    if save.gang_count() != gangs {
        return Err(Error::Invalid(format!("save: Fan format record says {gangs} gangs, the file holds {}", save.gang_count())));
    }
    if let Some(f) = format {
        if (f.blocks_w, f.blocks_h) != (save.game.city.blocks_w, save.game.city.blocks_h) {
            return Err(Error::Invalid(format!("save: Fan format record says {} x {} blocks, chunk 2 {} x {}", f.blocks_w, f.blocks_h, save.game.city.blocks_w, save.game.city.blocks_h)));
        }
    }
    Ok((save, fan))
}

/// The Fan [`FanFormat`] record of a save file's Fan block, without parsing the chunks (the Legacy edition's refusal
/// of a Fan V2 save, the load menu's note). `None` for every original-layout file.
pub fn fan_format(file: &[u8]) -> Result<Option<FanFormat>> {
    let (_, fan) = crate::chunks::load_packed_fan(file)?;
    Ok(fan.as_deref().and_then(FanFormat::find))
}

// ---- Fan V2 layout (run 82 b, Fan large city step 4, docs/fan_large_city_step4.md) ----

/// The container id chunk 2 (the city) has in a Fan V2 file: the original's chunk select (0x5F1020) finds no chunk 2
/// there, so the original exe cannot read a large city's wide fields as bytes.
pub const CHUNK2_V2: u8 = 0x82;

/// The container id chunk 0 has in a Fan V2 file (run 82 v, docs/fan_large_city_step4.md "The original exe and a V2
/// save"): the original's loader (`Game_load_saved` 0x657D90) then fails its checked `select(0)` right after chunks
/// 0x18 / 0x19, before the tile array exists, and shows "The save game file is corrupt..." (in-game Load) or stays in
/// the menu, instead of crashing in the teardown. V2 files of earlier builds keep chunk 0 under 0; the reader takes
/// both.
pub const CHUNK0_V2: u8 = 0x80;

/// The id a chunk of the original layouts is stored under in a Fan V2 file (0 -> [`CHUNK0_V2`], 2 -> [`CHUNK2_V2`]).
pub const fn v2_id_from_original(id: u8) -> u8 {
    match id {
        0 => CHUNK0_V2,
        2 => CHUNK2_V2,
        id => id,
    }
}

/// [`v2_id_from_original`] backwards (any other id unchanged, so an old V2 file's chunk 0 under 0 stays 0).
pub const fn v2_id_to_original(id: u8) -> u8 {
    match id {
        CHUNK0_V2 => 0,
        CHUNK2_V2 => 2,
        id => id,
    }
}

/// A tile coordinate's "none" in memory (the original's byte 0xFF, read by [`pos_from_byte`]): vehicle tile slots.
pub const POS_NONE: u16 = 0xFFFF;

/// A saved byte of a coordinate whose 0xFF means "none" ([`POS_NONE`] in memory; the narrow writer's `as u8` gives
/// 0xFF back).
pub const fn pos_from_byte(b: u8) -> u16 {
    if b == 0xFF {
        POS_NONE
    } else {
        b as u16
    }
}

/// Whether a city of this size is saved in the Fan V2 layout: wider or taller than the original's 40 x 32 blocks (a
/// Fan large city; `sim::map_size::MapSize::is_large`). Every other city keeps the original layouts byte for byte.
pub const fn is_large_city(blocks_w: u32, blocks_h: u32) -> bool {
    blocks_w > 40 || blocks_h > 32
}

/// The Fan block's format record (tag [`FanFormat::TAG`], `{u16 version, u32 blocks_w, u32 blocks_h, u8 gangs,
/// u32 flags}`, 15 bytes), written first in the block of a Fan V2 file only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FanFormat {
    pub version: u16,
    pub blocks_w: u32,
    pub blocks_h: u32,
    /// The number of gang slots (docs/fan_eight_gangs.md "Save needs for the V2 layout"): 4 in every file today (the
    /// field is reserved for the Fan up-to-8-gangs work; a reader refuses any other value until that exists).
    pub gangs: u8,
    /// Reserved (0): a reader that does not know a set bit refuses the file.
    pub flags: u32,
}

impl FanFormat {
    /// The Fan block record tag for the layout-format record.
    pub const TAG: u8 = 0x30;
    /// The wide layout of a large city.
    pub const V2: u16 = 2;
    /// The data size this build writes (a later version may append fields; [`FanFormat::find`] reads the first 15).
    pub const LEN: u32 = 15;

    /// The record of a city of `blocks_w x blocks_h` blocks (`{u8 tag, u32 len, data}`), 4 gangs.
    pub fn record(blocks_w: u32, blocks_h: u32) -> Vec<u8> {
        Self::record_gangs(blocks_w, blocks_h, objects::ORIGINAL_GANGS)
    }

    /// [`FanFormat::record`] of a game of `gangs` gang slots (run 82 y).
    pub fn record_gangs(blocks_w: u32, blocks_h: u32, gangs: usize) -> Vec<u8> {
        let mut d = vec![Self::TAG];
        d.extend_from_slice(&Self::LEN.to_le_bytes());
        d.extend_from_slice(&Self::V2.to_le_bytes());
        d.extend_from_slice(&blocks_w.to_le_bytes());
        d.extend_from_slice(&blocks_h.to_le_bytes());
        d.push(gangs as u8);
        d.extend_from_slice(&0u32.to_le_bytes());
        d
    }

    /// The format record among a Fan block's records, if any.
    pub fn find(block: &[u8]) -> Option<FanFormat> {
        let mut p = 0usize;
        while p + 5 <= block.len() {
            let tag = block[p];
            let n = u32::from_le_bytes(block[p + 1..p + 5].try_into().unwrap()) as usize;
            let d = block.get(p + 5..p + 5 + n)?;
            if tag == Self::TAG && n >= Self::LEN as usize {
                let u32at = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap());
                return Some(FanFormat { version: u16::from_le_bytes([d[0], d[1]]), blocks_w: u32at(2), blocks_h: u32at(6), gangs: d[10], flags: u32at(11) });
            }
            p += 5 + n;
        }
        None
    }

    /// Whether this record names the Fan V2 layout (a file the Legacy edition and the original exe cannot load).
    pub fn is_wide(&self) -> bool {
        self.version >= Self::V2
    }
}

thread_local! {
    static WIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static GANG_WIDTH: std::cell::Cell<usize> = const { std::cell::Cell::new(objects::ORIGINAL_GANGS) };
    static GANG_SLOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(objects::ORIGINAL_GANGS) };
}

/// The gang slots of the file being read (set by [`with_gangs`]; 4 in every original file): a Fan V2 file of 2..3
/// gangs has no chunk 8 (two gangs) and no gang 3 in chunk 9 (run 82 ab).
pub fn gang_slots() -> usize {
    GANG_SLOTS.with(|w| w.get())
}

/// The per-gang entries each saved per-gang array holds (run 82 y, docs/fan_eight_gangs.md "Save"): the original's
/// 4 in every file of up to four gangs (V1 and V2 alike), [`objects::MAX_GANGS`] in a Fan V2 file of more gangs.
pub fn gang_width() -> usize {
    GANG_WIDTH.with(|w| w.get())
}

/// The saved per-gang width of a game of `gangs` gang slots ([`gang_width`]).
pub const fn gang_width_of(gangs: usize) -> usize {
    if gangs <= objects::ORIGINAL_GANGS {
        objects::ORIGINAL_GANGS
    } else {
        objects::MAX_GANGS
    }
}

/// Runs `f` with the per-gang arrays [`gang_width_of`]`(gangs)` wide (restored afterwards).
pub fn with_gangs<T>(gangs: usize, f: impl FnOnce() -> T) -> T {
    let old = GANG_WIDTH.with(|c| c.replace(gang_width_of(gangs)));
    let old_slots = GANG_SLOTS.with(|c| c.replace(gangs));
    let r = f();
    GANG_WIDTH.with(|c| c.set(old));
    GANG_SLOTS.with(|c| c.set(old_slots));
    r
}

/// Whether the chunk readers / writers run in the Fan V2 layout (set by [`with_wide`] around a whole file).
pub(crate) fn wide() -> bool {
    WIDE.with(|w| w.get())
}

/// Runs `f` with the chunk readers and writers in the Fan V2 layout (`true`) or the original layouts (restored
/// afterwards).
pub fn with_wide<T>(wide: bool, f: impl FnOnce() -> T) -> T {
    let old = WIDE.with(|c| c.replace(wide));
    let r = f();
    WIDE.with(|c| c.set(old));
    r
}

fn parse_chunks(raw: Vec<Chunk>) -> Result<Save> {
    let find = |id: u8| raw.iter().find(|c| c.id == id).map(|c| c.data.as_slice()).ok_or_else(|| Error::Invalid(format!("save: chunk {id} missing")));
    let names_used = names_used::parse(find(4)?)?;
    let mut game = game::GameState::parse(find)?;
    let objects = objects::chunks::Objects::parse(find, game.layout)?;
    let (refs, marker_people) = refs::parse_with_markers(find(12)?, &game, &objects)?;
    game.chunk20.people = marker_people;
    Ok(Save { names_used, game, objects, refs, raw })
}

/// Fails unless the cursor reached the end of the chunk (every parser ends with this).
pub(crate) fn finish(c: &crate::cur::Cur, chunk: u8) -> Result<()> {
    if c.p == c.d.len() {
        Ok(())
    } else {
        Err(Error::Invalid(format!("save chunk {chunk}: parsed {} of {} bytes", c.p, c.d.len())))
    }
}

#[cfg(test)]
mod tests {
    /// All shipped state files (4 saves, 10 + 10 scenarios, 4 tutorials) parse with every typed chunk parser.
    #[test]
    fn every_state_file_parses() {
        let Some(g) = crate::test_game_dir() else { return };
        let mut n = 0;
        for dir in ["Saved Games", "Scenarios", "Multiplayer Scenarios", "Tutorials"] {
            let Ok(rd) = std::fs::read_dir(g.path(dir)) else { continue };
            for e in rd {
                let p = e.unwrap().path();
                let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
                if !p.is_file() || (dir == "Tutorials" && !name.ends_with(".dat")) {
                    continue;
                }
                super::parse(&std::fs::read(&p).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                n += 1;
            }
        }
        if n != 28 {
            eprintln!("skipped: the install has {n} state files, the test is measured on 28");
        }
    }
}
