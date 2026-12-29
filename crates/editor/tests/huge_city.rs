#![cfg(feature = "fan-edition")]
// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 82 j (Fan large city step 7, docs/fan_large_city_step7.md): the editor opens and saves a Fan Huge city
//! (80 x 64 blocks, Fan V2 layout). The city is made by the editor itself (`editor new:1:size=huge --save-as`),
//! so the test needs no game binary (the game's own `--city-size` was removed in 35c25d9 and a built `game` could be
//! older than the test); skips when no game install is found.

use std::path::PathBuf;
use std::process::Command;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

#[test]
fn huge_city_opens_validates_and_saves() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let editor = PathBuf::from(env!("CARGO_BIN_EXE_editor"));
    let dir = std::env::temp_dir().join(format!("opengoc-editor-test-{}-huge", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Huge.03");
    let o = Command::new(&editor).arg("--game-dir").arg(&g).args(["new:1:size=huge", "--save-as"]).arg(&file).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(bytes) = std::fs::read(&file) else { return eprintln!("skipped: private game data is not in this install") };
    let wide = formats::save::fan_format(&bytes).unwrap().is_some_and(|f| f.is_wide());
    assert!(wide, "V2 record");
    // the file model: size, the large junction stride, no validation issue, written back byte for byte
    let core = editor_core::City::from_bytes(&bytes).expect("open");
    assert_eq!(core.size_blocks(), (80, 64));
    assert_eq!(core.large_stride(), Some(81));
    let issues: Vec<String> = core.validate().into_iter().map(|i| i.what).take(5).collect();
    assert!(issues.is_empty(), "{issues:?}");
    assert!(core.to_bytes().unwrap() == bytes, "written back byte for byte");
    // the editor binary: opens it (as the Fan edition) and saves it unchanged; a street rename past the original's
    // 41 streets saves and validates
    let same = dir.join("Same.04");
    let o = Command::new(&editor).arg("--game-dir").arg(&g).arg(&file).arg("--save-as").arg(&same).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(std::fs::read(&same).unwrap() == bytes, "unchanged save");
    let renamed = dir.join("Renamed.05");
    let o = Command::new(&editor).arg("--game-dir").arg(&g).arg(&file).args(["--rename", "v:70:Testavenue", "--save-as"]).arg(&renamed).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let r = editor_core::City::from_bytes(&std::fs::read(&renamed).unwrap()).expect("reopen");
    assert!(r.validate().is_empty());
    assert_eq!(r.raw().game.street_names.vertical[70].to_ascii_uppercase(), b"TESTAVENUE".to_vec());
    let _ = std::fs::remove_dir_all(&dir);
}
