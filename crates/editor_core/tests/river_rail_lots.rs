// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 69 g: Split / Merge of lot groups beside the river and the railway (docs/map_editor.md section 17). The
//! river blocks (0x13..=0x18) and the railway blocks (0x26..=0x28) build their 25 tiles from their own type only
//! (`Block_set_type` 0x545A40 reads no neighbour), 0x5382B0 re-kinds no tile of a block beside them (only tram avenue
//! blocks and bridges re-kind, a bridge only the river's tiles), and 0x548E50's river flags only matter on re-kinded
//! ring tiles: so beside them an edit changes the edited blocks and the junction tiles, nothing of the river or the
//! railway but their junction state. Reads the shipped files from `re/original` at test time (skips when missing).

use std::path::{Path, PathBuf};

use editor_core::{avenue_edge_kind, City};
use formats::save::city::TileBody;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn changed(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (ca, cb) = (formats::chunks::load_packed(a).unwrap(), formats::chunks::load_packed(b).unwrap());
    let mut v: Vec<u8> = ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect();
    v.sort_unstable();
    v
}

/// (street kind, junction) of every tile of block `b`, the class for other tiles.
fn layout(c: &City, b: (u32, u32)) -> Vec<(u8, Option<u8>)> {
    c.raw().game.city.blocks[(b.1 * 40 + b.0) as usize]
        .tiles
        .iter()
        .map(|t| match &t.body {
            TileBody::Kind0 { b_29, .. } => (t.kind, Some(*b_29)),
            TileBody::Kind0B { b_29, .. } => (t.kind, Some(*b_29)),
            _ => (t.kind, None),
        })
        .collect()
}

/// Every tile of the blocks of type `pred` outside `edited` is unchanged but for its junction class (kind 0 <-> 0xB).
fn others_unchanged(a: &City, b: &City, edited: &[(u32, u32)], pred: &dyn Fn(u32) -> bool) -> usize {
    let mut n = 0;
    for by in 0..32 {
        for bx in 0..40 {
            let t = a.block(bx, by).unwrap().block_type;
            if edited.contains(&(bx, by)) || !pred(t) {
                continue;
            }
            assert_eq!(t, b.block(bx, by).unwrap().block_type);
            let (la, lb) = (layout(a, (bx, by)), layout(b, (bx, by)));
            for (k, (x, y)) in la.iter().zip(&lb).enumerate() {
                assert_eq!(x.1, y.1, "block ({bx}, {by}) tile {k}: street kind");
            }
            n += 1;
        }
    }
    n
}

/// `Week 25.011`: the park blocks (0, 14..17) on the west map edge lie north of the river (row 18): merged into Scene1's 1 x 4
/// lot group (three junctions inside the group removed), then split again.
#[test]
fn merge_and_split_beside_the_river() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let shipped = City::from_bytes(&orig).unwrap();
    let Ok(s1) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let blocks: Vec<(u32, u32)> = (14..18).map(|y| (0, y)).collect();
    let river = |t: u32| matches!(t, 0x13..=0x18);
    assert_eq!(shipped.block(0, 18).unwrap().block_type, 0x14, "the river south of the group");
    let mut c = shipped.clone();
    let plan = c.merge_lot((0, 70), (4, 89), Some(&s1), (7, 52)).unwrap();
    assert_eq!(plan.blocks, blocks);
    assert!(plan.avenue.is_empty() && plan.new_slots.is_empty());
    assert_eq!(plan.removed_slots.len(), 3);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert_eq!(c.lot_group((0, 15)).unwrap(), blocks);
    // the river (and every other block) keeps its street kinds: only junction classes change outside the group
    assert!(others_unchanged(&shipped, &c, &blocks, &|t| river(t)) > 30);
    assert!(others_unchanged(&shipped, &c, &blocks, &|_| true) > 1200);
    let bytes = c.to_bytes().unwrap();
    assert_eq!(changed(&orig, &bytes), vec![2, 12]);
    // reload, split beside the river (the given park template's plain ring fits: no re-kinding there)
    let mut c2 = City::from_bytes(&bytes).unwrap();
    let split = c2.split_lot((2, 77), (147, 157)).unwrap();
    assert_eq!(split.blocks, blocks);
    assert!(split.templates.iter().all(|&t| t == (29, 31)));
    assert_eq!(split.new_slots, plan.removed_slots);
    assert!(c2.validate().is_empty(), "{:?}", c2.validate());
    assert!(others_unchanged(&shipped, &c2, &blocks, &|t| river(t)) > 30);
}

/// `Week 25.011`: (31..32, 0) lies west of the railway column 33: merged into Scene1's 2 x 1 lot group, then split.
#[test]
fn merge_and_split_beside_the_railway() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(orig) = std::fs::read(g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let shipped = City::from_bytes(&orig).unwrap();
    let Ok(s1) = City::load(&g.join("Scenarios/Scene1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let rail = |t: u32| matches!(t, 0x26..=0x29);
    assert!(rail(shipped.block(33, 0).unwrap().block_type));
    let mut c = shipped.clone();
    let plan = c.merge_lot((155, 0), (164, 4), Some(&s1), (112, 7)).unwrap();
    assert_eq!(plan.blocks, vec![(31, 0), (32, 0)]);
    assert!(plan.avenue.is_empty());
    assert_eq!(plan.removed_slots.len(), 1);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert!(others_unchanged(&shipped, &c, &plan.blocks, &|t| rail(t)) >= 30);
    let bytes = c.to_bytes().unwrap();
    assert_eq!(changed(&orig, &bytes), vec![2, 12]);
    let mut c2 = City::from_bytes(&bytes).unwrap();
    let split = c2.split_lot((157, 2), (147, 157)).unwrap();
    assert_eq!(split.blocks, plan.blocks);
    assert_eq!(split.new_slots, plan.removed_slots);
    assert!(c2.validate().is_empty(), "{:?}", c2.validate());
    assert!(others_unchanged(&shipped, &c2, &plan.blocks, &|t| rail(t)) >= 30);
}

/// `Scene5.dat`'s 4 x 1 lot group (1..4, 10) beside the river splits into parks.
#[test]
fn split_a_scenario_lot_beside_the_river() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(c0) = City::load(&g.join("Scenarios/Scene5.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut c = c0.clone();
    let plan = c.split_lot((7, 52), (2, 52)).unwrap();
    assert_eq!(plan.blocks, vec![(1, 10), (2, 10), (3, 10), (4, 10)]);
    assert_eq!(plan.new_slots.len(), 3);
    assert!(c.validate().is_empty(), "{:?}", c.validate());
    assert!(others_unchanged(&c0, &c, &plan.blocks, &|t| matches!(t, 0x13..=0x18)) > 20);
}

/// The railway crossing 0x29 is `Block_set_type` 0x22 with 0x27 over it, which changes no street kind: its edge kinds
/// before 0x5382B0 are the row avenue's.
#[test]
fn railway_crossing_edge_kinds_are_the_row_avenue_ones() {
    for k in 0..25 {
        assert_eq!(avenue_edge_kind(0x29, k), avenue_edge_kind(0x22, k), "tile {k}");
    }
    // run 70 b: the crossing 0x24 is decoded too (corner 5 at its north-west tile; `avenue::tests::crossing_edge_kinds`)
    assert_eq!(avenue_edge_kind(0x24, 0), Some(5));
}
