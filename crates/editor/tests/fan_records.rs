#![cfg(feature = "fan-edition")]
// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 82 ah (docs/fan_gang_merger.md): a Fan save's Fan block records (0x22 Hold the city, 0x23 message log filters, 0x24
//! Gang merger, and other enabled Fan records)
//! survive an edit in the editor: a street rename by the editor binary (a file-model edit) and a whole-file
//! replacement as the World edits make it (`City::replace_file` with a file that has no records). The city is made
//! by the editor (`editor new:1 --save-as`) and the three records are written into it here; the game binary's
//! `--hold-city` and merger options were removed in 35c25d9, so the test no longer needs a game binary (which
//! could be older than the test). Skips when no game install is found. A Legacy save still writes back byte for byte.

use std::path::PathBuf;
use std::process::Command;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

/// One Fan record `{u8 tag, u32 len, data}`.
fn record(tag: u8, data: &[u8]) -> Vec<u8> {
    let mut r = vec![tag];
    r.extend_from_slice(&(data.len() as u32).to_le_bytes());
    r.extend_from_slice(data);
    r
}

/// The records of the given tag in a file's Fan block.
fn records(file: &[u8], tag: u8) -> Vec<Vec<u8>> {
    let (_, fan) = formats::save::parse_fan(file).expect("parse");
    let b = fan.unwrap_or_default();
    let mut out = Vec::new();
    let mut p = 0usize;
    while p + 5 <= b.len() {
        let n = u32::from_le_bytes(b[p + 1..p + 5].try_into().unwrap()) as usize;
        if b[p] == tag {
            out.push(b[p..p + 5 + n].to_vec());
        }
        p += 5 + n;
    }
    out
}

#[test]
fn fan_records_survive_editor_edits() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let editor = PathBuf::from(env!("CARGO_BIN_EXE_editor"));
    let dir = std::env::temp_dir().join(format!("opengoc-editor-test-{}-fanrec", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Fan.03");
    let o = Command::new(&editor).arg("--game-dir").arg(&g).args(["new:1", "--save-as"]).arg(&file).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(made) = std::fs::read(&file) else { return eprintln!("skipped: private game data is not in this install") };
    // the generated city plus one record of each supported tag: Hold the city (both options on, four streaks), a message
    // log filter (one byte) and the Gang merger (on, no offer waiting, price 0, count 0)
    let (parsed, fan) = formats::save::parse_fan(&made).unwrap();
    assert!(editor_core::fan_rest(fan.as_deref().unwrap_or_default()).is_none(), "a generated city has no Fan records yet");
    let mut recs = record(0x22, &[0b11, 4, 1, 2, 3, 4]);
    recs.extend(record(0x23, &[0b0101]));
    let mut merger = vec![1u8, 0, 0, 0]; // on, no offer waiting, from, to
    merger.extend_from_slice(&0i32.to_le_bytes()); // price
    merger.extend_from_slice(&0u32.to_le_bytes()); // count
    recs.extend(record(0x24, &merger));
    let bytes = formats::save::write::save_file(&parsed, Some(&recs)).unwrap();
    std::fs::write(&file, &bytes).unwrap();
    let tags = [0x22u8, 0x23, 0x24];
    let all = |f: &[u8]| tags.map(|t| records(f, t));
    let want = all(&bytes);
    assert!(want.iter().all(|r| r.len() == 1), "the Fan game carries each supported record");
    // the file model keeps them through open / save and through a whole-file replacement without records
    let mut core = editor_core::City::from_bytes(&bytes).expect("open");
    assert!(core.to_bytes().unwrap() == bytes, "written back byte for byte");
    let bare = formats::save::write::save_file(core.raw(), None).unwrap();
    assert!(records(&bare, 0x24).is_empty());
    core.replace_file(&bare).expect("replace");
    let after = core.to_bytes().unwrap();
    assert_eq!(all(&after), want, "kept through replace_file");
    // the editor binary: a street rename saves the records unchanged
    let renamed = dir.join("Renamed.04");
    let o = Command::new(&editor).arg("--game-dir").arg(&g).arg(&file).args(["--rename", "v:3:Testavenue", "--save-as"]).arg(&renamed).output().expect("editor runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let Ok(r) = std::fs::read(&renamed) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_eq!(all(&r), want, "kept through an editor edit");
    let c = editor_core::City::from_bytes(&r).expect("reopen");
    assert_eq!(c.raw().game.street_names.vertical[3].to_ascii_uppercase(), b"TESTAVENUE".to_vec());
    // a Legacy save (no Fan block) still writes back byte for byte
    let legacy = g.join("Saved Games").join("Week 25.011");
    if let Ok(l) = std::fs::read(&legacy) {
        let c = editor_core::City::from_bytes(&l).expect("open legacy");
        assert!(c.fan_records().is_none());
        assert!(c.to_bytes().unwrap() == l, "Legacy save byte for byte");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
