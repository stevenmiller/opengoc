// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 67 j, phase 3: Split a lot group into parks (`City::split_lot`) and the junction checks of `validate()`.
//! Reads the shipped files from `re/original` at test time (skips when missing; nothing of them is committed).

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

/// A park block with the plain pavement ring (a template `split_lot` takes), nearest to block `near`.
fn template(c: &City, near: (u32, u32)) -> (u32, u32) {
    let mut t: Vec<(u32, u32)> = c.park_templates();
    t.sort_by_key(|&(x, y)| (x as i32 - near.0 as i32).pow(2) + (y as i32 - near.1 as i32).pow(2));
    let lot = (near.0 * 5 + 2, near.1 * 5 + 2);
    *t.iter().find(|&&b| c.check_split_lot(lot, (b.0 * 5 + 2, b.1 * 5 + 2)).is_ok()).expect("a template")
}

#[test]
fn shipped_files_pass_the_junction_checks() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for f in [
        "Saved Games/Week 25.011",
        "Saved Games/sds.02",
        "Scenarios/Scene1.dat",
        "Scenarios/Scene5.dat",
        "Tutorials/Tutorial1.dat",
        "Tutorials/Tutorial2.dat",
    ] {
        let Ok(c) = City::load(&g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let v = c.validate();
        assert!(v.is_empty(), "{f}: {:?}", &v[..v.len().min(3)]);
    }
}

#[test]
fn split_lot_group_round_trip() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // Week 25.011: the 4 x 2 big lot at blocks (28..31, 29..30); Tutorial1: the 4 x 2 one at (23..26, 1..2)
    for (f, b) in [("Saved Games/Week 25.011", (29, 29)), ("Tutorials/Tutorial1.dat", (24, 1))] {
        let Ok(orig) = std::fs::read(g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let mut c = City::from_bytes(&orig).unwrap();
        let group = c.lot_group(b).unwrap();
        assert!(group.len() >= 6, "{f}: {group:?}");
        let tb = template(&c, b);
        let at = (b.0 * 5 + 2, b.1 * 5 + 2);
        let t = (tb.0 * 5 + 2, tb.1 * 5 + 2);
        let plan = c.split_lot(at, t).unwrap();
        assert_eq!(plan.blocks, group);
        // the vertices inside the group are new junctions
        assert!(!plan.new_slots.is_empty(), "{f}");
        assert!(c.validate().is_empty(), "{f}: {:?}", c.validate());
        let bytes = c.to_bytes().unwrap();
        let back = City::from_bytes(&bytes).unwrap();
        assert!(back.validate().is_empty());
        assert_eq!(back.to_bytes().unwrap(), bytes);
        let mut ch = changed(&orig, &bytes);
        ch.sort();
        assert_eq!(ch, vec![2, 12], "{f}");
        let s = &back.raw().game.city;
        let src = &s.blocks[(tb.1 * 40 + tb.0) as usize];
        for &gb in &group {
            let blk = &s.blocks[(gb.1 * 40 + gb.0) as usize];
            assert_eq!(blk.v_64, 0);
            for k in 0..25usize {
                let (x, y) = (gb.0 * 5 + k as u32 % 5, gb.1 * 5 + k as u32 / 5);
                let (a, o) = (&blk.tiles[k], &src.tiles[k]);
                assert_eq!((a.base.b_4, a.base.b_5), (x as u16, y as u16));
                assert_eq!((a.kind, a.base.path_c, a.base.path_e, a.base.path_10, a.base.subs.len()), (o.kind, o.base.path_c, o.base.path_e, o.base.path_10, o.base.subs.len()));
                if let Some(rk) = editor_core::ring_kind(k) {
                    assert!(matches!(a.body, TileBody::Kind0 { b_29, .. } | TileBody::Kind0B { b_29, .. } if b_29 == rk));
                }
                let corner = matches!(k, 0 | 4 | 20 | 24);
                assert_eq!(matches!(a.body, TileBody::Kind0B { .. }), corner, "{f} ({x}, {y})");
            }
        }
        for &slot in &plan.new_slots {
            let e = s.slots[slot].unwrap();
            // an inner vertex: the top-left tile's corner 0, kind 7 (`Junction_set_kind`)
            assert_eq!((e.kind, u32::from(e.x) + 1, u32::from(e.y) + 1), (7, (slot as u32 % 41) * 5, (slot as u32 / 41) * 5));
            assert_eq!(e.packed_4, 72);
        }
        // the rest of the map is as it was (the neighbours' tiles at the group's vertices were junctions already)
        assert!(plan.new_junction_tiles.is_empty(), "{f}: {:?}", plan.new_junction_tiles);
        let o = City::from_bytes(&orig).unwrap();
        for (bi, (x, y)) in o.raw().game.city.blocks.iter().zip(&s.blocks).enumerate() {
            if !group.contains(&(bi as u32 % 40, bi as u32 / 40)) {
                assert_eq!(x, y, "{f}: block {bi}");
            }
        }
    }
}

#[test]
fn split_lot_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let t = template(&c, (29, 29));
    let t = (t.0 * 5 + 2, t.1 * 5 + 2);
    let refused = |at: (u32, u32), t: (u32, u32), what: &str| {
        let e = c.check_split_lot(at, t).unwrap_err().to_string();
        assert!(e.contains(what), "{at:?}: {e}");
    };
    // not a lot block
    refused((27 * 5 + 2, 29 * 5 + 2), t, "not a lot block");
    // the step-8 two-block lot carrying its type-0x44 church: the app removes the church first (run 69 h)
    refused((5 + 2, 5 * 5 + 2), t, "remove it first");
    // next to the tram avenue column 13 / the avenue row 10: taken since run 68 c (tests/avenue_lots.rs)
    assert!(c.check_split_lot((14 * 5 + 2, 5 + 2), t).is_ok());
    // the template is not a plain park (a lot block, a building block)
    refused((29 * 5 + 2, 29 * 5 + 2), (30 * 5 + 2, 29 * 5 + 2), "not a park");
    refused((29 * 5 + 2, 29 * 5 + 2), (27 * 5 + 2, 29 * 5 + 2), "not a park");
    // off the map
    refused((1000, 2), t, "off the map");
}
