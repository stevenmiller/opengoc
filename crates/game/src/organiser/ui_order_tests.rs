// SPDX-License-Identifier: GPL-3.0-or-later
//! Installed-data input-path audit. No window, save output, or screenshot is created.
use super::*;
use super::orders::OrdBtn;
use super::reports::{RepBtn, VERB_KINDS};
use super::clipboard::ClipBtn;
use crate::gfx::{Art, Frame};
use sim::order_issue as oi;
use sim::resources as res;

fn scenario_with_lawyer(g: &formats::GameDir) -> Session {
    let tables = formats::tables::Tables::load(g).unwrap();
    tables.scenarios.iter().find_map(|sc| {
        let s = Session::new_game(g, &sc.file).ok()?;
        lawyer::lawyer(&s).map(|_| s)
    }).expect("a scenario with a lawyer")
}

#[test]
fn lawyer_tab_keeps_the_open_city_plan() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped lawyer navigation test without scenario data");
        return;
    };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = scenario_with_lawyer(&g);
    let mut o = Organiser::new();
    o.page = Page::Lieutenants;
    o.set_right(2);
    let mut f = Frame::new(800, 600);
    o.draw(&mut f, &art, &s);
    let before = o.acc.view.expect("right-hand plan");
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Nav(2)));
    o.draw(&mut f, &art, &s);
    assert_eq!(o.page, Page::Lawyer);
    assert_eq!(o.law.right, lawyer::RIGHT_MAP);
    let after = o.acc.view.expect("plan still open");
    assert_eq!((after.sx, after.sy), (before.sx, before.sy));

    // From the rooftop the same tab opens a plan instead of showing plain paper.
    let mut o = Organiser::new();
    o.page = Page::Lieutenants;
    o.set_right(4);
    o.draw(&mut f, &art, &s);
    assert!(o.acc.view.is_none());
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Nav(2)));
    o.draw(&mut f, &art, &s);
    assert_eq!((o.page, o.law.right), (Page::Lawyer, lawyer::RIGHT_MAP));
    assert!(o.acc.view.is_some());
}

/// Discussion 15 (issue #98) item 3: reporters (types 0x23 and their people 0x19) at tick 0 of every starting
/// scenario and of new random cities: life state, removal, the graveyard, a tile, the Kill list.
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn discussion15_reporter_tick0_audit() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let tables = formats::tables::Tables::load(&g).unwrap();
    let mut starts: Vec<(String, Session)> = tables.scenarios.iter().map(|sc| (sc.file.clone(), Session::new_game(&g, &sc.file).unwrap())).collect();
    for seed in 1..=8 {
        let city = Session::new_city(&g, &crate::setup::Setup::default(), &crate::setup::Leader::default(), seed).unwrap();
        starts.push((format!("new city seed {seed}"), city));
    }
    for (name, s) in &starts {
        let w = &s.world;
        let kill = super::targets::TargetLists::build(w, s.player()).lists[0x14].clone();
        let (mut rep, mut odd, mut off_map) = (0, 0, 0);
        for (i, o) in w.objects.iter().enumerate() {
            if !matches!(o.class, Class::T19 | Class::T23) {
                continue;
            }
            rep += 1;
            let id = ObjId(i as u32);
            let st = o.data.life_state();
            let grave = w.lists.graveyard.contains(&id);
            let tile = w.tile_people.tile_of(id);
            off_map += usize::from(tile.is_none());
            if st != Some(0) || w.is_removed(id) || grave {
                odd += 1;
                eprintln!("  {id:?} {:?} life={st:?} removed={} grave={grave} tile={tile:?} in_kill_list={}", o.class, w.is_removed(id), kill.contains(&id));
            }
        }
        let kr = kill.iter().filter(|&&k| matches!(w.obj(k).class, Class::T19 | Class::T23)).count();
        eprintln!("{name}: reporter-class objects {rep}, not alive/removed {odd}, off the tile lists {off_map}, reporters in the Kill list {kr}");
        assert_eq!((rep, odd, off_map, kr), (36, 0, 0, 36), "{name}: every reporter and reporter's person is alive, on a tile, and a valid Kill target");
    }
}

/// Discussion 15 (issue #98) item 3: a reporter (type 0x23) or a reporter's person (0x19) who dies the way the
/// engine kills a civilian (`civilian_die_tick`: life state 2, off the tile's entity list, onto its body list) is
/// no longer in the Kill list a new organiser visit builds (`Org_build_target_lists` 0x5AB500 reads the entity list).
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn discussion15_dead_reporter_is_not_a_kill_target() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let me = s.player();
    let before = super::targets::TargetLists::build(&s.world, me).lists[0x14].clone();
    let of = |class: Class| before.iter().copied().find(|&p| s.world.obj(p).class == class).expect("a reporter-class target");
    let (leader, person) = (of(Class::T23), of(Class::T19));
    for victim in [leader, person] {
        let e = s.world.obj(victim).data.entity().unwrap();
        let (x, y) = (e.pos.x, e.pos.y);
        s.world.obj_mut(victim).data.actor_mut().unwrap().bits_24b = 2;
        s.world.lay_body(victim, x, y);
    }
    let after = super::targets::TargetLists::build(&s.world, me).lists[0x14].clone();
    assert!(!after.contains(&leader) && !after.contains(&person), "a dead reporter is not offered");
    assert_eq!(after.len(), before.len() - 2, "nobody else drops out");
}

/// Discussion 15 (issue #98) item 3: a Kill-person order on a reporter, from the player's lieutenant, one week of
/// ticks, the reporters' life states and the player's message log printed. `D15_SCENES` picks scenarios (default
/// Scene1.dat), `D15_NATURAL=1` skips the order (natural reporter deaths only).
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn discussion15_reporter_kill_order_log() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let scenes = std::env::var("D15_SCENES").unwrap_or_else(|_| "Scene1.dat".into());
    for file in scenes.split(',') {
        let mut s = Session::new_game(&g, file).unwrap();
        let gang = player_gang(&s);
        let me = s.player();
        let lts: Vec<ObjId> = ["t1f_a", "t1f_b"].iter().flat_map(|l| s.world.obj(gang).child_list(l).iter().copied()).collect();
        let reps: Vec<ObjId> = (0..s.world.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| matches!(s.world.obj(id).class, Class::T19 | Class::T23) && !s.world.is_removed(id))
            .collect();
        eprintln!("{file}: player gang slot {me}, {} lieutenants, {} reporter-class objects", lts.len(), reps.len());
        if std::env::var_os("D15_NATURAL").is_none() {
            let cand = oi::candidates(&s.world, gang, 26, usize::MAX);
            let tl = super::targets::TargetLists::build(&s.world, me);
            for (k, &lt) in lts.iter().take(3).enumerate() {
                let Some(&r) = tl.lists[0x14].iter().filter(|&&x| matches!(s.world.obj(x).class, Class::T23)).nth(k) else { continue };
                eprintln!("  order {k}: lieutenant {lt:?} kills reporter {r:?} (in rivals-only fallback list: {})", cand.contains(&oi::Target::Person(r)));
                let card = oi::card(26, Some(oi::Target::Person(r)), 0, 0, 2, 0);
                sim::week::gang_data_mut(&mut s.world, me).cash = 10_000_000;
                let mut given = None;
                for k in 0..6 {
                    for _ in 0..3 {
                        let _ = res::buy_weapon(&mut s.world, gang, lt, k);
                    }
                    let mut serial = s.world.order_serial;
                    let gv = oi::issue(&mut s.world, gang, lt, &card, &mut serial);
                    s.world.order_serial = serial;
                    let ok = matches!(gv, sim::plans::world::Given::Added { .. });
                    given = Some((k, gv));
                    if ok { break; }
                }
                eprintln!("  given (weapon kind, result): {given:?}");
            }
        }
        s.hit_the_streets();
        let mut last: std::collections::BTreeMap<u32, Option<u8>> = reps.iter().map(|r| (r.0, s.world.obj(*r).data.life_state())).collect();
        let mut seen_msgs = 0usize;
        for tick in 0..24_000u32 {
            if s.tick() { eprintln!("  week ended at tick {tick}"); break; }
            for &r in &reps {
                let st = if s.world.is_removed(r) { Some(99) } else { s.world.obj(r).data.life_state() };
                if last[&r.0] != st {
                    let e = s.world.obj(r).data.entity();
                    eprintln!("  tick {tick}: reporter {r:?} {:?} life {:?} -> {st:?} at {:?}", s.world.obj(r).class, last[&r.0], e.map(|e| (e.pos.x, e.pos.y)));
                    last.insert(r.0, st);
                }
            }
            let msgs: Vec<_> = s.world.message_log.logs[me].lists.iter().flatten().cloned().collect();
            if msgs.len() != seen_msgs {
                for m in msgs.iter().skip(seen_msgs.min(msgs.len())) {
                    let who = m.who;
                    eprintln!("  tick {tick}: log kind {} who {who:?} ({:?}) seen {:?}", m.kind, s.world.obj(who).class, m.seen);
                }
                seen_msgs = msgs.len();
            }
        }
    }
}

/// BUGS.md GU30: the Kill card's picker names a rival hood's role. The player knows every rival lieutenant,
/// gangster and hood of a new Scene1 game; the card (order 26) opens with the switch on and off.
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn kill_card_names_rival_roles() {
    use sim::world::ObjData;
    let g = formats::test_game_dir().expect("copied installation");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let me = s.player();
    for i in 0..s.world.objects.len() {
        let id = ObjId(i as u32);
        if s.world.is_removed(id) {
            continue;
        }
        let f = match &mut s.world.obj_mut(id).data {
            ObjData::T1F(p) => &mut p.base.base.base.flags,
            ObjData::T1C(p) => &mut p.base.base.flags,
            ObjData::Hood(p) => &mut p.base.flags,
            _ => continue,
        };
        if usize::try_from(*f & 0x1F).is_ok_and(|gang| gang != me && gang < 4) {
            *f |= 1 << (8 + me);
        }
    }
    let kill = super::targets::TargetLists::build(&s.world, me).lists[0x14].clone();
    let class = |p: ObjId| s.world.obj(p).class;
    let lieutenants: Vec<ObjId> = kill.iter().copied().filter(|&p| class(p) == Class::T1F).collect();
    let gangsters: Vec<ObjId> = kill.iter().copied().filter(|&p| matches!(class(p), Class::T1C | Class::Hood)).collect();
    eprintln!("GU30: kill list {} targets, {} lieutenants, {} gangsters / hoods", kill.len(), lieutenants.len(), gangsters.len());
    assert!(!lieutenants.is_empty() && !gangsters.is_empty(), "the fixture must offer both roles");
    let mut shown = Vec::new();
    for on in [true, false] {
        let mut o = Organiser::new();
        o.kill_roles = on;
        o.card_open(&s, 26, None);
        let rows = o.clip.people_rows();
        assert!(!rows.is_empty(), "the Kill card's picker has rows");
        let mut labelled = 0;
        for it in &rows {
            let oi::Target::Person(p) = it.target else { continue };
            // the game's own person descriptors (exe 0x79CB14 / 0x79CAE8 / 0x79CAF8)
            let want = match class(p) {
                Class::T1F if on => formats::tables::ui_text::exe(0x79CB14),
                Class::T1C if on => formats::tables::ui_text::exe(0x79CAE8),
                Class::Hood if on => formats::tables::ui_text::exe(0x79CAF8),
                _ => "",
            };
            assert_eq!(it.note, want, "row {:?} of {:?}", it.text, class(p));
            labelled += usize::from(!it.note.is_empty());
        }
        assert_eq!(labelled > 0, on, "labelled rows with the switch {on}");
        shown.push(rows.iter().map(|it| (it.target, it.text.clone(), it.key.clone())).collect::<Vec<_>>());
        if on {
            let art = Art::load(&g).unwrap();
            let it = rows.iter().find(|it| !it.note.is_empty()).unwrap();
            assert!(it.shown(&art, 4000).ends_with(&format!(" - {}", it.note)));
        }
    }
    assert_eq!(shown[0], shown[1], "the rows, their order and their search keys do not change");
    // a dead rival gets no label
    let mut w = s.world.clone();
    let dead = lieutenants[0];
    assert_eq!(super::clipboard::kill_role(&w, dead), Some(formats::tables::ui_text::exe(0x79CB14)));
    w.obj_mut(dead).data.actor_mut().unwrap().bits_24b = 2;
    assert_eq!(super::clipboard::kill_role(&w, dead), None);
}

/// Discussion 15 (issue #98), the corrected item 3: the player's hood, sent to kill a reporter, dies at the newspaper
/// office. A Kill order (kind 26, `D15_MEN` men, default 3) from the player's first lieutenant on the reporter
/// leader number `D15_K` (default 0; `D15_TARGET=person` takes one of his people instead); `D15_WEEKS` weeks (default 2).
/// Printed: the tick each ordered member first stands within 3 tiles of the target, and for every member of the
/// player's gang who dies: tick, place, tile kind, his order, goal, and everyone within 3 tiles (class, gang, life,
/// action). The player's message log lines of the kinds 0 (under attack), 1 (dead) and 2 (fight).
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn discussion15_attacker_dies_log() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let scene = std::env::var("D15_SCENE").unwrap_or_else(|_| "Scene1.dat".into());
    let k_env: Option<usize> = std::env::var("D15_K").ok().and_then(|v| v.parse().ok());
    let men: u8 = std::env::var("D15_MEN").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    let weeks: u32 = std::env::var("D15_WEEKS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    let mut s = Session::new_game(&g, &scene).unwrap();
    let me = s.player();
    let gang = player_gang(&s);
    let lt = s.world.obj(gang).child_list("t1f_a")[0];
    let leaders: Vec<ObjId> = s.world.lists.t23.clone();
    let lt_at = s.world.obj(lt).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y))).unwrap();
    let dist = |w: &World, r: ObjId| w.obj(r).data.entity().map_or(i32::MAX, |e| (i32::from(e.pos.x) - lt_at.0).abs().max((i32::from(e.pos.y) - lt_at.1).abs()));
    eprintln!("reporter leaders and their distance to the lieutenant at {lt_at:?}: {:?}", leaders.iter().map(|&r| (r, dist(&s.world, r))).collect::<Vec<_>>());
    let leader = match k_env {
        Some(k) => leaders[k.min(leaders.len() - 1)],
        None => *leaders.iter().min_by_key(|&&r| dist(&s.world, r)).unwrap(),
    };
    let target = if std::env::var("D15_TARGET").as_deref() == Ok("person") { s.world.obj(leader).child_list("members")[0] } else { leader };
    let tpos = |w: &World| w.obj(target).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y)));
    eprintln!("{scene}: lieutenant {lt:?} kills {:?} {target:?} at {:?}, {men} men", s.world.obj(target).class, tpos(&s.world));
    let block7 = tpos(&s.world).map(|(x, y)| s.world.game.city.blocks[(y / 5) as usize * s.world.game.city.blocks_w as usize + (x / 5) as usize].v_64);
    eprintln!("  target block v_64 {block7:?}");
    sim::week::gang_data_mut(&mut s.world, me).cash = 10_000_000;
    let card = oi::card(26, Some(oi::Target::Person(target)), 0, 0, men, 0);
    let mut given = None;
    for wk in 0..6 {
        for _ in 0..3 {
            let _ = res::buy_weapon(&mut s.world, gang, lt, wk);
        }
        let mut serial = s.world.order_serial;
        let gv = oi::issue(&mut s.world, gang, lt, &card, &mut serial);
        s.world.order_serial = serial;
        let ok = matches!(gv, sim::plans::world::Given::Added { .. });
        given = Some((wk, gv));
        if ok {
            break;
        }
    }
    eprintln!("  given (weapon kind, result): {given:?}");
    let members = |w: &World| -> Vec<ObjId> {
        (0..w.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&id| !w.is_removed(id) && w.obj(id).class != Class::Gang && w.obj(id).data.hood_base().is_some_and(|h| (h.flags & 0x1F) as usize == me))
            .collect()
    };
    let mut seen_msgs = 0usize;
    for wk in 1..=weeks {
        s.close_week_box();
        if wk > 1 {
            let mut serial = s.world.order_serial;
            let gv = oi::issue(&mut s.world, gang, lt, &card, &mut serial);
            s.world.order_serial = serial;
            eprintln!("  week {wk}: order given again: {gv:?}");
        }
        s.hit_the_streets();
        let mut life: std::collections::BTreeMap<u32, Option<u8>> = members(&s.world).iter().map(|m| (m.0, s.world.obj(*m).data.life_state())).collect();
        let mut near: std::collections::BTreeSet<u32> = Default::default();
        for tick in 0..24_000u32 {
            if s.tick() {
                eprintln!("  week {wk} ended at tick {tick}");
                break;
            }
            let tp = tpos(&s.world);
            if tick % 1000 == 0 {
                let mut line = Vec::new();
                for m in members(&s.world) {
                    let Some(pp) = sim::tick::people::Person::load(&s.world, m) else { continue };
                    let ok = pp.order.as_ref().map(|o| o.f_10);
                    if matches!(ok, Some(0x1A | 0x18)) || m == lt {
                        let d = tp.map(|t| (t.0 - i32::from(pp.body.pos.x)).abs().max((t.1 - i32::from(pp.body.pos.y)).abs()));
                        line.push(format!("{m:?}:{:?} order {ok:?} goal {:?} at ({},{}) dist {d:?}", s.world.obj(m).class, pp.goals.front().map(|g| g.kind()), pp.body.pos.x, pp.body.pos.y));
                    }
                }
                eprintln!("  week {wk} tick {tick}: target at {tp:?} {line:?}");
            }
            for m in members(&s.world) {
                let st = s.world.obj(m).data.life_state();
                let e = s.world.obj(m).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y)));
                if let (Some(t), Some(p)) = (tp, e) {
                    if (t.0 - p.0).abs().max((t.1 - p.1).abs()) <= 3 && near.insert(m.0) {
                        eprintln!("  week {wk} tick {tick}: {m:?} {:?} within 3 tiles of the target at {p:?} (target {t:?})", s.world.obj(m).class);
                    }
                }
                if life.get(&m.0) != Some(&st) {
                    eprintln!("  week {wk} tick {tick}: {m:?} {:?} life {:?} -> {st:?} at {e:?}", s.world.obj(m).class, life.get(&m.0).copied().flatten());
                    if let Some(p) = e {
                        if let Some(pp) = sim::tick::people::Person::load(&s.world, m) {
                            eprintln!("    order {:?} goal {:?} action {} tile_kind {:#x}", pp.order.as_ref().map(|o| o.f_10), pp.goals.front().map(|g| g.kind()), pp.body.action, pp.body.tile_kind);
                        }
                        for i in 0..s.world.objects.len() {
                            let o = ObjId(i as u32);
                            if o == m || s.world.is_removed(o) {
                                continue;
                            }
                            let Some(oe) = s.world.obj(o).data.entity() else { continue };
                            if (i32::from(oe.pos.x) - p.0).abs().max((i32::from(oe.pos.y) - p.1).abs()) > 3 || oe.kind < 0x0F {
                                continue;
                            }
                            let gn = s.world.obj(o).data.hood_base().map(|h| h.flags & 0x1F);
                            eprintln!("    near {o:?} {:?} gang {gn:?} life {:?} action {} at ({},{})", s.world.obj(o).class, s.world.obj(o).data.life_state(), s.world.obj(o).data.actor().map_or(0, |a| a.base.f_11), oe.pos.x, oe.pos.y);
                        }
                    }
                    life.insert(m.0, st);
                }
            }
            let msgs: Vec<_> = s.world.message_log.logs[me].lists.iter().flatten().cloned().collect();
            if msgs.len() != seen_msgs {
                for m in msgs.iter().skip(seen_msgs.min(msgs.len())).filter(|m| m.kind <= 2 || m.kind == 8) {
                    eprintln!("  week {wk} tick {tick}: log kind {} who {:?} ({:?})", m.kind, m.who, s.world.obj(m.who).class);
                }
                seen_msgs = msgs.len();
            }
        }
    }
}

/// Discussion 15 (issue #98) item 2: after each week of a scripted game with a passive player, the police's pending
/// events (state 1) by crime type with and without a perpetrator, the events under investigation, and the detective
/// count (list `+0x158`; the limit is 40). `D15_WEEKS` (default 6), `D15_SCENE` (default Scene1.dat).
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn discussion15_detective_census() {
    use std::collections::BTreeMap;
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let weeks: u32 = std::env::var("D15_WEEKS").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
    let scene = std::env::var("D15_SCENE").unwrap_or_else(|_| "Scene1.dat".into());
    let mut s = Session::new_game(&g, &scene).unwrap();
    for wk in 1..=weeks {
        s.close_week_box();
        s.hit_the_streets();
        for _ in 0..24_000 {
            if s.tick() {
                break;
            }
        }
        let w = &s.world;
        let Some(police) = w.lists.t21 else { return };
        let dets = w.obj(police).child_list("type12.2").len();
        // type -> (events, pending with perpetrators, pending without, investigated)
        let mut by: BTreeMap<u8, [u32; 4]> = BTreeMap::new();
        for &e in w.obj(police).child_list("events") {
            if w.is_removed(e) {
                continue;
            }
            let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
            let row = by.entry(d.crime_type).or_default();
            let state = d.bits_14a & 0x1F;
            let perps = !sim::court_week::linked(w, e, "+0x10").is_empty();
            let inv = !sim::court_week::linked(w, e, "+0x2C").is_empty();
            row[0] += 1;
            if state == 1 && perps && !inv {
                row[1] += 1;
            } else if state == 1 && !perps {
                row[2] += 1;
            }
            if state == 2 {
                row[3] += 1;
            }
        }
        eprintln!("week {wk}: detectives {dets}/40; by crime type [events, pending with perpetrators and no detective, pending without perpetrators, being investigated]: {by:?}");
    }
}

/// Discussion 15 (issue #98) item 1: the police and F.B.I. events of the install's saved games that have an
/// attorney (`+0x34`, the DA a lawyer's bribe reaches): state, jurors, witnesses, and how many events share one DA.
/// `D15_SAVES` = comma list (default: the install's saves).
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn discussion15_attorney_case_scan() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let names: Vec<String> = match std::env::var("D15_SAVES") {
        Ok(v) => v.split(',').map(str::to_string).collect(),
        Err(_) => ["Week 11.011", "Week 12.012", "bribebefore.04", "bribeafter.05", "raidbefore.02", "citybefore.01", "superrich.08", "trace18.06", "trace23.01"].map(str::to_string).to_vec(),
    };
    for name in names {
        let Ok(s) = Session::load(&g, &name) else { eprintln!("{name}: not loadable"); continue };
        let w = &s.world;
        let mut by_da: std::collections::BTreeMap<u32, Vec<String>> = Default::default();
        let (mut events, mut with_da, mut with_wit, mut with_jur) = (0, 0, 0, 0);
        for (owner_name, owner) in [("police", w.lists.t21), ("fbi", w.lists.t22)] {
            let Some(o) = owner else { continue };
            for &e in w.obj(o).child_list("events") {
                if w.is_removed(e) {
                    continue;
                }
                let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
                events += 1;
                let da = sim::court_week::linked(w, e, "+0x34");
                let (wit, jur) = (sim::court_week::linked(w, e, "+0x1C").len(), sim::court_week::linked(w, e, "+0x3C").len());
                with_wit += usize::from(wit > 0);
                with_jur += usize::from(jur > 0);
                if let Some(&da) = da.first() {
                    with_da += 1;
                    by_da.entry(da.0).or_default().push(format!("{owner_name} type {:#x} state {} witnesses {wit} jurors {jur}", d.crime_type, d.bits_14a & 0x1F));
                }
            }
        }
        eprintln!("{name}: {events} events, {with_wit} with witnesses, {with_jur} with a jury, {with_da} with an attorney; {} distinct attorneys", by_da.len());
        for (da, v) in &by_da {
            eprintln!("  attorney {da}: {} events: {v:?}", v.len());
        }
    }
}

/// Discussion 15 (issue #98), the player's save: `D15_SAVE` = path of the save. Loads it, begins the week as the window
/// loop does and follows the first `D15_TICKS` ticks (default 3000): every change of life state of any gang person (tick,
/// name, class, gang, place, order, goal, everyone within 4 tiles), the first sighting lines of every gang's log
/// (kinds 0 under attack, 1 dead, 2 fight, 8 order failed), and the named person (`D15_WHO`, default Nowill) every
/// `D15_EVERY` ticks (default 50).
#[test]
#[ignore = "requires copied installation and D15_SAVE; run with --ignored --nocapture"]
fn discussion15_player_save_week_start() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let save = std::env::var("D15_SAVE").expect("D15_SAVE");
    let who = std::env::var("D15_WHO").unwrap_or_else(|_| "Nowill".into());
    let ticks: u32 = std::env::var("D15_TICKS").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let every: u32 = std::env::var("D15_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(50);
    let mut s = Session::load(&g, &save).unwrap();
    let me = s.player();
    let name = |w: &World, id: ObjId| crate::names::person(w, id).unwrap_or_default();
    let ids = |w: &World| -> Vec<ObjId> {
        (0..w.objects.len()).map(|i| ObjId(i as u32)).filter(|&id| !w.is_removed(id) && w.obj(id).data.hood_base().is_some()).collect()
    };
    let gang_of = |w: &World, id: ObjId| w.obj(id).data.hood_base().map_or(0xFF, |h| (h.flags & 0x1F) as u8);
    let target = ids(&s.world).into_iter().find(|&id| name(&s.world, id).contains(&who) && s.world.obj(id).data.life_state() == Some(0));
    eprintln!("player gang slot {me}; week {:?}; looking for {who:?}: {target:?}", s.world.game.city.g_944);
    for gi in 0..s.world.gang_bytes() {
        let boss = s.world.gangs[gi].boss;
        let cash = sim::week::gang_data_mut(&mut s.world, gi).cash as i32;
        eprintln!("gang {gi}: boss {boss:?} {} cash {cash}", name(&s.world, boss));
    }
    if let Some(t) = target {
        let h = s.world.obj(t).data.hood_base().unwrap();
        eprintln!("  {t:?} {:?} gang {} flags {:#x} life {:?} at {:?}", s.world.obj(t).class, gang_of(&s.world, t), h.flags, s.world.obj(t).data.life_state(), s.world.obj(t).data.entity().map(|e| (e.pos.x, e.pos.y)));
    }
    let dump = |w: &World, title: &str| {
        for m in ids(w).into_iter().filter(|&m| gang_of(w, m) as usize == me && w.obj(m).class != Class::Gang) {
            let Some(pp) = sim::tick::people::Person::load(w, m) else { continue };
            let tgt = sim::tick::people::Person::load(w, m).and_then(|_| sim::patrol::officer::link_obj(w, m, "route.+0x1C"));
            eprintln!("  {title}: {m:?} {} ({:?}) life {:?} at ({},{}) order {:?} goal {:?} order target {:?} {}", name(w, m), w.obj(m).class, w.obj(m).data.life_state(), pp.body.pos.x, pp.body.pos.y, pp.order.as_ref().map(|o| o.f_10), pp.goals.front().map(|g| g.kind()), tgt, tgt.map(|t| format!("{} {:?}", name(w, t), w.obj(t).class)).unwrap_or_default());
        }
    };
    dump(&s.world, "loaded");
    s.close_week_box();
    if std::env::var_os("D15_NOPROC").is_none() {
        s.hit_the_streets();
    }
    dump(&s.world, "week begun");
    if let Some(t) = target {
        if let Some(pp) = sim::tick::people::Person::load(&s.world, t) {
            eprintln!("  at the start: order {:?} goal {:?} action {} f_84 {:#x}", pp.order.as_ref().map(|o| o.f_10), pp.goals.front().map(|g| g.kind()), pp.body.action, pp.body.f_84);
        }
    }
    let mut life: std::collections::BTreeMap<u32, Option<u8>> = ids(&s.world).iter().map(|m| (m.0, s.world.obj(*m).data.life_state())).collect();
    let mut seen: Vec<usize> = vec![0; s.world.gang_bytes()];
    for tick in 0..ticks {
        if s.tick() {
            eprintln!("week ended at tick {tick}");
            break;
        }
        let w = &s.world;
        if let Some(t) = target {
            if tick % every == 0 || tick < 40 {
                if let Some(pp) = sim::tick::people::Person::load(w, t) {
                    eprintln!("tick {tick}: {who} life {:?} at ({},{}) order {:?} goal {:?} action {}", w.obj(t).data.life_state(), pp.body.pos.x, pp.body.pos.y, pp.order.as_ref().map(|o| o.f_10), pp.goals.front().map(|g| g.kind()), pp.body.action);
                }
            }
        }
        for m in ids(w) {
            let st = w.obj(m).data.life_state();
            if life.get(&m.0) == Some(&st) {
                continue;
            }
            life.insert(m.0, st);
            let Some(e) = w.obj(m).data.entity() else { continue };
            let p = (i32::from(e.pos.x), i32::from(e.pos.y));
            eprintln!("tick {tick}: {m:?} {} ({:?}, gang {}) life -> {st:?} at {p:?}", name(w, m), w.obj(m).class, gang_of(w, m));
            if let Some(pp) = sim::tick::people::Person::load(w, m) {
                eprintln!("    order {:?} goal {:?} action {}", pp.order.as_ref().map(|o| o.f_10), pp.goals.front().map(|g| g.kind()), pp.body.action);
            }
            for i in 0..w.objects.len() {
                let o = ObjId(i as u32);
                if o == m || w.is_removed(o) {
                    continue;
                }
                let Some(oe) = w.obj(o).data.entity() else { continue };
                if oe.kind < 0x0F || (i32::from(oe.pos.x) - p.0).abs().max((i32::from(oe.pos.y) - p.1).abs()) > 4 {
                    continue;
                }
                let op = sim::tick::people::Person::load(w, o);
                eprintln!("    near {o:?} {} ({:?}) gang {} life {:?} at ({},{}) order {:?} goal {:?} action {}", name(w, o), w.obj(o).class, gang_of(w, o), w.obj(o).data.life_state(), oe.pos.x, oe.pos.y, op.as_ref().and_then(|q| q.order.as_ref().map(|o| o.f_10)), op.as_ref().and_then(|q| q.goals.front().map(|g| g.kind())), op.as_ref().map_or(0, |q| q.body.action));
            }
        }
        for gi in 0..w.gang_bytes() {
            let msgs: Vec<_> = w.message_log.logs[gi].lists.iter().flatten().cloned().collect();
            if msgs.len() != seen[gi] {
                for m in msgs.iter().skip(seen[gi].min(msgs.len())).filter(|m| m.kind <= 2 || m.kind == 8) {
                    eprintln!("tick {tick}: gang {gi} log kind {} who {:?} {} at ({},{})", m.kind, m.who, name(w, m.who), m.pos.x, m.pos.y);
                }
                seen[gi] = msgs.len();
            }
        }
    }
}

/// Discussion 15 (issue #98), the player's save against the original's emulated run. `D15_SAVE` = the save, `D15_SEED` =
/// the emulator's loader seed in hex, `D15_EMU` = a folder with the emulator's packed checkpoint saves `emu_t<N>`, `D15_AT` =
/// the checkpoints (default 100,200,300,330,331,332). The port loads the save, takes the seed, begins the week (the
/// processing the emulator ran as steps 6686c0, 4f4c60, 57a260 and the gang turns) and runs the ticks; at each checkpoint
/// the actors (class, tile, sub-tile, life state, action) of both worlds are compared as multisets.
#[test]
#[ignore = "requires copied installation and D15_* variables; run with --ignored --nocapture"]
fn discussion15_compare_emulator() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let save = std::env::var("D15_SAVE").expect("D15_SAVE");
    let emu = std::env::var("D15_EMU").expect("D15_EMU");
    let seed = u32::from_str_radix(std::env::var("D15_SEED").expect("D15_SEED").trim_start_matches("0x"), 16).unwrap();
    let at: Vec<u32> = std::env::var("D15_AT").unwrap_or_else(|_| "100,200,300,330,331,332".into()).split(',').map(|v| v.parse().unwrap()).collect();
    let mut s = Session::load(&g, &save).unwrap();
    s.world.rng = sim::rng::GameRng::new(seed);
    s.world.crt.holdrand = 0x1234_5678;
    s.close_week_box();
    s.hit_the_streets();
    let key = |w: &World| -> std::collections::BTreeMap<(u8, i16, i16, u8, u8, u8, u8), u32> {
        let mut m = std::collections::BTreeMap::new();
        for i in 0..w.objects.len() {
            let id = ObjId(i as u32);
            if w.is_removed(id) {
                continue;
            }
            let Some(a) = w.obj(id).data.actor() else { continue };
            if a.base.kind < 0x0F {
                continue;
            }
            *m.entry((a.base.kind, a.base.pos.x, a.base.pos.y, a.base.pos.f_4, a.base.pos.f_5, a.bits_24b, a.base.f_11)).or_default() += 1;
        }
        m
    };
    let seeds: Option<(u32, u32)> = std::env::var("D15_SEEDS").ok().and_then(|v| v.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())));
    for tick in 1..=*at.last().unwrap() {
        s.tick();
        if seeds.is_some_and(|(a, b)| (a..=b).contains(&tick)) {
            eprintln!("PORTSEED {tick} {:08x}", s.world.rng.seed as u32);
        }
        if let (Ok(out), Ok(list)) = (std::env::var("D15_OUT"), std::env::var("D15_WRITE")) {
            if list.split(',').any(|v| v.parse() == Ok(tick)) {
                crate::save_out::write(&mut s, &format!("{out}\\port_t{tick}")).unwrap();
            }
        }
        if !at.contains(&tick) {
            continue;
        }
        let other = Session::load(&g, &format!("{emu}\\emu_t{tick}")).unwrap();
        let (a, b) = (key(&s.world), key(&other.world));
        let (mut only_port, mut only_emu) = (Vec::new(), Vec::new());
        for (k, n) in &a {
            let m = b.get(k).copied().unwrap_or(0);
            if *n > m {
                only_port.push((*k, n - m));
            }
        }
        for (k, n) in &b {
            let m = a.get(k).copied().unwrap_or(0);
            if *n > m {
                only_emu.push((*k, n - m));
            }
        }
        eprintln!("after {tick} ticks: {} actor keys in the port, {} in the emulator; only in the port {}, only in the emulator {}; seeds port {:08x}", a.values().sum::<u32>(), b.values().sum::<u32>(), only_port.iter().map(|x| x.1).sum::<u32>(), only_emu.iter().map(|x| x.1).sum::<u32>(), s.world.rng.seed as u32);
        for (label, w) in [("port", &s.world), ("emulator", &other.world)] {
            let lists: Vec<Vec<(u8, String)>> = w.message_log.logs[0].lists.iter().map(|l| l.iter().map(|m| (m.kind, crate::names::person(w, m.who).unwrap_or_default())).collect()).collect();
            eprintln!("    gang 0 log, {label}: {lists:?}");
        }
        if std::env::var_os("D15_GROUP").is_some() {
            for (label, w) in [("port", &s.world), ("emulator", &other.world)] {
                for i in 0..w.objects.len() {
                    let id = ObjId(i as u32);
                    if w.is_removed(id) || !matches!(w.obj(id).class, Class::T19 | Class::T23) {
                        continue;
                    }
                    let e = w.obj(id).data.entity().unwrap();
                    eprintln!("    {label}: {id:?} {:?} at ({},{}) life {:?} tile list {:?}", w.obj(id).class, e.pos.x, e.pos.y, w.obj(id).data.life_state(), w.tile_people.tile_of(id));
                }
            }
        }
        for x in only_port.iter().take(6) {
            eprintln!("    only port: (kind, x, y, sx, sy, life, action) {:?} x{}", x.0, x.1);
        }
        for x in only_emu.iter().take(6) {
            eprintln!("    only emulator: {:?} x{}", x.0, x.1);
        }
    }
}

/// Discussion 15 (issue #98), items 1 and 2 on the player's save (`D15_SAVE`): the police and F.B.I. events with their
/// state, people and investigator, the detective count, the player's lawyer and what the player's gang already knows of
/// jurors and witnesses (the marks a DA bribe sets).
#[test]
#[ignore = "requires copied installation and D15_SAVE; run with --ignored --nocapture"]
fn discussion15_player_save_cases() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let save = std::env::var("D15_SAVE").expect("D15_SAVE");
    let s = Session::load(&g, &save).unwrap();
    let w = &s.world;
    let me = s.player();
    let name = |id: ObjId| crate::names::person(w, id).unwrap_or_default();
    let gang_of = |id: ObjId| w.obj(id).data.hood_base().map_or(0xFFu8, |h| (h.flags & 0x1F) as u8);
    let dets = w.lists.t21.map_or(0, |p| w.obj(p).child_list("type12.2").len());
    eprintln!("player gang {me}; detectives in service {dets} of 40");
    for (owner_name, owner) in [("police", w.lists.t21), ("fbi", w.lists.t22)] {
        let Some(o) = owner else { continue };
        let evs: Vec<ObjId> = w.obj(o).child_list("events").iter().copied().filter(|&e| !w.is_removed(e)).collect();
        let mut by_state = std::collections::BTreeMap::new();
        for &e in &evs {
            let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
            *by_state.entry(d.bits_14a & 0x1F).or_insert(0u32) += 1;
        }
        eprintln!("{owner_name}: {} events, by state {by_state:?}", evs.len());
        for &e in &evs {
            let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
            let perps = sim::court_week::linked(w, e, "+0x10");
            let mine = perps.iter().any(|&p| gang_of(p) as usize == me);
            let wit = sim::court_week::linked(w, e, "+0x1C");
            let jur = sim::court_week::linked(w, e, "+0x3C");
            let da = sim::court_week::linked(w, e, "+0x34");
            let judge = sim::court_week::linked(w, e, "+0x30");
            let inv = sim::court_week::linked(w, e, "+0x2C");
            if mine || !jur.is_empty() || !da.is_empty() || !wit.is_empty() {
                eprintln!(
                    "  {owner_name} event {e:?} type {:#x} state {} weeks left {} evidence {} owner {}: perpetrators {:?} witnesses {} jurors {} DA {:?} judge {:?} investigator {:?}",
                    d.crime_type, d.bits_14a & 0x1F, d.weeks_left, d.evidence, d.owner,
                    perps.iter().map(|&p| format!("{} (gang {})", name(p), gang_of(p))).collect::<Vec<_>>(), wit.len(), jur.len(),
                    da.iter().map(|&x| name(x)).collect::<Vec<_>>(), judge.iter().map(|&x| name(x)).collect::<Vec<_>>(), inv.iter().map(|&x| name(x)).collect::<Vec<_>>()
                );
            }
        }
        // the player's events: pending with perpetrators and no investigator
        let pending_mine = evs.iter().filter(|&&e| {
            let ObjData::CrimeEvent(d) = &w.obj(e).data else { return false };
            d.bits_14a & 0x1F == 1 && sim::court_week::linked(w, e, "+0x2C").is_empty() && sim::court_week::linked(w, e, "+0x10").iter().any(|&p| gang_of(p) as usize == me)
        }).count();
        eprintln!("{owner_name}: pending events naming the player's hoods without an investigator: {pending_mine}");
    }
    let (mut jurors, mut witnesses) = (Vec::new(), Vec::new());
    for i in 0..w.objects.len() {
        let id = ObjId(i as u32);
        if w.is_removed(id) {
            continue;
        }
        if w.obj(id).data.actor().is_some_and(|a| a.bits_24.0.get(6).is_some_and(|&b| usize::from(b & 7) == me + 1)) {
            jurors.push(name(id));
        }
        if (sim::tick::order_chain::flags64(w, id) >> 13) & 7 == me as u32 + 1 {
            witnesses.push(name(id));
        }
    }
    eprintln!("known to the player's gang: {} jurors {:?}, {} witnesses {:?}", jurors.len(), jurors, witnesses.len(), witnesses);
    if let Some(law) = crate::organiser::lawyer::lawyer(&s) {
        eprintln!("the player's lawyer {law:?} {}: payroll entries {}, jobs {}", name(law), res::bribes(w, law).len(), oi::lawyer_jobs(w, law).len());
        for j in oi::lawyer_jobs(w, law) {
            eprintln!("  lawyer job kind {:#x}", j.kind);
        }
    }
}

/// Discussion 15 (issue #98), who kills the lieutenant: the player's save (`D15_SAVE`), the week begun, the ticks
/// `D15_FROM`..`D15_TO` (default 90..340) every `D15_STEP` (default 10): the lieutenant (`D15_WHO`, default Johnnie
/// Nowill; the living one), his order, goal and the goal's target, the order's target (the reporter leader), and every
/// police person within 7 tiles of him with order, goal and goal target; every change of life state of any person within 7 tiles.
#[test]
#[ignore = "requires copied installation and D15_SAVE; run with --ignored --nocapture"]
fn discussion15_player_save_trace() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let save = std::env::var("D15_SAVE").expect("D15_SAVE");
    let who = std::env::var("D15_WHO").unwrap_or_else(|_| "Johnnie Nowill".into());
    let num = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (from, to, step) = (num("D15_FROM", 90), num("D15_TO", 340), num("D15_STEP", 10));
    let mut s = Session::load(&g, &save).unwrap();
    s.world.rng = sim::rng::GameRng::new(0x1f25_56a2);
    s.world.crt.holdrand = 0x1234_5678;
    let name = |w: &World, id: ObjId| format!("{} ({:?}, {:?})", crate::names::person(w, id).unwrap_or_default(), id, w.obj(id).class);
    let lt = (0..s.world.objects.len()).map(|i| ObjId(i as u32)).find(|&id| !s.world.is_removed(id) && s.world.obj(id).data.life_state() == Some(0) && s.world.obj(id).data.hood_base().is_some() && crate::names::person(&s.world, id).unwrap_or_default() == who && s.world.obj(id).class == Class::T1F).expect("a living lieutenant of that name in the save");
    s.close_week_box();
    s.hit_the_streets();
    let mut life: std::collections::BTreeMap<u32, Option<u8>> = (0..s.world.objects.len()).map(|i| (i as u32, s.world.obj(ObjId(i as u32)).data.life_state())).collect();
    let goal = |w: &World, p: &sim::tick::people::Person| -> String {
        p.goals.front().map_or("none".into(), |g| {
            let t = sim::tick::people::obj_of(g.u32(8)).filter(|&t| t.0 < w.objects.len() as u32 && !w.is_removed(t));
            format!("goal {} target {}", g.kind(), t.map_or("-".into(), |t| name(w, t)))
        })
    };
    for tick in 0..=to {
        s.tick();
        let w = &s.world;
        let at = w.obj(lt).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y)));
        let near = |id: ObjId| {
            let (Some(a), Some(e)) = (at, w.obj(id).data.entity()) else { return false };
            (i32::from(e.pos.x) - a.0).abs().max((i32::from(e.pos.y) - a.1).abs()) <= 7
        };
        // life changes of people nearby
        for i in 0..w.objects.len() {
            let id = ObjId(i as u32);
            if w.is_removed(id) || w.obj(id).data.entity().is_none_or(|e| e.kind < 0x0F) {
                continue;
            }
            let st = w.obj(id).data.life_state();
            if life.get(&id.0) != Some(&st) {
                if near(id) || id == lt {
                    eprintln!("tick {}: {} life {:?} -> {st:?} at {:?}", tick + 1, name(w, id), life.get(&id.0).copied().flatten(), w.obj(id).data.entity().map(|e| (e.pos.x, e.pos.y)));
                }
                life.insert(id.0, st);
            }
        }
        if tick + 1 < from || (tick + 1 - from) % step != 0 {
            continue;
        }
        let Some(p) = sim::tick::people::Person::load(w, lt) else { continue };
        let tgt = sim::patrol::officer::link_obj(w, lt, "route.+0x1C");
        eprintln!("tick {}: lieutenant {:?} life {:?} at {at:?} order {:?} order target {} {} action {}", tick + 1, lt, w.obj(lt).data.life_state(), p.order.as_ref().map(|o| o.f_10), tgt.map_or("-".into(), |t| name(w, t)), goal(w, &p), p.body.action);
        if let Some(t) = tgt {
            eprintln!("    target life {:?} at {:?}", w.obj(t).data.life_state(), w.obj(t).data.entity().map(|e| (e.pos.x, e.pos.y)));
        }
        for i in 0..w.objects.len() {
            let id = ObjId(i as u32);
            if w.is_removed(id) || id == lt || !near(id) || !matches!(w.obj(id).class, Class::T11 | Class::T12 | Class::T13 | Class::T14) {
                continue;
            }
            let Some(q) = sim::tick::people::Person::load(w, id) else { continue };
            eprintln!("    police {} at ({},{}) life {:?} order {:?} {} action {}", name(w, id), q.body.pos.x, q.body.pos.y, w.obj(id).data.life_state(), q.order.as_ref().map(|o| o.f_10), goal(w, &q), q.body.action);
        }
    }
}

fn press(o: &mut Organiser, s: &mut Session, f: &mut Frame, art: &Art, b: Btn) -> bool {
    o.draw(f, art, s);
    let (x, y) = if matches!(b, Btn::Res(_)) {
        let Some(point) = resdrag::centre(o, b) else { return false };
        point
    } else {
        let Some(&(x, y, w, h, _)) = o.buttons.iter().rev().find(|r| r.4 == b) else { return false };
        (x + w / 2, y + h / 2)
    };
    o.click(s, x, y);
    o.release(s, x, y);
    true
}

/// #73. After confirming an order the player can open the pool beside the plan and select a new lieutenant.
#[test]
fn pool_cards_can_be_used_while_viewing_a_plan() {
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped: needs the game's files");
        return;
    };
    crate::org_art::prepare_layout(&g).unwrap();
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
    let mut o = Organiser::new();
    let mut f = Frame::new(800, 600);
    let lt = o.card_lt(&s).unwrap();
    let hood = pool_hoods(&s.world, player_gang(&s), 0)[0];
    let card = sim::plans::world::OrderCard::new(7);
    let (index, ..) = s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
    o.rep.panel = reports::Panel::Orders;
    o.view_open(&s, lt, index);
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Mode(0)));
    assert!(o.pool_on && o.ord.view == Some(index));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Person(hood)), "the pool portrait is clickable");
    assert_eq!(o.sel, Some(hood));
    o.draw(&mut f, &art, &s);
    assert!(o.buttons.iter().any(|b| b.4 == Btn::PromoteHood));
    assert!(!o.buttons.iter().any(|b| b.4 == Btn::Acc(accountant::AccBtn::MapClick)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Mode(0)));
    assert!(!o.pool_on && o.ord.view == Some(index));
}

/// 0x5E6C20: an order category locks the pool, not the people in it. Starting a
/// generated city exercises the independent roster without needing art or a save.
#[test]
fn independent_first_week_pool_returns_after_orders() {
    let Some(root) = crate::pack_table_tests::generated_pack("week-one-pool") else { return };
    let g = formats::GameDir::without_executable(&root).with_pack(&root, false).with_independent(vec![]);
    let setup = crate::setup::Setup::default();
    let s = Session::new_city(&g, &setup, &Default::default(), 1).unwrap();
    let gang = player_gang(&s);
    let roster = pool_hoods(&s.world, gang, 0);
    // The starting headcount also includes the HQ manager, lieutenant and his squad hood.
    assert_eq!(roster.len(), setup.hoods as usize - 3);
    let mut o = Organiser::new();
    assert_eq!(o.mode_states(&s)[0], 0);
    o.rep.panel = reports::Panel::Orders;
    o.rep.cat = Some(3);
    o.lt_cat_update(&s);
    assert_eq!(o.mode_states(&s)[0], 2);
    o.rep.panel = reports::Panel::Reports;
    o.lt_cat_update(&s);
    assert_eq!(o.mode_states(&s)[0], 0);
    o.mode_click(&s, 0);
    assert!(o.pool_on);
    assert_eq!(pool_hoods(&s.world, gang, 0), roster);
    let _ = std::fs::remove_dir_all(root);
}

/// Run separately per art source: organiser graphics and layout are process-wide.
#[test]
fn civic_donation_menu_map_clipboard_and_edit() {
    use formats::save::city::TileBody;
    let pack = std::env::var_os("OPENGOC_ASSET_PACK");
    let mode = std::env::var("OPENGOC_ASSET_MODE").ok();
    let Ok(dir) = crate::game_directory(&[], mode.as_deref(), pack.as_deref()) else {
        eprintln!("skipped: donation picker needs game data");
        return;
    };
    let g = crate::asset_source(dir, pack, mode.as_deref(), None).unwrap();
    crate::org_art::prepare_layout(&g).unwrap();
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
    let player = s.player();
    sim::week::gang_data_mut(&mut s.world, player).cash = 1_000_000;
    let off = targets::TargetLists::build(&s.world, player);
    assert!(!off.lists[12].is_empty());
    assert!(targets::cells(&off.grids[12]).iter().all(|&(x, y)| {
        matches!(&clipboard::tile_ref(&s.world, x, y).unwrap().body, TileBody::Kind7 { v_44, .. } if matches!(v_44[0], 1 | 2))
    }));

    s.world.city_rules.civic_donations = true;
    let mut o = Organiser::new();
    let mut f = Frame::new(800, 600);
    for b in [RepBtn::Orders, RepBtn::Cat(0), RepBtn::Verb(6)] {
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Rep(b)), "{b:?}");
    }
    assert_eq!(o.ord.order, Some(8));
    let on = o.targets_for(&s);
    assert_eq!(on.lists[12], off.lists[12], "no invented people");
    for (x, y) in targets::cells(&on.grids[12]) {
        if !sim::plans::gbit(&off.grids[12], x, y) {
            assert!(matches!(&clipboard::tile_ref(&s.world, x, y).unwrap().body, TileBody::Kind8 { b_44: 5 | 11, .. }));
        }
    }
    let civic = |sub| targets::cells(&on.grids[12]).into_iter().find(|&(x, y)| {
        matches!(&clipboard::tile_ref(&s.world, x, y).unwrap().body, TileBody::Kind8 { b_44, .. } if *b_44 == sub)
    }).unwrap();
    let (school, hospital) = (civic(11), civic(5));
    assert!(o.card_roof_press(&mut s, hospital.0, hospital.1));
    let sel = o.ord.sel.as_ref().unwrap();
    assert!(sel.confirm && sel.person.is_none());
    assert_eq!(sel.rows[1], Some(sim::news::tile_name(&s.world, hospital.0, hospital.1)));

    if !o.clip.open { o.clip_click(&mut s, ClipBtn::Open); }
    o.clip_click(&mut s, ClipBtn::Mode(1));
    let (x, y) = cardsel::anchor(&s.world, school.0, school.1);
    let i = o.clip.list().iter().position(|item| item.target == oi::Target::Building { x: x as u16, y: y as u16, kind: 8 }).unwrap();
    o.clip_click(&mut s, ClipBtn::Row(i));
    o.clip_click(&mut s, ClipBtn::Close);
    let quote = sim::gang_ai_donate::place_donation(&s.world, x as u16, y as u16);
    let sel = o.ord.sel.as_ref().unwrap();
    assert!(sel.confirm && sel.cost && sel.person.is_none());
    assert_eq!(sel.price, quote);
    let lt = o.lt.unwrap();
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Give)));
    let plans = oi::plan_lines(&s.world, lt);
    let i = plans.iter().position(|p| p.kind == 8).expect("donation accepted");
    assert_eq!((plans[i].target, plans[i].money, plans[i].x, plans[i].y), (None, quote, x as i16, y as i16));
    let card = reports::this_week(&s.world, player_gang(&s)).into_iter().find(|c| c.view.kind == 8).unwrap();
    assert_eq!(reports::job_card_rows(&s.world, lt, &card.view, 0)[2], sim::news::tile_name(&s.world, x, y));
    o.view_open(&s, lt, i);
    o.ord_click(&mut s, OrdBtn::Edit);
    let edit = o.ord.sel.as_ref().unwrap();
    assert!(edit.confirm && edit.sel_cells().contains(&(x, y)));
    assert_eq!(edit.price, quote);
}

#[test]
fn specialist_tabs_show_the_plan_only_with_staff() {
    let Some(g) = formats::test_game_dir() else { return };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let mut f = Frame::new(800, 600);
    let acc = accountant::accountant(&s).unwrap_or_else(|| hire_specialist(&mut s, Class::T1A));
    let law = lawyer::lawyer(&s).unwrap_or_else(|| hire_specialist(&mut s, Class::T1B));
    for hired in [true, false] {
        if !hired {
            actions::detach(&mut s.world, acc);
            actions::detach(&mut s.world, law);
        }
        let mut o = Organiser::new();
        // Cross from one specialist to the other, not just from a lieutenant.
        for (tab, fallback) in [(1, accountant::RIGHT_FIN), (2, lawyer::RIGHT_LAW), (1, accountant::RIGHT_FIN)] {
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Nav(tab)));
            o.draw(&mut f, &art, &s);
            assert_eq!(o.right_page(), if hired { 2 } else { fallback });
            assert_eq!(o.rep.tab, (!hired).then_some(0));
            assert_eq!(o.buttons.iter().any(|r| r.4 == Btn::Acc(accountant::AccBtn::MapClick)), hired);
        }
    }
}

fn hire_specialist(s: &mut Session, class: Class) -> ObjId {
    let gang = player_gang(s);
    let i = s.world.objects.iter().position(|obj| {
        obj.class == class && obj.owner.is_none() && obj.child_list("vehicle").is_empty()
    }).expect("an available specialist");
    let man = ObjId(i as u32);
    actions::attach(&mut s.world, man, gang, "any");
    actions::hire(&mut s.world, gang, man, Hire::Pool).unwrap()
}

/// #291. The lawyer checks net worth at 0x761B00. Confirming the order ends play
/// immediately, before the next weekly turn. Only the cash balance is synthetic.
#[test]
fn go_straight_checks_net_worth_and_ends_on_confirm() {
    use super::lawyer::LawBtn;
    let Some(g) = formats::test_game_dir() else {
        eprintln!("skipped lawyer order test without installed data");
        return;
    };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut f = Frame::new(800, 600);
    let mut s = scenario_with_lawyer(&g);
    let me = s.player();
    let worth = sim::week::net_worth(&mut s.world.clone(), me);
    let other_assets = worth.total() - worth.cash;
    let mut open = |target, available: bool| {
        sim::week::gang_data_mut(&mut s.world, me).cash = u32::try_from(target - other_assets).unwrap();
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Law(LawBtn::Orders)));
        assert_eq!(press(&mut o, &mut s, &mut f, &art, Btn::Law(LawBtn::Cat(2))), available);
        assert!(s.game_over.is_none());
        assert_eq!(o.law.card.as_ref().map(|c| c.class), available.then_some(0x1B));
        o
    };
    open(249_999, false);
    let mut o = open(250_000, true);
    let week = s.world.week();
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(accountant::AccBtn::CardConfirm)));
    assert_eq!(s.game_over.map(|over| over.code), Some(4));
    assert!(!s.hit_the_streets());
    assert!(!s.tick());
    assert_eq!(s.world.week(), week);
}

/// Issue #31: 0x4766B0 draws the mode switch before the specialist's card.
#[test]
fn staff_vehicles_show_the_return_button_and_live_count() {
    let Some(g) = formats::test_game_dir() else { return };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let oa = org_art::get().unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let gang = player_gang(&s);
    let mut f = Frame::new(800, 600);
    let pixels = |f: &Frame, x: i32, y: i32, w: i32, h: i32| {
        (y..y + h).flat_map(|j| &f.px[(j * f.w + x) as usize..(j * f.w + x + w) as usize]).copied().collect::<Vec<_>>()
    };
    for (class, page, button, card) in [
        (Class::T1B, Page::Lawyer, Btn::Law(lawyer::LawBtn::Vehicles), crate::org_rec::lawyer_card()),
        (Class::T1A, Page::Accountant, Btn::Acc(accountant::AccBtn::Vehicles), crate::org_rec::accountant_card()),
    ] {
        let card = card.unwrap();
        let man = hire_specialist(&mut s, class);
        let mut o = Organiser::new();
        o.page = page;
        assert!(press(&mut o, &mut s, &mut f, &art, button));
        assert_eq!((o.page, o.holder), (Page::Resources, Some(man)));
        res::buy_vehicle(&mut s.world, gang, man, 0).unwrap();
        o.draw(&mut f, &art, &s);

        // The hit box survives even if a second sheet of paper hides the button.
        let &(x, y, w, h, _) = o.buttons.iter().find(|r| r.4 == Btn::Mode(1)).unwrap();
        let actual = pixels(&f, x, y, w, h);
        crate::org_rec::draw_group(&mut f, oa, &crate::org_rec::res_top().unwrap().mode, &[2, 1, 2], o.ox, o.oy);
        assert!(actual == pixels(&f, x, y, w, h), "{page:?}: pressed Vehicles covered");

        let (cx, cy) = card.digit_pos.r800;
        let (cw, ch) = card.digit_size.r800;
        let assigned = pixels(&f, cx, cy, cw, ch);
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::VehicleOut(0))));
        assert!(res::vehicles(&s.world, man).is_empty());
        o.draw(&mut f, &art, &s);
        assert!(assigned != pixels(&f, cx, cy, cw, ch), "{page:?}: count did not change");
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Mode(1)));
        assert_eq!(o.page, page);
    }
}

/// A person card's map picks, as measured on the running original with the Donate, Bribe and class-0x16 cards on the
/// Rooftop View and the City Plan (docs/BUGS.md GU5): the press picks and the release changes nothing; the press on
/// another person's tile replaces him, on a tile of nobody it keeps him, on his own tile it clears him.
#[test]
fn person_picks_replace_and_clear_on_both_maps() {
    use crate::plan::BLOCK;
    use crate::rooftop::CELL;
    let Some(g) = formats::test_game_dir() else { return };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let mut f = Frame::new(800, 600);
    for (kind, rooftop) in [(8, true), (8, false), (17, true), (17, false)] {
        let mut o = Organiser::new();
        o.fan = false;
        o.page = Page::Lieutenants;
        o.draw(&mut f, &art, &s);
        o.ord_open_kind(&s, kind);
        o.card_open(&s, kind, None);
        let table = o.ord.sel.as_ref().unwrap().table.clone();
        // a tile whose whole block leads to the same person: the City Plan then picks him at once
        let alone = |x: i32, y: i32, p| table.iter().all(|(&(tx, ty), &q)| (tx / 5, ty / 5) != (x / 5, y / 5) || q == p);
        let mut own: Vec<_> = table.iter().filter(|&(&(x, y), &p)| alone(x, y, p)).map(|(&t, &p)| (t, p)).collect();
        own.sort();
        let &(a, first) = own.first().expect("first selectable person");
        let &(b, second) = own.iter().find(|&&(_, p)| p != first).expect("another selectable person");
        let layer = o.ord.sel.as_ref().unwrap().layer1.clone();
        let free = |x: i32, y: i32| (0..25).all(|k| !sim::plans::gbit(&layer, x / 5 * 5 + k % 5, y / 5 * 5 + k / 5));
        let empty = (0..14).flat_map(|y| (0..14).map(move |x| (x * 10 + 32, y * 6 + 32))).find(|&(x, y)| free(x, y)).unwrap();
        o.set_right(if rooftop { 4 } else { 2 });
        o.draw(&mut f, &art, &s);
        for ((tx, ty), person) in [(a, Some(first)), (empty, Some(first)), (b, Some(second)), (b, None), (a, Some(first))] {
            let (x, y) = if rooftop {
                let now = crate::street_balloons::now_ms();
                o.ltmap.roof.as_mut().unwrap().centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, now);
                o.draw(&mut f, &art, &s);
                let v = o.ltmap.roof.as_ref().unwrap();
                let at = (v.x + tx * CELL - v.sx + 10, v.y + ty * CELL - v.sy + 5);
                assert_eq!(v.select_tile_at(at.0, at.1), (tx, ty));
                at
            } else {
                let (px, py) = (tx / 5 * BLOCK + BLOCK / 2, ty / 5 * BLOCK + BLOCK / 2);
                let v = o.acc.view.as_mut().unwrap();
                v.centre(px, py, &s.world);
                (v.x + px - v.sx, v.y + py - v.sy)
            };
            o.click(&mut s, x, y);
            assert_eq!(o.ord.sel.as_ref().unwrap().person, person, "order {kind}, rooftop {rooftop}, tile {tx},{ty}: the press");
            o.release(&mut s, x, y);
            let c = o.ord.sel.as_ref().unwrap();
            assert_eq!((c.person, c.confirm), (person, person.is_some()), "order {kind}, rooftop {rooftop}, tile {tx},{ty}: the release");
        }
    }
}

/// Issue #32: 0x5B2F59 highlights our buildings, but only the manager list
/// supplies map targets. 0x5B3054 does the same for Bribe Officials.
#[test]
fn specialist_map_picks_people_and_keeps_the_clipboard() {
    use super::accountant::AccBtn;
    use super::lawyer::LawBtn;
    use crate::plan::BLOCK;
    let Some(g) = formats::test_game_dir() else { return };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    if lawyer::lawyer(&s).is_none() { hire_specialist(&mut s, Class::T1B); }
    let mut o = Organiser::new();
    let mut f = Frame::new(800, 600);
    o.fan = false;
    let t = o.targets_for(&s);
    for b in [Btn::Nav(1), Btn::Clip(ClipBtn::AccOrders), Btn::Acc(AccBtn::AuditOrder)] {
        assert!(press(&mut o, &mut s, &mut f, &art, b));
    }
    o.draw(&mut f, &art, &s);
    assert!(!o.clip.open);
    let marked = o.map_layers(&s.world).l1;
    assert_eq!(marked, targets::cells(&t.grids[0x17]));
    let manager = t.lists[0x17][0];
    assert_eq!(s.world.obj(manager).class, Class::T1C);
    let (tx, ty) = targets::obj_pos(&s.world, manager).unwrap();
    assert!(marked.contains(&(tx, ty)));
    let other = marked.iter().find(|tile| !o.map_selection().unwrap().table.contains_key(tile)).unwrap();
    assert!(o.card_roof_press(&mut s, other.0, other.1));
    assert!(o.acc.card.as_ref().unwrap().target.is_none());

    // A block with several buildings opens the Rooftop View for the precise pick.
    let (px, py) = (tx / 5 * BLOCK + BLOCK / 2, ty / 5 * BLOCK + BLOCK / 2);
    let v = o.acc.view.as_mut().unwrap();
    v.centre(px, py, &s.world);
    let (x, y) = (v.x + px - v.sx, v.y + py - v.sy);
    o.click(&mut s, x, y);
    o.release(&mut s, x, y);
    if o.right_page() == accountant::RIGHT_CLIP {
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.as_ref().unwrap();
        let (x, y) = (v.x + tx * crate::rooftop::CELL - v.sx + 10, v.y + ty * crate::rooftop::CELL - v.sy + 5);
        assert_eq!(v.select_tile_at(x, y), (tx, ty));
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
    }
    assert_eq!(o.acc.card.as_ref().unwrap().target, Some(manager));
    assert!(o.map_layers(&s.world).l4.contains(&(tx, ty)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::CardConfirm)));
    let acc = accountant::accountant(&s).unwrap();
    assert_eq!(oi::accountant_queue(&s.world, acc).last().unwrap().1, Some(manager));
    assert!(o.map_layers(&s.world).l1.is_empty());

    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::AuditOrder)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Open)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Row(0))));
    let lt = o.acc.card.as_ref().unwrap().target.unwrap();
    assert!(reports::lt_slots(&s.world, player_gang(&s)).contains(&lt));
    assert_eq!(o.map_selection().unwrap().person, Some(lt));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::CardCancel)));
    assert!(o.map_layers(&s.world).l1.is_empty());

    for b in [Btn::Nav(2), Btn::Law(LawBtn::Orders), Btn::Law(LawBtn::Cat(0)), Btn::Acc(AccBtn::MapExpand)] {
        assert!(press(&mut o, &mut s, &mut f, &art, b), "{b:?}");
    }
    assert_eq!(o.page, Page::Maps);
    assert_eq!(o.map_layers(&s.world).l1, targets::cells(&t.grids[0xE]));
    let (x, y) = targets::obj_pos(&s.world, t.lists[0xE][0]).unwrap();
    assert_eq!(o.card_plan_press(&mut s, x / 5, y / 5), cardsel::PlanPress::Changed);
    let card = o.law.card.as_ref().unwrap();
    let official = card.target.expect("an official from that building");
    assert!(t.lists[0xE].contains(&official));
    let (tx, ty) = targets::obj_pos(&s.world, official).unwrap();
    assert_eq!((tx / 5, ty / 5), (x / 5, y / 5));
    assert_eq!(card.price, oi::bribe_price(&s.world, official, s.player() as u8));
}

/// Issue #32: Audit replaces a stale payroll filter and survives closing just the clipboard.
#[test]
#[cfg(feature = "fan-edition")]
fn audit_clipboard_keeps_its_targets_until_cancel() {
    use super::accountant::AccBtn;
    let Some(g) = formats::test_game_dir() else { return };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let gang = player_gang(&s);
    hire_specialist(&mut s, Class::T1A);
    let mut o = Organiser::new();
    let mut f = Frame::new(800, 600);
    o.page = Page::Accountant;
    o.fan = false;
    // The state after closing the payroll list with the clipboard's own close button.
    o.clip.payroll_stale = true;
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::AccOrders)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::AuditOrder)));
    assert!(!o.clip.open);
    for tab in [0, 1] {
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Open)));
        assert!(o.clip.open && o.clip.mode == 2 && o.clip.kinds_off);
        assert!(o.acc.marks.is_empty());
        assert_eq!(o.clip.tab, 0);
        if tab == 1 {
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Tab(1))));
        }
        let oi::Target::Person(person) = o.clip.list()[0].target else { panic!("expected a person") };
        if tab == 0 {
            assert!(reports::lt_slots(&s.world, gang).contains(&person));
        } else {
            assert!(o.clip.raw(&s)[31].contains(&oi::Target::Person(person)));
        }
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Row(0))));
        assert_eq!(o.acc.card.as_ref().unwrap().target, Some(person));
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Close)));
    }
    // The extra Fan target-row hit should also open the list, not merely prepare it.
    o.fan = true;
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::CardPick)));
    assert!(o.clip.open && o.clip.mode == 2);
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::CardCancel)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Open)));
    assert_eq!(o.clip.mode, 0);
}

/// Vehicles on the Accountant and the Lawyer page opens the gang's vehicles with the way to the market, as the
/// mode group's Vehicles does (0x5312D0). The page came up without any panel there.
#[test]
fn vehicles_on_a_staff_page_shows_the_panel() {
    let Ok(g) = formats::GameDir::locate(&[]) else { return };
    if !g.has_executable() {
        return;
    }
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut seen = [false; 2];
    for n in 1..=10 {
        let Ok(mut s) = Session::new_game(&g, &format!("Scene{n}.dat")) else { continue };
        for (k, page) in [Page::Accountant, Page::Lawyer].into_iter().enumerate() {
            let list = ["t1a", "t1b"][k];
            let Some(man) = s.world.obj(super::player_gang(&s)).child_list(list).first().copied() else { continue };
            let button = [Btn::Acc(super::accountant::AccBtn::Vehicles), Btn::Law(super::lawyer::LawBtn::Vehicles)][k];
            let mut o = Organiser::new();
            let mut f = Frame::new(800, 600);
            o.page = page;
            assert!(press(&mut o, &mut s, &mut f, &art, button), "Scene{n} {page:?}");
            assert_eq!((o.page, o.holder), (Page::Resources, Some(man)));
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Market(true)), "Scene{n} {page:?}: no way to the market");
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::Pick(0))));
            assert_eq!(o.buy, Some(0));
            seen[k] = true;
        }
    }
    assert_eq!(seen, [true; 2], "a scenario with both men");
}

/// All 23 book verbs, not merely the 19 legacy fallback CARD_KINDS. Confirm is clicked at its rendered
/// coordinates and compared with the same public issuer used by the sim order harness. Fixture-dependent
/// unavailable targets are printed explicitly, never counted as issued orders.
#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn every_book_verb_input_audit() {
    let g = formats::test_game_dir().expect("select an installed game with OPENGOC_GAME_DIR");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).expect("load UI art");
    let fixture = std::env::var("UI_ORDER_SAVE").unwrap_or_else(|_| "Scene1.dat".into());
    let weeks = std::env::var_os("UI_ORDER_WEEKS").is_some();
    let mut seen = 0;
    for (cat, kinds) in VERB_KINDS.iter().enumerate() {
        for (verb, &kind) in kinds.iter().enumerate() {
            let mut s = if fixture.starts_with("Scene") { Session::new_game(&g, &fixture) } else { Session::load(&g, &fixture) }.expect("load audit fixture");
            let mut o = Organiser::new();
            let mut f = Frame::new(800, 600);
            if std::env::var_os("UI_ORDER_ARMED").is_some() {
                let player = s.player();
                sim::week::gang_data_mut(&mut s.world, player).cash = 10_000_000;
                o.page = Page::Resources;
                if std::env::var_os("UI_ORDER_CAR").is_some() { market_buy(&mut o, &mut s, &mut f, &art, 1, 2); }
                market_buy(&mut o, &mut s, &mut f, &art, 2, 2);
                o.page = Page::Lieutenants;
            }
            seen += 1;
            for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(cat as u8))] {
                assert!(press(&mut o, &mut s, &mut f, &art, b), "kind {kind}: missing {b:?}");
            }
            if !press(&mut o, &mut s, &mut f, &art, Btn::Rep(RepBtn::Verb(verb as u8))) {
                assert_eq!(o.targets_for(&s).verb_states()[cat][verb], 2);
                eprintln!("UI_ORDER kind={kind}: unavailable (disabled by target builder)");
                continue;
            }
            assert_eq!(o.ord.order, Some(kind), "wrong menu dispatch");
            if kind == 9 {
                o.draw(&mut f, &art, &s);
                let tab = o.buttons.iter().find_map(|r| matches!(r.4, Btn::Biz(bizcard::BizBtn::Tab(_))).then_some(r.4));
                if let Some(tab) = tab { assert!(press(&mut o, &mut s, &mut f, &art, tab)); }
                assert!(press(&mut o, &mut s, &mut f, &art, Btn::Biz(bizcard::BizBtn::Row(0))));
            }
            let c = o.ord.sel.clone().expect("card selection");
            if c.person_mode {
                if !o.clip.open {
                    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Open)));
                }
                if !press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Row(0))) {
                    eprintln!("UI_ORDER kind={kind}: menu OK; no person row in fixture");
                    continue;
                }
                if o.clip.open { press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Close)); }
            } else if let Some(&(tx, ty)) = c.layer1_cells().first() {
                o.draw(&mut f, &art, &s);
                let roof = o.ltmap.roof.as_mut().expect("rooftop target picker");
                roof.centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, crate::street_balloons::now_ms());
                o.draw(&mut f, &art, &s);
                let v = o.ltmap.roof.as_ref().unwrap();
                let (x, y) = (v.x + tx * crate::rooftop::CELL - v.sx + 10, v.y + ty * crate::rooftop::CELL - v.sy + 5);
                assert_eq!(v.select_tile_at(x, y), (tx, ty));
                o.click(&mut s, x, y);
                o.release(&mut s, x, y);
            }
            if kind == 9 {
                let _ = press(&mut o, &mut s, &mut f, &art, Btn::Biz(bizcard::BizBtn::FrontRow(0)));
                let _ = press(&mut o, &mut s, &mut f, &art, Btn::Biz(bizcard::BizBtn::FrontOk));
            }
            let c = o.ord.sel.as_ref().expect("selection after target");
            if !c.confirm {
                eprintln!("UI_ORDER kind={kind}: menu OK; target needs further selection ({:?})", c.mode);
                continue;
            }
            // Exercise the real option/manpower controls before Confirm, retaining only enabled controls.
            let _ = press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Men(1)));
            if !weeks {
                for (i, _) in oi::OPTIONS.iter().enumerate() {
                    let _ = press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Option(i)));
                }
            }
            let c = o.ord.sel.as_ref().expect("selection after options");
            let lt = o.lt.expect("selected lieutenant");
            let gang = player_gang(&s);
            let mut card = c.order_card(&s.world, kind, o.ord.men, o.ord.flags & jobcard::allowed_flags(kind), o.ord.money);
            card.person = o.ord.person;
            assert_eq!(card.kind, kind);
            assert_eq!(card.men, o.ord.men);
            let mut expected = s.world.clone();
            let mut serial = expected.order_serial;
            let result = oi::issue(&mut expected, gang, lt, &card, &mut serial);
            expected.order_serial = serial;
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Give)), "kind {kind}: confirm missing");
            if o.box_open() {
                answer_yes(&mut o, &mut s, &mut f, &art);
            }
            assert_eq!(s.world.order_serial, expected.order_serial, "kind {kind}: serial");
            assert_eq!(s.world.obj(lt).links, expected.obj(lt).links, "kind {kind}: person, vehicle and target links");
            assert_eq!(format!("{:?}", s.world.obj(lt).data), format!("{:?}", expected.obj(lt).data), "kind {kind}: complete plan head, men, target, assigned resources and day grid");
            eprintln!("UI_ORDER kind={kind}: input/API match {result:?}");
            if weeks && matches!(result, sim::plans::world::Given::Added { .. }) {
                let street_art = crate::street::StreetArt::load(&g).unwrap();
                report_week(&mut s, &street_art, lt, kind, &card);
            }
        }
    }
    assert_eq!(seen, 23);
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn edit_order_input_audit() {
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    for (fixture, more_men) in [("Scene1.dat", false), ("citybefore.01", true)] {
        let mut s = if fixture.starts_with("Scene") { Session::new_game(&g, fixture) } else { Session::load(&g, fixture) }.unwrap();
        let gang = player_gang(&s);
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        // Existing queue is fixture setup. Every edit, replacement and removal below is a drawn input control.
        for target in oi::candidates(&s.world, gang, 0, 2) {
            let card = oi::card_in(s.world.rule_size(), 0, Some(target), 0, 0, 1, 0);
            s.with_serial(|w, n| sim::plans::world::add_plan(w, lt, &card, n));
        }
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Rep(RepBtn::Orders)));
        let before = oi::plan_lines(&s.world, lt);
        let original = before[0].id;
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Edit)));
        assert!(!oi::plan_lines(&s.world, lt).iter().any(|p| p.id == original), "Edit removes old plan immediately, as 0x5B5340 does");
        assert_eq!(oi::plan_lines(&s.world, lt).len(), before.len() - 1);
        if more_men {
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Men(1))));
        }
        let _ = press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Option(0)));
        let c = o.ord.sel.as_ref().unwrap();
        let &(tx, ty) = c.layer1_cells().last().unwrap();
        o.ltmap.roof.as_mut().unwrap().centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, crate::street_balloons::now_ms());
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.as_ref().unwrap();
        let (x, y) = (v.x + tx * crate::rooftop::CELL - v.sx + 10, v.y + ty * crate::rooftop::CELL - v.sy + 5);
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        let c = o.ord.sel.as_ref().unwrap();
        assert!(c.confirm);
        let mut card = c.order_card(&s.world, 0, o.ord.men, o.ord.flags & jobcard::allowed_flags(0), o.ord.money);
        card.person = o.ord.person;
        let mut expected = s.world.clone();
        let mut serial = expected.order_serial;
        let result = oi::issue(&mut expected, gang, lt, &card, &mut serial);
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Give)));
        assert_eq!(s.world.obj(lt).links, expected.obj(lt).links);
        assert_eq!(format!("{:?}", s.world.obj(lt).data), format!("{:?}", expected.obj(lt).data));
        assert_eq!(s.world.order_serial, serial);
        eprintln!("UI_ACTION edit {fixture} (men changed: {more_men}, priority toggled, target replaced): input/API match {result:?}; queue {} -> {}", before.len(), oi::plan_lines(&s.world, lt).len());
        if o.ord.view.is_some() {
            // remove: Edit, then Cancel
            let before = oi::plan_lines(&s.world, lt).len();
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Edit)));
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Open(false))));
            assert_eq!(oi::plan_lines(&s.world, lt).len(), before - 1);
            assert!(!o.ord.open);
            eprintln!("UI_ACTION remove {fixture}: Edit then Cancel removes the old order and closes the card");
        }
    }
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn staff_input_audit() {
    use super::accountant::AccBtn;
    use super::lawyer::LawBtn;
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let fixture = "raidbefore.02";
    let mut s = Session::load(&g, fixture).expect("audit fixture");
    let acc = accountant::accountant(&s).expect("accountant");
    let mut o = Organiser::new();
    o.page = Page::Accountant;
    let mut f = Frame::new(800, 600);
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::AccOrders)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::AuditOrder)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Open)));
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Row(0))));
    let c = o.acc.card.as_ref().unwrap().clone();
    let mut expected = s.world.clone();
    let mut serial = expected.order_serial;
    let result = oi::issue_audit(&mut expected, acc, c.target.unwrap(), c.flags, &mut serial);
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::CardConfirm)));
    assert_eq!(format!("{:?}", s.world.obj(acc).data), format!("{:?}", expected.obj(acc).data));
    assert_eq!(s.world.order_serial, serial);
    assert_eq!(s.world.obj(acc).links, expected.obj(acc).links);
    eprintln!("UI_ACTION accountant audit: input/API match {result:?}");
    {
        let street_art = crate::street::StreetArt::load(&g).unwrap();
        let hb = s.world.obj(acc).data.hood_base().unwrap();
        let (gi, serial) = (hb.flags & 0x1F, hb.routes.last().map(|r| r.head.f_04).expect("queued audit"));
        let tgt = s.world.obj(c.target.unwrap()).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y)));
        print_week("accountant audit", &mut s, &street_art, gi, serial, Some(acc), tgt);
    }
    let mut done = false;
    for fixture in ["bribeafter.05", "bribebefore.04", "Week 11.011", "Week 12.012", "citybefore.01", "raidafter.03", "superrich.08", "trace18.06", "trace19.07", "trace20.09", "trace21.010", "trace23.01"] {
        let mut s = Session::load(&g, fixture).unwrap();
        if cancel_bribe_via_ui(&mut s, &art) { eprintln!("   (fixture {fixture})"); done = true; break; }
    }
    if !done { eprintln!("UI_ACTION cancel bribe: no saved fixture has an officer on the payroll"); }

    for class in 0x19..=0x1E {
        let mut s = Session::load(&g, fixture).unwrap();
        let player = s.player();
        let gang = player_gang(&s);
        let law = lawyer::lawyer(&s).expect("lawyer");
        for job in oi::lawyer_jobs(&s.world, law) { oi::lawyer_job_remove(&mut s.world, law, job.handle); }
        // Preconditions for the two alternate category buttons; these are fixture setup, not claimed UI actions.
        sim::week::gang_data_mut(&mut s.world, player).cash = 10_000_000;
        sim::week::gang_data_mut(&mut s.world, player).lawyer_weeks = if class == 0x1E { 1 } else { 0 };
        let mut race = sim::election_week::load(&s.world);
        race.gangs.iter_mut().filter(|g| **g == Some(gang)).for_each(|g| *g = None);
        if class == 0x1D { race.gangs[0] = Some(gang); }
        sim::election_week::store(&mut s.world, &race);
        let mut o = Organiser::new();
        o.page = Page::Lawyer;
        let cat = law_card::class_cat(class).unwrap();
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Law(LawBtn::Orders)));
        if !press(&mut o, &mut s, &mut f, &art, Btn::Law(LawBtn::Cat(cat))) {
            eprintln!("UI_ACTION lawyer class={class}: category disabled in fixture");
            continue;
        }
        assert_eq!(o.law.card.as_ref().unwrap().class, class);
        if class == 0x19 {
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Open)));
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Clip(ClipBtn::Row(0))));
        } else if class == 0x1A {
            let cells = law_card::grid_tiles(&o.law.police[o.law.crime]);
            let Some(&(tx, ty)) = cells.first() else { eprintln!("UI_ACTION lawyer employ police: no location in fixture"); continue };
            o.set_right(lawyer::RIGHT_MAP);
            o.draw(&mut f, &art, &s);
            let mut v = o.acc.view.expect("police City Plan");
            v.centre((tx / 5) * crate::plan::BLOCK + 16, (ty / 5) * crate::plan::BLOCK + 16, &s.world);
            o.acc.view = Some(v);
            let (x, y) = (v.x + (tx / 5) * crate::plan::BLOCK - v.sx + 16, v.y + (ty / 5) * crate::plan::BLOCK - v.sy + 16);
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
        }
        let c = o.law.card.as_ref().unwrap().clone();
        let mut expected = s.world.clone();
        let mut serial = expected.order_serial;
        let mut head = oi::lawyer_head(&expected, class, c.price, Some(&c.tiles), c.flags, &mut serial);
        let given = oi::lawyer_give(&mut expected, law, &mut head, c.target.filter(|_| class == 0x19), &mut serial);
        let code = oi::lawyer_check_player(&mut expected, player, law);
        if code < 0 { oi::lawyer_job_remove(&mut expected, law, given.handle); }
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Acc(AccBtn::CardConfirm)));
        assert_eq!(format!("{:?}", s.world.obj(law).data), format!("{:?}", expected.obj(law).data), "lawyer class={class}");
        assert_eq!(s.world.order_serial, serial);
        assert_eq!(s.world.obj(law).links, expected.obj(law).links);
        eprintln!("UI_ACTION lawyer class={class}: input/API match check={code}");
        if matches!(class, 0x19 | 0x1A) && code >= 0 {
            let street_art = crate::street::StreetArt::load(&g).unwrap();
            let gi = s.world.obj(law).data.hood_base().unwrap().flags & 0x1F;
            let tgt = c.target.filter(|_| class == 0x19).and_then(|p| s.world.obj(p).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y))));
            let cash = s.cash();
            print_week(if class == 0x19 { "lawyer bribe officials" } else { "lawyer employ police" }, &mut s, &street_art, gi, -1, Some(law), tgt);
            eprintln!("   class={class}: payroll total after the week {} (entries {}), cash {} -> {}", res::payroll_total(&s.world, law), res::bribes(&s.world, law).len(), cash, s.cash());
            s.close_week_box();
            if !cancel_bribe_via_ui(&mut s, &art) { eprintln!("UI_ACTION cancel bribe: nobody on the payroll after the week (class {class})"); }
        }
    }
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn building_input_audit() {
    use sim::{building_window as bw, buildings as b};
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    for zone in [0x64, 0x65, 0x66, 0x67] {
        let mut found = None;
        'fixtures: for fixture in ["citybefore.01", "Week 11.011", "raidbefore.02", "superrich.08", "Week 12.012", "bribeafter.05", "trace18.06", "trace19.07", "trace20.09", "trace21.010", "trace23.01"] {
            let mut s = Session::load(&g, fixture).unwrap();
            let player = s.player();
            let (tw, th) = crate::street::city_size(&s.world);
            for y in 0..th {
                for x in 0..tw {
                    if let Some(v) = bw::view(&mut s.world, x as i16, y as i16, player) {
                        if v.buttons.is_some_and(|bs| match zone { 0x64 => bs.open.is_some(), 0x65 => bs.works.is_some(), 0x66 => bs.shut_down, _ => bs.sell }) {
                            found = Some((s, x as i16, y as i16, fixture));
                            break 'fixtures;
                        }
                    }
                }
            }
        }
        let Some((mut s, tx, ty, fixture)) = found else { eprintln!("UI_ACTION building zone={zone}: unavailable in every fixture"); continue };
        eprintln!("UI_ACTION building zone={zone}: fixture {fixture} tile ({tx},{ty})");
        let mut win = crate::building_win::BuildingWin::open(&mut s, tx, ty).unwrap();
        let mut f = Frame::new(800, 600);
        win.draw(&mut f, &art, &s);
        let find = |win: &crate::building_win::BuildingWin, zone| (0..600).find_map(|y| (0..800).find_map(|x| (win.zone(x, y) == Some(zone)).then_some((x, y))));
        let (x, y) = find(&win, zone).expect("enabled building action hit region");
        let mut expected = s.world.clone();
        match zone {
            0x64 => { b::set_open(&mut expected, tx, ty, b::flags_at(&s.world, tx, ty).unwrap() & b::OPEN == 0); }
            0x65 => { b::set_works(&mut expected, tx, ty, !b::works_at(&s.world, tx, ty).unwrap()); }
            0x66 => { b::shut_down(&mut expected, tx, ty); }
            _ => { b::sell(&mut expected, tx, ty); }
        }
        win.click(&mut s, x, y);
        win.release_at(&mut s, x, y);
        if zone >= 0x66 {
            win.draw(&mut f, &art, &s);
            let (x, y) = win.audit_yes_point().expect("building confirmation Yes");
            win.click(&mut s, x, y);
            win.release_at(&mut s, x, y);
        }
        assert_eq!(b::flags_at(&s.world, tx, ty), b::flags_at(&expected, tx, ty));
        assert_eq!(b::works_at(&s.world, tx, ty), b::works_at(&expected, tx, ty));
        eprintln!("UI_ACTION building zone={zone}: input/API match");
    }
}

/// What one gang member did in the week (observations, never parity assertions: an indoor actor is legitimately
/// absent from the street list).
#[derive(Default, Debug)]
struct Walker {
    class: String,
    ordered_samples: usize,
    positions: std::collections::HashSet<(i16, i16)>,
    last: Option<(i16, i16)>,
    max_jump: i32,
    drawn: usize,
    riding: usize,
    moving_undrawn: usize,
    undrawn_on_street: usize,
    min_dist: i32,
    draw_samples: usize,
}

/// Runs the week (after `Session::hit_the_streets`, exactly as the window loop's week processing then ticks do) and
/// follows every member of gang `gi` who has the order with serial `serial` (the plan's `+4`, kept by the copies) in his current order or his queue. `target` is the
/// order's tile. Returns the ordered members' observations by object id.
fn week_audit(s: &mut Session, art: &crate::street::StreetArt, gi: u32, serial: i16, always: Option<ObjId>, target: Option<(i32, i32)>) -> Vec<(ObjId, Walker)> {
    s.hit_the_streets();
    let mut walkers: std::collections::BTreeMap<u32, Walker> = Default::default();
    let members: Vec<ObjId> = s.world.objects.iter().enumerate().map(|(i, _)| ObjId(i as u32)).filter(|&id| {
        !s.world.is_removed(id) && s.world.obj(id).data.hood_base().is_some_and(|h| h.flags & 0x1F == gi && !matches!(s.world.obj(id).class, Class::Gang))
    }).collect();
    let ordered = |w: &World, id: ObjId| {
        if always == Some(id) { return true }
        let hb = w.obj(id).data.hood_base().unwrap();
        hb.routes.iter().any(|r| r.head.f_04 == serial) || hb.base.base.route.as_ref().is_some_and(|r| r.head.f_04 == serial)
    };
    for tick in 0..24_000u32 {
        if tick % 20 == 0 {
            for &id in &members {
                if s.world.is_removed(id) { continue; }
                let is_ordered = ordered(&s.world, id);
                let w = walkers.entry(id.0).or_default();
                if w.class.is_empty() { w.class = format!("{:?}", s.world.obj(id).class); w.min_dist = i32::MAX; }
                let Some(e) = s.world.obj(id).data.entity() else { continue };
                let pos = (e.pos.x, e.pos.y);
                if is_ordered { w.ordered_samples += 1; }
                if is_ordered && pos.0 >= 0 {
                    if let Some(l) = w.last { w.max_jump = w.max_jump.max((i32::from(l.0) - i32::from(pos.0)).abs().max((i32::from(l.1) - i32::from(pos.1)).abs())); }
                    w.positions.insert(pos);
                    if let Some((tx, ty)) = target { w.min_dist = w.min_dist.min((tx - i32::from(pos.0)).abs().max((ty - i32::from(pos.1)).abs())); }
                }
                if pos.0 >= 0 { w.last = Some(pos); }
            }
        }
        if tick % 300 == 0 {
            let mut shown = 0;
            for &id in &members {
                if shown >= 2 || s.world.is_removed(id) || !ordered(&s.world, id) { continue }
                let Some(e) = s.world.obj(id).data.entity() else { continue };
                let (px, py) = (i32::from(e.pos.x), i32::from(e.pos.y));
                if px < 0 { continue }
                shown += 1;
                let sm = crate::street_draw::StreetMap::new(&s.world);
                let (sx, sy) = crate::street::StreetView::scroll_for(px * 0x60 + 0x30, py * 0x60 + 0x30, 632, 400, false);
                let view = crate::street::StreetView { sx, sy, w: 632, h: 400, flip: false };
                let mut canvas = crate::street_draw::Canvas::new(632, 400);
                let (items, objects) = crate::street_draw::draw(&mut canvas, art, &s.world, &sm, &view, &crate::street_draw::DrawOpts::default());
                let w = walkers.get_mut(&id.0).unwrap();
                w.draw_samples += 1;
                let on_foot = items.iter().any(|i| i.thing == crate::street::Thing::Obj(id));
                let in_car = objects.all.iter().any(|d| d.rider.as_ref().is_some_and(|r| r.id == id) || matches!(d.thing, crate::street::Thing::Obj(cid) if sim::car_riders::passengers(&s.world, cid).contains(&id)));
                let in_car = in_car || (!on_foot && s.world.objects.iter().enumerate().any(|(i, o)| matches!(o.class, Class::Car | Class::Truck) && !s.world.is_removed(ObjId(i as u32)) && sim::car_riders::passengers(&s.world, ObjId(i as u32)).contains(&id)));
                if !on_foot && !in_car && w.undrawn_on_street < 2 && std::env::var_os("UI_ORDER_DBG").is_some() {
                    let cars: Vec<(u32, Vec<u32>)> = s.world.objects.iter().enumerate().filter(|(i, o)| matches!(o.class, Class::Car | Class::Truck) && !s.world.is_removed(ObjId(*i as u32))).map(|(i, _)| (i as u32, sim::car_riders::passengers(&s.world, ObjId(i as u32)).into_iter().map(|p| p.0).collect::<Vec<_>>())).filter(|(_, p)| !p.is_empty() && p.iter().any(|&q| members.iter().any(|m| m.0 == q))).collect();
                    let e = s.world.obj(id).data.entity().unwrap();
                    eprintln!("DBGHOOD tick={tick} hood={} pos=({},{}) f_11={} life={:?} cars_with_gang_passengers={cars:?}", id.0, e.pos.x, e.pos.y, e.f_11, s.world.obj(id).data.life_state());
                }
                w.drawn += usize::from(on_foot);
                w.riding += usize::from(in_car);
                if !on_foot && !in_car && w.positions.len() > 1 { w.moving_undrawn += 1; }
                if !on_foot && !in_car && sim::map::Map::from_world(&s.world).tile(px, py).is_some_and(|t| t.kind == sim::map::kind::STREET) { w.undrawn_on_street += 1; }
            }
        }
        if s.tick() { break; }
    }
    walkers.into_iter().filter(|(_, w)| w.ordered_samples > 0).map(|(i, w)| (ObjId(i), w)).collect()
}

fn print_week(label: &str, s: &mut Session, art: &crate::street::StreetArt, gi: u32, serial: i16, always: Option<ObjId>, target: Option<(i32, i32)>) {
    for (id, w) in &week_audit(s, art, gi, serial, always, target) {
        eprintln!("UI_ORDER_WEEK {label} person={} {} ordered_samples={} distinct_positions={} max_jump_per_20_ticks={} nearest_to_target={} drawn={}/{} in_car={} moving_but_undrawn={} undrawn_on_a_street_tile={}",
            id.0, w.class, w.ordered_samples, w.positions.len(), w.max_jump, if w.min_dist == i32::MAX { -1 } else { w.min_dist }, w.drawn, w.draw_samples, w.riding, w.moving_undrawn, w.undrawn_on_street);
    }
    for c in reports::cards(&s.world, player_gang(s), 1, 0, 0) {
        eprintln!("   LAST_WEEK_CARD {label} {:?}", c.rows);
    }
}

/// Un-bribe from the accountant page's payroll tab: the first officer's Fire button, against `res::cancel_bribe_of`.
fn cancel_bribe_via_ui(s: &mut Session, art: &Art) -> bool {
    use super::accountant::AccBtn;
    let mut o = Organiser::new();
    o.page = Page::Accountant;
    let mut f = Frame::new(800, 600);
    if !(press(&mut o, s, &mut f, art, Btn::Clip(ClipBtn::AccTab(2))) && press(&mut o, s, &mut f, art, Btn::Clip(ClipBtn::Row(0)))) { return false; }
    let law = lawyer::lawyer(s).unwrap();
    let person = o.acc.officer.expect("payroll officer card");
    let mut expected = s.world.clone();
    assert!(res::cancel_bribe_of(&mut expected, law, person));
    assert!(press(&mut o, s, &mut f, art, Btn::Acc(AccBtn::Fire)));
    assert_eq!(res::payroll_of(&s.world, law, person), res::payroll_of(&expected, law, person));
    assert_eq!(format!("{:?}", s.world.obj(law).data), format!("{:?}", expected.obj(law).data));
    eprintln!("UI_ACTION cancel bribe (un-bribe from the payroll): input/API match");
    true
}

/// The first three tabs of the book on the Resources page: the one of the holder's kind does nothing, the others open
/// their pages (0x5E98F0 zones 0x2BC..0x2BE). They chose another holder instead, so the page could not be left there.
#[test]
fn the_tabs_lead_from_the_resources_page_to_their_pages() {
    let Ok(g) = formats::GameDir::locate(&[]) else { return };
    if !g.has_executable() {
        return;
    }
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let pages = [Page::Lieutenants, Page::Accountant, Page::Lawyer];
    let mut seen = [false; 3];
    for n in 1..=10 {
        let Ok(mut s) = Session::new_game(&g, &format!("Scene{n}.dat")) else { continue };
        let men = ["t1f_a", "t1a", "t1b"].map(|l| s.world.obj(super::player_gang(&s)).child_list(l).first().copied());
        for (kind, man) in men.into_iter().enumerate() {
            let Some(man) = man else { continue };
            for k in 0..3 {
                let mut o = Organiser::new();
                let mut f = Frame::new(800, 600);
                (o.page, o.holder) = (Page::Resources, Some(man));
                o.draw(&mut f, &art, &s);
                let &(x, y, w, h, _) = o.buttons.iter().find(|b| b.4 == Btn::Nav(k as u8)).unwrap();
                o.click(&mut s, x + w / 2, y + h / 2);
                o.release(&mut s, x + w / 2, y + h / 2);
                let want = if k == kind { (Page::Resources, Some(man)) } else { (pages[k], Some(man)) };
                assert_eq!((o.page, o.holder), want, "Scene{n}: holder kind {kind}, tab {k}");
            }
            seen[kind] = true;
        }
    }
    assert_eq!(seen, [true; 3], "a scenario with each kind of man");
}

/// Black market buys through the drawn controls: mode 1 vehicles / 2 weapons, `n` times item 0 for the holder.
fn market_buy(o: &mut Organiser, s: &mut Session, f: &mut Frame, art: &Art, mode: u8, n: usize) {
    o.page = Page::Lieutenants;
    assert!(press(o, s, f, art, Btn::Mode(mode)));
    assert!(press(o, s, f, art, Btn::Market(true)));
    for _ in 0..n {
        o.buy = None;
        assert!(press(o, s, f, art, Btn::Res(Res::Pick(0))));
        assert!(press(o, s, f, art, Btn::Res(Res::Accept)));
    }
    o.buy = None;
}

fn answer_yes(o: &mut Organiser, s: &mut Session, f: &mut Frame, art: &Art) {
    o.draw(f, art, s);
    let bx = o.boxes.iter().rev().find(|b| b.frames.iter().any(|&fr| super::confirm::answer(fr) == 2)).expect("a box with a Yes button");
    let (id, k) = (bx.id, bx.frames.iter().position(|&fr| super::confirm::answer(fr) == 2).unwrap());
    assert!(press(o, s, f, art, Btn::BoxBtn(id, k as u8)));
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn personnel_input_audit() {
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    for sack in [false, true] {
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let lt = o.card_lt(&s).unwrap();
        let gang = player_gang(&s);
        let mut expected = s.world.clone();
        if sack {
            assert!(actions::sack(&mut expected, gang, lt));
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Act(Act::Sack)));
            assert!(o.box_open());
            answer_yes(&mut o, &mut s, &mut f, &art);
        } else {
            let hood = actions::demote(&mut expected, gang, lt).unwrap();
            actions::note_demoted(&mut expected, gang, hood);
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::LtDemote));
        }
        assert_eq!(format!("{:?}", s.world.obj(gang).children), format!("{:?}", expected.obj(gang).children));
        assert_eq!(s.world.is_removed(lt), expected.is_removed(lt));
        eprintln!("UI_ACTION {}: input/API match", if sack { "sack lieutenant" } else { "demote lieutenant" });
    }
    for (class, cat, destination) in [(Class::T1A, 0, 0), (Class::T1B, 1, 0), (Class::Hood, 2, 0), (Class::Hood, 2, 1), (Class::Hood, 2, 2)] {
        let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
        let gang = player_gang(&s);
        let candidate = s.world.objects.iter().enumerate().find(|(i, obj)| obj.class == class && !s.world.is_removed(ObjId(*i as u32)) && obj.owner.map(|o| o.0) != Some(gang)).map(|(i, _)| ObjId(i as u32)).expect("candidate actor for fixture");
        // Only the candidate-list precondition is injected; selection, hire and confirmation use drawn controls.
        actions::attach(&mut s.world, candidate, gang, "any");
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.page = Page::Recruit;
        o.draw(&mut f, &art, &s);
        if o.rec_cat != cat { assert!(press(&mut o, &mut s, &mut f, &art, Btn::RecCat(cat))); }
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Person(candidate)));
        let lt0 = s.world.obj(gang).child_list("t1f_a")[0];
        if destination == 2 { let _ = press(&mut o, &mut s, &mut f, &art, Btn::TeamLt(lt0)); }
        let hire = match destination { 1 => Hire::Lieutenant, 2 => Hire::Team(o.lt.unwrap_or(lt0)), _ => Hire::Pool };
        let mut expected = s.world.clone();
        actions::hire(&mut expected, gang, candidate, hire).unwrap();
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Act(Act::Hire(hire))));
        if o.box_open() { answer_yes(&mut o, &mut s, &mut f, &art); }
        assert_eq!(format!("{:?}", s.world.obj(gang).children), format!("{:?}", expected.obj(gang).children));
        assert_eq!(s.world.obj(candidate).owner, expected.obj(candidate).owner);
        eprintln!("UI_ACTION hire class={class:?} destination={destination}: input/API match");
    }
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let gang = player_gang(&s);
    let mut o = Organiser::new();
    let mut f = Frame::new(800, 600);
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Mode(0)));
    let hood = pool_hoods(&s.world, gang, usize::from(o.hl_skill)).first().copied().expect("pool hood");
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::Person(hood)));
    let mut expected = s.world.clone();
    actions::promote(&mut expected, gang, hood).unwrap();
    assert!(press(&mut o, &mut s, &mut f, &art, Btn::PromoteHood));
    if o.box_open() { answer_yes(&mut o, &mut s, &mut f, &art); }
    assert_eq!(format!("{:?}", s.world.obj(gang).children), format!("{:?}", expected.obj(gang).children));
    eprintln!("UI_ACTION promote hood: input/API match");
}

fn two_offers(g: &formats::GameDir, file: &str) -> (Session, Vec<ObjId>) {
    let mut s = Session::new_game(g, file).unwrap();
    let gang = player_gang(&s);
    assert!(s.world.obj(gang).child_list("any").is_empty());
    let offers: Vec<_> = s.world.lists.mixed_a.iter().copied()
        .filter(|&id| s.world.obj(id).class == Class::Hood).take(2).collect();
    assert_eq!(offers.len(), 2);
    for &id in &offers {
        s.world.lists.mixed_a.retain(|&other| other != id);
        actions::attach(&mut s.world, id, gang, "any");
    }
    (s, offers)
}

/// 0x602230 also runs after an individual hire. Only the final candidate closes the page.
#[test]
#[ignore = "requires installed scenario data"]
fn individual_hire_leaves_empty_recruit_page() {
    let g = formats::test_game_dir().expect("select installed game");
    let tables = formats::tables::Tables::load(&g).unwrap();
    for destination in 0..3 {
        let (mut s, offers) = two_offers(&g, &tables.scenarios[1].file);
        let gang = player_gang(&s);
        let lt = s.world.obj(gang).child_list("t1f_a")[0];
        let mut o = Organiser::new();
        o.page = Page::Recruit;
        o.act_on(&mut s, Act::Hire(Hire::Pool), offers[0]);
        assert_eq!(o.page, Page::Recruit);
        assert_eq!(s.world.obj(gang).child_list("any"), &[offers[1]]);
        let to = match destination {
            0 => Hire::Pool,
            1 => Hire::Team(lt),
            _ => Hire::Lieutenant,
        };
        o.act_on(&mut s, Act::Hire(to), offers[1]);
        assert!(s.world.obj(gang).child_list("any").is_empty());
        assert_eq!(o.page, Page::Lieutenants, "{to:?}");
    }
}

/// #77, 0x681980. The last group leaves the candidate page on release.
#[test]
#[ignore = "requires installed scenario data"]
fn hire_all_leaves_empty_recruit_page() {
    let g = formats::test_game_dir().expect("select installed game");
    let tables = formats::tables::Tables::load(&g).unwrap();
    let (mut s, offers) = two_offers(&g, &tables.scenarios[1].file);
    let gang = player_gang(&s);
    let mut o = Organiser::new();
    o.page = Page::Recruit;
    o.small = false;
    o.buttons.push((100, 100, 40, 20, Btn::Act(Act::HireAll)));
    o.click(&mut s, 110, 110);
    assert_eq!(o.page, Page::Recruit);
    assert_eq!(s.world.obj(gang).child_list("any").len(), 2);
    o.release(&mut s, 110, 110);
    assert!(s.world.obj(gang).child_list("any").is_empty());
    assert!(offers.iter().all(|id| s.world.obj(gang).child_list("hoods_a").contains(id)));
    assert_eq!(o.page, Page::Lieutenants);
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn squad_hood_input_audit() {
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    for name in ["sack", "kill", "to pool", "promote", "give to the next lieutenant", "give a pool hood", "hire all"] {
        let mut s = Session::load(&g, "citybefore.01").unwrap();
        let gang = player_gang(&s);
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let Some(lt) = o.card_lt(&s) else { eprintln!("UI_ACTION squad {name}: no lieutenant card"); continue };
        let rows = squad_rows(&s.world, lt);
        let mut expected = s.world.clone();
        let (hood, btn, ok) = match name {
            "sack" | "kill" | "to pool" | "promote" => {
                let Some(&h) = rows.first() else { eprintln!("UI_ACTION squad {name}: no squad hood in fixture"); continue };
                assert!(press(&mut o, &mut s, &mut f, &art, Btn::Person(h)));
                match name {
                    "sack" => (h, Btn::Act(Act::Sack), actions::sack(&mut expected, gang, h)),
                    "kill" => (h, Btn::Act(Act::Kill), actions::kill(&mut expected, gang, h)),
                    "to pool" => (h, Btn::Act(Act::ToPool), actions::send_to_pool(&mut expected, gang, h).is_ok()),
                    _ => (h, Btn::Act(Act::Promote), actions::promote(&mut expected, gang, h).is_ok()),
                }
            }
            "give to the next lieutenant" => {
                let lts = s.world.obj(gang).child_list("t1f_a").to_vec();
                let Some(&other) = lts.iter().find(|&&l| l != lt) else { eprintln!("UI_ACTION squad {name}: single lieutenant"); continue };
                let Some(&h) = rows.first() else { eprintln!("UI_ACTION squad {name}: no squad hood in fixture"); continue };
                assert!(press(&mut o, &mut s, &mut f, &art, Btn::Person(h)));
                let _ = press(&mut o, &mut s, &mut f, &art, Btn::Swap);
                let _ = press(&mut o, &mut s, &mut f, &art, Btn::SwapTo(other));
                (h, Btn::MoveHood(other), actions::assign(&mut expected, gang, h, other).is_ok())
            }
            "give a pool hood" => {
                assert!(press(&mut o, &mut s, &mut f, &art, Btn::Mode(0)));
                let Some(&h) = pool_hoods(&s.world, gang, usize::from(o.hl_skill)).first() else { eprintln!("UI_ACTION squad {name}: no pool hood"); continue };
                assert!(press(&mut o, &mut s, &mut f, &art, Btn::Person(h)));
                (h, Btn::Send(lt), actions::assign(&mut expected, gang, h, lt).is_ok())
            }
            _ => {
                o.page = Page::Recruit;
                actions::hire_all(&mut expected, gang);
                (lt, Btn::Act(Act::HireAll), true)
            }
        };
        if !press(&mut o, &mut s, &mut f, &art, btn) { eprintln!("UI_ACTION squad {name}: button {btn:?} is not drawn for this selection"); continue }
        if o.box_open() { answer_yes(&mut o, &mut s, &mut f, &art); }
        let same = format!("{:?}", s.world.obj(gang).children) == format!("{:?}", expected.obj(gang).children) && s.world.is_removed(hood) == expected.is_removed(hood) && s.world.obj(hood).owner == expected.obj(hood).owner;
        eprintln!("UI_ACTION squad {name}: API ok={ok}, input/API {}", if same { "match" } else { "MISMATCH" });
        assert!(same, "squad {name}");
    }
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn goto_week_map_input_audit() {
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    let street_art = crate::street::StreetArt::load(&g).unwrap();
    for (fixture, car) in [("Scene1.dat", false), ("citybefore.01", false), ("citybefore.01", true), ("Week 11.011", false)] {
        let mut s = if fixture.starts_with("Scene") { Session::new_game(&g, fixture) } else { Session::load(&g, fixture) }.unwrap();
        let mut o = Organiser::new();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let lt = o.card_lt(&s).unwrap();
        if car {
            let player = s.player();
            sim::week::gang_data_mut(&mut s.world, player).cash = 1_000_000;
            o.page = Page::Resources;
            market_buy(&mut o, &mut s, &mut f, &art, 1, 2);
            assert!(res::count_vehicles(&s.world, lt, 0) > 0);
            o.page = Page::Lieutenants;
        }
        for b in [Btn::Rep(RepBtn::Orders), Btn::Rep(RepBtn::Cat(1)), Btn::Rep(RepBtn::Verb(4))] {
            assert!(press(&mut o, &mut s, &mut f, &art, b));
        }
        let c = o.ord.sel.as_ref().unwrap();
        let cells = c.layer1_cells();
        let here = s.world.obj(lt).data.entity().unwrap().pos.clone();
        let &(tx, ty) = cells.iter().filter(|&&(x, y)| (x - i32::from(here.x)).abs().max((y - i32::from(here.y)).abs()) > 8).min_by_key(|&&(x, y)| (x - i32::from(here.x)).abs() + (y - i32::from(here.y)).abs()).expect("Go to target");
        o.ltmap.roof.as_mut().unwrap().centre_on(tx * 0x60 + 0x30, ty * 0x60 + 0x30, 3, crate::street_balloons::now_ms());
        o.draw(&mut f, &art, &s);
        let v = o.ltmap.roof.as_ref().unwrap();
        let (x, y) = (v.x + tx * crate::rooftop::CELL - v.sx + 10, v.y + ty * crate::rooftop::CELL - v.sy + 5);
        o.click(&mut s, x, y);
        o.release(&mut s, x, y);
        assert!(o.ord.sel.as_ref().unwrap().confirm);
        let mut card = o.ord.sel.as_ref().unwrap().order_card(&s.world, 0, o.ord.men, 0, 0);
        card.person = o.ord.person;
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Ord(OrdBtn::Give)));
        assert!(o.ord.view.is_some(), "order was accepted: {}", o.ord.msg);
        eprintln!("UI_WEEK fixture={fixture} car={car} lieutenant at ({},{}) target=({tx},{ty})", here.x, here.y);
        report_week(&mut s, &street_art, lt, 0, &card);
    }
}

/// Prints the This Week's Orders card of the plan, runs the week and prints every ordered member's observations and
/// Last Week's Orders cards.
fn report_week(s: &mut Session, art: &crate::street::StreetArt, lt: ObjId, kind: u8, card: &sim::plans::world::OrderCard) {
    let gang = player_gang(s);
    for c in reports::cards(&s.world, gang, 0, 0, 0) {
        eprintln!("   THIS_WEEK_CARD kind={kind} {:?}", c.rows);
    }
    let gi = s.world.obj(lt).data.hood_base().unwrap().flags & 0x1F;
    let target = (card.pos.x >= 0).then(|| (i32::from(card.pos.x), i32::from(card.pos.y))).or_else(|| card.target.and_then(|p| s.world.obj(p).data.entity().map(|e| (i32::from(e.pos.x), i32::from(e.pos.y)))));
    let serial = match &s.world.obj(lt).data { ObjData::T1F(f) => f.plans_a.last().map(|p| p.head.f_04), _ => None }.expect("the plan just given");
    let obs = week_audit(s, art, gi, serial, None, target);
    if obs.is_empty() { eprintln!("UI_ORDER_WEEK kind={kind}: NOBODY ever had this order in hand (target {target:?})"); }
    for (id, w) in &obs {
        eprintln!("UI_ORDER_WEEK kind={kind} person={} {} ordered_samples={} distinct_positions={} max_jump_per_20_ticks={} nearest_to_target={} drawn={}/{} in_car={} moving_but_undrawn={} undrawn_on_a_street_tile={}",
            id.0, w.class, w.ordered_samples, w.positions.len(), w.max_jump, if w.min_dist == i32::MAX { -1 } else { w.min_dist }, w.drawn, w.draw_samples, w.riding, w.moving_undrawn, w.undrawn_on_street);
    }
    for c in reports::cards(&s.world, gang, 1, 0, 0) {
        eprintln!("   LAST_WEEK_CARD kind={kind} {:?}", c.rows);
    }
}

#[test]
#[ignore = "requires installed original data; run with --ignored --nocapture"]
fn resource_and_diplomacy_input_audit() {
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let mut o = Organiser::new();
    let mut f = Frame::new(800, 600);
    o.page = Page::Gangs;
    let mut offers = 0;
    for target in 0..4 {
        if !press(&mut o, &mut s, &mut f, &art, Btn::GangTab(target)) { continue; }
        for stance in 0..5 {
            o.draw(&mut f, &art, &s);
            if !o.buttons.iter().any(|r| r.4 == Btn::Offer(target, stance)) { continue; }
            let gang = player_gang(&s);
            let mut expected = s.world.clone();
            actions::set_offer(&mut expected, gang, target, stance);
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Offer(target, stance)));
            assert_eq!(format!("{:?}", s.world.obj(gang).data), format!("{:?}", expected.obj(gang).data));
            offers += 1;
            eprintln!("UI_ACTION diplomacy target={target} stance={stance}: input/API match");
        }
    }
    assert!(offers > 0, "diplomacy offers were not exercised");
    o.page = Page::Resources;
    o.market = true;
    o.res_mode_set = true;
    let player = s.player();
    sim::week::gang_data_mut(&mut s.world, player).cash = 1_000_000;
    for (mode, weapons, count) in [(0, true, 6), (1, false, 3)] {
        o.res_mode = mode;
        o.buy = None;
        o.sell = false;
        for k in 0..count {
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::Pick(k))));
            assert_eq!((o.buy, o.sell), (Some(k), false), "buy selection for item {k}");
            let gang = player_gang(&s);
            let holder = o.holder.unwrap();
            let mut expected = s.world.clone();
            if weapons { res::buy_weapon(&mut expected, gang, holder, k).unwrap(); }
            else { res::buy_vehicle(&mut expected, gang, holder, k).unwrap(); }
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::Accept)));
            let held = |w: &World| if weapons { res::held(w, holder, k) as usize } else { res::count_vehicles(w, holder, k) };
            assert_eq!(held(&s.world), held(&expected));
            assert_eq!(s.cash(), sim::week::gang_data(&expected, player).cash as i32);
            let out = if weapons { Res::WeaponOut(k) } else { Res::VehicleOut(k) };
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(out)));
            let mut expected = s.world.clone();
            if weapons { res::sell_weapon(&mut expected, gang, holder, k).unwrap(); }
            else { res::sell_vehicle(&mut expected, gang, holder, k).unwrap(); }
            assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::Accept)));
            assert_eq!(held(&s.world), held(&expected));
            assert_eq!(s.cash(), sim::week::gang_data(&expected, player).cash as i32);
            eprintln!("UI_ACTION weapons={weapons} item={k}: buy/sell input/API match");
        }
    }
    // the gang's stock <-> the holder (the arrows of the stock page): take back and give again
    for (mode, weapons) in [(0, true), (1, false)] {
        o.market = true;
        o.res_mode = mode;
        o.buy = None;
        o.sell = false;
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::Pick(0))));
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(Res::Accept)));
        o.buy = None;
        o.market = false;
        let (gang, holder) = (player_gang(&s), o.holder.unwrap());
        let held = |w: &World| if weapons { res::held(w, holder, 0) as usize } else { res::count_vehicles(w, holder, 0) };
        let mut expected = s.world.clone();
        if weapons { res::take_weapon(&mut expected, gang, holder, 0).unwrap(); } else { res::take_vehicle(&mut expected, gang, holder, 0).unwrap(); }
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(if weapons { Res::WeaponOut(0) } else { Res::VehicleOut(0) })));
        assert_eq!(held(&s.world), held(&expected));
        assert_eq!(res::stock(&s.world, gang, 0), res::stock(&expected, gang, 0));
        let mut expected = s.world.clone();
        if weapons { res::give_weapon(&mut expected, gang, holder, 0).unwrap(); } else { res::give_vehicle(&mut expected, gang, holder, 0).unwrap(); }
        assert!(press(&mut o, &mut s, &mut f, &art, Btn::Res(if weapons { Res::WeaponIn(0) } else { Res::VehicleIn(0) })));
        assert_eq!(held(&s.world), held(&expected));
        assert_eq!(res::stock(&s.world, gang, 0), res::stock(&expected, gang, 0));
        eprintln!("UI_ACTION weapons={weapons}: stock take back / give to holder input/API match");
    }
}


/// #83. The pool and gang lists share the same four portrait targets.
#[test]
#[ignore = "requires installed scenario and interface data"]
fn member_card_selects_only_the_portrait() {
    let g = formats::test_game_dir().expect("select installed game");
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let tables = formats::tables::Tables::load(&g).unwrap();
    let s = Session::new_game(&g, &tables.scenarios[1].file).unwrap();
    let leader = s.world.obj(player_gang(&s)).child_list("t1f_a")[0];
    let members = squad_rows(&s.world, leader);
    assert!(members.len() >= 4);
    let mut f = Frame::new(800, 600);
    for own in [false, true] {
        let mut o = Organiser::new();
        o.page = if own { Page::Lieutenants } else { Page::Gangs };
        assert!(o.hood_list_rec(&mut f, &art, &s, members.clone(), own));
        let page = crate::org_rec::hoodlist_page().unwrap();
        for (card, &member) in page.cards.iter().zip(&members) {
            let (x, y) = card.portrait.at(&f, o.ox, o.oy);
            let n = crate::portrait::SIZE;
            let target = Some(Btn::Person(member));
            assert_eq!(o.hit(x, y), target);
            assert_eq!(o.hit(x + n - 1, y + n - 1), target);
            assert_ne!(o.hit(x + n, y + n / 2), target);
            assert_ne!(o.hit(x + n + n / 2, y + n / 2), target);
        }
    }
}

/// Discussion 15 round 6: one line of witness and "won't pay" counts of a world (`me` = the player's gang slot).
/// Police (p) / F.B.I. (f) events: live, with a witness, witness links; events in court (state 5) with witnesses;
/// court cases (chunk 16) whose event has a witness; civilians with the witness flag (`+0x64` 0x10000, 0x723AC0);
/// civilians the player's gang can see as witnesses (`+0x64` bits 13..15 = slot + 1, 0x5DDC60, set by a DA bribe
/// 0x5DDCD0); building anchors with the refused-protection flag (tile vt `+0x88` bit 3), all and the player's.
fn d15w_census(w: &World, me: usize) -> String {
    let mut out = String::new();
    let (mut court, mut court_wit) = (0, 0);
    for (tag, owner) in [("p", w.lists.t21), ("f", w.lists.t22)] {
        let (mut n, mut with, mut links) = (0, 0, 0);
        if let Some(o) = owner {
            for &e in w.obj(o).child_list("events") {
                if w.is_removed(e) {
                    continue;
                }
                let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
                let k = sim::court_week::linked(w, e, "+0x1C").len();
                n += 1;
                with += usize::from(k > 0);
                links += k;
                if d.bits_14a & 0x1F == 5 {
                    court += 1;
                    court_wit += usize::from(k > 0);
                }
            }
        }
        out += &format!(" {tag}:ev={n} wit_ev={with} wit={links}");
    }
    let cases = w.game.chunk16.len();
    let case_wit = w
        .game
        .chunk16
        .iter()
        .filter_map(|c| sim::court_week::find_event(w, c.b[2] != 0, c.v4))
        .filter(|&e| !sim::court_week::linked(w, e, "+0x1C").is_empty())
        .count();
    let (mut flagged, mut shown) = (0, 0);
    for i in 0..w.objects.len() {
        let id = ObjId(i as u32);
        if w.is_removed(id) {
            continue;
        }
        let f = sim::tick::order_chain::flags64(w, id);
        flagged += usize::from(f & sim::tick::order_chain::WITNESS != 0);
        shown += usize::from((f >> 13) & 7 == me as u32 + 1);
    }
    let links = w.tile_links.link_map();
    let boss = w.gangs.get(me).map(|g| g.boss);
    let bw = w.game.city.blocks_w as usize;
    let (mut wp_all, mut wp_me) = (0, 0);
    for (bi, b) in w.game.city.blocks.iter().enumerate() {
        for (k, t) in b.tiles.iter().enumerate() {
            if !(1..=9).contains(&t.kind) || ((t.kind == 3 || t.kind == 9) && t.a != -1) {
                continue;
            }
            let (x, y) = ((bi % bw) * 5 + k % 5, (bi / bw) * 5 + k / 5);
            if sim::buildings::flags_at(w, x as i16, y as i16).unwrap_or(0) & 8 == 0 {
                continue;
            }
            wp_all += 1;
            if links.get(&(bi as u32, k as u8)).and_then(|l| l.1.obj()) == boss {
                wp_me += 1;
            }
        }
    }
    out += &format!(" court_ev={court} court_wit_ev={court_wit} cases={cases} case_wit={case_wit} civ_witness_flag={flagged} shown_to_player={shown} wontpay_all={wp_all} wontpay_player={wp_me}");
    out
}

/// Discussion 15 round 6, saves: [`d15w_census`] of each save in `D15_SAVES` (comma list of paths or names).
#[test]
#[ignore = "requires copied installation and D15_SAVES; run with --ignored --nocapture"]
fn discussion15_witness_census_saves() {
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    for name in std::env::var("D15_SAVES").expect("D15_SAVES").split(',') {
        match Session::load(&g, name) {
            Ok(s) => eprintln!("D15WSAVE {name}: week {}{}", s.world.week(), d15w_census(&s.world, s.player())),
            Err(e) => eprintln!("D15WSAVE {name}: not loadable: {e}"),
        }
    }
}

/// Discussion 15 round 6, weeks: loads `D15_SAVE` and runs `D15_WEEKS` (default 6) weeks as the native oracle does
/// (24,000 ticks, `Week_end`, the week processing and the gang turns; no processing before the first tick block unless
/// `D15_PROC` is set, the load seed `D15_SEED` (hex) when given, CRT 0x12345678). `D15_BUGS` = original (every switch off) or fixed (the
/// game's default switches). Per week: witness links added during the ticks (per event, after the stealth thinning),
/// split by the perpetrators' gang (`+0x1C` events' room byte = the player's slot or not) and by police / F.B.I.;
/// new events; the census at `D15_CP` ticks of week 1 (comma list), before `Week_end` and after the turn; the most
/// refused-protection anchors seen at any 1,000th tick.
#[test]
#[ignore = "requires copied installation and D15_SAVE; run with --ignored --nocapture"]
fn discussion15_witness_weeks() {
    use std::collections::BTreeMap;
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let save = std::env::var("D15_SAVE").expect("D15_SAVE");
    let weeks: u32 = std::env::var("D15_WEEKS").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
    let original = std::env::var("D15_BUGS").is_ok_and(|v| v == "original");
    let cps: Vec<u32> = std::env::var("D15_CP").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let mut s = Session::load(&g, &save).unwrap();
    let fixes = if original { crate::fixes::FixSet::original() } else { crate::fixes::FixSet::all() };
    s.opts = fixes.week_options();
    s.tick.opts = fixes.tick_options();
    eprintln!("D15W load seed {:08x}", s.world.rng.seed as u32);
    if let Ok(v) = std::env::var("D15_SEED") {
        s.world.rng = sim::rng::GameRng::new(u32::from_str_radix(v.trim_start_matches("0x"), 16).unwrap());
    }
    s.world.crt.holdrand = 0x1234_5678;
    // D15_PROC=1: the week processing first, as a player's start-of-week button after loading
    if std::env::var_os("D15_PROC").is_some() {
        s.hit_the_streets();
    } else {
        s.processing_due = false;
    }
    let me = s.player();
    let label = if original { "original" } else { "fixed" };
    eprintln!("D15W {label} start week {}{}", s.world.week(), d15w_census(&s.world, me));
    let mut last: BTreeMap<ObjId, usize> = BTreeMap::new();
    for wk in 1..=weeks {
        // (police, player's gang) -> witness links added
        let mut added: BTreeMap<(bool, bool), usize> = BTreeMap::new();
        let mut by_type: BTreeMap<u8, usize> = BTreeMap::new();
        let mut new_events = [0usize; 2];
        let mut wp_max = (0usize, 0usize);
        for t in 1..=24_000u32 {
            let tick = &mut s.tick;
            crate::crt::on_sim(&mut s.world, |w| sim::tick::run_tick(w, tick));
            let w = &s.world;
            for (police, owner) in [(true, w.lists.t21), (false, w.lists.t22)] {
                let Some(o) = owner else { continue };
                for &e in w.obj(o).child_list("events") {
                    if w.is_removed(e) {
                        continue;
                    }
                    let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
                    let k = sim::court_week::linked(w, e, "+0x1C").len();
                    let prev = match last.get(&e) {
                        Some(&p) => p,
                        None => {
                            new_events[usize::from(!police)] += 1;
                            0
                        }
                    };
                    if k > prev {
                        *added.entry((police, usize::from(d.room & 0x1F) == me)).or_default() += k - prev;
                        *by_type.entry(d.crime_type).or_default() += k - prev;
                    }
                    last.insert(e, k);
                }
            }
            if wk == 1 && cps.contains(&t) {
                eprintln!("D15W {label} week {wk} tick {t}{}", d15w_census(w, me));
            }
            if t % 1000 == 0 {
                let c = d15w_census(w, me);
                let num = |k: &str| c.split(k).nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                wp_max = (wp_max.0.max(num(" wontpay_all=")), wp_max.1.max(num(" wontpay_player=")));
            }
        }
        eprintln!("D15W {label} week {wk} before Week_end{}", d15w_census(&s.world, me));
        s.end_week();
        // the re-arm of the week-end box without the organiser (as the native oracle)
        s.week_box = None;
        s.tick.clock.week_start = s.tick.clock.time;
        s.tick.clock.end_of_week = false;
        s.world.game.city.g_944 = s.tick.clock.time;
        s.hit_the_streets();
        let a = |p: bool, m: bool| added.get(&(p, m)).copied().unwrap_or(0);
        eprintln!(
            "D15W {label} week {wk} after turn{} | added police: player {} others {}; fbi: player {} others {}; new events police {} fbi {}; by crime type {by_type:?}; wontpay max during week all {} player {}",
            d15w_census(&s.world, me), a(true, true), a(true, false), a(false, true), a(false, false), new_events[0], new_events[1], wp_max.0, wp_max.1
        );
    }
}

/// Compare the rival gangs' raid case counts from one copied planning save, changing
/// only the business-candidate fix. Count before weekly cleanup, not every week a
/// case stays on the books. Do not write back to the supplied file.
#[test]
#[ignore = "requires copied installation and D15_SAVE; 13 live weeks per run"]
fn discussion15_rival_raid_weeks() {
    let g = formats::test_game_dir().expect("copied installation");
    let file = std::env::var("D15_SAVE").expect("planning save");
    for corrected in [false, true] {
        crate::crt::set_main(Default::default());
        let mut s = Session::load(&g, &file).unwrap();
        let fixes = crate::fixes::FixSet::recommended();
        s.opts = fixes.week_options();
        s.tick.opts = fixes.tick_options();
        s.opts.ai.ga16 = corrected;
        s.world.rng = sim::rng::GameRng::new(1);
        s.world.crt.holdrand = 0x1234_5678;
        let mut seen = std::collections::HashSet::new();
        let census = |w: &World, seen: &mut std::collections::HashSet<ObjId>| {
            let mut by_gang = vec![0; w.gang_count()];
            for &e in w.obj(w.lists.t21.unwrap()).child_list("events") {
                let ObjData::CrimeEvent(d) = &w.obj(e).data else { continue };
                if d.crime_type == 21 && seen.insert(e) {
                    if let Some(n) = by_gang.get_mut(usize::from(d.room & 0x1f)) { *n += 1; }
                }
            }
            by_gang
        };
        census(&s.world, &mut seen);
        for _ in 0..13 {
            s.hit_the_streets();
            for _ in 0..24_000 {
                crate::crt::on_sim(&mut s.world, |w| sim::tick::run_tick(w, &mut s.tick));
            }
            eprintln!("raid cases: fix={corrected} week={} by gang={:?}", s.shown_week(), census(&s.world, &mut seen));
            s.end_week();
            if s.game_over.is_some() { break; }
            s.close_week_box();
        }
    }
}

/// Discussion 15 round 6 item 2: the Business Owners clipboard's won't-pay list (builder list 24, 0x502C40)
/// holds the controller of a business the player's gang owns whose tile flag word (vt `+0x88`) has bit 3, the mark
/// the Collect Protection act sets on a refusal (0x4CD730, `tick::order_business`). `World_cleanup_week` 0x663A00
/// (Week_end step 25) masks every building's flag word with 0x1C0 before the organiser opens, so in the planning
/// screen the list is empty, in the original as in the port. Staged on the install's week-11 save: the mark is put
/// on one of the player's protected businesses, the list shows its owner, the week-end clean-up empties it again.
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn wont_pay_list_is_cleared_by_the_week_end_cleanup() {
    use formats::save::city::TileBody;
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let mut s = Session::load(&g, "Week 11.011").unwrap();
    let me = s.player();
    let boss = s.world.gangs[me].boss;
    let links = s.world.tile_links.link_map();
    let mut found = None;
    for (bi, b) in s.world.game.city.blocks.iter().enumerate() {
        for (k, t) in b.tiles.iter().enumerate() {
            if t.kind == 3 && t.a == -1 && links.get(&(bi as u32, k as u8)).is_some_and(|l| l.1.obj() == Some(boss) && l.0.obj().is_some()) {
                found = found.or(Some((bi, k, links[&(bi as u32, k as u8)].0.obj().unwrap())));
            }
        }
    }
    let (bi, k, owner) = found.expect("a business protected by the player's gang");
    let wont_pay = |w: &World| -> Vec<ObjId> {
        super::clipboard::build_lists(w, me)[24].iter().filter_map(|t| match t { sim::order_issue::Target::Person(p) => Some(*p), _ => None }).collect()
    };
    assert!(wont_pay(&s.world).is_empty(), "the loaded save (made in the planning screen) has no refusal marks");
    fn flags(s: &mut Session, bi: usize, k: usize) -> Option<&mut u16> {
        match &mut s.world.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind3 { building, .. } => Some(&mut building.bits_38_b),
            _ => None,
        }
    }
    *flags(&mut s, bi, k).unwrap() |= 8;
    assert_eq!(wont_pay(&s.world), vec![owner], "a refusal mark lists the business owner");
    sim::week_people::world_cleanup_week(&mut s.world);
    assert_eq!(*flags(&mut s, bi, k).unwrap() & 8, 0);
    assert!(wont_pay(&s.world).is_empty(), "the week-end clean-up clears the mark before the organiser opens");
}

/// GU35: with the fix on, the clipboard's won't-pay list shows the refusals of the week that just
/// ended (kept just before the week-end clean-up), and the next week end replaces them; with it off the list stays
/// empty, as in the original. The marks themselves are cleared by the clean-up exactly as before.
#[test]
#[ignore = "requires copied installation; run with --ignored --nocapture"]
fn gu35_wont_pay_list_shows_last_weeks_refusals() {
    use formats::save::city::TileBody;
    let g = formats::test_game_dir().expect("copied installation");
    crate::names::init(&g);
    let mut s = Session::load(&g, "Week 11.011").unwrap();
    let me = s.player();
    let boss = s.world.gangs[me].boss;
    let links = s.world.tile_links.link_map();
    let mut found = None;
    for (bi, b) in s.world.game.city.blocks.iter().enumerate() {
        for (k, t) in b.tiles.iter().enumerate() {
            if t.kind == 3 && t.a == -1 && links.get(&(bi as u32, k as u8)).is_some_and(|l| l.1.obj() == Some(boss) && l.0.obj().is_some()) {
                found = found.or(Some((bi, k, links[&(bi as u32, k as u8)].0.obj().unwrap())));
            }
        }
    }
    let (bi, k, owner) = found.expect("a business protected by the player's gang");
    let shown = |s: &Session| -> Vec<ObjId> {
        super::clipboard::build_raw(s)[24].iter().filter_map(|t| match t { sim::order_issue::Target::Person(p) => Some(*p), _ => None }).collect()
    };
    let mark = |s: &mut Session, on: bool| match &mut s.world.game.city.blocks[bi].tiles[k].body {
        TileBody::Kind3 { building, .. } => {
            if on {
                building.bits_38_b |= 8;
            } else {
                building.bits_38_b &= !8;
            }
        }
        _ => panic!("kind 3 tile"),
    };
    // a refusal during the week, then the week end: GU35 off keeps nothing
    mark(&mut s, true);
    assert!(s.wont_pay.is_none());
    sim::week_people::world_cleanup_week(&mut s.world);
    assert!(shown(&s).is_empty(), "GU35 off: empty, as in the original");
    // GU35 on: the snapshot taken before the clean-up
    mark(&mut s, true);
    s.record_refusals();
    sim::week_people::world_cleanup_week(&mut s.world);
    assert_eq!(shown(&s), vec![owner], "GU35 on: last week's refusal is listed after the clean-up");
    // the simulation's own list is still empty, and the next week end (no refusals) replaces the list
    assert!(super::clipboard::build_lists(&s.world, me)[24].is_empty());
    s.record_refusals();
    assert!(shown(&s).is_empty(), "the next week end replaces last week's refusals");
}

/// Discussion 15 round 13: an order on a man in a headquarters the player has not found gives its place away nowhere
/// on the planning pages. For every card that can take such a man, the drawn map (City Plan, Rooftop View and their
/// spreads) is the same picture whichever gang's hideout he sits in: while he is picked, after Confirm, on the viewed
/// card and on Edit Order.
#[test]
fn an_order_on_a_hidden_man_draws_the_same_map_whoever_he_is() {
    let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
    let me = s.player();
    let gang = player_gang(&s);
    let lt = s.world.obj(gang).child_list("t1f_a")[0];
    // a gun for the Kill order (an ordinary first-week team may have none)
    if let sim::world::ObjData::T1F(t) = &mut s.world.obj_mut(lt).data {
        t.f_18c = 1;
    }
    if let sim::world::ObjData::Gang(d) = &mut s.world.obj_mut(gang).data {
        d.stock_weapon2 = 1;
    }
    let lists = targets::TargetLists::build(&s.world, me);
    let mut f = Frame::new(800, 600);
    let (mut pictures, mut kinds) = (0, 0);
    for kind in [0x14u8, 0x18, 0x1A, 0xF] {
        // one listed man of each undiscovered headquarters, the bosses first
        let list = &lists.lists[targets::class_list(reports::card_class(kind), 0x1D).unwrap()];
        let bosses = s.world.gangs.iter().map(|x| x.boss).filter(|b| list.contains(b));
        let mut men: Vec<(ObjId, (i32, i32))> = Vec::new();
        for p in bosses.chain(list.iter().copied()) {
            let Some(at) = targets::obj_pos(&s.world, p) else { continue };
            if cardsel::kind(&s.world, at.0, at.1) == 2 && !tile_known_here(&s.world, me, at.0, at.1) && men.iter().all(|m| m.1 != at) {
                men.push((p, at));
            }
        }
        assert!(men.len() > 1, "order {kind:#x}: {men:?}");
        kinds += 1;
        for right in [2, 4] {
            let mut first: Vec<Vec<u32>> = Vec::new();
            for &(p, at) in &men {
                let mut o = Organiser::new();
                o.page = Page::Lieutenants;
                o.lt = Some(lt);
                o.set_lt_right(right);
                o.draw(&mut f, &art, &s);
                let mut step = 0;
                let mut same = |o: &mut Organiser, s: &Session, what: &str| {
                    o.draw(&mut f, &art, s);
                    let l = o.map_layers(&s.world);
                    assert!([&l.l1, &l.l2, &l.l4].iter().all(|v| !v.contains(&at)), "order {kind:#x}, right page {right}, {what}: marked");
                    // the part of the right page and of a spread that is map only (right of the job card)
                    let map: Vec<u32> = (60..560).flat_map(|y| (450..730).map(move |x| (x, y))).map(|(x, y)| f.px[(y * f.w + x) as usize]).collect();
                    match first.get(step) {
                        Some(m) => assert!(*m == map, "order {kind:#x}, right page {right}, {what}: the map shows whose hideout it is"),
                        None => first.push(map),
                    }
                    step += 1;
                    pictures += 1;
                };
                o.ord_open_kind(&s, kind);
                o.card_open(&s, kind, None);
                same(&mut o, &s, "new card");
                assert!(o.card_person(&mut s, p));
                same(&mut o, &s, "picked");
                o.ord_click(&mut s, OrdBtn::Give);
                assert!(o.ord.view.is_some(), "order {kind:#x} not given: {}", o.ord.msg);
                same(&mut o, &s, "given");
                o.page = Page::Maps;
                same(&mut o, &s, "spread");
                o.page = Page::Lieutenants;
                o.view_open(&s, lt, 0);
                same(&mut o, &s, "viewed");
                o.ord_click(&mut s, OrdBtn::Edit);
                same(&mut o, &s, "edit");
                assert!(oi::plan_lines(&s.world, lt).is_empty(), "Edit takes the plan back");
            }
        }
    }
    assert_eq!(kinds, 4);
    eprintln!("{pictures} map pictures, none depends on the hidden place");
}
