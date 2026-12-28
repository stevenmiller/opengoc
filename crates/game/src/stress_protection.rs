// SPDX-License-Identifier: GPL-3.0-or-later
//! A scripted player for the survival bot. Random clicks seldom build a racket
//! or collect it consistently. Start both runs with the same synthetic claims.
use super::*;
use formats::save::city::TileBody;
use sim::city_rules::{CityRules, Collection};

const FEE: u16 = 37;

fn district(w: &mut World, player: usize, count: usize) -> Vec<(usize, usize)> {
    let gang = w.gangs[player].boss;
    let (x, y) = headquarters(w, player);
    let bw = w.game.city.blocks_w as usize;
    let mut shops = vec![];
    for bi in 0..w.game.city.blocks.len() {
        let block = &w.game.city.blocks[bi];
        for (k, t) in block.tiles.iter().enumerate() {
            if !matches!(t.kind, 3 | 9) || t.a != -1 {
                continue;
            }
            let Some(link) = w.tile_links.find(bi, k) else { continue };
            let Some(c) = link.f_2c.obj() else { continue };
            if link.f_30.obj().is_none() && w.obj(c).class.type_id() == Some(0x0F) {
                shops.push((bi, k));
                break;
            }
        }
    }
    shops.sort_by_key(|&(bi, _)| (bi % bw).abs_diff(x as usize / 5) + (bi / bw).abs_diff(y as usize / 5));
    // The original planner estimates a one-person order's block budget
    // from a walk across the map. Measure a compact quarter of shop blocks.
    if count > 2 {
        let times: Vec<_> = w.tables.crimes.iter().map(|c| c.order_time).collect();
        let budget = sim::gang_ai_recruit::order_budget(&w.place_map_shared(), &times, 7) as usize;
        let quarter = shops.len().div_ceil(4);
        let mut stops = vec![];
        for &(bi, _) in shops.iter().take(quarter) {
            let (x, y) = ((bi % bw) as i32, (bi / bw) as i32);
            if !stops.iter().any(|&(a, b)| w.city_rules.collection.covers(x - a, y - b)) {
                stops.push((x, y));
            }
        }
        eprintln!("Quarter: {quarter}/{} blocks, {} stops, ~{} one-person orders", shops.len(), stops.len(), stops.len().div_ceil(budget.max(1)));
    }
    // Start with a pair sharing a side, then add blocks nearest headquarters.
    let (i, j) = (0..shops.len()).find_map(|i| {
        let a = shops[i].0;
        (i + 1..shops.len()).find(|&j| {
            let b = shops[j].0;
            (b % bw).abs_diff(a % bw) + (b / bw).abs_diff(a / bw) == 1
        }).map(|j| (i, j))
    }).expect("neighbouring shops");
    shops.swap(0, i);
    shops.swap(1, j);
    shops.truncate(count);
    for &(bi, k) in &shops {
        sim::tile_controller::set_owner(w, bi, k, Some(gang));
        let c = w.tile_links.find(bi, k).unwrap().f_2c.obj().unwrap();
        let a = w.obj_mut(c).data.actor_mut().unwrap();
        a.fear[player] = 150;
        a.hostility[player] = 100;
        let (TileBody::Kind3 { k3, .. } | TileBody::Kind9 { k3, .. }) = &mut w.game.city.blocks[bi].tiles[k].body else { unreachable!() };
        k3.w_4e = FEE;
        k3.w_54 = 0;
        k3.v_48 = 10_000;
    }
    shops
}

/// Accepted one-person cards and gross protection handed to the team,
/// before skimming. No other orders, in particular no extortion or raids.
fn play_district(g: &GameDir, rules: CityRules, weeks: usize, blocks: usize) -> Vec<(usize, i32)> {
    let mut s = Session::new_city(g, &Setup { rules, ..Setup::default() }, &Leader::default(), 1).unwrap();
    // Tests start in original-bug mode. OD1 makes the weekly counter
    // report what was actually handed over, not the lieutenant's empty pocket.
    s.tick.opts.people.fix_od1 = true;
    let player = s.player();
    let gang = s.world.gangs[player].boss;
    let bw = s.world.game.city.blocks_w as usize;
    let shops = district(&mut s.world, player, blocks);
    let mut tally = Tally::default();
    let mut results = vec![];
    s.open_organiser();
    for week in 1..=weeks {
        if blocks == 2 && week == 3 {
            // Lose the neighbouring claim. The same central visit must now earn less.
            let (bi, k) = shops[1];
            sim::tile_controller::set_owner(&mut s.world, bi, k, None);
        }
        let mut stops = vec![];
        for &(bi, k) in &shops {
            if s.world.tile_links.find(bi, k).and_then(|l| l.f_30.obj()) != Some(gang) {
                continue;
            }
            let (x, y) = ((bi % bw) as i32, (bi / bw) as i32);
            if stops.iter().any(|&(a, b)| rules.collection.covers(x - a, y - b)) {
                continue;
            }
            let block = oi::Target::Block { bx: u8::try_from(x).unwrap(), by: u8::try_from(y).unwrap() };
            let card = oi::card(7, Some(block), 0, 0, 1, 0);
            for lt in s.world.obj(gang).child_list("t1f_a").to_vec() {
                if matches!(s.with_serial(|w, n| oi::issue(w, gang, lt, &card, n)), Given::Added { .. }) {
                    stops.push((x, y));
                    break;
                }
            }
        }
        assert!(s.hit_the_streets());
        for tick in 0..60_000 {
            // Like the UI bot, play one week in four in full. Use the same
            // fixed skip point on both sides of the comparison.
            if week % 4 != 0 && tick == 2500 {
                s.skip_to_week_end();
            }
            if s.tick_with(|w| {
                results.push((stops.len(), w.gang_week_takings[player][0]));
                protect(w, player, &mut tally);
            }) {
                break;
            }
        }
        assert_eq!(results.len(), week);
        assert!(s.game_over.is_none());
        s.close_week_box();
    }
    eprintln!("{:?}: {weeks} weeks, {} orders, {} gross; {results:?}", rules.collection,
        results.iter().map(|v| v.0).sum::<usize>(), results.iter().map(|v| v.1).sum::<i32>());
    results
}

#[test]
fn fewer_collection_orders_but_only_while_holding_both_blocks() {
    let Some(g) = formats::test_game_dir() else { return };
    crate::names::init(&g);
    let fee = i32::from(FEE);
    let plain = play_district(&g, CityRules::default(), 3, 2);
    assert_eq!(plain, [(2, 2 * fee), (2, 2 * fee), (1, fee)]);
    assert_eq!(play_district(&g, CityRules::CLASSIC, 3, 2), plain);
    let wider = CityRules { collection: Collection::Sides, ..CityRules::STANDARD };
    assert_eq!(play_district(&g, wider, 3, 2), [(1, 2 * fee), (1, 2 * fee), (1, fee)]);
}

#[test]
#[ignore = "paired long survival runs with an install"]
fn stress_collection_reach() {
    let g = formats::test_game_dir().expect("game install");
    crate::names::init(&g);
    for collection in [Collection::Block, Collection::Sides] {
        play_district(&g, CityRules { collection, ..CityRules::STANDARD }, 32, 12);
    }
}
