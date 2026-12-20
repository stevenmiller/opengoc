// SPDX-License-Identifier: GPL-3.0-or-later
//! Editor health check (docs/map_editor.md section 21): every edit of the editor on a saved game, two scenarios, a
//! tutorial and a generated city of the player's install, without the private reference save the older tests need.
//!
//! `editor <city> --health-survey` (src/health.rs) finds one place per edit where the edit path does it. Then, per
//! found edit, one editor run makes the edit, saves it, undoes every step, saves, redoes them and saves again; the
//! test checks: the edited file validates (`editor_core::City::validate`), reads back and writes back byte for byte,
//! the undone file is the opened file, the redone file is the edited file, and the file's Fan records (the Game Rules
//! record) are kept. A city is also exported as a scenario. With `OPENGOC_HEALTH_GAME_EXE` set (the port's game.exe)
//! every edited file also plays a week in it (`--save <file> --weeks 1 --ticks N --png`, N from
//! `OPENGOC_HEALTH_TICKS`, default 0: the week turn only) and the exported scenario starts and plays its week.
//!
//! The quick test (not ignored) surveys one scenario. The whole matrix is ignored (about 3 minutes per city):
//! `cargo test --release -p editor --test health -- --ignored`. Everything is written into a temporary folder;
//! nothing of the install is committed or changed. Skips when no install is found.

use editor_core::City;
use std::collections::BTreeSet;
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

/// The command-line switches that are one edit (one undo step) each.
const EDITS: &[&str] = &[
    "--rename", "--swap", "--lot", "--build", "--park", "--split-lot", "--merge-lot", "--remove", "--clear-block", "--sell-lots", "--multi", "--move-hq", "--new-hq", "--owner", "--controller", "--open", "--close", "--sell", "--unsell",
];

/// Found by the survey in every city of the matrix (the scenarios and tutorials are the same in every install).
const EVERYWHERE: &[&str] = &[
    "rename", "swap", "multi", "move-hq", "new-hq", "new-hq-lt", "owner", "controller", "close", "open", "remove", "clear-block", "park-cleared", "park-relayout", "split", "merge-back", "split-avenue", "merge-avenue",
];

/// One survey line: `Ok((edit, args))` or `Err((edit, why))`.
fn survey(g: &Path, city: &Path, template: &Path) -> Vec<Result<(String, Vec<String>), (String, String)>> {
    let o = editor(g, &[city.to_str().unwrap(), "--health-survey", "--lot-template", template.to_str().unwrap()]);
    assert!(o.status.success(), "{}: {}", city.display(), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            match (p.next(), p.next()) {
                (Some("ok"), Some(k)) => Some(Ok((k.to_string(), p.map(str::to_string).collect()))),
                (Some("none"), Some(k)) => Some(Err((k.to_string(), p.collect::<Vec<_>>().join(" ")))),
                _ => None,
            }
        })
        .collect()
}

fn ok_kinds(s: &[Result<(String, Vec<String>), (String, String)>]) -> BTreeSet<String> {
    s.iter().filter_map(|r| r.as_ref().ok().map(|(k, _)| k.clone())).collect()
}

/// A saved game of the install (`OPENGOC_HEALTH_SAVE` chooses one): a `.0N` file of the install's save folders, the
/// shortest folder name first (the single-player one), then the files named `Week ...` (a game in play), by name.
fn saved_game(g: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("OPENGOC_HEALTH_SAVE") {
        return Some(PathBuf::from(p));
    }
    let slot = |p: &Path| p.extension().is_some_and(|e| e.len() >= 2 && e.to_string_lossy().starts_with('0') && e.to_string_lossy().chars().all(|c| c.is_ascii_digit()));
    let mut v: Vec<(usize, bool, PathBuf)> = Vec::new();
    for d in std::fs::read_dir(g).ok()?.flatten().filter(|d| d.path().is_dir()) {
        let n = d.file_name().len();
        for f in std::fs::read_dir(d.path()).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && slot(p)) {
            let week = f.file_name().is_some_and(|s| s.to_string_lossy().starts_with("Week "));
            v.push((n, !week, f));
        }
    }
    v.sort();
    v.into_iter().next().map(|x| x.2)
}

/// The cities of the matrix: (name, file). A generated city (`new:7`) is saved first, so it edits as a file.
fn cities(g: &Path, dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    if let Some(s) = saved_game(g) {
        out.push(("saved game".to_string(), s));
    }
    for (n, p) in [("scenario 1", "Scenarios/Scene1.dat"), ("scenario 5", "Scenarios/Scene5.dat"), ("tutorial 1", "Tutorials/Tutorial1.dat")] {
        if g.join(p).is_file() {
            out.push((n.to_string(), g.join(p)));
        }
    }
    let new = dir.join("New city 7.01");
    let o = editor(g, &["new:7", "--save-as", new.to_str().unwrap()]);
    assert!(o.status.success(), "new:7: {}", String::from_utf8_lossy(&o.stderr));
    out.push(("generated city 7".to_string(), new));
    out
}

/// Runs a game.exe on `args` when `OPENGOC_HEALTH_GAME_EXE` is set; panics unless the week ends.
fn play(args: &[&str]) {
    let Some(exe) = std::env::var_os("OPENGOC_HEALTH_GAME_EXE") else { return };
    let ticks = std::env::var("OPENGOC_HEALTH_TICKS").unwrap_or_else(|_| "0".into());
    let o = Command::new(exe).args(args).args(["--weeks", "1", "--ticks", &ticks]).output().expect("game runs");
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success() && text.contains("has ended"), "game {args:?}: {}\n{text}", String::from_utf8_lossy(&o.stderr));
}

/// Every edit the survey finds in `file`: edit / save / undo / redo, the file checks (module docs). The edits done.
fn check_city(g: &Path, name: &str, file: &Path, dir: &Path) -> BTreeSet<String> {
    let template = g.join("Scenarios/Scene1.dat");
    let orig = std::fs::read(file).unwrap();
    let opened = City::from_bytes(&orig).unwrap();
    let s = survey(g, file, &template);
    for r in &s {
        match r {
            Ok((k, a)) => eprintln!("{name}: ok {k}: {}", a.join(" ")),
            Err((k, why)) => eprintln!("{name}: none {k}: {why}"),
        }
    }
    let ext = file.extension().map_or("01".to_string(), |e| e.to_string_lossy().into_owned());
    for (k, args) in s.iter().filter_map(|r| r.as_ref().ok()) {
        let n = args.iter().filter(|a| EDITS.contains(&a.as_str())).count();
        let (a, b, c) = (dir.join(format!("{k}.{ext}")), dir.join(format!("{k}-undone.{ext}")), dir.join(format!("{k}-redone.{ext}")));
        let mut cmd: Vec<&str> = vec![file.to_str().unwrap()];
        cmd.extend(args.iter().map(String::as_str));
        cmd.extend(["--save-as", a.to_str().unwrap()]);
        cmd.extend(std::iter::repeat("--undo").take(n));
        cmd.extend(["--save-as", b.to_str().unwrap()]);
        cmd.extend(std::iter::repeat("--redo").take(n));
        cmd.extend(["--save-as", c.to_str().unwrap()]);
        let o = editor(g, &cmd);
        assert!(o.status.success(), "{name} {k} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        let edited = std::fs::read(&a).unwrap();
        if matches!(k.as_str(), "open" | "unsell" | "merge-back") {
            // close then open again, sell then take off sale (the flag word back as it was), split then merge with
            // the opened file's lot group as template (docs/map_editor.md section 14): the opened file again
            assert!(edited == orig, "{name} {k}: the two edits do not give the opened file back");
        } else {
            assert!(edited != orig, "{name} {k}: the edit changed nothing");
        }
        let city = City::from_bytes(&edited).unwrap();
        assert!(city.validate().is_empty(), "{name} {k}: {:?}", city.validate());
        assert_eq!(city.to_bytes().unwrap(), edited, "{name} {k}: the edited file does not write back byte for byte");
        assert_eq!(city.layout(), opened.layout(), "{name} {k}: the layout changed");
        assert_eq!(city.fan_records(), opened.fan_records(), "{name} {k}: the Fan records (Game Rules) changed");
        assert_eq!(std::fs::read(&b).unwrap(), orig, "{name} {k}: undo does not give the opened file back");
        assert_eq!(std::fs::read(&c).unwrap(), edited, "{name} {k}: redo does not give the edited file back");
        play(&["--save", a.to_str().unwrap(), "--png", dir.join(format!("{k}-week.png")).to_str().unwrap()]);
    }
    // export as a scenario (an edited city: the rename)
    let exp = dir.join("export");
    let o = editor(g, &[file.to_str().unwrap(), "--rename", "v:2:HEALTH CHECK", "--export-scenario", exp.to_str().unwrap(), "--file", "Health.dat", "--title", "HEALTH CHECK"]);
    assert!(o.status.success(), "{name} export: {}", String::from_utf8_lossy(&o.stderr));
    let bytes = std::fs::read(exp.join("Health.dat")).unwrap();
    let c = City::from_bytes(&bytes).unwrap();
    assert_eq!(c.layout(), formats::save::header::Layout::Scenario, "{name}: the export is a scenario");
    assert!(c.validate().is_empty(), "{name} export: {:?}", c.validate());
    assert_eq!(c.fan_records(), None, "{name}: an exported scenario carries no Fan record (no Game Rules record)");
    assert!(formats::chunks::load_packed_fan(&bytes).unwrap().1.is_none(), "{name}: an exported scenario has no Fan block");
    play(&["--new", exp.join("Health.dat").to_str().unwrap(), "--png", dir.join("export-week.png").to_str().unwrap()]);
    let done = ok_kinds(&s);
    let missing: Vec<&&str> = EVERYWHERE.iter().filter(|k| !done.contains(**k)).collect();
    assert!(missing.is_empty(), "{name}: the survey found no place for {missing:?}");
    done
}

fn matrix_city(which: &str) {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = temp_dir(&format!("health-{}", which.replace(' ', "_")));
    let Some((name, file)) = cities(&g, &dir).into_iter().find(|(n, _)| n.starts_with(which)) else {
        return eprintln!("skipped: the install has no {which}");
    };
    let done = check_city(&g, &name, &file, &dir);
    // a saved game in play has unowned one-tile businesses (lot / build) and gang businesses to sell
    if which == "saved game" {
        for k in ["lot", "build", "sell", "unsell"] {
            assert!(done.contains(k), "{name}: the survey found no place for {k}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore]
fn health_saved_game() {
    matrix_city("saved game");
}

#[test]
#[ignore]
fn health_scenario_1() {
    matrix_city("scenario 1");
}

#[test]
#[ignore]
fn health_scenario_5() {
    matrix_city("scenario 5");
}

#[test]
#[ignore]
fn health_tutorial_1() {
    matrix_city("tutorial 1");
}

#[test]
#[ignore]
fn health_generated_city() {
    matrix_city("generated city");
}

/// The edits beside the river and the railway are found in the shipped scenarios / tutorial (the same in every
/// install): Scene5's lot group beside the river splits, Scene1's parks beside the river and Tutorial1's beside the
/// railway merge.
#[test]
#[ignore]
fn health_river_and_railway() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let t = g.join("Scenarios/Scene1.dat");
    for (file, kind) in [("Scenarios/Scene5.dat", "split-river"), ("Scenarios/Scene1.dat", "merge-river"), ("Tutorials/Tutorial1.dat", "merge-rail")] {
        if !g.join(file).is_file() {
            return eprintln!("skipped: the install has no {file}");
        }
        let s = survey(&g, &g.join(file), &t);
        assert!(ok_kinds(&s).contains(kind), "{file}: no {kind}: {s:?}");
    }
}

/// Quick (not ignored, about 40 s): the survey of Scene1 still finds every edit it found at the health check of
/// 2026-12-20, so a game / sim change that makes an edit refuse everywhere shows in the normal test run.
#[test]
fn health_survey_scenario() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let file = g.join("Scenarios/Scene1.dat");
    if !file.is_file() {
        return eprintln!("skipped: the install has no Scenarios/Scene1.dat");
    }
    let s = survey(&g, &file, &file);
    let done = ok_kinds(&s);
    let missing: Vec<&&str> = EVERYWHERE.iter().filter(|k| !done.contains(**k)).collect();
    assert!(missing.is_empty(), "Scene1: the survey found no place for {missing:?}: {s:?}");
    for k in ["sell", "unsell", "merge", "merge-river"] {
        assert!(done.contains(k), "Scene1: no {k}: {s:?}");
    }
}
