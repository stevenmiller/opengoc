// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 69 h: the step-8 two-block lots (docs/map_editor.md section 18). One block of each holds the church
//! (block type 0x44..0x46, game `+0x2486 + 6k`, tiles (1, 2), (2, 2), (3, 2), the door tile (3, 2) run by the priest,
//! type 0x18, of `Game_new_city` step 17). Split removes the church's door tile first (`Building_remove_destroyed`
//! 0x557AF0, the priest retires) and unsets the record; Remove / Clear block of a church are refused (run 79 i: the
//! two door-less church parts they would leave stopped the emulated original); a group with a church is no Merge
//! template. Reads the
//! install copy in `re/original` at test time (skips when missing).

use editor_core::City;
use formats::GameDir;
use sim::world::World;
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

const SAVE: &str = "Week 25.011";

/// The life state of the priest with game id `id` and the controller of the tile (x, y) (block, tile index).
fn priest(g: &Path, c: &City, id: u32, at: (u32, u32)) -> (Option<u8>, bool) {
    let tables = formats::tables::Tables::load(&GameDir::new(g.to_path_buf())).unwrap();
    let w = World::from_save(c.raw().clone(), tables);
    let o = w.objects.iter().find(|o| o.game_id == Some(id)).expect("the priest");
    let (bi, k) = ((at.1 / 5 * 40 + at.0 / 5) as usize, (at.1 % 5 * 5 + at.0 % 5) as usize);
    let held = w.tile_links.find(bi, k).is_some_and(|l| l.f_2c.obj().is_some());
    (o.data.life_state(), held)
}

#[test]
fn split_church_lot() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let Ok(orig) = std::fs::read(g.join("Saved Games").join(SAVE)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c0 = City::from_bytes(&orig).unwrap();
    // the shipped lot (1, 5) + church block (1, 6), its record recs_23f0[25], the priest 4778 at the door tile (8, 32)
    assert_eq!(c0.lot_group_split((1, 5)).unwrap(), vec![(1, 5), (1, 6)]);
    assert_eq!(c0.lot_group_split((1, 6)).unwrap(), vec![(1, 5), (1, 6)]);
    assert!(c0.lot_group((1, 5)).unwrap_err().to_string().contains("church of a step-8 two-block lot"));
    assert_eq!(c0.church_record((1, 6)), Some(25));
    assert_eq!(priest(&g, &c0, 4778, (8, 32)), (Some(0), true));
    // the core alone refuses while the church stands
    assert!(c0.check_split_lot((7, 27), (147, 157)).unwrap_err().to_string().contains("remove it first"));
    let dir = temp_dir("churchsplit");
    let out = dir.join(SAVE);
    let o = editor(&g, &[SAVE, "--split-lot", "7,27:147,157", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("into 2 park block(s) (layout of block (29, 31)); 0 new junction(s); the step-8 church at [(8, 32)] removed first (its priest retired)"));
    let c = City::from_bytes(&std::fs::read(&out).unwrap()).unwrap();
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let s = &c.raw().game.city;
    for b in [(1u32, 5u32), (1, 6)] {
        assert_eq!(s.blocks[(b.1 * 40 + b.0) as usize].v_64, 0);
        // every tile a park street tile (the ring of (1, 5) re-kinded beside the tram avenue row 4: the nearest park
        // with that ring is its template, section 15), the church tiles too
        for k in 0..25u32 {
            let t = c.tile(b.0 * 5 + k % 5, b.1 * 5 + k / 5).unwrap();
            assert!(!matches!(t.kind, 1 | 7), "{b:?} tile {k}: kind {}", t.kind);
            assert!(editor_core::ring_kind(k as usize).is_none() || t.street_kind.is_some(), "{b:?} tile {k}");
        }
    }
    // the record is unset as Pos_ctor leaves it, the other three kept
    assert_eq!((s.recs_23f0[25].a, s.recs_23f0[25].b), (0xFFFF, 0xFFFF));
    for i in 26..29 {
        assert_eq!(s.recs_23f0[i], c0.raw().game.city.recs_23f0[i]);
    }
    // the priest retired (life state 3), nobody runs the tile
    assert_eq!(priest(&g, &c, 4778, (8, 32)), (Some(3), false));
    // undo = the shipped bytes (one undo step: church removal and split)
    let back = dir.join("back.011");
    let o = editor(&g, &[SAVE, "--split-lot", "7,27:147,157", "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    // a lot group with a church is no Merge template
    let o = editor(&g, &[SAVE, "--merge-lot", "0,0:9,4:7,27", "--save-as", back.to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("church of a step-8 two-block lot"), "{}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Run 79 i: Remove / Clear block of a step-8 church are refused again (they would leave its two door-less parts
/// with no anchor; the emulated original stopped on such a city, editor/src/remove.rs module docs); the file stays.
#[test]
fn remove_church_is_refused() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("churchremove");
    let out = dir.join(SAVE);
    for (args, why) in [(["--remove", "8,32"], "without a door tile"), (["--clear-block", "177,37"], "have no door tile left")] {
        let o = editor(&g, &[SAVE, args[0], args[1], "--save-as", out.to_str().unwrap()]);
        assert!(!o.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&o.stderr).contains(why), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!out.exists(), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Run 70 b: Make park counts no retired people (life state 3; they never move, as for the lot edits of run 69 h).
/// After the church split the retired priest 4778 stands on the inner tile (8, 32) of the new park (1, 6); laying
/// that park again (block (0, 0)'s layout) is taken, he stays retired where he stood; a living person on an inner
/// tile still refuses it.
#[test]
fn make_park_over_a_retired_priest() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join(SAVE).exists() {
        eprintln!("skipped: the install has no Saved Games/{SAVE}");
        return;
    }
    let dir = temp_dir("retiredpark");
    let out = dir.join(SAVE);
    let o = editor(&g, &[SAVE, "--split-lot", "7,27:147,157", "--park", "7,32:2,2", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("made block (1, 6) a park (layout of block (0, 0))"));
    let c = City::from_bytes(&std::fs::read(&out).unwrap()).unwrap();
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert_eq!(priest(&g, &c, 4778, (8, 32)), (Some(3), false));
    let tables = formats::tables::Tables::load(&GameDir::new(g.clone())).unwrap();
    let w = World::from_save(c.raw().clone(), tables);
    assert_eq!(w.tile_people.at(8, 32).len(), 1, "the retired priest is on the tile's list");
    // the inner tiles are block (0, 0)'s
    let s = &c.raw().game.city;
    for k in [6usize, 7, 8, 11, 12, 13, 16, 17, 18] {
        assert_eq!(s.blocks[6 * 40 + 1].tiles[k].kind, s.blocks[0].tiles[k].kind, "tile {k}");
    }
    // a block with living people on an inner tile is still refused (people re-routed by the clearing stand there)
    let o = editor(&g, &[SAVE, "--clear-block", "122,32", "--park", "122,32:2,2"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("stand there"), "{}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}
