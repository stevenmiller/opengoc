// SPDX-License-Identifier: GPL-3.0-or-later
//! Text tables: `LastWeekReport.txt` (loader `0x437A50`), the menu lists `Scenario.txt`,
//! `ScenarioMultiplayer.txt`, `Tutorial.txt` (three copies of one loader: `0x647C20`, `0x648070`, `0x648500`)
//! and `DefaultHST.txt` (default Hall of Fame, `0x646FA0`). Spec: `docs/formats/tables.md`.

use super::economics::{pack_num, pack_text};
use super::invalid;
use crate::xtx::TextReader;
use crate::Result;

/// `LastWeekReport.txt`: 13 lines read with `read_string` into a 0x44C-byte object (pointer in global
/// `0x7C0038`); each line is copied to a new string, pointers at `+0x3F4 + 4 * i` (temp buffer `+0x32C`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct LastWeekReport {
    /// the we-failed line, the job-completed line, … `%s` = a person's name.
    pub lines: Vec<String>,
}

impl LastWeekReport {
    pub const COUNT: usize = 13;

    pub fn parse(data: &[u8]) -> Result<LastWeekReport> {
        let mut r = TextReader::new(data);
        Ok(LastWeekReport { lines: (0..Self::COUNT).map(|_| r.string()).collect::<Result<_>>()? })
    }

    /// The lines that carry one `%s`, filled with a person's name by the report card (`organiser::reports::phrase`:
    /// the phrase of results 5 and 11 takes the list person's name, 6 and 7 the entry's person); every other line is
    /// shown as it stands, so a `%s` there would print literally.
    pub const NAME_LINES: [usize; 4] = [5, 6, 7, 11];
    /// Longest line a pack may give (the card rows of the report are short).
    pub const PACK_MAX: usize = 40;

    /// Strict parse of a pack-supplied `LAST_WEEK_REPORT`: exactly 13 lines, each 1 to [`PACK_MAX`] printable ASCII
    /// characters (no leading space or `#`, no trailing space), a single `%s` and no other `%` in the [`NAME_LINES`],
    /// no `%` in the others, nothing after the thirteenth. Errors name the line.
    pub fn parse_pack(data: &[u8]) -> Result<LastWeekReport> {
        let mut r = TextReader::new(data);
        let mut lines = Vec::with_capacity(Self::COUNT);
        for i in 0..Self::COUNT {
            let l = r.string()?;
            pack_text(&format!("last week report line {i}"), &l, Self::PACK_MAX)?;
            let want = usize::from(Self::NAME_LINES.contains(&i));
            if l.matches('%').count() != want || l.matches("%s").count() != want {
                return invalid(format!("last week report line {i} must have {want} `%s` and no other `%`"));
            }
            lines.push(l);
        }
        if !r.only_blanks_left() {
            return invalid("last week report has data after its 13th line".into());
        }
        Ok(LastWeekReport { lines })
    }
}

/// `ReportMessages.txt`: the texts the message log shows (`MessageLog_add`'s makers), one per line, the file's
/// `#` comment lines and blanks skipped as [`TextReader`] does.
///
/// 75 strings in the shipped file. The order is the game's own read order; the simulation indexes it (the log
/// text is not copied into this repo).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct ReportMessages {
    pub lines: Vec<String>,
}

impl ReportMessages {
    /// The lines the simulation shows, by index: police raid, FBI raid, arrested, under attack, kidnapped, fight.
    pub const USED: [usize; 6] = [6, 8, 10, 35, 55, 64];
    /// Fewest lines a pack may give: one past the highest used index.
    pub const PACK_MIN: usize = 65;
    pub const PACK_MAX_LINES: usize = 128;
    pub const PACK_MAX: usize = 60;

    /// Strict parse of a pack-supplied `REPORT_MESSAGES`: [`PACK_MIN`] to [`PACK_MAX_LINES`] lines, each 1 to
    /// [`PACK_MAX`] printable ASCII characters (no leading space or `#`, no trailing space, no `%`: the log prints them
    /// as they are). Errors name the line.
    pub fn parse_pack(data: &[u8]) -> Result<ReportMessages> {
        let mut r = TextReader::new(data);
        let mut lines = Vec::new();
        while !r.only_blanks_left() {
            let l = r.string()?;
            pack_text(&format!("report message line {}", lines.len()), &l, Self::PACK_MAX)?;
            if l.contains('%') {
                return invalid(format!("report message line {} has a `%`: the log shows the text as it is", lines.len()));
            }
            lines.push(l);
            if lines.len() > Self::PACK_MAX_LINES {
                return invalid(format!("report messages has more than {} lines", Self::PACK_MAX_LINES));
            }
        }
        if lines.len() < Self::PACK_MIN {
            return invalid(format!("report messages has {} lines, expected at least {} (the log reads line {})", lines.len(), Self::PACK_MIN, Self::PACK_MIN - 1));
        }
        Ok(ReportMessages { lines })
    }

    /// Every string of the file, in order.
    pub fn parse(data: &[u8]) -> Result<ReportMessages> {
        let mut r = TextReader::new(data);
        let mut lines = Vec::new();
        while !r.at_end() {
            lines.push(r.string()?);
        }
        Ok(ReportMessages { lines })
    }
}

/// One scenario / tutorial menu entry (12-byte node: title, description, file name).
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct MenuEntry {
    pub title: String,
    /// Built like the game: the description lines (read until a line contains `]`) are concatenated, a
    /// leading `[` is dropped from every line, a line ending in `]` loses it and gets no separator, every
    /// other line is followed by one space; finally every `~` becomes a newline.
    pub description: String,
    /// `Scenarios\…` / `Multiplayer Scenarios\…` / `Tutorials\…` file name, e.g. `Scene1.dat`.
    pub file: String,
}

impl MenuEntry {
    /// `count`, then per entry: title line, description lines, file line.
    pub fn parse_all(data: &[u8]) -> Result<Vec<MenuEntry>> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        let mut out = Vec::new();
        for _ in 0..n.max(0) {
            let title = r.string()?;
            let mut lines = Vec::new();
            loop {
                let l = r.string()?;
                let end = l.contains(']');
                lines.push(l);
                if end {
                    break;
                }
            }
            let mut description = String::new();
            for l in &lines {
                let l = l.strip_prefix('[').unwrap_or(l);
                match l.strip_suffix(']') {
                    Some(s) => description.push_str(s),
                    None => {
                        description.push_str(l);
                        description.push(' ');
                    }
                }
            }
            let description = description.replace('~', "\n");
            out.push(MenuEntry { title, description, file: r.string()? });
        }
        Ok(out)
    }
}

/// Limits of a pack-supplied menu list (`SCENARIO`, `SCENARIO_MULTIPLAYER`, `TUTORIAL`; stage 5 step 11).
impl MenuEntry {
    /// Most entries a list may have (the menu shows them in one list box).
    pub const PACK_MAX_ENTRIES: usize = 32;
    pub const PACK_MAX_TITLE: usize = 40;
    pub const PACK_MAX_LINE: usize = 60;
    pub const PACK_MAX_LINES: usize = 8;

    /// Strict parse of a pack-supplied menu list: 0 to [`Self::PACK_MAX_ENTRIES`] entries (0 is an empty menu page), each
    /// a title of 1 to [`Self::PACK_MAX_TITLE`] printable ASCII characters, a description of 1 to [`Self::PACK_MAX_LINES`]
    /// lines of at most [`Self::PACK_MAX_LINE`] characters whose first line starts with `[` and whose last line, and no
    /// other, ends with `]` (the reader joins the lines until one contains `]`), and a file name of 1 to 32 letters,
    /// digits, `-` or `_` followed by `.dat`. Titles and file names are distinct within the list (the front end starts
    /// a scenario by its title or file). Nothing may follow the last entry. A `~` in a description is a line break.
    /// The file names the pack's own scenario file; whether it exists is the start's concern, not the list's.
    pub fn parse_pack_all(data: &[u8]) -> Result<Vec<MenuEntry>> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        if !(0..=Self::PACK_MAX_ENTRIES as i32).contains(&n) {
            return invalid(format!("menu list has {n} entries, expected 0 to {}", Self::PACK_MAX_ENTRIES));
        }
        let (mut titles, mut files) = (Vec::new(), Vec::new());
        for i in 0..n {
            let title = r.string()?;
            pack_text(&format!("menu entry {i} title"), &title, Self::PACK_MAX_TITLE)?;
            if title.contains(['[', ']']) {
                return invalid(format!("menu entry {i} title has a bracket"));
            }
            let mut lines = Vec::new();
            loop {
                let l = r.string()?;
                pack_text(&format!("menu entry {i} description line {}", lines.len()), &l, Self::PACK_MAX_LINE)?;
                let end = l.contains(']');
                lines.push(l);
                if end {
                    break;
                }
                if lines.len() >= Self::PACK_MAX_LINES {
                    return invalid(format!("menu entry {i} description has more than {} lines or no closing `]`", Self::PACK_MAX_LINES));
                }
            }
            let last = lines.len() - 1;
            if !lines[0].starts_with('[') || !lines[last].ends_with(']') || lines[last].matches(']').count() != 1 || lines[..last].iter().any(|l| l.contains(']')) {
                return invalid(format!("menu entry {i} description must start with `[` and end with a single `]` on its last line"));
            }
            let file = r.string()?;
            let stem = file.strip_suffix(".dat").unwrap_or("");
            if !(1..=32).contains(&stem.len()) || !stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                return invalid(format!("menu entry {i} file {file:?} is not 1 to 32 letters, digits, `-` or `_` followed by `.dat`"));
            }
            let (t, f) = (title.to_ascii_lowercase(), file.to_ascii_lowercase());
            if titles.contains(&t) || files.contains(&f) {
                return invalid(format!("menu entry {i} repeats the title or file of an earlier entry"));
            }
            titles.push(t);
            files.push(f);
        }
        if !r.only_blanks_left() {
            return invalid("menu list has data after its last entry".into());
        }
        Self::parse_all(data)
    }
}

/// One entry of `DefaultHST.txt`: the game turns these into the 0x68-byte records of `Data\Hall Of Fame.dat`
/// ([`HallOfFameEntry::record`]) and writes that file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[derive(canonical::Encode)]
pub struct HallOfFameEntry {
    pub first_name: String,
    pub second_name: String,
    pub nickname: String,
    pub score: i32,
    pub territory: i32,
    pub manpower: i32,
    pub money: i32,
    pub kills: i32,
    pub gender: i32,
    pub ethnic_group: i32,
    pub head: i32,
    pub hair: i32,
    pub eyes: i32,
    pub nose: i32,
    pub mouth: i32,
}

impl HallOfFameEntry {
    /// The game builds the records in an 11-record stack buffer: a count above 11 overruns it.
    pub const MAX: usize = 11;

    pub fn parse_all(data: &[u8]) -> Result<Vec<HallOfFameEntry>> {
        let mut r = TextReader::new(data);
        let n = r.int()?;
        let mut out = Vec::new();
        for _ in 0..n.max(0) {
            out.push(HallOfFameEntry {
                first_name: r.string()?,
                second_name: r.string()?,
                nickname: r.string()?,
                score: r.int()?,
                territory: r.int()?,
                manpower: r.int()?,
                money: r.int()?,
                kills: r.int()?,
                gender: r.int()?,
                ethnic_group: r.int()?,
                head: r.int()?,
                hair: r.int()?,
                eyes: r.int()?,
                nose: r.int()?,
                mouth: r.int()?,
            });
        }
        Ok(out)
    }

    /// Longest name of an entry (the record's fields are 14 bytes with a terminator).
    pub const PACK_MAX_NAME: usize = 13;

    /// Strict parse of a pack-supplied `DEFAULT_HST`: a count of 1 to [`MAX`], then per entry three names (1 to 13 ASCII
    /// letters, spaces, apostrophes or hyphens, starting with a letter), the five numbers score, territory, manpower,
    /// money and kills (0 up to 2,000,000,000), and gender 0 or 1, name group 0 to 14, head 0 to 63, hair 0 to 3, eyes 0
    /// to 7, nose 0 or 1, mouth 0 to 7, nothing after the last entry. The scores must not rise down the list (it is a
    /// ranking). Errors name the entry and field.
    pub fn parse_pack_all(data: &[u8]) -> Result<Vec<HallOfFameEntry>> {
        let mut r = TextReader::new(data);
        let n = pack_num(&mut r, "default ranking entries", 1, Self::MAX as i32)?;
        let mut out: Vec<HallOfFameEntry> = Vec::new();
        for i in 0..n {
            let at = |what: &str| format!("default ranking entry {i}: {what}");
            let mut e = HallOfFameEntry::default();
            for (name, what) in [(&mut e.first_name, "given-name field"), (&mut e.second_name, "family-name field"), (&mut e.nickname, "alias field")] {
                *name = r.string()?;
                let ok = (1..=Self::PACK_MAX_NAME).contains(&name.len())
                    && name.starts_with(|c: char| c.is_ascii_alphabetic())
                    && name.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '\'' | '-'))
                    && !name.ends_with(' ');
                if !ok {
                    return invalid(at(&format!("the {what} is not 1 to {} ASCII letters, spaces, apostrophes or hyphens starting with a letter", Self::PACK_MAX_NAME)));
                }
            }
            for (v, what) in [(&mut e.score, "score"), (&mut e.territory, "land_blocks"), (&mut e.manpower, "men_count"), (&mut e.money, "money"), (&mut e.kills, "kills")] {
                *v = pack_num(&mut r, &at(what), 0, 2_000_000_000)?;
            }
            for (v, what, hi) in [
                (&mut e.gender, "gender", 1),
                (&mut e.ethnic_group, "name group", 14),
                (&mut e.head, "head", 63),
                (&mut e.hair, "hair", 3),
                (&mut e.eyes, "eyes", 7),
                (&mut e.nose, "nose", 1),
                (&mut e.mouth, "mouth", 7),
            ] {
                *v = pack_num(&mut r, &at(what), 0, hi)?;
            }
            if let Some(prev) = out.last() {
                if e.score > prev.score {
                    return invalid(at(&format!("the score {} is above the entry before it ({})", e.score, prev.score)));
                }
            }
            out.push(e);
        }
        if !r.only_blanks_left() {
            return invalid("default ranking has data after its last entry".into());
        }
        Ok(out)
    }

    /// The Hall Of Fame record the game builds for entry `index` (`0x646FA0`): ints at `+0x00..+0x10`
    /// (score, territory, manpower, money, kills), names as char[14] at `+0x14`/`+0x22`/`+0x30` (longer names
    /// would run into the next field; truncated here), `+0x40` = gender (7 bits) | 0x80, `+0x41` = ethnic group,
    /// `+0x48` = 30, `+0x4C` = head | hair << 6 | eyes << 8 | nose << 11 | mouth << 12 | 0x8000,
    /// `+0x50` = index, `+0x64` = 1, everything else 0.
    pub fn record(&self, index: u32) -> [u8; 0x68] {
        let mut b = [0u8; 0x68];
        for (i, v) in [self.score, self.territory, self.manpower, self.money, self.kills].iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (off, s) in [(0x14, &self.first_name), (0x22, &self.second_name), (0x30, &self.nickname)] {
            let s = s.as_bytes();
            let n = s.len().min(13);
            b[off..off + n].copy_from_slice(&s[..n]);
        }
        b[0x40] = (self.gender as u8 & 0x7F) | 0x80;
        b[0x41] = self.ethnic_group as u8;
        b[0x48] = 0x1E;
        let face = (self.head as u32 & 0x3F)
            | (self.hair as u32 & 3) << 6
            | (self.eyes as u32 & 7) << 8
            | (self.nose as u32 & 1) << 11
            | (self.mouth as u32 & 7) << 12
            | 0x8000;
        b[0x4C..0x50].copy_from_slice(&face.to_le_bytes());
        b[0x50..0x54].copy_from_slice(&index.to_le_bytes());
        b[0x64] = 1;
        b
    }
}

#[cfg(test)]
mod tests {
    use super::super::{files, load};
    use super::*;

    fn report_text(edit: &dyn Fn(usize, String) -> String) -> String {
        (0..13).map(|i| edit(i, if LastWeekReport::NAME_LINES.contains(&i) { format!("Line {i} %s here") } else { format!("Line {i} here") }) + "\n").collect()
    }

    #[test]
    fn pack_last_week_report_accepts_a_valid_file_and_rejects_each_fault() {
        let good = report_text(&|_, l| l);
        let r = LastWeekReport::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((r.lines.len(), r.lines[5].as_str(), r.lines[4].as_str()), (13, "Line 5 %s here", "Line 4 here"));
        assert_eq!(LastWeekReport::parse(good.as_bytes()).unwrap(), r);
        let err = |s: &str| LastWeekReport::parse_pack(s.as_bytes()).unwrap_err().to_string();
        assert!(err(&report_text(&|i, l| if i == 6 { "no name".into() } else { l })).contains("line 6 must have 1 `%s`"));
        assert!(err(&report_text(&|i, l| if i == 6 { "two %s and %s".into() } else { l })).contains("line 6 must have 1 `%s`"));
        assert!(err(&report_text(&|i, l| if i == 2 { "has %s".into() } else { l })).contains("line 2 must have 0 `%s`"));
        assert!(err(&report_text(&|i, l| if i == 3 { "100% sure".into() } else { l })).contains("line 3 must have 0"));
        assert!(err(&report_text(&|i, l| if i == 7 { "%d is wrong %s".into() } else { l })).contains("line 7 must have 1"));
        assert!(err(&report_text(&|i, l| if i == 9 { "x".repeat(41) } else { l })).contains("line 9 is not 1 to 40"));
        assert!(err(&report_text(&|i, l| if i == 9 { "Caf\u{e9}".into() } else { l })).contains("line 9 is not 1 to 40"));
        assert!(LastWeekReport::parse_pack(report_text(&|i, l| if i == 9 { "x".repeat(40) } else { l }).as_bytes()).is_ok());
        assert!(err(&good.lines().take(12).collect::<Vec<_>>().join("\n")).contains("expected a string"));
        assert!(err(&(good + "extra\n")).contains("after its 13th line"));
    }

    #[test]
    fn pack_report_messages_accept_a_valid_file_and_reject_each_fault() {
        let text = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(|i| f(i) + "\n").collect::<String>();
        let good = text(65, &|i| format!("Note {i}"));
        let m = ReportMessages::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((m.lines.len(), m.lines[64].as_str(), ReportMessages::USED.iter().max()), (65, "Note 64", Some(&64)));
        let err = |s: &str| ReportMessages::parse_pack(s.as_bytes()).unwrap_err().to_string();
        assert!(err(&text(64, &|i| format!("Note {i}"))).contains("64 lines, expected at least 65"));
        assert!(ReportMessages::parse_pack(text(128, &|i| format!("Note {i}")).as_bytes()).is_ok());
        assert!(err(&text(129, &|i| format!("Note {i}"))).contains("more than 128"));
        assert!(err(&text(65, &|i| if i == 6 { "100% sure".into() } else { format!("Note {i}") })).contains("line 6 has a `%`"));
        assert!(err(&text(65, &|i| if i == 35 { "x".repeat(61) } else { format!("Note {i}") })).contains("line 35 is not 1 to 60"));
        assert!(err(&text(65, &|i| if i == 8 { "Trailing ".into() } else { format!("Note {i}") })).contains("line 8 is not"));
        assert!(err("").contains("expected at least 65"));
    }

    fn hst_text(edit: &dyn Fn(usize, String) -> String) -> String {
        format!("11\n") + &(0..11).map(|i| edit(i, format!("Ann\nBell\nBig Fox\n{} 100 50 9000 30 1 2 10 1 2 0 3\n", 1000 - 10 * i))).collect::<String>()
    }

    #[test]
    fn pack_default_ranking_accepts_a_valid_file_and_rejects_each_fault() {
        let good = hst_text(&|_, e| e);
        let h = HallOfFameEntry::parse_pack_all(good.as_bytes()).unwrap();
        assert_eq!((h.len(), h[3].score, h[0].first_name.as_str(), h[0].nickname.as_str(), h[0].eyes, h[0].mouth), (11, 970, "Ann", "Big Fox", 2, 3));
        assert_eq!(HallOfFameEntry::parse_all(good.as_bytes()).unwrap(), h);
        let err = |s: &str| HallOfFameEntry::parse_pack_all(s.as_bytes()).unwrap_err().to_string();
        assert!(err(&good.replacen("11\n", "12\n", 1)).contains("entries is 12, expected 1 to 11"));
        assert!(err(&good.replacen("11\n", "0\n", 1)).contains("entries is 0"));
        assert!(err(&hst_text(&|i, e| if i == 4 { e.replacen("Ann", "Ann3", 1) } else { e })).contains("entry 4: the given-name field is not 1 to 13"));
        assert!(err(&hst_text(&|i, e| if i == 4 { e.replacen("Bell", "Fourteen Chars", 1) } else { e })).contains("entry 4: the family-name field"));
        assert!(err(&hst_text(&|i, e| if i == 2 { e.replacen(" 1 2 10 1 2 0 3", " 2 2 10 1 2 0 3", 1) } else { e })).contains("entry 2: gender is 2, expected 0 to 1"));
        assert!(err(&hst_text(&|i, e| if i == 2 { e.replacen(" 1 2 10 1 2 0 3", " 1 15 10 1 2 0 3", 1) } else { e })).contains("name group is 15"));
        assert!(err(&hst_text(&|i, e| if i == 2 { e.replacen(" 1 2 10 1 2 0 3", " 1 2 64 1 2 0 3", 1) } else { e })).contains("head is 64"));
        assert!(err(&hst_text(&|i, e| if i == 2 { e.replacen(" 1 2 10 1 2 0 3", " 1 2 10 4 2 0 3", 1) } else { e })).contains("hair is 4"));
        assert!(err(&hst_text(&|i, e| if i == 2 { e.replacen(" 1 2 10 1 2 0 3", " 1 2 10 1 2 0 8", 1) } else { e })).contains("mouth is 8"));
        assert!(err(&hst_text(&|i, e| if i == 5 { e.replacen("100 50 9000", "-1 50 9000", 1) } else { e })).contains("entry 5: land_blocks is -1"));
        // a ranking: the score may not rise down the list
        assert!(err(&hst_text(&|i, e| if i == 6 { e.replacen("940", "9400", 1) } else { e })).contains("entry 6: the score 9400 is above the entry before it (950)"));
        assert!(err(&(good + "1\n")).contains("after its last entry"));
    }


    #[test]
    fn last_week_report() {
        let Some(g) = crate::test_game_dir() else { return };
        let l = LastWeekReport::parse(&load(&g, files::LAST_WEEK_REPORT).unwrap()).unwrap();
        assert!(!l.lines[0].is_empty());
        assert!(!l.lines[12].is_empty());
    }

    #[test]
    fn menus() {
        let Some(g) = crate::test_game_dir() else { return };
        let s = MenuEntry::parse_all(&load(&g, files::SCENARIO).unwrap()).unwrap();
        assert_eq!(s.len(), 10);
        assert!(!s[0].title.is_empty() && !s[0].file.is_empty());
        assert!(!s[0].description.is_empty());
        assert_eq!(s[9].file, "Scene10.dat");
        let m = MenuEntry::parse_all(&load(&g, files::SCENARIO_MULTIPLAYER).unwrap()).unwrap();
        assert_eq!(m.len(), 10);
        let t = MenuEntry::parse_all(&load(&g, files::TUTORIAL).unwrap()).unwrap();
        assert_eq!((t.len(), t[3].file.as_str()), (4, "Tutorial4.dat"));
        assert!(!t[0].title.is_empty());
    }

    fn menu_text(edit: &dyn Fn(&mut Vec<String>)) -> Vec<u8> {
        let mut lines: Vec<String> = ["# test", "2", "First", "[One line", "and the end.]", "One.dat", "Second", "[Only line.~Next line.]", "Two-2_x.dat"].map(String::from).to_vec();
        edit(&mut lines);
        (lines.join("\n") + "\n").into_bytes()
    }

    #[test]
    fn pack_menu_lists_accept_a_valid_file_and_reject_each_fault() {
        let list = MenuEntry::parse_pack_all(&menu_text(&|_| {})).unwrap();
        assert_eq!((list.len(), list[0].title.as_str(), list[0].description.as_str(), list[0].file.as_str()), (2, "First", "One line and the end.", "One.dat"));
        assert_eq!(list[1].description, "Only line.\nNext line.");
        assert_eq!(MenuEntry::parse_pack_all(b"0\n").unwrap(), vec![]);
        let err = |edit: &dyn Fn(&mut Vec<String>)| MenuEntry::parse_pack_all(&menu_text(edit)).unwrap_err().to_string();
        assert!(err(&|l| l[1] = "33".into()).contains("33 entries"));
        assert!(err(&|l| l[1] = "-1".into()).contains("-1 entries"));
        assert!(err(&|l| l[2] = "A [bracketed] title".into()).contains("bracket"));
        assert!(err(&|l| l[2] = "x".repeat(41)).contains("title"));
        assert!(err(&|l| l[3] = "No opening bracket]".into()).contains("must start with `[`"));
        // a description without its closing bracket swallows the next entry and runs out of data
        assert!(MenuEntry::parse_pack_all(&menu_text(&|l| l[4] = "no closing bracket".into())).is_err());
        assert!(err(&|l| l[4] = "two]]".into()).contains("single `]`"));
        assert!(err(&|l| l[3] = "[x]".into()).contains("is not 1 to 32 letters") || err(&|l| l[3] = "[x]".into()).contains("single"));
        assert!(err(&|l| l[5] = "bad file.dat".into()).contains("is not 1 to 32 letters"));
        assert!(err(&|l| l[5] = "One.txt".into()).contains("followed by `.dat`"));
        assert!(err(&|l| l[8] = "one.dat".into()).contains("repeats"));
        assert!(err(&|l| l[6] = "first".into()).contains("repeats"));
        assert!(err(&|l| l.push("5".into())).contains("data after"));
        assert!(err(&|l| l[4] = "x".repeat(61) + "]").contains("description line 1"));
        assert!(err(&|l| { l.splice(3..5, (0..9).map(|i| if i == 0 { "[a".to_string() } else { format!("b{i}") })); }).contains("more than 8 lines"));
    }

    #[test]
    fn default_hall_of_fame() {
        let Some(g) = crate::test_game_dir() else { return };
        let h = HallOfFameEntry::parse_all(&load(&g, files::DEFAULT_HST).unwrap()).unwrap();
        assert_eq!(h.len(), 11);
        assert!(!h[0].first_name.is_empty() && !h[0].second_name.is_empty());
        assert!(h[0].score >= 0 && h[0].money >= 0);
        // the shipped Hall Of Fame.dat was made from this table: the default records still in the user's file
        // match byte for byte (players' own entries may have pushed some out)
        let hof = g.read("Data\\Hall Of Fame.dat").unwrap();
        let found =
            h.iter().enumerate().filter(|(i, e)| hof.chunks(0x68).any(|c| c == e.record(*i as u32))).count();
        assert!(found > 0, "no default record found in Hall Of Fame.dat");
    }
}
