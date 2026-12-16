// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 65 c: the map side of the New HQ edit (`City::new_hq_site`, docs/map_editor.md §8) on the shipped state files
//! (read from `re/original` at test time, never copied): the sites the original's start HQs use (a kind-3 / 9 anchor
//! whose block centre is a plain kind-1 tile, the building next to the centre) and the refusals.

use std::path::{Path, PathBuf};

use editor_core::{City, NewHqSite};

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn all(c: &City) -> Vec<(u32, u32)> {
    let (w, h) = c.size_tiles();
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect()
}

#[test]
fn new_hq_sites_on_shipped_files() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    // the tattoo parlour (112, 16): its block centre (112, 17) is kind 1, the parlour is right above it
    assert_eq!(c.new_hq_site(0, (112, 16)).unwrap(), NewHqSite { building: (112, 16), front: (112, 16), centre: (112, 17) });
    // every site of every file: an anchor of kind 3 / 9 next to its kind-1 block centre; a linked part gives its anchor
    for f in ["Scenarios/Scene1.dat", "Tutorials/Tutorial1.dat", "Saved Games/Week 25.011"] {
        let Ok(c) = City::load(&g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let mut n = 0;
        for at in all(&c) {
            let Ok(s) = c.new_hq_site(0, at) else { continue };
            let t = c.tile(at.0, at.1).unwrap();
            assert_eq!(t.anchor.unwrap_or(at), s.building, "{f} {at:?}");
            assert!(matches!(c.tile(s.building.0, s.building.1).unwrap().kind, 3 | 9));
            assert_eq!(c.tile(s.centre.0, s.centre.1).unwrap().kind, 1);
            assert_eq!((s.centre.0 % 5, s.centre.1 % 5), (2, 2));
            assert_eq!(s.front.0.abs_diff(s.centre.0) + s.front.1.abs_diff(s.centre.1), 1);
            n += 1;
        }
        assert!(n > 100, "{f}: {n} site tiles");
    }
}

#[test]
fn new_hq_site_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let no = |gi: usize, at: (u32, u32), why: &str| {
        let e = c.new_hq_site(gi, at).unwrap_err().to_string();
        assert!(e.contains(why), "{at:?}: {e}");
    };
    no(4, (112, 16), "no gang 4");
    no(0, (500, 16), "off the map");
    no(0, (110, 90), "not a business or house"); // a street
    no(0, (112, 91), "not a plain kind-1 tile"); // gang 0's HQ building: its centre is the HQ business
    no(0, (112, 92), "not a business or house"); // the HQ business itself (kind 2)
    // a kind-3 anchor in a block with a kind-1 centre that it does not touch
    let far = all(&c).into_iter().find(|&at| c.new_hq_site(0, at).is_err_and(|e| e.to_string().contains("does not touch")));
    assert!(far.is_some(), "no building away from its kind-1 centre in Scene1");
}
