// SPDX-License-Identifier: GPL-3.0-or-later
//! `crime.txt` (crime/order types) and `Business Suspicion.txt`, both read inline by the new-game setup
//! `0x650EE0`. Spec: `docs/formats/tables.md`.

use super::{invalid, u8_};
use crate::xtx::TextReader;
use crate::Result;

/// One crime / order type (0x20-byte record at game `+0x16F8 + i * 0x20`, reader `0x4A5290`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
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

/// Limits of a pack-supplied `CRIME` (docs/status/stage5-step4.md): the pack's own, for an invented table.
impl CrimeType {
    /// Order times run 1 to this (the week the AI plans in; the AI treats 12000 as "all week").
    pub const PACK_MAX_TIME: i32 = 12000;
    /// Longest crime or newspaper string: the original's headline and log layouts are only known to work with short ones.
    pub const PACK_MAX_TEXT: usize = 31;

    fn pack_text(what: &str, i: usize, s: &str) -> Result<()> {
        let ok = (1..=Self::PACK_MAX_TEXT).contains(&s.len())
            && s.bytes().all(|b| (0x20..0x7F).contains(&b))
            && !s.starts_with([' ', '#'])
            && !s.ends_with(' ');
        if !ok {
            return invalid(format!(
                "crime record {i}: the {what} string is not 1 to {} printable ASCII characters (no leading space or `#`, no trailing space)",
                Self::PACK_MAX_TEXT
            ));
        }
        Ok(())
    }

    /// Strict parse of a pack-supplied `CRIME`: exactly [`COUNT`] records in the table syntax, every number in its
    /// field's range (no wrapping to a byte), order time 1 to [`PACK_MAX_TIME`], manpower 1 to 255 and not above the
    /// maximum manpower (which is at most 255, the AI reads both as bytes), plain short strings, nothing after the
    /// last record. Errors name the record and field.
    pub fn parse_pack_all(data: &[u8]) -> Result<Vec<CrimeType>> {
        let mut r = TextReader::new(data);
        let mut out = Vec::with_capacity(Self::COUNT);
        for i in 0..Self::COUNT {
            let mut num = |what: &str, lo: i32, hi: i32| -> Result<i32> {
                let v = r.int()?;
                if !(lo..=hi).contains(&v) {
                    return invalid(format!("crime record {i}: {what} is {v}, expected {lo} to {hi}"));
                }
                Ok(v)
            };
            let order_time = num("order_time", 1, Self::PACK_MAX_TIME)?;
            let manpower = num("manpower_min", 1, 255)?;
            let max_manpower = num("manpower_max", manpower, 255)?;
            let mut bytes = [0u8; 6];
            for (b, what) in bytes.iter_mut().zip(["suspicion_byte", "sentence_byte", "investigation_byte", "risk_public", "risk_private", "ai_priority"]) {
                *b = num(what, 0, 255)? as u8;
            }
            let name = r.string()?;
            Self::pack_text("crime", i, &name)?;
            let newspaper = r.string()?;
            Self::pack_text("paper_text", i, &newspaper)?;
            out.push(CrimeType {
                order_time,
                manpower,
                max_manpower,
                suspicion: bytes[0],
                sentence: bytes[1],
                investigation: bytes[2],
                risk_public: bytes[3],
                risk_private: bytes[4],
                ai_priority: bytes[5],
                name,
                newspaper,
            });
        }
        if !r.only_blanks_left() {
            return invalid("crime has data after its last record".into());
        }
        Ok(out)
    }
}

/// `Business Suspicion.txt`: 150 rows × 15 bytes at game `+0x25F8` (0x8CA bytes), read with `read_byte`.
/// Row = legal business (commercial then industrial, as in `economics.txt`), column = illegal business type
/// (as in `illegal economics.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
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

    /// Highest value a pack-supplied cell may have. The reset rule that reads the table (sim
    /// `illegal_suspicion::reset_value`) acts on 0, 1 and 2 only; a larger value leaves the byte unchanged.
    pub const PACK_MAX: u8 = 2;

    /// Strict parse of a pack-supplied `BUSINESS_SUSPICION`: [`ROWS`] × [`COLS`] cells, each 0 to [`PACK_MAX`],
    /// nothing after the last cell. Errors name the row and column.
    pub fn parse_pack(data: &[u8]) -> Result<BusinessSuspicion> {
        let mut r = TextReader::new(data);
        let mut rows = Vec::with_capacity(Self::ROWS);
        for row in 0..Self::ROWS {
            let mut cells = [0u8; 15];
            for (col, v) in cells.iter_mut().enumerate() {
                let x = r.int()?;
                if !(0..=Self::PACK_MAX as i32).contains(&x) {
                    return invalid(format!("business suspicion row {row} column {col} is {x}, expected 0 to {}", Self::PACK_MAX));
                }
                *v = x as u8;
            }
            rows.push(cells);
        }
        if !r.only_blanks_left() {
            return invalid("business suspicion has data after its last cell".into());
        }
        Ok(BusinessSuspicion { rows })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    #[test]
    fn pack_business_suspicion_accepts_a_valid_table_and_rejects_each_fault() {
        let text = |f: &dyn Fn(usize, usize) -> i32| {
            (0..BusinessSuspicion::ROWS).map(|r| (0..BusinessSuspicion::COLS).map(|c| f(r, c).to_string()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n") + "\n"
        };
        let good = text(&|r, c| ((r + c) % 3) as i32);
        let t = BusinessSuspicion::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((t.rows.len(), t.rows[1][1]), (150, 2));
        assert_eq!(BusinessSuspicion::parse(good.as_bytes()).unwrap(), t);
        let err = |s: &str| BusinessSuspicion::parse_pack(s.as_bytes()).unwrap_err().to_string();
        assert!(err(&text(&|r, c| if (r, c) == (7, 4) { 3 } else { 0 })).contains("row 7 column 4 is 3"));
        assert!(err(&text(&|r, c| if (r, c) == (0, 0) { -1 } else { 0 })).contains("row 0 column 0 is -1"));
        assert!(err(&good.lines().take(149).collect::<Vec<_>>().join("\n")).contains("expected a number"));
        assert!(err(&(good.clone() + "1\n")).contains("after its last cell"));
    }

    /// One valid record per index with `f` applied to the text of record 7's line `line`.
    fn crime_text(edit: &dyn Fn(usize, &mut Vec<String>)) -> String {
        (0..CrimeType::COUNT)
            .map(|i| {
                let mut l = vec![format!("{} 2 5 1 2 3 4 5 6", 1000 + i), format!("Order {i}"), "0".to_string()];
                edit(i, &mut l);
                l.join("\n") + "\n"
            })
            .collect()
    }

    #[test]
    fn pack_crime_accepts_a_valid_table_and_rejects_each_fault() {
        let good = crime_text(&|_, _| {});
        let t = CrimeType::parse_pack_all(good.as_bytes()).unwrap();
        assert_eq!((t.len(), t[7].order_time, t[7].manpower, t[7].max_manpower, t[7].ai_priority, t[7].name.as_str(), t[7].newspaper.as_str()), (61, 1007, 2, 5, 6, "Order 7", "0"));
        assert_eq!(CrimeType::parse_all(good.as_bytes()).unwrap(), t);
        let err = |s: &str| CrimeType::parse_pack_all(s.as_bytes()).unwrap_err().to_string();
        let at7 = |n: &'static str| crime_text(&move |i, l| if i == 7 { l[0] = n.to_string() });
        assert!(err(&at7("0 2 5 1 2 3 4 5 6")).contains("record 7: order_time is 0"));
        assert!(err(&at7("12001 2 5 1 2 3 4 5 6")).contains("order_time is 12001"));
        assert!(CrimeType::parse_pack_all(at7("12000 255 255 0 0 0 0 0 0").as_bytes()).is_ok());
        assert!(err(&at7("5 0 5 1 2 3 4 5 6")).contains("manpower_min is 0"));
        assert!(err(&at7("5 3 2 1 2 3 4 5 6")).contains("manpower_max is 2, expected 3 to 255"));
        assert!(err(&at7("5 3 256 1 2 3 4 5 6")).contains("manpower_max is 256"));
        assert!(err(&at7("5 3 4 1 2 300 4 5 6")).contains("investigation_byte is 300"));
        assert!(err(&at7("5 3 4 1 2 3 4 5 -1")).contains("ai_priority is -1"));
        let text = |s: &'static str| crime_text(&move |i, l| if i == 7 { l[1] = s.to_string() });
        assert!(CrimeType::pack_text("crime", 7, "# note").is_err() && CrimeType::pack_text("crime", 7, " lead").is_err());
        assert!(err(&text("A\u{e9}")).contains("record 7: the crime string"));
        assert!(err(&text("Trailing ")).contains("record 7: the crime string"));
        assert!(err(&text("0123456789012345678901234567890X")).contains("the crime string"));
        assert!(err(&crime_text(&|i, l| if i == 7 { l[2] = "Long ".repeat(8) })).contains("record 7: the paper_text string"));
        assert!(err(&good.lines().take(3 * 60).collect::<Vec<_>>().join("\n")).contains("expected"));
        assert!(err(&(good + "1\n")).contains("after its last record"));
    }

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
