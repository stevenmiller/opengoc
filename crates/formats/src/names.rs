// SPDX-License-Identifier: GPL-3.0-or-later
//! `Data/Names/Names.dat` (loader 0x58DB50): packed (Huffman + RLE, like saves but without the chunk container).
//!
//! ```text
//! u32 groups                      15
//! groups x { list; list; list }   0x58D7F0: three lists per group
//! list                            the nicknames (216 in the shipped file)
//! list = u32 count; count x char[32] (NUL-padded)
//! ```
//! Groups are name pools: male first names, female first names, surnames. The game has no labels for them (no
//! ethnicity strings in the exe; `Hoods.txt` and the code use only the index), so the mapping is read off the
//! shipped data (run 50 h): 0 English (Abel, Abart …), 1 Polish / East European (Antoni, Adaszak), 2 Chinese
//! (Chan, Chang), 3 Jewish / German-Jewish (Applebaum), 4 Italian (Albano, Altobello), 5 Irish (Aidan, Brady),
//! 6 Italian / Spanish (Carmelita, Cannizaro), 7 German (Albrecht, Bachle), 8–13 general American (two first-name
//! halves A–H / H–Z × three surname thirds A–G / G–R / R–Z), 14 two names only (Ian Livingstone, Charles
//! Cornwall). List 0 holds the
//! first names of sex bit 0 (men), list 1 those of sex bit 1 (women), list 2 the surnames (`Name_get` 0x58DEC0).

use crate::{Error, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameGroup {
    pub lists: [Vec<String>; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub groups: Vec<NameGroup>,
    pub nicknames: Vec<String>,
}

fn list(r: &Reader, pos: &mut usize) -> Result<Vec<String>> {
    let n = r.u32(*pos)? as usize;
    *pos += 4;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let raw = r.bytes(*pos, 32)?;
        *pos += 32;
        let end = raw.iter().position(|&b| b == 0).unwrap_or(32);
        v.push(raw[..end].iter().map(|&b| b as char).collect());
    }
    Ok(v)
}

/// Parses the unpacked contents (see [`crate::pack::unpack`]).
pub fn parse(data: &[u8]) -> Result<Names> {
    let r = Reader::new(data, "Names.dat");
    let groups_n = r.u32(0)? as usize;
    let mut pos = 4;
    let mut groups = Vec::with_capacity(groups_n);
    for _ in 0..groups_n {
        groups.push(NameGroup { lists: [list(&r, &mut pos)?, list(&r, &mut pos)?, list(&r, &mut pos)?] });
    }
    let nicknames = list(&r, &mut pos)?;
    if pos != data.len() {
        return Err(Error::Invalid(format!("Names.dat: {} bytes left over", data.len() - pos)));
    }
    Ok(Names { groups, nicknames })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_names() {
        let Some(g) = crate::test_game_dir() else { return };
        let n = parse(&crate::pack::unpack(&g.read("Data/Names/Names.dat").unwrap()).unwrap()).unwrap();
        assert_eq!(n.groups.len(), 15);
        assert_eq!(n.groups[0].lists[0][0], "Abel");
        assert_eq!(n.nicknames.len(), 216);
        assert_eq!(n.nicknames[0], "Aces");
    }
}
