// SPDX-License-Identifier: GPL-3.0-or-later
//! `Help/Help.idx` + `Help.dat`, `Help/Tooltips.idx` + `Tooltips.dat` (docs/formats/help.md).
//! Loader 0x589EA0 (index), text fetch 0x589F90.

use crate::{Reader, Result};

/// Index entry: where the text for one help id lives in the `.dat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub offset: u16,
    pub len: u16,
}

/// Parses the `.idx`: u16 count, then `count + 1` entries (ids 0..=count).
pub fn parse_index(data: &[u8]) -> Result<Vec<Entry>> {
    let r = Reader::new(data, "help idx");
    let count = u16::from_le_bytes(r.bytes(0, 2)?.try_into().unwrap()) as usize;
    (0..=count)
        .map(|i| {
            let b = r.bytes(2 + 4 * i, 4)?;
            Ok(Entry { offset: u16::from_le_bytes([b[0], b[1]]), len: u16::from_le_bytes([b[2], b[3]]) })
        })
        .collect()
}

/// The text for one id as the game shows it (`~` replaced by a line break), or `None` when the id has no text
/// (the game then shows "Sorry, No help available on this ...").
pub fn text(index: &[Entry], dat: &[u8], id: usize) -> Option<String> {
    let e = index.get(id)?;
    if e.len == 0 {
        return None;
    }
    let raw = dat.get(e.offset as usize..e.offset as usize + e.len as usize)?;
    Some(raw.iter().map(|&b| if b == b'~' { '\n' } else { b as char }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_help() {
        let Some(g) = crate::test_game_dir() else { return };
        let idx = parse_index(&g.read("Help/help.idx").unwrap()).unwrap();
        assert_eq!(idx.len(), 548);
        let dat = g.read("Help/help.dat").unwrap();
        assert!(text(&idx, &dat, 1).unwrap().starts_with("PAUSE.\nPauses the game."));
        assert_eq!(text(&idx, &dat, 0), None);
        let tidx = parse_index(&g.read("Help/tooltips.idx").unwrap()).unwrap();
        let tdat = g.read("Help/tooltips.dat").unwrap();
        assert_eq!(text(&tidx, &tdat, 2).unwrap(), "Help");
    }
}
