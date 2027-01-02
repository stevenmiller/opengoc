// SPDX-License-Identifier: GPL-3.0-or-later
use formats::save::objects::person::CrimeEvent;
use crate::{
    court_week::{court_cases_week, has_case, hood_flags_mut, linked},
    police_week::{custody_add, custody_week_with, event_add_perp, ArrestCase},
    week::{crime_events_week_of, gang_is_ai},
    world::{Class, Link, ObjData, Ref, World},
};

/// #331 (public #35). A manager gives up the shop and moves to HQ. The FBI raid
/// follows his next link there (0x585CB0), where it can also reach the boss.
/// The arrest messages, the newspaper and next week's bars have different inputs.
#[test]
fn fbi_raid_custody_and_newspaper() {
    use super::{business_event, custody_list, fbi_start_arrest_team, release_pos};
    use crate::{
        crime_events::flag84::{ARRESTED, WANTED},
        last_week_report::clear_entries,
        lt_week_start::person_set_pos,
        map::Map,
        message_log::KIND_ARRESTED,
        news,
        patrol::{
            officer::{view, Street},
            steps::{fbi_arrest_at_tile, fbi_raid_tile},
        },
        tick::{
            people::{PeopleRun, TickData},
            TickState,
        },
    };
    use formats::save::report::EntryData;

    let Some(dir) = formats::test_game_dir() else {
        eprintln!("skipped the FBI custody check without installed game data");
        return;
    };
    let (names, _) = formats::names::load(&dir).unwrap();
    let loc = formats::locations::parse_locations(&dir.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
    let heads = formats::heads::parse(&dir.read("Graphics/Interface/640/Heads.dat").unwrap()).unwrap();
    let people = formats::people::parse(&dir.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let assets = crate::world::GameAssets::from_files(&loc, &heads, &people.look_groups, &names);
    let tables = formats::tables::Tables::load(&dir).unwrap();
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let raw = save.raw.clone();
    let mut base = World::from_save(save, tables).with_assets(assets);
    crate::new_game::to_saved_layout(&mut base);
    clear_entries(&mut base);
    let fbi = base.lists.t22.unwrap();
    let boss = base.gangs[0].boss;
    let manager = base.gang(0).child_list("t1c")[0];
    let manager_id = base.obj(manager).game_id.unwrap();
    let at = view(&base, manager).unwrap().pos;
    let home = release_pos(&base, boss).unwrap();
    assert_ne!((at.x, at.y), (home.x, home.y));
    let map = Map::from_world(&base);
    let ObjData::T1C(t) = &mut base.obj_mut(manager).data else { unreachable!() };
    t.base.weapon = 0;
    person_set_pos(&mut base, &map, boss, home);
    for p in [boss, manager] {
        *hood_flags_mut(&mut base.obj_mut(p).data).unwrap() &= !(WANTED | ARRESTED);
    }
    // The business check at 0x4F6220 sends an arrest team on a pending case.
    let case = business_event(&mut base, fbi, 0x3B, at.x, at.y, Some(manager));

    // Stage the first manager arriving after dispatch, then two controls with
    // the manager already there. Only the last boss is wanted and named.
    for (manager_present, boss_wanted) in [(false, false), (true, false), (true, true)] {
        let mut w = base.clone();
        if !manager_present {
            person_set_pos(&mut w, &map, manager, home);
        }
        if boss_wanted {
            event_add_perp(&mut w, case, boss);
            *hood_flags_mut(&mut w.obj_mut(boss).data).unwrap() |= WANTED;
        }
        let team = fbi_start_arrest_team(&mut w, &map, fbi, case).unwrap();
        assert_eq!(team.flagged.contains(&manager), manager_present);
        assert!(!team.flagged.contains(&boss));
        person_set_pos(&mut w, &map, manager, at);
        let mut tick = TickState::new(&w);
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, .. } = &mut tick;
        let data = TickData { map, anims, actions, sin, vehicle_anims };
        let mut run = PeopleRun { d: &data, stubs, opts: Default::default(), next_order_id, g_16f0: false, unsaved, markers };
        let mut leader = run.load(&w, team.leader).unwrap();
        // Enter the last step of the raid directly. No pathfinding or combat.
        fbi_raid_tile(&leader, &mut w, at);
        fbi_arrest_at_tile(&mut leader, &mut w, &mut run, &Street, at);
        run.store(&mut w, &leader);
        let log = &w.message_log.logs[0].lists;
        for p in [manager, boss] {
            assert!(log.iter().flatten().any(|m| m.kind == KIND_ARRESTED && m.who == p));
            assert_ne!(view(&w, p).unwrap().flags_84 & ARRESTED, 0);
        }
        assert_eq!(custody_list(&w, fbi, true), [boss]);
        assert_eq!(w.obj(team.leader).link("+0xB8").and_then(Ref::obj), Some(manager));

        let options = crate::week::WeekOptions { ai_turn: false, ..Default::default() };
        crate::tick::week_turn::end_week(&mut w, &mut tick, &options);
        let check = |w: &World| {
            let boss = w.gangs[0].boss;
            let hood = w.lookup_live(manager_id).unwrap();
            let held = custody_list(w, w.lists.t22.unwrap(), true);
            let paper = news::build(w, Some(&names), 0);
            let ctx = news::Ctx::new(w, Some(&names));
            assert!(w.gang(0).child_list("hoods_a").contains(&hood));
            for (p, arrested, reported) in [(boss, boss_wanted, boss_wanted), (hood, manager_present, true)] {
                assert_eq!(view(w, p).unwrap().flags_84 & ARRESTED != 0, arrested, "arrest flag of {p:?}");
                assert_eq!(held.contains(&p), arrested, "FBI custody of {p:?}");
                let id = w.obj(p).game_id.unwrap();
                let printed = w.game.report.entries.iter().any(|e| matches!(e.data, EntryData::Kind9 { v } if v == id));
                assert_eq!(printed, reported, "arrest report for {p:?}");
                let name = ctx.person_name(p);
                assert_eq!(paper.sections[1].iter().any(|item| item.contains(&name)), reported, "news for {p:?}");
            }
        };
        check(&w);
        let saved = w.game_save(raw.clone());
        let bytes = formats::save::write::write_packed(&formats::save::write_chunks::chunks(&saved)).unwrap();
        let loaded = World::from_save(formats::save::parse(&bytes).unwrap(), w.tables.clone());
        check(&loaded);
    }
}

#[test]
#[ignore = "requires installed first scenario"]
fn arrest_to_court_scope_and_detective_release() {
    let dir = formats::GameDir::locate(&[]).expect("game install");
    let tables = formats::tables::Tables::load(&dir).unwrap();
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let base = World::from_save(save, tables);
    let det = crate::world::ObjId(
        base.objects
            .iter()
            .position(|o| o.class == Class::T12)
            .expect("detective") as u32,
    );

    for mode in [ArrestCase::Off, ArrestCase::Human, ArrestCase::All] {
        for fbi in [false, true] {
            for gang in [0usize, 1] {
                for state in [1u8, 2] {
                    for wanted in [false, true] {
                        for named in [false, true] {
                            let mut w = base.clone();
                            let g = w.gangs[gang].boss;
                            let human = !gang_is_ai(&w, gang);
                            let owner = if fbi { w.lists.t22 } else { w.lists.t21 }.unwrap();
                            let mut h = w
                                .objects
                                .iter()
                                .find(|o| o.class == Class::Hood)
                                .unwrap()
                                .data
                                .clone();
                            h.actor_mut().unwrap().game_id = w.new_game_id();
                            *hood_flags_mut(&mut h).unwrap() =
                                gang as u32 | 128 | if wanted { 64 } else { 0 };
                            let p = w.add_object(Class::Hood, h, Some((g, "hoods_b")));
                            w.obj_mut(p).links.push(Link {
                                field: "+0x74",
                                at: [0; 3],
                                target: Ref::To(g),
                            });
                            let id = w.event_counter + 31;
                            let ev = CrimeEvent {
                                pos: w.obj(g).data.entity().unwrap().pos.clone(),
                                crime_type: 0x12,
                                event_id: id,
                                bits_14a: state,
                                bits_14b: 0,
                                bits_14c: 0,
                                evidence: 101,
                                weeks_left: 5,
                                owner: u32::from(fbi),
                                f_07: 0,
                                room: gang as u8,
                            };
                            let e = w.add_object(
                                Class::CrimeEvent,
                                ObjData::CrimeEvent(Box::new(ev)),
                                Some((owner, "events")),
                            );
                            if named {
                                event_add_perp(&mut w, e, p);
                            }
                            if !fbi && state == 2 {
                                w.obj_mut(det).links.retain(|l| l.field != "+0xC0");
                                w.obj_mut(det).links.push(Link {
                                    field: "+0xC0",
                                    at: [0; 3],
                                    target: Ref::To(e),
                                });
                                w.obj_mut(e).links.push(Link {
                                    field: "+0x2C",
                                    at: [0; 3],
                                    target: Ref::To(det),
                                });
                            }
                            custody_add(&mut w, owner, fbi, p);
                            custody_add(&mut w, owner, fbi, p);
                            assert_eq!(
                                crate::police_week::custody_list(&w, owner, fbi)
                                    .iter()
                                    .filter(|&&q| q == p)
                                    .count(),
                                1
                            );
                            let report = custody_week_with(&mut w, fbi, mode).unwrap();
                            let solved = report.solved_by_arrest;
                            let expected = !fbi
                                && named
                                && state <= 2
                                && (mode == ArrestCase::All || mode == ArrestCase::Human && human);
                            assert_eq!(solved > 0, expected);
                            if !fbi && state == 2 {
                                assert_eq!(linked(&w, det, "+0xC0").contains(&e), !expected);
                            }
                            let flags = w.obj(p).data.hood_base().unwrap().flags;
                            assert_eq!(flags & 128 != 0, named && (expected || wanted));
                            crime_events_week_of(&mut w, fbi).unwrap();
                            let end = match &w.obj(e).data {
                                ObjData::CrimeEvent(d) => d.bits_14a,
                                _ => 0,
                            };
                            let jury = linked(&w, e, "+0x3C").len();
                            court_cases_week(&mut w, false);
                            if expected {
                                assert_eq!((end, jury), (5, 12));
                            }
                            assert_eq!(has_case(&w, id), expected);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn detective_withdrawal_and_iteration_switches_are_independent() {
    use crate::{
        crime_events::{detective_week, CrimeEvent, DetectiveFixes, Person},
        rng::GameRng,
    };
    for (gp1, gp2, kept) in [
        (false, false, vec![2]),
        (true, false, vec![1, 2, 3]),
        (false, true, vec![]),
        (true, true, vec![1, 2, 3]),
    ] {
        let mut e = CrimeEvent::new(18, 1, 0, 3);
        e.state = 2;
        e.investigator = Some(99);
        e.perps.push(0);
        let mut people = vec![Person::default(); 4];
        for i in 1..=3 {
            people[i].hostility[0] = 100;
            people[i].witness = true;
            e.witnesses.push(i);
        }
        let mut rng = GameRng::new(42);
        detective_week(
            &mut e,
            &mut people,
            99,
            12,
            |_| false,
            4,
            &mut rng,
            DetectiveFixes {
                gp1,
                gp2,
                ..Default::default()
            },
        );
        assert_eq!(e.witnesses, kept);
        for i in 1..=3 {
            assert_eq!(people[i].witness, kept.contains(&i));
        }
    }
}
