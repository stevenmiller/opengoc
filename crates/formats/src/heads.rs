// SPDX-License-Identifier: GPL-3.0-or-later
//! `Heads.dat` / `Hatless Heads.dat` — portrait composition tables (docs/formats/misc.md, "Heads.dat").
//!
//! Portraits are built from layered `.spr` files in the `Faces` folder next to the `.dat`: a face file
//! (`aam1.spr` …, one per face) and clothes files (`smart.spr`, `cop.spr` …, named in [`Heads::clothes_files`]).
//! The structure is verified (all five shipped files parse to the last byte). The field meanings come from the
//! decompiled portrait builders (`game::portrait`: 0x53D690 / `Portrait_build` 0x53E090 / 0x53DB80) and the body
//! draws of a new person (`sim::new_business::body_draw`, `Body_reroll` 0x666CC0).

use crate::cur::Cur;
use crate::{Error, GameDir, Result};
use serde::Deserialize;

/// The pack file that replaces every `Heads.dat` / `Hatless Heads.dat` (640, 800 and the menu's): one set of
/// portrait tables for all of them (stage 5 step 10, docs/status/stage5-step10.md).
pub const PACK_FILE: &str = "world/heads.json";

/// One half of a clothes set (0x713360 reads two in a row): `slots[i]` lists sprite indices in a clothes
/// file and `files[i]` (same length) the clothes-file index for each.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClothesLayer {
    pub sprites: Vec<Vec<u32>>,
    pub files: Vec<Vec<u32>>,
}

/// Per clothes file: two layers. The portrait builders draw the first layer before the face parts (the clothes)
/// and the second after them (the hats; `Hatless Heads.dat`, the newspaper's set, has other sprites there); the
/// second layer reuses the first layer's random picks. In the shipped data the first uses the upper half of the file's sprites
/// and the second the lower half.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clothes {
    pub layers: [ClothesLayer; 2],
}

/// A portrait face.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    /// Face sprite file in `Faces/` (e.g. `aam1.SPR`).
    pub file: String,
    /// Index into [`Heads::outfit_groups`]: the face's outfit group; the person type picks the slot inside it
    /// (`game::portrait::slot`, switch 0x53E568) and `rand() % n` one of the slot's clothes sets.
    pub group: u32,
    /// Six sprite indices into the face file (always 17,0,11,5,1,13 in the shipped data): `[0]` the photo's white
    /// ground (cards and front end only), `[1]` the head, then the first sprite of the nose `[2]` (+ bit 11 of the
    /// person's `+0x24`), eyes `[3]` (+ bits 8–10), hair `[4]` (+ bits 6–7) and mouth `[5]` (+ bits 12–14).
    pub sprites: Vec<u32>,
    /// The number of variants of each part in `sprites` (always 1,1,2,6,4,4): a new person draws hair, eyes,
    /// nose and mouth as `rand() % kinds[4]`, `[3]`, `[2]`, `[5]` (`sim::new_business::body_draw`;
    /// `Leader_face_parts` 0x6475D0).
    pub kinds: Vec<u32>,
    /// `+0x14` (0–5): the walking-sprite set of people with this face, an index into the `PeopleSprites*.dat`
    /// look groups at game `+0x930` (`Body_reroll` 0x666CC0, `sim::person::SpriteTables::body_set`).
    pub style: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heads {
    /// Clothes `.spr` files in `Faces/` (21 in the shipped files, ending with `none.spr`).
    pub clothes_files: Vec<String>,
    /// One per clothes file.
    pub clothes: Vec<Clothes>,
    /// 11 groups × 11 slot lists of clothes-set indices (0x713700): `outfit_groups[face.group][slot]`, the slot
    /// from the person type (lieutenant 0, hoods 1 / 2 / 3, boss / accountant / lawyer 3, civilians 6, …).
    pub outfit_groups: Vec<Vec<Vec<u32>>>,
    /// Per name group (`HeadsGroup_read` 0x712FA0 → `g_people +0x1C`, 16 bytes each): the faces (indices into
    /// [`Heads::faces`]) a new person of that group can get, for sex bit 0 / 1 (`sim::world::assets` `portraits`,
    /// the body list of `sim::new_business::body_draw`).
    pub parts: Vec<(Vec<u32>, Vec<u32>)>,
    pub faces: Vec<Face>,
}

/// What a pack's `world/heads.json` holds: the tables of [`Heads`] plus a `provenance` line.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackHeads {
    provenance: String,
    clothes_files: Vec<String>,
    clothes: Vec<Clothes>,
    outfit_groups: Vec<Vec<Vec<u32>>>,
    parts: Vec<(Vec<u32>, Vec<u32>)>,
    faces: Vec<Face>,
}

/// Structure limits of a pack's portrait tables (the engine's own bit widths and loops).
pub mod limits {
    /// Face index: 6 bits of a person's look word.
    pub const MAX_FACES: usize = 64;
    /// Name groups the people tables index (one pair of face lists per group; the name pools have 15).
    pub const NAME_GROUPS: usize = 15;
    /// Outfit slots per group: the person type picks one of these (`game::portrait::slot` returns 0 to 10).
    pub const SLOTS: usize = 11;
    /// Part variants a look word can address, for `kinds[2..6]` of a face: nose 1 bit, eyes 3, hair 2, mouth 3.
    pub const MAX_KINDS: [u32; 4] = [2, 8, 4, 8];
    /// Walking-sprite sets a face can name (`style`; the actor description has at least this many look groups).
    pub const MAX_STYLE: u16 = 8;
    pub const MAX_CLOTHES: usize = 64;
    pub const MAX_SPRITE: u32 = 1024;
}

fn file_name_ok(n: &str) -> bool {
    (1..=32).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Parses and validates a pack's `world/heads.json` (rule heads-v1, tools/make_data_pack.py): structure only, no
/// value is checked against an install. Every list index must exist, every list a random pick draws from must have
/// an entry, and the part counts must fit the look word's bit fields.
pub fn parse_pack(bytes: &[u8]) -> Result<Heads> {
    let bad = |m: String| Error::Invalid(m);
    let p: PackHeads = serde_json::from_slice(bytes).map_err(|e| bad(format!("heads: {e}")))?;
    if p.provenance.trim().is_empty() {
        return Err(bad("heads: provenance must say where the data comes from".into()));
    }
    let faces = p.faces.len();
    if !(1..=limits::MAX_FACES).contains(&faces) {
        return Err(bad(format!("heads: {faces} faces, expected 1 to {}", limits::MAX_FACES)));
    }
    if p.clothes.len() != p.clothes_files.len() || p.clothes.len() > limits::MAX_CLOTHES {
        return Err(bad(format!("heads: {} clothes sets and {} clothes files, expected the same number, at most {}", p.clothes.len(), p.clothes_files.len(), limits::MAX_CLOTHES)));
    }
    for (i, n) in p.clothes_files.iter().enumerate() {
        if !file_name_ok(n) {
            return Err(bad(format!("heads: clothes file {i} {n:?} is not a file name of 1 to 32 letters, digits, `-`, `_` or `.`")));
        }
    }
    for (i, c) in p.clothes.iter().enumerate() {
        for (l, layer) in c.layers.iter().enumerate() {
            if layer.sprites.len() != layer.files.len() {
                return Err(bad(format!("heads: clothes set {i} layer {l} has {} sprite lists and {} file lists", layer.sprites.len(), layer.files.len())));
            }
            for (k, (s, f)) in layer.sprites.iter().zip(&layer.files).enumerate() {
                if s.len() != f.len() {
                    return Err(bad(format!("heads: clothes set {i} layer {l} pick {k} has {} sprites and {} files", s.len(), f.len())));
                }
                if s.iter().any(|&v| v >= limits::MAX_SPRITE) || f.iter().any(|&v| v as usize >= p.clothes_files.len()) {
                    return Err(bad(format!("heads: clothes set {i} layer {l} pick {k} names a sprite or file out of range")));
                }
            }
        }
    }
    if p.outfit_groups.is_empty() {
        return Err(bad("heads: no outfit groups".into()));
    }
    for (g, group) in p.outfit_groups.iter().enumerate() {
        if group.len() < limits::SLOTS {
            return Err(bad(format!("heads: outfit group {g} has {} slots, expected at least {}", group.len(), limits::SLOTS)));
        }
        for (s, list) in group.iter().enumerate() {
            if list.is_empty() || list.iter().any(|&c| c as usize >= p.clothes.len()) {
                return Err(bad(format!("heads: outfit group {g} slot {s} is empty or names a clothes set that does not exist")));
            }
        }
    }
    for (i, f) in p.faces.iter().enumerate() {
        if !file_name_ok(&f.file) || f.group as usize >= p.outfit_groups.len() {
            return Err(bad(format!("heads: face {i} has a bad file name or an outfit group that does not exist")));
        }
        if f.sprites.len() != 6 || f.kinds.len() != 6 || f.sprites.iter().any(|&v| v >= limits::MAX_SPRITE) {
            return Err(bad(format!("heads: face {i} needs 6 sprite numbers (below {}) and 6 variant counts", limits::MAX_SPRITE)));
        }
        for (k, max) in limits::MAX_KINDS.iter().enumerate() {
            let v = f.kinds[2 + k];
            if !(1..=*max).contains(&v) {
                return Err(bad(format!("heads: face {i} variant count {} is {v}, expected 1 to {max}", 2 + k)));
            }
        }
        if f.style >= limits::MAX_STYLE {
            return Err(bad(format!("heads: face {i} style {} is not below {}", f.style, limits::MAX_STYLE)));
        }
    }
    if p.parts.len() < limits::NAME_GROUPS {
        return Err(bad(format!("heads: {} name groups, expected at least {}", p.parts.len(), limits::NAME_GROUPS)));
    }
    for (g, (men, women)) in p.parts.iter().enumerate() {
        for (what, list) in [("male", men), ("female", women)] {
            if list.is_empty() || list.iter().any(|&f| f as usize >= faces) {
                return Err(bad(format!("heads: name group {g} {what} face list is empty or names a face that does not exist")));
            }
        }
    }
    Ok(Heads { clothes_files: p.clothes_files, clothes: p.clothes, outfit_groups: p.outfit_groups, parts: p.parts, faces: p.faces })
}

/// The portrait tables of `install_path` (`Graphics/Interface/640/Heads.dat` and so on): the pack's `world/heads.json`
/// when the pack has it (one set for every size and for the hatless set), else the install's file. In independent mode
/// a missing pack file is an error, never a quiet install read.
pub fn load(g: &GameDir, install_path: &str) -> Result<Heads> {
    if let Some(bytes) = g.pack_file(PACK_FILE)? {
        return parse_pack(&bytes).map_err(|e| Error::Invalid(format!("pack heads ({PACK_FILE}): {e}")));
    }
    if g.is_independent() {
        return Err(Error::Invalid(format!("independent mode: HEADS is required from the pack and {PACK_FILE} is missing")));
    }
    parse(&g.read(install_path)?)
}

fn layer(c: &mut Cur) -> Result<ClothesLayer> {
    let n = c.count32()?;
    let lens = c.u32s(n)?;
    let sprites = lens.iter().map(|&k| c.u32s(k as usize)).collect::<Result<Vec<_>>>()?;
    let files = lens.iter().map(|&k| c.u32s(k as usize)).collect::<Result<Vec<_>>>()?;
    Ok(ClothesLayer { sprites, files })
}

/// Parses a whole file (loader 0x53FD80; the clothes part is 0x713950).
pub fn parse(data: &[u8]) -> Result<Heads> {
    let mut c = Cur::new(data, "Heads.dat");
    let n = c.count32()?;
    let clothes_files = (0..n).map(|_| c.string32()).collect::<Result<Vec<_>>>()?;
    let n = c.count32()?;
    let clothes = (0..n).map(|_| Ok(Clothes { layers: [layer(&mut c)?, layer(&mut c)?] })).collect::<Result<Vec<_>>>()?;
    let n = c.count32()?;
    let mut outfit_groups = Vec::with_capacity(n);
    for _ in 0..n {
        let k = c.count32()?;
        outfit_groups.push((0..k).map(|_| c.u32_list()).collect::<Result<Vec<_>>>()?);
    }
    let n = c.count32()?;
    let parts = (0..n).map(|_| Ok((c.u32_list()?, c.u32_list()?))).collect::<Result<Vec<_>>>()?;
    let n = c.count32()?;
    let mut faces = Vec::with_capacity(n);
    for _ in 0..n {
        // 0x7130B0
        let file = c.string32()?;
        let group = c.u32()?;
        let k = c.count32()?;
        let sprites = c.u32s(k)?;
        let kinds = c.u32s(k)?;
        let style = c.u16()?;
        faces.push(Face { file, group, sprites, kinds, style });
    }
    c.done()?;
    Ok(Heads { clothes_files, clothes, outfit_groups, parts, faces })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_json(edit: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let layer = |sprites: &[u32]| serde_json::json!({"sprites": [sprites], "files": [vec![0; sprites.len()]]});
        let mut v = serde_json::json!({
            "provenance": "test rule",
            "clothes_files": ["outfit-0.spr"],
            "clothes": [{"layers": [layer(&[3, 4]), layer(&[1, 2])]}],
            "outfit_groups": [vec![vec![0]; 11]],
            "parts": (0..15).map(|_| serde_json::json!([[0, 1], [2]])).collect::<Vec<_>>(),
            "faces": (0..3).map(|i| serde_json::json!({"file": format!("face-{i}.spr"), "group": 0, "sprites": [17, 0, 11, 5, 1, 13], "kinds": [1, 1, 2, 6, 4, 4], "style": i})).collect::<Vec<_>>(),
        });
        edit(&mut v);
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn pack_heads_accept_a_valid_file_and_reject_each_fault() {
        let h = parse_pack(&pack_json(&|_| {})).unwrap();
        assert_eq!((h.faces.len(), h.clothes.len(), h.parts.len(), h.outfit_groups[0].len()), (3, 1, 15, 11));
        assert_eq!(h.clothes[0].layers[1].sprites, vec![vec![1, 2]]);
        let err = |edit: &dyn Fn(&mut serde_json::Value)| parse_pack(&pack_json(edit)).unwrap_err().to_string();
        assert!(err(&|v| v["provenance"] = "".into()).contains("provenance"));
        assert!(err(&|v| v["extra"] = 1.into()).contains("unknown field"));
        assert!(err(&|v| v["faces"] = serde_json::json!([])).contains("0 faces"));
        assert!(err(&|v| v["clothes_files"] = serde_json::json!([])).contains("1 clothes sets and 0 clothes files"));
        assert!(err(&|v| v["clothes_files"][0] = "a b.spr".into()).contains("is not a file name"));
        assert!(err(&|v| v["clothes"][0]["layers"][0]["files"][0] = serde_json::json!([0])).contains("2 sprites and 1 files"));
        assert!(err(&|v| v["clothes"][0]["layers"][0]["files"][0] = serde_json::json!([0, 1])).contains("out of range"));
        assert!(err(&|v| v["outfit_groups"][0][3] = serde_json::json!([])).contains("slot 3 is empty"));
        assert!(err(&|v| v["outfit_groups"][0][3] = serde_json::json!([4])).contains("slot 3 is empty or names"));
        assert!(err(&|v| { v["outfit_groups"][0].as_array_mut().unwrap().pop(); }).contains("10 slots"));
        assert!(err(&|v| v["faces"][1]["group"] = 5.into()).contains("face 1"));
        assert!(err(&|v| v["faces"][1]["kinds"][2] = 3.into()).contains("variant count 2 is 3, expected 1 to 2"));
        assert!(err(&|v| v["faces"][1]["kinds"][4] = 5.into()).contains("variant count 4 is 5, expected 1 to 4"));
        assert!(err(&|v| v["faces"][1]["kinds"][3] = 0.into()).contains("variant count 3 is 0"));
        assert!(err(&|v| v["faces"][1]["style"] = 8.into()).contains("style 8"));
        assert!(err(&|v| v["faces"][1]["sprites"] = serde_json::json!([1, 2])).contains("needs 6 sprite numbers"));
        assert!(err(&|v| { v["parts"].as_array_mut().unwrap().pop(); }).contains("14 name groups"));
        assert!(err(&|v| v["parts"][2][0] = serde_json::json!([])).contains("name group 2 male face list is empty"));
        assert!(err(&|v| v["parts"][2][1] = serde_json::json!([3])).contains("name group 2 female face list is empty or names a face"));
        assert!(parse_pack(b"{").is_err());
    }

    #[test]
    fn pack_heads_replace_the_install_files_and_independent_mode_requires_them() {
        let root = std::env::temp_dir().join(format!("opengoc-heads-{}", std::process::id()));
        let pack = root.join("pack");
        std::fs::create_dir_all(pack.join("world")).unwrap();
        let base = GameDir::new(&root).with_pack(&pack, false);
        // no pack file and no install file: the install's path is read and fails
        assert!(load(&base, "Graphics/Interface/640/Heads.dat").is_err());
        let strict = base.clone().with_independent(vec![]);
        let e = load(&strict, "Graphics/Interface/640/Heads.dat").unwrap_err().to_string();
        assert!(e.contains("independent mode") && e.contains("HEADS") && e.contains(PACK_FILE), "{e}");
        std::fs::write(pack.join(PACK_FILE), pack_json(&|_| {})).unwrap();
        for g in [&base, &strict] {
            assert_eq!(load(g, "Graphics/Interface/800/Hatless Heads.dat").unwrap().faces.len(), 3);
        }
        std::fs::write(pack.join(PACK_FILE), b"{}").unwrap();
        assert!(load(&base, "x").unwrap_err().to_string().contains("pack heads"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn all_heads_files() {
        let Some(g) = crate::test_game_dir() else { return };
        for f in [
            "Graphics/Interface/640/Heads.dat",
            "Graphics/Interface/640/Hatless Heads.dat",
            "Graphics/Interface/800/Heads.dat",
            "Graphics/Interface/800/Hatless Heads.dat",
            "Graphics/Menu/Heads.dat",
        ] {
            let h = parse(&g.read(f).unwrap()).unwrap();
            assert_eq!(h.clothes_files.len(), h.clothes.len(), "{f}");
            assert_eq!(h.clothes_files[0], "smart.spr", "{f}");
            let dir = f.rsplit_once('/').unwrap().0;
            for name in h.clothes_files.iter().chain(h.faces.iter().map(|x| &x.file)) {
                let p = format!("{dir}/Faces/{name}");
                // file names differ in case (aam1.SPR vs aam1.spr): checked on Windows only.
                // Graphics/Menu/Faces has no none.spr / lucky.spr / charles.spr (group 10, never drawn there?).
                let missing_ok = dir == "Graphics/Menu" && ["none.spr", "lucky.spr", "charles.spr"].contains(&name.as_str());
                assert!(cfg!(not(windows)) || missing_ok || g.exists(&p), "{p}");
            }
            for fc in &h.faces {
                assert!((fc.group as usize) < h.outfit_groups.len(), "{f}");
                assert_eq!(fc.sprites.len(), fc.kinds.len());
            }
            for cl in &h.clothes {
                for l in &cl.layers {
                    assert!(l.files.iter().flatten().all(|&i| (i as usize) < h.clothes_files.len()), "{f}");
                }
            }
        }
    }
}
