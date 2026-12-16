// SPDX-License-Identifier: GPL-3.0-or-later
//! Chunk container inside unpacked saves/scenarios/tutorials (docs/formats/save.md).
//! Reader in the exe: 0x5F1450 (container vtable 0x7804F8, slot 0x3C).

use crate::{Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Chunk id; the game selects a chunk by id before reading from it (0x5F1020).
    pub id: u8,
    /// u32 stored after the id; 0 in saves/scenarios, 1 in tutorials. Never read by the game:
    /// `Container_parse_chunks` 0x5F1450 stores it in the chunk node `+0x14` and the writer 0x5F1370 writes it back;
    /// `Container_create_chunk` 0x5F1050 sets 0, and `Game_save` 0x65D320 creates every chunk anew, so the game
    /// writes 0 (the tutorials' 1 comes from the tool that made them; `World::game_save` writes 0 too).
    pub flags: u32,
    pub data: Vec<u8>,
}

/// The chunks in file order (saves list them 25, 24 … 0, then 18).
pub fn parse(data: &[u8]) -> Result<Vec<Chunk>> {
    let r = Reader::new(data, "chunk container");
    let count = r.u32(0)? as usize;
    let mut pos = 4;
    // a chunk takes at least 9 bytes: a damaged count must end in an error below, not in a huge allocation
    let mut out = Vec::with_capacity(count.min(data.len() / 9));
    for _ in 0..count {
        let id = r.bytes(pos, 1)?[0];
        let flags = r.u32(pos + 1)?;
        let size = r.u32(pos + 5)? as usize;
        out.push(Chunk { id, flags, data: r.bytes(pos + 9, size)?.to_vec() });
        pos += 9 + size;
    }
    // Bytes after the last chunk are junk from the Huffman padding; the game ignores them.
    Ok(out)
}

/// Unpacks a save/scenario/tutorial file and splits it into chunks.
pub fn load_packed(file: &[u8]) -> Result<Vec<Chunk>> {
    parse(&crate::pack::unpack(file)?)
}

/// Optional extension data: a block after the last chunk of the unpacked container, `FAN_MAGIC`, `u32 len`,
/// `len` bytes. The original's loader (`Container_load_file` 0x42C8F0: Huffman and RLE into
/// growing buffers, then the chunk reader 0x5F1450 reads `count` chunks) and the port's [`parse`] never look past the
/// last chunk (the Huffman padding junk already sits there), so a Legacy load ignores it. Written only when there is
/// Fan data, so a game without any writes the same file as before.
pub const FAN_MAGIC: [u8; 8] = *b"GXFAN\x001\x00";

/// The end of the chunks of an unpacked container (where the junk / a Fan block starts).
fn chunks_end(data: &[u8]) -> Option<usize> {
    let r = Reader::new(data, "chunk container");
    let count = r.u32(0).ok()? as usize;
    let mut pos = 4usize;
    for _ in 0..count {
        let size = r.u32(pos + 5).ok()? as usize;
        pos = pos.checked_add(9 + size)?;
    }
    (pos <= data.len()).then_some(pos)
}

/// The Fan block of an unpacked container ([`FAN_MAGIC`]), if any.
pub fn fan_block(data: &[u8]) -> Option<Vec<u8>> {
    let p = chunks_end(data)?;
    let rest = &data[p..];
    if rest.len() < 12 || rest[..8] != FAN_MAGIC {
        return None;
    }
    let n = u32::from_le_bytes(rest[8..12].try_into().unwrap()) as usize;
    rest.get(12..12 + n).map(<[u8]>::to_vec)
}

/// [`load_packed`] and the file's Fan block.
pub fn load_packed_fan(file: &[u8]) -> Result<(Vec<Chunk>, Option<Vec<u8>>)> {
    let d = crate::pack::unpack(file)?;
    Ok((parse(&d)?, fan_block(&d)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A packed file read as a container (a count of billions) is an error, not a 40 GB allocation (the
    /// `newgame_fields` tool tries both forms).
    #[test]
    fn a_damaged_count_is_an_error() {
        let mut d = u32::MAX.to_le_bytes().to_vec();
        d.extend_from_slice(&[0x5A; 12]);
        assert!(parse(&d).is_err());
    }

    #[test]
    fn two_chunks() {
        let d = [2, 0, 0, 0, 7, 0, 0, 0, 0, 1, 0, 0, 0, 0xAA, 3, 1, 0, 0, 0, 0, 0, 0, 0];
        let c = parse(&d).unwrap();
        assert_eq!(c, vec![Chunk { id: 7, flags: 0, data: vec![0xAA] }, Chunk { id: 3, flags: 1, data: vec![] }]);
    }

    #[test]
    fn every_state_file_splits_exactly() {
        let Some(g) = crate::test_game_dir() else { return };
        let mut n = 0;
        for dir in ["Saved Games", "Scenarios", "Multiplayer Scenarios", "Tutorials"] {
            let Ok(rd) = std::fs::read_dir(g.path(dir)) else { continue };
            for e in rd {
                let p = e.unwrap().path();
                let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
                if dir == "Tutorials" && !name.ends_with(".dat") {
                    continue;
                }
                if p.is_file() {
                    let c = load_packed(&std::fs::read(&p).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                    assert_eq!(c.len(), 25, "{}", p.display());
                    n += 1;
                }
            }
        }
        if n != 4 + 10 + 10 + 4 {
            eprintln!("skipped: the install has {n} state files, the test is measured on 28 (4 saves + 10 scenarios + 10 multiplayer + 4 tutorials)");
        }
    }
}
