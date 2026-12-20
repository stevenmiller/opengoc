// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 65 c: `editor --new-hq G:X,Y` (New HQ on the game's World, `src/hq.rs`; the window's Shift+M runs the same
//! `edit::Edit::run`) headless on a scenario, a tutorial and a saved game: edit, save to a temporary folder, load
//! again, check the derived data (owner / controller, gang lists, gang bits, block presence, HQ), open it in the
//! editor again, move the HQ back with Move HQ, undo = the shipped bytes, and the refusals write nothing. Reads the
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
    let mut v: Vec<u8> = ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect();
    v.sort();
    v
}

/// Chunk 12 controller / owner of tile (x, y).
fn refs(c: &City, (x, y): (u32, u32)) -> (Option<u32>, Option<u32>) {
    let s = c.raw();
    let (bi, k) = ((y / 5) * s.game.city.blocks_w + x / 5, (y % 5) * 5 + x % 5);
    s.refs.tiles.iter().find(|r| r.block == bi && u32::from(r.tile) == k).map_or((None, None), |r| (r.f_2c, r.f_30))
}

/// One New HQ case: `file` (a name the editor finds), gang 0, building `at` with block centre `centre`.
fn case(g: &Path, file: &str, orig_path: &str, at: (u32, u32), centre: (u32, u32)) {
    let Ok(orig) = std::fs::read(g.join(orig_path)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let src = City::from_bytes(&orig).unwrap();
    let old_hq = src.hqs()[0].unwrap();
    let dir = temp_dir(&format!("newhq-{}", file.replace(' ', "_")));
    let out = dir.join(file);
    let arg = format!("0:{},{}", at.0, at.1);
    let o = editor(g, &[file, "--new-hq", &arg, "--save-as", out.to_str().unwrap()]);
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        panic!("{err}");
    }
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains(&format!("as a new HQ: HQ business on {},{}", centre.0, centre.1)), "{text}");
    let Ok(file_bytes) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c = City::from_bytes(&file_bytes).unwrap();
    // the HQ moved to the new HQ business; the old one stays gang 0's, so Move HQ can go back
    assert_eq!(c.hqs()[0], Some((centre.0 as i16, centre.1 as i16)));
    assert_eq!(&c.hqs()[1..], &src.hqs()[1..]);
    assert_eq!(c.hideaways(), src.hideaways());
    assert_eq!(c.hq_targets(0), vec![(old_hq.0 as u32, old_hq.1 as u32)]);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let t = c.tile(centre.0, centre.1).unwrap();
    assert_eq!(t.kind, 2);
    let gang_ref = refs(&c, (old_hq.0 as u32, old_hq.1 as u32)).1.expect("the old HQ has its owner");
    assert_eq!(refs(&c, centre), (Some(gang_ref), Some(gang_ref)));
    assert_eq!(refs(&c, at), (Some(gang_ref), Some(gang_ref)));
    let s = c.building_state(centre).unwrap();
    assert!(s.open && !s.closed && s.state == 0, "{s:?}");
    let gl = &c.raw().refs.gangs[0].0;
    assert_eq!(gl.tiles_1fc.last(), Some(&[centre.0 as u16, centre.1 as u16]));
    assert_eq!(gl.tiles_1dc.last(), Some(&[at.0 as u16, at.1 as u16]));
    assert_eq!(gl.tiles_21c.last(), Some(&[at.0 as u16, at.1 as u16]));
    let presence = |c: &City| {
        let raw = c.raw();
        raw.game.city.blocks[((centre.1 / 5) * raw.game.city.blocks_w + centre.0 / 5) as usize].v_6a[0]
    };
    assert_eq!(presence(&c), presence(&src) + 4, "gang 0's presence: building + centre, controller + owner each");
    // what changed: economy (illegal type 10 count), map, gang 0's territory edges, the people, gang 0, references,
    // the retired owner
    assert_eq!(chunk_diff(&orig, &file_bytes), vec![1, 2, 3, 5, 6, 12, 15]);
    // the informers of chunk 5 (saved layout) as the original's loader 0x630D80 holds them: the low word of `+0x90`
    // kept, a level byte 0 read as 1 (the tutorials hold one; before the health check of 2026-12-20 the edit was
    // refused on them because the World writes that informer with level 1)
    let (t0, t1) = (&src.raw().objects.chunk5.t24, &c.raw().objects.chunk5.t24);
    assert_eq!(t0.len(), t1.len());
    for (a, b) in t0.iter().zip(t1) {
        if a.f_9a.0.is_some() {
            assert_eq!(b.f_90 & 0xFFFF, a.f_90 & 0xFFFF);
            assert_eq!((b.f_90 >> 16) & 0xFF, ((a.f_90 >> 16) & 0xFF).max(1));
        } else {
            assert_eq!(a.f_90, b.f_90);
        }
    }
    // the written file opens in the editor (the game's loader); Move HQ back to the old HQ works on it
    let png = dir.join("map.png");
    let o = editor(g, &[out.to_str().unwrap(), "--hq", "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let back_hq = dir.join("back-hq.dat");
    let mv = format!("0:{},{}", old_hq.0, old_hq.1);
    let o = editor(g, &[out.to_str().unwrap(), "--move-hq", &mv, "--save-as", back_hq.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(City::load(&back_hq).unwrap().hqs()[0], Some(old_hq));
    // new HQ + undo = the shipped file
    let back = dir.join("back.dat");
    let o = editor(g, &[file, "--new-hq", &arg, "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_hq_scenario() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    case(&g, "Scene1.dat", "Scenarios/Scene1.dat", (112, 16), (112, 17));
}

#[test]
fn new_hq_tutorial() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    case(&g, "Tutorial1.dat", "Tutorials/Tutorial1.dat", (26, 12), (27, 12));
}

#[test]
fn new_hq_saved_game() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    // gang 0 of the save already has three other HQ buildings: the new one comes after them
    let dir = temp_dir("newhq-save");
    let out = dir.join("Week 25.011");
    let o = editor(&g, &["Week 25.011", "--new-hq", "0:18,12", "--save-as", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(file) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c = City::from_bytes(&file).unwrap();
    assert_eq!(c.hqs()[0], Some((17, 12)));
    assert!(c.hq_targets(0).contains(&(157, 37)));
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    // gang 0 is already present in the block (3, 2) (presence byte `+0x6A` > 0), so its edge plane (chunk 3) stays
    let src = City::from_bytes(&orig).unwrap();
    assert!(src.raw().game.city.blocks[2 * 40 + 3].v_6a[0] > 0);
    assert_eq!(chunk_diff(&orig, &file), vec![1, 2, 5, 6, 12, 15]);
    let back = dir.join("back.011");
    let o = editor(&g, &["Week 25.011", "--new-hq", "0:18,12", "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_hq_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("newhq-refusals");
    let out = dir.join("x.dat");
    for (args, why) in [
        (vec!["Scene1.dat", "--new-hq", "0:131,37"], "owned by gang 1"), // another gang's business
        (vec!["Scene1.dat", "--new-hq", "1:112,91"], "not a plain kind-1 tile"), // gang 0's HQ building
        (vec!["Scene1.dat", "--new-hq", "0:110,90"], "not a business or house"), // a street
        (vec!["Scene1.dat", "--new-hq", "4:112,16"], "no gang 4"),
        (vec!["Scene1.dat", "--new-hq", "0-112,16"], "expected G:X,Y"),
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
