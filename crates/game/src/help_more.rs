// SPDX-License-Identifier: GPL-3.0-or-later
//! GU36: OpenGOC's longer help text ("More"), shown under the original's short help line (help_win.rs).
//!
//! The text is ours, written from the project's research notes; it lives in one Markdown file keyed by help number,
//! `docs/player/help-more.md` (format described at its top), embedded in the game. An asset pack replaces it with its
//! own `Help/help-more.md`. Nothing here is read from the install.
use std::collections::HashMap;
use std::sync::OnceLock;

/// The default text, embedded.
pub const DEFAULT: &str = include_str!("../../../docs/player/help-more.md");
/// A pack's replacement, by path under the pack root.
pub const PACK_FILE: &str = "Help/help-more.md";
/// The help numbers of the order guide (order_skills.rs): `order N` = BASE + N, `rating N` = BASE + ORDERS + N.
const BASE: i32 = 0xE000;
const ORDERS: i32 = 61;
const RATINGS: i32 = 11;

/// One parsed entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The heading's label (for readers of the file).
    pub label: String,
    /// The text as the window shows it: paragraphs separated by an empty line, list items on their own line. Empty
    /// for a `(none: ...)` entry.
    pub text: String,
    /// The reason of a `(none: reason)` entry.
    pub none: Option<String>,
}

/// The parsed file: help number -> entry index, and the entries in file order.
#[derive(Clone, Debug, Default)]
pub struct Table {
    pub by_id: HashMap<i32, usize>,
    pub entries: Vec<Entry>,
    /// The numbers of each entry, as written (for the review page).
    pub keys: Vec<Vec<i32>>,
}

/// A parse problem: the 1-based line and what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

/// The numbers of one `##` heading key list (`100`, `132-139`, `order 21`, `rating 2`).
fn parse_keys(s: &str) -> Result<Vec<i32>, String> {
    let mut out = Vec::new();
    for part in s.split(',').map(str::trim) {
                let num = |t: &str| t.trim().parse::<i32>().map_err(|_| format!("bad number `{t}`"));
        // `order N` / `rating N`, or a range `order A-B`
        let guide = |rest: &str, base: i32, count: i32, what: &str| -> Result<Vec<i32>, String> {
            let (a, b) = rest.split_once('-').unwrap_or((rest, rest));
            let (a, b) = (num(a)?, num(b)?);
            if a > b || a < 0 || b >= count {
                return Err(format!("{what} `{rest}` out of range"));
            }
            Ok((a..=b).map(|n| base + n).collect())
        };
        if let Some(n) = part.strip_prefix("order ") {
            out.extend(guide(n, BASE, ORDERS, "order")?);
        } else if let Some(n) = part.strip_prefix("rating ") {
            out.extend(guide(n, BASE + ORDERS, RATINGS, "rating")?);
        } else if let Some((a, b)) = part.split_once('-') {
            let (a, b) = (num(a)?, num(b)?);
            if a > b || a < 1 || b > 0xFFFF {
                return Err(format!("bad range `{part}`"));
            }
            out.extend(a..=b);
        } else {
            let n = num(part)?;
            if !(1..=0xFFFF).contains(&n) {
                return Err(format!("number {n} out of range"));
            }
            out.push(n);
        }
    }
    Ok(out)
}

/// Strips `**bold**` marks and backticks, as the window shows plain text.
fn plain(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

/// Parses the file. Headings without a leading number (the file's own sections) end the previous entry and are
/// skipped with their text; a number given twice is an error.
pub fn parse(src: &str) -> Result<Table, ParseError> {
    let mut t = Table::default();
    // (label, keys, body lines) of the open entry
    let mut open: Option<(String, Vec<i32>, Vec<String>, usize)> = None;
    let finish = |open: &mut Option<(String, Vec<i32>, Vec<String>, usize)>, t: &mut Table| -> Result<(), ParseError> {
        let Some((label, keys, body, line)) = open.take() else { return Ok(()) };
        let mut paras: Vec<String> = Vec::new();
        let mut cur = String::new();
        let flush = |cur: &mut String, paras: &mut Vec<String>| {
            if !cur.is_empty() {
                paras.push(std::mem::take(cur));
            }
        };
        let mut lines_out: Vec<String> = Vec::new();
        for l in &body {
            let l = l.trim();
            if l.is_empty() {
                flush(&mut cur, &mut paras);
                if !paras.is_empty() {
                    lines_out.push(paras.join("\n"));
                    paras.clear();
                }
            } else if let Some(item) = l.strip_prefix("- ") {
                flush(&mut cur, &mut paras);
                cur = format!("- {}", plain(item));
            } else if cur.is_empty() {
                cur = plain(l);
            } else {
                cur.push(' ');
                cur.push_str(&plain(l));
            }
        }
        flush(&mut cur, &mut paras);
        if !paras.is_empty() {
            lines_out.push(paras.join("\n"));
        }
        let text = lines_out.join("\n\n");
        let none = text.strip_prefix("(none:").and_then(|r| r.strip_suffix(')')).map(|r| r.trim().to_string());
        if text.is_empty() {
            return Err(ParseError { line, msg: "entry without text (write `(none: reason)` to add nothing)".into() });
        }
        let i = t.entries.len();
        for &k in &keys {
            if t.by_id.insert(k, i).is_some() {
                return Err(ParseError { line, msg: format!("help number {k} given twice") });
            }
        }
        t.entries.push(Entry { label, text: if none.is_some() { String::new() } else { text }, none });
        t.keys.push(keys);
        Ok(())
    };
    for (n, line) in src.lines().enumerate() {
        if let Some(h) = line.strip_prefix("## ") {
            finish(&mut open, &mut t)?;
            let starts_numeric = h.trim_start().starts_with(|c: char| c.is_ascii_digit()) || h.starts_with("order ") || h.starts_with("rating ");
            if !starts_numeric {
                continue;
            }
            let (keys, label) = h.split_once('|').ok_or(ParseError { line: n + 1, msg: "heading without `|`".into() })?;
            let keys = parse_keys(keys).map_err(|msg| ParseError { line: n + 1, msg })?;
            open = Some((label.trim().to_string(), keys, Vec::new(), n + 1));
        } else if line.starts_with("# ") {
            finish(&mut open, &mut t)?;
        } else if let Some((_, _, body, _)) = &mut open {
            body.push(line.to_string());
        }
    }
    finish(&mut open, &mut t)?;
    Ok(t)
}

/// The embedded table (parsed once; a broken default is a build-time test failure, here it gives an empty table).
pub fn default_table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(DEFAULT).unwrap_or_default())
}

/// The table in use: the selected pack's `Help/help-more.md` when it has one and it parses, else the default.
fn table(g: &formats::GameDir) -> std::borrow::Cow<'static, Table> {
    if let Ok(Some(b)) = g.pack_file(PACK_FILE) {
        if let Some(t) = std::str::from_utf8(&b).ok().and_then(|s| parse(s).ok()) {
            return std::borrow::Cow::Owned(t);
        }
    }
    std::borrow::Cow::Borrowed(default_table())
}

/// OpenGOC's extra text for help number `id` (GU36), None when there is none or the fix is off.
pub fn more(g: &formats::GameDir, id: i32) -> Option<String> {
    if !crate::fixes::global().has("GU36") {
        return None;
    }
    let mut text = more_in(&table(g), id)?;
    if g.is_independent() && matches!(id, 68 | 496) {
        text.push_str("\n\nFor a fresh city, leave the seed blank on New Game. To replay one, use the seed and size in Options > Objectives and match your Game Options. For a fixed start, choose Game Options > Scenarios.");
    }
    Some(text)
}

/// The text of `id` in table `t` (no switch test).
pub fn more_in(t: &Table, id: i32) -> Option<String> {
    let e = &t.entries[*t.by_id.get(&id)?];
    (!e.text.is_empty()).then(|| e.text.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keys_paragraphs_lists_and_none() {
        let src = "# Title\n\nintro\n\n## How\nignored\n\n## 5, 7-8, order 2, rating 10 | Label\nOne **two**\nthree.\n\n- a\n- b\n\nEnd.\n## 9 | Nine\n(none: unused)\n";
        let t = parse(src).unwrap();
        assert_eq!(t.entries.len(), 2);
        assert_eq!(more_in(&t, 7).as_deref(), Some("One two three.\n\n- a\n- b\n\nEnd."));
        assert_eq!(more_in(&t, BASE + 2), more_in(&t, 5));
        assert!(more_in(&t, BASE + ORDERS + 10).is_some());
        assert_eq!(more_in(&t, 9), None);
        assert_eq!(t.entries[1].none.as_deref(), Some("unused"));
        assert_eq!(more_in(&t, 6), None);
        assert!(parse("## 5 | a\nx\n## 5 | b\ny\n").is_err(), "a number twice");
        assert!(parse("## 5 | a\n\n## 6 | b\ny\n").is_err(), "an empty entry");
        assert!(parse("## order 61 | a\nx\n").is_err());
        assert_eq!(parse("## order 44-46 | a\nx\n").unwrap().by_id.len(), 3);
        assert!(parse("## 5 a\nx\n").is_err(), "no `|`");
    }

    #[test]
    fn the_default_file_parses() {
        let t = parse(DEFAULT).unwrap_or_else(|e| panic!("docs/player/help-more.md line {}: {}", e.line, e.msg));
        assert_eq!(t.entries.len(), default_table().entries.len());
    }

    /// A pack's `Help/help-more.md` replaces the default; a broken one falls back to it.
    #[test]
    fn a_pack_file_replaces_the_default() {
        let root = std::env::temp_dir().join(format!("opengoc-help-more-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Help")).unwrap();
        let g = formats::GameDir::without_executable(root.join("absent")).with_pack(&root, false);
        std::fs::write(root.join(PACK_FILE), "## 100 | x\nPack text.\n").unwrap();
        assert_eq!(more_in(&table(&g), 100).as_deref(), Some("Pack text."));
        std::fs::write(root.join(PACK_FILE), "## 100 x\n").unwrap();
        assert_eq!(more_in(&table(&g), 100), more_in(default_table(), 100));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
