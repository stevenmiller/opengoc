// SPDX-License-Identifier: GPL-3.0-or-later
//! The Game Rules save record (`sim::city_rules::CityRules`, 76528cfb: Fan records 0x25 detectives / expansion and
//! 0x26 witnesses, 0x27 hood mix, 0x28 skill/raid choices and 0x29 collection reach) through the editor (health check, docs/map_editor.md section 21): an edited saved game keeps the
//! record it had (or none), through file-model edits (rename, split) and World edits (remove, New HQ with a
//! lieutenant), and undo gives the file back; an exported scenario carries no Game Rules record (the scenario's rules
//! come from the Game Rules page when it is started; the 1998 game cannot read them), also when a scenario-layout
//! file had one. The city is `new:7` made by the editor, the records are written into it here with the sim's own
//! writer. Skips when no game install is found.

use sim::city_rules::{CityRules, Witnesses};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn editor(g: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_editor")).arg("--game-dir").arg(g).args(args).output().expect("editor runs")
}

/// The file's Fan block (`None`: none).
fn fan(file: &[u8]) -> Option<Vec<u8>> {
    formats::save::parse_fan(file).unwrap().1
}

/// `base` with the Game Rules records of `rules` (`always`: the witness record also for Standard, as the game writes
/// it under original behaviour).
fn with_rules(base: &[u8], rules: CityRules, always: bool) -> Vec<u8> {
    let (parsed, _) = formats::save::parse_fan(base).unwrap();
    let mut recs = None;
    rules.append_with(&mut recs, always);
    formats::save::write::save_file(&parsed, recs.as_deref()).unwrap()
}

#[test]
fn edits_keep_the_game_rules_record_and_exports_drop_it() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let dir = std::env::temp_dir().join(format!("opengoc-editor-test-{}-rules", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let base = dir.join("Base.01");
    let o = editor(&g, &["new:7", "--save-as", base.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let base_bytes = std::fs::read(&base).unwrap();
    assert!(fan(&base_bytes).is_none(), "a generated city's save has no Fan block");
    // no record, the 1998 witnesses only (written under original behaviour), the Harder preset (both records)
    let cases = [("none", None), ("classic", Some((CityRules::CLASSIC, true))), ("harder", Some((CityRules::HARDER, false))),
        ("mix", Some((CityRules::STANDARD.with_hood_mix(1, 2).with_collection(1), false)))];
    // file-model edits and World edits (the places the health survey finds in new:7)
    let edits: [&[&str]; 4] = [&["--rename", "v:2:RULES CHECK"], &["--split-lot", "47,7:47,2"], &["--remove", "176,2"], &["--new-hq", "0:176,2:lt"]];
    for (name, rules) in cases {
        let file = dir.join(format!("{name}.01"));
        let bytes = match rules {
            None => base_bytes.clone(),
            Some((r, always)) => with_rules(&base_bytes, r, always),
        };
        std::fs::write(&file, &bytes).unwrap();
        let want = fan(&bytes);
        if let Some((r, _)) = rules {
            assert_eq!(CityRules::read(want.as_deref().unwrap()), r);
            assert_eq!(editor_core::City::from_bytes(&bytes).unwrap().to_bytes().unwrap(), bytes, "{name}: written back byte for byte");
        }
        for e in edits {
            let (out, back) = (dir.join(format!("{name}-edited.01")), dir.join(format!("{name}-back.01")));
            let mut a = vec![file.to_str().unwrap()];
            a.extend(e);
            a.extend(["--save-as", out.to_str().unwrap(), "--undo", "--save-as", back.to_str().unwrap()]);
            let o = editor(&g, &a);
            assert!(o.status.success(), "{name} {e:?}: {}", String::from_utf8_lossy(&o.stderr));
            let edited = std::fs::read(&out).unwrap();
            assert!(edited != bytes, "{name} {e:?}: changed nothing");
            assert_eq!(fan(&edited), want, "{name} {e:?}: the Fan block (Game Rules record) changed");
            assert_eq!(std::fs::read(&back).unwrap(), bytes, "{name} {e:?}: undo");
            if let Some((r, _)) = rules {
                assert_eq!(CityRules::read(fan(&edited).as_deref().unwrap()), r);
            }
        }
        // the export: a scenario without any Fan block
        let exp = dir.join(format!("export-{name}"));
        let o = editor(&g, &[file.to_str().unwrap(), "--export-scenario", exp.to_str().unwrap(), "--file", "Rules.dat", "--title", "RULES"]);
        assert!(o.status.success(), "{name} export: {}", String::from_utf8_lossy(&o.stderr));
        let s = std::fs::read(exp.join("Rules.dat")).unwrap();
        assert_eq!(formats::save::parse(&s).unwrap().game.layout, formats::save::header::Layout::Scenario);
        assert!(fan(&s).is_none(), "{name}: the exported scenario carries a Fan block");
    }
    // a scenario-layout file with a Game Rules record: exported without it, otherwise as it is
    let scene = g.join("Scenarios/Scene1.dat");
    if let Ok(shipped) = std::fs::read(&scene) {
        let rules = CityRules { g1: true, ga16: true, witnesses: Witnesses::Common, ..CityRules::HARDER.with_hood_mix(2, 1).with_collection(2) };
        let file = dir.join("Rules scene.dat");
        std::fs::write(&file, with_rules(&shipped, rules, false)).unwrap();
        let exp = dir.join("export-scene");
        let o = editor(&g, &[file.to_str().unwrap(), "--export-scenario", exp.to_str().unwrap(), "--file", "Scene rules.dat", "--title", "SCENE RULES"]);
        assert!(o.status.success(), "scenario export: {}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read(exp.join("Scene rules.dat")).unwrap(), shipped, "the scenario without its Game Rules records");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
