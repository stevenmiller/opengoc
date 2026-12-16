// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 68 b, phase 3: Merge blocks into a lot group (`City::merge_lot`, the reverse of `split_lot`).
//! Reads the shipped files from `re/original` at test time (skips when missing; nothing of them is committed).

use std::path::{Path, PathBuf};

use editor_core::City;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

fn changed(a: &[u8], b: &[u8]) -> Vec<u8> {
    let (ca, cb) = (formats::chunks::load_packed(a).unwrap(), formats::chunks::load_packed(b).unwrap());
    ca.iter().zip(&cb).filter(|(x, y)| x.data != y.data).map(|(x, _)| x.id).collect()
}

/// Park template for split_lot nearest to `near` (as tests/lots.rs).
fn park_template(c: &City, near: (u32, u32)) -> (u32, u32) {
    let mut t: Vec<(u32, u32)> = c.park_templates();
    t.sort_by_key(|&(x, y)| (x as i32 - near.0 as i32).pow(2) + (y as i32 - near.1 as i32).pow(2));
    let lot = (near.0 * 5 + 2, near.1 * 5 + 2);
    let b = *t.iter().find(|&&b| c.check_split_lot(lot, (b.0 * 5 + 2, b.1 * 5 + 2)).is_ok()).expect("a template");
    (b.0 * 5 + 2, b.1 * 5 + 2)
}

/// Every w x h rectangle of blocks that `check_merge_lot` takes with the template lot group of tile `t`.
fn survey(c: &City, t: (u32, u32), w: u32, h: u32) -> Vec<(u32, u32)> {
    let (bw, bh) = c.size_blocks();
    let mut out = Vec::new();
    for y in 0..=bh - h {
        for x in 0..=bw - w {
            if c.check_merge_lot((x * 5, y * 5), ((x + w - 1) * 5, (y + h - 1) * 5), None, t).is_ok() {
                out.push((x, y));
            }
        }
    }
    out
}

#[test]
fn split_then_merge_gives_the_file_back() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    for (f, b, n) in [("Saved Games/Week 25.011", (28, 29), (4, 2)), ("Tutorials/Tutorial1.dat", (23, 1), (4, 2)), ("Tutorials/Tutorial2.dat", (9, 7), (2, 2))] {
        let Ok(orig) = std::fs::read(g.join(f)) else { eprintln!("skipped: private game data is not in this install"); return; };
        let o = City::from_bytes(&orig).unwrap();
        let mut c = o.clone();
        let at = (b.0 * 5 + 2, b.1 * 5 + 2);
        let pt = park_template(&c, b);
        let split = c.split_lot(at, pt).unwrap();
        let far = ((b.0 + n.0 - 1) * 5 + 4, (b.1 + n.1 - 1) * 5 + 4);
        // the template is the same group in the unedited file: the merge gives back the file's bytes
        let plan = c.merge_lot(at, far, Some(&o), at).unwrap();
        assert_eq!(plan.blocks, split.blocks, "{f}");
        let mut rs = plan.removed_slots.clone();
        rs.sort();
        let mut ns = split.new_slots.clone();
        ns.sort();
        assert_eq!(rs, ns, "{f}");
        assert!(plan.new_slots.is_empty() && plan.junction_on.is_empty() && plan.junction_off.is_empty(), "{f}: {plan:?}");
        assert!(c.validate().is_empty(), "{f}: {:?}", c.validate());
        let bytes = c.to_bytes().unwrap();
        assert!(changed(&orig, &bytes).is_empty(), "{f}: chunks {:?}", changed(&orig, &bytes));
        assert_eq!(bytes, orig, "{f}");
    }
}

/// The merged blocks hold the template group's tiles (kinds, bodies but the junction class, looks, furniture) with
/// their own positions and the template blocks' types; junctions follow the 2 x 2 rule; the rest of the map is as
/// before; the result is a lot group again (split takes it).
fn check_merged(f: &str, before: &City, c: &City, t: &City, plan: &editor_core::LotMerge) {
    assert!(c.validate().is_empty(), "{f}: {:?}", c.validate());
    let bytes = c.to_bytes().unwrap();
    let back = City::from_bytes(&bytes).unwrap();
    assert_eq!(back.to_bytes().unwrap(), bytes, "{f}");
    let mut ch = changed(&before.to_bytes().unwrap(), &bytes);
    ch.sort();
    assert_eq!(ch, vec![2, 12], "{f}");
    let (s, ts, o) = (&c.raw().game.city, &t.raw().game.city, &before.raw().game.city);
    let (bw, tbw) = (s.blocks_w, ts.blocks_w);
    for (&g, &tg) in plan.blocks.iter().zip(&plan.template) {
        let (blk, src) = (&s.blocks[(g.1 * bw + g.0) as usize], &ts.blocks[(tg.1 * tbw + tg.0) as usize]);
        assert_eq!(blk.v_64, src.v_64, "{f}");
        assert_eq!((blk.b_68, blk.v_6a.low_u32()), (o.blocks[(g.1 * bw + g.0) as usize].b_68, 0), "{f}: land value kept");
        for k in 0..25usize {
            let (x, y) = (g.0 * 5 + k as u32 % 5, g.1 * 5 + k as u32 / 5);
            let (a, n) = (&blk.tiles[k], &src.tiles[k]);
            assert_eq!((a.base.b_4, a.base.b_5), (x as u16, y as u16));
            assert_eq!((a.kind, a.base.path_c, a.base.path_e, a.base.path_10, a.base.subs.len()), (n.kind, n.base.path_c, n.base.path_e, n.base.path_10, n.base.subs.len()), "{f} ({x}, {y})");
            assert!(a.base.subs.iter().all(|u| (u.pos.a, u.pos.b) == (x as u16, y as u16)));
        }
    }
    for &slot in &plan.removed_slots {
        assert!(s.slots[slot].is_none() && !c.raw().refs.slots.iter().any(|r| usize::from(r.0) == slot), "{f}: slot {slot}");
    }
    for (bi, (x, y)) in o.blocks.iter().zip(&s.blocks).enumerate() {
        let b = (bi as u32 % bw, bi as u32 / bw);
        if !plan.blocks.contains(&b) {
            let tiles_differ: Vec<usize> = (0..25).filter(|&k| x.tiles[k] != y.tiles[k]).collect();
            // only junction class changes outside the blocks (none at these places: the neighbours' rings keep theirs)
            assert!(tiles_differ.is_empty(), "{f}: block {b:?} tiles {tiles_differ:?}");
            assert_eq!(x, y, "{f}: block {b:?}");
        }
    }
    let g = c.lot_group(plan.blocks[0]).unwrap();
    assert_eq!(g, plan.blocks, "{f}");
}

#[test]
fn merge_new_lot_group() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    // Tutorial1: the parks (15..18, 30..31) on the map's bottom edge take the tiles of the 4 x 2 lot at (23..26, 1..2)
    let Ok(t1) = City::load(&g.join("Tutorials/Tutorial1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut c = t1.clone();
    let plan = c.merge_lot((75, 150), (94, 159), None, (117, 7)).unwrap();
    assert_eq!(plan.template, (1..3).flat_map(|y| (23..27).map(move |x| (x, y))).collect::<Vec<_>>());
    // the three inner vertices and the three on the map edge between the blocks (the lot's south street has no
    // corner there; the parks' rings had)
    assert_eq!(plan.removed_slots, vec![1287, 1288, 1289, 1328, 1329, 1330]);
    assert!(plan.new_slots.is_empty() && plan.junction_on.is_empty() && plan.junction_off.is_empty());
    check_merged("Tutorial1", &t1, &c, &t1, &plan);
    // every 4 x 2 rectangle Tutorial1's lot fits: its parks on the bottom map edge, free of gangs (run 68 c: also the
    // ones beside the tram avenue columns 7 and 28, x 3 / 9 / 24 / 30)
    let all = survey(&t1, (117, 7), 4, 2);
    assert_eq!(all, [0, 1, 2, 3, 9, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 30].map(|x| (x, 30)).to_vec());
    // and split again into parks
    let pt = park_template(&c, (16, 30));
    let sp = c.split_lot((77, 152), pt).unwrap();
    assert_eq!(sp.new_slots.len(), 6);
    assert!(c.validate().is_empty());

    // Week 25.011: its 4 x 2 lot split into parks, then merged with the tiles of Tutorial1's 4 x 2 lot (another
    // city's draws of the same shape)
    let Ok(w) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut c = w.clone();
    let pt = park_template(&c, (28, 29));
    c.split_lot((142, 147), pt).unwrap();
    let split = c.clone();
    let plan = c.merge_lot((140, 145), (159, 154), Some(&t1), (117, 7)).unwrap();
    assert_eq!(plan.removed_slots.len(), 3);
    check_merged("Week 25.011", &split, &c, &t1, &plan);
}

#[test]
fn merge_lot_refusals() {
    let Some(g) = game_dir() else { return eprintln!("skip: no game install (set OPENGOC_GAME_DIR)") };
    let Ok(w) = City::load(&g.join("Saved Games/Week 25.011")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let Ok(t1) = City::load(&g.join("Tutorials/Tutorial1.dat")) else { eprintln!("skipped: private game data is not in this install"); return; };
    let mut split = w.clone();
    split.split_lot((142, 147), park_template(&w, (28, 29))).unwrap();
    let refused = |c: &City, a: (u32, u32), b: (u32, u32), t: Option<&City>, tat: (u32, u32), what: &str| {
        let e = c.check_merge_lot(a, b, t, tat).unwrap_err().to_string();
        assert!(e.contains(what), "{a:?}..{b:?} / {tat:?}: {e}");
    };
    // one block
    refused(&split, (140, 145), (144, 149), None, (117, 7), "one block alone");
    // the template is no lot block / a step-8 lot with its building / beside the tram avenue
    refused(&split, (140, 145), (159, 154), Some(&t1), (77, 152), "template: block");
    refused(&split, (140, 145), (159, 154), None, (7, 27), "template: the lot group");
    refused(&split, (140, 145), (159, 154), None, (72, 7), "faces a tram avenue");
    // shape: 3 x 2 blocks with a 4 x 2 template
    refused(&split, (140, 145), (154, 154), Some(&t1), (117, 7), "shape");
    // a block that is a lot already (the unsplit file)
    refused(&w, (140, 145), (159, 154), Some(&t1), (117, 7), "lot block already");
    // a block with gang presence (block (27, 29))
    refused(&split, (135, 145), (154, 154), Some(&t1), (117, 7), "a gang holds");
    // building blocks with houses and businesses
    refused(&t1, (75, 140), (94, 149), None, (117, 7), "kind-");
    // beside the tram avenue column 7: taken since run 68 c (the avenue blocks (7, 30), (7, 31) take avenue blocks of
    // the city with the new edge kinds)
    assert_eq!(t1.check_merge_lot((15, 150), (34, 159), None, (117, 7)).unwrap().avenue.len(), 2);
    // off the map
    refused(&split, (1000, 2), (159, 154), None, (117, 7), "off the map");
}
