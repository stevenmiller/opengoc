// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 72 j: the start list's layout panel (docs/map_editor.md section 20), driven headless (`editor --keys ...
//! --dump`, src/script.rs): L on the new-city row opens it; Up / Down pick a slot (seed, railway, railway column,
//! station row, tram avenue columns / rows, river, the river's course draws), Left / Right step through the original
//! generator's draw range of the slot, Del gives it back to the seed's draw, R resets all; every change builds the
//! city again (preview, the values the city got, the generator's refusals in red); Enter opens the city, which is
//! the same file as the `new:<seed>:...` source on the command line. Reads the install copy in `re/original` at test
//! time (skips when it is missing); saves go to a temporary folder only.

use std::path::{Path, PathBuf};
use std::process::Command;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opengoc-editor-layoutwin-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Dump(String);

impl Dump {
    fn get(&self, key: &str) -> &str {
        let k = format!("{key}: ");
        self.0.lines().find_map(|l| l.strip_prefix(k.as_str())).unwrap_or_else(|| panic!("no {key} in\n{}", self.0))
    }

    /// The panel's lines: (colour, x, y, text).
    fn lines(&self) -> Vec<(String, i32, i32, String)> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("layout: "))
            .map(|l| {
                let (head, text) = l.split_once(" | ").unwrap();
                let v: Vec<&str> = head.split(' ').collect();
                (v[0].to_string(), v[1].parse().unwrap(), v[2].parse().unwrap(), text.to_string())
            })
            .collect()
    }

    fn line(&self, start: &str) -> (String, String) {
        self.lines().into_iter().find(|l| l.3.starts_with(start)).map(|l| (l.0, l.3)).unwrap_or_else(|| panic!("no line {start} in\n{}", self.0))
    }
}

/// The start list (no city given) with the key script.
fn keys(g: &Path, script: &str) -> Dump {
    let png = std::env::temp_dir().join(format!("opengoc-editor-layoutwin-{}.png", std::process::id()));
    let o = Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).arg("--keys").arg(script).arg("--png").arg(&png).arg("--dump").output().expect("editor runs");
    let _ = std::fs::remove_file(&png);
    assert!(o.status.success(), "editor --keys {script:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    Dump(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn save_keys(path: &Path) -> String {
    format!(" Ctrl+S Backspace*300 \"{}\" Enter", path.display())
}

fn cli_save(g: &Path, src: &str, out: &Path) -> Vec<u8> {
    let o = Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).arg(src).arg("--save-as").arg(out).output().expect("editor runs");
    assert!(o.status.success(), "editor {src}: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::read(out).unwrap()
}

/// The panel shows every slot with the value the seed's city got (grey) and its draw range; a chosen value is
/// yellow; the preview's layout line is the command-line form.
#[test]
fn panel_shows_the_seed_layout() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let d = keys(&g, "Plus*6 L");
    assert_eq!(d.get("screen"), "list");
    assert_eq!(d.get("layout spec"), "new:7:cols=6,11,26,38:rows=4,11,21,28:rail=35:station=24:river=3/3,1/1,2/1,6/0,0/3,2/2,0");
    assert_eq!(d.line("Seed:"), ("FFE080".into(), "Seed: 7  [+ / -]".into()));
    assert_eq!(d.line("Railway column:"), ("909090".into(), "Railway column: draw: 35  [4..9, 30..35]".into()));
    assert_eq!(d.line("Station row:"), ("909090".into(), "Station row: draw: 24  [5..26]".into()));
    assert_eq!(d.line("Tram avenue column 2:").1, "Tram avenue column 2: draw: 11  [11..14]");
    assert_eq!(d.line("Tram avenue row 4:").1, "Tram avenue row 4: draw: 28  [26..28]");
    assert_eq!(d.line("  river start:").1, "  river start: draw: 3 (block row 19)  [0..3]");
    assert_eq!(d.line("  river bend:").1, "  river bend: draw: 1 (up 1)  [0..7]");
    // 13 slots + 13 river course draws + 6 real-map rows (run 78 a)
    assert_eq!(d.get("layout sel"), "0 of 32");
    // every line inside the window
    for (_, x, y, t) in d.lines() {
        assert!(x >= 0 && y >= 0 && y < 760, "{t} at {x},{y}");
    }
}

/// Moved tram avenues chosen in the panel open the city the `new:` source builds: the saved files are equal.
#[test]
fn panel_city_equals_the_command_line_city() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("same");
    let (a, b) = (dir.join("panel.01"), dir.join("cli.01"));
    // column 2 (index 1) 11 -> 12, row 3 (index 2) 21 -> 23
    let d = keys(&g, &format!("Plus*6 L Down*5 Right Down*5 Right*2 Enter{}", save_keys(&a)));
    assert_eq!(d.get("screen"), "editor");
    assert!(d.get("msg").starts_with("ok: saved"), "{}", d.get("msg"));
    let cli = cli_save(&g, "new:7:cols=-,12,-,-:rows=-,-,23,-", &b);
    assert!(std::fs::read(&a).unwrap() == cli, "the panel's city differs from the command line's");

    // railway column 35 -> 34 and the station row 24 -> 25
    let d = keys(&g, &format!("Plus*6 L Down*2 Left Down Right Enter{}", save_keys(&a)));
    assert!(d.get("msg").starts_with("ok: saved"), "{}", d.get("msg"));
    assert!(std::fs::read(&a).unwrap() == cli_save(&g, "new:7:rail=34:station=25", &b));

    // no railway; no river
    for (script, src) in [("Plus*6 L Down Right*2", "new:7:rail=off"), ("Plus*6 L Down*12 Right*2", "new:7:river=off")] {
        let d = keys(&g, &format!("{script} Enter{}", save_keys(&a)));
        assert!(d.get("msg").starts_with("ok: saved"), "{script}: {}", d.get("msg"));
        assert!(std::fs::read(&a).unwrap() == cli_save(&g, src, &b), "{script}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Choices: the value steps through the slot's draw range, Del gives the seed's draw back, R all of them, Esc keeps
/// the choice for the list's new-city row; the railway / river step through draw, yes, no.
#[test]
fn panel_choices_and_draws() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let d = keys(&g, "Plus*6 L Down*4 Left");
    // column 1 draws 6; Left -> 5
    assert_eq!(d.line("Tram avenue column 1:"), ("FFE080".into(), "Tram avenue column 1: 5  [4..7]".into()));
    assert!(d.get("layout spec").starts_with("new:7:cols=5,"), "{}", d.get("layout spec"));
    let d = keys(&g, "Plus*6 L Down*4 Left Del");
    assert_eq!(d.line("Tram avenue column 1:").0, "909090");
    assert_eq!(d.get("new city"), "seed 7 layout the seed's");
    // the range wraps: 4 -> 7
    let d = keys(&g, "Plus*6 L Down*4 Left*3");
    assert_eq!(d.line("Tram avenue column 1:").1, "Tram avenue column 1: 7  [4..7]");
    let d = keys(&g, "Plus*6 L Down*4 Left Down Right R");
    assert_eq!(d.get("new city"), "seed 7 layout the seed's");
    // Esc: back to the list with the layout kept, Enter there opens it
    let d = keys(&g, "Plus*6 L Down*4 Left Esc");
    assert!(d.get("list").starts_with("sel 0 of "));
    assert_eq!(d.get("new city"), "seed 7 layout edited");
    assert!(!d.0.contains("layout spec"));
    // the seed in the panel: a new seed, its draws
    let d = keys(&g, "Plus*6 L Plus");
    assert!(d.get("layout spec").starts_with("new:8:"));
    // railway: draw -> yes -> no -> draw
    let d = keys(&g, "Plus*6 L Down Right");
    assert_eq!(d.line("Railway:").1, "Railway: yes  [draw / yes / no]");
    let d = keys(&g, "Plus*6 L Down Right*3");
    assert_eq!(d.line("Railway:").1, "Railway: draw: yes  [draw / yes / no]");
    // a river course draw: the start 3 -> 0 (block row 16)
    let d = keys(&g, "Plus*6 L Down*13 Right");
    assert_eq!(d.line("  river start:").1, "  river start: 0 (block row 16)  [0..3]");
    assert!(d.get("layout spec").contains(":river=0/"), "{}", d.get("layout spec"));
}

/// A choice the generator's rules reject is shown in red with the reason, the preview keeps the draw there, and
/// Enter does not open the city (the error is shown, the panel stays).
#[test]
fn panel_refusals_are_live() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // seed 7's column 13 is a diagonal river column
    let d = keys(&g, "Plus*6 L Down*5 Right*2");
    assert_eq!(d.line("Tram avenue column 2:"), ("FF6060".into(), "Tram avenue column 2: 13  [11..14]".into()));
    assert_eq!(d.line("    refused:").1, "    refused: a diagonal river column");
    assert_eq!(d.get("layout refused"), "tram avenue column 1 = 13: a diagonal river column");
    let d = keys(&g, "Plus*6 L Down*5 Right*2 Enter");
    assert_eq!(d.get("screen"), "list");
    assert!(d.line("new city 7: refused").0 == "FF6060");
    // no railway and no river
    let d = keys(&g, "Plus*6 L Down Right*2 Down*11 Right*2");
    assert!(d.get("layout refused").starts_with("no railway and no river"), "{}", d.get("layout refused"));
    assert_eq!(d.line("Railway:").0, "FF6060");
    assert_eq!(d.line("River:").0, "FF6060");
    // a station row on the river's block of the railway column (seed 7: column 35 has the river in row 15)
    let d = keys(&g, "Plus*6 L Down*3 Left*9");
    assert_eq!(d.get("layout refused"), "station row 15: the river's block in the railway column");
    assert_eq!(d.line("    refused:").1, "    refused: the river's block in the railway column");
}
