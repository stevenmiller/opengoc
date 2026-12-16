// SPDX-License-Identifier: GPL-3.0-or-later
//! "Export as scenario" headless (`editor <city> --export-scenario <folder> [--title] [--description] [--file]`, the
//! same `City::export_scenario` as the window's Ctrl+E): the scenario file, the game's list with the new entry, the
//! README, the install guard. Reads the install copy in `re/original` at test time (skips when it is missing).

use editor_core::City;
use formats::save::header::Layout;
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

fn latin1(p: &Path) -> String {
    std::fs::read(p).unwrap().iter().map(|&c| c as char).collect()
}

/// The (title, file) pairs of a Scenario.txt text, read as the original's reader 0x647C20 (count, title, lines up to
/// one containing `]`, file; `#` lines skipped).
fn entries(list: &str) -> Vec<(String, String)> {
    let mut lines = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let n: usize = lines.next().unwrap().parse().unwrap();
    (0..n)
        .map(|_| {
            let title = lines.next().unwrap().to_string();
            while !lines.next().unwrap().contains(']') {}
            (title, lines.next().unwrap().to_string())
        })
        .collect()
}

#[test]
fn scenario_exports_unchanged_with_list_entry() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("scen").join("Scenarios out");
    let o = editor(&g, &["Scene1.dat", "--export-scenario", dir.to_str().unwrap(), "--title", "MY CITY", "--description", "MY CITY.~Made in the editor.", "--file", "My City.dat"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // an unedited scenario is written as it is
    assert_eq!(std::fs::read(dir.join("My City.dat")).unwrap(), std::fs::read(g.join("Scenarios/Scene1.dat")).unwrap());
    let shipped = entries(&String::from_utf8_lossy(&formats::xtx::decrypt(&std::fs::read(g.join("Data/Scenario.xtx")).unwrap())));
    let list = latin1(&dir.join("Scenario.txt"));
    let got = entries(&list);
    assert_eq!(got.len(), shipped.len() + 1);
    assert_eq!(&got[..shipped.len()], &shipped[..], "the shipped entries stay as they are");
    assert_eq!(got.last().unwrap(), &("MY CITY".to_string(), "My City.dat".to_string()));
    assert!(list.contains("[MY CITY.~Made in the editor.]\r\n"), "{list}");
    let readme = latin1(&dir.join("README.txt"));
    assert!(readme.contains("Scenarios folder") && readme.contains("Data\\Scenario.txt"), "{readme}");
    // a second export of the same file name replaces its entry; another name adds one
    let o = editor(&g, &["Scene2.dat", "--export-scenario", dir.to_str().unwrap(), "--title", "MY CITY 2", "--file", "My City.dat"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let got = entries(&latin1(&dir.join("Scenario.txt")));
    assert_eq!(got.len(), shipped.len() + 1);
    assert_eq!(got.last().unwrap().0, "MY CITY 2");
    let o = editor(&g, &["Scene3.dat", "--export-scenario", dir.to_str().unwrap(), "--file", "Third.dat"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let got = entries(&latin1(&dir.join("Scenario.txt")));
    assert_eq!(got.len(), shipped.len() + 2);
    assert_eq!(got.last().unwrap(), &("SCENE3".to_string(), "Third.dat".to_string()));
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn saved_layout_city_converts_to_scenario_layout() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir("scen-tut");
    let o = editor(&g, &["Tutorial1.dat", "--rename", "h:3:editor st", "--export-scenario", dir.to_str().unwrap(), "--title", "TUTORIAL CITY", "--file", "Tut1.dat"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(c) = City::load(&dir.join("Tut1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(c.layout(), Layout::Scenario);
    assert_eq!(c.raw().game.version.text, "V1.0b1r161098-01(E)");
    assert_eq!(c.street_name(editor_core::Axis::Horizontal, 3).unwrap(), "EDITOR ST");
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let Ok(t) = City::load(&g.join("Tutorials/Tutorial1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(c.raw().game.city.blocks, t.raw().game.city.blocks, "the map is kept");
    // the editor (the game's loader) opens the scenario again
    let png = dir.join("map.png");
    let o = editor(&g, &[dir.join("Tut1.dat").to_str().unwrap(), "--png", png.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_refuses_the_install_and_bad_entries() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let before = std::fs::read_dir(g.join("Scenarios")).unwrap().count();
    let o = editor(&g, &["Scene1.dat", "--export-scenario", g.join("Scenarios").to_str().unwrap(), "--file", "Zz editor test.dat"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("inside the game install"));
    assert!(!g.join("Scenarios/Zz editor test.dat").exists() && !g.join("Scenarios/Scenario.txt").exists());
    assert_eq!(std::fs::read_dir(g.join("Scenarios")).unwrap().count(), before);
    let o = editor(&g, &["Scene1.dat", "--export-scenario", g.join("Data").to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(!g.join("Data/Scenario.txt").exists());
    let dir = temp_dir("scen-bad");
    for (flag, v) in [("--title", "A]B"), ("--description", "x]y"), ("--file", "..\\up.dat"), ("--file", "noext")] {
        let o = editor(&g, &["Scene1.dat", "--export-scenario", dir.to_str().unwrap(), flag, v]);
        assert!(!o.status.success(), "{flag} {v} accepted");
    }
    assert!(!dir.exists(), "nothing written for a refused entry");
}

#[test]
fn export_refuses_linked_install_data_and_its_real_path() {
    let Some(g) = game_dir() else { return eprintln!("skip: no install") };
    let dir = temp_dir("linked-data");
    let install = dir.join("install");
    let data = dir.join("shared-data");
    std::fs::create_dir_all(&install).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    fn copy_tree(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy_tree(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    copy_tree(&g.join("Data"), &data);
    let exe = formats::GameDir::new(&g).executable().unwrap().to_path_buf();
    std::fs::copy(&exe, install.join(exe.file_name().unwrap())).unwrap();
    for entry in std::fs::read_dir(&g).unwrap().flatten().filter(|e| e.path().is_dir()) {
        let target = if entry.file_name() == "Data" { data.clone() } else { entry.path() };
        let link = install.join(entry.file_name());
        #[cfg(windows)]
        {
            let out = Command::new("cmd").args(["/C", "mklink", "/J"])
                .arg(link.to_string_lossy().replace('/', "\\"))
                .arg(target.to_string_lossy().replace('/', "\\")).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link).unwrap();
    }
    for target in [install.join("Data"), data.clone(), data.join("new-folder")] {
        let o = editor(&install, &["Scene1.dat", "--export-scenario", target.to_str().unwrap(), "--file", "Guard test.dat"]);
        assert!(!o.status.success(), "export to {} accepted", target.display());
        assert!(String::from_utf8_lossy(&o.stderr).contains("inside the game install"), "{}", String::from_utf8_lossy(&o.stderr));
    }
    assert!(!data.join("Guard test.dat").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

// ---------------------------------------------------------------------------------------------------------------
// Station squads (run 67 g): generated cities and saved games export; the police's fifth list goes back to the pool.

#[allow(dead_code)]
#[path = "../src/station_restore.rs"]
mod station_restore;

use sim::world::{ObjData, ObjId, World};

fn world_of(g: &Path, bytes: &[u8]) -> World {
    let save = formats::save::parse(bytes).unwrap();
    World::from_save(save, formats::tables::Tables::load(&formats::GameDir::new(g)).unwrap())
}

/// The police's type-0x12 list lengths and pool size of a scenario-layout file.
fn police_lists(p: &Path) -> (Vec<usize>, usize) {
    let save = formats::save::parse(&std::fs::read(p).unwrap()).unwrap();
    assert_eq!(save.game.layout, Layout::Scenario);
    let w = World::from_save(save, formats::tables::Tables::load(&formats::GameDir::new(game_dir().unwrap())).unwrap());
    let police = w.lists.t21.unwrap();
    let lists: Vec<usize> = (0..5).map(|i| w.obj(police).child_list(&format!("type12.{i}")).len()).collect();
    (lists, w.obj(police).child_list("type11").len())
}

/// The scenario-layout police record as the file holds it: four type-0x12 lists (`Type21_load_scen` 0x44D4F0).
fn type21_lists(p: &Path) -> usize {
    let save = formats::save::parse(&std::fs::read(p).unwrap()).unwrap();
    let w = World::from_save(save, formats::tables::Tables::load(&formats::GameDir::new(game_dir().unwrap())).unwrap());
    let police = w.lists.t21.unwrap();
    w.obj(police).children.iter().filter(|c| c.field.starts_with("type12.")).count()
}

fn pool_and_station(w: &World) -> (usize, usize, usize) {
    let police = w.lists.t21.unwrap();
    let st = w.obj(police).child_list("type12.4");
    let members: usize = st.iter().map(|&d| w.obj(d).child_list("members").len()).sum();
    (w.obj(police).child_list("type11").len(), st.len(), members)
}

#[test]
fn generated_city_and_saved_game_export_with_station_squads() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let dir = temp_dir("scen-station");
    // a generated city (its first weekly made 7 station squads)
    let o = editor(&g, &["new:7", "--save-as", dir.join("new7.01").to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let before = pool_and_station(&world_of(&g, &std::fs::read(dir.join("new7.01")).unwrap()));
    assert!(before.1 > 0, "the generated city has station squads");
    for (city, file, before) in [
        (dir.join("new7.01").to_str().unwrap().to_string(), "N7.dat", before),
        ("Week 25.011".to_string(), "W25.dat", pool_and_station(&world_of(&g, &std::fs::read(g.join("Saved Games/Week 25.011")).unwrap()))),
    ] {
        assert!(before.1 > 0, "{city}: station squads");
        let o = editor(&g, &[&city, "--export-scenario", dir.to_str().unwrap(), "--file", file]);
        assert!(o.status.success(), "{city}: {}", String::from_utf8_lossy(&o.stderr));
        let p = dir.join(file);
        let Ok(c) = City::load(&p) else { eprintln!("skipped: private game data is not in this install"); return; };
        assert_eq!(c.layout(), Layout::Scenario);
        assert_eq!(c.raw().game.version.text, "V1.0b1r161098-01(E)");
        assert!(c.validate().is_empty(), "{city}: {:?}", c.validate());
        // four police lists; every station detective and member is a pool policeman again
        assert_eq!(type21_lists(&p), 4, "{city}");
        let (lists, pool) = police_lists(&p);
        assert_eq!(lists[4], 0, "{city}");
        assert_eq!(pool, before.0 + before.1 + before.2, "{city}: pool {pool}, before {before:?}");
        // the editor (the game's loader) opens it again
        let png = dir.join(format!("{file}.png"));
        let o = editor(&g, &[p.to_str().unwrap(), "--png", png.to_str().unwrap()]);
        assert!(o.status.success(), "{city}: {}", String::from_utf8_lossy(&o.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The reverse is exact where the file holds the state: a shipped scenario made a saved game, the stations
/// allocated (`sim::police_week::allocate_stations`, the port of 0x574DF0, golden-checked), then restored, gives
/// the same pool (the same objects in the same order) with the same data, but for the leaders' empty current order
/// (kind 0, place -1), which 0x748A60 drops and the retirement frees.
#[test]
fn station_restore_reverses_the_allocation() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let mut w = world_of(&g, &std::fs::read(g.join("Scenarios/Scene1.dat")).unwrap());
    sim::new_game::to_saved_layout(&mut w);
    let police = w.lists.t21.unwrap();
    let pool0 = w.obj(police).child_list("type11").to_vec();
    let data0: Vec<ObjData> = pool0.iter().map(|&p| w.obj(p).data.clone()).collect();
    let retired0 = w.lists.objects.clone();
    let rep = sim::police_week::allocate_stations(&mut w).unwrap();
    assert!(rep.squads > 0 && rep.members > 0, "{rep:?}");
    let leaders: Vec<ObjId> = w.lists.objects.iter().copied().filter(|x| !retired0.contains(x)).collect();
    assert_eq!(leaders.len() as u32, rep.squads);
    let r = station_restore::restore_station_squads(&mut w).unwrap();
    assert_eq!((r.detectives as u32, r.members as u32), (rep.squads, rep.members));
    assert_eq!(w.obj(police).child_list("type11"), &pool0[..], "the pool's objects and order");
    assert!(w.obj(police).child_list("type12.4").is_empty());
    assert_eq!(w.lists.objects, retired0, "game list +0x24 as before");
    for (&p, d0) in pool0.iter().zip(&data0) {
        let mut want = d0.clone();
        if leaders.contains(&p) {
            if let ObjData::T11(t) = &mut want {
                let r = t.base.base.route.take().expect("a pool policeman's empty order");
                assert!(r.head.f_10 == 0 && r.head.pos_14.x == -1, "{r:?}");
            }
        }
        assert_eq!(w.obj(p).data, want, "pool policeman {:?}", w.obj(p).game_id);
        assert!(w.obj(p).links.iter().all(|l| l.field != "+0x88" || l.target == sim::world::Ref::Null));
    }
}

/// Refused (and nothing changed) when a squad cannot go back exactly: a station detective holding a prisoner, or
/// his policeman no longer in game list `+0x24`.
#[test]
fn station_restore_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    if !g.join("Saved Games/Week 25.011").exists() {
        eprintln!("skipped: the install has no Saved Games/Week 25.011 (the reference save)");
        return;
    }
    let base = world_of(&g, &std::fs::read(g.join("Saved Games/Week 25.011")).unwrap());
    let police = base.lists.t21.unwrap();
    let d = base.obj(police).child_list("type12.4")[0];
    let mut w = base.clone();
    let other = w.obj(police).child_list("type11")[0];
    for l in w.obj_mut(d).links.iter_mut().filter(|l| l.field == "+0xBC") {
        l.target = sim::world::Ref::To(other);
    }
    let e = station_restore::restore_station_squads(&mut w).unwrap_err();
    assert!(e.contains("prisoner"), "{e}");
    assert_eq!(w.obj(police).child_list("type12.4"), base.obj(police).child_list("type12.4"));
    let mut w = base.clone();
    let gid = w.obj(d).game_id;
    let src: Vec<ObjId> = w.lists.objects.iter().copied().filter(|&s| w.obj(s).game_id == gid).collect();
    w.lists.objects.retain(|s| !src.contains(s));
    let e = station_restore::restore_station_squads(&mut w).unwrap_err();
    assert!(e.contains("not in the file"), "{e}");
    assert_eq!(w.obj(police).child_list("type11"), base.obj(police).child_list("type11"));
}
