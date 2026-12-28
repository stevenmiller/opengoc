// SPDX-License-Identifier: GPL-3.0-or-later
//! "Export as scenario": the city as a scenario file (`Scenarios\<name>.dat`, the scenario layout `V1.0b1...` that
//! the Load Scenario page's loader `Game_load` 0x450F80 reads) plus the entry the page's list `Data\Scenario.txt`
//! needs, written only into a folder outside the game install (the Save As guard `source::check_target`), with a
//! README.txt that says how to add it.
//!
//! The list (`0x647C20`, docs/formats/tables.md "Scenario.txt"): `int n`, then per entry a title line, description
//! lines up to the first line that contains `]` (a leading `[` is dropped, `~` is a line break), and the file name,
//! opened as `Scenarios\<file>`. The text reader asks for `Data\Scenario.txt` and uses the encrypted `Scenario.xtx`
//! only when no plain `Scenario.txt` exists (docs/formats/xtx.md), so a plain `Scenario.txt` next to the shipped
//! `.xtx` replaces the list: the export writes the install's list (decrypted) with the new entry added and the count
//! raised, ready to copy.
//!
//! A city that is not in the scenario layout (a saved game, a generated city) is converted on the game's World
//! (`World::from_save`, then [`to_scenario_layout`], the inverse of `sim::new_game::to_saved_layout`, then the pure
//! encoder `World::to_save`): the fields only saved games hold are dropped; the scenario loader gives them the
//! constructor values again.

use formats::save::header::{Layout, Version};
use formats::GameDir;
use sim::world::{ObjData, World};
use std::path::{Path, PathBuf};

/// Chunk 24 of the shipped scenarios.
pub const SCENARIO_VERSION: &str = "V1.0b1r161098-01(E)";

/// Turns a World holding a saved game into the scenario layout (inverse of `sim::new_game::to_saved_layout`):
/// chunk 24 the scenario version; chunk 1 without the business names / phrases and chunk 18 without the report
/// phrases (`Game_load` reads them from `economics.txt` / `illegal economics.txt` / `LastWeekReport.txt`); every
/// actor's bit-field byte 10 dropped; informers' `+0x9A`, gangs' `+0x51C` / `+0x830`, chunk 9's option flags and
/// chunk 5's second mixed hood list dropped (`SaveOnly`); the police objects' fifth type-0x12 list dropped (the
/// scenario loader reads four) after its station squads went back into the pool ([`crate::station_restore::restore_station_squads`]; refused
/// when that cannot be done). Last week's report entries are dropped (a scenario starts without them, as the shipped
/// ones do).
pub fn to_scenario_layout(w: &mut World) -> Result<(), String> {
    if w.layout == Layout::Scenario {
        return Ok(());
    }
    if !w.game.report.entries.is_empty() {
        // the report is last week's news: a scenario starts without it, as the shipped ones do
        w.game.report.entries.clear();
    }
    crate::station_restore::restore_station_squads(w)?;
    w.layout = Layout::Scenario;
    w.game.layout = Layout::Scenario;
    let mut raw = SCENARIO_VERSION.as_bytes().to_vec();
    raw.push(0);
    w.game.version = Version { text: SCENARIO_VERSION.into(), raw };
    for b in &mut w.game.economy.businesses {
        b.name = None;
        b.phrases = None;
    }
    for b in &mut w.game.economy.illegal {
        b.name = None;
        b.phrases = None;
    }
    w.game.report.phrases = None;
    w.tile_people.dirty.mark_all();
    for o in w.objects.iter_mut() {
        if let Some(a) = o.data.actor_mut() {
            if a.bits_24.0.len() == 13 {
                a.bits_24.0.remove(10);
            }
        }
        match &mut o.data {
            ObjData::T24(p) => p.f_9a.0 = None,
            ObjData::Gang(g) => {
                g.wage_mode.0 = None;
                g.hidden_tax.0 = None;
            }
            _ => {}
        }
        if matches!(o.data, ObjData::T21(_)) {
            o.children.retain(|c| c.field != "type12.4");
        }
    }
    w.values.option_flags = None;
    Ok(())
}

/// The Fan records of the port's Game Rules (`sim::city_rules::CityRules`: 0x25 detectives / expansion, 0x26
/// witnesses, 0x27 hood mix, 0x28 skill/raid choices, 0x29 collection reach). A scenario gets its rules on the Game Rules page when it is started, never from its file, and the
/// 1998 game cannot read them, so an exported scenario carries none (editor health check, docs/map_editor.md
/// section 21).
pub const GAME_RULES_TAGS: [u8; 5] = [0x25, 0x26, 0x27, 0x28, 0x29];

/// The scenario file of a state file (any layout): a scenario-layout file is returned unchanged (without Game Rules
/// records, [`GAME_RULES_TAGS`]), anything else is converted ([`to_scenario_layout`]) and written with the pure
/// encoder in the file's chunk order, without any Fan record.
pub fn scenario_bytes(g: &GameDir, file: &[u8]) -> Result<Vec<u8>, String> {
    let (save, fan) = formats::save::parse_fan(file).map_err(|e| format!("reading the city: {e}"))?;
    if save.game.layout == Layout::Scenario {
        let Some(block) = fan else { return Ok(file.to_vec()) };
        let mut drop = GAME_RULES_TAGS.to_vec();
        drop.push(formats::save::FanFormat::TAG);
        if editor_core::fan_records_without(&block, &GAME_RULES_TAGS) == block {
            return Ok(file.to_vec());
        }
        let rest = editor_core::fan_records_without(&block, &drop);
        return formats::save::write::save_file(&save, (!rest.is_empty()).then_some(rest.as_slice())).map_err(|e| format!("writing the scenario: {e}"));
    }
    let raw = save.raw.clone();
    let tables = formats::tables::Tables::load(g).map_err(|e| format!("the game's tables: {e}"))?;
    let mut w = World::from_save(save, tables);
    to_scenario_layout(&mut w)?;
    let out = w.to_save(raw);
    // run 82 j: `save_file` (the original container, or the Fan V2 layout for a Fan large city)
    formats::save::write::save_file(&out, None).map_err(|e| format!("writing the scenario: {e}"))
}

/// One `Scenario.txt` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The list's title (`FAT CHANCE`).
    pub title: String,
    /// The text under it; `~` starts a new line.
    pub description: String,
    /// The file name in `Scenarios` (`Scene1.dat`).
    pub file: String,
}

impl Entry {
    /// Checks what the list reader can hold: a title of 1..=40 printable characters without `[`, `]`, `~`, `#` or a
    /// leading space; a description of 1..=1000 characters without `[` / `]` / tabs / line breaks; a file name of
    /// 1..=40 letters, digits, spaces, `_` or `-` plus `.dat` (no folder).
    pub fn check(&self) -> Result<(), String> {
        let t = &self.title;
        if t.trim().is_empty() || t.len() > 40 || t.starts_with(' ') || t.chars().any(|c| !(' '..='~').contains(&c) || "[]~#".contains(c)) {
            return Err(format!("title {t:?}: 1 to 40 plain characters, no [ ] ~ #"));
        }
        let d = &self.description;
        if d.trim().is_empty() || d.len() > 1000 || d.chars().any(|c| c.is_control() || c == '[' || c == ']' || (c as u32) > 0xFF) {
            return Err("description: 1 to 1000 characters on one line, no [ ]".into());
        }
        let f = &self.file;
        let stem = f.strip_suffix(".dat").or_else(|| f.strip_suffix(".DAT")).unwrap_or("");
        if stem.trim().is_empty() || stem.len() > 40 || stem.starts_with(' ') || stem.ends_with(' ') || stem.chars().any(|c| !(c.is_ascii_alphanumeric() || " _-".contains(c))) {
            return Err(format!("file {f:?}: a name of letters, digits, space, _ or - ending in .dat"));
        }
        Ok(())
    }

    /// The entry's lines as the list holds them (CR LF line ends, as the shipped file).
    pub fn text(&self) -> String {
        format!("#\r\n{}\r\n[{}]\r\n{}\r\n", self.title, self.description, self.file)
    }
}

/// `list` (a `Scenario.txt` text) with `e` appended and the count (the first number) raised by one. An entry with the
/// same file name is replaced instead (a second export of the same scenario).
pub fn add_entry(list: &str, e: &Entry) -> Result<String, String> {
    let entries = parse_list(list)?;
    let replace = entries.iter().position(|x| x.file.eq_ignore_ascii_case(&e.file));
    let (head, rest) = split_count(list)?;
    if replace.is_none() {
        // the list as it is (the shipped entries keep their own line breaks), the count raised, the entry added
        let mut out = format!("{head}{}\r\n{rest}", entries.len() + 1);
        if !out.ends_with('\n') {
            out.push_str("\r\n");
        }
        out.push_str(&e.text());
        return Ok(out);
    }
    let mut out = String::new();
    out.push_str(head);
    let n = entries.len() + usize::from(replace.is_none());
    out.push_str(&format!("{n}\r\n#\r\n#\r\n"));
    for (i, x) in entries.iter().enumerate() {
        out.push_str(&if Some(i) == replace { e.text() } else { x.text() });
    }
    if replace.is_none() {
        out.push_str(&e.text());
    }
    Ok(out)
}

/// (the text before the count, the rest after the count's line).
fn split_count(list: &str) -> Result<(&str, &str), String> {
    let mut pos = 0;
    for line in list.split_inclusive('\n') {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            pos += line.len();
            continue;
        }
        t.parse::<usize>().map_err(|_| format!("Scenario.txt: expected the number of scenarios, found {t:?}"))?;
        return Ok((&list[..pos], &list[pos + line.len()..]));
    }
    Err("Scenario.txt: no number of scenarios".into())
}

/// Reads a `Scenario.txt` text as the original's reader 0x647C20 does (count, then title / description lines up to
/// one containing `]` / file name; `#` lines are comments between tokens). The description is kept as written in
/// the file (without the brackets, lines joined with a space), so writing it back gives the same entry.
pub fn parse_list(list: &str) -> Result<Vec<Entry>, String> {
    let (_, rest) = split_count(list)?;
    let n: usize = list[split_count(list)?.0.len()..].lines().next().unwrap_or("").trim().parse().unwrap_or(0);
    let mut lines = rest.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    let mut out = Vec::new();
    for k in 0..n {
        let bad = || format!("Scenario.txt: entry {} is cut short", k + 1);
        let title = lines.next().ok_or_else(bad)?.trim().to_string();
        let mut desc = Vec::new();
        loop {
            let l = lines.next().ok_or_else(bad)?.trim();
            let done = l.contains(']');
            desc.push(l.trim_start_matches('[').trim_end_matches(']').to_string());
            if done {
                break;
            }
        }
        let file = lines.next().ok_or_else(bad)?.trim().to_string();
        out.push(Entry { title, description: desc.join(" "), file });
    }
    Ok(out)
}

/// The scenario list to add to: the one in the export folder (earlier exports), else the install's (`Scenario.txt`,
/// else the decrypted `Scenario.xtx`), as the game reads it.
fn base_list(g: &GameDir, dir: &Path) -> Result<String, String> {
    if let Ok(b) = std::fs::read(dir.join("Scenario.txt")) {
        return Ok(b.iter().map(|&c| c as char).collect());
    }
    let b = formats::xtx::load(g, "Data/Scenario.txt").map_err(|e| format!("the game's Data\\Scenario.txt / .xtx: {e}"))?;
    Ok(b.iter().map(|&c| c as char).collect())
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

/// What an export wrote.
pub struct Exported {
    pub dat: PathBuf,
    pub list: PathBuf,
    pub readme: PathBuf,
}

/// Writes `<dir>\<entry.file>` (the scenario), `<dir>\Scenario.txt` (the game's list plus this entry) and
/// `<dir>\README.txt`. `dir` must be outside the game install ([`crate::source::check_target`]).
pub fn export(g: &GameDir, file: &[u8], dir: &Path, e: &Entry) -> Result<Exported, String> {
    e.check()?;
    let dat = crate::source::check_target(g, &dir.join(&e.file))?;
    let list_path = crate::source::check_target(g, &dir.join("Scenario.txt"))?;
    let readme = crate::source::check_target(g, &dir.join("README.txt"))?;
    let bytes = scenario_bytes(g, file)?;
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let list = add_entry(&base_list(g, dir)?, e)?;
    std::fs::write(&dat, bytes).map_err(|err| format!("{}: {err}", dat.display()))?;
    std::fs::write(&list_path, latin1(&list)).map_err(|err| format!("{}: {err}", list_path.display()))?;
    std::fs::write(&readme, readme_text(e)).map_err(|err| format!("{}: {err}", readme.display()))?;
    Ok(Exported { dat, list: list_path, readme })
}

fn readme_text(e: &Entry) -> String {
    format!(
        "Scenarios exported by the OpenGOC Map Editor\r\n\
         ==========================================================\r\n\
         \r\n\
         This folder holds:\r\n\
         - {file}: the scenario \"{title}\" (scenario layout, as the game's own Scenarios\\SceneN.dat files);\r\n\
         - Scenario.txt: the game's list of scenarios with this one (and any earlier exports to this folder) added;\r\n\
         - this README.txt.\r\n\
         \r\n\
         The editor never writes into the game folder. To add the scenario yourself:\r\n\
         \r\n\
         1. Make a backup copy of your game folder's Data and Scenarios folders (or use a copy of the game).\r\n\
         2. Copy {file} into the game folder's Scenarios folder.\r\n\
         3. Copy Scenario.txt into the game folder's Data folder. The game reads a plain Data\\Scenario.txt in place\r\n\
            of its own encrypted Data\\Scenario.xtx; leave Scenario.xtx where it is. To undo, delete Data\\Scenario.txt.\r\n\
         4. Start the game: Scenarios, Load Scenario now lists \"{title}\".\r\n\
         \r\n\
         The Rust game reads the same files: copy them into the folder you give it with --game-dir (or\r\n\
         opengoc.toml), or start the scenario directly with game.exe --save \"<this folder>\\{file}\".\r\n\
         \r\n\
         The entry this export added to Scenario.txt:\r\n\
         \r\n\
         {entry}",
        file = e.file,
        title = e.title,
        entry = e.text()
    )
}
