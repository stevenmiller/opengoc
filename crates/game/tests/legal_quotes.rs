// SPDX-License-Identifier: GPL-3.0-or-later
//! GA29. The price switch is global, so this test has its own process.

use sim::gang_ai_handlers6::{set_fix_ga29, setup_price};
use sim::world::World;

#[test]
fn changing_the_legal_running_cost_changes_both_legal_quotes() {
    let Some(dir) = formats::test_game_dir() else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    let city = &w.game.city;
    let (x, y) = city.blocks.iter().enumerate().find_map(|(b, block)| {
        let k = block.tiles.iter().position(|tile| tile.kind == 1)?;
        let width = city.blocks_w as usize;
        Some(((b % width * 5 + k % 5) as i32, (b / width * 5 + k / 5) as i32))
    }).expect("empty lot");

    // Flat synthetic bands and no land floor. Mode 3 uses the supplied type.
    // Mode 9 takes the first type of its group even when the caller names a different one.
    const SHOP: u8 = 30;
    let e = &mut w.game.economy;
    e.group_first[7] = u32::from(SHOP);
    for row in &mut e.empty_land_cost {
        row.fill(0);
    }
    for row in &mut e.income_groups {
        row.fill(1000);
    }
    for row in &mut e.running_costs {
        row.fill(120);
    }
    e.businesses[usize::from(SHOP)].b_3c[8] = 0;
    let mut quotes = |extra: u8| {
        w.game.economy.businesses[usize::from(SHOP)].b_3c[6] = extra;
        (setup_price(&mut w, x, y, 3, SHOP).unwrap(), setup_price(&mut w, x, y, 9, 0).unwrap())
    };

    set_fix_ga29(false);
    assert_eq!(quotes(8), quotes(24), "the original reads an unrelated byte in both modes");

    set_fix_ga29(true);
    // Three lots of the net income, scaled by 9/4 or 12/4 at 0x5271C0.
    assert_eq!(quotes(8), (5886, 7848));
    assert_eq!(quotes(24), (5778, 7704));
}
