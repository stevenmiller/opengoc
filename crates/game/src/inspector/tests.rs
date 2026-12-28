// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::{crt, gfx::{Art, Frame}, shell_tests::ui};
use sim::rng::CrtRng;

fn game() -> Option<(formats::GameDir, Art, Session)> {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skip: needs a game install");
        return None;
    };
    crate::names::init(&g);
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    let art = Art::load(&g).unwrap();
    crt::set_main(CrtRng::default());
    let s = Session::new_game(&g, "Scene2.dat").unwrap();
    Some((g, art, s))
}

fn state(s: &Session) -> (Vec<u8>, CrtRng, CrtRng, u32, u32) {
    (crate::save_out::file_bytes_copy(s).unwrap(), s.world.crt, crt::main_of(&s.world), s.world.rng.seed, s.tick.clock.time)
}

#[test]
fn single_player_debug_only() {
    let Some((g, art, mut s)) = game() else { return };
    let mut u = ui(&g, &art, &s, 1);
    assert!(!available(&s, &u));
    u.debug_info = true;
    assert!(available(&s, &u));
    s.share(0, [0, 1]).unwrap();
    assert!(!available(&s, &u));
}

#[test]
fn no_invented_success_and_both_report_kinds() {
    use formats::save::report::{Entry, EntryData};
    let Some((_, _, mut s)) = game() else { return };
    s.hit_the_streets();
    let w = &mut s.world;
    w.game.report.entries.clear();
    let g = crate::rival_view::rivals(w)[0];
    let p = crate::rival_view::gang_plans(w, g);
    let o = p.lts.iter().flat_map(|l| &l.orders).next().unwrap();
    let mut object = sim::tick::gangster_die::report_object(&o.plan.head);
    let serial = object.w_0;
    let lt_id = p.lts.iter().find(|l| !l.orders.is_empty()).unwrap().lt;
    let actor = w.obj(lt_id).data.game_id().unwrap();
    let sim::world::ObjData::T1F(lt) = &mut w.obj_mut(lt_id).data else { unreachable!() };
    lt.plans_b[0].f_50 = 1;
    let before = records::orders(w, true).join("\n");
    assert!(before.contains("No result"));
    for (kind, outcome) in [(7, 1), (0, 0)] {
        w.game.report.entries.push(Entry { kind, v0: actor, data: EntryData::WithList {
            object: object.clone(), v4: outcome, items: vec![[0; 8]; 3], d: 0, e: 0,
        }});
        object.w_0 = serial.wrapping_add(1000);
    }
    let text = records::orders(w, true).join("\n");
    assert!(text.contains("Succeeded") && text.contains("Failed"));
    assert!(text.contains(&format!("#{serial} ")));
    let failed = serial.wrapping_add(1000);
    assert_eq!(text.matches(&format!("#{failed} ")).count(), 1);
    assert!(text.contains("(3 items)"));
}

#[test]
fn both_forces_and_an_open_case_with_witnesses() {
    use sim::world::{ObjData, Ref, Link};
    let Some((_, _, mut s)) = game() else { return };
    let w = &mut s.world;
    let a = w.gangs[1].boss;
    let b = w.gangs[2].boss;
    let name = crate::names::person(w, b).unwrap();
    for owner in [w.lists.t21.unwrap(), w.lists.t22.unwrap()] {
        let e = sim::police_week::raid_event(w, owner, a, 1, 0);
        let ObjData::CrimeEvent(ev) = &mut w.obj_mut(e).data else { unreachable!() };
        ev.bits_14a = sim::crime_events::state::IN_COURT;
        let id = ev.event_id;
        w.obj_mut(e).links.push(Link { field: "+0x1C", at: [0; 3], target: Ref::To(b) });
        w.game.chunk16.push(formats::save::misc::Chunk16Entry { b: [0, 2, u8::from(Some(owner) == w.lists.t21), 0], b8: 0, v4: id });
    }
    let text = records::law(w).join("\n");
    assert!(text.contains("Police") && text.contains("FBI"));
    assert!(text.matches(&name).count() >= 2);
    assert!(text.contains("Court"));
}

#[test]
fn trial_twice_matches_play_and_leaves_the_organiser_alone() {
    let Some((_, _, mut s)) = game() else { return };
    let before = state(&s);
    let cash = s.cash();
    let run = || trial(&s, |_| true).unwrap();
    let a = run();
    let b = run();
    assert_eq!(a, b);
    assert!(trial(&s, |_| false).is_none());
    assert!(before == state(&s));
    s.hit_the_streets();
    while !s.tick() {}
    assert_eq!(a, summary(&s, cash));
}

#[test]
fn repeated_playback_uses_the_positions_actually_seen() {
    let Some((_, art, mut s)) = game() else { return };
    s.hit_the_streets();
    let mut reel = history::Reel::start(&s);
    let before = state(&s);
    let mut f = Frame::new(640, 480);
    reel.draw(&mut f, &art, 0, 0, 0);
    assert!(before == state(&s));
    for _ in 0..1000 {
        s.tick();
        reel.sample(&s.world);
    }
    let before = state(&s);
    let mut page = Screen::open(&s, 3);
    for k in [0x20, 0x27, 0x26, 0x4D, 0x09] { page.playback_key(k); }
    assert_eq!((page.tick, page.playing, page.gang, page.member), (101, false, 1, 0));
    page.playback_key(0x24);
    assert_eq!(page.tick, 0);
    assert_eq!(reel.len(), 1000);
    for t in [0, 500, 1000] {
        reel.draw(&mut f, &art, 0, 0, t);
        let first = f.px.clone();
        reel.draw(&mut f, &art, 1, 0, 0);
        reel.draw(&mut f, &art, 0, 0, t);
        assert!(first == f.px);
    }
    assert!(state(&s) == before);
}
