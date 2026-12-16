// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 67 a: the map side of **Remove building** (`City::remove_site`, `front_of`, `block_buildings`) on the shipped
//! state files (read from `re/original` at test time, never copied). The removal itself runs on the game's World
//! (`crates/editor/tests/remove.rs`).

use std::path::{Path, PathBuf};

use editor_core::City;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn all_tiles(c: &City) -> Vec<(u32, u32)> {
    let (w, h) = c.size_tiles();
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect()
}

#[test]
fn remove_sites() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for f in ["Scenarios/Scene1.dat", "Tutorials/Tutorial1.dat", "Saved Games/Week 25.011"] {
        let Ok(c) = City::load(&g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let mut sites = 0;
        for at in all_tiles(&c) {
            let t = c.tile(at.0, at.1).unwrap();
            match c.remove_site(at) {
                Ok(s) => {
                    sites += 1;
                    assert!(matches!(s.kind, 2 | 3 | 9), "{f} {at:?}");
                    assert_eq!(s.at, t.anchor.unwrap_or(at), "{f} {at:?}: a part gives its anchor");
                    assert_eq!(s.tiles[0], s.at);
                    assert!(s.tiles.contains(&at), "{f} {at:?}");
                    assert!(!(s.controller.is_none() && s.owner.is_some()), "{f} {at:?}: owned, run by nobody (GX12)");
                    assert!(c.front_of(s.at).is_none());
                }
                Err(_) => assert!(!matches!(t.kind, 3 | 9) || t.anchor.is_none() || c.remove_site(t.anchor.unwrap()).is_err(), "{f} {at:?}"),
            }
            // kinds the original's 0x557AF0 never takes, and 6 / 7, are refused
            if !matches!(t.kind, 2 | 3 | 9) {
                assert!(c.remove_site(at).is_err(), "{f} {at:?} kind {}", t.kind);
            }
        }
        assert!(sites > 1000, "{f}: {sites}");
        // HQs, hideaways and HQ businesses stay
        for p in c.hqs().into_iter().chain(c.hideaways()).flatten() {
            // (a scenario's hideaway can be a street tile)
            assert!(c.remove_site((p.0 as u32, p.1 as u32)).is_err(), "{f} {p:?}");
        }
        // the front of a block centre's illegal business is refused
        let front = all_tiles(&c).into_iter().find(|&p| c.front_of(p).is_some());
        if let Some(p) = front {
            assert!(c.remove_site(p).unwrap_err().to_string().contains("front"), "{f} {p:?}");
        }
        // civic positions
        for r in &c.raw().game.city.recs_23f0 {
            assert!(c.remove_site((u32::from(r.a), u32::from(r.b))).is_err(), "{f} civic {},{}", r.a, r.b);
        }
    }
}

#[test]
fn remove_site_examples() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    // (176, 6): a 3 x 3 business run by a lieutenant (9 tiles); a part gives the same site
    let s = c.remove_site((176, 6)).unwrap();
    assert_eq!((s.kind, s.tiles.len()), (3, 9));
    assert_eq!(c.remove_site((177, 7)).unwrap(), s);
    // (102, 62): an illegal business (kind 2) of nobody
    let s = c.remove_site((102, 62)).unwrap();
    assert_eq!((s.kind, s.tiles.len(), s.controller, s.owner), (2, 1, None, None));
    // a lot, a street, a park tile
    let park = all_tiles(&c).into_iter().find(|&p| c.tile(p.0, p.1).unwrap().kind == 10).unwrap();
    for (p, why) in [((32, 12), "lot"), ((30, 10), "no building"), (park, "kind-10")] {
        let e = c.remove_site(p).unwrap_err().to_string();
        assert!(e.contains(why), "{p:?}: {e}");
    }
    // for sale: refused until taken off sale
    let mut c2 = City::load(&g.join("Saved Games/Week 25.011")).unwrap();
    let owned = all_tiles(&c2).into_iter().find(|&p| c2.set_for_sale(p, true).is_ok()).unwrap();
    assert!(c2.remove_site(owned).unwrap_err().to_string().contains("for sale"), "{owned:?}");
    // block (7, 2): eight one-tile businesses, all removable
    let (v, why) = c.block_buildings((37, 12));
    assert_eq!((v.len(), why), (8, None));
    // block of gang 0's HQ: refused with the reason
    let hq = c.hqs()[0].unwrap();
    let (_, why) = c.block_buildings((hq.0 as u32, hq.1 as u32));
    assert!(why.is_some());
}

/// Run 67 e: kinds 6 / 7 with the anchor the app's door search gives, and the front of a block's illegal business in
/// Clear block.
#[test]
fn kind67_sites_and_fronts() {
    use editor_core::SiteContext;
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let a = |p| SiteContext { anchor67: Some(p), centre_goes: false };
    // without an anchor kinds 6 / 7 stay refused
    assert!(c.remove_site((177, 57)).unwrap_err().to_string().contains("door search"));
    // a store: every kind-6 tile of the block, the anchor first
    let s = c.remove_site_with((177, 57), a((176, 56))).unwrap();
    assert_eq!((s.at, s.kind, s.tiles.len(), s.tiles[0]), ((176, 56), 6, 9, (176, 56)));
    // a charity: the anchor only
    let s = c.remove_site_with((137, 97), a((136, 96))).unwrap();
    assert_eq!((s.kind, s.tiles), (7, vec![(136, 96)]));
    // no door tile: the search gives (bx + 5, by + 5), outside the block
    assert!(c.remove_site_with((6, 32), a((10, 35))).unwrap_err().to_string().contains("without a door tile"));
    // the front of block (5, 1)'s illegal business: refused alone, taken when the business goes first
    assert!(c.remove_site((27, 6)).unwrap_err().to_string().contains("front"));
    assert!(c.remove_site_with((27, 6), SiteContext { anchor67: None, centre_goes: true }).is_ok());
    let (v, why) = c.block_buildings_with((27, 7), &|_| None);
    assert_eq!((v.len(), why), (9, None));
    // a gang HQ business's block keeps the refusal
    assert!(c.block_buildings_with((42, 12), &|_| None).1.is_some());
}
