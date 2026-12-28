// SPDX-License-Identifier: GPL-3.0-or-later
//! Can a player bribe the detective who investigates their gang's crime? (docs/status/bribe-detective.md)
//!
//! Headless checks on a **copy** of an installed saved game (the copy is made in the temp folder and removed again;
//! the install is only read). Without an install (`OPENGOC_GAME_DIR` / `OPENGOC_GAME_EXE`) or without the saved game
//! every test prints "skipped" and returns.
//!
//! What is staged (and what is not): the saved games hold no police event with a witness (docs/BUGS.md GL9), so one
//! civilian who hates the player's gang is made the witness of an investigated event, with the same links and flag
//! `CrimeEvent_add_witness` 0x723AC0 sets. Everything after that runs the port's own code: the lawyer's job card, the
//! lawyer's orders in the real tick loop, the week's end and the detective's weekly.
use super::accountant::AccBtn;
use super::clipboard::{build_lists, ClipBtn};
use super::lawyer::LawBtn;
use super::targets::TargetLists;
use super::*;
use crate::fixes::FixSet;
use crate::gfx::{Art, Frame};
use sim::order_issue as oi;
use sim::world::{Link, Ref};

const SAVE: &str = "Week 12.012";

/// An installed saved game copied into the temp folder and loaded with every fix switch on (GL9 included).
struct Open {
    s: Session,
    dir: std::path::PathBuf,
    g: formats::GameDir,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn open(tag: &str) -> Option<Open> {
    open_with(tag, true)
}

/// [`open`] with every fix switch on; `gl11` false = `--keep-bug GL11` (the original's lawyer lists).
fn open_with(tag: &str, gl11: bool) -> Option<Open> {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: no install (set OPENGOC_GAME_DIR and OPENGOC_GAME_EXE)");
        return None;
    };
    let Some(src) = crate::session::find_save(&g, SAVE) else {
        eprintln!("skipped: the install has no saved game {SAVE}");
        return None;
    };
    let dir = std::env::temp_dir().join(format!("bribe_detective_{}_{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join(SAVE);
    std::fs::copy(&src, &copy).unwrap();
    crate::names::init(&g);
    let mut s = Session::load(&g, copy.to_str().unwrap()).unwrap_or_else(|e| panic!("{SAVE}: {e}"));
    let args: Vec<String> = if gl11 { vec!["x".into()] } else { vec!["x".into(), "--keep-bug".into(), "GL11".into()] };
    let fixes = FixSet::for_game(&args, None);
    assert_eq!(fixes.has("GL11"), gl11);
    s.opts = fixes.week_options();
    s.tick.opts = fixes.tick_options();
    Some(Open { s, dir, g })
}

/// A police event in state 2 (investigated) of the player's gang with its detective.
#[derive(Clone, Copy, Debug)]
struct Case {
    e: ObjId,
    d: ObjId,
    id: u32,
    g: u8,
}

fn pick_case(w: &World, g: u8) -> Option<Case> {
    let police = w.lists.t21?;
    for &e in w.obj(police).child_list("events") {
        if w.is_removed(e) {
            continue;
        }
        let ObjData::CrimeEvent(ev) = &w.obj(e).data else { continue };
        if ev.bits_14a & 0x1F != 2 {
            continue;
        }
        let Some(&d) = sim::court_week::linked(w, e, "+0x2C").first() else { continue };
        let kind = match &w.obj(d).data {
            ObjData::T12(t) => t.base.base.base.route.as_ref().map(|r| r.head.f_10),
            _ => None,
        };
        let back = sim::court_week::linked(w, d, "+0xC0").first() == Some(&e);
        let gang = sim::court_week::linked(w, e, "+0x10")
            .first()
            .and_then(|&p| w.obj(p).data.hood_base().map(|h| (h.flags & 0x1F) as u8));
        if kind == Some(0x21) && back && gang == Some(g) {
            return Some(Case { e, d, id: ev.event_id, g });
        }
    }
    None
}

#[test]
fn investigating_list_ignores_an_old_assignment_bit() {
    let Some(mut o) = open("gu41_mark") else { return };
    let me = o.s.player() as u8;
    let w = &mut o.s.world;
    let c = pick_case(w, me).expect("an active investigation");
    assert!(clipboard::investigating(w, c.d, me, true));
    let ObjData::CrimeEvent(d) = &mut w.obj_mut(c.e).data else { unreachable!() };
    d.bits_14a = sim::crime_events::state::DROPPED;
    assert!(clipboard::investigating(w, c.d, me, false));
    assert!(!clipboard::investigating(w, c.d, me, true));
    w.obj_mut(c.d).links.retain(|l| l.field != "+0xC0");
    assert!(clipboard::investigating(w, c.d, me, false));
    assert!(!clipboard::investigating(w, c.d, me, true));
}

/// GU44: stage one trial on a copied investigation. Sacking its only
/// defendant closes the trial immediately but leaves both counters nonzero.
#[test]
fn sacking_defendant_removes_only_on_case_officials() {
    let Some(mut o) = open("gu44_sack") else { return };
    let me = o.s.player();
    let w = &mut o.s.world;
    let g = w.gangs[me].boss;
    let lt = w.obj(g).child_list("t1f_a")[0];
    let c = pick_case(w, me as u8).expect("an active investigation");
    let (judge, da) = (w.lists.t15[0], w.lists.t16[0]);
    let ObjData::T15(j) = &mut w.obj_mut(judge).data else { unreachable!() };
    j.f_70[4 * me..4 * me + 4].copy_from_slice(&1i32.to_le_bytes());
    let ObjData::T16(d) = &mut w.obj_mut(da).data else { unreachable!() };
    d.f_74[4 * me..4 * me + 4].copy_from_slice(&1i32.to_le_bytes());
    for id in [judge, da] {
        w.obj_mut(id).data.actor_mut().unwrap().bits_24.0[7] |= 1 << me;
    }
    *sim::court_week::hood_flags_mut(&mut w.obj_mut(lt).data).unwrap() |= 0x80;
    let event = w.obj_mut(c.e);
    let ObjData::CrimeEvent(ev) = &mut event.data else { unreachable!() };
    ev.bits_14a = sim::crime_events::state::IN_COURT;
    event.links.retain(|l| !matches!(l.field, "+0x10" | "+0x30" | "+0x34"));
    for (field, id) in [("+0x10", lt), ("+0x30", judge), ("+0x34", da)] {
        event.links.push(Link { field, at: [0; 3], target: Ref::To(id) });
    }
    w.game.chunk16.push(formats::save::misc::Chunk16Entry { b: [1, 2, 1, 0], v4: c.id, b8: 0 });
    let mut clip = clipboard::ClipUi::default();
    clip.visit = Some(std::rc::Rc::new(clipboard::build_raw(&o.s)));
    clip.open(&o.s, None, 0);
    clip.tab = 0;
    clip.sub = 4;
    let check = |clip: &clipboard::ClipUi, on_case: bool| {
        let raw = clip.visit.as_ref().unwrap();
        for (id, all, case, bribed) in [(judge, 3, 4, 35), (da, 5, 6, 37)] {
            let target = oi::Target::Person(id);
            assert!(raw[all].contains(&target));
            assert_eq!(raw[case].contains(&target), on_case);
            assert_eq!(raw[bribed].contains(&target), on_case);
        }
        assert_eq!(clip.list().iter().any(|it| it.target == oi::Target::Person(judge)), on_case);
    };
    clip.refresh_case_officials(&o.s.world, me);
    check(&clip, true);
    assert!(sim::actions::sack(&mut o.s.world, g, lt));
    assert_eq!(o.s.world.game.chunk16.last().unwrap().b[0], 3);
    check(&clip, true); // original cached lists
    clip.refresh_case_officials(&o.s.world, me);
    check(&clip, false);
}

/// A civilian who hates the gang becomes a witness of the event: hostility far above fear (so the GL9 threshold 16
/// and the detective's own withdrawal test both pass), the event's `+0x1C` link, evidence + evidence / 4 and the
/// witness flag `+0x64` bit 16 (`CrimeEvent_add_witness` 0x723AC0). The evidence is set high first so that the
/// detective's solve test (evidence + skill + rand % 50 > 300) holds whatever the draw is.
fn add_witness(w: &mut World, c: &Case) -> ObjId {
    let civ = w
        .lists
        .residents
        .iter()
        .copied()
        .find(|&p| !w.is_removed(p) && w.obj(p).class.type_id() == Some(0x10) && w.obj(p).data.actor().is_some())
        .expect("a civilian");
    let a = w.obj_mut(civ).data.actor_mut().unwrap();
    a.hostility[usize::from(c.g)] = 200;
    a.fear[usize::from(c.g)] = 0;
    let n = sim::court_week::linked(w, c.e, "+0x1C").len() as u32;
    let o = w.obj_mut(c.e);
    o.links.push(Link { field: "+0x1C", at: [n, 0, 0], target: Ref::To(civ) });
    if let ObjData::CrimeEvent(ev) = &mut o.data {
        ev.evidence = 1000;
        ev.evidence += ev.evidence / 4;
    }
    let f = sim::tick::order_chain::flags64(w, civ);
    sim::tick::order_chain::set_flags64(w, civ, f | sim::tick::order_chain::WITNESS);
    civ
}

/// What the world says about the event after a week: its state (`None` = gone), and whether a police court case
/// carries its id.
fn fate(w: &World, id: u32) -> (Option<u8>, bool) {
    let state = sim::court_week::find_event(w, true, id).and_then(|e| match &w.obj(e).data {
        ObjData::CrimeEvent(d) => Some(d.bits_14a & 0x1F),
        _ => None,
    });
    let case = w.game.chunk16.iter().any(|e| e.b[2] != 0 && e.v4 == id);
    (state, case)
}

fn witnesses(w: &World, c: &Case) -> usize {
    sim::court_week::find_event(w, true, c.id).map_or(0, |e| sim::court_week::linked(w, e, "+0x1C").len())
}

/// Ticks to the end of the week and runs the week's turn (the police weekly with the detectives is in it).
/// `after(session, tick)` is called after every tick that did not end the week.
fn run_week(s: &mut Session, mut after: impl FnMut(&mut Session, u32)) -> u32 {
    let mut n = 0;
    loop {
        n += 1;
        if s.tick() {
            return n;
        }
        after(s, n);
        assert!(n < 100_000, "the week did not end");
    }
}

/// The last moments of the week only (the clock moved to just before the end): the lawyer has no time to act.
fn run_week_end(s: &mut Session) {
    s.skip_to_week_end();
    run_week(s, |_, _| {});
}

fn player_lawyer(s: &Session) -> Option<ObjId> {
    super::lawyer::lawyer(s)
}

fn tile_kind(w: &World, (x, y): (i32, i32)) -> Option<u8> {
    w.place_map_shared().tile(x, y).map(|t| t.kind)
}

fn snapshot(s: &Session, law: ObjId, c: &Case, n: u32) {
    let w = &s.world;
    let lp = sim::tick::people::Person::load(w, law);
    let (lx, ly, order) = lp.map_or((0, 0, None), |p| {
        (p.body.pos.x, p.body.pos.y, p.order.as_ref().map(|o| (o.f_10, sim::tick::people::order_flags(o))))
    });
    let pairs = if let ObjData::T1B(a) = &w.obj(law).data { a.pairs.len() } else { 0 };
    let dp = sim::tick::people::Person::load(w, c.d).map_or((-1, -1), |p| (i32::from(p.body.pos.x), i32::from(p.body.pos.y)));
    eprintln!(
        "  tick {n}: lawyer at ({lx},{ly}) order {order:?} pairs {pairs} | detective at {dp:?} kind {:?} payroll bits {:#x} | event {:?} witnesses {}",
        tile_kind(w, dp),
        sim::patrol::officer::bits_90(w, c.d) & 0xFF,
        fate(w, c.id),
        witnesses(w, c)
    );
}

/// The lawyer drops what he is doing, so the next job in his queue starts at once (the week's turn does not do
/// this; the job just waits for the end of his current order).
fn free_lawyer(s: &mut Session, law: ObjId) {
    if let Some(mut p) = sim::tick::people::Person::load(&s.world, law) {
        if let Some(o) = p.order.as_mut() {
            let f = sim::tick::people::order_flags(o);
            sim::tick::people::set_order_flags(o, f | 1);
        }
        p.store(&mut s.world);
    }
}

fn rich(s: &mut Session) {
    let me = s.player();
    sim::week::gang_data_mut(&mut s.world, me).cash = 10_000_000;
}

/// Types of the people of a target list.
fn types(w: &World, list: &[ObjId]) -> Vec<u8> {
    let mut t: Vec<u8> = list.iter().map(|&p| w.obj(p).class.type_id().unwrap_or(0)).collect();
    t.sort_unstable();
    t.dedup();
    t
}

// ---------------------------------------------------------------------------------------------------------------
// 1. What the player can pick and see
// ---------------------------------------------------------------------------------------------------------------

/// The lawyer's Bribe Officials list (target list 0xE of 0x5AB500) holds judges, attorneys, the mayor and the police
/// chief and no policeman or detective: the player cannot pick a detective there. Employ Police (list 0x15) needs
/// no person at all. The People > Police tabs of the clipboard name the detectives who investigate the player's gang
/// (list 9: `+0x90` bit 4 + gang, set when the detective is given the case, 0x51B4B0) and those on the payroll (list 8).
#[test]
fn bribe_detective_what_the_player_can_pick_and_see() {
    // the original's lists: GL11 off (`--keep-bug GL11`)
    let Some(o) = open_with("lists", false) else { return };
    let s = &o.s;
    let me = s.player();
    let c = pick_case(&s.world, me as u8).expect("a case of the player's gang in the saved game");
    let t = TargetLists::build(&s.world, me);
    let ty = types(&s.world, &t.lists[0xE]);
    eprintln!("bribe officials list 0xE: {} people, types {ty:?}", t.lists[0xE].len());
    assert!(!t.lists[0xE].is_empty());
    assert!(ty.iter().all(|x| matches!(x, 0x15 | 0x16 | 0x20 | 0x21)), "{ty:?}");
    assert!(!t.lists[0xE].contains(&c.d), "a detective is not a Bribe Officials target");
    // the hoods' Bribe verb (list 0xD) takes citizens, jurors and reporters, no police either
    let hood = types(&s.world, &t.lists[0xD]);
    eprintln!("hood bribe list 0xD types {hood:?}");
    assert!(!hood.iter().any(|x| matches!(x, 0x11 | 0x12)));
    // the card itself: Orders > Bribe Officials opens the clipboard as the picker (0x5BB0F0), narrowed to list 0xE
    if let Some(law) = player_lawyer(s) {
        crate::org_art::init(&o.g);
        let mut og = Organiser::new();
        og.page = Page::Lawyer;
        og.clip.open = true;
        og.law_card_open(s, law, 0x19);
        let mut rows = Vec::new();
        for m in 0..2 {
            for tg in og.clip.targets_of(m) {
                if let oi::Target::Person(p) = tg {
                    rows.push(p);
                }
            }
        }
        eprintln!("the Bribe Officials picker offers {} people", rows.len());
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|p| t.lists[0xE].contains(p)));
        assert!(!rows.contains(&c.d));
        assert!(!rows.iter().any(|&p| matches!(s.world.obj(p).class.type_id(), Some(0x11 | 0x12))));
    }
    // the clipboard lists
    let lists = build_lists(&s.world, me);
    let has = |k: usize, p: ObjId| lists[k].iter().any(|x| matches!(x, oi::Target::Person(q) if *q == p));
    eprintln!("police {} investigating {} on payroll {}", lists[7].len(), lists[9].len(), lists[8].len());
    assert!(has(7, c.d) && has(9, c.d), "the investigating detective is named under People > Police (the investigating sub-list)");
    assert!(!has(8, c.d), "and is not on the payroll");
    // the bit is the detective's own: +0x90 bit 4 + the gang's index
    assert_ne!(sim::patrol::officer::bits_90(&s.world, c.d) >> (4 + me) & 1, 0);
}

// ---------------------------------------------------------------------------------------------------------------
// 2. The case with a witness: without a bribe it is solved and goes to court
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn bribe_control_witnessed_case_is_solved() {
    let Some(mut o) = open("control") else { return };
    let me = o.s.player();
    let bar = sim::tick::crime_commit::witness_min(&o.s.world, &o.s.tick.opts.people);
    assert!(bar < 0x40, "GL9 on, the save's Standard witnesses: a margin below 64");
    let c = pick_case(&o.s.world, me as u8).expect("a case");
    add_witness(&mut o.s.world, &c);
    assert_eq!(witnesses(&o.s.world, &c), 1);
    run_week_end(&mut o.s);
    let f = fate(&o.s.world, c.id);
    eprintln!("control: event {} -> {f:?}", c.id);
    assert!(matches!(f.0, Some(4..=7)), "solved and on its way to court: {f:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// 3. Route (a): the detective is on the payroll
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn bribe_payroll_detective_drops_the_case() {
    let Some(mut o) = open("payroll") else { return };
    let me = o.s.player();
    let c = pick_case(&o.s.world, me as u8).expect("a case");
    add_witness(&mut o.s.world, &c);
    // the payroll bit `Lawyer_add_bribe` 0x75D3B0 sets (+0x90 bit g)
    let b = sim::patrol::officer::bits_90(&o.s.world, c.d);
    sim::patrol::officer::set_bits_90(&mut o.s.world, c.d, b | 1 << me);
    run_week_end(&mut o.s);
    let f = fate(&o.s.world, c.id);
    eprintln!("payroll: event {} -> {f:?}", c.id);
    assert!(matches!(f.0, None | Some(3)), "dropped: {f:?}");
    assert!(!f.1, "no court case");
}

// ---------------------------------------------------------------------------------------------------------------
// 4. Route (b): the lawyer's Bribe Officials order on the detective
// ---------------------------------------------------------------------------------------------------------------

/// The player's card cannot pick a detective (test 1), but the order itself works on one: the AI's Bribe node issues
/// it (docs/systems/gang_ai.md "Bribe"). The job is given to the player's lawyer with the same call, the week's
/// turn is done for it (`human_turn::lawyer_week`: the job becomes the lawyer's order), and the ticks run. The
/// lawyer walks to the detective's home tile (the police station, a building: the order needs one), the bribe is
/// accepted and the event is dropped by the order, at once, long before the week's end.
#[test]
fn bribe_order_on_the_detective_drops_the_case() {
    let Some(mut o) = open("order") else { return };
    let me = o.s.player();
    let c = pick_case(&o.s.world, me as u8).expect("a case");
    add_witness(&mut o.s.world, &c);
    let law = player_lawyer(&o.s).expect("the player has a lawyer");
    rich(&mut o.s);
    let price = oi::bribe_price(&o.s.world, c.d, me as u8);
    let cash = sim::week::gang_data_mut(&mut o.s.world, me).cash;
    let mut h = oi::lawyer_head(&o.s.world, 0x19, price, None, 0, &mut o.s.tick.next_order_id);
    oi::lawyer_give(&mut o.s.world, law, &mut h, Some(c.d), &mut o.s.tick.next_order_id);
    sim::human_turn::lawyer_week(&mut o.s.world, law);
    free_lawyer(&mut o.s, law);
    snapshot(&o.s, law, &c, 0);
    let mut dropped_at = None;
    let n = run_week(&mut o.s, |s, n| {
        if n % 1000 == 0 {
            snapshot(s, law, &c, n);
        }
        if dropped_at.is_none() && fate(&s.world, c.id).0 == Some(3) {
            dropped_at = Some(n);
            let paid = i64::from(cash) - i64::from(sim::week::gang_data_mut(&mut s.world, me).cash);
            eprintln!("  dropped at tick {n}, the gang paid {paid} (price {price})");
            assert_eq!(paid, i64::from(price), "the price leaves the cash when the official accepts");
        }
    });
    let f = fate(&o.s.world, c.id);
    eprintln!("route b: event {} dropped at tick {dropped_at:?} of {n}; at the week's end {f:?}", c.id);
    let at = dropped_at.expect("the order dropped the event during the week");
    assert!(at < n - 1000, "dropped by the order, not by the week's turn");
    assert!(matches!(f.0, None | Some(3)), "{f:?}");
    assert!(!f.1, "no court case");
}

// ---------------------------------------------------------------------------------------------------------------
// 5. Route (a) as the player does it: the Employ Police card
// ---------------------------------------------------------------------------------------------------------------

/// The player's steps: Orders > Employ Police > the map (a block of the lawyer's own neighbourhood) > Confirm.
/// Staging: the investigating detective is put on a street tile beside the lawyer's start (the investigators of
/// the saved game stand in the police station, a building; the lawyer's search 0x7607C0 / 0x760690 only looks at
/// street tiles, so a detective inside is never found). Then the lawyer's own code runs: the search finds him,
/// `Detective_bribe` 0x74A090 accepts, his event is dropped at once (one of its people is of the gang), the
/// lawyer's payroll gets him (`+0x90` bit g, `Lawyer_add_bribe` 0x75D3B0) and the clipboard's Police on Payroll lists him.
///
/// `friendly`: the detective's hostility 100, fear 50 towards the gang (staged). Not friendly: he is as the saved game
/// has him, hostility far above fear: `Detective_bribe` refuses when hostility - fear is above the lawyer's
/// intelligence (the first test below).
struct EmployRun {
    case: Case,
    me: usize,
    before: (u8, u8),
    after: (u8, u8),
    dropped_at: Option<u32>,
    ticks: u32,
    fate: (Option<u8>, bool),
    mid: Option<(u32, bool, bool)>,
}

fn employ_police_week(tag: &str, friendly: bool) -> Option<EmployRun> {
    let mut o = open(tag)?;
    let me = o.s.player();
    let c = pick_case(&o.s.world, me as u8).expect("a case");
    add_witness(&mut o.s.world, &c);
    if friendly {
        let a = o.s.world.obj_mut(c.d).data.actor_mut().unwrap();
        a.hostility[me] = 100;
        a.fear[me] = 50;
    }
    let law = player_lawyer(&o.s).expect("the player has a lawyer");
    rich(&mut o.s);
    crate::org_art::init(&o.g);
    crate::portrait::init(&o.g);
    let Ok(art) = Art::load(&o.g) else {
        eprintln!("skipped: no UI art");
        return None;
    };
    for j in oi::lawyer_jobs(&o.s.world, law) {
        oi::lawyer_job_remove(&mut o.s.world, law, j.handle);
    }
    // staging: the detective on a street tile within two tiles of the lawyer
    let (lx, ly) = sim::tick::people::Person::load(&o.s.world, law).map(|p| (i32::from(p.body.pos.x), i32::from(p.body.pos.y))).unwrap();
    let map = o.s.world.place_map_shared();
    let spot = (-2..=2)
        .flat_map(|dy| (-2..=2).map(move |dx| (lx + dx, ly + dy)))
        .find(|&(x, y)| map.tile(x, y).is_some_and(|t| t.kind == 0))
        .expect("a street tile near the lawyer");
    eprintln!("lawyer at ({lx},{ly}), the detective goes to the street tile {spot:?}");
    sim::lt_week_start::person_set_pos(&mut o.s.world, &map, c.d, sim::behaviour::Pos { x: spot.0 as i16, y: spot.1 as i16, sx: 0x30, sy: 0x30 });
    // and he stands there for the lawyer's search (his own order would walk him back to the station)
    if let Some(mut p) = sim::tick::people::Person::load(&o.s.world, c.d) {
        p.goals.clear();
        sim::patrol::officer::push_stop(&mut p, 0, 12000);
        p.store(&mut o.s.world);
    }
    {
        let w = &o.s.world;
        let a = w.obj(c.d).data.actor().unwrap();
        let intel = w.obj(law).data.hood_base().map_or(0, |h| h.intelligence);
        eprintln!("detective hostility {} fear {} towards the gang; the lawyer's intelligence {intel}", a.hostility[me], a.fear[me]);
    }
    let before = {
        let a = o.s.world.obj(c.d).data.actor().unwrap();
        (a.hostility[me], a.fear[me])
    };
    // the card
    let mut og = Organiser::new();
    og.page = Page::Lawyer;
    let mut f = Frame::new(800, 600);
    let s = &mut o.s;
    let press = |og: &mut Organiser, s: &mut Session, f: &mut Frame, b: Btn| {
        og.draw(f, &art, s);
        let Some(&(x, y, w, h, _)) = og.buttons.iter().rev().find(|r| r.4 == b) else { panic!("{b:?} not drawn") };
        og.click(s, x + w / 2, y + h / 2);
        og.release(s, x + w / 2, y + h / 2);
    };
    press(&mut og, s, &mut f, Btn::Law(LawBtn::Orders));
    press(&mut og, s, &mut f, Btn::Law(LawBtn::Cat(1)));
    assert!(og.law.card.as_ref().is_some_and(|c| c.class == 0x1A), "the Employ Police card");
    press(&mut og, s, &mut f, Btn::Clip(ClipBtn::Open));
    press(&mut og, s, &mut f, Btn::Clip(ClipBtn::Mode(1)));
    assert!(og.law_map_pick(s, lx, ly), "a block of the map picked");
    press(&mut og, s, &mut f, Btn::Acc(AccBtn::CardConfirm));
    let jobs = oi::lawyer_jobs(&s.world, law);
    assert_eq!(jobs.len(), 1, "{:?}", og.law.card.as_ref().map(|c| &c.msg));
    assert_eq!(jobs[0].kind, 0x26);
    assert!(sim::plans::gbit(&jobs[0].grid, lx / 5, ly / 5));
    // the week's turn turns the job into the lawyer's order; he starts it at once
    sim::human_turn::lawyer_week(&mut s.world, law);
    free_lawyer(s, law);
    snapshot(s, law, &c, 0);
    let mut dropped_at = None;
    // (tick, on the payroll by +0x90 bit g, named by the clipboard's Police on Payroll) when the lawyer's list first has him
    let mut mid: Option<(u32, bool, bool)> = None;
    let n = run_week(s, |s, n| {
        if n % 1000 == 0 && n <= 6000 {
            snapshot(s, law, &c, n);
        }
        if dropped_at.is_none() && fate(&s.world, c.id).0 == Some(3) {
            dropped_at = Some(n);
            snapshot(s, law, &c, n);
        }
        if mid.is_none() {
            let paid = sim::court_week::linked(&s.world, law, "pairs.+4");
            if !paid.is_empty() {
                let lists = build_lists(&s.world, me);
                let on = paid.iter().all(|&p| sim::patrol::officer::bits_90(&s.world, p) >> me & 1 != 0);
                let listed = paid.iter().all(|&p| lists[8].iter().any(|x| matches!(x, oi::Target::Person(q) if *q == p)));
                eprintln!("  tick {n}: the lawyer's bribe list {paid:?} (the detective is {:?}): payroll bit {on}, Police on Payroll {listed}", c.d);
                mid = Some((n, on && paid.contains(&c.d), listed && paid.contains(&c.d)));
            }
        }
    });
    snapshot(s, law, &c, n);
    let fate = fate(&s.world, c.id);
    let a = s.world.obj(c.d).data.actor().unwrap();
    let after = (a.hostility[me], a.fear[me]);
    eprintln!("employ police (friendly {friendly}): event {} dropped at tick {dropped_at:?} of {n}; at the week's end {fate:?}; hostility / fear {before:?} -> {after:?}", c.id);
    // the week's turn dissolves a detective whose event is gone (a new pool policeman is copied from him, 0x519950,
    // and he is retired), so after the week the lawyer's bribe list names the copy: printed, not asserted
    let paid = sim::court_week::linked(&s.world, law, "pairs.+4");
    eprintln!(
        "after the week: the lawyer's bribe list {paid:?}, the detective was {:?} (retired: {}), payroll bits now {:?}",
        c.d,
        s.world.obj(c.d).data.life_state() == Some(3),
        paid.iter().map(|&p| sim::patrol::officer::bits_90(&s.world, p) & 0xF).collect::<Vec<_>>()
    );
    Some(EmployRun { case: c, me, before, after, dropped_at, ticks: n, fate, mid })
}

/// The detective of the saved game hates the gang (hostility 238, fear 16): the lawyer's offer is refused, the
/// event goes on to court and the detective is not on the payroll. The refusal raises his hostility.
#[test]
fn bribe_employ_police_refused_by_a_hostile_detective() {
    let Some(r) = employ_police_week("employ_refused", false) else { return };
    assert!(r.dropped_at.is_none(), "{:?}", r.fate);
    assert!(matches!(r.fate.0, Some(4..=7)) && r.fate.1, "solved and in court as without the order: {:?}", r.fate);
    assert!(r.mid.is_none(), "nobody went on the payroll");
    assert!(r.after.0 > r.before.0 || r.before.0 == 255, "each refusal adds 16 to his hostility: {:?} -> {:?}", r.before, r.after);
    assert!(i32::from(r.before.0) - i32::from(r.before.1) > 197, "refused because hostility - fear is above the lawyer's intelligence");
}

/// A detective whose hostility minus fear is within the lawyer's intelligence: accepted, the event dropped at once,
/// he is on the payroll and Police on Payroll lists him.
#[test]
fn bribe_employ_police_card_puts_the_detective_on_the_payroll() {
    let Some(r) = employ_police_week("employ_accepted", true) else { return };
    let _ = (r.case, r.me);
    assert!(r.dropped_at.is_some_and(|at| at < r.ticks - 1000), "the bribe dropped the event during the week: {:?}", r.fate);
    assert!(matches!(r.fate.0, None | Some(3)) && !r.fate.1);
    let (at, on, listed) = r.mid.expect("the detective went on the lawyer's bribe list during the week");
    assert!(at < r.ticks - 1000);
    assert!(on, "on the gang's payroll (+0x90 bit g)");
    assert!(listed, "Police on Payroll names him");
}

// ---------------------------------------------------------------------------------------------------------------
// 6. GL11 (gameplay improvement): the lawyer's Bribe Officials list offers the detective on the gang's case
// ---------------------------------------------------------------------------------------------------------------

/// The UI of one GL11 run: art, a frame and the organiser on the lawyer page.
struct Ui {
    art: Art,
    f: Frame,
    og: Organiser,
}

fn ui(o: &Open) -> Option<Ui> {
    crate::org_art::init(&o.g);
    crate::portrait::init(&o.g);
    let Ok(art) = Art::load(&o.g) else {
        eprintln!("skipped: no UI art");
        return None;
    };
    let mut og = Organiser::new();
    og.page = Page::Lawyer;
    Some(Ui { art, f: Frame::new(800, 600), og })
}

impl Ui {
    fn press(&mut self, s: &mut Session, b: Btn) {
        self.og.draw(&mut self.f, &self.art, s);
        let Some(&(x, y, w, h, _)) = self.og.buttons.iter().rev().find(|r| r.4 == b) else { panic!("{b:?} not drawn") };
        self.og.click(s, x + w / 2, y + h / 2);
        self.og.release(s, x + w / 2, y + h / 2);
    }

    /// Click row `i` of the clipboard's shown list, scrolled so that it is on the page.
    fn press_row(&mut self, s: &mut Session, i: usize) {
        self.og.clip.top = i.min(self.og.clip.list().len().saturating_sub(self.og.clip.rows()));
        self.press(s, Btn::Clip(ClipBtn::Row(i)));
    }

    /// The clipboard's People > Police tab, on the first sub-tab that lists `d`; the row index, if he is listed.
    fn find_row(&mut self, d: ObjId) -> Option<usize> {
        self.og.clip.click(ClipBtn::Mode(0));
        self.og.clip.click(ClipBtn::Tab(1));
        for k in 0..3 {
            self.og.clip.click(ClipBtn::Sub(k));
            if let Some(i) = self.og.clip.list().iter().position(|it| matches!(it.target, oi::Target::Person(p) if p == d)) {
                return Some(i);
            }
        }
        None
    }
}

/// The saved game's case staged as in the other tests (a witness: it goes to court unless the detective is bribed),
/// the player rich, the lawyer's job list empty.
fn gl11_case(o: &mut Open) -> (Case, ObjId) {
    let me = o.s.player();
    let c = pick_case(&o.s.world, me as u8).expect("a case of the player's gang in the saved game");
    add_witness(&mut o.s.world, &c);
    let law = player_lawyer(&o.s).expect("the player has a lawyer");
    rich(&mut o.s);
    for j in oi::lawyer_jobs(&o.s.world, law) {
        oi::lawyer_job_remove(&mut o.s.world, law, j.handle);
    }
    (c, law)
}

/// GL11 on: list 0xE = the original's list + the detectives on the gang's cases (type 0x12, an event in state 2
/// with a hood of the gang, nobody else); the real Bribe Officials card's picker lists him under People > Police
/// with his name and the case, a click on his row gives the normal card (his name, the price of
/// `Detective_bribe`'s rule 0x74AA20, Confirm ready), Confirm gives the lawyer the order on him. Off: the original's
/// list, no detective in the picker, a click on a detective of the plain clipboard does nothing.
#[test]
fn bribe_gl11_list_picker_and_clicks() {
    let Some(mut on) = open_with("gl11_on", true) else { return };
    let Some(mut off) = open_with("gl11_off", false) else { return };
    let me = on.s.player();
    let (c, law) = gl11_case(&mut on);
    // --- the lists
    let orig = TargetLists::build(&on.s.world, me);
    let with = TargetLists::build_for(&on.s.world, me, true);
    let without = TargetLists::build_for(&on.s.world, me, false);
    assert_eq!(without.lists, orig.lists, "switch off: the original's lists");
    assert!(with.lists[0xE].contains(&c.d));
    let extra: Vec<ObjId> = with.lists[0xE].iter().copied().filter(|p| !orig.lists[0xE].contains(p)).collect();
    eprintln!("list 0xE: original {} people, GL11 adds {} detectives", orig.lists[0xE].len(), extra.len());
    assert!(!extra.is_empty());
    for &d in &extra {
        assert_eq!(on.s.world.obj(d).class.type_id(), Some(0x12));
        let e = sim::tick::lawyer_orders::gang_case_of_detective(&on.s.world, d, me).expect("a case of the gang");
        let ObjData::CrimeEvent(ev) = &on.s.world.obj(e).data else { panic!("expected CrimeEvent data") };
        assert_eq!(ev.bits_14a & 0x1F, 2);
        assert!(sim::gang_ai_handlers2::event_has_gang(&on.s.world, e, me));
    }
    assert!(orig.lists[0xE].iter().all(|p| with.lists[0xE].contains(p)));
    for l in (0..with.lists.len()).filter(|&l| l != 0xE) {
        assert_eq!(with.lists[l], orig.lists[l], "only list 0xE changes");
    }
    // --- the card's picker (the real card, Orders > Bribe Officials)
    let Some(mut u) = ui(&on) else { return };
    let s = &mut on.s;
    u.press(s, Btn::Law(LawBtn::Orders));
    u.press(s, Btn::Law(LawBtn::Cat(0)));
    assert!(u.og.law.card.as_ref().is_some_and(|c| c.class == 0x19 && c.target.is_none()), "the Bribe Officials card");
    u.og.clip.open = true;
    u.og.law_card_open(s, law, 0x19);
    let rows: Vec<ObjId> = u.og.clip.targets_of(0).into_iter().filter_map(|t| if let oi::Target::Person(p) = t { Some(p) } else { None }).collect();
    assert!(rows.contains(&c.d), "the detective is in the Bribe Officials picker");
    let i = u.find_row(c.d).expect("under People > Police");
    let it = u.og.clip.list()[i].clone();
    let crime = super::legal::crime_name(&s.world, me, c.e);
    eprintln!("picker row: {:?} note {:?}", it.text, it.note);
    assert!(!it.note.is_empty() && it.note == crime, "the row names the case: {:?}", it.note);
    assert!(it.shown(&u.art, 4000).contains(&it.text) && it.shown(&u.art, 4000).ends_with(&crime));
    u.press_row(s, i);
    let card = u.og.law.card.clone().expect("the card");
    let price = oi::bribe_price(&s.world, c.d, me as u8);
    eprintln!("the card: target {:?} price {} (rule price {price})", card.target, card.price);
    assert_eq!(card.target, Some(c.d));
    assert_eq!(card.price, price);
    assert!(price > 0);
    let rows = u.og.law_card_rows(&s.world, &card);
    assert_eq!(rows[2], crate::names::person(&s.world, c.d).unwrap_or_default());
    assert_eq!(rows[3], format!("With ${price}"));
    u.press(s, Btn::Acc(AccBtn::CardConfirm));
    let jobs = oi::lawyer_jobs(&s.world, law);
    assert_eq!(jobs.len(), 1, "{:?}", u.og.law.card.as_ref().map(|c| &c.msg));
    assert_eq!(jobs[0].kind, 0x29, "the lawyer's bribe order");
    assert_eq!(sim::court_week::linked(&s.world, law, "items").first(), Some(&c.d), "with the detective as his target");
    // --- the plain clipboard (no card open): a click on the detective opens the card on him
    for j in oi::lawyer_jobs(&s.world, law) {
        oi::lawyer_job_remove(&mut s.world, law, j.handle);
    }
    let Some(mut u) = ui(&on) else { return };
    let s = &mut on.s;
    u.og.clip.open(s, None, 0);
    assert!(u.og.clip.open);
    let i = u.find_row(c.d).expect("under People > Police");
    assert!(u.og.clip.list()[i].note.is_empty(), "the plain clipboard is the original's");
    assert!(u.og.law.card.is_none());
    u.press_row(s, i);
    let card = u.og.law.card.clone().expect("GL11: the click opened the Bribe Officials card");
    assert_eq!((card.class, card.target, card.price), (0x19, Some(c.d), price));
    // --- off: the original's picker and a dead click
    let (c2, law2) = gl11_case(&mut off);
    assert_eq!(c2.d, c.d);
    let Some(mut u) = ui(&off) else { return };
    let s = &mut off.s;
    u.press(s, Btn::Law(LawBtn::Orders));
    u.press(s, Btn::Law(LawBtn::Cat(0)));
    u.og.clip.open = true;
    u.og.law_card_open(s, law2, 0x19);
    let rows: Vec<ObjId> = u.og.clip.targets_of(0).into_iter().filter_map(|t| if let oi::Target::Person(p) = t { Some(p) } else { None }).collect();
    assert!(!rows.is_empty() && !rows.contains(&c.d), "switch off: the picker is the original's");
    assert!(u.og.clip.targets_of(0).iter().all(|t| matches!(t, oi::Target::Person(p) if orig.lists[0xE].contains(p))));
    u.og.law_card_close();
    let Some(mut u) = ui(&off) else { return };
    let s = &mut off.s;
    u.og.clip.open(s, None, 0);
    let i = u.find_row(c.d).expect("under People > Police");
    u.press_row(s, i);
    assert!(u.og.law.card.is_none(), "switch off: a detective on the clipboard does nothing");
}

/// The player's order through the card, then the real ticks: the lawyer goes to the station, the detective accepts
/// (the saved one's attitude is within the lawyer's intelligence + 0x30), the case is dropped long before the week's
/// end and the price leaves the gang's cash. The control without an order goes to court.
#[test]
fn bribe_gl11_accepted_drops_the_case() {
    let Some(mut o) = open_with("gl11_accept", true) else { return };
    let me = o.s.player();
    let (c, law) = gl11_case(&mut o);
    let Some(mut u) = ui(&o) else { return };
    let s = &mut o.s;
    u.press(s, Btn::Law(LawBtn::Orders));
    u.press(s, Btn::Law(LawBtn::Cat(0)));
    u.og.clip.open = true;
    u.og.law_card_open(s, law, 0x19);
    let i = u.find_row(c.d).expect("the detective is in the picker");
    u.press_row(s, i);
    u.press(s, Btn::Acc(AccBtn::CardConfirm));
    assert_eq!(oi::lawyer_jobs(&s.world, law).len(), 1);
    let price = oi::bribe_price(&s.world, c.d, me as u8);
    let cash = sim::week::gang_data_mut(&mut s.world, me).cash;
    let (a, intel) = {
        let w = &s.world;
        let a = w.obj(c.d).data.actor().unwrap();
        (sim::election::attitude(a.hostility[me], a.fear[me]), w.obj(law).data.hood_base().map_or(0, |h| h.intelligence))
    };
    eprintln!("detective attitude {a}, lawyer intelligence {intel} (refused above {})", u32::from(intel) + 0x30);
    assert!(u32::from(a) <= u32::from(intel) + 0x30);
    sim::human_turn::lawyer_week(&mut s.world, law);
    free_lawyer(s, law);
    let mut dropped_at = None;
    let n = run_week(s, |s, n| {
        if dropped_at.is_none() && fate(&s.world, c.id).0 == Some(3) {
            dropped_at = Some(n);
            let paid = i64::from(cash) - i64::from(sim::week::gang_data_mut(&mut s.world, me).cash);
            eprintln!("  dropped at tick {n}, the gang paid {paid} (price {price})");
            assert_eq!(paid, i64::from(price));
        }
    });
    let f = fate(&s.world, c.id);
    eprintln!("GL11 accepted: event {} dropped at tick {dropped_at:?} of {n}; at the week's end {f:?}", c.id);
    assert!(dropped_at.is_some_and(|at| at < n - 1000), "dropped by the order during the week");
    assert!(matches!(f.0, None | Some(3)) && !f.1, "no court case: {f:?}");
}

/// A detective who hates the gang (attitude above the lawyer's intelligence + 0x30): the lawyer is refused as in the
/// original (`Order_bribe_step` 0x75F940: hostility + 0x10, nothing paid), the case goes on to court.
#[test]
fn bribe_gl11_hostile_detective_refuses() {
    let Some(mut o) = open_with("gl11_refuse", true) else { return };
    let me = o.s.player();
    let (c, law) = gl11_case(&mut o);
    {
        let a = o.s.world.obj_mut(c.d).data.actor_mut().unwrap();
        a.hostility[me] = 240;
        a.fear[me] = 0;
    }
    let intel = o.s.world.obj(law).data.hood_base().map_or(0, |h| h.intelligence);
    assert!(u32::from(sim::election::attitude(240, 0)) > u32::from(intel) + 0x30, "hostile beyond the lawyer's reach");
    let Some(mut u) = ui(&o) else { return };
    let s = &mut o.s;
    // he is still offered: the list does not hide a hostile detective, the order is simply refused
    u.press(s, Btn::Law(LawBtn::Orders));
    u.press(s, Btn::Law(LawBtn::Cat(0)));
    u.og.clip.open = true;
    u.og.law_card_open(s, law, 0x19);
    let i = u.find_row(c.d).expect("the detective is in the picker");
    u.press_row(s, i);
    u.press(s, Btn::Acc(AccBtn::CardConfirm));
    assert_eq!(oi::lawyer_jobs(&s.world, law).len(), 1);
    let cash = sim::week::gang_data_mut(&mut s.world, me).cash;
    sim::human_turn::lawyer_week(&mut s.world, law);
    free_lawyer(s, law);
    let mut cash_min = cash;
    let mut first_change = None;
    let n = run_week(s, |s, n| {
        cash_min = cash_min.min(sim::week::gang_data_mut(&mut s.world, me).cash);
        let h = s.world.obj(c.d).data.actor().unwrap().hostility[me];
        if first_change.is_none() && h != 240 {
            first_change = Some((n, h));
        }
    });
    let f = fate(&s.world, c.id);
    let a = s.world.obj(c.d).data.actor().unwrap();
    eprintln!("GL11 refused: event {} at the week's end {f:?} after {n} ticks; hostility {} (was 240); cash {cash} -> min {cash_min}", c.id, a.hostility[me]);
    assert!(matches!(f.0, Some(4..=7)) && f.1, "the case went to court as in the control: {f:?}");
    eprintln!("  hostility first changed at {first_change:?}");
    assert_eq!(first_change.map(|c| c.1), Some(255), "a refusal adds 16 to his hostility (saturating at 255)");
    assert_eq!(cash_min, cash, "nothing was paid");
}
