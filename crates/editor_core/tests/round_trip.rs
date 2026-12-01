// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor's data layer on the shipped state files (read from `re/original` at test time, never copied): loading
//! and writing back is byte-identical, and the validated edits survive a write / load cycle and touch nothing else.

use std::path::{Path, PathBuf};

use editor_core::{Axis, City};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn state_files(g: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for dir in ["Saved Games", "Scenarios", "Multiplayer Scenarios", "Tutorials"] {
        for e in std::fs::read_dir(g.join(dir)).unwrap() {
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
fn every_state_file_round_trips_unchanged_and_validates() {
    let Some(g) = game_dir() else { return };
    let files = state_files(&g);
    if files.len() != 28 {
        eprintln!("skipped: the install has {} state files, the test is measured on 28", files.len());
        return;
    }
    for p in &files {
        let Ok(orig) = std::fs::read(p) else { eprintln!("skipped: private game data is not in this install"); return; };
        let city = City::from_bytes(&orig).unwrap();
        assert!(!city.is_dirty());
        assert_eq!(city.size_blocks(), (40, 32));
        assert!(city.validate().is_empty(), "{}: {:?}", p.display(), city.validate());
        let out = city.to_bytes().unwrap();
        assert!(out == orig, "{}: written {} bytes, file {}", p.display(), out.len(), orig.len());
    }
}

#[test]
fn views_match_the_map_model() {
    let Some(g) = game_dir() else { return };
    let Ok(city) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    // every tile's own position bytes are its position except bug GX5 tiles; count the agreeing ones
    let (w, h) = city.size_tiles();
    let mut same = 0;
    for y in 0..h {
        for x in 0..w {
            let t = city.tile(x, y).unwrap();
            if t.own_pos == (x as u16, y as u16) {
                same += 1;
            }
            if let Some((ax, ay)) = t.anchor {
                assert_eq!((ax / 5, ay / 5), (x / 5, y / 5), "anchor outside the block at ({x}, {y})");
                assert!(matches!(city.tile(ax, ay).unwrap().kind, 3 | 9));
            }
        }
    }
    assert!(same > w * h * 99 / 100, "{same} of {}", w * h);
    assert!(city.tile(200, 0).is_none());
    // bridges (docs/systems/map.md): avenue bridge blocks of type 0x25
    assert_eq!(city.block(4, 18).unwrap().block_type, 0x25);
    assert_eq!(city.river().len(), 40);
    assert!(city.hqs().iter().any(|h| h.is_some()));
    assert_eq!(city.street_name(Axis::Vertical, 41), None);
}

#[test]
fn street_rename_round_trips() {
    let Some(g) = game_dir() else { return };
    for name in ["Saved Games/Week 25.011", "Scenarios/Scene1.dat"] {
        let Ok(orig) = std::fs::read(g.join(name)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let mut city = City::from_bytes(&orig).unwrap();
        let before = city.street_name(Axis::Horizontal, 3).unwrap();
        assert!(city.set_street_name(Axis::Horizontal, 3, "lower st").is_err());
        assert!(city.set_street_name(Axis::Horizontal, 99, "EDITOR ST").is_err());
        assert!(!city.is_dirty());
        city.set_street_name(Axis::Horizontal, 3, "EDITOR ST").unwrap();
        assert!(city.is_dirty());
        assert!(city.validate().is_empty());
        let out = city.to_bytes().unwrap();
        let back = City::from_bytes(&out).unwrap();
        assert_eq!(back.street_name(Axis::Horizontal, 3).unwrap(), "EDITOR ST");
        assert_ne!(before, "EDITOR ST");
        // only chunk 13 changed
        let (a, b) = (city_chunks(&orig), city_chunks(&out));
        for (ca, cb) in a.iter().zip(&b) {
            assert_eq!(ca.id, cb.id);
            assert_eq!(ca.data == cb.data, ca.id != 13, "{name}: chunk {}", ca.id);
        }
        // and writing the edited city again is stable
        assert!(back.to_bytes().unwrap() == out);
    }
}

#[test]
fn building_look_swap_round_trips() {
    let Some(g) = game_dir() else { return };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut city = City::from_bytes(&orig).unwrap();
    assert!(city.swap_building_looks((0, 0), (1, 0)).is_err(), "needs locations.dat");
    city.set_locations(&g).unwrap();
    // find two one-tile buildings of one kind whose swap is accepted
    let (w, h) = city.size_tiles();
    let cands: Vec<(u32, u32)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| city.tile(x, y).is_some_and(|t| t.kind == 3 && t.anchor.is_none()))
        .collect();
    let mut done = None;
    'outer: for (i, &a) in cands.iter().enumerate() {
        for &b in &cands[i + 1..] {
            if city.tile(a.0, a.1).unwrap().look != city.tile(b.0, b.1).unwrap().look && city.swap_building_looks(a, b).is_ok() {
                done = Some((a, b));
                break 'outer;
            }
        }
    }
    let (a, b) = done.expect("no swappable pair");
    assert!(city.is_dirty());
    let src = City::from_bytes(&orig).unwrap();
    assert_eq!(city.tile(a.0, a.1).unwrap().look, src.tile(b.0, b.1).unwrap().look);
    assert_eq!(city.tile(b.0, b.1).unwrap().look, src.tile(a.0, a.1).unwrap().look);
    assert!(city.validate().is_empty());
    let out = city.to_bytes().unwrap();
    let back = City::from_bytes(&out).unwrap();
    assert_eq!(back.tile(a.0, a.1), city.tile(a.0, a.1));
    let (ca, cb) = (city_chunks(&orig), city_chunks(&out));
    for (x, y) in ca.iter().zip(&cb) {
        assert_eq!(x.data == y.data, x.id != 2, "chunk {}", x.id);
    }
    // swapping back gives the original file
    city.swap_building_looks(a, b).unwrap();
    assert!(city.to_bytes().unwrap() == orig);
    // a linked part or a street tile is refused
    let street = (0..w).map(|x| (x, 0)).find(|&(x, y)| city.tile(x, y).unwrap().kind == 0).unwrap();
    assert!(city.swap_building_looks(a, street).is_err());
}

fn city_chunks(file: &[u8]) -> Vec<formats::chunks::Chunk> {
    formats::chunks::load_packed(file).unwrap()
}
