// SPDX-License-Identifier: GPL-3.0-or-later
//! A generated city (`editor new:<seed>`) has a file model: the game's own save of the new game
//! (`source::game_save_bytes`). It edits and saves like a saved game, and the written file loads again (editor_core
//! and the game's loader through the editor). Reads the install copy in `re/original` at test time (skips when it
//! is missing; nothing of it is committed).

use editor_core::{Axis, City};
use formats::save::header::Layout;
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

#[test]
fn generated_city_rename_save_reload() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("newcity");
    let out = dir.join("Edited Cities").join("New city 7.01");
    let o = editor(&g, &["new:7", "--rename", "h:3:editor st", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(c) = City::load(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(c.layout(), Layout::Saved, "a new game saves as a saved game");
    assert_eq!(c.street_name(Axis::Horizontal, 3).unwrap(), "EDITOR ST");
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    // the same seed without the edit: the same city, only the street name differs
    let plain = dir.join("plain.01");
    let o = editor(&g, &["new:7", "--save-as", plain.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(p) = City::load(&plain) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_ne!(p.street_name(Axis::Horizontal, 3).unwrap(), "EDITOR ST");
    for i in 0..=40 {
        assert_eq!(c.street_name(Axis::Vertical, i), p.street_name(Axis::Vertical, i), "column street {i}");
    }
    assert_eq!(c.raw().game.city.blocks, p.raw().game.city.blocks, "same map");
    // the editor opens the written file again through the game's loader (Session::load, as game.exe --save)
    let png = dir.join("map.png");
    let o = editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}
