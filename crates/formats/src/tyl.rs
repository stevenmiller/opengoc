// SPDX-License-Identifier: GPL-3.0-or-later
//! `.tyl` tile files (docs/formats/tyl.md): raw square 8-bit tiles.

use crate::{Error, Reader, Result};

/// One square tile, `size*size` palette indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub size: usize,
    pub pixels: Vec<u8>,
}

/// Tiles of `size`×`size` with no header (`maptiles.tyl`, `EcoOverlay.tyl`, `mediumroofs.tyl`).
pub fn parse_raw(data: &[u8], size: usize) -> Result<Vec<Tile>> {
    let n = size * size;
    if data.len() % n != 0 {
        return Err(Error::Invalid(format!("tyl: {} bytes is not a multiple of {n}", data.len())));
    }
    Ok(data.chunks_exact(n).map(|p| Tile { size, pixels: p.to_vec() }).collect())
}

/// Tiles preceded by a u32 count (`lowborders.tyl` 32×32, `medborders.tyl` 20×20).
pub fn parse_counted(data: &[u8], size: usize) -> Result<Vec<Tile>> {
    let r = Reader::new(data, "tyl");
    let count = r.u32(0)? as usize;
    let n = size * size;
    (0..count).map(|i| Ok(Tile { size, pixels: r.bytes(4 + i * n, n)?.to_vec() })).collect()
}

/// A `locations.tyl` piece of the street view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationTile {
    pub pixels: Vec<u8>,
    /// Top 3 bits of the first u16 (stored as a byte by the game).
    pub kind: u8,
    /// Low 13 bits of the first u16.
    pub value: u16,
    /// Second u16.
    pub extra: u16,
}

pub fn parse_locations(data: &[u8]) -> Result<Vec<LocationTile>> {
    const REC: usize = 0x404;
    // The game computes the count as size / 0x404 and ignores any remainder.
    Ok(data
        .chunks_exact(REC)
        .map(|c| {
            let a = u16::from_le_bytes([c[0x400], c[0x401]]);
            LocationTile {
                pixels: c[..0x400].to_vec(),
                kind: (a >> 13) as u8,
                value: a & 0x1FFF,
                extra: u16::from_le_bytes([c[0x402], c[0x403]]),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_tiles() {
        let Some(g) = crate::test_game_dir() else { return };
        let m = "Graphics/Map Graphics/";
        assert_eq!(parse_raw(&g.read(&format!("{m}maptiles.tyl")).unwrap(), 32).unwrap().len(), 80);
        assert_eq!(parse_raw(&g.read(&format!("{m}mediumroofs.tyl")).unwrap(), 20).unwrap().len(), 178);
        assert_eq!(parse_counted(&g.read(&format!("{m}lowborders.tyl")).unwrap(), 32).unwrap().len(), 8);
        assert_eq!(parse_counted(&g.read(&format!("{m}medborders.tyl")).unwrap(), 20).unwrap().len(), 13);
        assert_eq!(parse_locations(&g.read(&format!("{m}locations.tyl")).unwrap()).unwrap().len(), 3103);
    }
}
