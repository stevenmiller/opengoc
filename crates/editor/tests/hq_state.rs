// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 65 b: `editor --move-hq G:X,Y` (Move HQ on the game's World, `src/hq.rs`) and the building state edits
//! `--close / --open / --sell / --unsell` headless (the same `edit::Edit::run` the window's M / O / F keys use): edit
//! a shipped file, save it to a temporary folder, load it again, check it and open it in the editor again. Reads the
//! install copy in `re/original` at test time (skips when it is missing; nothing of it is committed).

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

fn chunk_diff(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (ca, cb) = (formats::chunks::load_packed(a).unwrap(), formats::chunks::load_packed(b).unwrap());
    ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect()
}

const SAVE: &str = "Week 25.011";

#[test]
fn move_hq_save_reload() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let src = City::from_bytes(&orig).unwrap();
    assert_eq!(src.hqs()[0], Some((157, 37)));
    let dir = temp_dir("movehq");
    let out = dir.join(SAVE);
    let o = editor(&g, &[SAVE, "--move-hq", "0:7,57", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains("moved gang 0's HQ from 157,37 to 7,57"), "{text}");
    let Ok(file) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c = City::from_bytes(&file).unwrap();
    assert_eq!(c.hqs()[0], Some((7, 57)));
    // the hideaway, the other gangs and the map stay; the new targets list the old HQ building
    assert_eq!(c.hideaways(), src.hideaways());
    assert_eq!(&c.hqs()[1..], &src.hqs()[1..]);
    assert!(c.hq_targets(0).contains(&(157, 37)));
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    // only chunk 6 changes: gang 0 and its people (positions, homes); the tile people lists are not saved
    assert_eq!(chunk_diff(&orig, &file), vec![6]);
    // the editor opens the written file again (the game's loader)
    let png = dir.join("map.png");
    let o = editor(&g, &[out.to_str().unwrap(), "--hq", "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // move + undo = the shipped file
    let back = dir.join("back.011");
    let o = editor(&g, &[SAVE, "--move-hq", "0:7,57", "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn building_state_save_reload() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let dir = temp_dir("state");
    let out = dir.join(SAVE);
    let o = editor(&g, &[SAVE, "--close", "16,6", "--sell", "16,6", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains("closed the business at 16,6") && text.contains("put up for sale"), "{text}");
    let Ok(file) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c = City::from_bytes(&file).unwrap();
    let s = c.building_state((16, 6)).unwrap();
    assert!(s.closed && !s.open && s.for_sale, "{s:?}");
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert_eq!(chunk_diff(&orig, &file), vec![2]);
    // reopen the saved file, undo both edits there: the shipped file again
    let back = dir.join("back.011");
    let o = editor(&g, &[out.to_str().unwrap(), "--unsell", "16,6", "--open", "16,6", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn move_hq_and_state_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("refusals");
    let out = dir.join("x.011");
    for args in [
        vec![SAVE, "--move-hq", "1:7,57"],        // gang 1 does not own (7, 57)
        vec![SAVE, "--move-hq", "0:157,37"],      // already the HQ
        vec![SAVE, "--move-hq", "0:16,6"],        // a legal business
        vec![SAVE, "--move-hq", "5:7,57"],        // no gang 5
        vec![SAVE, "--move-hq", "0-7,57"],        // bad syntax
        vec!["Scene1.dat", "--move-hq", "0:7,57"], // scenarios: no other HQ building
        vec![SAVE, "--sell", "157,37"],           // an HQ
        vec![SAVE, "--close", "0,0"],             // no business
        vec![SAVE, "--open", "x"],                // bad syntax
    ] {
        let mut a = args.clone();
        a.extend(["--save-as", out.to_str().unwrap()]);
        let o = editor(&g, &a);
        assert!(!o.status.success(), "{args:?} was accepted");
        assert!(!out.exists(), "{args:?} wrote a file");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
