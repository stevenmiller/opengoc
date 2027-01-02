// SPDX-License-Identifier: GPL-3.0-or-later
//! Generated-city checks for witnesses, weekly foot patrols and short gang patrol orders.
use crate::session::Session;
use sim::patrol::officer::view;
use sim::tick::{
    gangster_drive,
    people::{new_order, PeopleRun, Person, TickData},
    TickState,
};
use sim::world::ObjId;

#[test]
#[ignore = "run alone in release with OPENGOC_ASSET_PACK set to the default independent pack"]
fn independent_witnesses() {
    use sim::city_rules::Witnesses::{Common, Rare, Standard};
    use sim::world::Class;

    let pack = std::env::var_os("OPENGOC_ASSET_PACK").expect("independent pack");
    let g = formats::GameDir::without_executable(std::path::PathBuf::new())
        .with_pack(&pack, true)
        .with_independent(vec![]);
    crate::fixes::init(&[], crate::edition::Edition::Legacy);
    crate::fixes::init_rules(&[], None);
    crate::names::init(&g);
    let starts = formats::tables::Tables::load(&g).unwrap().scenarios;
    assert!(starts.len() >= 7);
    let weeks = std::env::var("WITNESS_WEEKS").map_or(6, |v| v.parse::<u32>().unwrap());
    let (mut assigned, mut solved) = (0, 0);
    for entry in starts {
        crate::crt::with_main(|rng| *rng = Default::default());
        let name = entry.file;
        let mut s = crate::direct_start(&g, &["--new".into(), name.clone()], None).unwrap();
        let w = &s.world;
        let pool = w.obj(w.lists.t22.unwrap()).child_list("type13").len();
        eprintln!("{name} federal pool={pool}");
        // Leave an investigator per gang even with four full teams out.
        assert!(pool >= 4 * (1 + 7 + 1), "{name} pool={pool}");
        let mut gaps = Vec::new();
        for obj in w.objects.iter().filter(|o| o.class == Class::Civilian) {
            let a = obj.data.actor().unwrap();
            for gang in 0..4 {
                gaps.push(i32::from(a.hostility[gang]) - i32::from(a.fear[gang]));
            }
        }
        let counts = [Common, Standard, Rare].map(|rule| {
            gaps.iter().filter(|&&gap| gap > rule.min()).count()
        });
        eprintln!("{name} pairs={} eligible={counts:?}", gaps.len());
        let [common, standard, rare] = counts.map(|count| 100 * count / gaps.len());
        assert!((16..=28).contains(&common), "{name} Common {common}%");
        assert!((2..=8).contains(&standard), "{name} Standard {standard}%");
        assert_eq!(rare, 0, "{name} Rare {rare}%");
        // Match headless play with all gangs on AI and speed held at ten.
        s.close_week_box();
        for i in 0..s.world.gang_bytes() {
            s.world.values.per_player[i] = 1;
        }
        let (mut cases, mut solves) = (0, 0);
        for week in 1..=weeks {
            s.hit_the_streets();
            s.set_speed(10);
            while s.game_over.is_none() && !s.tick() {
                s.set_speed(10);
            }
            let c = &s.last_report.as_ref().unwrap().counts;
            cases += c.detectives_assigned;
            solves += c.detective_solved;
            s.close_week_box();
            crate::save_out::file_bytes(&mut s).unwrap();
            eprintln!("{name} week={week} solves={solves}/{cases}");
            if s.game_over.is_some() {
                break;
            }
        }
        assigned += cases;
        solved += solves;
    }
    eprintln!("total {solved}/{assigned}");
    // A short game can end with very few crimes. Measure the rate across
    // all starts so an early elimination need not produce a solved case.
    assert!(assigned > 0 && (2 * assigned..=25 * assigned).contains(&(100 * solved)));
}

fn foot_patrols(s: &Session) -> std::collections::HashMap<ObjId, sim::behaviour::Pos> {
    let w = &s.world;
    // The sweep squads also have order 14. Only the foot beat list
    // (+0x138) includes the single officers assigned to sites and areas.
    w.obj(w.lists.t21.unwrap())
        .child_list("type12.1")
        .iter()
        .copied()
        .filter_map(|id| {
            let v = view(w, id)?;
            if v.class != 0x12
                || w.obj(id).data.life_state() != Some(0)
                || !w.tile_people.at(v.pos.x, v.pos.y).contains(&id)
            {
                return None;
            }
            let order = Person::load(w, id)?.order?;
            (order.f_10 == 14 && s.tick.map.on_pavement(v.pos)).then_some((id, v.pos))
        })
        .collect()
}

#[test]
#[ignore = "set OPENGOC_ASSET_PACK to a generated independent pack"]
fn independent_weekly_foot_patrols() {
    let pack = std::env::var_os("OPENGOC_ASSET_PACK").expect("independent pack");
    let g = formats::GameDir::without_executable(std::path::PathBuf::new())
        .with_pack(&pack, true)
        .with_independent(vec![]);
    crate::fixes::init(&[], crate::edition::Edition::Legacy);
    crate::fixes::init_rules(&[], None);
    crate::names::init(&g);
    for seed in 1..=3 {
        let mut s = Session::new_city(&g, &Default::default(), &Default::default(), seed).unwrap();
        for week in 1..=3 {
            s.hit_the_streets();
            // Newly assigned detectives start with a queued order.
            for _ in 0..60 {
                s.tick();
            }
            let start = foot_patrols(&s);
            for _ in 0..100 {
                s.tick();
            }
            let end = foot_patrols(&s);
            let walking = end
                .iter()
                .filter(|(id, pos)| start.get(id).is_some_and(|old| old != *pos))
                .count();
            eprintln!(
                "seed {seed} week {week}: {} on foot, {walking} moved",
                start.len()
            );
            // The default pack should show more walking officers than the
            // sixteen car crews, even after off-pavement samples are excluded.
            assert!(walking > 16, "seed {seed} week {week}");
            if week < 3 {
                s.end_week();
                s.close_week_box();
            }
        }
        check_short_patrol(&mut s);
    }
}

// Exercise the actual 0x4CEF70 dispatch with a two-block order, without
// making a synthetic assignment part of the weekly simulation.
fn check_short_patrol(s: &mut Session) {
    let w = &mut s.world;
    let id = (0..w.objects.len())
        .map(|i| ObjId(i as u32))
        .find(|&id| {
            view(w, id).is_some_and(|v| {
                v.class == 0x1c
                    && w.obj(id).data.life_state() == Some(0)
                    && v.pos.x > 0
                    && v.pos.y > 0
            }) && gangster_drive::car(w, id).is_none()
                && w.obj(id).child_list("hoods").is_empty()
        })
        .expect("unmotorised gangster");
    let TickState {
        map,
        anims,
        actions,
        sin,
        stubs,
        next_order_id,
        opts,
        unsaved,
        markers,
        vehicle_anims,
        ..
    } = &mut s.tick;
    let d = TickData {
        map,
        anims,
        actions,
        sin,
        vehicle_anims,
    };
    let mut r = PeopleRun {
        d: &d,
        stubs,
        opts: opts.people,
        next_order_id,
        g_16f0: false,
        unsaved,
        markers,
    };
    let mut p = Person::load(w, id).unwrap();
    let mut order = new_order(r.next_order_id);
    order.f_10 = 14;
    let x = (i32::from(p.body.pos.x) / 5).min(map.blocks_w - 2);
    let y = i32::from(p.body.pos.y) / 5;
    order.grid_28 = sim::plans::galloc(map.blocks_w, map.blocks_h);
    for col in [x, x + 1] {
        sim::plans::gset(&mut order.grid_28, col, y);
    }
    let car = (0..w.objects.len())
        .map(|i| ObjId(i as u32))
        .find(|&i| {
            !w.is_removed(i)
                && w.obj(i).data.vehicle().is_some()
                && w.obj(i)
                    .data
                    .entity()
                    .is_some_and(|e| e.kind == 0xd && e.pos.x >= 0)
        })
        .expect("street car");
    for assigned in [None, Some(car)] {
        sim::patrol::officer::set_link(w, id, "+0x154", assigned);
        for _ in 0..16 {
            p.goals.clear();
            p.order = Some(order.clone());
            sim::tick::order_steps::step(&mut p, w, &mut r);
            let dest = &p.order.as_ref().unwrap().pos_14;
            assert!(sim::plans::gbit(
                &order.grid_28,
                i32::from(dest.x) / 5,
                i32::from(dest.y) / 5
            ));
            let board = p.goals.iter().find(|g| g.kind() == 10).map(|g| g.u32(8));
            assert_eq!(board, assigned.map(sim::tick::people::handle));
        }
    }
}
