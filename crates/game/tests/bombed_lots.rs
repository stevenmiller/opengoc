// SPDX-License-Identifier: GPL-3.0-or-later
//! Buying and building on the lot a bomb left (docs/BUGS.md GX18). The switch is global, so this file is a program of
//! its own with one test.

use formats::save::city::TileBody;
use sim::behaviour::Pos;
use sim::building_remove::{is_anchor, week_tiles_block};
use sim::legal_week::set_fix_gx18;
use sim::plans::world::{give_order, Given, OrderCard};
use sim::tick::{run_tick, TickState};
use sim::tile_controller::set_controller;
use sim::week::WeekOptions;
use sim::world::{GameAssets, ObjData, ObjId, World};

const BOMB: u8 = 25;
const BUY: u8 = 6;
const SET_UP: u8 = 9;
/// The jobs are done well before this tick. Later in the week a street fight kills the lieutenant, which voids them.
const DONE_BY: u32 = 3000;

type Tile = (usize, usize);

fn holder(w: &World, (b, k): Tile) -> Option<ObjId> {
    w.tile_links.find(b, k).and_then(|l| l.f_2c.obj())
}

/// Sends a man of the first gang to buy the lot or to set up a shop of type `ty` on it, and settles the job.
fn job_works(lot_world: &World, people: &formats::people::PeopleSprites, lt: ObjId, lot: Tile, job: u8, ty: u8) -> bool {
    let mut w = lot_world.clone();
    let gang = w.gangs[0].boss;
    if job == SET_UP {
        set_controller(&mut w, lot.0, lot.1, Some(gang));
    }
    if let ObjData::Gang(d) = &mut w.obj_mut(gang).data {
        d.cash = 1_000_000;
    }
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = ((lot.0 % bw * 5 + lot.1 % 5) as i16, (lot.0 / bw * 5 + lot.1 / 5) as i16);
    let mut card = OrderCard { pos: Pos { x, y, sx: 0, sy: 0 }, men: 1, money: 1000, ..OrderCard::new(job) };
    if job == SET_UP {
        (card.f_48, card.f_49) = (3, ty);
    }
    settle(&mut w, people, lt, &card);
    if job == BUY {
        return holder(&w, lot) == Some(gang);
    }
    opens(&mut w, lot)
}

fn settle(w: &mut World, people: &formats::people::PeopleSprites, lt: ObjId, card: &OrderCard) {
    let gang = w.gangs[0].boss;
    let mut st = TickState::new(w).with_people_sprites(people);
    let mut serial = w.order_serial;
    assert!(matches!(give_order(w, gang, lt, card, &mut serial), Given::Added { .. }));
    (w.order_serial, st.next_order_id) = (serial, serial);
    sim::tick::week_turn::week_processing(w, &mut st, &WeekOptions::default());
    for _ in 0..DONE_BY {
        assert!(!run_tick(w, &mut st).end_of_week);
    }
    sim::tick::week_turn::end_week(w, &mut st, &WeekOptions::default());
}

fn opens(w: &mut World, lot: Tile) -> bool {
    if w.game.city.blocks[lot.0].tiles[lot.1].kind != 3 {
        return false;
    }
    // Do not count a shop that goes away or never opens after the job succeeds.
    for _ in 0..12 {
        week_tiles_block(w, lot.0, false);
    }
    let TileBody::Kind3 { building, .. } = &w.game.city.blocks[lot.0].tiles[lot.1].body else {
        panic!("the new shop disappeared");
    };
    assert_eq!((building.bits_38_a & 7, building.bits_38_b & 0x1C0), (0, 0x100), "the shop opens");
    true
}

#[test]
fn a_bombed_lot_can_be_bought_and_built_on_again() {
    let Some(dir) = formats::test_game_dir() else {
        eprintln!("skipped: needs the game's files");
        return;
    };
    let read = |p: &str| dir.read(p).unwrap();
    let people = formats::people::parse(&read("Graphics/PeopleSprites.dat")).unwrap();
    let assets = GameAssets::from_files(
        &formats::locations::parse_locations(&read("Graphics/Map Graphics/locations.dat")).unwrap(),
        &formats::heads::parse(&read("Graphics/Interface/640/Heads.dat")).unwrap(),
        &people.look_groups,
        &formats::names::parse(&formats::pack::unpack(&read("Data/Names/Names.dat")).unwrap()).unwrap(),
    );
    let save = formats::save::parse(&read("Scenarios/Scene1.dat")).unwrap();
    let start = World::from_save(save, formats::tables::Tables::load(&dir).unwrap()).after_game_load().with_assets(assets);

    // the one-lot shop with its own keeper that is nearest to the first gang's headquarters, and a lieutenant with men
    let gang = start.gangs[0].boss;
    let ObjData::Gang(data) = &start.obj(gang).data else { unreachable!() };
    let hq = (i32::from(data.pos_2d0.x), i32::from(data.pos_2d0.y));
    let lt = *start.obj(gang).child_list("t1f_a").iter().max_by_key(|&&l| start.obj(l).child_list("hoods_a").len()).unwrap();
    let (map, bw) = (start.place_map(), start.game.city.blocks_w as usize);
    let mut shops: Vec<_> = (0..start.game.city.blocks.len())
        .flat_map(|b| (0..25).map(move |k| (b, k)))
        .filter_map(|(b, k)| {
            let t = &start.game.city.blocks[b].tiles[k];
            let TileBody::Kind3 { k3, .. } = &t.body else { return None };
            let one_lot = t.a == -1 && start.game.economy.businesses[usize::from(k3.b_44)].b_3c[4] == 1;
            if !one_lot || !is_anchor(&start, &map, b, k) || start.obj(holder(&start, (b, k))?).class.type_id() != Some(0x0F) {
                return None;
            }
            let (x, y) = ((b % bw * 5 + k % 5) as i32, (b / bw * 5 + k / 5) as i32);
            Some(((x - hq.0).abs() + (y - hq.1).abs(), (b, k), k3.b_44))
        })
        .collect();
    shops.sort_unstable();
    let (_, lot, ty) = shops[0];

    // On the second nearest shop the attack succeeds before the street fight. Keep the same world for all
    // three orders. In particular, Set up must use the lot obtained by Buy, without a controller or cash edit.
    let (_, site, shop) = shops[1];
    let pos = Pos {
        x: (site.0 % bw * 5 + site.1 % 5) as i16,
        y: (site.0 / bw * 5 + site.1 / 5) as i16,
        sx: 0,
        sy: 0,
    };
    let mut w = start.clone();
    set_fix_gx18(true);
    sim::resources::buy_weapon(&mut w, gang, lt, 5).unwrap();
    settle(&mut w, &people, lt, &OrderCard { pos, men: 1, ..OrderCard::new(BOMB) });
    assert_eq!(w.game.city.blocks[site.0].tiles[site.1].kind, 1, "the attack left a lot");
    assert_eq!(holder(&w, site), None);
    for _ in 0..2 {
        week_tiles_block(&mut w, site.0, false);
    }
    let buy = OrderCard { pos, men: 1, money: 1000, ..OrderCard::new(BUY) };
    settle(&mut w, &people, lt, &buy);
    assert_eq!(holder(&w, site), Some(gang), "the squad bought the lot");
    let build = OrderCard { pos, men: 1, money: 1000, f_48: 3, f_49: shop, ..OrderCard::new(SET_UP) };
    settle(&mut w, &people, lt, &build);
    assert!(opens(&mut w, site));
    let TileBody::Kind3 { k3, .. } = &w.game.city.blocks[site.0].tiles[site.1].body else { unreachable!() };
    assert_eq!(k3.b_44, shop);
    assert_eq!(w.tile_links.find(site.0, site.1).and_then(|l| l.f_30.obj()), Some(gang));
    assert_eq!(w.obj(holder(&w, site).unwrap()).owner.map(|p| p.0), Some(gang), "our manager runs the shop");

    let bombed = |fix: bool| {
        set_fix_gx18(fix);
        let mut w = start.clone();
        sim::tick::building_attack::damage_slot(&mut w, lot.0, lot.1, 1, None);
        for _ in 0..5 {
            week_tiles_block(&mut w, lot.0, false);
        }
        assert_eq!(w.game.city.blocks[lot.0].tiles[lot.1].kind, 1, "the ruin is cleared");
        w
    };
    let flags = |w: &mut World, set: Option<u16>| match &mut w.game.city.blocks[lot.0].tiles[lot.1].body {
        TileBody::Kind1 { building } => {
            building.bits_38_b = set.unwrap_or(building.bits_38_b);
            building.bits_38_b
        }
        _ => unreachable!(),
    };
    let both = |w: &World| [BUY, SET_UP].map(|job| job_works(w, &people, lt, lot, job, ty));

    // the original: the lot keeps its mark and both jobs fail there; on the same lot without the mark they work
    let mut old = bombed(false);
    let marked = flags(&mut old, None);
    assert_ne!(marked & 0x80, 0);
    assert_eq!(both(&old), [false, false], "original, bombed lot");
    let mut plain = old.clone();
    flags(&mut plain, Some(marked & !0x80));
    assert_eq!(both(&plain), [true, true], "original, the lot without the mark");

    // the fix, and a lot marked in an older save after its first week end with the fix
    assert_eq!(both(&bombed(true)), [true, true], "fixed, bombed lot");
    week_tiles_block(&mut old, lot.0, false);
    assert_eq!(both(&old), [true, true], "fixed, lot of an older save");

    // a lot that is bombed while a gang holds it stays with the gang
    for fix in [false, true] {
        set_fix_gx18(fix);
        let mut w = plain.clone();
        set_controller(&mut w, lot.0, lot.1, Some(gang));
        sim::tick::building_attack::damage_slot(&mut w, lot.0, lot.1, 1, None);
        for _ in 0..5 {
            week_tiles_block(&mut w, lot.0, false);
        }
        assert_eq!((holder(&w, lot) == Some(gang), flags(&mut w, None) & 0x80 == 0), (fix, fix), "a gang's lot, fix {fix}");
    }
}
