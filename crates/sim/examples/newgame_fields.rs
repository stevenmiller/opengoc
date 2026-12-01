// SPDX-License-Identifier: GPL-3.0-or-later
//! New-game verification (lane newgame): a save written by the emulated original after a **scenario start** or a
//! **new-city generation** compared field by field with the port's save after the same start.
//!
//! Both files are parsed with the formats crate and flattened to `path = value` leaves (the parsers' `Debug` output:
//! field names carry the offsets, list elements of people are keyed by their object id `#<id>`). A **difference** is a
//! leaf whose value differs or which exists on one side only; **fields** are the distinct leaf paths with at least one
//! difference; the **first divergence** is the first differing leaf in parse order (name order
//! `names_used`, `game`, `objects`, `refs`, each in the parser's own order — the same order the file writes them).
//! The comparison is the one of `docs/exactness-scoreboard.md` 2c (`run35_week_fields.rs`), applied to a start instead
//! of a week.
//!
//! The original's side: `tools/oracle/EmuNewGameSave.java` (start-up, `Game_load` 0x450F80 of an unpacked scenario
//! (optionally `Launch_apply_leaders` 0x669190 with a leader record given as hex) or `Game_new_city` 0x654C50 with a
//! seed, then the original `Game_save` 0x65D320 with the container writes captured) writes an **unpacked container**.
//! The port's side: `game --new <file> --save-out <file>` / `game --new-city <seed> --save-out <file>`.
//!
//!     # one pair
//!     NG_EMU=<original's .bin> NG_PORT=<port's save> NG_SHOW=40 \
//!       cargo test --release -p sim --test newgame_fields -- --ignored show --nocapture
//!     # a folder of pairs: <tag>.emu.bin + port/<tag>.bin (or <tag>.port.bin)
//!     NG_DIR=<folder> cargo test --release -p sim --test newgame_fields -- --ignored all --nocapture
//!
//! Filters: `NG_GREP=<text>` only paths that hold it, `NG_SKIP=<a,b>` without paths that hold one of these
//! (comma-separated; for differences known to come from allocation-dependent bytes). `NG_DUMP=<prefix>` also writes
//! both sides' leaves to `<prefix>.emu.txt` / `<prefix>.port.txt` (`path = value` per line, for an offline diff).

use formats::save::Save;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// A save file: the emulator's unpacked container, or a packed save. Both are tried, packed first (the port's
/// `--save-out` writes a packed container; `Game_save` through the emulator's hooks an unpacked one).
fn parse_any(data: &[u8]) -> Result<Save, String> {
    if let Ok(chunks) = formats::chunks::parse(data) {
        if let Ok(packed) = formats::save::write::write_packed(&chunks) {
            if let Ok(s) = formats::save::parse(&packed) {
                return Ok(s);
            }
        }
    }
    formats::save::parse(data).map_err(|e| format!("{e}"))
}

// --- the Debug output as a tree (from run35_week_fields.rs; the same reader, so the leaves are the same) ---

#[derive(Debug)]
enum Node {
    Leaf(String),
    /// A struct, tuple struct or enum variant: its name and fields (tuple fields named 0, 1, ..).
    Rec(String, Vec<(String, Node)>),
    List(Vec<Node>),
}

struct Tok<'a> {
    s: &'a [u8],
    p: usize,
}

impl<'a> Tok<'a> {
    fn ws(&mut self) {
        while self.p < self.s.len() && (self.s[self.p] as char).is_whitespace() {
            self.p += 1;
        }
    }
    fn peek(&mut self) -> u8 {
        self.ws();
        if self.p < self.s.len() { self.s[self.p] } else { 0 }
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == c {
            self.p += 1;
            true
        } else {
            false
        }
    }
    /// A word (identifier, number) or a quoted string / char.
    fn word(&mut self) -> String {
        self.ws();
        let st = self.p;
        if self.p < self.s.len() && (self.s[self.p] == b'"' || self.s[self.p] == b'\'') {
            let q = self.s[self.p];
            self.p += 1;
            while self.p < self.s.len() && self.s[self.p] != q {
                if self.s[self.p] == b'\\' {
                    self.p += 1;
                }
                self.p += 1;
            }
            self.p += 1;
        } else {
            while self.p < self.s.len() && !b"{}()[],: \n\r\t".contains(&self.s[self.p]) {
                self.p += 1;
            }
            // a path such as `Layout::Saved`
            while self.p + 1 < self.s.len() && self.s[self.p] == b':' && self.s[self.p + 1] == b':' {
                self.p += 2;
                while self.p < self.s.len() && !b"{}()[],: \n\r\t".contains(&self.s[self.p]) {
                    self.p += 1;
                }
            }
        }
        String::from_utf8_lossy(&self.s[st..self.p]).into_owned()
    }
    fn value(&mut self) -> Node {
        match self.peek() {
            b'[' => {
                self.p += 1;
                let mut v = Vec::new();
                while !self.eat(b']') {
                    v.push(self.value());
                    self.eat(b',');
                }
                Node::List(v)
            }
            b'(' => self.tuple(String::new()),
            _ => {
                let w = self.word();
                match self.peek() {
                    b'{' => {
                        self.p += 1;
                        let mut f = Vec::new();
                        while !self.eat(b'}') {
                            let name = self.word();
                            if name == ".." {
                                continue;
                            }
                            assert!(self.eat(b':'), "field {name}: no ':' at {}", self.p);
                            f.push((name, self.value()));
                            self.eat(b',');
                        }
                        Node::Rec(w, f)
                    }
                    b'(' => self.tuple(w),
                    _ => Node::Leaf(w),
                }
            }
        }
    }
    fn tuple(&mut self, name: String) -> Node {
        self.eat(b'(');
        let mut f = Vec::new();
        let mut k = 0;
        while !self.eat(b')') {
            f.push((k.to_string(), self.value()));
            k += 1;
            self.eat(b',');
        }
        // `Some(x)`, `SaveOnly(Some(x))`, `Wide(x)` .. are transparent: their one field is the value
        if f.len() == 1 && name != "None" {
            let (_, n) = f.pop().unwrap();
            return match n {
                Node::Leaf(s) if !name.is_empty() && name != "Some" => Node::Leaf(format!("{name}({s})")),
                n => n,
            };
        }
        Node::Rec(name, f)
    }
}

/// The object id of a list element (the first `game_id` leaf, not inside a nested list).
fn element_id(n: &Node) -> Option<String> {
    if let Node::Rec(_, f) = n {
        for (k, v) in f {
            match v {
                Node::Leaf(s) if k == "game_id" => return Some(s.clone()),
                Node::Rec(..) => {
                    if let Some(id) = element_id(v) {
                        return Some(id);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn flatten(n: &Node, path: &str, out: &mut Vec<(String, String)>) {
    match n {
        Node::Leaf(s) => out.push((path.to_string(), s.clone())),
        Node::Rec(name, f) => {
            if !name.is_empty() && !name.chars().next().unwrap().is_uppercase() {
                out.push((format!("{path}@"), name.clone()));
            } else if f.is_empty() {
                out.push((path.to_string(), name.clone()));
            } else {
                out.push((format!("{path}@"), name.clone()));
            }
            for (k, v) in f {
                flatten(v, &format!("{path}.{k}"), out);
            }
        }
        Node::List(v) => {
            out.push((format!("{path}.len"), v.len().to_string()));
            let mut seen: HashMap<String, usize> = HashMap::new();
            for (i, e) in v.iter().enumerate() {
                let key = match element_id(e) {
                    Some(id) => {
                        let c = seen.entry(id.clone()).or_insert(0);
                        *c += 1;
                        if *c == 1 { format!("#{id}") } else { format!("#{id}/{c}") }
                    }
                    None => i.to_string(),
                };
                flatten(e, &format!("{path}[{key}]"), out);
            }
        }
    }
}

/// The save as `path = value` leaves (without the raw chunks), in parse order.
fn leaves(s: &Save) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (name, text) in [
        ("names_used", format!("{:#?}", s.names_used)),
        ("game", format!("{:#?}", s.game)),
        ("objects", format!("{:#?}", s.objects)),
        ("refs", format!("{:#?}", s.refs)),
    ] {
        let mut t = Tok { s: text.as_bytes(), p: 0 };
        let n = t.value();
        flatten(&n, name, &mut out);
    }
    out
}

/// The differing leaves: (path, original's value, port's value); "-" = missing on that side.
fn diff(emu: &Save, port: &Save) -> Vec<(String, String, String)> {
    let a = leaves(emu);
    let b = leaves(port);
    let bm: HashMap<&str, &str> = b.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let am: HashMap<&str, &str> = a.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let mut out = Vec::new();
    for (k, v) in &a {
        match bm.get(k.as_str()) {
            Some(w) if *w == v => {}
            Some(w) => out.push((k.clone(), v.clone(), w.to_string())),
            None => out.push((k.clone(), v.clone(), "-".into())),
        }
    }
    for (k, v) in &b {
        if !am.contains_key(k.as_str()) {
            out.push((k.clone(), "-".into(), v.clone()));
        }
    }
    out
}

/// A path with the list keys removed (`objects.chunk5.people[].base.f_44`): the field, for the counts.
fn field_of(path: &str) -> String {
    let mut o = String::new();
    let mut skip = false;
    for c in path.chars() {
        match c {
            '[' => {
                skip = true;
                o.push('[');
            }
            ']' => {
                skip = false;
                o.push(']');
            }
            _ if !skip => o.push(c),
            _ => {}
        }
    }
    o
}

fn report(d: &[(String, String, String)], show: usize) {
    for (k, a, b) in d.iter().take(show) {
        println!("{k}: original {a}, port {b}");
    }
    let mut per: BTreeMap<String, usize> = BTreeMap::new();
    for (k, ..) in d {
        *per.entry(field_of(k)).or_default() += 1;
    }
    let mut v: Vec<_> = per.into_iter().collect();
    v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    println!("{} differences in {} fields", d.len(), v.len());
    for (f, n) in v.iter().take(show.max(20)) {
        println!("  {n:6} {f}");
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn filtered(d: Vec<(String, String, String)>) -> Vec<(String, String, String)> {
    let keep = |p: &str| {
        env("NG_GREP").map_or(true, |t| p.contains(&t))
            && !env("NG_SKIP").map_or(false, |s| s.split(',').any(|x| !x.is_empty() && p.contains(x)))
    };
    d.into_iter().filter(|(k, ..)| keep(k)).collect()
}

/// Compare one pair of files; prints the differences and returns them.
fn compare(tag: &str, emu_file: &Path, port_file: &Path, show: usize) -> Option<Vec<(String, String, String)>> {
    let emu_data = std::fs::read(emu_file).ok()?;
    let port_data = std::fs::read(port_file).ok()?;
    let emu = match parse_any(&emu_data) {
        Ok(s) => s,
        Err(e) => {
            println!("{tag}: the original's file does not parse: {e}");
            return None;
        }
    };
    let port = match parse_any(&port_data) {
        Ok(s) => s,
        Err(e) => {
            println!("{tag}: the port's file does not parse: {e}");
            return None;
        }
    };
    if let Some(pre) = env("NG_DUMP") {
        let pre = format!("{pre}.{tag}");
        let lines = |s: &Save| leaves(s).iter().map(|(k, v)| format!("{k} = {v}\n")).collect::<String>();
        let _ = std::fs::write(format!("{pre}.emu.txt"), lines(&emu));
        let _ = std::fs::write(format!("{pre}.port.txt"), lines(&port));
    }
    let d = filtered(diff(&emu, &port));
    if d.is_empty() {
        println!("{tag}: equal ({} leaves)", leaves(&emu).len());
    } else {
        let first = &d[0];
        println!(
            "{tag}: {} differences, {} fields, first {}: original {}, port {}",
            d.len(),
            d.iter().map(|(k, ..)| field_of(k)).collect::<std::collections::BTreeSet<_>>().len(),
            first.0,
            first.1,
            first.2
        );
        report(&d, show);
    }
    Some(d)
}

/// `NG_EMU` + `NG_PORT`: one pair, differences printed.
fn show() {
    let show: usize = env("NG_SHOW").and_then(|s| s.parse().ok()).unwrap_or(60);
    let (Some(e), Some(p)) = (env("NG_EMU"), env("NG_PORT")) else {
        eprintln!("NG_EMU and NG_PORT are not set");
        return;
    };
    compare("pair", Path::new(&e), Path::new(&p), show);
}

/// `NG_DIR`: every `<tag>.emu.bin` with `port/<tag>.bin` (or `<tag>.port.bin`), one summary line each.
fn all() {
    let Some(dir) = env("NG_DIR") else {
        eprintln!("NG_DIR is not set");
        return;
    };
    let dir = PathBuf::from(dir);
    let show: usize = env("NG_SHOW").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut tags: Vec<String> = std::fs::read_dir(&dir)
        .expect("NG_DIR")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_suffix(".emu.bin").map(str::to_string)
        })
        .collect();
    tags.sort();
    let out = env("NG_SUMMARY");
    let mut lines = Vec::new();
    for tag in tags {
        let emu = dir.join(format!("{tag}.emu.bin"));
        let port = if dir.join(format!("port/{tag}.bin")).exists() { dir.join(format!("port/{tag}.bin")) } else { dir.join(format!("{tag}.port.bin")) };
        if !port.exists() {
            println!("{tag}: no port file ({})", port.display());
            continue;
        }
        match compare(&tag, &emu, &port, show) {
            Some(d) => {
                let fields: std::collections::BTreeSet<String> = d.iter().map(|(k, ..)| field_of(k)).collect();
                let first = d.first().map(|(k, ..)| k.clone()).unwrap_or_default();
                lines.push(format!("{tag}\t{}\t{}\t{first}", d.len(), fields.len()));
            }
            None => lines.push(format!("{tag}\t-\t-\t-")),
        }
    }
    if let Some(o) = out {
        let _ = std::fs::write(o, lines.join("\n") + "\n");
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("show") => show(),
        Some("all") => all(),
        _ => {
            eprintln!("usage: newgame_fields show|all   (NG_EMU/NG_PORT for show, NG_DIR for all; NG_SHOW, NG_GREP, NG_SKIP, NG_DUMP, NG_SUMMARY)");
            std::process::exit(2);
        }
    }
}
