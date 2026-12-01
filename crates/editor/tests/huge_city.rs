// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 82 j (Fan large city step 7, docs/fan_large_city_step7.md): the editor opens and saves a Fan Huge city
//! (80 x 64 blocks, Fan V2 layout). The city is made by the game binary of the same build
//! (`game --edition fan --new-city 1 --city-size huge --save-out`); skips when it or the game data is missing.

use std::path::PathBuf;
use std::process::Command;

fn bin(name: &str) -> Option<PathBuf> {
    // target/<profile>/deps/huge_city-*.exe -> target/<profile>/<name>.exe
    let p = std::env::current_exe().ok()?.parent()?.parent()?.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    p.exists().then_some(p)
}

#[test]
fn huge_city_opens_validates_and_saves() {
    let Some(game) = bin("game") else { return eprintln!("skip: no game binary") };
    let dir = std::env::temp_dir().join(format!("opengoc-editor-test-{}-huge", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Huge.03");
    let out = Command::new(&game).args(["--edition", "fan", "--new-city", "1", "--city-size", "huge", "--save-out"]).arg(&file).output().expect("game runs");
    if !out.status.success() || !file.exists() {
        return eprintln!("skip: no game data ({})", String::from_utf8_lossy(&out.stderr));
    }
    let Ok(bytes) = std::fs::read(&file) else { eprintln!("skipped: private game data is not in this install"); return; };
    let wide = formats::save::fan_format(&bytes).unwrap().is_some_and(|f| f.is_wide());
    // `cargo test -p editor` does not rebuild the game binary: one older than this test (built before run 82 j)
    // may not know `--city-size` and writes an original-size city; skip then instead of failing
    let age = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if !wide && age(&game) < std::env::current_exe().ok().as_deref().and_then(age) {
        return eprintln!("skip: game binary {} is older than this test; build it with `cargo build --release -p game`", game.display());
    }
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
    let Some(editor) = bin("editor").or_else(|| Some(PathBuf::from(env!("CARGO_BIN_EXE_editor")))) else { return };
    let same = dir.join("Same.04");
    let o = Command::new(&editor).arg(&file).arg("--save-as").arg(&same).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(std::fs::read(&same).unwrap() == bytes, "unchanged save");
    let renamed = dir.join("Renamed.05");
    let o = Command::new(&editor).arg(&file).args(["--rename", "v:70:Testavenue", "--save-as"]).arg(&renamed).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let r = editor_core::City::from_bytes(&std::fs::read(&renamed).unwrap()).expect("reopen");
    assert!(r.validate().is_empty());
    assert_eq!(r.raw().game.street_names.vertical[70].to_ascii_uppercase(), b"TESTAVENUE".to_vec());
    let _ = std::fs::remove_dir_all(&dir);
}
