// SPDX-License-Identifier: GPL-3.0-or-later
//! GO7 uses a process-wide switch. Exercise both order reports in this one test.

use formats::save::objects::person::Plan;
use formats::save::report::EntryData;
use sim::gang_ai_handlers6::tile_value;
use sim::tick::order_business::{booked_premises_price, premises_price, set_fix_go7};
use sim::tick::order_report::{gangster_report_orders, lieutenant_report_orders};
use sim::tick::people::{new_order, set_order_flags, Person, Stubs};
use sim::tile_controller::{list_pos, set_controller};
use sim::week::{gang_data, gang_data_mut};
use sim::world::{ObjData, World};

/// Stage a completed visit. The current order and a lieutenant's plan check cash separately.
fn settle(w: &mut World, [x, y]: [u16; 2], quote: u32, plan: bool) {
    let lt = w.obj(w.gangs[0].boss).child_list("t1f_a")[0];
    let mut head = new_order(&mut w.order_serial);
    head.f_10 = 6;
    head.f_20.0 = quote;
    (head.pos_14.x, head.pos_14.y) = (x as i16, y as i16);
    set_order_flags(&mut head, 0x1001 | sim::plans::flag::REPORT);
    if plan {
        let ObjData::T1F(data) = &mut w.obj_mut(lt).data else { unreachable!() };
        data.plans_b = vec![Plan { head, f_50: 1, f_54: 1, f_5c: 0, f_60: 0, f_64: 0, f_68: 0 }];
        lieutenant_report_orders(w, &mut Stubs::default(), lt);
    } else {
        let mut buyer = Person::load(w, lt).unwrap();
        buyer.order = Some(head);
        gangster_report_orders(w, &mut Stubs::default(), &buyer);
    }
}

#[test]
fn buying_a_vacant_shop_costs_one_lot() {
    let Some(dir) = formats::test_game_dir() else {
        eprintln!("skipped without scenario files");
        return;
    };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let raw = save.raw.clone();
    let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load();
    // Click a linked part of a shop. Its anchor determines whether the buyer gets land.
    let (bi, part, anchor) = w.game.city.blocks.iter().enumerate().find_map(|(bi, b)| {
        b.tiles.iter().enumerate().find_map(|(k, t)| {
            let (_, a) = sim::tile_sale::virtual_tile(&w, bi, k);
            let keeper = w.tile_links.find(bi, a)?.f_2c.obj()?;
            (t.kind == 3 && k != a && w.obj(keeper).class.type_id() == Some(0x0F)).then_some((bi, k, a))
        })
    }).expect("a shop with a keeper and a linked tile");
    let pos = list_pos(&w, bi, part);
    let [x, y] = pos.map(i32::from);
    let band = usize::from(w.game.city.blocks[bi].b_68 >> 4);
    let land = sim::net_worth::land_price(w.game.economy.empty_land_cost[band][0]) as u32;
    assert!(land > 0);
    set_fix_go7(true);
    for fire in [false, true] {
        if fire {
            sim::tick::building_attack::damage_slot(&mut w, bi, anchor, 2, None);
        }
        let price = tile_value(&mut w.clone(), x, y);
        assert!(price > land as i32);
        assert_eq!(premises_price(&mut w, x, y), price, "the keeper is still there");
    }

    assert!(set_controller(&mut w, bi, anchor, None));
    let old = tile_value(&mut w.clone(), x, y) as u32;
    assert!(old > land);
    // Pick the vacant shop and cancel. Force a stale profit so skipping the valuation
    // would change the next save even though no purchase took place.
    let cancel = |fix| {
        let mut case = w.clone();
        let formats::save::city::TileBody::Kind3 { k3, building } = &mut case.game.city.blocks[bi].tiles[anchor].body else { unreachable!() };
        building.bits_38_a &= !7;
        k3.w_56 = k3.w_58[2].wrapping_sub(k3.w_58[3]).wrapping_add(1);
        set_fix_go7(fix);
        premises_price(&mut case, x, y);
        formats::save::write::save_file(&case.to_save(raw.clone()), None).unwrap()
    };
    assert!(cancel(false) == cancel(true), "GO7 changed the save after cancelling a quote");
    let cheaper = land as i32 - 1;
    assert_eq!(booked_premises_price(&w, x as i16, y as i16, cheaper), cheaper);
    for fix in [false, true] {
        set_fix_go7(fix);
        let due = if fix { land } else { old };
        assert_eq!(premises_price(&mut w.clone(), x, y) as u32, due);
        for plan in [false, true] {
            // The booked amount predates the correction. Check both sides of the cash threshold.
            for cash in [due - 1, due] {
                let mut case = w.clone();
                gang_data_mut(&mut case, 0).cash = cash;
                let spent = gang_data(&case, 0).f_508;
                let first = case.game.report.entries.len();
                settle(&mut case, pos, old, plan);
                let paid = if cash >= due { due } else { 0 };
                let gang = gang_data(&case, 0);
                assert_eq!((gang.cash, gang.f_508), (cash - paid, spent + paid));
                let holder = |k| case.tile_links.find(bi, k).and_then(|l| l.f_2c.obj());
                assert_eq!(holder(anchor), (paid > 0).then_some(case.gangs[0].boss));
                assert_eq!(holder(part), None);
                assert_eq!(case.game.city.blocks[bi].tiles[anchor].kind, if paid > 0 { 1 } else { 3 });
                if paid > 0 {
                    assert!(case.game.report.entries[first..].iter().any(|e| matches!(
                        &e.data, EntryData::WithList { object, v4: 1, .. } if object.b_c == 6 && object.v_1c == paid
                    )));
                }
            }
        }
    }
}
