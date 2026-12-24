// SPDX-License-Identifier: GPL-3.0-or-later
//! BUGS.md GX7: where an F.B.I. arrest team leaves its new truck. In a file of its own: the switch is process-wide.

use sim::car_riders::{passengers, set_fix_gx7};
use sim::map::Map;
use sim::police_week::{fbi_start_arrest_team, raid_event};
use sim::tick::TickState;
use sim::world::{GameAssets, ObjData, World};

/// Scene 1 and its tick state with the data files the game loads.
fn scene() -> Option<(World, impl Fn(&World) -> TickState)> {
    let g = formats::test_game_dir()?;
    let tables = formats::tables::Tables::load(&g).ok()?;
    let loc = formats::locations::parse_locations(&g.read("Graphics/Map Graphics/locations.dat").ok()?).ok()?;
    let heads = formats::heads::parse(&g.read("Graphics/Interface/640/Heads.dat").ok()?).ok()?;
    let people = formats::people::parse(&g.read("Graphics/PeopleSprites.dat").ok()?).ok()?;
    let names = formats::pack::unpack(&g.read("Data/Names/Names.dat").ok()?).and_then(|u| formats::names::parse(&u)).ok()?;
    let vehicles = formats::vehicles::parse(&g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").ok()?).ok()?;
    let assets = GameAssets::from_files(&loc, &heads, &people.look_groups, &names).with_people_anims(&people).with_vehicle_parts(&vehicles);
    let save = formats::save::parse(&g.read("Scenarios/Scene1.dat").ok()?).ok()?;
    let scripts = formats::vehscript::parse(&g.read("Graphics/VehicleScript.vs").ok()?).ok()?;
    let w = World::from_save(save, tables).after_game_load().with_assets(assets);
    let tick = move |w: &World| TickState::new(w).with_people_sprites(&people).with_vehicle_sprites(&vehicles).with_vehicle_scripts(&scripts);
    Some((w, tick))
}

/// The truck stands on a tile that is not marked taken (`+0x2C` bit 0x80), as in the original run of BUGS.md GX7: the
/// team is let out as soon as the truck is sent off. With the fix it gets out near the place of the raid. Skipped
/// without the install.
#[test]
fn the_arrest_team_rides_to_the_raid() {
    let Some((base, _)) = scene() else { return };
    let fbi = base.lists.t22.unwrap();
    let hq = sim::police_car::fbi_hq(&base).unwrap();
    let away = |x: i32, y: i32| (x - i32::from(hq.x)).abs().max((y - i32::from(hq.y)).abs());
    let at = |w: &World, id| w.obj(id).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y))).unwrap();
    let home = |b| match &base.obj(b).data {
        ObjData::Gang(g) => away(g.pos_2d0.x.into(), g.pos_2d0.y.into()),
        _ => 0,
    };
    let gang = base.gangs.iter().map(|g| g.boss).max_by_key(|&b| home(b)).unwrap();
    for fix in [false, true] {
        set_fix_gx7(fix);
        let (mut w, tick) = scene().unwrap();
        let e = raid_event(&mut w, fbi, gang, 0x25, 200);
        let ObjData::CrimeEvent(d) = &w.obj(e).data else { unreachable!() };
        let place = (i32::from(d.pos.x), i32::from(d.pos.y));
        assert!(away(place.0, place.1) > 19, "a raid too far to walk: {place:?} from {:?}", (hq.x, hq.y));
        let map = Map::from_world(&w);
        let team = fbi_start_arrest_team(&mut w, &map, fbi, e).unwrap();
        let truck = team.truck.unwrap();
        let mut st = tick(&w);
        let (mut boarded, mut out) = (None, None);
        let (tx, ty) = at(&w, truck);
        for t in 0..20000 {
            if boarded.is_none() {
                st.map.tile_mut(tx, ty).unwrap().flags2c &= !0x80;
            }
            sim::tick::run_tick(&mut w, &mut st);
            let on = passengers(&w, truck).contains(&team.leader);
            if on && boarded.is_none() {
                boarded = Some(t);
            }
            if boarded.is_some() && !on {
                out = Some((t, at(&w, team.leader)));
                break;
            }
        }
        let (_, (x, y)) = out.expect("the leader gets out");
        let left = (x - place.0).abs().max((y - place.1).abs());
        if fix {
            assert!(left < 10, "out near the raid, {left} tiles away");
        } else {
            assert!(away(x, y) < 10, "out at the headquarters");
        }
    }
    set_fix_gx7(false);
}
