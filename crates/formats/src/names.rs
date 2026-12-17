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

use crate::{Error, GameDir, Reader, Result};
use serde::Deserialize;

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

/// Pack file of the name pools (stage 5 step 3, docs/status/stage5-step3.md).
pub const PACK_FILE: &str = "world/names.json";
/// Name groups a pack supplies: exactly 15 (chunk 4 of a save holds 15 and `Hoods` ethnic groups run 0 to 14).
pub const PACK_GROUPS: usize = 15;
/// Entries per list: 1 to 256 (every index is a byte).
pub const PACK_MAX_LIST: usize = 256;
/// Characters per name: 1 to 31 (the game's field is 32 bytes with a terminator).
pub const PACK_MAX_NAME: usize = 31;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackGroup {
    male: Vec<String>,
    female: Vec<String>,
    surnames: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackNames {
    /// Where the words come from (an authored rule or a licensed list): required, not empty.
    provenance: String,
    groups: Vec<PackGroup>,
    nicknames: Vec<String>,
}

fn check_list(what: &str, list: &[String]) -> Result<()> {
    if !(1..=PACK_MAX_LIST).contains(&list.len()) {
        return Err(Error::Invalid(format!("names: {what} has {} entries, expected 1 to {PACK_MAX_LIST}", list.len())));
    }
    let mut seen = std::collections::BTreeSet::new();
    for (i, n) in list.iter().enumerate() {
        let ok = (1..=PACK_MAX_NAME).contains(&n.len())
            && n.starts_with(|c: char| c.is_ascii_alphabetic())
            && n.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '\'' | '-'))
            && !n.ends_with(' ');
        if !ok {
            return Err(Error::Invalid(format!(
                "names: {what} entry {i} is not a name (1 to {PACK_MAX_NAME} ASCII letters, spaces, apostrophes or hyphens, starting with a letter, not ending in a space)"
            )));
        }
        if !seen.insert(n.to_ascii_lowercase()) {
            return Err(Error::Invalid(format!("names: {what} entry {i} repeats an earlier entry")));
        }
    }
    Ok(())
}

/// Strict parse of the pack's `world/names.json`: the provenance string, exactly [`PACK_GROUPS`] groups of
/// `male`, `female` and `surnames` lists and a `nicknames` list, every list 1 to [`PACK_MAX_LIST`] distinct names
/// (ASCII letters, space, apostrophe, hyphen), unknown fields refused. Errors name the group and list.
pub fn parse_pack(data: &[u8]) -> Result<Names> {
    let p: PackNames = serde_json::from_slice(data).map_err(|e| Error::Invalid(format!("names: {e}")))?;
    if p.provenance.trim().is_empty() {
        return Err(Error::Invalid("names: the provenance field must say where the words come from".into()));
    }
    if p.groups.len() != PACK_GROUPS {
        return Err(Error::Invalid(format!("names: {} groups, expected {PACK_GROUPS}", p.groups.len())));
    }
    let mut groups = Vec::with_capacity(PACK_GROUPS);
    for (g, grp) in p.groups.into_iter().enumerate() {
        check_list(&format!("group {g} male first names"), &grp.male)?;
        check_list(&format!("group {g} female first names"), &grp.female)?;
        check_list(&format!("group {g} surnames"), &grp.surnames)?;
        groups.push(NameGroup { lists: [grp.male, grp.female, grp.surnames] });
    }
    check_list("nicknames", &p.nicknames)?;
    Ok(Names { groups, nicknames: p.nicknames })
}

/// The name pools and whether they came from the pack. A selected pack that has `world/names.json` supplies them
/// (an invalid file is an error, never an install fallback); without the file the install's `Data/Names/Names.dat`
/// is read, except in independent mode, where a missing file is an error.
pub fn load(g: &GameDir) -> Result<(Names, bool)> {
    if let Some(bytes) = g.pack_file(PACK_FILE)? {
        return parse_pack(&bytes).map(|n| (n, true)).map_err(|e| Error::Invalid(format!("pack names ({PACK_FILE}): {e}")));
    }
    if g.is_independent() {
        return Err(Error::Invalid(format!("independent mode: NAMES is required from the pack and {PACK_FILE} is missing")));
    }
    Ok((parse(&crate::pack::unpack(&g.read("Data/Names/Names.dat")?)?)?, false))
}

/// Whether the pools are large enough for the name pool a save or scenario records (chunk 4: per group the first
/// name counts of both sexes and the surname count): a smaller list would leave generated people without a name.
/// `pool` is `(male firsts, female firsts, surnames)` per group, in group order.
pub fn check_covers(names: &Names, pool: &[(u32, u32, u32)]) -> Result<()> {
    for (g, &(male, female, last)) in pool.iter().enumerate() {
        let Some(grp) = names.groups.get(g) else {
            return Err(Error::Invalid(format!("names: the saved name pool has group {g}, the names have {} groups", names.groups.len())));
        };
        for (what, have, need) in [("male first names", grp.lists[0].len(), male), ("female first names", grp.lists[1].len(), female), ("surnames", grp.lists[2].len(), last)] {
            if (have as u64) < u64::from(need) {
                return Err(Error::Invalid(format!("names: group {g} has {have} {what} but the saved name pool draws from {need}")));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid pack file: `n` entries per list, group `g`'s names end in `g` so groups differ.
    fn pack_json(n: usize, edit: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let list = |g: usize, k: &str| (0..n).map(|i| format!("{}{}{}", k, "x".repeat(i % 7), char::from(b'a' + (i / 7) as u8 + g as u8 % 3))).collect::<Vec<_>>();
        let mut v = serde_json::json!({
            "provenance": "test rule",
            "groups": (0..15).map(|g| serde_json::json!({"male": list(g, "Ma"), "female": list(g, "Fe"), "surnames": list(g, "Su")})).collect::<Vec<_>>(),
            "nicknames": list(0, "Ni"),
        });
        edit(&mut v);
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn pack_names_accept_a_valid_file_and_reject_each_fault() {
        let good = pack_json(20, &|_| {});
        let n = parse_pack(&good).unwrap();
        assert_eq!((n.groups.len(), n.groups[3].lists[0].len(), n.groups[3].lists[1].len(), n.groups[3].lists[2].len(), n.nicknames.len()), (15, 20, 20, 20, 20));
        assert!(n.groups[0].lists[0][0].starts_with("Ma") && n.groups[0].lists[1][0].starts_with("Fe") && n.groups[0].lists[2][0].starts_with("Su"));
        let err = |bytes: Vec<u8>| parse_pack(&bytes).unwrap_err().to_string();
        let with = |f: &dyn Fn(&mut serde_json::Value)| err(pack_json(20, f));
        assert!(with(&|v| { v["groups"].as_array_mut().unwrap().pop(); }).contains("14 groups, expected 15"));
        assert!(with(&|v| v["provenance"] = " ".into()).contains("provenance"));
        assert!(with(&|v| { v.as_object_mut().unwrap().remove("provenance"); }).contains("provenance"));
        assert!(with(&|v| v["extra"] = 1.into()).contains("unknown field"));
        assert!(with(&|v| v["groups"][4]["male"] = serde_json::json!([])).contains("group 4 male first names has 0 entries"));
        assert!(with(&|v| v["groups"][4]["female"][2] = v["groups"][4]["female"][1].clone()).contains("group 4 female first names entry 2 repeats"));
        assert!(with(&|v| v["groups"][4]["surnames"][1] = v["groups"][4]["surnames"][0].clone()).contains("group 4 surnames entry 1 repeats"));
        assert!(with(&|v| v["nicknames"][3] = "Bad3".into()).contains("nicknames entry 3 is not a name"));
        assert!(with(&|v| v["nicknames"][3] = "".into()).contains("nicknames entry 3 is not a name"));
        assert!(with(&|v| v["nicknames"][3] = "Trailing ".into()).contains("nicknames entry 3 is not a name"));
        assert!(with(&|v| v["nicknames"][3] = "A".repeat(32).into()).contains("nicknames entry 3 is not a name"));
        assert!(with(&|v| v["nicknames"][3] = "Caf\u{e9}".into()).contains("nicknames entry 3 is not a name"));
        assert!(parse_pack(&pack_json(20, &|v| v["nicknames"][3] = "O'Neil-Smith Jr".into())).is_ok());
        assert!(parse_pack(&pack_json(20, &|v| v["nicknames"][3] = "A".repeat(31).into())).is_ok());
        assert!(err(pack_json(257, &|_| {})).contains("has 257 entries"));
        assert!(err(b"not json".to_vec()).contains("names:"));
        assert!(err(Vec::new()).contains("names:"));
    }

    #[test]
    fn pack_names_must_cover_the_saved_name_pool() {
        let n = parse_pack(&pack_json(20, &|_| {})).unwrap();
        let pool = |m: u32, f: u32, l: u32| vec![(m, f, l); 15];
        assert!(check_covers(&n, &pool(20, 20, 20)).is_ok());
        assert!(check_covers(&n, &pool(21, 20, 20)).unwrap_err().to_string().contains("group 0 has 20 male first names but the saved name pool draws from 21"));
        assert!(check_covers(&n, &pool(20, 21, 20)).unwrap_err().to_string().contains("female first names"));
        assert!(check_covers(&n, &pool(20, 20, 21)).unwrap_err().to_string().contains("surnames"));
        assert!(check_covers(&n, &vec![(1, 1, 1); 16]).unwrap_err().to_string().contains("group 15"));
    }

    #[test]
    fn names_load_prefers_the_pack_and_is_required_in_independent_mode() {
        let root = std::env::temp_dir().join(format!("opengoc-names-load-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("pack/world")).unwrap();
        let pack = root.join("pack");
        let plain = GameDir::new(&root);
        // no pack file: the install's Names.dat is read (missing here: an error naming it), unless independent
        let e = load(&plain.clone().with_pack(&pack, false)).unwrap_err().to_string();
        assert!(e.contains("Names.dat"), "{e}");
        let e = load(&plain.clone().with_pack(&pack, false).with_independent(vec!["*".into()])).unwrap_err().to_string();
        assert!(e.contains("independent mode") && e.contains("NAMES") && e.contains(PACK_FILE), "{e}");
        // the pack file: used in every mode, never replaced by the install
        std::fs::write(pack.join(PACK_FILE), pack_json(20, &|_| {})).unwrap();
        for g in [plain.clone().with_pack(&pack, false), plain.clone().with_pack(&pack, true), plain.clone().with_pack(&pack, false).with_independent(vec![])] {
            let (n, from_pack) = load(&g).unwrap();
            assert!(from_pack && n.nicknames.len() == 20);
        }
        // an invalid pack file is an error naming the file, with the install's Names.dat never consulted
        std::fs::write(pack.join(PACK_FILE), b"{}").unwrap();
        let e = load(&plain.with_pack(&pack, false)).unwrap_err().to_string();
        assert!(e.contains("pack names (world/names.json)"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }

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
