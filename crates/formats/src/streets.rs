// SPDX-License-Identifier: GPL-3.0-or-later
//! Street name pools (stage 5 step 4, docs/status/stage5-step4.md): the two lists a new city draws its street
//! names from. The install keeps them as one name per line in `Data/Street.ver` (the north-south streets) and
//! `Data/Street.hor` (the east-west streets); a pack supplies them as `world/streets.json`:
//!
//! ```text
//! { "provenance": "...", "vertical": ["...", ...], "horizontal": ["...", ...] }
//! ```
//!
//! The lists are used by `sim::new_city::streets`: the original-size city picks 41 vertical and 33 horizontal
//! distinct lines (a pool shorter than that would make the picker draw for ever), a Fan large city up to 81 and 65
//! (past the pool's end it repeats names), so the pack needs enough entries for the largest supported city.

use crate::{Error, GameDir, Result};
use serde::Deserialize;

/// Pack file of the street name pools.
pub const PACK_FILE: &str = "world/streets.json";
/// Entries the vertical list needs: the largest supported city has 80 blocks across, so 81 streets.
pub const PACK_MIN_VERTICAL: usize = 81;
/// Entries the horizontal list needs: the largest supported city has 64 blocks down, so 65 streets.
pub const PACK_MIN_HORIZONTAL: usize = 65;
/// Most entries in a list.
pub const PACK_MAX_LIST: usize = 1024;
/// Longest street name: the limit the editor and the screens use (`editor_core::MAX_STREET_NAME`), because a word
/// wider than the text box of a screen would not lay out.
pub const PACK_MAX_NAME: usize = 17;

/// The two pools as the new-city code takes them: `(vertical, horizontal)`, one byte string per street.
pub type Pools = (Vec<Vec<u8>>, Vec<Vec<u8>>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackStreets {
    /// Where the words come from (an authored rule or a licensed list): required, not empty.
    provenance: String,
    vertical: Vec<String>,
    horizontal: Vec<String>,
}

fn check_list(what: &str, list: &[String], min: usize) -> Result<()> {
    if !(min..=PACK_MAX_LIST).contains(&list.len()) {
        return Err(Error::Invalid(format!("streets: the {what} list has {} entries, expected {min} to {PACK_MAX_LIST}", list.len())));
    }
    let mut seen = std::collections::BTreeSet::new();
    for (i, n) in list.iter().enumerate() {
        let ok = (1..=PACK_MAX_NAME).contains(&n.len())
            && n.starts_with(|c: char| c.is_ascii_alphanumeric())
            && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '\'' | '-' | '.'))
            && !n.ends_with(' ')
            && !n.contains("  ");
        if !ok {
            return Err(Error::Invalid(format!(
                "streets: the {what} list entry {i} is not a street name (1 to {PACK_MAX_NAME} ASCII letters, digits, spaces, apostrophes, hyphens or full stops, starting with a letter or digit, not ending in a space, no double spaces)"
            )));
        }
        if !seen.insert(n.to_ascii_lowercase()) {
            return Err(Error::Invalid(format!("streets: the {what} list entry {i} repeats an earlier entry")));
        }
    }
    Ok(())
}

/// Strict parse of the pack's `world/streets.json`: a provenance string, a `vertical` list of at least
/// [`PACK_MIN_VERTICAL`] and a `horizontal` list of at least [`PACK_MIN_HORIZONTAL`] distinct names (at most
/// [`PACK_MAX_LIST`]), unknown fields refused. Errors name the list and the entry.
pub fn parse_pack(data: &[u8]) -> Result<Pools> {
    let p: PackStreets = serde_json::from_slice(data).map_err(|e| Error::Invalid(format!("streets: {e}")))?;
    if p.provenance.trim().is_empty() {
        return Err(Error::Invalid("streets: the provenance field must say where the words come from".into()));
    }
    check_list("vertical", &p.vertical, PACK_MIN_VERTICAL)?;
    check_list("horizontal", &p.horizontal, PACK_MIN_HORIZONTAL)?;
    let bytes = |l: Vec<String>| l.into_iter().map(String::into_bytes).collect();
    Ok((bytes(p.vertical), bytes(p.horizontal)))
}

/// The pack's street pools: `Ok(Some)` when the selected pack has `world/streets.json` (an invalid file is an
/// error naming it, never an install fallback), `Ok(None)` when it has none and the install's `Data/Street.ver` and
/// `Data/Street.hor` stay in use, an error in independent mode (the file is required there).
pub fn load_pack(g: &GameDir) -> Result<Option<Pools>> {
    if let Some(bytes) = g.pack_file(PACK_FILE)? {
        return parse_pack(&bytes).map(Some).map_err(|e| Error::Invalid(format!("pack streets ({PACK_FILE}): {e}")));
    }
    if g.is_independent() {
        return Err(Error::Invalid(format!("independent mode: STREETS is required from the pack and {PACK_FILE} is missing")));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_json(nv: usize, nh: usize, edit: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let list = |p: &str, n: usize| (0..n).map(|i| format!("{p} {i}")).collect::<Vec<_>>();
        let mut v = serde_json::json!({"provenance": "test rule", "vertical": list("North", nv), "horizontal": list("East", nh)});
        edit(&mut v);
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn pack_streets_accept_a_valid_file_and_reject_each_fault() {
        let (v, h) = parse_pack(&pack_json(81, 65, &|_| {})).unwrap();
        assert_eq!((v.len(), h.len(), v[80].as_slice(), h[0].as_slice()), (81, 65, &b"North 80"[..], &b"East 0"[..]));
        let err = |b: Vec<u8>| parse_pack(&b).unwrap_err().to_string();
        assert!(err(pack_json(80, 65, &|_| {})).contains("vertical list has 80 entries, expected 81 to 1024"));
        assert!(err(pack_json(81, 64, &|_| {})).contains("horizontal list has 64 entries"));
        assert!(err(pack_json(1025, 65, &|_| {})).contains("1025 entries"));
        assert!(parse_pack(&pack_json(1024, 1024, &|_| {})).is_ok());
        assert!(err(pack_json(81, 65, &|v| v["provenance"] = "".into())).contains("provenance"));
        assert!(err(pack_json(81, 65, &|v| { v.as_object_mut().unwrap().remove("provenance"); })).contains("provenance"));
        assert!(err(pack_json(81, 65, &|v| v["extra"] = 1.into())).contains("unknown field"));
        assert!(err(pack_json(81, 65, &|v| v["vertical"][5] = v["vertical"][4].clone())).contains("vertical list entry 5 repeats"));
        assert!(err(pack_json(81, 65, &|v| v["horizontal"][5] = v["horizontal"][4].as_str().unwrap().to_uppercase().into())).contains("horizontal list entry 5 repeats"));
        for bad in ["", " Oak", "Oak ", "Oak  Ave", "Oak\tAve", "Caf\u{e9} St", "Oak/Ave", "-Oak", "Eighteen Chars Ave", "X".repeat(18).as_str()] {
            assert!(err(pack_json(81, 65, &|v| v["vertical"][7] = bad.into())).contains("vertical list entry 7 is not a street name"), "{bad:?}");
        }
        for good in ["1st St", "O'Hara Rd", "Mill-Race Ave", "St. Anne Rd", "Seventeen Chrs Av"] {
            assert!(parse_pack(&pack_json(81, 65, &|v| v["horizontal"][3] = good.into())).is_ok(), "{good}");
        }
        assert!(err(b"not json".to_vec()).contains("streets:"));
        assert!(err(Vec::new()).contains("streets:"));
    }

    #[test]
    fn streets_load_prefers_the_pack_and_is_required_in_independent_mode() {
        let root = std::env::temp_dir().join(format!("opengoc-streets-load-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("pack/world")).unwrap();
        let pack = root.join("pack");
        let plain = GameDir::new(&root);
        assert!(load_pack(&plain).unwrap().is_none());
        assert!(load_pack(&plain.clone().with_pack(&pack, false)).unwrap().is_none());
        let e = load_pack(&plain.clone().with_pack(&pack, false).with_independent(vec!["*".into()])).unwrap_err().to_string();
        assert!(e.contains("independent mode") && e.contains("STREETS") && e.contains(PACK_FILE), "{e}");
        std::fs::write(pack.join(PACK_FILE), pack_json(81, 65, &|_| {})).unwrap();
        for g in [plain.clone().with_pack(&pack, false), plain.clone().with_pack(&pack, true), plain.clone().with_pack(&pack, false).with_independent(vec![])] {
            assert_eq!(load_pack(&g).unwrap().unwrap().0.len(), 81);
        }
        // no pack selected: the file is not looked at
        assert!(load_pack(&plain).unwrap().is_none());
        // an invalid pack file is an error naming the file, never the install's lists
        std::fs::write(pack.join(PACK_FILE), b"{}").unwrap();
        let e = load_pack(&plain.with_pack(&pack, false)).unwrap_err().to_string();
        assert!(e.contains("pack streets (world/streets.json)"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
