// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 68 c: Split / Merge of lot groups beside the tram avenues (docs/map_editor.md §15) and the whole-map junction
//! check of `validate()`. Reads the shipped files from `re/original` at test time (skips when missing).

use std::path::{Path, PathBuf};

use editor_core::City;
use formats::save::city::TileBody;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn changed(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (ca, cb) = (formats::chunks::load_packed(a).unwrap(), formats::chunks::load_packed(b).unwrap());
    ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect()
}

fn kind(c: &City, x: u32, y: u32) -> u8 {
    match &c.raw().game.city.blocks[((y / 5) * 40 + x / 5) as usize].tiles[((y % 5) * 5 + x % 5) as usize].body {
        TileBody::Kind0 { b_29, .. } | TileBody::Kind0B { b_29, .. } => *b_29,
        _ => 0xFF,
    }
}

/// Every shipped city's junction tiles are exactly the whole-map scan of 0x5382B0 (2 x 2 at block corners, strips
/// across the tram avenues, 5 x 5 in the crossings) and every junction index has its table entry.
#[test]
fn every_shipped_file_passes_the_whole_map_junction_check() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let mut n = 0;
    for d in ["Saved Games", "Scenarios", "Tutorials"] {
        for e in std::fs::read_dir(g.join(d)).unwrap() {
            let p = e.unwrap().path();
            if !p.is_file() || p.extension().is_some_and(|x| x == "xtx" || x == "txt") {
                continue;
            }
            let Ok(c) = City::load(&p) else { continue };
            let v = c.validate();
            assert!(v.is_empty(), "{}: {:?}", p.display(), &v[..v.len().min(3)]);
            n += 1;
        }
    }
    assert!(n >= 15, "{n} files");
}

/// `Week 25.011`'s 4 x 2 lot at blocks (14..17, 1..2) lies east of the tram avenue column 13: split it, merge it back.
#[test]
fn split_and_merge_beside_an_avenue_column() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let shipped = City::from_bytes(&orig).unwrap();
    let mut c = shipped.clone();
    let plan = c.split_lot((72, 7), (147, 157)).unwrap();
    assert_eq!(plan.blocks.len(), 8);
    // the two blocks facing the avenue copy a park with the re-kinded west column, the others the given park
    for (b, t) in plan.blocks.iter().zip(&plan.templates) {
        if b.0 == 14 {
            assert_ne!(*t, (29, 31), "{b:?}");
        } else {
            assert_eq!(*t, (29, 31), "{b:?}");
        }
    }
    // avenue blocks (13, 1) and (13, 2) get the edge kinds the generator gives beside a park ring
    let av: Vec<(u32, u32)> = plan.avenue.iter().map(|a| a.0).collect();
    assert_eq!(av, vec![(13, 1), (13, 2)]);
    for y in [5, 10] {
        assert_eq!((kind(&c, 69, y), kind(&c, 70, y)), (0xD, 0xB));
        for d in 1..4 {
            assert_eq!((kind(&c, 69, y + d), kind(&c, 70, y + d)), (9, 0x14));
        }
        assert_eq!((kind(&c, 69, y + 4), kind(&c, 70, y + 4)), (0xE, 0xA));
    }
    // people / vehicles are refused on the changed avenue edge tiles: (69, 9) and (69, 10) are among them
    assert!(plan.changed.contains(&(69, 9)) && plan.changed.contains(&(69, 10)));
    assert!(!plan.changed.contains(&(67, 7)), "the tram lane keeps its layout");
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    let bytes = c.to_bytes().unwrap();
    let mut ch = changed(&orig, &bytes);
    ch.sort();
    assert_eq!(ch, vec![2, 12]);
    let back = City::from_bytes(&bytes).unwrap();
    assert_eq!(back.to_bytes().unwrap(), bytes);
    // merged back with the shipped file's own lot (same blocks, same neighbours): the shipped bytes
    let m = c.merge_lot((70, 5), (89, 14), Some(&shipped), (72, 7)).unwrap();
    assert_eq!(m.removed_slots, plan.new_slots);
    assert_eq!(c.to_bytes().unwrap(), orig);
}

/// Merge parks beside the avenue with a plain lot (the 4 x 2 lot at (28..31, 29..30) of the shipped file): the facing
/// lot tiles are re-kinded as 0x5382B0 does, the avenue blocks take the avenue blocks of the template file with those
/// edge kinds, and Split takes the new group again. With Tutorial1's lot the city has no avenue block with the edge
/// kinds needed (the edited city's are the split's): refused.
#[test]
fn merge_beside_an_avenue_with_a_plain_template() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let Ok(t1) = City::load(&g.join("Tutorials/Tutorial1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let shipped = City::from_bytes(&orig).unwrap();
    let mut c = City::from_bytes(&orig).unwrap();
    c.split_lot((72, 7), (147, 157)).unwrap();
    let e = c.check_merge_lot((70, 5), (89, 14), Some(&t1), (117, 7)).unwrap_err().to_string();
    assert!(e.contains("no avenue block"), "{e}");
    let m = c.merge_lot((70, 5), (89, 14), Some(&shipped), (147, 147)).unwrap();
    assert_eq!(m.avenue.iter().map(|a| a.0).collect::<Vec<_>>(), vec![(13, 1), (13, 2)]);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    // the lot's west column faces the avenue: kinds 0 / 1 of the plain lot become 0x14 (corners 0xB / 0xA), the
    // avenue's east column the matching 9 / 0xD / 0xE
    for y in 5..15 {
        let (a, l) = (kind(&c, 69, y), kind(&c, 70, y));
        match l {
            0x14 => assert_eq!(a, 9, "y {y}"),
            0xB => assert_eq!(a, 0xD, "y {y}"),
            0xA => assert_eq!(a, 0xE, "y {y}"),
            k => panic!("y {y}: lot edge kind {k:#x} not re-kinded"),
        }
    }
    assert_eq!(c.lot_group((14, 1)).unwrap().len(), 8);
    let bytes = c.to_bytes().unwrap();
    assert_eq!(City::from_bytes(&bytes).unwrap().to_bytes().unwrap(), bytes);
    // and split again
    c.split_lot((72, 7), (147, 157)).unwrap();
    assert!(c.validate().is_empty());
}

#[test]
fn avenue_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let shipped = City::from_bytes(&orig).unwrap();
    let mut c = shipped.clone();
    c.split_lot((72, 7), (147, 157)).unwrap();
    let before = c.to_bytes().unwrap();
    // a template lot beside an avenue is taken only for its own blocks: (14..17, 1..2) of the shipped file for the
    // parks (28..31, 29..30) is refused
    let mut d = City::from_bytes(&orig).unwrap();
    d.split_lot((147, 147), (147, 157)).unwrap();
    let e = d.check_merge_lot((140, 145), (159, 154), Some(&shipped), (72, 7)).unwrap_err().to_string();
    assert!(e.contains("faces a tram avenue"), "{e}");
    assert_eq!(c.to_bytes().unwrap(), before);
}

/// Run 70 b: a lot group beside an avenue block that a crossing re-kinds too. Scene5's 1 x 2 group (30, 22..23) lies
/// east of the avenue column 29; the avenue block (29, 23) is north of the crossing (29, 24), whose row pass (after
/// every column pass) re-kinds the corner (149, 119) by its kind after the column pass, and its own corner (149, 120)
/// with it. Before run 70 b the pairs (avenue, edited block) alone left that corner 0xE and Split was refused (no
/// avenue block with those kinds); now the corner is 9 as in every park of the shipped files beside such a corner.
#[test]
fn split_beside_an_avenue_corner_a_crossing_re_kinds() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let file = g.join("Scenarios/Scene5.dat");
    let Ok(orig) = std::fs::read(&file) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut c = City::from_bytes(&orig).unwrap();
    assert_eq!(c.lot_group_split((30, 22)).unwrap(), vec![(30, 22), (30, 23)]);
    let (k0, k1) = (kind(&c, 149, 119), kind(&c, 149, 120));
    let p = c.split_lot((152, 112), (2, 52)).unwrap();
    assert_eq!(p.avenue.iter().map(|a| a.0).collect::<Vec<_>>(), vec![(29, 22), (29, 23)]);
    // the column pass makes the avenue's east column 0xD 9 9 9 0xE beside the park ring, the crossing's row pass
    // then makes the corner 9 and the crossing's (4, 0) 0xE
    assert_eq!((110..115).map(|y| kind(&c, 149, y)).collect::<Vec<_>>(), vec![0xD, 9, 9, 9, 0xE]);
    assert_eq!((115..120).map(|y| kind(&c, 149, y)).collect::<Vec<_>>(), vec![0xD, 9, 9, 9, 9]);
    assert_eq!((kind(&c, 149, 119), kind(&c, 149, 120)), (9, 0xE));
    // the shipped lot block (30, 23) re-kinded that corner to 9 already (its lot edge is kind 1 there)
    assert_eq!((k0, k1), (9, 0xE));
    let bytes = c.to_bytes().unwrap();
    let back = City::from_bytes(&bytes).unwrap();
    let issues = back.validate();
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(changed(&orig, &bytes), vec![12, 2], "only the map and the junction chunk change");
}
