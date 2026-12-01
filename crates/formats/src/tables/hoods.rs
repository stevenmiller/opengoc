// SPDX-License-Identifier: GPL-3.0-or-later
//! `Hoods.txt` (predefined hoods) and `Character Generation.txt` (random hood types), both loaded by the
//! new-game setup `0x650EE0`. Spec: `docs/formats/tables.md`; the skill-order story is BUGS.md G1.

use super::u8_;
use crate::xtx::TextReader;
use crate::Result;

/// Skill names in the order of the game's skill slots (person byte `+0xAC + slot`, hood record `+0x02 + slot`).
pub const SKILL_SLOTS: [&str; 10] =
    ["Arson", "Fists", "Driving", "Business", "Stealth", "Explosives", "Intimidation", "Firearms", "Knives", "Organisation"];

/// `Hoods.txt` lists the skills as Organisation, Business, Firearms, Fists, Knives, Arson, Explosives,
/// Intimidation, Driving, Stealth; the reader `0x6A23A0` stores file row `i` into slot `HOODS_FILE_ROW_SLOT[i]`.
pub const HOODS_FILE_ROW_SLOT: [usize; 10] = [9, 3, 7, 1, 8, 0, 5, 6, 2, 4];

/// One predefined hood (0x16-byte record; count at game `+0x25E0`, array pointer at `+0x25E4`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hood {
    /// `+0x15`
    pub gender: u8,
    /// `+0x01`
    pub intelligence: u8,
    /// `+0x02..+0x0B`, in slot order ([`SKILL_SLOTS`]).
    pub skills: [u8; 10],
    /// `+0x0C` ethnic group (0-14).
    pub ethnic_group: u8,
    /// `+0x0D` first name index.
    pub first_name: u8,
    /// `+0x0E` second name index.
    pub second_name: u8,
    /// `+0x0F` nickname index.
    pub nickname: u8,
    /// `+0x10` head index (≤ 63).
    pub head: u8,
    /// `+0x11` hair (≤ 3).
    pub hair: u8,
    /// `+0x12` eyes (≤ 7).
    pub eyes: u8,
    /// `+0x13` nose (≤ 1).
    pub nose: u8,
    /// `+0x14` mouth (≤ 7).
    pub mouth: u8,
}

impl Hood {
    pub fn parse(r: &mut TextReader) -> Result<Hood> {
        let mut h = Hood { gender: u8_(r)?, intelligence: u8_(r)?, ..Default::default() };
        for slot in HOODS_FILE_ROW_SLOT {
            h.skills[slot] = u8_(r)?;
        }
        h.ethnic_group = u8_(r)?;
        h.first_name = u8_(r)?;
        h.second_name = u8_(r)?;
        h.nickname = u8_(r)?;
        h.head = u8_(r)?;
        h.hair = u8_(r)?;
        h.eyes = u8_(r)?;
        h.nose = u8_(r)?;
        h.mouth = u8_(r)?;
        Ok(h)
    }

    /// Count (`read_int`) then that many hoods.
    pub fn parse_all(data: &[u8]) -> Result<Vec<Hood>> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        (0..n.max(0)).map(|_| Self::parse(&mut r)).collect()
    }
}

/// One random hood type (0x5C-byte record, loader `0x4F27D0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoodType {
    /// `+0x00` weighting.
    pub weight: i32,
    /// `+0x04` intelligence min.
    pub intelligence_min: i32,
    /// `+0x08` intelligence range (value = min + rand() % range).
    pub intelligence_range: i32,
    /// `+0x0C + 4i`: minimum of skill row `i`; row `i` goes to skill slot `i` ([`SKILL_SLOTS`]), whatever the
    /// file's comments say (BUGS.md G1).
    pub skill_min: [i32; 10],
    /// `+0x34 + 4i`: range of skill row `i`.
    pub skill_range: [i32; 10],
}

/// `Character Generation.txt` (object game `+0x86EC`): `+0x00` sum of weights, `+0x04` count, `+0x08` array.
/// Each skill row is read as `min range` (interleaved).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterGeneration {
    /// Computed by the loader (sum of all weights).
    pub total_weight: i32,
    pub types: Vec<HoodType>,
}

impl CharacterGeneration {
    pub fn parse(data: &[u8]) -> Result<CharacterGeneration> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        let mut types = Vec::new();
        let mut total_weight = 0i32;
        for _ in 0..n.max(0) {
            let mut t =
                HoodType { weight: r.int()?, intelligence_min: r.int()?, intelligence_range: r.int()?, ..Default::default() };
            for i in 0..10 {
                t.skill_min[i] = r.int()?;
                t.skill_range[i] = r.int()?;
            }
            total_weight = total_weight.wrapping_add(t.weight);
            types.push(t);
        }
        Ok(CharacterGeneration { total_weight, types })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    #[test]
    fn hoods() {
        let Some(g) = crate::test_game_dir() else { return };
        let h = Hood::parse_all(&load(&g, files::HOODS).unwrap()).unwrap();
        assert_eq!(h.len(), 40);
        // no.1 Ian "lucky" livingstone
        assert_eq!((h[0].gender, h[0].intelligence, h[0].skills), (0, 255, [63; 10]));
        assert_eq!((h[0].ethnic_group, h[0].nickname, h[0].head), (14, 92, 60));
        // every file row lands in the slot of the same name
        let d = load(&g, files::HOODS).unwrap();
        let text = String::from_utf8_lossy(&d);
        assert!(text.contains("# Organisation"));
        assert_eq!(SKILL_SLOTS[HOODS_FILE_ROW_SLOT[0]], "Organisation");
        assert_eq!(SKILL_SLOTS[HOODS_FILE_ROW_SLOT[5]], "Arson");
    }

    #[test]
    fn character_generation() {
        let Some(g) = crate::test_game_dir() else { return };
        let c = CharacterGeneration::parse(&load(&g, files::CHARACTER_GENERATION).unwrap()).unwrap();
        assert_eq!(c.types.len(), 18);
        let t = &c.types[0]; // emulator log: 25, 64, 64, then min 0 / range 40 pairs
        assert_eq!((t.weight, t.intelligence_min, t.intelligence_range), (25, 64, 64));
        assert_eq!((t.skill_min[0], t.skill_range[0]), (0, 40));
        assert_eq!(c.types[17].skill_range[9], 32); // last value read (record +0x5C)
        assert_eq!(c.total_weight, c.types.iter().map(|t| t.weight).sum::<i32>());
    }
}
