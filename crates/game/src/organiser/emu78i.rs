// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 78 i: the port against the original's organiser driven in the emulator (tools/ghidra_scripts/EmuOrg.java,
//! Week 25.011, 800 x 600). The emulator specs click at screen points; the port's tests click the same points.

#[cfg(test)]
mod tests {
    use crate::gfx::{Art, Frame};
    use crate::org_art;
    use crate::organiser::{Btn, Organiser, Page};
    use crate::session::Session;

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    /// The drawn buttons with their centres, for writing emulator specs:
    /// `cargo test --release -p game emu78i::tests::dump_buttons -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn dump_buttons() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.fan = std::env::var("FAN").is_ok();
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        // CLICKS="x,y;x,y": clicks (press + release, then a draw) before the dump
        for c in std::env::var("CLICKS").unwrap_or_default().split(';').filter(|c| !c.is_empty()) {
            let v: Vec<i32> = c.split(',').map(|n| n.trim().parse().unwrap()).collect();
            click(&mut o, &mut s, v[0], v[1]);
            o.draw(&mut f, &art, &s);
        }
        println!("page {:?}", o.page);
        for &(x, y, w, h, b) in &o.buttons {
            println!("btn {:?} at ({}, {}) {}x{} centre ({}, {})", b, x, y, w, h, x + w / 2, y + h / 2);
        }
    }

    /// (left page, right page, previous left page) as `+0x114 / +0x118 / +0x11C`.
    fn pages(o: &Organiser) -> (u8, u8, u8) {
        let id = |p: Page, spread: bool| match p {
            Page::Lieutenants => 3,
            Page::Recruit => 3,
            Page::Accountant => 7,
            Page::Lawyer => 8,
            Page::Gangs => 0xE,
            Page::Resources => 10,
            Page::News => 0xB,
            Page::Graphs => 0xC,
            Page::Options => 0xD,
            Page::Maps if spread => 4,
            Page::Maps => 2,
        };
        let left = id(o.page, o.ltmap.spread);
        let right = if o.page == Page::Maps { left } else { o.right_page() };
        (left, right, id(o.prev_left, false))
    }

    /// Run 77 b's Close Page of the City Plan spread, against the original (EmuOrg.java, re/notes/r78i/item1.txt:
    /// the same clicks from the Newspaper on Week 25.011). The original's (+0x114, +0x118, +0x11C) after each click:
    /// - Accountant nav (179, 24): (7, 2, 3); right page 2's map button (732, 60), zone 0xAC: (2, 2, 7); Close Page
    ///   at the same place (zone 0xAC): (7, 2, 7);
    /// - Lawyer (264, 24): (8, 2, 3) -> (2, 2, 8) -> (8, 2, 8);
    /// - Lieutenants (94, 24): (3, 2, 11) -> (2, 2, 3) -> (3, 2, 3);
    /// - Gangs (348, 24): (14, 14, 11), `+0x4500` = 0; City Maps (620, 24): (2, 2, 14); Close Page: (14, 2, 14),
    ///   `+0x4500` = 1 (the City Plan on the Gangs page's right page with the Map button on).
    #[test]
    fn map_spread_close_page_matches_the_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let mut run = |nav: (i32, i32), seq: &[((i32, i32), (u8, u8, u8))], first: (u8, u8, u8)| {
            let mut o = Organiser::new();
            o.draw(&mut f, &art, &s);
            click(&mut o, &mut s, 450, 24);
            o.draw(&mut f, &art, &s);
            assert_eq!(o.page, Page::News);
            click(&mut o, &mut s, nav.0, nav.1);
            o.draw(&mut f, &art, &s);
            // `+0x11C` after a nav tab: the port keeps [`Organiser::prev_left`] only for the spreads (it is read
            // only there), the original writes it on every left page change (here 3 / 11 for the News)
            let p = pages(&o);
            assert_eq!((p.0, p.1), (first.0, first.1), "after nav {nav:?}");
            for &((x, y), want) in seq {
                click(&mut o, &mut s, x, y);
                o.draw(&mut f, &art, &s);
                assert_eq!(pages(&o), want, "nav {nav:?}, click ({x}, {y})");
            }
            o
        };
        let map = (732, 60);
        run((179, 24), &[(map, (2, 2, 7)), (map, (7, 2, 7))], (7, 2, 3));
        run((264, 24), &[(map, (2, 2, 8)), (map, (8, 2, 8))], (8, 2, 3));
        run((94, 24), &[(map, (2, 2, 3)), (map, (3, 2, 3))], (3, 2, 11));
        let o = run((348, 24), &[((620, 24), (2, 2, 14)), (map, (14, 2, 14))], (14, 14, 11));
        assert!(o.gangs_map, "+0x4500 = 1");
    }

    /// Run 77 h's viewed job card, against the original (re/notes/r78i/item2.txt): News, the Lieutenants tab
    /// (94, 24), the Orders button (324, 68) (zone 0x77: 0x5B3440(-1, 0), card mode `+0x3170` = 1, viewing).
    /// The original's hit test over the card: the option places (118, 308), (75, 308), (207, 308) (the Fan
    /// frame's Option 0 / 3 / 2 zones), the background (183, 268), (150, 230), (280, 320) give zone 0; Edit Order
    /// (251, 308) zone 0xC4; (100, 220) zone 0xDB (the squad portrait under the card, GU24). A click on each of the
    /// option places and on the background changes nothing (`+0x2DC8..`, `+0x3160..`, `+0x3AD4..` the same).
    #[test]
    fn viewed_job_card_matches_the_original() {
        use crate::organiser::orders::OrdBtn;
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let open = |s: &mut Session, f: &mut Frame| {
            let mut o = Organiser::new();
            o.fan = false;
            o.draw(f, &art, s);
            for (x, y) in [(450, 24), (94, 24), (324, 68)] {
                click(&mut o, s, x, y);
                o.draw(f, &art, s);
            }
            o
        };
        let o = open(&mut s, &mut f);
        assert!(o.ord.open && o.ord.view == Some(0), "viewing the first plan");
        for (x, y) in [(118, 308), (75, 308), (207, 308), (183, 268), (150, 230), (280, 320)] {
            assert!(!matches!(o.hit(x, y), Some(Btn::Ord(_))), "({x}, {y}): no card zone, got {:?}", o.hit(x, y));
        }
        assert_eq!(o.hit(251, 308), Some(Btn::Ord(OrdBtn::Edit)));
        for (x, y) in [(118, 308), (75, 308), (207, 308), (183, 268), (150, 230)] {
            let mut o = open(&mut s, &mut f);
            let (flags, view, men) = (o.ord.view_flags, o.ord.view, o.ord.men);
            click(&mut o, &mut s, x, y);
            o.draw(&mut f, &art, &s);
            assert_eq!((o.ord.view_flags, o.ord.view, o.ord.men, o.ord.open), (flags, view, men, true), "click ({x}, {y})");
        }
    }

    /// Run 77 c's order serials of a job card's Confirm, against the original (re/notes/r78i/item3.txt): News, the
    /// Lieutenants tab, Orders (324, 68), a category and a verb (the card opens; the original's clipboard stays
    /// closed, `+0x2CB4` = 0, for every class tried), the clipboard button (348, 382) (zone 0xE6: the picker's
    /// lists), row 0 (222, 374) (zone 0xB0), Confirm (294, 308) (zone 0xBF). The original: category 2 / verb 0
    /// (class `+0x2DD0` 13): serial 0x79D59C 0x5966 -> 0x597C, seed 0xDCF17810 (273 draws); category 3 / verb 1
    /// (class 19): 0x5966 -> 0x597E, seed 0x6060CC80 (1 draw).
    #[test]
    fn job_card_confirm_serials_match_the_original() {
        let Some((art, _)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        for (cat, verb, serial, seed) in [((347, 208), (457, 80), 0x597C, 0xDCF1_7810u32), ((347, 251), (457, 123), 0x597E, 0x6060_CC80)] {
            let Some((_, mut s)) = setup() else { return };
            let mut o = Organiser::new();
            o.fan = false;
            o.draw(&mut f, &art, &s);
            for (x, y) in [(450, 24), (94, 24), (324, 68), cat, verb] {
                click(&mut o, &mut s, x, y);
                o.draw(&mut f, &art, &s);
            }
            assert!(o.ord.open && o.ord.view.is_none(), "a new card");
            assert!(!o.clip.open, "the card's picker does not open the clipboard");
            assert_eq!(s.world.order_serial, 0x5966);
            for (x, y) in [(348, 382), (222, 374), (294, 308)] {
                click(&mut o, &mut s, x, y);
                o.draw(&mut f, &art, &s);
                if (x, y) == (348, 382) {
                    assert!(o.clip.open, "the clipboard button opens the picker");
                }
            }
            assert_eq!((s.world.order_serial, s.world.rng.seed), (serial, seed), "category {cat:?} verb {verb:?}");
        }
    }

    /// Run 78 g's 0x50F510 on the clipboard's visit lists, against the original (re/notes/r78i/item4.txt): News,
    /// the Lieutenants tab, the clipboard button (348, 382), People tab 3 (68, 438), the player's colour sub-tab 4
    /// (98, 480), row 1 (222, 395). The original: tab `+0x2CB8` 3, sub `+0x2CC8` 4, selection `+0x2D48` 1, the
    /// colour list (13 + 2, `+0x2688` / count `+0x2934`) 301 entries, entry 1 the person with id 0x1D38. 0x50F510
    /// (0x1D38): the list 300 entries without him, the shown copy `+0x2D34` made again (300 rows), selection 0,
    /// tab / sub kept, the clipboard open.
    #[test]
    fn clipboard_removal_matches_the_original() {
        use crate::organiser::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        if crate::fixes::global().has("GU25") {
            return;
        }
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.draw(&mut f, &art, &s);
        for (x, y) in [(450, 24), (94, 24), (348, 382), (68, 438), (98, 480), (222, 395)] {
            click(&mut o, &mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        assert!(o.clip.open);
        assert_eq!((o.clip.tab, o.clip.sub, o.clip.selected()), (3, 4, Some(1)));
        assert_eq!(o.clip.list().len(), 301);
        let sim::order_issue::Target::Person(h) = o.clip.list()[1].target else { panic!("a person row") };
        assert_eq!(s.world.obj(h).game_id, Some(0x1D38), "row 1 is the original's entry 1");
        let me = s.player();
        o.clip.remove_person(&s.world, me, h);
        assert!(o.clip.open);
        assert_eq!((o.clip.tab, o.clip.sub, o.clip.selected(), o.clip.list().len()), (3, 4, None, 300));
        assert!(!o.clip.list().iter().any(|it| it.target == sim::order_issue::Target::Person(h)));
    }

    /// Run 78 g's GU26 / the visit lists after Promote, against the original (re/notes/r78i/item4b.txt): News, the
    /// Lieutenants tab, squad row 0 (hood 0x13B8 of slot 0), Promote Hood 0x67DC90. The original's builder list
    /// counts: list 30 (Your Lieutenants) 6 -> 7 (rebuilt by 0x4FE1D0 inside `Org_lt_slots_build` 0x5FF5E0), the
    /// colour list 15 stays 301 (the deleted hood's entry kept, GU26), the other lists unchanged; serial 0x5966 ->
    /// 0x597A.
    #[test]
    fn promote_visit_lists_match_the_original() {
        use crate::organiser::Act;
        let Some((art, mut s)) = setup() else { return };
        if crate::fixes::global().has("GU25") {
            return;
        }
        let mut f = Frame::new(800, 600);
        let mut o = Organiser::new();
        o.draw(&mut f, &art, &s);
        for (x, y) in [(450, 24), (94, 24)] {
            click(&mut o, &mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let g = crate::organiser::player_gang(&s);
        let lt = crate::organiser::reports::lt_slots(&s.world, g)[0];
        let h = crate::organiser::squad_rows(&s.world, lt).into_iter().find(|&h| s.world.obj(h).game_id == Some(0x13B8)).expect("hood 0x13B8");
        let counts = |o: &Organiser| o.clip.visit.as_ref().map(|v| v.iter().map(|l| l.len()).collect::<Vec<_>>()).unwrap();
        let before = counts(&o);
        assert_eq!((before[30], before[15]), (6, 301));
        o.lt = Some(lt);
        o.sel = Some(h);
        o.act(&mut s, Act::Promote);
        let after = counts(&o);
        assert_eq!((after[30], after[15]), (7, 301), "{}", o.msg);
        for k in 0..before.len() {
            if k != 30 {
                assert_eq!(after[k], before[k], "list {k}");
            }
        }
    }

    /// The clipboard's colour list on the Lieutenants page (item 4 spec): the points and ids.
    #[test]
    #[ignore]
    fn explore_clip() {
        use crate::organiser::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let find = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        let mut o = Organiser::new();
        o.draw(&mut f, &art, &s);
        for (x, y) in [(450, 24), (94, 24), (348, 382)] {
            click(&mut o, &mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let me = s.player();
        let sub = 2 + crate::plan::gang_colour(&s.world, me);
        println!("open {} sub {sub} tab3 {:?} sub {:?}", o.clip.open, find(&o, Btn::Clip(ClipBtn::Tab(3))), find(&o, Btn::Clip(ClipBtn::Sub(sub as u8))));
        for b in [ClipBtn::Tab(3), ClipBtn::Sub(sub as u8)] {
            let (x, y) = find(&o, Btn::Clip(b)).unwrap();
            click(&mut o, &mut s, x, y);
            o.draw(&mut f, &art, &s);
        }
        let rows: Vec<String> = o.clip.list().iter().take(12).map(|it| format!("{:?}", it.target)).collect();
        println!("rows {} {:?} row1 {:?} lt {:?}", o.clip.list().len(), rows, find(&o, Btn::Clip(ClipBtn::Row(1))), o.lt);
        if let Some(lt) = o.lt {
            println!("squad {:?}", crate::organiser::squad_rows(&s.world, lt));
        }
    }

    /// Which category / verb card can be given at once (Give drawn, no target needed), with the points to click:
    /// `cargo test --release -p game emu78i::tests::explore_give -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn explore_give() {
        use crate::organiser::orders::OrdBtn;
        use crate::organiser::reports::RepBtn;
        let Some((art, _)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let find = |o: &Organiser, b: Btn| o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2));
        for c in 0..4u8 {
            for v in 0..8u8 {
                let Some((_, mut s)) = setup() else { return };
                let mut o = Organiser::new();
                o.fan = false;
                o.draw(&mut f, &art, &s);
                for (x, y) in [(450, 24), (94, 24), (324, 68)] {
                    click(&mut o, &mut s, x, y);
                    o.draw(&mut f, &art, &s);
                }
                let mut pts = vec![];
                for b in [Btn::Rep(RepBtn::Cat(c)), Btn::Rep(RepBtn::Verb(v))] {
                    let Some((x, y)) = find(&o, b) else { break };
                    pts.push((x, y));
                    click(&mut o, &mut s, x, y);
                    o.draw(&mut f, &art, &s);
                }
                if pts.len() < 2 || !o.ord.open || o.ord.view.is_some() {
                    continue;
                }
                if find(&o, Btn::Ord(OrdBtn::Give)).is_none() {
                    if let Some((x, y)) = find(&o, Btn::Clip(crate::organiser::clipboard::ClipBtn::Row(0))) {
                        pts.push((x, y));
                        click(&mut o, &mut s, x, y);
                        o.draw(&mut f, &art, &s);
                    }
                }
                let give = find(&o, Btn::Ord(OrdBtn::Give));
                let before = s.world.order_serial;
                if let Some((x, y)) = give {
                    click(&mut o, &mut s, x, y);
                    o.draw(&mut f, &art, &s);
                }
                println!("cat {c} verb {v} kind {} pts {pts:?} give {give:?} serial {before} -> {} seed {:x} open {} msg {:?}", o.ord.kind, s.world.order_serial, s.world.rng.seed, o.ord.open, o.msg);
            }
        }
    }

    fn click(o: &mut Organiser, s: &mut Session, x: i32, y: i32) -> Option<Btn> {
        let b = o.hit(x, y);
        o.click(s, x, y);
        o.release(s, x, y);
        b
    }
}
