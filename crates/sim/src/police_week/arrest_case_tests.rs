// SPDX-License-Identifier: GPL-3.0-or-later
//! BUGS.md GL10: an arrested hood named by an open police event brings the event to court (`custody_week_with`).
use super::*;

#[test]
fn arrest_case_decision() {
    use ArrestCase::*;
    // off: never; human: only a human gang's prisoner; all: any gang's; and only a pending (1) or investigated (2) event
    for state in 0..=7u8 {
        let open = matches!(state, 1 | 2);
        assert!(!arrest_case_solves(Off, true, state));
        assert_eq!(arrest_case_solves(Human, true, state), open, "human gang, state {state}");
        assert!(!arrest_case_solves(Human, false, state));
        assert_eq!(arrest_case_solves(All, false, state), open, "computer gang, state {state}");
    }
    // the state word's other bits do not matter
    assert!(arrest_case_solves(All, true, 0x22));
}

fn scene_world() -> World {
    let dir = formats::GameDir::locate(&[]).expect("game installation");
    let tables = formats::tables::Tables::load(&dir).unwrap();
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    World::from_save(save, tables)
}

fn plain_hood(w: &World, g: usize, n: usize) -> ObjId {
    let boss = w.gangs[g].boss;
    // the n-th plain hood of the gang's pool or of its lieutenants' squads (a hood of his own for each case)
    let mut hoods: Vec<ObjId> = w.obj(boss).child_list("hoods_a").to_vec();
    for &lt in w.obj(boss).child_list("t1f_a") {
        hoods.extend(w.obj(lt).child_list("hoods_a").iter().copied());
    }
    hoods.into_iter().filter(|&h| w.obj(h).class == Class::Hood).nth(n).expect("a plain hood")
}

/// A hood of gang slot `g`, arrested and in the police custody list, named by a new pending event.
fn arrest_named_hood(w: &mut World, g: usize, n: usize) -> (ObjId, ObjId) {
    let police = w.lists.t21.expect("police");
    let p = plain_hood(w, g, n);
    if let Some(f) = crate::court_week::hood_flags_mut(&mut w.obj_mut(p).data) {
        *f = (*f & !0x1F & !ce::flag84::WANTED) | g as u32 | ce::flag84::ARRESTED;
    }
    custody_add(w, police, false, p);
    let e = tax_evasion_event(w, police, false, p, 1);
    if let ObjData::CrimeEvent(d) = &mut w.obj_mut(e).data {
        d.bits_14a = ce::state::PENDING;
        d.crime_type = 0x19;
    }
    (p, e)
}

/// A dropped case expires in the same pass in which another case needs its prisoner.
#[test]
fn expiring_case_does_not_release_another_cases_prisoner() {
    let Some(dir) = formats::test_game_dir() else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let mut base = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    let police = base.lists.t21.unwrap();
    let (p, live) = arrest_named_hood(&mut base, 0, 0);
    let expired = tax_evasion_event(&mut base, police, false, p, 1);
    if let ObjData::CrimeEvent(d) = &mut base.obj_mut(expired).data {
        d.bits_14a = ce::state::DROPPED;
        d.weeks_left = 0;
    }
    let both = ce::flag84::WANTED | ce::flag84::ARRESTED;
    for first in [false, true] {
        for fix in [false, true] {
            let mut w = base.clone();
            let events = child_list_mut(&mut w, police, "events");
            events.retain(|&e| e != expired);
            if first { events.insert(0, expired); } else { events.push(expired); }
            let rep = custody_week_with(&mut w, false, ArrestCase::All).unwrap();
            assert_eq!(rep.solved_by_arrest, 1);
            crate::week::crime_events_week(&mut w, police, &mut Default::default(), false, fix, &[]);
            assert!(!w.obj(police).child_list("events").contains(&expired));
            let flags = w.obj(p).data.hood_base().unwrap().flags & both;
            let expected = if fix { both } else if first { ce::flag84::WANTED } else { 0 };
            assert_eq!(flags, expected);
            assert_eq!(state_of(&w, live) == ce::state::IN_COURT, fix || !first);
        }
    }
}

/// A detective dropped one case this week (0x75F940). The prisoner is also
/// named in a raid. Neither the dismissal nor a new trial is a confession.
#[test]
fn gl12_defers_the_raid_partners_wanted_flag_until_testimony() {
    let Some(dir) = formats::test_game_dir() else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let mut base = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    base.values.per_player[0] = 0;
    let police = base.lists.t21.unwrap();
    let (prisoner, raid) = arrest_named_hood(&mut base, 0, 0);
    let dropped = tax_evasion_event(&mut base, police, false, prisoner, 1);
    let raider = plain_hood(&base, 0, 1);
    let killer = plain_hood(&base, 0, 2);
    for (e, p, kind, state) in [
        (raid, raider, 21, ce::state::INVESTIGATING),
        (dropped, killer, 26, ce::state::DROPPED),
    ] {
        *crate::court_week::hood_flags_mut(&mut base.obj_mut(p).data).unwrap() &= !ce::flag84::WANTED;
        event_add_perp(&mut base, e, p);
        let ObjData::CrimeEvent(d) = &mut base.obj_mut(e).data else { unreachable!() };
        d.crime_type = kind;
        d.bits_14a = state;
        if e == dropped {
            d.weeks_left = 1;
        }
    }
    for (mode, gl12) in [
        (ArrestCase::Off, false), (ArrestCase::Off, true),
        (ArrestCase::Human, false), (ArrestCase::Human, true),
    ] {
        let solved = mode != ArrestCase::Off;
        let mut w = base.clone();
        let rep = custody_week_with(&mut w, false, mode).unwrap();
        assert_eq!(rep.solved_by_arrest, u32::from(solved));
        let arrests = if gl12 { rep.arrest_events.as_slice() } else { &[] };
        crate::week::crime_events_week(&mut w, police, &mut Default::default(), false, true, arrests);
        let wanted = |p| w.obj(p).data.hood_base().unwrap().flags & ce::flag84::WANTED != 0;
        assert_eq!(wanted(raider), solved && !gl12);
        assert_eq!(wanted(prisoner), solved);
        assert_eq!(state_of(&w, raid) == ce::state::IN_COURT, solved);
        assert!(!wanted(killer));
        assert_eq!(state_of(&w, dropped), ce::state::DROPPED);
        if solved {
            let ObjData::CrimeEvent(d) = &w.obj(raid).data else { unreachable!() };
            let id = d.event_id;
            crate::court_week::court_cases_week(&mut w, true);
            let cases = crate::court_week::court_cases(&w);
            let (case, _) = cases.iter().find(|(c, _)| c.police && c.event == id).unwrap();
            assert_eq!(case.state, 0, "new trial, before the first interrogation check");
            // No investigator here. First the prisoner holds out, then he talks.
            for (loyalty, expected) in [(u8::MAX, 0), (0, 2)] {
                hood_base_mut(&mut w.obj_mut(prisoner).data).unwrap().loyalty = loyalty;
                crate::court_week::court_cases_week(&mut w, true);
                let cases = crate::court_week::court_cases(&w);
                let (case, _) = cases.iter().find(|(c, _)| c.police && c.event == id).unwrap();
                assert_eq!(case.state, expected);
                let flags = w.obj(raider).data.hood_base().unwrap().flags;
                assert_eq!(flags & ce::flag84::WANTED != 0, !gl12 || expected == 2);
            }
        }
    }
}

fn state_of(w: &World, e: ObjId) -> u8 {
    match &w.obj(e).data {
        ObjData::CrimeEvent(d) => (d.bits_14a & 0x1F) as u8,
        _ => 0xFF,
    }
}

#[test]
#[ignore = "requires the installed Scene1 scenario"]
fn arrest_of_a_named_hood_solves_his_open_event() {
    let mut w = scene_world();
    let police = w.lists.t21.unwrap();
    w.values.per_player[0] = 0; // gang 0 is played by a person
    w.values.per_player[1] = 1; // gang 1 is a computer gang
    let investigation = w.tables.crimes[0x19].investigation;

    // the original: not wanted, so he is let go and the event stays pending
    let (p, e) = arrest_named_hood(&mut w, 0, 0);
    let rep = custody_week_with(&mut w, false, ArrestCase::Off).unwrap();
    assert_eq!((rep.kept, rep.released, rep.solved_by_arrest), (0, 1, 0));
    assert_eq!(state_of(&w, e), ce::state::PENDING);
    assert!(!custody_list(&w, police, false).contains(&p));
    assert_eq!(w.obj(p).data.hood_base().unwrap().flags & ce::flag84::ARRESTED, 0);

    // GL10 for human gangs: the event is solved, he is wanted and stays
    let (p, e) = arrest_named_hood(&mut w, 0, 1);
    let rep = custody_week_with(&mut w, false, ArrestCase::Human).unwrap();
    assert_eq!((rep.kept, rep.solved_by_arrest), (1, 1));
    assert_eq!(state_of(&w, e), ce::state::SOLVED);
    assert!(custody_list(&w, police, false).contains(&p));
    let ObjData::CrimeEvent(d) = &w.obj(e).data else { unreachable!() };
    assert_eq!(d.weeks_left, investigation);
    assert_ne!(w.obj(p).data.hood_base().unwrap().flags & ce::flag84::WANTED, 0);

    // a computer gang's prisoner: only with the scope "all"
    let (q, f) = arrest_named_hood(&mut w, 1, 0);
    custody_week_with(&mut w, false, ArrestCase::Human).unwrap();
    assert_eq!(state_of(&w, f), ce::state::PENDING);
    assert!(!custody_list(&w, police, false).contains(&q));
    let (q, f) = arrest_named_hood(&mut w, 1, 1);
    custody_week_with(&mut w, false, ArrestCase::All).unwrap();
    assert_eq!(state_of(&w, f), ce::state::SOLVED);
    assert!(custody_list(&w, police, false).contains(&q));
}

#[test]
#[ignore = "requires the installed Scene1 scenario"]
fn arrest_case_lets_the_detective_go_and_leaves_solved_events_alone() {
    let mut w = scene_world();
    let police = w.lists.t21.unwrap();
    w.values.per_player[0] = 0;
    let (p, e) = arrest_named_hood(&mut w, 0, 0);
    // an investigated event: the detective's link to it is cut when the arrest solves it
    let pool = *w.obj(police).child_list("type11").first().expect("a pool policeman");
    let det = detective_from_policeman(&mut w, police, pool, "type12.2", |_| {});
    set_link(&mut w, e, "+0x2C", det);
    set_link(&mut w, det, "+0xC0", e);
    if let ObjData::CrimeEvent(d) = &mut w.obj_mut(e).data {
        d.bits_14a = ce::state::INVESTIGATING;
    }
    custody_week_with(&mut w, false, ArrestCase::Human).unwrap();
    assert_eq!(state_of(&w, e), ce::state::SOLVED);
    assert_eq!(link_of(&w, det, "+0xC0"), None);
    assert_eq!(link_of(&w, e, "+0x2C"), None);
    // already solved (4): nothing more happens, he is kept as before
    let rep = custody_week_with(&mut w, false, ArrestCase::Human).unwrap();
    assert_eq!((rep.kept, rep.solved_by_arrest), (1, 0));
    assert!(custody_list(&w, police, false).contains(&p));
}

/// Discussion 15 round 25: the arrest's solve also drops the event's investigator `+0x2C`, as a detective's own
/// solve does when he is dissolved ([`dissolve`]; the original's clean-up 0x724770 drops a set life state). Kept,
/// the link outlived the detective, and the case never took the random detective a solved case gets (0x576B30).
/// With the improvement off nothing is solved and both links stay.
#[test]
fn arrest_solve_drops_the_events_investigator() {
    let Some(dir) = formats::test_game_dir() else { return };
    let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
    let mut base = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
    let police = base.lists.t21.unwrap();
    base.values.per_player[0] = 0;
    let (_, e) = arrest_named_hood(&mut base, 0, 0);
    let pool = *base.obj(police).child_list("type11").first().expect("a pool policeman");
    let det = detective_from_policeman(&mut base, police, pool, "type12.2", |_| {});
    set_link(&mut base, e, "+0x2C", det);
    set_link(&mut base, det, "+0xC0", e);
    if let ObjData::CrimeEvent(d) = &mut base.obj_mut(e).data {
        d.bits_14a = ce::state::INVESTIGATING;
    }
    for (mode, solved) in [(ArrestCase::Off, false), (ArrestCase::Human, true)] {
        let mut w = base.clone();
        custody_week_with(&mut w, false, mode).unwrap();
        assert_eq!(state_of(&w, e) == ce::state::SOLVED, solved, "{mode:?}");
        let links = (link_of(&w, e, "+0x2C"), link_of(&w, det, "+0xC0"));
        assert_eq!(links, if solved { (None, None) } else { (Some(det), Some(e)) }, "{mode:?}");
    }
}
