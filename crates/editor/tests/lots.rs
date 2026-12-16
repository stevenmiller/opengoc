// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 67 j: `editor --split-lot X,Y:TX,TY` and the window's key U (Split a lot group into parks, `src/blocks.rs`,
//! `editor_core::City::split_lot`) headless: edit a shipped file, save it, load it again, check it, open it again,
//! undo = the shipped bytes, the key saves the same file as the command line, refusals write nothing. Reads the
//! install copy in `re/original` at test time (skips when missing).

use editor_core::City;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opengoc-editor-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn editor(g: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).args(args).output().expect("editor runs")
}

fn dump_get(out: &Output, key: &str) -> String {
    let k = format!("{key}: ");
    String::from_utf8_lossy(&out.stdout).lines().find_map(|l| l.strip_prefix(k.as_str()).map(str::to_string)).unwrap_or_default()
}

const SAVE: &str = "Week 25.011";
/// A tile of the 4 x 2 big lot at blocks (28..31, 29..30) of `Week 25.011`, and of the park block (29, 31) key U takes.
const LOT: &str = "147,147";
const PARK: &str = "147,157";

#[test]
fn split_lot_save_reload_undo() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let dir = temp_dir("splitlot");
    let out = dir.join(SAVE);
    let arg = format!("{LOT}:{PARK}");
    let o = editor(&g, &[SAVE, "--split-lot", &arg, "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("into 8 park block(s) (layout of block (29, 31)); 3 new junction(s)"));
    let c = City::from_bytes(&std::fs::read(&out).unwrap()).unwrap();
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let s = &c.raw().game.city;
    for bx in 28..32u32 {
        for by in 29..31u32 {
            assert_eq!(s.blocks[(by * 40 + bx) as usize].v_64, 0);
            for (dx, dy) in [(0, 0), (2, 0), (1, 1), (2, 2), (4, 4)] {
                let (a, b) = (c.tile(bx * 5 + dx, by * 5 + dy).unwrap(), c.tile(145 + dx, 155 + dy).unwrap());
                assert_eq!((a.kind, a.look), (b.kind, b.look));
            }
        }
    }
    // the three vertices inside the group have junction objects now
    for v in [1259usize, 1260, 1261] {
        assert!(s.slots[v].is_some());
    }
    assert!(c.lot_group((29, 29)).is_err());
    let png = dir.join("map.png");
    let o = editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let back = dir.join("back.011");
    let o = editor(&g, &[SAVE, "--split-lot", &arg, "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    // the window's key U (nearest park block it takes: (29, 31)) saves the same file as the command line
    let keys = dir.join("keys.011");
    let script = format!("pin:{LOT} U Ctrl+S Backspace*300 \"{}\" Enter", keys.display());
    let o = editor(&g, &[SAVE, "--keys", &script, "--png", png.to_str().unwrap(), "--dump"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(dump_get(&o, "msg").starts_with("ok: saved"), "{}", dump_get(&o, "msg"));
    assert_eq!(std::fs::read(&keys).unwrap(), std::fs::read(&out).unwrap());
    let o = editor(&g, &[SAVE, "--keys", &format!("pin:{LOT} U"), "--png", png.to_str().unwrap(), "--dump"]);
    assert!(dump_get(&o, "msg").contains("split the lot group of block (29, 29) into 8 park block(s)"), "{}", dump_get(&o, "msg"));
    assert_eq!(dump_get(&o, "dirty"), "true");
    let o = editor(&g, &[SAVE, "--keys", &format!("pin:{LOT} U Ctrl+Z"), "--png", png.to_str().unwrap(), "--dump"]);
    assert_eq!((dump_get(&o, "msg"), dump_get(&o, "dirty")), ("ok: undone".to_string(), "false".to_string()));
    // a refusal by key: red, nothing changed
    let o = editor(&g, &[SAVE, "--keys", "pin:137,147 U", "--png", png.to_str().unwrap(), "--dump"]);
    assert!(dump_get(&o, "msg").starts_with("error: ") && dump_get(&o, "msg").contains("not a lot block"), "{}", dump_get(&o, "msg"));
    assert_eq!(dump_get(&o, "dirty"), "false");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn split_lot_tutorial() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("splitlott");
    let out = dir.join("t.dat");
    // Tutorial2: the 2 x 2 lot at blocks (9..10, 7..8), template park block (9, 0)
    let o = editor(&g, &["Tutorial2.dat", "--split-lot", "47,37:47,2", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let c = City::from_bytes(&std::fs::read(&out).unwrap()).unwrap();
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert!(c.raw().game.city.slots[8 * 41 + 10].is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn split_lot_refusals_write_nothing() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("splitlotno");
    let out = dir.join("x.011");
    for (city, arg, want) in [
        (SAVE, "137,147:147,157", "not a lot block"),
        // beside the avenue row 10 (run 68 c: taken, but people walk on the lot)
        (SAVE, "112,37:147,157", "people or vehicles stand there"),
        (SAVE, "147,147:152,147", "not a park"),
        (SAVE, "147,147", "expected X,Y:X2,Y2"),
        // Tutorial1: someone stands on the 4 x 2 lot at blocks (23..26, 1..2)
        ("Tutorial1.dat", "122,7:122,2", "people or vehicles stand there"),
    ] {
        let o = editor(&g, &[city, "--split-lot", arg, "--save-as", out.to_str().unwrap()]);
        assert!(!o.status.success(), "{arg}");
        assert!(String::from_utf8_lossy(&o.stderr).contains(want), "{arg}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
