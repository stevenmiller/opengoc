// SPDX-License-Identifier: GPL-3.0-or-later
//! A shop run by its own keeper after a smash or a fire (docs/BUGS.md GW15). The switch is global, so this file is a
//! program of its own with one test.

use formats::save::city::{Building, TileBody};
use sim::building_remove::{is_anchor, week_tiles_block};
use sim::legal_week::set_fix_gw15;
use sim::world::World;

fn shop_at(w: &World, (b, k): (usize, usize)) -> (Building, i16) {
    match &w.game.city.blocks[b].tiles[k].body {
        TileBody::Kind3 { building, k3 } => (*building, k3.w_58[2] as i16),
        other => panic!("not a shop: {other:?}"),
    }
}

#[test]
fn a_repaired_shop_opens_and_earns_again() {
    let Some(dir) = formats::test_game_dir() else {
        eprintln!("skipped: needs the game's files");
        return;
    };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let start = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
    let map = start.place_map();
    let shops: Vec<(usize, usize)> = (0..start.game.city.blocks.len())
        .flat_map(|b| (0..25).map(move |k| (b, k)))
        .filter(|&(b, k)| {
            let t = &start.game.city.blocks[b].tiles[k];
            let keeper = start.tile_links.find(b, k).and_then(|l| l.f_2c.obj());
            t.kind == 3
                && t.a == -1
                && is_anchor(&start, &map, b, k)
                && keeper.is_some_and(|c| start.obj(c).class.type_id() == Some(0x0F))
                && matches!(&t.body, TileBody::Kind3 { building, .. } if building.bits_38_a == 0 && building.bits_38_b == 0x100)
        })
        .step_by(97)
        .collect();
    assert!(shops.len() >= 3, "{} shops", shops.len());

    for fix in [false, true] {
        set_fix_gw15(fix);
        for &(b, k) in &shops {
            for impact in [2, 3] {
                let case = format!("shop {b}/{k}, impact {impact}, fix {fix}");
                let mut w = start.clone();
                sim::tick::building_attack::damage_slot(&mut w, b, k, impact, None);
                let (hit, _) = shop_at(&w, (b, k));
                assert!(hit.bits_38_a != 0 && hit.b_35 != 0 && hit.bits_38_b & 0x140 == 0x40, "{case}: damaged and shut");
                let mut weeks = 0;
                while shop_at(&w, (b, k)).0.bits_38_a != 0 {
                    assert_eq!(shop_at(&w, (b, k)).0.bits_38_b & 0x140, 0x40, "{case}: shut while damaged");
                    week_tiles_block(&mut w, b, false);
                    weeks += 1;
                    assert!(weeks <= usize::from(hit.b_35), "{case}: repairs take as long as before");
                }
                assert_eq!(weeks, usize::from(hit.b_35), "{case}: repairs take as long as before");
                sim::week::business_week_tile(&mut w, b, k);
                let (now, income) = shop_at(&w, (b, k));
                assert_eq!((now.bits_38_b & 0x140 == 0x100, income > 0), (fix, fix), "{case}: open, earning");
                assert_eq!(now.bits_28 & 0x10, hit.bits_28 & 0x10, "{case}: GO6's empty bit is separate");
            }
        }
        // Turning the switch on after the last repair does not reopen an old, closed shop.
        if !fix {
            let (b, k) = shops[0];
            let mut w = start.clone();
            sim::tick::building_attack::damage_slot(&mut w, b, k, 2, None);
            for _ in 0..shop_at(&w, (b, k)).0.b_35 {
                week_tiles_block(&mut w, b, false);
            }
            assert_eq!(shop_at(&w, (b, k)).0.bits_38_a, 0);
            set_fix_gw15(true);
            week_tiles_block(&mut w, b, false);
            assert_eq!(shop_at(&w, (b, k)).0.bits_38_b & 0x140, 0x40);
            set_fix_gw15(false);
        }
        // given up by its owner while it is repaired: it does not open
        let (b, k) = shops[0];
        let mut w = start.clone();
        sim::tick::building_attack::damage_slot(&mut w, b, k, 3, None);
        if let TileBody::Kind3 { building, .. } = &mut w.game.city.blocks[b].tiles[k].body {
            building.bits_38_b |= 0x200;
        }
        for _ in 0..4 {
            week_tiles_block(&mut w, b, false);
        }
        assert_eq!(shop_at(&w, (b, k)).0.bits_38_b & 0x140, 0x40, "for sale, fix {fix}");
    }
}
