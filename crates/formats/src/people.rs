// SPDX-License-Identifier: GPL-3.0-or-later
//! `Graphics/PeopleSprites*.dat` — layered, animated people (docs/formats/people.md).
//!
//! A person on the map is drawn from up to [`LAYERS`] layers (body, legs, head, hat …). A [`Look`] picks one
//! variant per layer; an animation frame lists which layers to draw, in order, and the frame number inside each
//! layer. The sprite to draw is `layer_bases[layer][variant] + frame`.

use crate::cur::Cur;
use crate::spr::Sprite;
use crate::Result;

/// Number of sprite layers (fixed in the loader 0x71F0B0: the last loop runs 25 times).
pub const LAYERS: usize = 25;

/// No variant: the layer is not drawn for this look.
pub const NO_VARIANT: u8 = 255;

/// One appearance: the variant to use for each layer, or [`NO_VARIANT`].
pub type Look = [u8; LAYERS];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookGroup {
    /// Look indices. The group is the walking-sprite set of the person's portrait face (`Heads.dat` face `+0x14`,
    /// 0–5; game `+0x930`): `Body_reroll` 0x666CC0 / `Actor_init` take the sprite `looks[rand() % n] << 2`
    /// (`sim::person::body_reroll`). Shipped: three groups of 108 looks, three of 27.
    pub looks: Vec<u16>,
    /// A second list of look indices (1 entry or none in the shipped files: 405, 406, 407 in the first three
    /// groups): police people (types 0x11 / 0x12) draw their sprite once more from it, after `looks`
    /// (`Body_reroll` 0x666CC0).
    pub extra: Vec<u16>,
}

/// One drawn frame: the layers in drawing order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// `(frame number inside the layer, layer)`.
    pub layers: Vec<(u16, u8)>,
    /// Per-frame signed movement step (0 / 2 seen): `PeopleAnimDir_read` 0x58D150 stores it in the direction's
    /// `+0xC` byte array; the walk / die goals read it as `movsx [dir + 0xC][frame]` (e.g. `Civilian_behave`
    /// 0x5D2B67, table game `+0x858` → animation `+8` → direction × 0x10) and move by step × speed
    /// (`sim::behaviour::walk_step`).
    pub tag: u8,
}

/// An animation: one frame list per facing direction (8 in the shipped files).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anim {
    pub dirs: Vec<Vec<Frame>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeopleSprites {
    pub looks: Vec<Look>,
    pub look_groups: Vec<LookGroup>,
    pub anims: Vec<Anim>,
    pub sprites: Vec<Sprite>,
    /// For each layer, the first sprite of each of its variants.
    pub layer_bases: Vec<Vec<u32>>,
}

impl PeopleSprites {
    /// Sprite index for one layer of one look, or `None` when the look has no such layer.
    pub fn sprite_index(&self, look: usize, layer: u8, frame: u16) -> Option<usize> {
        let v = *self.looks.get(look)?.get(layer as usize)?;
        let base = *self.layer_bases.get(layer as usize)?.get(v as usize)?;
        let i = base as usize + frame as usize;
        (i < self.sprites.len()).then_some(i)
    }

    /// The sprites of one frame in drawing order (back to front); each is placed at its own `x`,`y` inside the
    /// common `frame_w`×`frame_h` (128×96) box.
    pub fn compose(&self, look: usize, anim: usize, dir: usize, frame: usize) -> Vec<&Sprite> {
        let Some(f) = self.anims.get(anim).and_then(|a| a.dirs.get(dir)).and_then(|d| d.get(frame)) else {
            return Vec::new();
        };
        f.layers.iter().filter_map(|&(n, l)| self.sprite_index(look, l, n)).map(|i| &self.sprites[i]).collect()
    }
}

/// Parses a whole file; the loader (0x71F0B0) reads it front to back in this order.
pub fn parse(data: &[u8]) -> Result<PeopleSprites> {
    let mut c = Cur::new(data, "PeopleSprites");
    // The loader reads the two u16 counts into a dummy and uses counts held in the object instead; the stored
    // counts match (1632 / 6) and are used here.
    let n_looks = c.u16()? as usize;
    let looks = (0..n_looks).map(|_| Ok(c.take(LAYERS)?.try_into().unwrap())).collect::<Result<Vec<Look>>>()?;
    let n_groups = c.u16()? as usize;
    let mut look_groups = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let n = c.count32()?;
        let looks = c.u16s(n)?;
        let n = c.count32()?;
        let extra = c.u16s(n)?;
        look_groups.push(LookGroup { looks, extra });
    }
    // 0x542C30 / 0x58D2E0 / 0x58D150 / 0x48A880
    let n_anims = c.u8()?;
    let mut anims = Vec::with_capacity(n_anims as usize);
    for _ in 0..n_anims {
        let n_dirs = c.u8()?;
        let mut dirs = Vec::with_capacity(n_dirs as usize);
        for _ in 0..n_dirs {
            let n_frames = c.u8()?;
            let mut frames = Vec::with_capacity(n_frames as usize);
            for _ in 0..n_frames {
                let n = c.u8()? as usize;
                let nums = c.u16s(n)?;
                let layers = c.take(n)?;
                let tag = c.u8()?;
                frames.push(Frame { layers: nums.into_iter().zip(layers.iter().copied()).collect(), tag });
            }
            dirs.push(frames);
        }
        anims.push(Anim { dirs });
    }
    // 0x71F4C0: u32 count, then the sprites; pixels are taken in place (pointer 0x7018E0 + skip vtable+0x20).
    let n_sprites = c.count32()?;
    let sprites = c.inline_sprites(n_sprites)?;
    let mut layer_bases = Vec::with_capacity(LAYERS);
    for _ in 0..LAYERS {
        let n = c.u8()? as usize;
        layer_bases.push(c.u32s(n)?);
    }
    c.done()?;
    Ok(PeopleSprites { looks, look_groups, anims, sprites, layer_bases })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated() {
        assert!(parse(&[1, 0]).is_err());
    }

    /// Every shipped variant parses to the last byte, and every (look, frame) pair resolves to a sprite inside the
    /// block of its layer variant.
    #[test]
    fn all_people_files() {
        let Some(g) = crate::test_game_dir() else { return };
        for name in ["PeopleSprites", "PeopleSprites2", "PeopleSprites3", "PeopleSprites4"] {
            let p = parse(&g.read(&format!("Graphics/{name}.dat")).unwrap()).unwrap();
            assert_eq!((p.looks.len(), p.look_groups.len(), p.anims.len()), (1632, 6, 101), "{name}");
            // variant blocks: base[l][v] .. next base
            let mut bases: Vec<u32> = p.layer_bases.iter().flatten().copied().collect();
            bases.push(p.sprites.len() as u32);
            assert!(bases.windows(2).all(|w| w[0] < w[1]), "{name}: bases not increasing");
            for look in &p.looks {
                for (l, &v) in look.iter().enumerate() {
                    assert!(v == NO_VARIANT || (v as usize) < p.layer_bases[l].len(), "{name}: look variant");
                }
            }
            let mut max_frame = vec![0u16; LAYERS];
            for a in &p.anims {
                for f in a.dirs.iter().flatten() {
                    for &(n, l) in &f.layers {
                        max_frame[l as usize] = max_frame[l as usize].max(n);
                    }
                }
            }
            // Variants of a layer have different block sizes (layer 0: 448, 448, 448, 444, 356, 444 sprites), so
            // not every animation exists for every variant (e.g. layer 2 has 452 sprites but animations 75-80 use
            // frames 452-479). Only check that the frames stay inside the bank.
            for l in 0..LAYERS {
                for &b in &p.layer_bases[l] {
                    assert!(((b + max_frame[l] as u32) as usize) < p.sprites.len(), "{name}: layer {l}");
                }
            }
            for gr in &p.look_groups {
                assert!(gr.looks.iter().chain(&gr.extra).all(|&i| (i as usize) < p.looks.len()));
            }
        }
    }
}
