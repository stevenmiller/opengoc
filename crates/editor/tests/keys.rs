// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor window's keys and mouse, driven headless: `editor --keys "<script>" --png <file> --dump` feeds the
//! platform events (key downs with their modifiers and `WM_CHAR`s, mouse moves, clicks, the close box) through the
//! window's own handler (`App::event`, src/script.rs) and prints the state and the panel's text. Every edit key is
//! checked against the same edit on the command line (the saved files are equal), plus undo / redo, the refusals in
//! red, the Save As guard, the unsaved-changes questions of Esc and the close box, the pick highlight and the key
//! help's fit. Reads the install copy in `re/original` at test time (skips when it is missing); saves go to a
//! temporary folder only.

use std::path::{Path, PathBuf};
use std::process::Command;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opengoc-editor-keys-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const SAVE: &str = "Week 25.011";
const SAVE26: &str = "Week 26.012";
const RED: &str = "FF6060";

/// The `--dump` output of a run.
struct Dump(String);

impl Dump {
    fn get(&self, key: &str) -> &str {
        let k = format!("{key}: ");
        self.0.lines().find_map(|l| l.strip_prefix(k.as_str())).unwrap_or_else(|| panic!("no {key} in\n{}", self.0))
    }

    /// The panel's text lines: (colour, x, y, width, text).
    fn panel(&self) -> Vec<(String, i32, i32, i32, String)> {
        self.0
            .lines()
            .filter_map(|l| l.strip_prefix("panel: "))
            .map(|l| {
                let (head, text) = l.split_once(" | ").unwrap();
                let v: Vec<&str> = head.split(' ').collect();
                (v[0].to_string(), v[1].parse().unwrap(), v[2].parse().unwrap(), v[3].parse().unwrap(), text.to_string())
            })
            .collect()
    }

    /// The panel's text in one colour, lines joined by spaces.
    fn panel_text(&self, colour: &str) -> String {
        self.panel().into_iter().filter(|p| p.0 == colour).map(|p| p.4).collect::<Vec<_>>().join(" ")
    }
}

/// Runs the editor on `city` with the key script (after the command-line `extra`), writes the window picture to
/// `png` and returns the dump.
fn run(g: &Path, city: &str, script: &str, extra: &[&str], png: &Path) -> Dump {
    let o = Command::new(env!("CARGO_BIN_EXE_editor"))
        .arg("--game-dir")
        .arg(g)
        .arg(city)
        .args(extra)
        .arg("--keys")
        .arg(script)
        .arg("--png")
        .arg(png)
        .arg("--dump")
        .output()
        .expect("editor runs");
    assert!(o.status.success(), "editor --keys {script:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    Dump(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn keys(g: &Path, city: &str, script: &str) -> Dump {
    let png = std::env::temp_dir().join(format!("opengoc-editor-keys-{}-{:x}.png", std::process::id(), hash(script)));
    let d = run(g, city, script, &[], &png);
    let _ = std::fs::remove_file(&png);
    d
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// The keys that save to `path` (Ctrl+S, clear the suggested path, type it, Enter).
fn save_keys(path: &Path) -> String {
    format!(" Ctrl+S Backspace*300 \"{}\" Enter", path.display())
}

fn cli(g: &Path, args: &[&str]) {
    let o = Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).args(args).output().expect("editor runs");
    assert!(o.status.success(), "editor {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// Every edit key does what the same edit on the command line does: the file saved from the window (Ctrl+S) equals
/// the file `--save-as` writes.
#[test]
fn every_edit_key_matches_its_command_line_edit() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("match");
    let cases: &[(&str, &str, &str, &[&str])] = &[
        ("L", SAVE, "pin:101,62 L", &["--lot", "101,62"]),
        ("W", SAVE, "pin:16,6 W pin:17,6", &["--swap", "16,6:17,6"]),
        ("W multi", SAVE, "pin:166,2 W pin:166,12", &["--multi", "166,2:166,12"]),
        ("B", SAVE26, "pin:47,18 B pin:16,6", &["--build", "47,18:16,6"]),
        ("X", SAVE, "pin:177,57 X", &["--remove", "177,57"]),
        ("Shift+X", SAVE, "pin:37,12 Shift+X", &["--clear-block", "37,12"]),
        // K copies the nearest park block's layout: block (7, 0), template tile 37,2
        ("K", SAVE, "pin:37,12 Shift+X K", &["--clear-block", "37,12", "--park", "37,12:37,2"]),
        ("Shift+K", SAVE, "pin:177,67 Shift+X Shift+K", &["--clear-block", "177,67", "--sell-lots", "177,67"]),
        ("M", SAVE, "pin:7,57 M", &["--move-hq", "0:7,57"]),
        ("Shift+M", SAVE, "pin:18,12 Shift+M", &["--new-hq", "0:18,12"]),
        ("Ctrl+Shift+M", SAVE, "pin:18,12 Ctrl+Shift+M", &["--new-hq", "0:18,12:lt"]),
        ("O", SAVE, "pin:16,6 O", &["--close", "16,6"]),
        ("O twice", SAVE, "pin:16,6 O O", &["--close", "16,6", "--open", "16,6"]),
        ("F", SAVE, "pin:16,6 F", &["--sell", "16,6"]),
        ("P", SAVE, "pin:16,6 P", &["--owner", "1:16,6"]),
        ("Shift+P", SAVE, "pin:16,6 Shift+P", &["--controller", "0:16,6"]),
        // N: the row street of tile 16,6 (6 / 5 = 1); Tab: its column street (16 / 5 = 3)
        ("N", SAVE, "pin:16,6 N Backspace*40 \"Editor st\" Enter", &["--rename", "h:1:Editor st"]),
        ("N Tab", SAVE, "pin:16,6 N Tab Backspace*40 \"Key ave\" Enter", &["--rename", "v:3:Key ave"]),
        // hovered, not pinned
        ("L hover", SAVE, "tile:101,62 L", &["--lot", "101,62"]),
        ("undo redo", SAVE, "pin:101,62 L Ctrl+Z Ctrl+Y", &["--lot", "101,62", "--undo", "--redo"]),
    ];
    let mut failed = Vec::new();
    for (n, (name, city, script, args)) in cases.iter().enumerate() {
        let a = dir.join(format!("{n}-keys.sav"));
        let b = dir.join(format!("{n}-cli.sav"));
        let d = keys(&g, city, &format!("{script}{}", save_keys(&a)));
        let mut cl: Vec<&str> = vec![city];
        cl.extend_from_slice(args);
        let bs = b.to_string_lossy().into_owned();
        cl.extend_from_slice(&["--save-as", &bs]);
        cli(&g, &cl);
        let ok = d.get("msg").starts_with("ok: saved") && d.get("dirty") == "false" && d.get("mode") == "Normal";
        let same = std::fs::read(&a).ok() == std::fs::read(&b).ok();
        if !ok || !same || !a.exists() {
            failed.push(format!("{name}: saved {ok}, same file {same}\n{}", d.0.lines().filter(|l| !l.starts_with("panel")).collect::<Vec<_>>().join("\n")));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// The result of each key in the panel: the message (green) and the unsaved mark, the dirty flag, undo.
#[test]
fn edit_keys_report_and_undo() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    for (script, want) in [
        ("pin:101,62 L", "cleared 101,62 to a lot"),
        ("pin:16,6 W pin:17,6", "swapped the looks of 16,6 and 17,6"),
        ("pin:16,6 O", "closed the business at 16,6"),
        ("pin:16,6 F", "put up for sale"),
        ("pin:7,57 M", "moved gang 0's HQ from 157,37 to 7,57"),
        ("pin:18,12 Ctrl+Shift+M", "run by a new HQ lieutenant"),
    ] {
        let d = keys(&g, SAVE, script);
        assert!(d.get("msg").starts_with("ok: ") && d.get("msg").contains(want), "{script}: {}", d.get("msg"));
        assert!(d.panel_text("80FF80").contains(want), "{script}: green message");
        assert_eq!(d.get("dirty"), "true", "{script}");
        assert!(d.panel_text("FFB060").contains("unsaved changes"), "{script}");
        assert!(d.get("title").ends_with("* (unsaved changes)"), "{script}");
        // Ctrl+Z takes it back: clean again, redo possible
        let d = keys(&g, SAVE, &format!("{script} Ctrl+Z"));
        assert_eq!((d.get("msg"), d.get("dirty"), d.get("undo"), d.get("redo")), ("ok: undone", "false", "false", "true"), "{script} Ctrl+Z");
        let d = keys(&g, SAVE, &format!("{script} Ctrl+Z Ctrl+Y"));
        assert_eq!((d.get("msg"), d.get("dirty"), d.get("redo")), ("ok: redone", "true", "false"), "{script} Ctrl+Z Ctrl+Y");
    }
    let d = keys(&g, SAVE, "Ctrl+Z");
    assert_eq!(d.get("msg"), "ok: nothing to undo");
    let d = keys(&g, SAVE, "Ctrl+Y");
    assert_eq!(d.get("msg"), "ok: nothing to redo");
}

/// Refused edits show their reason in red and change nothing.
#[test]
fn refusals_are_red_and_change_nothing() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    for (city, script, want) in [
        (SAVE, "pin:47,18 L", "refused"),
        (SAVE, "pin:16,6 Shift+K", "no lot run by a gang"),
        (SAVE, "pin:16,6 M", "no gang can move its HQ"),
        (SAVE, "pin:101,62 O", "refused"),
        (SAVE, "pin:101,62 F", "refused"),
        (SAVE, "pin:16,6 W pin:16,6", "same tile"),
        (SAVE, "pin:16,6 K", "block"),
        (SAVE26, "pin:16,6 B pin:17,6", "refused"),
        (SAVE, "N", "point at a tile"),
        (SAVE, "W", "point at a building"),
        (SAVE, "L", "point at a one-tile business"),
        (SAVE, "X", "point at a building"),
        (SAVE, "B", "point at a lot"),
        (SAVE, "M", "point at a building"),
        (SAVE, "P", "point at a building"),
        ("new:1", "pin:16,6 L", "refused"),
    ] {
        let d = keys(&g, city, script);
        assert!(d.get("msg").starts_with("error: ") && d.get("msg").contains(want), "{city} {script}: {}", d.get("msg"));
        assert!(d.panel_text(RED).contains(want), "{city} {script}: not in red: {}", d.panel_text(RED));
        assert_eq!(d.get("dirty"), "false", "{city} {script}");
        assert_eq!(d.get("undo"), "false", "{city} {script}");
    }
}

/// A generated city (`new:<seed>`) has a file model: it is edited and saved like a file.
#[test]
fn generated_city_edits_and_saves() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("newcity");
    let out = dir.join("New city 1.01");
    let d = keys(&g, "new:1", &format!("pin:16,6 N Backspace*40 \"Key st\" Enter{}", save_keys(&out)));
    assert!(d.get("msg").starts_with("ok: saved"), "{}", d.get("msg"));
    assert!(out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A click pins the tile under the mouse, a click on it again or Space frees it; the hover follows the mouse; a
/// click off the map keeps the pin.
#[test]
fn pin_with_a_click() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let d = keys(&g, SAVE, "pin:16,6");
    assert_eq!((d.get("pinned"), d.get("hover")), ("16,6", "16,6"));
    assert!(d.panel_text("909090").contains("(pinned: click or Space to free)"));
    assert!(d.panel().iter().any(|p| p.4 == "Tile 16,6: kind 3 (business)" || p.4.starts_with("Tile 16,6")), "info of the pinned tile");
    let d = keys(&g, SAVE, "pin:16,6 tile:30,30");
    assert_eq!((d.get("pinned"), d.get("hover")), ("16,6", "30,30"));
    assert!(d.panel().iter().any(|p| p.4.starts_with("Tile 16,6")), "the pinned tile's info stays while the mouse moves on");
    assert_eq!(keys(&g, SAVE, "pin:16,6 pin:16,6").get("pinned"), "-");
    assert_eq!(keys(&g, SAVE, "pin:16,6 Space").get("pinned"), "-");
    assert_eq!(keys(&g, SAVE, "pin:16,6 pin:20,8").get("pinned"), "20,8");
    // the panel is not the map: the pin stays
    assert_eq!(keys(&g, SAVE, "pin:16,6 click:900,300").get("pinned"), "16,6");
}

/// W and B pick the second building with a click; while picking, the building under the mouse is highlighted
/// (all tiles of a multi-tile one), W / Esc cancel, a click off the map keeps picking.
#[test]
fn pick_with_highlight() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("pick");
    // the tile marks are white (the block frame yellow)
    let white = |png: &Path| {
        let (w, _, px) = decode(&std::fs::read(png).unwrap());
        // the map area (left of the panel, below the title bar)
        px.iter().enumerate().filter(|(i, &p)| i % w < 1024 - 280 && i / w >= 20 && p == 0xFFFFFF).count()
    };
    let (a, b, c) = (dir.join("a.png"), dir.join("b.png"), dir.join("c.png"));
    let plain = run(&g, SAVE, "pin:166,2 tile:166,12", &[], &a);
    let picking = run(&g, SAVE, "pin:166,2 W tile:166,12", &[], &b);
    assert_eq!(picking.get("mode"), "Swap { from: (166, 2) }");
    assert!(picking.panel_text("FFE080").contains("Swap the look of the multi-tile building at 166,2 with: click the other one"));
    let (ya, yb) = (white(&a), white(&b));
    assert!(yb > ya, "picking marks the whole buildings: {yb} white pixels vs {ya}");
    let build = run(&g, SAVE26, "pin:47,18 B tile:16,6", &[], &c);
    assert_eq!(build.get("mode"), "Build { lot: (47, 18) }");
    assert!(build.panel_text("FFE080").contains("Build on the lot at 47,18: click a one-tile building to copy"));
    assert_eq!(keys(&g, SAVE, "pin:16,6 W Esc").get("msg"), "ok: cancelled");
    assert_eq!(keys(&g, SAVE, "pin:16,6 W W").get("mode"), "Normal");
    assert_eq!(keys(&g, SAVE26, "pin:47,18 B Esc").get("mode"), "Normal");
    let d = keys(&g, SAVE, "pin:16,6 W click:900,300");
    assert_eq!((d.get("mode"), d.get("dirty")), ("Swap { from: (16, 6) }", "false"));
    // W picks the hovered building when nothing is pinned, and pins it
    let d = keys(&g, SAVE, "tile:16,6 W");
    assert_eq!((d.get("mode"), d.get("pinned")), ("Swap { from: (16, 6) }", "16,6"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// N opens the street name entry (its key's own character is not typed), Tab switches to the column street,
/// Backspace deletes, Esc cancels, a refused name keeps the entry open with the reason in red.
#[test]
fn rename_entry() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let d = keys(&g, SAVE, "pin:16,6 N");
    assert_eq!(d.get("mode"), "Rename { axis: Horizontal, tile: (16, 6), text: \"INGALLS ST\" }");
    assert!(d.panel_text("FFE080").contains("Rename the"));
    let d = keys(&g, SAVE, "pin:16,6 Shift+N");
    assert_eq!(d.get("mode"), "Rename { axis: Horizontal, tile: (16, 6), text: \"INGALLS ST\" }", "Shift+N's 'N' is not typed");
    let d = keys(&g, SAVE, "pin:16,6 N Tab");
    assert_eq!(d.get("mode"), "Rename { axis: Vertical, tile: (16, 6), text: \"MARYLAND AVE\" }");
    let d = keys(&g, SAVE, "pin:16,6 N Backspace*3 \"x\"");
    assert_eq!(d.get("mode"), "Rename { axis: Horizontal, tile: (16, 6), text: \"INGALLSx\" }");
    // the edit keys are typed, not run, in the entry
    let d = keys(&g, SAVE, "pin:16,6 N Backspace*20 L X W");
    assert_eq!((d.get("mode"), d.get("dirty")), ("Rename { axis: Horizontal, tile: (16, 6), text: \"lxw\" }", "false"));
    let d = keys(&g, SAVE, "pin:16,6 N Esc");
    assert_eq!((d.get("mode"), d.get("msg"), d.get("screen")), ("Normal", "ok: cancelled", "editor"));
    let d = keys(&g, SAVE, "pin:16,6 N Backspace*20 Enter");
    assert!(d.get("mode").starts_with("Rename"), "an empty name is refused and the entry stays: {}", d.get("mode"));
    assert!(!d.panel_text(RED).is_empty(), "the refusal in red");
    let d = keys(&g, SAVE, "pin:16,6 N Backspace*20 \"Editor st\" Enter");
    assert_eq!(d.get("msg"), "ok: renamed INGALLS ST to EDITOR ST");
}

/// Ctrl+S: the suggested path is never in the game install; a path in the install is refused in red (nothing is
/// written) and the entry stays; a temporary path saves, the unsaved mark goes and the panel tells how to play it.
#[test]
fn save_as_guard() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("save");
    let d = keys(&g, SAVE, "pin:101,62 L Ctrl+S");
    let m = d.get("mode");
    assert!(m.starts_with("SaveAs { text: \"") && m.contains("Edited Cities"), "{m}");
    let low = m.to_lowercase().replace("\\\\", "\\");
    let install = g.canonicalize().unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_lowercase();
    assert!(!low.contains(&install), "{m}");
    assert!(d.panel_text("FFE080").contains("Save as (never into the game folder):"));
    // into the game folder (the test's install copy): refused, nothing written
    let target = g.join("Saved Games").join("Editor keys test.011");
    let d = keys(&g, SAVE, &format!("pin:101,62 L{}", save_keys(&target)));
    assert!(d.get("mode").starts_with("SaveAs"), "the entry stays open: {}", d.get("mode"));
    assert!(d.get("msg").starts_with("error: refused:") && d.panel_text(RED).contains("inside the game install"), "{}", d.get("msg"));
    assert!(!target.exists(), "nothing written into the install");
    assert_eq!(d.get("dirty"), "true");
    // a folder name: refused
    let d = keys(&g, SAVE, &format!("pin:101,62 L Ctrl+S Backspace*300 \"{}\\\" Enter", dir.display()));
    assert!(d.get("msg").starts_with("error: ") && d.get("mode").starts_with("SaveAs"), "{}", d.get("msg"));
    // Esc cancels the entry, the city stays unsaved
    let d = keys(&g, SAVE, "pin:101,62 L Ctrl+S Esc");
    assert_eq!((d.get("mode"), d.get("msg"), d.get("dirty")), ("Normal", "ok: cancelled", "true"));
    // a temporary folder: saved
    let out = dir.join("sub").join("Week 25.011");
    let d = keys(&g, SAVE, &format!("pin:101,62 L{}", save_keys(&out)));
    assert!(out.exists(), "saved");
    assert_eq!((d.get("dirty"), d.get("mode")), ("false", "Normal"));
    assert!(d.get("msg").starts_with("ok: saved "));
    assert!(d.panel_text("909090").contains("To play it"), "the play note: {}", d.panel_text("909090"));
    assert!(!d.get("title").contains('*'));
    // the next Ctrl+S suggests the file saved to
    let d = keys(&g, SAVE, &format!("pin:101,62 L{} Ctrl+S", save_keys(&out)));
    assert!(d.get("mode").contains("sub\\\\Week 25.011"), "{}", d.get("mode"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ctrl+E exports the city as a scenario into the typed folder.
#[test]
fn export_key() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("export");
    let d = keys(&g, SAVE, "Ctrl+E");
    assert!(d.get("mode").starts_with("Export { text: "), "{}", d.get("mode"));
    let d = keys(&g, SAVE, &format!("Ctrl+E Backspace*300 \"{}\" Enter", dir.display()));
    assert!(d.get("msg").starts_with("ok: exported "), "{}", d.get("msg"));
    assert!(std::fs::read_dir(&dir).unwrap().count() >= 2, "the scenario files");
    let d = keys(&g, SAVE, &format!("Ctrl+E Backspace*300 \"{}\" Enter", g.display()));
    assert!(d.get("msg").starts_with("error: ") && d.get("mode").starts_with("Export"), "into the install: {}", d.get("msg"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Esc back to the list and the close box: at once without changes; with unsaved changes the first asks (in red)
/// and the same request again leaves; an edit, a save or an opened entry in between asks again.
#[test]
fn leaving_with_unsaved_changes_asks_first() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    assert_eq!(keys(&g, SAVE, "Esc").get("screen"), "list");
    assert_eq!(keys(&g, SAVE, "Esc Esc").get("screen"), "quit", "Esc on the list quits");
    assert_eq!(keys(&g, SAVE, "close").get("screen"), "quit");
    assert_eq!(keys(&g, SAVE, "pin:101,62 L Ctrl+Z Esc").get("screen"), "list", "undone back to the file: nothing to ask");
    let d = keys(&g, SAVE, "pin:101,62 L Esc");
    assert_eq!((d.get("screen"), d.get("asked")), ("editor", "Some(ToList)"));
    assert!(d.panel_text(RED).contains("Esc again goes back to the list without saving"));
    assert_eq!(keys(&g, SAVE, "pin:101,62 L Esc Esc").get("screen"), "list");
    let d = keys(&g, SAVE, "pin:101,62 L close");
    assert_eq!((d.get("screen"), d.get("asked")), ("editor", "Some(Close)"));
    assert!(d.panel_text(RED).contains("close the window again to quit without saving"));
    assert_eq!(keys(&g, SAVE, "pin:101,62 L close close").get("screen"), "quit");
    // the two questions do not mix
    assert_eq!(keys(&g, SAVE, "pin:101,62 L close Esc").get("screen"), "editor");
    assert_eq!(keys(&g, SAVE, "pin:101,62 L Esc close").get("screen"), "editor");
    // an edit in between asks again
    assert_eq!(keys(&g, SAVE, "pin:101,62 L Esc pin:16,6 O Esc").get("screen"), "editor");
    // closing during a text entry or a pick: the entry closes and the question shows
    let d = keys(&g, SAVE, "pin:101,62 L Ctrl+S close");
    assert_eq!((d.get("screen"), d.get("mode"), d.get("asked")), ("editor", "Normal", "Some(Close)"));
    let d = keys(&g, SAVE, "pin:101,62 L pin:16,6 W close");
    assert_eq!((d.get("screen"), d.get("mode")), ("editor", "Normal"));
    // Esc, then Ctrl+S and Esc to cancel the entry (the panel says "cancelled"), then Esc: asks again (bug fixed
    // in run 67 i: it went back to the list without the question)
    let d = keys(&g, SAVE, "pin:101,62 L Esc Ctrl+S Esc Esc");
    assert_eq!((d.get("screen"), d.get("asked")), ("editor", "Some(ToList)"));
    // after saving: leaves at once
    let dir = temp_dir("leave");
    let out = dir.join("w.011");
    assert_eq!(keys(&g, SAVE, &format!("pin:101,62 L{} Esc", save_keys(&out))).get("screen"), "list");
    assert_eq!(keys(&g, SAVE, &format!("pin:101,62 L{} close", save_keys(&out))).get("screen"), "quit");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The view keys and the mouse: arrows and right-drag pan, + / - / PgUp / PgDn / wheel zoom, Home fits, the
/// overlay toggles, S / Esc the street view.
#[test]
fn view_keys_and_mouse() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let base = keys(&g, SAVE, "");
    let (z0, c0) = (base.get("zoom").to_string(), base.get("cam").to_string());
    assert_eq!(keys(&g, SAVE, "Plus").get("zoom"), "1.00");
    assert_eq!(keys(&g, SAVE, "PgUp PgUp").get("zoom"), "1.50");
    assert_eq!(keys(&g, SAVE, "Plus Minus").get("zoom"), "0.50");
    assert_eq!(keys(&g, SAVE, "wheel:300,300,120").get("zoom"), "1.00");
    assert_eq!(keys(&g, SAVE, "wheel:900,300,120").get("zoom"), z0, "the wheel over the panel does not zoom");
    let d = keys(&g, SAVE, "Plus Home");
    assert_eq!((d.get("zoom"), d.get("cam")), (z0.as_str(), c0.as_str()));
    assert_ne!(keys(&g, SAVE, "Plus Right").get("cam"), keys(&g, SAVE, "Plus").get("cam"));
    assert_ne!(keys(&g, SAVE, "Plus rdrag:300,300,200,250").get("cam"), keys(&g, SAVE, "Plus").get("cam"));
    assert_eq!(keys(&g, SAVE, "G R V T H").get("toggles"), "grid true roads true river true territory true hq true");
    assert_eq!(keys(&g, SAVE, "G G").get("toggles"), "grid false roads false river false territory false hq false");
    let d = keys(&g, SAVE, "pin:16,6 S");
    assert_eq!(d.get("street"), "true");
    assert!(d.panel_text("909090").contains("S / Esc back to the plan"));
    let d = keys(&g, SAVE, "pin:16,6 S Esc");
    assert_eq!((d.get("street"), d.get("screen")), ("false", "editor"));
    // an edit key in the street view acts on the pinned tile
    assert_eq!(keys(&g, SAVE, "pin:101,62 S L").get("msg"), "ok: cleared 101,62 to a lot");
}

/// The panel's text fits the window: no line runs past the right edge or the bottom, and no two lines overlap
/// (the tile's information stops above the key help).
#[test]
fn panel_text_fits_the_window() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    for script in [
        "",
        "pin:157,37",
        "pin:16,6 N",
        "pin:16,6 N Tab",
        "pin:166,2 W tile:166,12",
        "pin:101,62 L Ctrl+S",
        "pin:101,62 L Esc",
        "pin:47,18 L",
        "Ctrl+E",
        "pin:16,6 S",
        "G R V T H pin:177,57",
    ] {
        let d = keys(&g, SAVE, script);
        let mut ys = Vec::new();
        for (_, x, y, w, text) in d.panel() {
            assert!(x + w <= 1024 - 4, "{script:?}: {text:?} runs to x {} (window 1024)", x + w);
            assert!(y + 13 <= 768, "{script:?}: {text:?} below the window (y {y})");
            ys.push((y, text));
        }
        ys.sort();
        for p in ys.windows(2) {
            assert!(p[1].0 - p[0].0 >= 12, "{script:?}: {:?} and {:?} overlap", p[0], p[1]);
        }
        // the key help names every edit key
        let help = d.panel_text("909090");
        for k in ["N rename", "W swap", "L business", "B build", "K park", "Shift+K", "X remove", "Shift+X", "M move HQ", "Shift+M", "Ctrl+Shift+M", "O open", "F for sale", "P / Shift+P", "Ctrl+Z", "Ctrl+S", "Ctrl+E"] {
            assert!(help.contains(k), "{script:?}: the key help lacks {k}: {help}");
        }
    }
}

/// The scripted input's own checks: unknown steps and tiles off the screen stop with an error.
#[test]
fn script_errors() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    for bad in ["Ctrl+Q+", "foo", "pin:1", "tile:900,900", "\"open"] {
        let png = std::env::temp_dir().join(format!("opengoc-editor-keys-{}-bad.png", std::process::id()));
        let o = Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(&g).arg(SAVE).arg("--keys").arg(bad).arg("--png").arg(&png).output().unwrap();
        assert!(!o.status.success(), "{bad:?} accepted");
        assert!(String::from_utf8_lossy(&o.stderr).contains("--keys"), "{bad:?}");
    }
}

/// The RGB pixels of a PNG written by `platform::png::encode` (stored deflate blocks, filter 0): (w, h, pixels).
fn decode(png: &[u8]) -> (usize, usize, Vec<u32>) {
    let (mut i, mut w, mut h, mut z) = (8, 0, 0, Vec::new());
    while i + 8 <= png.len() {
        let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        let kind = &png[i + 4..i + 8];
        let data = &png[i + 8..i + 8 + len];
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize;
                h = u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize;
            }
            b"IDAT" => z.extend_from_slice(data),
            _ => {}
        }
        i += 12 + len;
    }
    let mut raw = Vec::new();
    let mut j = 2;
    loop {
        let last = z[j] & 1 != 0;
        let n = u16::from_le_bytes([z[j + 1], z[j + 2]]) as usize;
        raw.extend_from_slice(&z[j + 5..j + 5 + n]);
        j += 5 + n;
        if last {
            break;
        }
    }
    let px = raw
        .chunks_exact(1 + 3 * w)
        .flat_map(|row| row[1..].chunks_exact(3).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect::<Vec<_>>())
        .collect();
    (w, h, px)
}
