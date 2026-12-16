// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 66 a: the map side of the owner change (`City::owner_site`, `gang_ids`, `gang_of_ref`, the owner checks of
//! `validate`) on the shipped state files (read from `re/original` at test time, never copied).

use std::path::{Path, PathBuf};

use editor_core::City;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

#[test]
fn gang_refs_and_sites() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for f in ["Scenarios/Scene1.dat", "Tutorials/Tutorial1.dat", "Saved Games/Week 25.011"] {
        let Ok(c) = City::load(&g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        // each live gang owns its HQ business: the owner reference names its gang object
        for (gi, hq) in c.hqs().iter().enumerate() {
            let Some((x, y)) = *hq else { continue };
            let owner = c.tile_refs((x as u32, y as u32)).1;
            if owner.is_some() {
                assert_eq!(c.gang_of_ref(owner), Some(gi), "{f} gang {gi}");
            }
            // the HQ tile and the buildings next to it that it names as its office are refused
            assert!(c.owner_site((x as u32, y as u32)).is_err(), "{f}: HQ {x},{y}");
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let n = ((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                if c.office_of(n) == Some((x as u32, y as u32)) {
                    assert!(c.owner_site(n).is_err(), "{f}: office {n:?}");
                }
            }
        }
        // a linked part gives its anchor's site
        let (w, h) = c.size_tiles();
        let part = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).find(|&(x, y)| c.tile(x, y).unwrap().anchor.is_some() && c.owner_site((x, y)).is_ok());
        if let Some(p) = part {
            assert_eq!(c.owner_site(p).unwrap().at, c.tile(p.0, p.1).unwrap().anchor.unwrap());
        }
    }
}

#[test]
fn site_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    for (at, why) in [((110, 90), "no building"), ((112, 92), "HQ business"), ((112, 91), "office"), ((500, 1), "off the map")] {
        let e = c.owner_site(at).unwrap_err().to_string();
        assert!(e.contains(why), "{at:?}: {e}");
    }
    let s = c.owner_site((107, 101)).unwrap();
    assert_eq!((s.kind, s.owner_gang), (3, Some(0)));
}

/// `validate` finds a gang list entry that is no building of the list's kind and a gang-owned tile without the
/// gang's bit (files made by changing the parsed save directly, as no edit would).
#[test]
fn validate_owner_checks() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(bytes) = std::fs::read(g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut s = formats::save::parse(&bytes).unwrap();
    s.refs.gangs[1].0.tiles_1dc.push([110, 90]); // a street
    let chunks = formats::save::write_chunks::chunks(&s);
    let c = City::from_bytes(&formats::save::write::write_packed(&chunks).unwrap()).unwrap();
    let v = c.validate();
    assert!(v.iter().any(|i| i.what.contains("list +0x1DC holds (110, 90)")), "{v:?}");
    let mut s = formats::save::parse(&bytes).unwrap();
    let (bi, k) = ((101 / 5) * 40 + 107 / 5, (101 % 5) * 5 + 107 % 5);
    if let formats::save::city::TileBody::Kind3 { building, .. } = &mut s.game.city.blocks[bi].tiles[k].body {
        building.bits_28 &= !1;
    }
    let chunks = formats::save::write_chunks::chunks(&s);
    let c = City::from_bytes(&formats::save::write::write_packed(&chunks).unwrap()).unwrap();
    let v = c.validate();
    assert!(v.iter().any(|i| i.what.contains("(107, 101) is owned by gang 0 but lacks its gang bit")), "{v:?}");
}
