// SPDX-License-Identifier: GPL-3.0-or-later
use super::goals::Goal;
use super::order_fight::ASSAULT;
use super::people::{self, PeopleRun, TickData};
use super::{hood_goals, TickState};
use crate::behaviour::Pos;
use crate::patrol::officer;
use crate::street_order;
use crate::world::{Link, ObjData, Ref, World};

const WAIT: u8 = 30;
const RETURN_TO_BASE: u8 = 16;

fn scene() -> Option<(World, TickState)> {
    let Some(dir) = formats::test_game_dir() else {
        eprintln!("skipped street assault test without the installed scenario");
        return None;
    };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let sprites = formats::people::parse(&dir.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
    let w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    let st = TickState::new(&w).with_people_sprites(&sprites);
    Some((w, st))
}

#[test]
fn gc5_street_assault_sends_the_loser_home() {
    let Some((base, state)) = scene() else { return };
    // A step back after a knockdown, a diagonal sidestep and a control where the original already retreats.
    for (seed, offset, fix, returns) in [
        (2, 0, false, false), (2, 0, true, true),
        (3, 8, false, false), (3, 8, true, true),
        (684, 0, false, true), (684, 0, true, true),
    ] {
        let mut w = base.clone();
        w.rng.seed = seed;
        let mut st = state.clone();
        st.opts.people.fix_gc5 = fix;
        let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, opts, .. } = &mut st;
        let d = TickData { map, anims, actions, sin, vehicle_anims };
        let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };

        let attacker = w.obj(w.gangs[0].boss).child_list("t1f_a")[0];
        let victim = w.obj(w.gangs[1].boss).child_list("t1f_a")[0];
        let ObjData::Gang(gang) = &w.obj(w.gangs[1].boss).data else { unreachable!() };
        let home = gang.pos_2d0.clone();
        let mut start = Pos { x: home.x + 3, y: home.y, sx: 0, sy: 0 };
        crate::path::spiral_to_street(map, &mut w.rng, &mut start);

        // Give both unarmed leaders a planned Wait. The winner must resume the very same order.
        let mut jobs = [0; 2];
        for (slot, id) in [attacker, victim].into_iter().enumerate() {
            let h = hood_goals::hood_mut(&mut w.obj_mut(id).data).unwrap();
            h.weapon = 0;
            h.base.intelligence = 120;
            h.skills[1] = if id == attacker { 60 } else { 8 }; // Fists
            h.skills[4] = if id == attacker { 60 } else { 0 }; // Stealth
            h.skills[8] = 0; // Knives
            officer::set_link(&mut w, id, "+0xC0", Some(id));
            let mut p = r.load(&w, id).unwrap();
            p.body.pos = start;
            if id == victim {
                p.body.pos.sx += 8;
                p.body.pos.sy += offset;
            }
            let mut wait = people::new_order(r.next_order_id);
            wait.f_10 = WAIT;
            jobs[slot] = wait.f_04;
            people::set_order_flags(&mut wait, 0x20);
            p.order = Some(wait);
            p.goals.clear();
            officer::push_stop(&mut p, 0, 1000);
            r.store(&mut w, &p);
        }

        let place = w.obj(victim).data.entity().unwrap().pos.clone();
        let order = street_order::template(r.next_order_id, ASSAULT, false, Some(place));
        let given = street_order::give(&mut w, &mut r, true, &[attacker], &order, Some(victim));
        assert_eq!(given.leaders, [attacker]);

        // Isolate the two people and their street-order marker. Run beyond the fight and the walk home.
        let mut fought = false;
        let mut beaten = false;
        let mut sent_home = false;
        for tick in 0..1600 {
            for id in [attacker, victim] {
                let mut p = r.load(&w, id).unwrap();
                people::gangster_tick(&mut p, &mut w, &mut r);
                if id == victim {
                    if let Some(fight) = p.goals.front().filter(|g| g.kind() == 13) {
                        fought = true;
                        beaten |= fight.u32(0x10) & 0x3C00 == 0;
                    }
                    if let Some(o) = p.order.as_ref().filter(|o| o.f_10 == RETURN_TO_BASE) {
                        assert_eq!(o.pos_14, home);
                        assert!(beaten, "the loser still had fight health");
                        sent_home = true;
                    }
                }
                r.store(&mut w, &p);
            }
            r.markers.tick_all(&mut w, r.stubs, r.next_order_id, tick as u8);
        }
        let winner = r.load(&w, attacker).unwrap();
        let loser = r.load(&w, victim).unwrap();
        assert!(r.stubs.0.is_empty(), "{:?}", r.stubs);
        assert!(fought, "no street fight for seed {seed}");
        assert_eq!((winner.body.life, loser.body.life), (0, 0));
        assert_eq!(winner.order.map(|o| (o.f_10, o.f_04)), Some((WAIT, jobs[0])));
        assert_eq!(sent_home, returns, "seed {seed}, GC5 {fix}");
        if returns {
            assert_eq!((loser.body.pos.x, loser.body.pos.y), (home.x, home.y));
            assert!(loser.order.is_none());
        } else {
            assert_eq!(loser.order.map(|o| (o.f_10, o.f_04)), Some((WAIT, jobs[1])));
            assert!(loser.goals.front().is_some_and(|g| g.kind() == 1));
        }
    }
}

#[test]
fn gc5_waits_for_a_squad_defeat_and_preserves_other_assignments() {
    use formats::save::objects::person::{Route, Type1FSlot, HOURS};
    let Some((mut w, mut st)) = scene() else { return };
    let TickState { map, anims, actions, sin, vehicle_anims, stubs, next_order_id, unsaved, markers, opts, .. } = &mut st;
    let d = TickData { map, anims, actions, sin, vehicle_anims };
    let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
    r.opts.fix_gc5 = true;
    let a = w.obj(w.gangs[0].boss).child_list("t1f_a");
    let (attacker, partner) = (a[0], a[1]);
    let b = w.obj(w.gangs[1].boss).child_list("t1f_a");
    let (victim, member, uninvolved) = (b[0], b[1], b[2]);
    street_order::join_squad(&mut w, partner, attacker);
    street_order::join_squad(&mut w, member, victim);

    // Two simultaneous duels. The leader falls first, while his partner is still fighting.
    for (id, boss, target) in [(attacker, attacker, victim), (partner, attacker, member), (victim, victim, attacker), (member, victim, partner)] {
        officer::set_link(&mut w, id, "+0xC0", Some(boss));
        let mut p = r.load(&w, id).unwrap();
        let mut job = people::new_order(r.next_order_id);
        job.f_10 = if boss == attacker { ASSAULT } else { WAIT };
        if boss == attacker {
            people::set_order_flags(&mut job, super::order_steps::with_phase(0, 2));
            officer::set_link(&mut w, id, "route.+0x1C", Some(victim));
        }
        p.order = Some(job.clone());
        let mut fight = Goal::new(13);
        fight.set_u32(8, people::handle(target));
        fight.b[0xC] = if boss == attacker { 2 } else { 5 };
        if id == victim {
            fight.set_u32(0x10, 0);
        }
        p.goals = [fight].into();
        r.store(&mut w, &p);
        if boss == victim {
            people::hood_base_mut(&mut w.obj_mut(id).data).unwrap().routes.push(Route { head: job, steps: vec![] });
            officer::set_link(&mut w, id, "routes_88.+0x1C", Some(attacker));
        }
    }
    let pos = w.obj(victim).data.entity().unwrap().pos.clone();
    let lt = w.obj_mut(victim);
    let ObjData::T1F(l) = &mut lt.data else { unreachable!() };
    l.slots = vec![Type1FSlot { hours: vec![None; HOURS], f_08: None, f_0c: 1, pos }; 3];
    lt.links.retain(|x| !x.field.starts_with("slots."));
    for (i, id) in [victim, uninvolved, member].into_iter().enumerate() {
        lt.links.push(Link { field: "slots.+0", at: [i as u32, 0, 0], target: Ref::To(id) });
    }
    let mut down = r.load(&w, victim).unwrap();
    // A kidnapping uses the same melee animation. An assault on someone else is unrelated too.
    let mut a = r.load(&w, attacker).unwrap();
    a.order.as_mut().unwrap().f_10 = 20;
    r.store(&mut w, &a);
    assert!(!super::melee::assault_tick(&mut down, &mut w, &mut r));
    a.order.as_mut().unwrap().f_10 = ASSAULT;
    r.store(&mut w, &a);
    officer::set_link(&mut w, attacker, "route.+0x1C", Some(uninvolved));
    assert!(!super::melee::assault_tick(&mut down, &mut w, &mut r));
    officer::set_link(&mut w, attacker, "route.+0x1C", Some(victim));
    // A watch waiting on an external signal is not a combat step.
    let mut watch = Goal::new(12);
    watch.b[0xA] = 1;
    a.goals.push_front(watch);
    r.store(&mut w, &a);
    assert!(!super::melee::assault_tick(&mut down, &mut w, &mut r));
    a.goals.pop_front();
    r.store(&mut w, &a);
    assert!(super::melee::assault_tick(&mut down, &mut w, &mut r));
    assert_eq!(down.order.as_ref().unwrap().f_10, WAIT);
    assert_eq!(down.goals[0].kind(), 13);
    r.store(&mut w, &down);
    // Only the beaten participants leave the shared street marker.
    let k = r.markers.list.len();
    r.markers.list.push(super::arrest_marker::Marker {
        squad: Some(Box::default()), people: vec![victim, uninvolved], ..Default::default()
    });
    r.markers.at_68.insert(victim, k);
    *street_order::b150(&mut w.obj_mut(victim).data).unwrap() |= 4;

    let mut last = r.load(&w, member).unwrap();
    last.goals[0].set_u32(0x10, 0);
    assert!(super::melee::assault_tick(&mut last, &mut w, &mut r));
    r.store(&mut w, &last);
    for id in [victim, member] {
        assert_eq!(r.load(&w, id).unwrap().order.unwrap().f_10, RETURN_TO_BASE);
        assert!(w.obj(id).data.hood_base().unwrap().routes.is_empty());
        assert!(!w.obj(id).links.iter().any(|l| l.field.starts_with("routes_88.")));
    }
    let ObjData::T1F(l) = &w.obj(victim).data else { unreachable!() };
    assert_eq!(l.slots.len(), 1);
    assert_eq!(officer::link_obj(&w, victim, "slots.+0"), Some(uninvolved));
    assert_eq!(w.obj(victim).child_list("hoods"), &[member]);
    assert_eq!(r.markers.list[k].people, [uninvolved]);
    assert!(!r.markers.at_68.contains_key(&victim));
    assert_eq!(*street_order::b150(&mut w.obj_mut(victim).data).unwrap() & 0xC, 0);
    crate::order_run::reschedule(&mut w, victim, r.next_order_id, &mut Default::default());
    assert_eq!(r.load(&w, victim).unwrap().order.unwrap().f_10, RETURN_TO_BASE);
    assert!(r.stubs.0.is_empty(), "{:?}", r.stubs);
}
