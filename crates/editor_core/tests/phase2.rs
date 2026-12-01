// SPDX-License-Identifier: GPL-3.0-or-later
//! Phase 2 edits (run 59 d) on the shipped state files (read from `re/original` at test time, never copied): lot <->
//! one-tile building, look swap of whole multi-tile buildings. Each edit survives a write / load cycle, touches only
//! the chunks it means to, validates clean, and the reverse edit gives the original file back where it can.

use std::path::{Path, PathBuf};

use editor_core::City;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn chunks(file: &[u8]) -> Vec<formats::chunks::Chunk> {
    formats::chunks::load_packed(file).unwrap()
}

/// Ids of the chunks that differ between two files.
fn changed(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (ca, cb) = (chunks(a), chunks(b));
    assert_eq!(ca.len(), cb.len());
    let mut v: Vec<u8> = ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect();
    v.sort();
    v
}

fn all_tiles(city: &City) -> Vec<(u32, u32)> {
    let (w, h) = city.size_tiles();
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect()
}

/// The first one-tile building `clear_to_lot` accepts (unowned, empty).
fn clear_first(city: &mut City) -> (u32, u32) {
    for p in all_tiles(city) {
        if city.tile(p.0, p.1).unwrap().kind == 3 && city.clone().clear_to_lot(p).is_ok() {
            city.clear_to_lot(p).unwrap();
            return p;
        }
    }
    panic!("no unowned empty one-tile building");
}

#[test]
fn building_to_lot_and_back() {
    let Some(g) = game_dir() else { return };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let src = City::from_bytes(&orig).unwrap();
    let mut city = src.clone();
    city.set_locations(&g).unwrap();
    // owned buildings are refused, as are streets
    let owned = all_tiles(&city)
        .into_iter()
        .find(|&(x, y)| city.tile(x, y).unwrap().kind == 3 && city.tile(x, y).unwrap().anchor.is_none())
        .unwrap();
    let street = all_tiles(&city).into_iter().find(|&(x, y)| city.tile(x, y).unwrap().kind == 0).unwrap();
    assert!(city.clear_to_lot(street).is_err());
    let p = clear_first(&mut city);
    assert_ne!(p, owned, "the first kind-3 tile of the map is owned");
    let t = city.tile(p.0, p.1).unwrap();
    assert_eq!(t.kind, 1);
    assert_eq!(t.look, src.tile(p.0, p.1).unwrap().look, "the lot keeps the look record (0x550A70)");
    assert!(city.validate().is_empty(), "{:?}", city.validate());
    let out = city.to_bytes().unwrap();
    // chunk 1 (record supply), chunk 2 (the tile) only; chunk 12 keeps the tile's entry (both are building tiles)
    assert_eq!(changed(&orig, &out), vec![1, 2]);
    let back = City::from_bytes(&out).unwrap();
    assert_eq!(back.tile(p.0, p.1), city.tile(p.0, p.1));
    assert!(back.to_bytes().unwrap() == out);

    // build it again from the same look: the tile is a kind-3 business again, unowned, with the template's look
    let mut city2 = back.clone();
    city2.set_locations(&g).unwrap();
    // the template must be a one-tile business with a door onto the lot's street
    let tmpl = all_tiles(&city2)
        .into_iter()
        .find(|&(x, y)| {
            let t = city2.tile(x, y).unwrap();
            t.kind == 3 && t.look == src.tile(p.0, p.1).unwrap().look && t.anchor.is_none()
        })
        .expect("another building with the same look");
    city2.build_on_lot(p, tmpl).unwrap();
    let t = city2.tile(p.0, p.1).unwrap();
    assert_eq!((t.kind, t.look), (3, src.tile(p.0, p.1).unwrap().look));
    assert!(city2.validate().is_empty());
    let out2 = city2.to_bytes().unwrap();
    let back2 = City::from_bytes(&out2).unwrap();
    assert_eq!(back2.tile(p.0, p.1), city2.tile(p.0, p.1));
    assert!(back2.to_bytes().unwrap() == out2);
    // only the tile's history fields (from the constructor) and nothing else differ from the original
    assert_eq!(changed(&orig, &out2), vec![2]);
    // the record supply is back where it was: chunk 1 equal
    let lot_again = city2.clear_to_lot(p);
    assert!(lot_again.is_ok());
}

#[test]
fn lot_edits_are_refused_where_the_game_would_not_make_them() {
    let Some(g) = game_dir() else { return };
    let Ok(mut city) = City::load(&g.join("Saved Games/Week 25.011")) else {
        eprintln!("skipped: the install has no Saved Games/Week 25.011");
        return;
    };
    let centre = all_tiles(&city).into_iter().find(|&(x, y)| city.tile(x, y).unwrap().kind == 1).unwrap();
    assert_eq!((centre.0 % 5, centre.1 % 5), (2, 2), "Week 25.011 has only centre lots");
    let tmpl = all_tiles(&city).into_iter().find(|&(x, y)| city.tile(x, y).unwrap().kind == 3).unwrap();
    assert!(city.build_on_lot(centre, tmpl).is_err(), "needs locations.dat");
    city.set_locations(&g).unwrap();
    assert!(city.build_on_lot(centre, tmpl).is_err(), "block centre");
    // a template that is not a one-tile business
    let p = clear_first(&mut city);
    let house = all_tiles(&city).into_iter().find(|&(x, y)| city.tile(x, y).unwrap().kind == 9).unwrap();
    assert!(city.build_on_lot(p, house).is_err());
    // every owned business is refused
    for t in all_tiles(&city) {
        let i = city.tile(t.0, t.1).unwrap();
        if i.kind == 9 {
            assert!(city.clone().clear_to_lot(t).is_err());
        }
    }
}

#[test]
fn build_on_a_shipped_ring_lot() {
    let Some(g) = game_dir() else { return };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 26.012")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut city = City::from_bytes(&orig).unwrap();
    city.set_locations(&g).unwrap();
    let lot = all_tiles(&city)
        .into_iter()
        .find(|&(x, y)| city.tile(x, y).unwrap().kind == 1 && (x % 5, y % 5) != (2, 2))
        .expect("Week 26.012 has one ring lot");
    let tmpl = all_tiles(&city)
        .into_iter()
        .find(|&t| city.clone().build_on_lot(lot, t).is_ok())
        .expect("a template with a street door at the lot");
    city.build_on_lot(lot, tmpl).unwrap();
    assert_eq!(city.tile(lot.0, lot.1).unwrap().kind, 3);
    assert!(city.validate().is_empty());
    let out = city.to_bytes().unwrap();
    assert_eq!(changed(&orig, &out), vec![1, 2]);
    let back = City::from_bytes(&out).unwrap();
    assert_eq!(back.tile(lot.0, lot.1), city.tile(lot.0, lot.1));
}

#[test]
fn multi_tile_look_swap_round_trips() {
    let Some(g) = game_dir() else { return };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut city = City::from_bytes(&orig).unwrap();
    city.set_locations(&g).unwrap();
    let anchors: Vec<(u32, u32)> = all_tiles(&city)
        .into_iter()
        .filter(|&(x, y)| {
            let t = city.tile(x, y).unwrap();
            matches!(t.kind, 3 | 9) && t.anchor.is_none() && city.building_group((x, y)).unwrap().len() > 1
        })
        .collect();
    let looks = |c: &City, a: (u32, u32)| -> Vec<u16> {
        c.building_group(a).unwrap().iter().map(|&(x, y)| c.tile(x, y).unwrap().look).collect()
    };
    let mut done = None;
    let mut tried = 0;
    'o: for (i, &a) in anchors.iter().enumerate() {
        for &b in &anchors[i + 1..] {
            if looks(&city, a) != looks(&city, b) {
                tried += 1;
                if city.swap_multi_looks(a, b).is_ok() {
                    done = Some((a, b));
                    break 'o;
                }
            }
        }
    }
    let (a, b) = done.unwrap_or_else(|| panic!("no swappable pair of {} buildings ({tried} tried)", anchors.len()));
    let src = City::from_bytes(&orig).unwrap();
    assert_eq!(looks(&city, a), looks(&src, b));
    assert_eq!(looks(&city, b), looks(&src, a));
    // anchors and parts unchanged
    assert_eq!(city.building_group(a).unwrap(), src.building_group(a).unwrap());
    assert!(city.validate().is_empty());
    let out = city.to_bytes().unwrap();
    assert_eq!(changed(&orig, &out), vec![2]);
    let back = City::from_bytes(&out).unwrap();
    assert_eq!(looks(&back, a), looks(&city, a));
    // a part of each building selects the whole building; swapping back gives the original file
    let part = *city.building_group(a).unwrap().last().unwrap();
    city.swap_multi_looks(part, b).unwrap();
    assert!(city.to_bytes().unwrap() == orig);
    // different footprints are refused
    let other = anchors.iter().copied().find(|&c| city.building_group(c).unwrap().len() != city.building_group(a).unwrap().len());
    if let Some(c) = other {
        assert!(city.swap_multi_looks(a, c).is_err());
    }
}

#[test]
fn hq_is_the_type_10_tile() {
    let Some(g) = game_dir() else { return };
    for name in ["Saved Games/Week 25.011", "Scenarios/Scene1.dat"] {
        let Ok(city) = City::load(&g.join(name)) else { eprintln!("skipped: private game data is not in this install"); return; };
        for (i, hq) in city.hqs().iter().enumerate() {
            let (x, y) = hq.unwrap_or_else(|| panic!("{name}: gang {i} has no HQ"));
            let k = city.raw().game.city.block(x as usize / 5, y as usize / 5).unwrap();
            match &k.tiles[(y as usize % 5) * 5 + x as usize % 5].body {
                formats::save::city::TileBody::Kind2 { k2, .. } => assert_eq!(k2.b_54, 10, "{name}: gang {i}"),
                _ => panic!("{name}: gang {i}'s HQ ({x}, {y}) is not a kind-2 tile"),
            }
        }
    }
    // the scenarios keep the hideaway elsewhere
    let Ok(s) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    assert_ne!(s.hqs(), s.hideaways());
}
