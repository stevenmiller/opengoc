// SPDX-License-Identifier: GPL-3.0-or-later
//! Installed-data input-path audit. No window, save output, or screenshot is created.
use super::*;
use super::orders::OrdBtn;
use super::reports::{RepBtn, VERB_KINDS};
use super::clipboard::ClipBtn;
use crate::gfx::{Art, Frame};
use sim::order_issue as oi;
use sim::resources as res;

fn press(o: &mut Organiser, s: &mut Session, f: &mut Frame, art: &Art, b: Btn) -> bool {
    o.draw(f, art, s);
    let Some(&(x, y, w, h, _)) = o.buttons.iter().rev().find(|r| r.4 == b) else { return false };
    o.click(s, x + w / 2, y + h / 2);
    o.release(s, x + w / 2, y + h / 2);
    true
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
        let given = oi::lawyer_give(&mut expected, law, &mut head, c.target.filter(|_| class == 0x19));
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
            actions::demote(&mut expected, gang, lt).unwrap();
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
