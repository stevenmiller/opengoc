// SPDX-License-Identifier: GPL-3.0-or-later
//! `crime.txt` (crime/order types) and `Business Suspicion.txt`, both read inline by the new-game setup
//! `0x650EE0`. Spec: `docs/formats/tables.md`.

use super::u8_;
use crate::xtx::TextReader;
use crate::Result;

/// One crime / order type (0x20-byte record at game `+0x16F8 + i * 0x20`, reader `0x4A5290`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrimeType {
    /// `+0x00` order times (12000 = all week).
    pub order_time: i32,
    /// `+0x04` manpower.
    pub manpower: i32,
    /// `+0x08` max manpower.
    pub max_manpower: i32,
    /// `+0x0C` suspicion.
    pub suspicion: u8,
    /// `+0x0D` sentence.
    pub sentence: u8,
    /// `+0x0F` investigation.
    pub investigation: u8,
    /// `+0x10` risk (public).
    pub risk_public: u8,
    /// `+0x11` risk (private).
    pub risk_private: u8,
    /// `+0x1C` AI priority.
    pub ai_priority: u8,
    /// Pointer `+0x14`: crime string (order name).
    pub name: String,
    /// Pointer `+0x18`: newspaper crime string ("0" = none).
    pub newspaper: String,
}

impl CrimeType {
    /// The new-game code reads exactly 61 (0x3D) records; text after the last one is never read (the shipped
    /// file ends with an extra `handling stolen goods` column on the `fencing` line).
    pub const COUNT: usize = 61;

    pub fn parse(r: &mut TextReader) -> Result<CrimeType> {
        Ok(CrimeType {
            order_time: r.int()?,
            manpower: r.int()?,
            max_manpower: r.int()?,
            suspicion: u8_(r)?,
            sentence: u8_(r)?,
            investigation: u8_(r)?,
            risk_public: u8_(r)?,
            risk_private: u8_(r)?,
            ai_priority: u8_(r)?,
            name: r.string()?,
            newspaper: r.string()?,
        })
    }

    pub fn parse_all(data: &[u8]) -> Result<Vec<CrimeType>> {
        let mut r = TextReader::new(data);
        (0..Self::COUNT).map(|_| Self::parse(&mut r)).collect()
    }
}

/// `Business Suspicion.txt`: 150 rows × 15 bytes at game `+0x25F8` (0x8CA bytes), read with `read_byte`.
/// Row = legal business (commercial then industrial, as in `economics.txt`), column = illegal business type
/// (as in `illegal economics.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessSuspicion {
    pub rows: Vec<[u8; 15]>,
}

impl BusinessSuspicion {
    pub const ROWS: usize = 150;
    pub const COLS: usize = 15;

    pub fn parse(data: &[u8]) -> Result<BusinessSuspicion> {
        let mut r = TextReader::new(data);
        let mut rows = Vec::with_capacity(Self::ROWS);
        for _ in 0..Self::ROWS {
            let mut row = [0u8; 15];
            for v in row.iter_mut() {
                *v = u8_(&mut r)?;
            }
            rows.push(row);
        }
        Ok(BusinessSuspicion { rows })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    #[test]
    fn crime_and_suspicion() {
        let Some(g) = crate::test_game_dir() else { return };
        let c = CrimeType::parse_all(&load(&g, files::CRIME).unwrap()).unwrap();
        assert!(c[0].order_time > 0 && c[0].manpower > 0 && c[0].max_manpower >= c[0].manpower);
        assert!(!c[0].name.is_empty() && c[0].newspaper == "0");
        assert!(!c[60].name.is_empty());
        let b = BusinessSuspicion::parse(&load(&g, files::BUSINESS_SUSPICION).unwrap()).unwrap();
        assert!(b.rows.iter().all(|row| row.len() == 15));
    }
}
