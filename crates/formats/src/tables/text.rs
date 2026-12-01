// SPDX-License-Identifier: GPL-3.0-or-later
//! Text tables: `LastWeekReport.txt` (loader `0x437A50`), the menu lists `Scenario.txt`,
//! `ScenarioMultiplayer.txt`, `Tutorial.txt` (three copies of one loader: `0x647C20`, `0x648070`, `0x648500`)
//! and `DefaultHST.txt` (default Hall of Fame, `0x646FA0`). Spec: `docs/formats/tables.md`.

use crate::xtx::TextReader;
use crate::Result;

/// `LastWeekReport.txt`: 13 lines read with `read_string` into a 0x44C-byte object (pointer in global
/// `0x7C0038`); each line is copied to a new string, pointers at `+0x3F4 + 4 * i` (temp buffer `+0x32C`).
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

/// `ReportMessages.txt`: the texts the message log shows (`MessageLog_add`'s makers), one per line, the file's
/// `#` comment lines and blanks skipped as [`TextReader`] does.
///
/// 75 strings in the shipped file. The order is the game's own read order; the simulation indexes it (the log
/// text is not copied into this repo).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReportMessages {
    pub lines: Vec<String>,
}

impl ReportMessages {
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

/// One entry of `DefaultHST.txt`: the game turns these into the 0x68-byte records of `Data\Hall Of Fame.dat`
/// ([`HallOfFameEntry::record`]) and writes that file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
