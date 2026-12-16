// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 68 b: `editor --merge-lot X,Y:X2,Y2:TX,TY` (with `--lot-template <file>`) and the window's key Shift+U (Merge
//! blocks into a lot group, `src/blocks.rs`, `editor_core::City::merge_lot`) headless: split then merge gives the
//! shipped bytes back, a merge with another city's lot saves / reloads / validates / reopens, undo, the key saves the
//! same file as the command line, refusals write nothing. Reads the install copy in `re/original` at test time (skips
//! when missing).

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
/// `Week 25.011`'s 4 x 2 big lot at blocks (28..31, 29..30) (a tile of it, its two corner tiles) and the park block
/// (29, 31) its split takes.
const LOT: &str = "147,147";
const SPLIT: &str = "147,147:147,157";
const RECT: &str = "140,145:159,154";

#[test]
fn split_then_merge_and_another_citys_lot() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let dir = temp_dir("mergelot");
    let save_path = g.join("Saved Games").join(SAVE);
    // split, then merge with the same lot group of the shipped file: the shipped bytes
    let out = dir.join(SAVE);
    let m = format!("{RECT}:{LOT}");
    let o = editor(&g, &[SAVE, "--split-lot", SPLIT, "--lot-template", save_path.to_str().unwrap(), "--merge-lot", &m, "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("merged blocks (28, 29)..(31, 30) into one lot group"), "{}", String::from_utf8_lossy(&o.stdout));
    assert!(String::from_utf8_lossy(&o.stdout).contains("3 junction(s) removed, 0 new"));
    assert_eq!(std::fs::read(&out).unwrap(), orig);
    // split, then merge with Tutorial1's 4 x 2 lot at blocks (23..26, 1..2)
    let t1 = g.join("Tutorials/Tutorial1.dat");
    let split = dir.join("split.011");
    let o = editor(&g, &[SAVE, "--split-lot", SPLIT, "--save-as", split.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = dir.join("t1.011");
    let m = format!("{RECT}:117,7");
    let o = editor(&g, &[SAVE, "--split-lot", SPLIT, "--lot-template", t1.to_str().unwrap(), "--merge-lot", &m, "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let c = City::from_bytes(&std::fs::read(&out).unwrap()).unwrap();
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert_eq!(c.lot_group((29, 29)).unwrap(), (29..31).flat_map(|y| (28..32).map(move |x| (x, y))).collect::<Vec<_>>());
    let Ok(t) = City::load(&t1) else { eprintln!("skipped: private game data is not in this install"); return; };
    for (bx, by) in [(28u32, 29u32), (31, 30)] {
        assert_eq!(c.raw().game.city.blocks[(by * 40 + bx) as usize].v_64, t.raw().game.city.blocks[((by - 28) * 40 + bx - 5) as usize].v_64);
        for (dx, dy) in [(0, 0), (2, 0), (1, 1), (2, 2), (4, 4)] {
            let (a, b) = (c.tile(bx * 5 + dx, by * 5 + dy).unwrap(), t.tile((bx - 5) * 5 + dx, (by - 28) * 5 + dy).unwrap());
            assert_eq!((a.kind, a.look), (b.kind, b.look));
        }
    }
    for v in [1259usize, 1260, 1261] {
        assert!(c.raw().game.city.slots[v].is_none());
    }
    let png = dir.join("map.png");
    let o = editor(&g, &[out.to_str().unwrap(), "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // undo: the split file
    let back = dir.join("back.011");
    let o = editor(&g, &[SAVE, "--split-lot", SPLIT, "--lot-template", t1.to_str().unwrap(), "--merge-lot", &m, "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), std::fs::read(&split).unwrap());
    // the window: U splits, Shift+U from the pinned corner to the pointed one takes the city as opened (no 4 x 2
    // lot is left in the city): the shipped bytes
    let keys = dir.join("keys.011");
    let script = format!("pin:{LOT} U pin:140,145 tile:159,154 Shift+U Ctrl+S Backspace*300 \"{}\" Enter", keys.display());
    let o = editor(&g, &[SAVE, "--keys", &script, "--png", png.to_str().unwrap(), "--dump"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(dump_get(&o, "msg").starts_with("ok: saved"), "{}", dump_get(&o, "msg"));
    assert_eq!(std::fs::read(&keys).unwrap(), orig);
    let o = editor(&g, &[SAVE, "--keys", &format!("pin:{LOT} U pin:140,145 tile:159,154 Shift+U"), "--png", png.to_str().unwrap(), "--dump"]);
    let msg = dump_get(&o, "msg");
    assert!(msg.contains("merged blocks (28, 29)..(31, 30) into one lot group") && msg.contains("in the city as opened"), "{msg}");
    // two edits (the bytes are the file's, the undo history has both)
    assert_eq!(dump_get(&o, "dirty"), "true");
    let o = editor(&g, &[SAVE, "--keys", &format!("pin:{LOT} U pin:140,145 tile:159,154 Shift+U Ctrl+Z"), "--png", png.to_str().unwrap(), "--dump"]);
    assert_eq!((dump_get(&o, "msg"), dump_get(&o, "dirty")), ("ok: undone".to_string(), "true".to_string()));
    // refusals by key: red, nothing changed (no pinned corner; parks a gang holds tiles in)
    for (script, want) in [("tile:159,154 Shift+U", "pin a tile"), ("pin:135,145 tile:154,154 Shift+U", "a gang holds")] {
        let o = editor(&g, &[SAVE, "--keys", script, "--png", png.to_str().unwrap(), "--dump"]);
        let msg = dump_get(&o, "msg");
        assert!(msg.starts_with("error: ") && msg.contains(want), "{script}: {msg}");
        assert_eq!(dump_get(&o, "dirty"), "false");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn merge_lot_refusals_write_nothing() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("mergelotno");
    let out = dir.join("x.011");
    let t1 = g.join("Tutorials/Tutorial1.dat");
    let t1 = t1.to_str().unwrap();
    for (city, args, want) in [
        // the lot is not split: its blocks are lots already
        (SAVE, vec!["--lot-template", t1, "--merge-lot", "140,145:159,154:117,7"], "lot block already"),
        // one block
        (SAVE, vec!["--split-lot", SPLIT, "--lot-template", t1, "--merge-lot", "140,145:144,149:117,7"], "one block alone"),
        // 3 x 2 blocks, a 4 x 2 template
        (SAVE, vec!["--split-lot", SPLIT, "--lot-template", t1, "--merge-lot", "140,145:154,154:117,7"], "shape"),
        // the template tile is a park
        (SAVE, vec!["--split-lot", SPLIT, "--merge-lot", "140,145:159,154:147,157"], "template: block"),
        (SAVE, vec!["--merge-lot", "140,145:159,154"], "expected X,Y:X2,Y2:TX,TY"),
        (SAVE, vec!["--lot-template", "no such file.011", "--merge-lot", "140,145:159,154:117,7"], "no such file"),
        // Tutorial1: its parks on the bottom map edge have people walking in them
        ("Tutorial1.dat", vec!["--merge-lot", "75,150:94,159:117,7"], "people or vehicles stand there"),
    ] {
        let mut a = vec![city];
        a.extend(args.iter().copied());
        a.extend(["--save-as", out.to_str().unwrap()]);
        let o = editor(&g, &a);
        assert!(!o.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&o.stderr).contains(want), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
