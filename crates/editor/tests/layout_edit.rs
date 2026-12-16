// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 72 h: tram avenue and river edits of a generated city (docs/map_editor.md section 20). `editor
//! new:<seed>:cols=..:rows=..:river=..` builds the seed's city with the chosen layout through the generator's own
//! code (`sim::new_city::LayoutEdit`): every derived table (river table, block types, street kinds, class bytes,
//! junction tiles and table, tram lines, bridges, buildings, people) is the generator's on the edited plan. Reads the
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
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn editor(g: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).args(args).output().expect("editor runs")
}

/// Builds `src` into `dir/<name>`: (file bytes, the layout line the editor prints).
fn build(g: &Path, dir: &Path, name: &str, src: &str) -> (Vec<u8>, String) {
    let out = dir.join(name);
    let o = editor(g, &[src, "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{src}: {}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    let layout = err.lines().find_map(|l| l.split_once(": layout ").map(|x| x.1.trim().to_string())).expect("layout line");
    (std::fs::read(&out).unwrap(), layout)
}

/// The tram avenue columns / rows of a city file, from its block types (0x23 column, 0x22 row, 0x24 crossing,
/// 0x25 bridge, 0x29 railway crossing).
fn avenues(c: &City) -> (Vec<u32>, Vec<u32>) {
    let t = |x: u32, y: u32| c.block(x, y).unwrap().block_type;
    let cols = (0..40).filter(|&x| (0..32).filter(|&y| matches!(t(x, y), 0x23 | 0x24 | 0x25)).count() >= 30).collect();
    let rows = (0..32).filter(|&y| (0..40).filter(|&x| matches!(t(x, y), 0x22 | 0x24 | 0x29)).count() >= 30).collect();
    (cols, rows)
}

#[test]
fn chosen_layout_builds_the_original_generator_city() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("layout");
    let (plain, spec) = build(&g, &dir, "plain.01", "new:7");
    assert_eq!(spec, "cols=6,11,26,38:rows=4,11,21,28:rail=35:station=24:river=3/3,1/1,2/1,6/0,0/3,2/2,0");
    // choosing the seed's own layout = the unedited city byte for byte
    let (same, _) = build(&g, &dir, "same.01", &format!("new:7:{spec}"));
    assert!(same == plain, "the seed's own layout chosen gives another file");
    let c = City::from_bytes(&plain).unwrap();
    assert_eq!(avenues(&c), (vec![6, 11, 26, 38], vec![4, 11, 21, 28]));

    // a tram avenue column and row moved: the generator's city on that plan, which passes every map check
    let (tram, spec) = build(&g, &dir, "tram.01", "new:7:cols=-,12,-,-:rows=-,-,23,-");
    assert_eq!(spec, "cols=6,12,26,38:rows=4,11,23,28:rail=35:station=24:river=3/3,1/1,2/1,6/0,0/3,2/2,0");
    let t = City::from_bytes(&tram).unwrap();
    assert_eq!(avenues(&t), (vec![6, 12, 26, 38], vec![4, 11, 23, 28]));
    assert!(t.validate().is_empty(), "{:?}", t.validate());
    assert_ne!(tram, plain);
    // its printed layout chosen again gives it back
    let (again, _) = build(&g, &dir, "tram2.01", &format!("new:7:{spec}"));
    assert!(again == tram);

    // another river course: start row 16 (the seed draws 19), bends down; the later draws follow the new course
    let (river, spec) = build(&g, &dir, "river.01", "new:7:river=0/3,7/3,7");
    assert!(spec.ends_with(":river=0/3,7/3,7/1,5/3,2/2,4/3,7/0,7/0,5/1,3/3,2/1"), "{spec}");
    let r = City::from_bytes(&river).unwrap();
    assert!(r.validate().is_empty(), "{:?}", r.validate());
    // the river starts in block row 16 on the west edge (0x14), and bends down (0x15 / 0x13 / 0x17) at column 7
    assert_eq!(r.block(0, 16).unwrap().block_type, 0x14);
    assert_eq!(c.block(0, 19).unwrap().block_type, 0x14);
    assert_eq!((15..=19).map(|y| r.block(7, y).unwrap().block_type).collect::<Vec<_>>()[1..4], [0x15, 0x13, 0x17]);
    let (again, _) = build(&g, &dir, "river2.01", &format!("new:7:{spec}"));
    assert!(again == river);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Run 72 j: the railway column, the station row and a city without railway or river chosen: block types show them,
/// `validate()` passes, the printed layout gives the file back.
#[test]
fn chosen_railway_and_river_presence() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("layout_rail");
    let t = |c: &City, x: u32, y: u32| c.block(x, y).unwrap().block_type;
    for (src, want) in [
        ("new:7:rail=6:station=9", "rail=6:station=9:"),
        ("new:7:rail=off", "rail=off:"),
        ("new:7:river=off", ":river=off"),
        ("new:7:rail=32:station=5:river=off", "rail=32:station=5:river=off"),
    ] {
        let (bytes, spec) = build(&g, &dir, "a.01", src);
        assert!(spec.contains(want), "{src}: {spec}");
        let c = City::from_bytes(&bytes).unwrap();
        assert!(c.validate().is_empty(), "{src}: {:?}", c.validate());
        let river = (0..40).flat_map(|x| (0..32).map(move |y| (x, y))).filter(|&(x, y)| matches!(t(&c, x, y), 0x13..=0x18 | 0x25 | 0x28)).count();
        let rail = (0..40).flat_map(|x| (0..32).map(move |y| (x, y))).filter(|&(x, y)| matches!(t(&c, x, y), 0x26..=0x29)).count();
        assert_eq!(river == 0, spec.contains("river=off"), "{src}: {river} river blocks");
        assert_eq!(rail == 0, spec.contains("rail=off"), "{src}: {rail} railway blocks");
        if let Some(r) = src.strip_prefix("new:7:rail=") {
            if let Some((col, rest)) = r.split_once(":station=") {
                let row: u32 = rest.split(':').next().unwrap().parse().unwrap();
                assert_eq!(t(&c, col.parse().unwrap(), row), 0x26, "{src}: the station");
            }
        }
        let (again, _) = build(&g, &dir, "b.01", &format!("new:7:{spec}"));
        assert!(again == bytes, "{src}: the printed layout gives another file");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn layout_choices_the_generator_rejects_are_refused() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("layout_refused");
    for (src, why) in [
        // seed 7's column 13 is a diagonal river column (the generator redraws there)
        ("new:7:cols=-,13,-,-", "tram avenue column 1 = 13: a diagonal river column"),
        // outside the original's draw range of avenue column 0 (4..7)
        ("new:7:cols=9,-,-,-", "tram avenue column 0 = 9: outside 4..=7"),
        ("new:7:rows=-,-,-,20", "tram avenue row 3 = 20: outside 26..=28"),
        ("new:7:rail=12", "railway column 12: outside 4..=9 and 30..=35"),
        ("new:7:station=15", "station row 15: the river's block in the railway column"),
        ("new:7:station=27", "station row 27: outside 5..=26"),
        ("new:7:rail=off:river=off", "no railway and no river"),
    ] {
        let out = dir.join("x.01");
        let o = editor(&g, &[src, "--save-as", out.to_str().unwrap()]);
        assert!(!o.status.success(), "{src} built");
        assert!(String::from_utf8_lossy(&o.stderr).contains(why), "{src}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!out.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
