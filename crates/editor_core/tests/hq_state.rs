// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 65 b: Move HQ targets and the building state edits (open / close, for sale) on the shipped state files (read
//! from `re/original` at test time, never copied). Each edit survives a write / load cycle, changes only chunk 2,
//! validates clean, the reverse edit gives the original file back, and the refusals leave the city unchanged.

use std::path::{Path, PathBuf};

use editor_core::City;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn changed(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (ca, cb) = (formats::chunks::load_packed(a).unwrap(), formats::chunks::load_packed(b).unwrap());
    let mut v: Vec<u8> = ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect();
    v.sort();
    v
}

/// The first anchor tile of a building owned by a gang, open, state 0, not an HQ / hideaway.
fn owned_open(c: &City) -> (u32, u32) {
    let (w, h) = c.size_tiles();
    for y in 0..h {
        for x in 0..w {
            if let Some(s) = c.building_state((x, y)) {
                let p = Some((x as i16, y as i16));
                if s.at == (x, y) && s.owner.is_some() && s.open && !s.closed && !s.for_sale && !s.shut_down && s.state == 0 && !c.hqs().contains(&p) && !c.hideaways().contains(&p) {
                    return (x, y);
                }
            }
        }
    }
    panic!("no owned open building")
}

#[test]
fn hq_targets_as_move_hq() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(w) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    // gang 0 owns three more HQ-type (illegal type 10) buildings; the others none
    assert_eq!(w.hq_targets(0), vec![(7, 57), (42, 12), (72, 57)]);
    for gi in 1..4 {
        assert!(w.hq_targets(gi).is_empty());
    }
    assert!(w.check_hq_move(0, (42, 12)).is_ok());
    let hq = w.hqs()[0].unwrap();
    assert!(w.check_hq_move(0, (hq.0 as u32, hq.1 as u32)).is_err(), "the present HQ");
    assert!(w.check_hq_move(1, (7, 57)).is_err(), "another gang's building");
    assert!(w.check_hq_move(4, (7, 57)).is_err(), "no gang 4");
    assert!(w.check_hq_move(0, (900, 9)).is_err(), "off the map");
    assert!(w.check_hq_move(0, (16, 6)).is_err(), "a legal business");
    // scenarios: each gang owns only its HQ building
    let Ok(s) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    for gi in 0..4 {
        assert!(s.hq_targets(gi).is_empty());
    }
}

#[test]
fn open_close_sale_round_trip() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for file in ["Saved Games/Week 25.011", "Scenarios/Scene1.dat"] {
        let path = g.join(file);
        let Ok(orig) = std::fs::read(&path) else { eprintln!("skipped: private game data is not in this install"); return; };
        let mut c = City::from_bytes(&orig).unwrap();
        let at = owned_open(&c);
        c.set_building_open(at, false).unwrap();
        c.set_for_sale(at, true).unwrap();
        assert!(c.is_dirty());
        let edited = c.to_bytes().unwrap();
        assert_eq!(changed(&orig, &edited), vec![2], "{file}");
        // reload: the state is in the file, the city validates
        let mut r = City::from_bytes(&edited).unwrap();
        let s = r.building_state(at).unwrap();
        assert!(s.closed && !s.open && s.for_sale, "{file}: {s:?}");
        assert!(r.validate().is_empty(), "{file}: {:?}", r.validate());
        // and back: the original file byte for byte
        r.set_for_sale(at, false).unwrap();
        r.set_building_open(at, true).unwrap();
        assert_eq!(r.to_bytes().unwrap(), orig, "{file}");
    }
}

#[test]
fn building_state_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut c = City::from_bytes(&orig).unwrap();
    let (w, h) = c.size_tiles();
    let all: Vec<(u32, u32)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect();
    // a street, an unowned business, an HQ for sale, off the map
    let street = *all.iter().find(|p| c.tile(p.0, p.1).unwrap().kind == 0).unwrap();
    let unowned = *all.iter().find(|&&p| c.building_state(p).is_some_and(|s| s.owner.is_none())).unwrap();
    let hq = c.hqs()[0].map(|(x, y)| (x as u32, y as u32)).unwrap();
    assert!(c.set_building_open(street, false).is_err());
    assert!(c.set_building_open(unowned, false).is_err());
    assert!(c.set_for_sale(unowned, true).is_err());
    assert!(c.set_for_sale(hq, true).is_err());
    assert!(c.set_for_sale((999, 0), true).is_err());
    // a building being built / raided (state != 0)
    if let Some(&busy) = all.iter().find(|&&p| c.building_state(p).is_some_and(|s| s.owner.is_some() && s.state != 0)) {
        assert!(c.set_building_open(busy, true).is_err());
    }
    assert!(!c.is_dirty());
    assert_eq!(c.to_bytes().unwrap(), orig);
}
