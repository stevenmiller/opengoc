// SPDX-License-Identifier: GPL-3.0-or-later
//! `Hoods.txt` (predefined hoods) and `Character Generation.txt` (random hood types), both loaded by the
//! new-game setup `0x650EE0`. Spec: `docs/formats/tables.md`; the skill-order story is BUGS.md G1.

use super::{invalid, u8_};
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
#[derive(canonical::Encode)]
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

impl Hood {
    /// Predefined hoods a pack-supplied `HOODS` may have: 1 to 40 (the saved game keeps one used byte per record
    /// and holds 40; the weekly refill picks a record by index, so more could never be marked used).
    pub const PACK_MAX: usize = 40;
    pub const PACK_MAX_SKILL: i32 = 63;

    /// Strict parse of a pack-supplied `HOODS` (the syntax of [`Hood::parse_all`]; errors name the hood and the
    /// field): 1 to [`Self::PACK_MAX`] records, gender 0 or 1, intelligence 0 to 255, skills 0 to 63, ethnic group
    /// 0 to 14 (the 15 name groups), name and nickname indices 0 to 255 (a byte; the cross-check against the name
    /// lists is [`Hood::check_names`]), head 0 to 63, hair 0 to 3, eyes 0 to 7, nose 0 to 1, mouth 0 to 7, nothing
    /// after the last record.
    pub fn parse_pack_all(data: &[u8]) -> Result<Vec<Hood>> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        if !(1..=Self::PACK_MAX as i32).contains(&n) {
            return invalid(format!("hoods table has {n} records, expected 1 to {}", Self::PACK_MAX));
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut cell = |name: &str, max: i32| -> Result<u8> {
                let v = r.int()?;
                if !(0..=max).contains(&v) {
                    return invalid(format!("hood {i}: {name} is {v}, expected 0 to {max}"));
                }
                Ok(v as u8)
            };
            let mut h = Hood { gender: cell("sex id", 1)?, intelligence: cell("intellect", 255)?, ..Default::default() };
            for (row, slot) in HOODS_FILE_ROW_SLOT.into_iter().enumerate() {
                h.skills[slot] = cell(&format!("skill row {row} ({})", SKILL_SLOTS[slot]), Self::PACK_MAX_SKILL)?;
            }
            h.ethnic_group = cell("group id", 14)?;
            h.first_name = cell("given-name id", 255)?;
            h.second_name = cell("second name index", 255)?;
            h.nickname = cell("nickname index", 255)?;
            h.head = cell("head", 63)?;
            h.hair = cell("hair", 3)?;
            h.eyes = cell("eyes", 7)?;
            h.nose = cell("nose", 1)?;
            h.mouth = cell("mouth", 7)?;
            out.push(h);
        }
        if !r.only_blanks_left() {
            return invalid("hoods table has data after its last record".into());
        }
        Ok(out)
    }

    /// Whether every name index of `hoods` exists in `names` (first name in the list of the hood's sex, surname in
    /// the group's surnames, nickname in the nickname list). Errors name the hood.
    pub fn check_names(hoods: &[Hood], names: &crate::names::Names) -> Result<()> {
        for (i, h) in hoods.iter().enumerate() {
            let Some(group) = names.groups.get(usize::from(h.ethnic_group)) else {
                return invalid(format!("hood {i}: ethnic group {} has no name group ({} groups)", h.ethnic_group, names.groups.len()));
            };
            let firsts = &group.lists[usize::from(h.gender & 1)];
            if usize::from(h.first_name) >= firsts.len() {
                return invalid(format!("hood {i}: first name index {} but group {} has {} first names for that sex", h.first_name, h.ethnic_group, firsts.len()));
            }
            if usize::from(h.second_name) >= group.lists[2].len() {
                return invalid(format!("hood {i}: surname index {} but group {} has {} surnames", h.second_name, h.ethnic_group, group.lists[2].len()));
            }
            if usize::from(h.nickname) >= names.nicknames.len() {
                return invalid(format!("hood {i}: nickname index {} but there are {} nicknames", h.nickname, names.nicknames.len()));
            }
        }
        Ok(())
    }
}

/// One random hood type (0x5C-byte record, loader `0x4F27D0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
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
#[derive(canonical::Encode)]
pub struct CharacterGeneration {
    /// Computed by the loader (sum of all weights).
    pub total_weight: i32,
    pub types: Vec<HoodType>,
    /// Fully labelled, display-order legacy source. Overrides and packs never qualify.
    pub g1_available: bool,
}

impl CharacterGeneration {
    pub(super) fn for_game(data: &[u8], legacy_source: bool) -> Result<Self> {
        let mut table = Self::parse(data)?;
        table.g1_available = legacy_source && table.has_legacy_rows(data);
        Ok(table)
    }

    // Only the fully labelled display-order layout is known to need this.
    // Validate the whole file before changing even one type.
    fn has_legacy_rows(&self, data: &[u8]) -> bool {
        let text = String::from_utf8_lossy(data);
        let mut rows = text.lines().filter_map(|line| {
            let (values, label) = line.split_once('#')?;
            let mut cells = values.split_whitespace();
            cells.next()?.parse::<i32>().ok()?;
            cells.next()?.parse::<i32>().ok()?;
            cells.next().is_none().then_some(label.trim())
        });
        for _ in &self.types {
            if !rows.next().is_some_and(|s| s.eq_ignore_ascii_case("intelligence")) {
                return false;
            }
            for slot in HOODS_FILE_ROW_SLOT {
                if !rows.next().is_some_and(|s| s.eq_ignore_ascii_case(SKILL_SLOTS[slot])) {
                    return false;
                }
            }
        }
        rows.next().is_none()
    }

    /// Apply G1 once to a private copy, never to the install table shared between sessions.
    pub fn align_legacy_rows(&mut self) {
        if !self.g1_available {
            return;
        }
        self.g1_available = false;
        for t in &mut self.types {
            let (mins, ranges) = (t.skill_min, t.skill_range);
            for (i, slot) in HOODS_FILE_ROW_SLOT.into_iter().enumerate() {
                t.skill_min[slot] = mins[i];
                t.skill_range[slot] = ranges[i];
            }
        }
    }

    /// Only the known 18-type layout has the type ids used by Game Rules.
    pub fn supports_mix(&self) -> bool {
        self.g1_available && self.types.len() == 18
    }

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
        Ok(CharacterGeneration { total_weight, types, g1_available: false })
    }

    /// Types a pack-supplied `CHARACTER_GENERATION` has: 17 to 64. The new-city start picks types 5, 6, 7, 9, 10 and
    /// 16 by index, so index 16 must exist.
    pub const PACK_MIN_TYPES: usize = 17;
    pub const PACK_MAX_TYPES: usize = 64;
    pub const PACK_MAX_WEIGHT: i32 = 1000;
    pub const PACK_MAX_SKILL: i32 = 63;

    /// Strict parse of a pack-supplied `CHARACTER_GENERATION` (the syntax of [`CharacterGeneration::parse`]; errors
    /// name the type and the field): [`Self::PACK_MIN_TYPES`] to [`Self::PACK_MAX_TYPES`] types; weight 1 to
    /// [`Self::PACK_MAX_WEIGHT`] (a total of 0 divides by zero); intelligence `min + rand % range` with min 0 to
    /// 255, range at least 1 (range 0 divides by zero) and the largest value `min + range - 1` at most 255; the same
    /// per skill row with the largest value at most [`Self::PACK_MAX_SKILL`] (the skill scale); nothing after the
    /// last cell.
    pub fn parse_pack(data: &[u8]) -> Result<CharacterGeneration> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        if !(Self::PACK_MIN_TYPES as i32..=Self::PACK_MAX_TYPES as i32).contains(&n) {
            return invalid(format!("character generation has {n} types, expected {} to {}", Self::PACK_MIN_TYPES, Self::PACK_MAX_TYPES));
        }
        let mut types = Vec::with_capacity(n as usize);
        let mut total_weight = 0i32;
        for i in 0..n {
            let weight = r.int()?;
            if !(1..=Self::PACK_MAX_WEIGHT).contains(&weight) {
                return invalid(format!("character generation type {i}: weight is {weight}, expected 1 to {}", Self::PACK_MAX_WEIGHT));
            }
            let mut pair = |name: &str, max: i32| -> Result<(i32, i32)> {
                let (min, range) = (r.int()?, r.int()?);
                if !(0..=max).contains(&min) || range < 1 || i64::from(min) + i64::from(range) - 1 > i64::from(max) {
                    return invalid(format!("character generation type {i}: {name} is min {min} range {range}, expected min 0 and range 1 or more with min + range - 1 at most {max}"));
                }
                Ok((min, range))
            };
            let mut t = HoodType { weight, ..Default::default() };
            (t.intelligence_min, t.intelligence_range) = pair("intellect", 255)?;
            for row in 0..10 {
                (t.skill_min[row], t.skill_range[row]) = pair(&format!("skill row {row} ({})", SKILL_SLOTS[row]), Self::PACK_MAX_SKILL)?;
            }
            total_weight += weight;
            types.push(t);
        }
        if !r.only_blanks_left() {
            return invalid("character generation has data after its last cell".into());
        }
        Ok(CharacterGeneration { total_weight, types, g1_available: false })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    fn hood_line(f: &dyn Fn(usize, i32) -> i32) -> String {
        // gender, intelligence, ten skills, group, first, surname, nickname, head, hair, eyes, nose, mouth
        let mut base = vec![1, 100];
        base.extend(20..30);
        base.extend([3, 4, 5, 6, 7, 2, 3, 1, 4]);
        base.iter().enumerate().map(|(i, &v)| f(i, v).to_string()).collect::<Vec<_>>().join(" ") + "\n"
    }

    #[test]
    fn pack_hoods_accept_a_valid_table_and_reject_each_fault() {
        let good = "2\n".to_string() + &hood_line(&|_, v| v).repeat(2);
        let h = Hood::parse_pack_all(good.as_bytes()).unwrap();
        assert_eq!(h.len(), 2);
        // the file's skill rows land in their slots, as the lenient parser does
        assert_eq!((h[0].gender, h[0].intelligence, h[0].skills[9], h[0].skills[3]), (1, 100, 20, 21));
        assert_eq!((h[0].ethnic_group, h[0].first_name, h[0].second_name, h[0].nickname, h[0].head, h[0].mouth), (3, 4, 5, 6, 7, 4));
        assert_eq!(Hood::parse_all(good.as_bytes()).unwrap(), h);
        let err = |t: String| Hood::parse_pack_all(t.as_bytes()).unwrap_err().to_string();
        let fault = |field: usize, v: i32| err("2\n".to_string() + &hood_line(&|i, d| if i == field { v } else { d }) + &hood_line(&|_, d| d));
        assert!(fault(0, 2).contains("hood 0: sex id is 2"));
        assert!(fault(1, 256).contains("intellect is 256"));
        assert!(fault(2, 64).contains("skill row 0 (Organisation) is 64"));
        assert!(fault(11, -1).contains("skill row 9 (Stealth) is -1"));
        assert!(fault(12, 15).contains("group id is 15"));
        assert!(fault(16, 64).contains("head is 64"));
        assert!(fault(17, 4).contains("hair is 4"));
        assert!(fault(18, 8).contains("eyes is 8"));
        assert!(fault(19, 2).contains("nose is 2"));
        assert!(fault(20, 8).contains("mouth is 8"));
        assert!(err("0\n".into()).contains("0 records"));
        assert!(err("41\n".into()).contains("41 records"));
        assert!(err(good.clone() + "5\n").contains("after its last record"));
        assert!(err("2\n".to_string() + &hood_line(&|_, d| d)).contains("expected a number"));
        let forty = "40\n".to_string() + &hood_line(&|_, v| v).repeat(40);
        assert_eq!(Hood::parse_pack_all(forty.as_bytes()).unwrap().len(), 40);
    }

    #[test]
    fn pack_hood_name_indices_must_exist() {
        let names = |firsts: usize, lasts: usize, nicks: usize| {
            let list = |n: usize| (0..n).map(|i| format!("N{i}")).collect::<Vec<_>>();
            crate::names::Names { groups: (0..15).map(|_| crate::names::NameGroup { lists: [list(firsts), list(firsts), list(lasts)] }).collect(), nicknames: list(nicks) }
        };
        let hoods = Hood::parse_pack_all(("1\n".to_string() + &hood_line(&|_, v| v)).as_bytes()).unwrap(); // 4, 5, 6
        assert!(Hood::check_names(&hoods, &names(5, 6, 7)).is_ok());
        assert!(Hood::check_names(&hoods, &names(4, 6, 7)).unwrap_err().to_string().contains("first name index 4 but group 3 has 4"));
        assert!(Hood::check_names(&hoods, &names(5, 5, 7)).unwrap_err().to_string().contains("surname index 5 but group 3 has 5"));
        assert!(Hood::check_names(&hoods, &names(5, 6, 6)).unwrap_err().to_string().contains("nickname index 6 but there are 6"));
        let mut few = names(5, 6, 7);
        few.groups.truncate(3);
        assert!(Hood::check_names(&hoods, &few).unwrap_err().to_string().contains("ethnic group 3 has no name group"));
    }

    fn cg_text(types: usize, f: &dyn Fn(usize, usize, i32) -> i32) -> String {
        // per type: weight, intelligence min / range, ten skill rows; `f(type, field, default)`
        let mut t = format!("{types}\n");
        for i in 0..types {
            t += &format!("{} {} {}\n", f(i, 0, 10), f(i, 1, 32), f(i, 2, 64));
            for j in 0..10 {
                t += &format!("{} {}\n", f(i, 3 + 2 * j, 5), f(i, 4 + 2 * j, 20));
            }
        }
        t
    }

    #[test]
    fn pack_character_generation_accepts_a_valid_table_and_rejects_each_fault() {
        let good = cg_text(17, &|_, _, d| d);
        let c = CharacterGeneration::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((c.types.len(), c.total_weight, c.types[16].skill_range[9]), (17, 170, 20));
        assert_eq!(CharacterGeneration::parse(good.as_bytes()).unwrap().total_weight, c.total_weight);
        let err = |t: String| CharacterGeneration::parse_pack(t.as_bytes()).unwrap_err().to_string();
        let fault = |field: usize, v: i32| err(cg_text(17, &|i, f, d| if (i, f) == (4, field) { v } else { d }));
        assert!(fault(0, 0).contains("type 4: weight is 0"));
        assert!(fault(0, 1001).contains("weight is 1001"));
        assert!(fault(2, 0).contains("type 4: intellect is min 32 range 0"));
        assert!(fault(1, 200).contains("intellect is min 200 range 64"));
        assert!(fault(1, -1).contains("intellect is min -1"));
        assert!(fault(4, 0).contains("skill row 0 (Arson) is min 5 range 0"));
        assert!(fault(3, 50).contains("skill row 0 (Arson) is min 50 range 20"));
        assert!(fault(22, 60).contains("skill row 9 (Organisation) is min 5 range 60"));
        assert!(fault(22, i32::MAX).contains("skill row 9"));
        assert!(err(cg_text(16, &|_, _, d| d)).contains("16 types"));
        assert!(err(cg_text(65, &|_, _, d| d)).contains("65 types"));
        assert!(err(good.clone() + "1\n").contains("after its last cell"));
        assert!(err(good[..good.len() - 3].to_string()).contains("expected a number"));
        // the largest allowed values are accepted
        assert!(CharacterGeneration::parse_pack(cg_text(17, &|_, f, d| match f { 1 => 0, 2 => 256, 3 | 5 | 7 | 9 | 11 | 13 | 15 | 17 | 19 | 21 => 0, 4 | 6 | 8 | 10 | 12 | 14 | 16 | 18 | 20 | 22 => 64, _ => d }).as_bytes()).is_ok());
    }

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

#[test]
fn g1_aligns_only_complete_legacy_tables() {
    let make = |order: [usize; 10]| {
        let mut text = String::from("1\n1\n3 4 # intelligence\n");
        for (i, slot) in order.into_iter().enumerate() {
            text.push_str(&format!("{} {} # {}\n", i, i + 1, SKILL_SLOTS[slot]));
        }
        text
    };
    let legacy = make(HOODS_FILE_ROW_SLOT);
    assert!(!CharacterGeneration::for_game(legacy.as_bytes(), false).unwrap().g1_available);
    let mut table = CharacterGeneration::for_game(legacy.as_bytes(), true).unwrap();
    assert_eq!(table.types[0].skill_min[0], 0);
    table.align_legacy_rows();
    assert_eq!(table.types[0].intelligence_min, 3);
    for (i, slot) in HOODS_FILE_ROW_SLOT.into_iter().enumerate() {
        assert_eq!(table.types[0].skill_min[slot], i as i32);
        assert_eq!(table.types[0].skill_range[slot], i as i32 + 1);
    }
    for text in [make(std::array::from_fn(|i| i)), legacy.replace("Stealth", "unknown")] {
        let mut table = CharacterGeneration::for_game(text.as_bytes(), true).unwrap();
        let before = table.clone();
        table.align_legacy_rows();
        assert_eq!(table, before);
    }
}
