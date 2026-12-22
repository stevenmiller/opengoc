// SPDX-License-Identifier: GPL-3.0-or-later
use formats::save::objects::person::CrimeEvent;
use crate::{
    court_week::{court_cases_week, has_case, hood_flags_mut, linked},
    police_week::{custody_add, custody_week_with, event_add_perp, ArrestCase},
    week::{crime_events_week_of, gang_is_ai},
    world::{Class, Link, ObjData, Ref, World},
};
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
