// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 67 a: `editor --remove X,Y` / `--clear-block X,Y` (the original's `Building_remove_destroyed` 0x557AF0 on the
//! game's World, `src/remove.rs`; the window's X / Shift+X run the same `edit::Edit::run`) and Make park on a cleared
//! block, headless on a saved game, a scenario and a tutorial: edit, save to a temporary folder, load again,
//! validate, check the derived data (tile kinds and fields, chunk-12 refs, gang lists, block presence, the tally
//! totals of chunk 1), undo = the shipped bytes, and the refusals write nothing. Reads the install copy in
//! `re/original` at test time (skips when it is missing; nothing of it is committed).

use editor_core::City;
use formats::save::city::{Building, TileBody};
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

/// Game totals owned `+0xA0C + 4g` (chunk 1).
fn owned_totals(c: &City) -> [i32; 4] {
    let b = &c.raw().game.economy.e_74;
    std::array::from_fn(|g| i32::from_le_bytes([b[4 * g], b[4 * g + 1], b[4 * g + 2], b[4 * g + 3]]))
}

fn tile(c: &City, (x, y): (u32, u32)) -> &formats::save::city::Tile {
    let s = c.raw();
    &s.game.city.blocks[((y / 5) * s.game.city.blocks_w + x / 5) as usize].tiles[((y % 5) * 5 + x % 5) as usize]
}

fn presence(c: &City, (x, y): (u32, u32)) -> u32 {
    let s = c.raw();
    s.game.city.blocks[((y / 5) * s.game.city.blocks_w + x / 5) as usize].v_6a.low_u32()
}

fn in_lists(c: &City, (x, y): (u32, u32)) -> bool {
    let p = [x as u16, y as u16];
    c.raw().refs.gangs.iter().any(|(g, _)| [&g.tiles_1dc, &g.tiles_1fc, &g.tiles_21c].iter().any(|l| l.contains(&p)))
}

/// A new lot of 0x557AF0: kind 1, closed (`+0x28` bit 4), flag word 0x100, countdown `+0x34` = 4.
fn is_new_lot(c: &City, at: (u32, u32)) -> bool {
    let t = tile(c, at);
    let b: &Building = match &t.body {
        TileBody::Kind1 { building } => building,
        _ => return false,
    };
    t.kind == 1 && t.a == -1 && t.b == -1 && b.bits_28 & 0x10 != 0 && b.bits_38_b == 0x100 && b.b_34 == 4
}

/// Runs the edits, saves, reloads; checks validate and that `--undo` (once per edit) gives the shipped bytes back.
/// Returns the shipped and the edited city and the changed chunks.
fn edit(g: &Path, file: &str, orig_path: &str, args: &[&str], undos: usize) -> Option<(City, City, Vec<u8>)> {
    let Ok(orig) = std::fs::read(g.join(orig_path)) else { eprintln!("skipped: private game data is not in this install"); return None; };
    let dir = temp_dir(&format!("remove-{}-{}", file.replace(' ', "_"), args.join("_").replace([':', ','], "_")));
    let out = dir.join(file);
    let mut a = vec![file];
    a.extend(args);
    a.extend(["--save-as", out.to_str().unwrap()]);
    let o = editor(g, &a);
    assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
    let Ok(bytes) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return None; };
    let c = City::from_bytes(&bytes).unwrap();
    assert!(c.validate().is_empty(), "{args:?}: {:?}", c.validate());
    // the saved file opens again in the editor
    let o = editor(g, &[out.to_str().unwrap(), "--save-as", dir.join("again.dat").to_str().unwrap()]);
    assert!(o.status.success(), "reopen: {}", String::from_utf8_lossy(&o.stderr));
    let back = dir.join("back.dat");
    let mut a = vec![file];
    a.extend(args);
    a.extend(std::iter::repeat("--undo").take(undos));
    a.extend(["--save-as", back.to_str().unwrap()]);
    let o = editor(g, &a);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig, "{args:?}: undo is not the shipped file");
    let _ = std::fs::remove_dir_all(&dir);
    Some((City::from_bytes(&orig).unwrap(), c, chunk_diff(&orig, &bytes)))
}

#[test]
fn remove_on_a_save() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Some((src, c, changed)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--remove", "177,7", "--remove", "16,6", "--remove", "28,13", "--remove", "102,62"], 4) else { return };
    // chunk 1 tally / supply, 2 tiles, 5 retired civilian owner, 6 gang 0 (lists, the lieutenant sent home), 12 refs,
    // 15 the newspaper's text records
    assert_eq!(changed, vec![1, 2, 5, 6, 12, 15]);
    let ids = c.gang_ids();
    // (176, 6): 3 x 3 business run by a lieutenant of gang 0: nine new lots, run by gang 0 (0x557AF0: the
    // controller's gang), out of the gang's building lists
    let site = src.remove_site((176, 6)).unwrap();
    assert_eq!(site.tiles.len(), 9);
    for &p in &site.tiles {
        assert!(is_new_lot(&c, p), "{p:?}");
        assert!(!in_lists(&c, p), "{p:?}");
        assert_eq!(c.tile_refs(p).0, Some(ids[0]), "{p:?}");
    }
    // (16, 6): protected by gang 0, run by its civilian owner: the lot is nobody's, gang 0 owns one building less
    assert_eq!(src.gang_of_ref(src.tile_refs((16, 6)).1), Some(0));
    assert!(is_new_lot(&c, (16, 6)) && !in_lists(&c, (16, 6)));
    assert_eq!(c.tile_refs((16, 6)), (None, None));
    assert_eq!(presence(&c, (16, 6)) & 0xFF, (presence(&src, (16, 6)) & 0xFF) - 1);
    // the tally (`Business_tally_week`) counts gang-run lots too: (176, 6) and (16, 6) go, the nine lots of gang 0 come
    assert_eq!(owned_totals(&c)[0], owned_totals(&src)[0] - 2 + 9);
    // (28, 13) unowned business, (102, 62) illegal business of nobody
    assert!(is_new_lot(&c, (28, 13)) && is_new_lot(&c, (102, 62)));
    // the newspaper's text records of every removed tile (key x << 16 | y)
    let texts = &c.raw().objects.chunk15.texts;
    for p in [(176u32, 6u32), (16, 6), (28, 13), (102, 62)] {
        assert!(texts.iter().any(|t| t.f_0 == (p.0 << 16 | p.1)), "{p:?}");
    }
    // nothing else of the map changed
    let (w, h) = c.size_tiles();
    for y in 0..h {
        for x in 0..w {
            if site.tiles.contains(&(x, y)) || [(16, 6), (28, 13), (102, 62)].contains(&(x, y)) {
                continue;
            }
            assert_eq!(tile(&c, (x, y)), tile(&src, (x, y)), "{x},{y}");
        }
    }
}

#[test]
fn clear_block_then_park() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // Week 25.011 block (7, 2): eight one-tile businesses protected by gang 0, run by their civilian owners
    let Some((src, c, changed)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--clear-block", "37,12", "--park", "37,12:2,2"], 2) else { return };
    assert_eq!(changed, vec![1, 2, 3, 5, 6, 12, 15]);
    assert_ne!(presence(&src, (37, 12)), 0);
    assert_eq!(presence(&c, (37, 12)), 0);
    assert_eq!(c.block(7, 2).unwrap().block_type, 0);
    assert_eq!(owned_totals(&c)[0], owned_totals(&src)[0] - 8);
    for y in 11..14 {
        for x in 36..39 {
            assert!(!in_lists(&c, (x, y)) && c.tile_refs((x, y)) == (None, None), "{x},{y}");
        }
    }
    // a scenario and a tutorial
    let Some((_, c, _)) = edit(&g, "Scene1.dat", "Scenarios/Scene1.dat", &["--remove", "82,11", "--clear-block", "62,12", "--park", "62,12:2,2"], 3) else { return };
    assert_eq!(c.block(12, 2).unwrap().block_type, 0);
    assert!(is_new_lot(&c, (82, 11)));
    let Some((_, c, changed)) = edit(&g, "Tutorial1.dat", "Tutorials/Tutorial1.dat", &["--remove", "31,12", "--remove", "31,6"], 2) else { return };
    assert_eq!(changed, vec![1, 2, 5, 12, 15]);
    assert!(is_new_lot(&c, (31, 12)) && is_new_lot(&c, (31, 6)));
}

#[test]
fn remove_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let dir = temp_dir("remove-refusals");
    let out = dir.join("x.dat");
    for (args, why) in [
        (vec!["Scene1.dat", "--remove", "112,92"], "HQ business"), // gang 0's HQ tile
        (vec!["Scene1.dat", "--remove", "110,90"], "no building"), // a street
        (vec!["Week 25.011", "--remove", "32,12"], "already a lot"),
        (vec!["Week 25.011", "--sell-lots", "16,6"], "no lot run by a gang"), // block (3, 1): no gang lot
        (vec!["Week 25.011", "--sell-lots", "999,6"], "off the map"),
        (vec!["Week 25.011", "--remove", "16-6"], "expected X,Y"),
        (vec!["Scene1.dat", "--clear-block", "112,92"], "front of the illegal business"), // gang 0's HQ block
        (vec!["Scene1.dat", "--park", "112,92:2,2"], "block"), // still refused by Make park
        // run 67 e: a front alone (the block's illegal business stays). (The step-8 churches, whose two other tiles
        // have no door, were refused here until run 69 h: tests/church_lots.rs.)
        (vec!["Week 25.011", "--remove", "27,6"], "front of the illegal business"),
        (vec!["Week 25.011", "--clear-block", "42,12"], "front of the illegal business"), // gang HQ business block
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

/// The people and vehicles standing on each tile of the building at `at` (the loader's tile lists, from their
/// positions; World object ids, the load order of the file's objects) without the building's controller, and the
/// controller.
fn standing(g: &Path, c: &City, tiles: &[(u32, u32)]) -> (Vec<Vec<sim::world::ObjId>>, Option<sim::world::ObjId>) {
    let tables = formats::tables::Tables::load(&formats::GameDir::new(g)).unwrap();
    let w = sim::world::World::from_save(c.raw().clone(), tables);
    let (x, y) = tiles[0];
    let bw = w.game.city.blocks_w;
    let ctrl = w.tile_links.find(((y / 5) * bw + x / 5) as usize, ((y % 5) * 5 + x % 5) as usize).and_then(|l| l.f_2c.obj());
    let on = tiles.iter().map(|&(x, y)| w.tile_people.at(x as i16, y as i16).iter().copied().filter(|&o| Some(o) != ctrl).collect()).collect();
    (on, ctrl)
}

/// Run 67 c: people in a removed building stay where they stand (0x557AF0's new tile takes the old tile's entity
/// list `+0x20`, `Tile_base_copy` 0x61FF10; the old tile's destructor never touches it): a house with residents at
/// home, a business with customers, a block where another business's hoods stand. Only the controller may leave
/// (`Tile_set_controller(0)`: a gangster goes home, a civilian owner retires).
#[test]
fn people_stay_in_removed_buildings() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Some((src, c, _)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--remove", "166,2", "--remove", "181,8"], 2) else { return };
    for at in [(166u32, 2u32), (181, 8)] {
        let site = src.remove_site(at).unwrap();
        let (before, ctrl) = standing(&g, &src, &site.tiles);
        let (after, _) = standing(&g, &c, &site.tiles);
        assert!(before.iter().any(|v| !v.is_empty()), "{at:?}: nobody stood there");
        for (i, &p) in site.tiles.iter().enumerate() {
            assert!(is_new_lot(&c, p), "{p:?}");
            let mut a = after[i].clone();
            a.retain(|&o| Some(o) != ctrl);
            let (mut a, mut b) = (a, before[i].clone());
            a.sort();
            b.sort();
            assert_eq!(a, b, "{p:?}");
        }
    }
    let Some((src, c, _)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--clear-block", "32,12"], 1) else { return };
    let block: Vec<(u32, u32)> = (0..25).map(|k| (30 + k % 5, 10 + k / 5)).collect();
    assert!(standing(&g, &src, &block).0.iter().any(|v| !v.is_empty()));
    // the block's buildings are lots now, and people still stand on them
    assert!(c.block_buildings((32, 12)).0.is_empty());
    assert!(standing(&g, &c, &block).0.iter().any(|v| !v.is_empty()));
}

/// Run 67 c: a block of gang-run buildings becomes a park: Clear block leaves lots run by the gang (0x557AF0), Sell
/// the gang's lots (`Gang_sell_property` 0x6D8E60 as the week end) frees them and pays the land price, then Make park.
#[test]
fn clear_sell_lots_then_park() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let src = City::from_bytes(&std::fs::read(g.join("Saved Games/Week 25.011")).unwrap()).unwrap();
    // Week 25.011 block (35, 13): gang-run buildings, nobody on the inner tiles once cleared
    let at = (177u32, 67u32);
    let me = (35u32, 13u32);
    let t = src.park_templates().into_iter().filter(|b| *b != me).min_by_key(|b| b.0.abs_diff(me.0) + b.1.abs_diff(me.1)).unwrap();
    let park = format!("177,67:{},{}", t.0 * 5 + 2, t.1 * 5 + 2);
    // without the sale the gang's lots block the park
    let dir = temp_dir("sell-lots-refused");
    let out = dir.join("x.dat");
    let o = editor(&g, &["Week 25.011", "--clear-block", "177,67", "--park", &park, "--save-as", out.to_str().unwrap()]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("presence"), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(&dir);
    let Some((src, c, changed)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--clear-block", "177,67", "--sell-lots", "177,67", "--park", &park], 3) else { return };
    assert!(changed.contains(&2) && changed.contains(&12), "{changed:?}");
    assert_ne!(presence(&src, at), 0);
    assert_eq!(presence(&c, at), 0);
    assert_eq!(c.block(35, 13).unwrap().block_type, 0);
    for y in 66..69 {
        for x in 176..179 {
            assert!(!in_lists(&c, (x, y)) && c.tile_refs((x, y)) == (None, None), "{x},{y}");
        }
    }
}

/// Run 67 e: kinds 6 / 7 (stores / docks, charities; anchor by the original's door search) and Clear block with
/// the block's illegal business and its front.
#[test]
fn kinds_6_7_and_fronts() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let kind = |c: &City, p: (u32, u32)| tile(c, p).kind;
    // (177, 57): a 3 x 3 store of nobody (anchor (176, 56)): every kind-6 tile of the block becomes a lot
    let Some((src, c, changed)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--remove", "177,57"], 1) else { return };
    assert_eq!(changed, vec![1, 2, 15]);
    for k in 0..9u32 {
        let p = (176 + k % 3, 56 + k / 3);
        assert_eq!(kind(&src, p), 6);
        assert!(is_new_lot(&c, p), "{p:?}");
        assert_eq!(c.tile_refs(p), (None, None), "{p:?}");
    }
    // (182, 82): gang 0's store run by its man, in its list +0x23C: the lots go to gang 0, then its sale frees them
    let Some((src, c, _)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--clear-block", "182,82", "--sell-lots", "182,82"], 2) else { return };
    assert!(src.raw().refs.gangs[0].0.tiles_23c.contains(&[181, 81]));
    assert!(!c.raw().refs.gangs[0].0.tiles_23c.contains(&[181, 81]));
    for k in 0..9u32 {
        let p = (181 + k % 3, 81 + k / 3);
        assert!(is_new_lot(&c, p), "{p:?}");
        assert_eq!(c.tile_refs(p), (None, None), "{p:?}");
    }
    assert_eq!(presence(&c, (182, 82)), 0);
    // (27, 16): a one-tile charity run by a civilian; block (27, 19): a 3 x 3 charity, removed door tile by door tile
    let Some((src, c, _)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--remove", "27,16", "--clear-block", "137,97"], 2) else { return };
    assert!(is_new_lot(&c, (27, 16)) && c.tile_refs((27, 16)) == (None, None));
    assert!(src.tile_refs((27, 16)).0.is_some());
    for k in 0..9u32 {
        let p = (136 + k % 3, 96 + k / 3);
        assert_eq!(kind(&src, p), 7);
        assert!(is_new_lot(&c, p), "{p:?}");
    }
    // block (5, 1): the illegal business (27, 7) goes first, then its front (27, 6) and the rest
    let Some((src, c, _)) = edit(&g, "Week 25.011", "Saved Games/Week 25.011", &["--clear-block", "27,7"], 1) else { return };
    assert_eq!(src.front_of((27, 6)), Some((27, 7)));
    for k in 0..9u32 {
        let p = (26 + k % 3, 6 + k / 3);
        assert!(is_new_lot(&c, p), "{p:?}");
    }
    let (w, h) = c.size_tiles();
    for y in 0..h {
        for x in 0..w {
            if x / 5 != 5 || y / 5 != 1 {
                assert_eq!(tile(&c, (x, y)), tile(&src, (x, y)), "{x},{y}");
            }
        }
    }
}
