// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Fabricated retirement and teams; the loaded world supplies map and class scaffolding.
#[test]
#[ignore = "requires an install and a copied save selected through WF_SAVEDIR and WF_SAVE"]
fn arrest_trucks_release_old_stops_and_reserve_new_stops() {
    use formats::GameDir;
    let game = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
    let file = std::path::PathBuf::from(std::env::var_os("WF_SAVEDIR").expect("WF_SAVEDIR")).join(std::env::var_os("WF_SAVE").expect("WF_SAVE"));
    let tables = formats::tables::Tables::load(&game).expect("tables");
    let save = formats::save::parse(&std::fs::read(file).unwrap()).expect("save");
    let mut w = World::from_save(save, tables).after_game_load();
    let fbi = w.lists.t22.expect("FBI object");
    let e = *w.obj(fbi).child_list("events").first().expect("event scaffold");
    let template = w.obj(*w.obj(fbi).child_list("type13").first().expect("agent scaffold")).data.clone();
    child_list_mut(&mut w, fbi, "type13").clear();
    for _ in 0..20 {
        w.add_object(Class::T13, template.clone(), Some((fbi, "type13")));
    }
    let hq = crate::police_car::fbi_hq(&w).unwrap();
    let mut rng = w.rng;
    let free = crate::police_car::place_stop(&w.place_map(), &mut rng, 16, hq).stop;
    let bw = w.game.city.blocks_w as usize;
    let (x, y) = (free.x as usize, free.y as usize);
    let tile = &mut w.game.city.blocks[(y / 5) * bw + x / 5].tiles[(y % 5) * 5 + x % 5];
    match &mut tile.body {
        formats::save::city::TileBody::Kind0 { bits_2c, .. } | formats::save::city::TileBody::Kind0B { bits_2c, .. } => bits_2c[0] |= 0x80,
        _ => panic!("expected a street stop"),
    }
    let mut old = crate::goods_delivery::new_truck(0, 0x11);
    old.base.pos = formats::save::objects::Pos { x: free.x, y: free.y, f_4: free.sx as u8, f_5: free.sy as u8 };
    old.base.base.pos = old.base.pos.clone();
    let old = w.add_object(Class::Truck, ObjData::Truck(Box::new(old)), None);
    crate::vehicle_retire::retire_vehicle(&mut w, old, true);
    let stale = w.place_map();
    assert_ne!(stale.tile(free.x.into(), free.y.into()).unwrap().flags2c & 0x80, 0);
    let first = fbi_start_arrest_team(&mut w, &stale, fbi, e).unwrap().truck.unwrap();
    let first_stop = w.obj(first).data.vehicle().unwrap().pos.clone();
    assert_eq!((first_stop.x, first_stop.y), (free.x, free.y), "the retired stop is reusable");
    let second = fbi_start_arrest_team(&mut w, &stale, fbi, e).unwrap().truck.unwrap();
    let second_stop = &w.obj(second).data.vehicle().unwrap().pos;
    assert_ne!((first_stop.x, first_stop.y), (second_stop.x, second_stop.y), "the first new team reserves its stop");
}
