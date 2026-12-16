// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 66 b: `editor --park X,Y:TX,TY` (Make park, `src/blocks.rs`, the window's key K) headless: edit a shipped
//! file, save it, load it again, check it, open it in the editor again, undo = the shipped bytes, refusals write
//! nothing. Reads the install copy in `re/original` at test time (skips when missing).

use editor_core::City;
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
fn park_save_reload_undo() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let dir = temp_dir("park");
    let out = dir.join(SAVE);
    // block (2, 0) takes the layout of block (0, 0)
    let o = editor(&g, &[SAVE, "--park", "12,2:2,2", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("made block (2, 0) a park"));
    let c = City::from_bytes(&std::fs::read(&out).unwrap()).unwrap();
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    for (dx, dy) in [(1, 1), (2, 2), (3, 3), (1, 3)] {
        let (a, b) = (c.tile(10 + dx, dy).unwrap(), c.tile(dx, dy).unwrap());
        assert_eq!((a.kind, a.look), (b.kind, b.look));
    }
    let png = dir.join("map.png");
    let o = editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let back = dir.join("back.011");
    let o = editor(&g, &[SAVE, "--park", "12,2:2,2", "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn park_refusals_write_nothing() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("parkno");
    let out = dir.join("x.011");
    for (arg, want) in [("17,7:2,2", "a gang holds tiles"), ("20,0:2,2", "type 0x23"), ("12,2:17,7", "not a park"), ("12,2", "expected X,Y:X2,Y2")] {
        let o = editor(&g, &[SAVE, "--park", arg, "--save-as", out.to_str().unwrap()]);
        assert!(!o.status.success(), "{arg}");
        assert!(String::from_utf8_lossy(&o.stderr).contains(want), "{arg}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
