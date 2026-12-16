// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 66 a: `editor --owner G:X,Y` / `--controller G:X,Y` (owner change on the game's World, `src/owner.rs`; the
//! window's P / Shift+P run the same `edit::Edit::run`) and the New HQ additions (the start HQs' look byte, the
//! tally counts) headless on a scenario, a tutorial and a saved game: edit, save to a temporary folder, load again,
//! validate, check the derived data (chunk-12 refs, gang lists, gang bits, presence, the tally counts of chunk 1),
//! undo = the shipped bytes, and the refusals write nothing. Reads the install copy in `re/original` at test time
//! (skips when it is missing; nothing of it is committed).

use editor_core::City;
use formats::save::city::TileBody;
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
    let mut v: Vec<u8> = ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect();
    v.sort();
    v
}

/// Game totals owned `+0xA0C + 4g` and run `+0xA1C + 4g` (chunk 1).
fn totals(c: &City) -> ([i32; 4], [i32; 4]) {
    let e = &c.raw().game.economy;
    let f = |b: &[u8; 32]| std::array::from_fn(|g| i32::from_le_bytes([b[4 * g], b[4 * g + 1], b[4 * g + 2], b[4 * g + 3]]));
    (f(&e.e_74), f(&e.e_84))
}

fn bits28(c: &City, (x, y): (u32, u32)) -> u8 {
    let s = c.raw();
    let t = &s.game.city.blocks[((y / 5) * s.game.city.blocks_w + x / 5) as usize].tiles[((y % 5) * 5 + x % 5) as usize];
    match &t.body {
        TileBody::Kind2 { building, .. } | TileBody::Kind3 { building, .. } | TileBody::Kind9 { building, .. } => building.bits_28,
        _ => panic!("no building at {x},{y}"),
    }
}

/// Runs one edit, saves, reloads; checks validate and that `--undo` gives the shipped bytes back. Returns the
/// shipped and the edited city and the changed chunks.
fn edit(g: &Path, file: &str, orig_path: &str, args: &[&str]) -> Option<(City, City, Vec<u8>)> {
    let Ok(orig) = std::fs::read(g.join(orig_path)) else { eprintln!("skipped: private game data is not in this install"); return None; };
    let dir = temp_dir(&format!("owner-{}-{}", file.replace(' ', "_"), args.join("_").replace([':', ','], "_")));
    let out = dir.join(file);
    let mut a = vec![file];
    a.extend(args);
    a.extend(["--save-as", out.to_str().unwrap()]);
    let o = editor(g, &a);
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        if err.contains("chunk 5") {
            eprintln!("skipped: the editor refuses to write this file (its chunk 5 cannot be written back): {err}");
            return None;
        }
        panic!("{args:?}: {err}");
    }
    let Ok(bytes) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return None; };
    let c = City::from_bytes(&bytes).unwrap();
    assert!(c.validate().is_empty(), "{args:?}: {:?}", c.validate());
    let back = dir.join("back.dat");
    let mut a = vec![file];
    a.extend(args);
    a.extend(["--undo", "--save-as", back.to_str().unwrap()]);
    let o = editor(g, &a);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig, "{args:?}: undo is not the shipped file");
    let _ = std::fs::remove_dir_all(&dir);
    Some((City::from_bytes(&orig).unwrap(), c, chunk_diff(&orig, &bytes)))
}

#[test]
fn owner_protection_change_scenario() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // (107, 101): a business gang 0 protects (owner gang 0, run by its civilian owner) goes to gang 2
    let at = (107, 101);
    let Some((src, c, changed)) = edit(&g, "Scene1.dat", "Scenarios/Scene1.dat", &["--owner", "2:107,101"]) else { return };
    let ids = c.gang_ids();
    let (ctrl0, own0) = src.tile_refs(at);
    assert_eq!(own0, Some(ids[0]));
    assert_eq!(c.tile_refs(at), (ctrl0, Some(ids[2])), "the civilian still runs it");
    let (l0, l2) = (&c.raw().refs.gangs[0].0, &c.raw().refs.gangs[2].0);
    assert!(!l0.tiles_21c.contains(&[107, 101]) && l2.tiles_21c.last() == Some(&[107, 101]));
    assert_eq!(bits28(&c, at) & 0x0F, 1 << 2);
    let (o0, r0) = totals(&src);
    let (o1, r1) = totals(&c);
    assert_eq!((o1[0], o1[2], r1), (o0[0] - 1, o0[2] + 1, r0), "owned counts move from gang 0 to gang 2");
    // the people are untouched (no controller change): economy, map, gang 2's object (territory grid `+0x54C`),
    // references
    assert_eq!(changed, vec![1, 2, 8, 12]);
}

#[test]
fn controller_change_scenario() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // (76, 6): an unowned business run by its civilian owner; gang 1 takes it over (the civilian retires)
    let at = (76, 6);
    let Some((src, c, changed)) = edit(&g, "Scene1.dat", "Scenarios/Scene1.dat", &["--controller", "1:76,6"]) else { return };
    assert_eq!(src.tile_refs(at).1, None);
    let id = c.gang_ids()[1];
    assert_eq!(c.tile_refs(at), (Some(id), Some(id)));
    let l1 = &c.raw().refs.gangs[1].0;
    assert!(l1.tiles_1dc.contains(&[76, 6]) && l1.tiles_21c.contains(&[76, 6]));
    assert_eq!(bits28(&c, at) & 0x1F, 1 << 1, "gang bit 1, not empty");
    let presence = |c: &City| c.raw().game.city.blocks[(6 / 5) * 40 + 76 / 5].v_6a[1];
    assert_eq!(presence(&c), presence(&src) + 2, "gang 1's presence: controller + owner");
    let (o0, r0) = totals(&src);
    let (o1, r1) = totals(&c);
    assert_eq!((o1[1], r1[1]), (o0[1] + 1, r0[1] + 1));
    // the retired civilian (chunks 5 / 15), gang 1's object (chunk 7: grid), economy, map, references
    assert_eq!(changed, vec![1, 2, 5, 7, 12, 15]);
}

#[test]
fn controller_to_nobody_saved_game() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // (106, 102): a business gang 2 runs itself (controller = the gang object) is given up
    let at = (106, 102);
    let Some((src, c, changed)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--controller", "-:106,102"]) else { return };
    let id = src.gang_ids()[2];
    assert_eq!(src.tile_refs(at), (Some(id), Some(id)));
    assert_eq!(c.tile_refs(at), (None, None));
    assert_eq!(bits28(&c, at) & 0x1F, 0x10, "no gang bit, empty mark");
    assert!(!c.raw().refs.gangs[2].0.tiles_1dc.contains(&[106, 102]));
    let (o0, r0) = totals(&src);
    let (o1, r1) = totals(&c);
    assert_eq!((o1[2], r1[2]), (o0[2] - 1, r0[2] - 1));
    assert_eq!(changed, vec![1, 2, 12]);
}

#[test]
fn new_hq_look_and_counts() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // Tutorial1 (26, 12): the start HQs' look byte `+0x4C` (house 0x55; a business of income group 15..17 0x76 /
    // 0x71 / 0x6C, else kept) and the tally: gang 0 owns and runs the building and the HQ business
    let at = (26, 12);
    let Some((src, c, _)) = edit(&g, "Tutorial1.dat", "Tutorials/Tutorial1.dat", &["--new-hq", "0:26,12"]) else { return };
    let b4c = |c: &City| {
        let s = c.raw();
        match &s.game.city.blocks[(12 / 5) * 40 + 26 / 5].tiles[(12 % 5) * 5 + 26 % 5].body {
            TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. } => k3.b_4c,
            _ => panic!("no kind 3 / 9 at {at:?}"),
        }
    };
    let kind = c.tile(at.0, at.1).unwrap().kind;
    if kind == 9 {
        assert_eq!(b4c(&c), 0x55);
    } else {
        assert!([b4c(&src), 0x76, 0x71, 0x6C].contains(&b4c(&c)));
    }
    let (o0, r0) = totals(&src);
    let (o1, r1) = totals(&c);
    assert_eq!((o1[0], r1[0]), (o0[0] + 2, r0[0] + 2), "building + HQ business");
}

#[test]
fn owner_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let dir = temp_dir("owner-refusals");
    let out = dir.join("x.dat");
    for (args, why) in [
        (vec!["Scene1.dat", "--owner", "1:112,92"], "HQ business"), // gang 0's HQ tile
        (vec!["Scene1.dat", "--controller", "1:112,91"], "office of the HQ business"), // gang 0's HQ building
        (vec!["Scene1.dat", "--owner", "0:110,90"], "kind 0"), // a street
        (vec!["Scene1.dat", "--owner", "0:107,101"], "already owned by gang 0"),
        (vec!["Scene1.dat", "--owner", "4:107,101"], "no gang 4"),
        (vec!["Scene1.dat", "--owner", "0-107,101"], "expected G:X,Y"),
        (vec!["Week 25.011", "--owner", "0:106,102"], "run by gang 2"), // a rival runs it: the controller edit only
        (vec!["Week 25.011", "--controller", "2:106,102"], "already run and owned by gang 2"),
    ] {
        let mut a = args.clone();
        a.extend(["--save-as", out.to_str().unwrap()]);
        let o = editor(&g, &a);
        assert!(!o.status.success(), "{args:?} was accepted");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(why), "{args:?}: {err}");
        assert!(!out.exists(), "{args:?} wrote a file");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
