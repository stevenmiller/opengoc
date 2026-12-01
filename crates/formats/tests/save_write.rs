// SPDX-License-Identifier: GPL-3.0-or-later
//! Writer round trip on all 28 shipped state files: unpack -> chunks -> container -> pack gives the original
//! file byte for byte.

use std::path::{Path, PathBuf};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn state_files() -> Vec<PathBuf> {
    let Some(g) = game_dir() else { return vec![] };
    let mut v = Vec::new();
    for dir in ["Saved Games", "Scenarios", "Multiplayer Scenarios", "Tutorials"] {
        let Ok(rd) = std::fs::read_dir(g.join(dir)) else { continue };
        for e in rd {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
            if p.is_file() && !(dir == "Tutorials" && !name.ends_with(".dat")) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

#[test]
fn every_state_file_repacks_byte_identical() {
    let files = state_files();
    if files.is_empty() {
        return;
    }
    if files.len() != 28 {
        eprintln!("skipped: the install has {} state files, the test is measured on 28", files.len());
        return;
    }
    for p in &files {
        let orig = std::fs::read(p).unwrap();
        let chunks = formats::chunks::load_packed(&orig).unwrap();
        let out = formats::save::write::write_packed(&chunks).unwrap();
        assert!(out == orig, "{}: {} vs {} bytes", p.display(), out.len(), orig.len());
    }
}

#[test]
fn names_dat_repacks_byte_identical() {
    let Some(g) = game_dir() else { return };
    let orig = std::fs::read(g.join("Data/Names/Names.dat")).unwrap();
    let un = formats::pack::unpack(&orig).unwrap();
    // the unpacked data ends with padding junk; Names.dat is 163 196 bytes of real data
    let out = formats::pack_write::pack(&un[..163_196]).unwrap();
    assert!(out == orig, "{} vs {}", out.len(), orig.len());
}

/// The typed small chunks serialise back to exactly the bytes they were parsed from, and the whole file
/// written from the parsed `Save` is byte-identical.
#[test]
fn typed_chunks_serialise_exactly() {
    let files = state_files();
    for p in &files {
        let orig = std::fs::read(p).unwrap();
        let save = formats::save::parse(&orig).unwrap();
        let ids = formats::save::write_chunks::all_chunks(&save);
        // every stored chunk has a serialiser (nothing is copied from `Save::raw`)
        for c in &save.raw {
            assert!(ids.iter().any(|t| t.0 == c.id), "{} chunk {} not serialised", p.display(), c.id);
        }
        for (id, bytes) in &ids {
            assert!(bytes.as_slice() == save.chunk(*id).unwrap(), "{} chunk {id}", p.display());
        }
        let out = formats::save::write::write_packed(&formats::save::write_chunks::chunks(&save)).unwrap();
        assert!(out == orig, "{}", p.display());
    }
}

/// Run 82 k (gate P9): `save_file_owned` (each stage freed once the next one is built) writes the same bytes as
/// `save_file`, with and without a Fan block; `pack_owned` the same as `pack`.
#[test]
fn owned_writer_gives_the_same_bytes() {
    for p in state_files().iter().take(6) {
        let save = formats::save::parse(&std::fs::read(p).unwrap()).unwrap();
        for fan in [None, Some(&b"\x01\x04\x00\x00\x00abcd"[..])] {
            let a = formats::save::write::save_file(&save, fan).unwrap();
            let b = formats::save::write::save_file_owned(save.clone(), fan).unwrap();
            assert!(a == b, "{} fan {}", p.display(), fan.is_some());
        }
    }
    let d: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 13) as u8 | (i % 5 == 0) as u8 * 0x80).collect();
    assert_eq!(formats::pack_write::pack(&d).unwrap(), formats::pack_write::pack_owned(d.clone()).unwrap());
}
