// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor's edit path headless (`editor --rename / --swap / --undo / --save-as`, the same `edit::Edit::run` and
//! `City::save_as` the window's N / W / Ctrl+Z / Ctrl+S use): edit a shipped save, save it to a temporary folder,
//! load the written file again and check it. Reads the install copy in `re/original` at test time (skips when it
//! is missing; nothing of it is committed).

use editor_core::{Axis, City};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opengoc-editor-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn editor(g: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).args(args).output().expect("editor runs")
}

const SAVE: &str = "Week 25.011";

#[test]
fn rename_save_reload() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(src) = City::load(&g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_ne!(src.street_name(Axis::Horizontal, 3).unwrap(), "EDITOR ST");
    let dir = temp_dir("rename");
    // a new folder below the temp folder: Save As creates it
    let out = dir.join("Edited Cities").join(SAVE);
    let o = editor(&g, &[SAVE, "--rename", "h:3:editor st", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains("to EDITOR ST") && text.contains("To play it"), "{text}");
    // reload: the name is there, nothing else of the street table changed, the file validates
    let Ok(c) = City::load(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(c.street_name(Axis::Horizontal, 3).unwrap(), "EDITOR ST");
    for i in 0..=32 {
        if i != 3 {
            assert_eq!(c.street_name(Axis::Horizontal, i), src.street_name(Axis::Horizontal, i), "row street {i}");
        }
    }
    for i in 0..=40 {
        assert_eq!(c.street_name(Axis::Vertical, i), src.street_name(Axis::Vertical, i), "column street {i}");
    }
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    // and the editor opens the written file again (the game's loader, Session::load)
    let png = dir.join("map.png");
    let o = editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undo_redo_and_swap() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let dir = temp_dir("undo");
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("undone.011");
    let b = dir.join("redone.011");
    let o = editor(
        &g,
        &[SAVE, "--rename", "v:5:NEW AVE", "--swap", "16,6:17,6", "--undo", "--undo", "--save-as", a.to_str().unwrap(), "--redo", "--redo", "--save-as", b.to_str().unwrap()],
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // both edits undone: the file is the shipped one byte for byte
    assert!(std::fs::read(&a).unwrap() == orig, "undo back to the opened file");
    let Ok(c) = City::load(&b) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(c.street_name(Axis::Vertical, 5).unwrap(), "NEW AVE");
    let Ok(s) = City::load(&g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let (ta, tb) = (c.tile(16, 6).unwrap(), c.tile(17, 6).unwrap());
    assert_eq!((ta.look, tb.look), (s.tile(17, 6).unwrap().look, s.tile(16, 6).unwrap().look));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refused_edits_and_targets() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("refuse");
    // an invalid name: refused by editor_core, nothing written
    let out = dir.join("x.011");
    let o = editor(&g, &[SAVE, "--rename", "h:3:BAD_NAME", "--save-as", out.to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("refused"));
    assert!(!out.exists());
    // a target inside the game folder (here the install copy the test runs on): refused, nothing written
    // (also through `..`, in other letter case, and into a folder that does not exist yet)
    let mut targets = vec![
        g.join("Saved Games").join("editor-test.011"),
        g.join("editor-test.011"),
        g.join("Saved Games").join("..").join("editor-test.011"),
        g.join("No Such Folder").join("editor-test.011"),
    ];
    if cfg!(windows) {
        targets.push(PathBuf::from(g.to_string_lossy().to_uppercase()).join("SAVED GAMES").join("editor-test.011"));
    }
    for target in targets {
        let o = editor(&g, &[SAVE, "--rename", "h:3:OK ST", "--save-as", target.to_str().unwrap()]);
        assert!(!o.status.success(), "{}", target.display());
        assert!(String::from_utf8_lossy(&o.stderr).contains("inside the game install"), "{}", String::from_utf8_lossy(&o.stderr));
        assert!(!target.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

const SAVE26: &str = "Week 26.012";

#[test]
fn lot_build_and_multi_swap_save_reload() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("lotbuild");
    std::fs::create_dir_all(&dir).unwrap();
    let saves = g.join("Saved Games");
    // L: Week 25.011 (101, 62) becomes a lot
    let out = dir.join("lot.011");
    let o = editor(&g, &[SAVE, "--lot", "101,62", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("cleared 101,62 to a lot"));
    let Ok(src) = City::load(&saves.join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let Ok(c) = City::load(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(src.tile(101, 62).unwrap().kind, 3);
    assert_eq!(c.tile(101, 62).unwrap().kind, 1);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    // the editor opens the written file again
    let png = dir.join("lot.png");
    assert!(editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]).status.success());

    // B: Week 26.012 ring lot (47, 18) gets a building copied from (16, 6)
    let out = dir.join("build.012");
    let o = editor(&g, &[SAVE26, "--build", "47,18:16,6", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(src) = City::load(&saves.join(SAVE26)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let Ok(c) = City::load(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(src.tile(47, 18).unwrap().kind, 1);
    assert_eq!(c.tile(47, 18).unwrap().kind, 3);
    assert_eq!(c.tile(47, 18).unwrap().look, src.tile(16, 6).unwrap().look);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let png = dir.join("build.png");
    assert!(editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]).status.success());

    // W on a multi-tile building: Week 25.011 (166, 2) and (166, 12) swap looks tile by tile
    let out = dir.join("multi.011");
    let o = editor(&g, &[SAVE, "--multi", "166,2:166,12", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(src) = City::load(&saves.join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let Ok(c) = City::load(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    let (ga, gb) = (src.building_group((166, 2)).unwrap(), src.building_group((166, 12)).unwrap());
    assert!(ga.len() > 1 && ga.len() == gb.len());
    for (a, b) in ga.iter().zip(&gb) {
        assert_eq!(c.tile(a.0, a.1).unwrap().look, src.tile(b.0, b.1).unwrap().look);
        assert_eq!(c.tile(b.0, b.1).unwrap().look, src.tile(a.0, a.1).unwrap().look);
    }
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let png = dir.join("multi.png");
    assert!(editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]).status.success());

    // undo restores the shipped file byte for byte
    let back = dir.join("back.011");
    let o = editor(&g, &[SAVE, "--lot", "101,62", "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(std::fs::read(&back).unwrap() == std::fs::read(saves.join(SAVE)).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lot_build_multi_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("lotrefuse");
    let out = dir.join("x.011");
    let refused = |args: &[&str]| {
        let mut a = vec![SAVE];
        a.extend_from_slice(args);
        a.extend_from_slice(&["--save-as", out.to_str().unwrap()]);
        let o = editor(&g, &a);
        assert!(!o.status.success(), "{args:?}");
        let e = String::from_utf8_lossy(&o.stderr).to_string();
        assert!(e.contains("refused") || e.contains("expected"), "{e}");
        assert!(!out.exists());
    };
    refused(&["--lot", "0,0"]); // a street tile
    refused(&["--lot", "5000,5000"]); // off the map
    refused(&["--lot", "x"]); // not a tile
    refused(&["--build", "101,62:16,6"]); // not a lot
    refused(&["--multi", "166,2:16,6"]); // a one-tile building is not a multi-tile one
    refused(&["--multi", "166,2"]);
    let _ = std::fs::remove_dir_all(&dir);
}
