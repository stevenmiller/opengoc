// SPDX-License-Identifier: GPL-3.0-or-later
//! 8-bit uncompressed Windows BMP (all 72 game bitmaps; the game's own reader is `CBMP`, strings at 0x79C5CC:
//! our own texts for a missing file, a bad header and a wrong palette size).

use crate::pal::{Palette, Rgb};
use crate::{Error, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bmp {
    pub w: usize,
    pub h: usize,
    /// The bitmap's own palette.
    pub palette: Palette,
    /// `w*h` palette indices, top row first.
    pub pixels: Vec<u8>,
}

pub fn parse(data: &[u8]) -> Result<Bmp> {
    let r = Reader::new(data, "bmp");
    if r.bytes(0, 2)? != b"BM" {
        return Err(Error::Invalid("not a bitmap file".into()));
    }
    let off = r.u32(10)? as usize;
    let hsz = r.u32(14)? as usize;
    let w = r.u32(18)? as i32;
    let h = r.u32(22)? as i32;
    let bpp = r.i16(28)?;
    let comp = r.u32(30)?;
    if bpp != 8 || comp != 0 || w <= 0 || h == 0 {
        return Err(Error::Invalid(format!("bmp: unsupported {w}x{h}, {bpp} bpp, compression {comp}")));
    }
    let ncol = match r.u32(46)? {
        0 => 256,
        n => n as usize,
    };
    let pal = r.bytes(14 + hsz, 4 * ncol)?;
    let palette = Palette(pal.chunks_exact(4).map(|c| Rgb { r: c[2], g: c[1], b: c[0] }).collect());
    let (w, rows) = (w as usize, h.unsigned_abs() as usize);
    let stride = (w + 3) & !3;
    let mut pixels = Vec::with_capacity(w * rows);
    for y in 0..rows {
        // positive height: rows stored bottom-up
        let src = if h > 0 { rows - 1 - y } else { y };
        pixels.extend_from_slice(r.bytes(off + src * stride, w)?);
    }
    Ok(Bmp { w, h: rows, palette, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_screen() {
        let Some(g) = crate::test_game_dir() else { return };
        let b = parse(&g.read("Graphics/Menu/Main Menu.bmp").unwrap()).unwrap();
        assert_eq!((b.w, b.h, b.palette.0.len(), b.pixels.len()), (640, 480, 256, 640 * 480));
    }
}
