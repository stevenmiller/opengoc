// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 67 h: `editor --new-hq G:X,Y:lt` (New HQ run by a new HQ lieutenant, as the start HQs of `Gang_place_hqs`
//! 0x6566A0; `src/hq.rs::new_lieutenant`; the window's Ctrl+Shift+M runs the same `edit::Edit::run`) headless on a
//! scenario, a tutorial and a saved game: edit, save to a temporary folder, load again, check the new person and the
//! derived data (controller / owner, gang list `+0x1BC`, id counter, name pool, `Gang_add_member` fields), open it in
//! the editor again, the same edit twice gives the same bytes, undo = the shipped bytes, and the refusals write
//! nothing. Reads the install copy in `re/original` at test time (skips when it is missing; nothing of it is
//! committed).

use editor_core::City;
use sim::world::{Class, ObjData, World};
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

fn world(g: &Path, bytes: &[u8]) -> World {
    let tables = formats::tables::Tables::load(&formats::GameDir::new(g)).unwrap();
    World::from_save(formats::save::parse(bytes).unwrap(), tables)
}

/// One case: gang 0 gets the building `at` (block centre `centre`) as a new HQ run by a new lieutenant.
fn case(g: &Path, file: &str, orig_path: &str, at: (u32, u32), centre: (u32, u32), chunks: &[u8]) {
    let Ok(orig) = std::fs::read(g.join(orig_path)) else { eprintln!("skipped: private game data is not in this install"); return; };
    let dir = temp_dir(&format!("newhqlt-{}", file.replace(' ', "_")));
    let out = dir.join(file);
    let arg = format!("0:{},{}:lt", at.0, at.1);
    let o = editor(g, &[file, "--new-hq", &arg, "--save-as", out.to_str().unwrap()]);
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        panic!("{err}");
    }
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains(&format!("as a new HQ, run by a new HQ lieutenant: HQ business on {},{}", centre.0, centre.1)), "{text}");
    let Ok(bytes) = std::fs::read(&out) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c = City::from_bytes(&bytes).unwrap();
    assert_eq!(c.hqs()[0], Some((centre.0 as i16, centre.1 as i16)));
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert_eq!(chunk_diff(&orig, &bytes), chunks);

    // the new person, on the game's World of the written file
    let (w0, w) = (world(g, &orig), world(g, &bytes));
    let bw = w.game.city.blocks_w as usize;
    let (bi, k) = ((at.1 / 5) as usize * bw + (at.0 / 5) as usize, ((at.1 % 5) * 5 + at.0 % 5) as usize);
    let l = w.tile_links.iter().find(|l| l.block as usize == bi && usize::from(l.tile) == k).unwrap();
    let boss = w.gangs[0].boss;
    assert_eq!(l.f_30.obj(), Some(boss), "the gang owns the building");
    let lt = l.f_2c.obj().expect("a controller");
    assert_eq!(w.obj(lt).class, Class::T1C);
    assert!(w.obj(boss).child_list("t1c").contains(&lt), "in gang list +0x1BC");
    assert_eq!(w.obj(boss).child_list("t1c").len(), w0.obj(w0.gangs[0].boss).child_list("t1c").len() + 1);
    let ObjData::T1C(t) = &w.obj(lt).data else { panic!() };
    assert_eq!(t.b_0 & 1, 1, "+0x150 bit 0: he runs a business");
    assert_eq!((t.f_134, t.f_138, t.f_13c), (0, 0, 0));
    let hb = &t.base.base;
    let a = &hb.base.base.base;
    assert_eq!(a.base.kind, 0x1C);
    assert_eq!((a.base.pos.x, a.base.pos.y, a.f_3e.0, a.f_3f.0), (at.0 as i16, at.1 as i16, at.0 as u16, at.1 as u16));
    assert_eq!(a.game_id, w0.game.city.g_16f4, "the id from the game's counter");
    assert_eq!(w.game.city.g_16f4, w0.game.city.g_16f4 + 1);
    // +0x84 as the new city's HQ lieutenant of gang 0 (0x20000 | 0x100 << g | g); a saved-layout file (tutorial, saved
    // game) holds it without the runtime-only bits 12..17, as `HoodBase_save` 0x460D00 writes it (the port since
    // 4a508095; this expectation was 0x20100 for every layout before)
    let saved = w0.layout == formats::save::header::Layout::Saved;
    assert_eq!(hb.flags, if saved { 0x100 } else { 0x20100 }, "+0x84 as the new city's HQ lieutenant of gang 0");
    assert_eq!(hb.intelligence, sim::new_city::week_tail::LIEUTENANT_INTELLIGENCE);
    assert_eq!(t.base.skills, sim::new_city::week_tail::LIEUTENANT_SKILLS);
    assert_eq!((hb.wage_paid, hb.wage_demanded, hb.f_9d), (96, 96, 100), "wage demand 96 for every start lieutenant");
    assert_eq!((a.hostility[0], a.fear[0]), (0x80, 0x80));
    assert!((0x40..0xC0).contains(&hb.loyalty));
    // the constructor values every start HQ lieutenant of the shipped scenarios / tutorials holds
    assert_eq!((a.f_4c, hb.base.base.f_58, hb.f_98, hb.f_a8, t.base.b_2, hb.base.street_kind), (0, 0, 15, 0, 1, 0x29));
    assert_eq!(hb.base.bits_64, [0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
    // the name pool (chunk 4): every name pick of the set-up stays marked used (`sim::new_city::hq::lieutenant_init`:
    // the `Hood_init` picks and the HQ pass's `Name_pick` for sex 0 that gives his name; three bits on these files)
    let used = |w: &World| w.names_used.groups.iter().flat_map(|g| g.iter()).map(|b| b.bytes.iter().map(|x| x.count_ones()).sum::<u32>()).sum::<u32>();
    assert_eq!(used(&w), used(&w0) + 3);

    // the written file opens in the editor (the game's loader)
    let png = dir.join("map.png");
    let o = editor(g, &[out.to_str().unwrap(), "--hq", "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // deterministic: the same edit again gives the same bytes (the World's generator from the file's seed)
    let again = dir.join("again.dat");
    let o = editor(g, &[file, "--new-hq", &arg, "--save-as", again.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&again).unwrap(), bytes);
    // new HQ + undo = the shipped file
    let back = dir.join("back.dat");
    let o = editor(g, &[file, "--new-hq", &arg, "--undo", "--save-as", back.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&back).unwrap(), orig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_hq_lieutenant_scenario() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // plain New HQ: 1, 2, 3, 5, 6, 12, 15; the person adds 4 (name pool) and the order serial every object list
    // chunk carries (7, 8, 9, 10, 22)
    case(&g, "Scene1.dat", "Scenarios/Scene1.dat", (112, 16), (112, 17), &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 22]);
}

#[test]
fn new_hq_lieutenant_tutorial() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    case(&g, "Tutorial1.dat", "Tutorials/Tutorial1.dat", (26, 12), (27, 12), &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 22]);
}

#[test]
fn new_hq_lieutenant_saved_game() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // the save's chunk 3 is not redone (as plain New HQ there); chunk 18 (the report) also carries the serial
    case(&g, "Week 25.011", "Saved Games/Week 25.011", (18, 12), (17, 12), &[1, 2, 4, 5, 6, 7, 8, 9, 10, 12, 15, 18, 22]);
}

#[test]
fn new_hq_lieutenant_refusals_write_nothing() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("newhqlt-refuse");
    let out = dir.join("x.dat");
    for (arg, why) in [
        ("0:112,16:xx", "expected G:X,Y or G:X,Y:lt"),
        ("0:112,16:lt:lt", "expected G:X,Y or G:X,Y:lt"),
        ("0:131,37:lt", "owned by gang 1"), // another gang's business: no person is made
        ("1:112,91:lt", "not a plain kind-1 tile"), // gang 0's HQ building
        ("4:112,16:lt", "no gang 4"),
    ] {
        let o = editor(&g, &["Scene1.dat", "--new-hq", arg, "--save-as", out.to_str().unwrap()]);
        assert!(!o.status.success(), "{arg} was accepted");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(why), "{arg}: {err}");
        assert!(!out.exists(), "{arg} wrote a file");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
