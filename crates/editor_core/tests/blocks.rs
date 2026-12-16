// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 66 b, phase 3: Make park (`City::make_park`) and the derived-data checks of `validate()`. Reads the shipped
//! files from `re/original` at test time (skips when missing; nothing of them is committed).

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

fn inner_k() -> impl Iterator<Item = usize> {
    (1..4).flat_map(|r| (1..4).map(move |c| 5 * r + c))
}

fn inner(city: &City, b: (u32, u32)) -> Vec<(u8, TileBody, u16)> {
    let c = &city.raw().game.city;
    let blk = &c.blocks[(b.1 * c.blocks_w + b.0) as usize];
    inner_k().map(|k| (blk.tiles[k].kind, blk.tiles[k].body.clone(), blk.tiles[k].base.path_c)).collect()
}

fn ring(city: &City, b: (u32, u32)) -> Vec<formats::save::city::Tile> {
    let c = &city.raw().game.city;
    let blk = &c.blocks[(b.1 * c.blocks_w + b.0) as usize];
    blk.tiles.iter().enumerate().filter(|(k, _)| !inner_k().any(|i| i == *k)).map(|(_, t)| t.clone()).collect()
}

/// A park block of another layout (other inner tiles than the template) that make_park takes.
fn relayout(city: &City, template: (u32, u32)) -> (u32, u32) {
    let t = (template.0 * 5 + 2, template.1 * 5 + 2);
    city.park_templates()
        .into_iter()
        .find(|&b| b != template && inner(city, b) != inner(city, template) && city.check_park((b.0 * 5 + 2, b.1 * 5 + 2), t).is_ok())
        .expect("a park block to re-layout")
}

#[test]
fn shipped_files_pass_the_map_checks() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for f in ["Saved Games/Week 25.011", "Saved Games/sds.02", "Scenarios/Scene1.dat", "Scenarios/Scene5.dat", "Tutorials/Tutorial1.dat"] {
        let Ok(c) = City::load(&g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let v = c.validate();
        assert!(v.is_empty(), "{f}: {:?}", &v[..v.len().min(3)]);
        assert!(c.park_templates().len() > 100, "{f}");
    }
}

#[test]
fn park_relayout_round_trip() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for f in ["Saved Games/Week 25.011", "Scenarios/Scene1.dat", "Tutorials/Tutorial1.dat"] {
        let Ok(orig) = std::fs::read(g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let mut c = City::from_bytes(&orig).unwrap();
        let tb = c.park_templates()[0];
        let b = relayout(&c, tb);
        let ring_before = ring(&c, b);
        c.make_park((b.0 * 5 + 1, b.1 * 5 + 3), (tb.0 * 5, tb.1 * 5)).unwrap();
        assert!(c.is_dirty());
        let file = c.to_bytes().unwrap();
        let r = City::from_bytes(&file).unwrap();
        assert!(r.validate().is_empty(), "{f}: {:?}", r.validate());
        // the inner tiles are the template's (kinds, bodies, looks), the positions the block's own
        assert_eq!(inner(&r, b), inner(&r, tb), "{f}");
        let rc = &r.raw().game.city;
        let blk = &rc.blocks[(b.1 * rc.blocks_w + b.0) as usize];
        assert_eq!(blk.v_64, 0);
        for (k, t) in blk.tiles.iter().enumerate() {
            assert_eq!((u32::from(t.base.b_4), u32::from(t.base.b_5)), (b.0 * 5 + k as u32 % 5, b.1 * 5 + k as u32 / 5));
        }
        // the ring (streets, junctions) and the junction table are not touched
        assert_eq!(ring_before, ring(&r, b));
        assert_eq!(rc.slots, c.raw().game.city.slots);
        // only the map (2) and, when the number of kind-10 tiles changed, chunk 12's tile list
        let mut ch = changed(&orig, &file);
        ch.sort();
        assert!(ch == [2] || ch == [2, 12], "{f}: {ch:?}");
    }
}

#[test]
fn make_park_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let c = City::from_bytes(&orig).unwrap();
    let park = (2, 2); // block (0, 0), a park
    let cases: &[((u32, u32), (u32, u32), &str)] = &[
        ((17, 7), park, "a gang holds tiles"), // business block (3, 1) with gang presence
        ((20, 0), park, "type 0x23"),          // tram avenue
        ((87, 7), park, "type 0x1b"),          // part of a big lot
        ((12, 2), (17, 7), "not a park"),      // the template is a business block
        ((12, 2), (13, 3), "the template is the block itself"),
        ((7, 7), park, "civic"), // (8, 6) is a city plan position
        ((1000, 2), park, "off the map"),
    ];
    for (at, t, want) in cases {
        let mut x = c.clone();
        let e = x.make_park(*at, *t).unwrap_err().to_string();
        assert!(e.contains(want), "{at:?} {t:?}: {e}");
        assert!(!x.is_dirty());
        assert_eq!(x.to_bytes().unwrap(), orig);
    }
    // a block of owned businesses with no gang presence (Tutorial1): refused on the first owned tile
    let Ok(t1) = City::load(&g.join("Tutorials/Tutorial1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let rc = &t1.raw().game.city;
    let bi = rc.blocks.iter().position(|b| matches!(b.v_64, 0xF | 0x11 | 0x12) && b.v_6a == 0u32).unwrap();
    let at = ((bi as u32 % rc.blocks_w) * 5 + 2, (bi as u32 / rc.blocks_w) * 5 + 2);
    let tp = t1.park_templates()[0];
    let e = t1.clone().make_park(at, (tp.0 * 5, tp.1 * 5)).unwrap_err().to_string();
    assert!(e.contains("kind-") || e.contains("run or owned"), "{e}");
}
