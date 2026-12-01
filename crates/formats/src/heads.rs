// SPDX-License-Identifier: GPL-3.0-or-later
//! `Heads.dat` / `Hatless Heads.dat` — portrait composition tables (docs/formats/misc.md, "Heads.dat").
//!
//! Portraits are built from layered `.spr` files in the `Faces` folder next to the `.dat`: a face file
//! (`aam1.spr` …, one per face) and clothes files (`smart.spr`, `cop.spr` …, named in [`Heads::clothes_files`]).
//! The structure is verified (all five shipped files parse to the last byte). The field meanings come from the
//! decompiled portrait builders (`game::portrait`: 0x53D690 / `Portrait_build` 0x53E090 / 0x53DB80) and the body
//! draws of a new person (`sim::new_business::body_draw`, `Body_reroll` 0x666CC0).

use crate::cur::Cur;
use crate::Result;

/// One half of a clothes set (0x713360 reads two in a row): `slots[i]` lists sprite indices in a clothes
/// file and `files[i]` (same length) the clothes-file index for each.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClothesLayer {
    pub sprites: Vec<Vec<u32>>,
    pub files: Vec<Vec<u32>>,
}

/// Per clothes file: two layers. The portrait builders draw the first layer before the face parts (the clothes)
/// and the second after them (the hats; `Hatless Heads.dat`, the newspaper's set, has other sprites there); the
/// second layer reuses the first layer's random picks. In the shipped data the first uses the upper half of the file's sprites
/// and the second the lower half.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clothes {
    pub layers: [ClothesLayer; 2],
}

/// A portrait face.
#[derive(Debug, Clone, PartialEq, Eq)]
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
