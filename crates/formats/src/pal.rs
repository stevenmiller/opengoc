// SPDX-License-Identifier: GPL-3.0-or-later
//! `Graphics/game.pal`: Paint Shop Pro JASC-PAL text palette (docs/formats/spr.md).

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette(pub Vec<Rgb>);

impl Palette {
    pub fn parse_jasc(text: &str) -> Result<Palette> {
        let mut words = text.split_ascii_whitespace();
        if words.next() != Some("JASC-PAL") {
            return Err(Error::Invalid("palette: missing JASC-PAL header".into()));
        }
        let _version = words.next();
        let n: usize = words
            .next()
            .and_then(|w| w.parse().ok())
            .ok_or_else(|| Error::Invalid("palette: bad colour count".into()))?;
        let mut v = Vec::with_capacity(n);
        for i in 0..n {
            let mut c = [0u8; 3];
            for x in &mut c {
                *x = words
                    .next()
                    .and_then(|w| w.parse().ok())
                    .ok_or_else(|| Error::Invalid(format!("palette: bad entry {i}")))?;
            }
            v.push(Rgb { r: c[0], g: c[1], b: c[2] });
        }
        Ok(Palette(v))
    }

    pub fn get(&self, i: u8) -> Rgb {
        self.0.get(i as usize).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_small_palette() {
        let p = Palette::parse_jasc("JASC-PAL\r\n0100\r\n2\r\n0 0 0\r\n255 128 1\r\n").unwrap();
        assert_eq!(p.0, vec![Rgb { r: 0, g: 0, b: 0 }, Rgb { r: 255, g: 128, b: 1 }]);
    }

    #[test]
    fn game_palette_has_256_colours() {
        let Some(g) = crate::test_game_dir() else { return };
        let text = String::from_utf8(g.read("Graphics/game.pal").unwrap()).unwrap();
        assert_eq!(Palette::parse_jasc(&text).unwrap().0.len(), 256);
    }
}
