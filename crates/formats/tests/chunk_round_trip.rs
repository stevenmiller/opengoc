// SPDX-License-Identifier: GPL-3.0-or-later
//! Property tests for the save writer: read -> write -> read must give back the same model, and every chunk type the
//! writer supports must serialise back to the bytes it was read from (`docs/status/robustness.md`).
//!
//! Both directions are checked per file and per chunk id, so a regression names the chunk id that broke. The models
//! come from the install's own files; the test skips without an install.

use formats::save::{write, write_chunks, Save};
use std::path::{Path, PathBuf};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn state_files(g: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for dir in ["Saved Games", "Scenarios", "Tutorials", "Multiplayer Scenarios"] {
        let Ok(rd) = std::fs::read_dir(g.join(dir)) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if p.is_file() && !(dir == "Tutorials" && !name.ends_with(".dat")) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

/// `Save`'s own equality compares every typed chunk, the raw chunk list and the parsed references; the model is the
/// unit under test (the writer's byte output is checked separately, per chunk).
fn same_model(a: &Save, b: &Save) -> bool {
    a == b
}

/// Read -> write -> read gives the same model for every installed file. This exercises every chunk type the writer
/// serialises at once, in the file's own chunk order.
#[test]
fn read_write_read_keeps_the_model() {
    let Some(g) = game_dir() else {
        eprintln!("skipped: no game install (the state files come from it)");
        return;
    };
    let files = state_files(&g);
    if files.is_empty() {
        eprintln!("skipped: the install has no state files");
        return;
    }
    let mut bad = Vec::new();
    for f in &files {
        let bytes = std::fs::read(f).expect("state file");
        let first = formats::save::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let chunks = write_chunks::chunks(&first);
        let packed = write::write_packed(&chunks).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let second = formats::save::parse(&packed).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        if !same_model(&first, &second) {
            bad.push(f.display().to_string());
        }
    }
    assert!(bad.is_empty(), "read -> write -> read changed the model of: {bad:?}");
    println!("round trip: {} files", files.len());
}

/// Per chunk type: the chunk bytes the writer produces equal the chunk bytes the file carried, reported by chunk id.
/// (The whole-file container equality is covered by `save_write.rs`; this names the *type* on failure.)
#[test]
fn every_chunk_type_writes_back_its_bytes() {
    let Some(g) = game_dir() else {
        eprintln!("skipped: no game install (the state files come from it)");
        return;
    };
    let files = state_files(&g);
    if files.is_empty() {
        eprintln!("skipped: the install has no state files");
        return;
    }
    let mut bad: Vec<String> = Vec::new();
    let mut seen: std::collections::BTreeSet<u8> = std::collections::BTreeSet::new();
    for f in &files {
        let bytes = std::fs::read(f).expect("state file");
        let parsed = formats::save::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let original = formats::chunks::load_packed(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let written = write_chunks::chunks(&parsed);
        // a file's chunk list may differ from the writer's (a scenario has no chunk 20, a Fan file adds its blocks);
        // compare only ids present on both sides, and require every id of the original to be written
        for c in &original {
            seen.insert(c.id);
            match written.iter().find(|w| w.id == c.id) {
                None => bad.push(format!("{}: chunk {} is not written back", f.display(), c.id)),
                Some(w) if w.data != c.data => bad.push(format!("{}: chunk {} differs ({} vs {} bytes)", f.display(), c.id, c.data.len(), w.data.len())),
                Some(_) => {}
            }
        }
    }
    assert!(bad.is_empty(), "{} chunk(s) differ:\n{}", bad.len(), bad.join("\n"));
    println!("chunk types written back: {:?}", seen.iter().collect::<Vec<_>>());
}
