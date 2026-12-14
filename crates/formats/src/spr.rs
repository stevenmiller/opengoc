// SPDX-License-Identifier: GPL-3.0-or-later
//! `.spr` sprite banks (docs/formats/spr.md): a table of sprites, each `w*h` raw 8-bit palette indices.

use crate::{Error, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub w: i16,
    pub h: i16,
    /// Position of the sprite inside its frame.
    pub x: i16,
    pub y: i16,
    /// Size of the frame the sprite was cut from.
    pub frame_w: i16,
    pub frame_h: i16,
    /// `w*h` palette indices, row-major; 0 = transparent.
    pub pixels: Vec<u8>,
}

pub fn parse(data: &[u8]) -> Result<Vec<Sprite>> {
    let r = Reader::new(data, "spr");
    let count = r.u32(0)? as usize;
    let table_end = 4 + 16 * count;
    if table_end > data.len() {
        return Err(Error::Truncated { what: "spr table", need: table_end, have: data.len() });
    }
    (0..count)
        .map(|i| {
            let e = 4 + 16 * i;
            let (w, h) = (r.i16(e)?, r.i16(e + 2)?);
            if w < 0 || h < 0 {
                return Err(Error::Invalid(format!("spr: sprite {i} has size {w}x{h}")));
            }
            let off = r.u32(e + 12)? as usize;
            Ok(Sprite {
                w,
                h,
                x: r.i16(e + 4)?,
                y: r.i16(e + 6)?,
                frame_w: r.i16(e + 8)?,
                frame_h: r.i16(e + 10)?,
                pixels: r.bytes(off, w as usize * h as usize)?.to_vec(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_two_sprites() {
        let mut d = vec![2, 0, 0, 0];
        d.extend([2, 0, 1, 0, 0, 0, 0, 0, 2, 0, 1, 0, 36, 0, 0, 0]);
        d.extend([1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 38, 0, 0, 0]);
        d.extend([7, 8, 9]);
        let s = parse(&d).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].pixels, [7, 8]);
        assert_eq!(s[1].pixels, [9]);
    }

    #[test]
    fn generated_placeholder_font_parses() {
        let Some(root) = std::env::var_os("OPENGOC_TEST_SOUND_PACK") else { return };
        let data = std::fs::read(std::path::Path::new(&root).join("Graphics/TextFont.spr")).unwrap();
        let sprites = parse(&data).unwrap();
        assert_eq!(sprites.len(), 256);
        assert!(sprites.iter().all(|s| s.w == 1 && s.h == 1 && s.pixels == [1]));
    }

    #[test]
    fn rejects_truncated_table() {
        assert!(parse(&[5, 0, 0, 0, 1]).is_err());
    }

    /// Every bank in the install parses, and sprites are packed back to back exactly as the spec says.
    #[test]
    fn all_game_banks_are_packed() {
        let Some(g) = crate::test_game_dir() else { return };
        let mut files = 0;
        let mut stack = vec![g.path("Graphics")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("spr")) {
                    let d = std::fs::read(&p).unwrap();
                    let sprites = parse(&d).unwrap();
                    let total: usize = sprites.iter().map(|s| s.pixels.len()).sum();
                    assert_eq!(4 + 16 * sprites.len() + total, d.len(), "{}", p.display());
                    files += 1;
                }
            }
        }
        assert_eq!(files, 260);
    }
}
