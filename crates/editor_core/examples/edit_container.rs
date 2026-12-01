// SPDX-License-Identifier: GPL-3.0-or-later
//! Writes the unpacked chunk container of a state file, with an optional street rename and look swap, for the
//! emulator check of the original loader (`EmuLoad.java` takes an unpacked container):
//!   cargo run -p editor_core --example edit_container -- <game dir> <state file> <out.bin> [edit|lot|build|multi]
//! `edit` = rename horizontal street 3 to "EDITOR ST" and swap the looks of the first accepted pair of one-tile
//! buildings (as the round-trip test). Phase 2 (run 59 d): `lot` = the first accepted unowned one-tile building
//! becomes a lot; `build` = the first accepted ring lot gets an unowned one-tile building (first accepted template);
//! `multi` = the looks of the first accepted pair of multi-tile buildings are swapped. Also writes
//! `<out.bin>.packed` (the file as the game would read it).

use editor_core::{Axis, City};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (game, file, out) = (Path::new(&a[1]), Path::new(&a[2]), &a[3]);
    let mut city = City::load(file).unwrap();
    if a.get(4).is_some_and(|s| s == "edit") {
        city.set_locations(game).unwrap();
        city.set_street_name(Axis::Horizontal, 3, "EDITOR ST").unwrap();
        let (w, h) = city.size_tiles();
        let c: Vec<(u32, u32)> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| city.tile(x, y).is_some_and(|t| t.kind == 3 && t.anchor.is_none()))
            .collect();
        'o: for (i, &p) in c.iter().enumerate() {
            for &q in &c[i + 1..] {
                if city.tile(p.0, p.1).unwrap().look != city.tile(q.0, q.1).unwrap().look && city.swap_building_looks(p, q).is_ok() {
                    println!("swapped looks of {p:?} and {q:?}");
                    break 'o;
                }
            }
        }
        assert!(city.validate().is_empty());
    }
    let mode = a.get(4).map(String::as_str).unwrap_or("");
    if matches!(mode, "lot" | "build" | "multi") {
        city.set_locations(game).unwrap();
        let (w, h) = city.size_tiles();
        let all: Vec<(u32, u32)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect();
        match mode {
            "lot" => {
                let p = all.iter().copied().find(|&p| city.clone().clear_to_lot(p).is_ok()).expect("no unowned building");
                city.clear_to_lot(p).unwrap();
                println!("cleared {p:?} to a lot");
            }
            "build" => {
                let (lot, t) = all
                    .iter()
                    .filter(|&&(x, y)| city.tile(x, y).unwrap().kind == 1 && (x % 5, y % 5) != (2, 2))
                    .find_map(|&l| {
                        all.iter()
                            .copied()
                            .filter(|&(x, y)| city.tile(x, y).unwrap().kind == 3)
                            .find(|&t| city.clone().build_on_lot(l, t).is_ok())
                            .map(|t| (l, t))
                    })
                    .expect("no lot to build on");
                city.build_on_lot(lot, t).unwrap();
                println!("built on {lot:?} from template {t:?}");
            }
            _ => {
                let anchors: Vec<(u32, u32)> = all
                    .iter()
                    .copied()
                    .filter(|&p| city.tile(p.0, p.1).unwrap().anchor.is_none() && city.building_group(p).is_ok_and(|g| g.len() > 1))
                    .collect();
                let looks = |c: &City, p: (u32, u32)| -> Vec<u16> {
                    c.building_group(p).unwrap().iter().map(|&(x, y)| c.tile(x, y).unwrap().look).collect()
                };
                'o: for (i, &p) in anchors.iter().enumerate() {
                    for &q in &anchors[i + 1..] {
                        if looks(&city, p) != looks(&city, q) && city.swap_multi_looks(p, q).is_ok() {
                            println!("swapped looks of the buildings at {p:?} and {q:?}");
                            break 'o;
                        }
                    }
                }
                assert!(city.is_dirty());
            }
        }
        assert!(city.validate().is_empty());
    }
    let packed = city.to_bytes().unwrap();
    let chunks = formats::chunks::load_packed(&packed).unwrap();
    std::fs::write(out, formats::save::write::container(&chunks)).unwrap();
    std::fs::write(format!("{out}.packed"), packed).unwrap();
    println!("wrote {out}");
}
