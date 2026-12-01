// SPDX-License-Identifier: GPL-3.0-or-later
//! Run 80 g: front-end items that were code-read only, against the original's organiser driven in the emulator
//! (tools/ghidra_scripts/EmuOrg.java, Week 25.011, 800 x 600; specs and outputs in re/notes/r80g/). Each test clicks
//! the same screen points as its spec and checks the port's state against the original's numbers.

#[cfg(test)]
mod tests {
    use crate::gfx::{Art, Frame};
    use crate::org_art;
    use crate::organiser::reports::Panel;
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
        crate::rooftop::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    fn click(o: &mut Organiser, s: &mut Session, x: i32, y: i32) -> Option<Btn> {
        let b = o.hit(x, y);
        o.click(s, x, y);
        o.release(s, x, y);
        b
    }

    /// A fresh organiser on the Newspaper (the original's open page (0xB, 0xB)), then the clicks, each followed by
    /// a draw (the original runs `Organiser_update` per frame).
    fn open(art: &Art, s: &mut Session, f: &mut Frame, clicks: &[(i32, i32)]) -> Organiser {
        let mut o = Organiser::new();
        o.fan = false;
        o.draw(f, art, s);
        o.draw(f, art, s);
        for &(x, y) in clicks {
            click(&mut o, s, x, y);
            o.draw(f, art, s);
        }
        o
    }

    fn step(o: &mut Organiser, art: &Art, s: &mut Session, f: &mut Frame, x: i32, y: i32) {
        click(o, s, x, y);
        o.draw(f, art, s);
    }

    /// `+0x1461` / `+0x1462` (Reports / Orders states) as the port's panel.
    fn rep_bytes(o: &Organiser) -> (u8, u8) {
        match o.rep.panel {
            Panel::Reports => (1, 0),
            Panel::Orders => (0, 1),
            Panel::Off => (0, 0),
        }
    }

    const ACC: (i32, i32) = (179, 24);
    const LAW: (i32, i32) = (264, 24);
    const LTS: (i32, i32) = (94, 24);
    const GANGS: (i32, i32) = (348, 24);
    const NEWS: (i32, i32) = (450, 24);
    const ORDERS: (i32, i32) = (324, 68);
    const REPORTS: (i32, i32) = (355, 68);

    /// Runs 74 d / 76 a: `Organiser_set_pages` 0x414BA0's restore and tail on the Accountant, Lawyer and
    /// Lieutenants pages, against the original (re/notes/r80g/item1.txt, outputs item1.out). Nav tabs from the News:
    /// - Accountant (7, 2): Reports on (`+0x1461` 1); Orders (zone 0x77): Orders on, no card (`+0x2DCC` 0: his queue
    ///   is empty); Gangs (14, 14) and back (7, 2): Orders still on, no card. Reports, report tab 3 (`+0x14CC` 3),
    ///   Gangs and back: Reports on, `+0x14CC` -1 (the tab is not kept).
    /// - Lawyer (8, 2): Orders: the viewing card on his first job (`+0x2DCC` 1, card mode `+0x3170` 3, `+0x2E3C`
    ///   0); Gangs and back: Orders on, the same card viewed; Reports: card closed (`+0x2DCC` 0); Gangs and back:
    ///   Reports, no card.
    /// - Lieutenants (3, 2): Orders: the viewing card on his plan 0 (card mode 1); Accountant (7, 2), no card; the
    ///   Lieutenants tab again (3, 2): Orders on and plan 0 viewed again (the tail 0x5B3440(-1, 0)).
    #[test]
    fn set_pages_restores_match_the_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        // accountant page
        let mut o = open(&art, s, &mut f, &[NEWS, ACC]);
        assert_eq!((o.page, o.right_page(), rep_bytes(&o)), (Page::Accountant, 2, (1, 0)));
        step(&mut o, &art, s, &mut f, ORDERS.0, ORDERS.1);
        assert_eq!((rep_bytes(&o), o.acc.card.is_some()), ((0, 1), false), "acc Orders");
        step(&mut o, &art, s, &mut f, GANGS.0, GANGS.1);
        assert_eq!(o.page, Page::Gangs);
        step(&mut o, &art, s, &mut f, ACC.0, ACC.1);
        assert_eq!((o.page, o.right_page(), rep_bytes(&o), o.acc.card.is_some()), (Page::Accountant, 2, (0, 1), false), "acc back");
        step(&mut o, &art, s, &mut f, REPORTS.0, REPORTS.1);
        step(&mut o, &art, s, &mut f, 347, 251);
        assert_eq!((rep_bytes(&o), o.rep.tab), ((1, 0), Some(3)), "acc report tab 3");
        step(&mut o, &art, s, &mut f, GANGS.0, GANGS.1);
        step(&mut o, &art, s, &mut f, ACC.0, ACC.1);
        assert_eq!((rep_bytes(&o), o.rep.tab), ((1, 0), None), "acc back 2: the tab is not kept");
        // Lawyer
        let mut o = open(&art, s, &mut f, &[NEWS, LAW]);
        assert_eq!((o.page, o.right_page(), rep_bytes(&o)), (Page::Lawyer, 2, (1, 0)));
        step(&mut o, &art, s, &mut f, ORDERS.0, ORDERS.1);
        assert_eq!((rep_bytes(&o), o.law.card.as_ref().map(|c| c.view)), ((0, 1), Some(Some(0))), "law Orders: job 0 viewed");
        step(&mut o, &art, s, &mut f, GANGS.0, GANGS.1);
        step(&mut o, &art, s, &mut f, LAW.0, LAW.1);
        assert_eq!((o.page, o.right_page(), rep_bytes(&o)), (Page::Lawyer, 2, (0, 1)), "law back");
        assert_eq!(o.law.card.as_ref().map(|c| c.view), Some(Some(0)), "law back: job 0 viewed again");
        step(&mut o, &art, s, &mut f, REPORTS.0, REPORTS.1);
        assert_eq!((rep_bytes(&o), o.law.card.is_some()), ((1, 0), false), "law Reports closes the card");
        step(&mut o, &art, s, &mut f, GANGS.0, GANGS.1);
        step(&mut o, &art, s, &mut f, LAW.0, LAW.1);
        assert_eq!((rep_bytes(&o), o.law.card.is_some()), ((1, 0), false), "law back 2");
        // lieutenant page
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, ORDERS]);
        assert_eq!((o.page, o.right_page(), rep_bytes(&o)), (Page::Lieutenants, 2, (0, 1)));
        assert_eq!((o.ord.open, o.ord.view), (true, Some(0)), "lt Orders: plan 0 viewed");
        step(&mut o, &art, s, &mut f, ACC.0, ACC.1);
        assert_eq!((o.page, o.acc.card.is_some()), (Page::Accountant, false));
        step(&mut o, &art, s, &mut f, LTS.0, LTS.1);
        assert_eq!((o.page, o.right_page(), rep_bytes(&o)), (Page::Lieutenants, 2, (0, 1)), "lt back");
        assert_eq!((o.ord.open, o.ord.view), (true, Some(0)), "lt back: plan 0 viewed again (the tail)");
    }

    /// Run 78 e: `Org_lieutenants_left_update` 0x5E6C20's own set_pages(0, 2) and the Pool latch, against the
    /// original (re/notes/r80g/item1b.txt). Lieutenants tab, the mode group's Pool (347, 438): (3, 5), `+0x3ADC` 1;
    /// Orders (zone 0x77): (3, 2), the viewing card on plan 0; category 2 (347, 208): `+0x14D8` / `+0x14E0` 2, Pool
    /// `+0x3ADC` 2 (disabled, the press there gives no mode zone); the mode group's third item (347, 520): the
    /// Resources page (10, 10), the category closed, Pool still 2 there (the latch is not written off page 3),
    /// items 2 / 3 at 0 / 1.
    #[test]
    fn order_category_pool_latch_matches_the_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, (347, 438)]);
        assert_eq!((o.page, o.pool_on, o.mode_states(s)[0]), (Page::Lieutenants, true, 1), "Pool: right page 5");
        step(&mut o, &art, s, &mut f, ORDERS.0, ORDERS.1);
        assert_eq!((o.pool_on && !o.ord.open, o.right_page(), o.ord.view), (false, 2, Some(0)), "Orders: (3, 2), plan 0 viewed");
        assert_eq!(o.hit(347, 208), Some(Btn::Rep(crate::organiser::reports::RepBtn::Cat(2))));
        step(&mut o, &art, s, &mut f, 347, 208);
        assert_eq!((o.rep.cat, o.mode_states(s)[0]), (Some(2), 2), "category 2: Pool disabled");
        assert!(!matches!(o.hit(347, 438), Some(Btn::Mode(_))), "the disabled Pool is no zone: {:?}", o.hit(347, 438));
        step(&mut o, &art, s, &mut f, 347, 438);
        assert_eq!((o.rep.cat, o.right_page()), (Some(2), 2));
        step(&mut o, &art, s, &mut f, 347, 520);
        assert_eq!(o.page, Page::Resources);
        assert_eq!(o.mode_states(s), [2, 0, 1], "on the Resources page the latch holds");
    }

    /// Runs 77 f / g / h: the three job cards on the City Plan spread, against the original (re/notes/r80g/item2.txt).
    /// A lieutenant's Extort card (category 2, verb 2: class `+0x2DD0` 0xF), the accountant's Audit card (0x18) and
    /// the lawyer's Employ Police card (0x1A); right page 2's map button (732, 60), zone 0xAC: (2, 2) with the card
    /// kept (`+0x2DCC` 1, placement `+0x2E34` 1). On the spread the card's buttons are zones: Cancel (312, 93) 0xBB,
    /// the options (136, 176) 0xBC / (225, 176) 0xBE, Manpower (180, 175) 0xC0; the card's sprite (150, 110),
    /// (200, 130) and the lieutenant card's (250, 200), (120, 150) give zone 0 (the map window behind); Lieutenant's
    /// Area (764, 234) gives no overlay zone (0xB, the tool panel) while Clear (764, 198) is 0x30E. Close Page (the
    /// same point) goes back to the previous left page with the card; a nav tab of the spread closes it (`+0x2DCC` 0).
    #[test]
    fn job_cards_on_map_spread_match_the_original() {
        use crate::organiser::accountant::AccBtn;
        use crate::organiser::orders::OrdBtn;
        use crate::organiser::pages::PgBtn;
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let map = (732, 60);
        let card_pts = [(150, 110), (200, 130)];
        // the lieutenant's Extort card
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, ORDERS, (347, 208), (457, 166)]);
        assert!(o.card_sel_active() && o.ord.sel.as_ref().is_some_and(|c| c.class == 0xF), "Extort placement");
        assert_eq!(o.hit(294, 225), Some(Btn::Ord(OrdBtn::Open(false))), "Cancel on page 3");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        assert_eq!((o.page, o.prev_left, o.card_sel_active()), (Page::Maps, Page::Lieutenants, true), "spread, card kept");
        assert_eq!(o.hit(312, 93), Some(Btn::Ord(OrdBtn::Open(false))), "0xBB");
        assert_eq!(o.hit(136, 176), Some(Btn::Ord(OrdBtn::Option(0))), "0xBC");
        assert_eq!(o.hit(225, 176), Some(Btn::Ord(OrdBtn::Option(2))), "0xBE");
        assert!(matches!(o.hit(180, 175), Some(Btn::Ord(OrdBtn::Men(_)))), "0xC0");
        for (x, y) in card_pts.into_iter().chain([(250, 200), (120, 150)]) {
            assert_eq!(o.hit(x, y), Some(Btn::Pg(PgBtn::MapClick)), "({x}, {y}): zone 0, the map behind");
        }
        assert_eq!(o.hit(764, 198), Some(Btn::Pg(PgBtn::MapOverlay(0))), "0x30E");
        assert!(!matches!(o.hit(764, 234), Some(Btn::Pg(PgBtn::MapOverlay(_)))), "Lieutenant's Area: no zone");
        assert_eq!(o.hit(764, 270), Some(Btn::Pg(PgBtn::MapOverlay(2))), "0x310");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        assert_eq!((o.page, o.right_page(), o.card_sel_active()), (Page::Lieutenants, 2, true), "Close Page keeps the card");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        step(&mut o, &art, s, &mut f, ACC.0, ACC.1);
        assert_eq!((o.page, o.ord.open, o.acc.card.is_some()), (Page::Accountant, false, false), "a nav tab closes the card");
        // the Audit card
        let mut o = open(&art, s, &mut f, &[NEWS, ACC, ORDERS, (347, 122)]);
        assert!(o.acc.card.as_ref().is_some_and(|c| c.view.is_none()), "Audit placement");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        assert_eq!((o.page, o.prev_left, o.acc.card.is_some()), (Page::Maps, Page::Accountant, true));
        assert_eq!(o.hit(312, 93), Some(Btn::Acc(AccBtn::CardCancel)));
        assert_eq!(o.hit(136, 176), Some(Btn::Acc(AccBtn::CardOption(2))));
        assert_eq!(o.hit(225, 176), Some(Btn::Acc(AccBtn::CardOption(256))));
        assert_eq!(o.hit(180, 175), Some(Btn::Acc(AccBtn::Card)));
        for (x, y) in card_pts {
            assert_eq!(o.hit(x, y), Some(Btn::Pg(PgBtn::MapClick)), "({x}, {y})");
        }
        step(&mut o, &art, s, &mut f, map.0, map.1);
        assert_eq!((o.page, o.right_page(), o.acc.card.is_some()), (Page::Accountant, 2, true), "Close Page keeps the card");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        step(&mut o, &art, s, &mut f, LAW.0, LAW.1);
        assert_eq!((o.page, o.acc.card.is_some(), o.law.card.is_some()), (Page::Lawyer, false, false));
        // the Employ Police card
        let mut o = open(&art, s, &mut f, &[NEWS, LAW, ORDERS, (347, 165)]);
        assert!(o.law.card.as_ref().is_some_and(|c| c.class == 0x1A && c.view.is_none()), "Employ Police placement");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        assert_eq!((o.page, o.prev_left, o.law.card.is_some()), (Page::Maps, Page::Lawyer, true));
        assert_eq!(o.hit(312, 93), Some(Btn::Acc(AccBtn::CardCancel)));
        assert_eq!(o.hit(180, 175), Some(Btn::Acc(AccBtn::Card)));
        assert_eq!(o.hit(150, 110), Some(Btn::Pg(PgBtn::MapClick)));
        assert!(!matches!(o.hit(764, 234), Some(Btn::Pg(PgBtn::MapOverlay(_)))));
        step(&mut o, &art, s, &mut f, map.0, map.1);
        assert_eq!((o.page, o.right_page(), o.law.card.is_some()), (Page::Lawyer, 2, true), "Close Page keeps the card");
        step(&mut o, &art, s, &mut f, map.0, map.1);
        step(&mut o, &art, s, &mut f, LTS.0, LTS.1);
        assert_eq!((o.page, o.law.card.is_some(), o.card_sel_active()), (Page::Lieutenants, false, false));
    }

    /// A new card's picker never opens a closed clipboard, for the staff cards too (re/notes/r80g/item2b.txt, run 78 i
    /// item 3 for the lieutenant's): Audit (class 0x18), Bribe (0x19) and Employ Police (0x1A) leave `+0x2CB4` 0 (the
    /// clipboard's rows (222, 374) give zone 0, Manpower (162, 307) 0xC0); the clipboard button (348, 382) then opens
    /// it on the picker's lists by 0x5ED8F0's order (People if enabled, else Buildings, else mode 2): Audit mode 2
    /// (`+0x2D4C`), Bribe People tab 0, Employ Police People tab 1 (`+0x2CB8`), row 0 zone 0xB0. Opened before the
    /// Audit card, the clipboard stays open and goes to mode 2. The lieutenant's cards of run 78 i (category 2 verb
    /// 0, category 3 verb 1, category 0 verb 0) open on the button in People, tabs 4, 0, 6 (re/notes/r80g/item3_78i.out).
    #[test]
    fn staff_cards_keep_the_clipboard_closed_like_the_original() {
        use crate::organiser::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let clip_btn = (348, 382);
        for (nav, cat, mode, tab) in [(ACC, (347, 122), 2u8, None), (LAW, (347, 122), 0, Some(0usize)), (LAW, (347, 165), 0, Some(1))] {
            let mut o = open(&art, s, &mut f, &[NEWS, nav, ORDERS, cat]);
            let what = format!("nav {nav:?} cat {cat:?}");
            assert!(o.acc.card.is_some() || o.law.card.is_some(), "{what}: a card");
            assert!(!o.clip.open, "{what}: the clipboard stays closed");
            assert!(!matches!(o.hit(222, 374), Some(Btn::Clip(_))), "{what}: no clipboard row");
            assert_eq!(o.hit(clip_btn.0, clip_btn.1), Some(Btn::Clip(ClipBtn::Open)), "{what}");
            step(&mut o, &art, s, &mut f, clip_btn.0, clip_btn.1);
            assert!(o.clip.open, "{what}: the clipboard button opens it");
            assert_eq!(o.clip.mode, mode, "{what}: mode");
            if let Some(t) = tab {
                assert_eq!(o.clip.tab, t, "{what}: tab");
            }
            assert_eq!(o.hit(222, 374), Some(Btn::Clip(ClipBtn::Row(0))), "{what}: row 0");
        }
        let mut o = open(&art, s, &mut f, &[NEWS, ACC, ORDERS, clip_btn]);
        assert!(o.clip.open && o.clip.mode == 0);
        step(&mut o, &art, s, &mut f, 347, 122);
        assert!(o.clip.open && o.clip.mode == 2, "open before the Audit card: mode 2");
        // re/notes/r80g/item2c.txt: opened before the lawyer's cards, it stays open: Bribe People, Employ Police Buildings
        for (cat, mode) in [((347, 122), 0u8), ((347, 165), 1)] {
            let mut o = open(&art, s, &mut f, &[NEWS, LAW, ORDERS, clip_btn]);
            assert!(o.clip.open);
            step(&mut o, &art, s, &mut f, cat.0, cat.1);
            assert_eq!((o.law.card.is_some(), o.clip.open, o.clip.mode), (true, true, mode), "lawyer cat {cat:?}, clipboard open");
        }
        for (cat, verb, tab) in [((347, 208), (457, 80), 4usize), ((347, 251), (457, 123), 0), ((347, 122), (457, 80), 6)] {
            let mut o = open(&art, s, &mut f, &[NEWS, LTS, ORDERS, cat, verb]);
            assert!(!o.clip.open, "cat {cat:?}: closed");
            step(&mut o, &art, s, &mut f, clip_btn.0, clip_btn.1);
            assert_eq!((o.clip.open, o.clip.mode, o.clip.tab), (true, 0, tab), "cat {cat:?} verb {verb:?}");
        }
    }

    /// For the zone grids (re/notes/r80g/item3.txt): `CLICKS="x,y;..."` then the port's hit at every point of the
    /// grid x 5..405, y 45..595 step 10, as "hit x y Btn".
    #[test]
    #[ignore]
    fn dump_hits() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let pts: Vec<(i32, i32)> = std::env::var("CLICKS")
            .unwrap_or_default()
            .split(';')
            .filter(|c| !c.is_empty())
            .map(|c| {
                let v: Vec<i32> = c.split(',').map(|n| n.trim().parse().unwrap()).collect();
                (v[0], v[1])
            })
            .collect();
        let o = open(&art, &mut s, &mut f, &pts);
        for y in (45..600).step_by(10) {
            for x in (5..410).step_by(10) {
                println!("hit {x} {y} {:?}", o.hit(x, y));
            }
        }
    }

    /// Left page 3's lieutenant card while a new order is placed, against the original (re/notes/r80g/item3.txt,
    /// item3b.txt zone grids, item3c.txt): `Org_lieutenants_left_update` 0x5E6C20 sets Sack / Kill / Demote
    /// (`+0x1451` / `+0x1452` / `+0x1454`) to 2 while `+0x2DCC` and `+0x2E34` are set, so the hit test 0x58F810 gives
    /// zone 0 at (81, 182), (119, 182), (158, 182) and on the portrait (0xDA skipped with `+0x1451` = 2), while the
    /// Skills / Squad toggle (197, 182) 0x67 and the pay button (236, 182) 0x6A stay; on the plain page and with a
    /// viewed card they are 0x65 / 0x66 / 0x68. Cancel (294, 225) gives them back. The zone grids also show GU24's
    /// undrawn squad portrait (zone 0xDB at (65..135, 215..285)) on the plain page, under the viewed card and under
    /// the placed card (the port keeps that one a drag source only off placement: 0x5E6C20 refuses the drag then).
    #[test]
    fn lt_card_buttons_while_placing_match_the_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let acts = |o: &Organiser| [(81, 182), (119, 182), (158, 182)].map(|(x, y)| o.hit(x, y));
        let some = [Some(Btn::Act(crate::organiser::Act::Sack)), Some(Btn::Act(crate::organiser::Act::Kill)), Some(Btn::LtDemote)];
        let o = open(&art, s, &mut f, &[NEWS, LTS]);
        assert_eq!(acts(&o), some, "plain page: 0x65 / 0x66 / 0x68");
        let o = open(&art, s, &mut f, &[NEWS, LTS, ORDERS]);
        assert_eq!(acts(&o), some, "viewed card: 0x65 / 0x66 / 0x68");
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, ORDERS, (347, 208), (457, 166)]);
        assert!(o.placing_order());
        for (k, b) in acts(&o).into_iter().enumerate() {
            assert!(!matches!(b, Some(Btn::Act(_) | Btn::LtDemote)), "placing: button {k} is no zone, got {b:?}");
        }
        assert_eq!(o.hit(197, 182), Some(Btn::SkillsMode), "0x67 stays");
        assert_eq!(o.hit(236, 182), Some(Btn::LtPay), "0x6A stays");
        assert!(!o.lt_drag_src.iter().any(|d| d.4 == 2), "no portrait drag (0xDA) while placing");
        step(&mut o, &art, s, &mut f, 81, 182);
        assert!(o.placing_order() && o.pending.is_none(), "a press on Sack does nothing");
        step(&mut o, &art, s, &mut f, 294, 225);
        assert!(!o.placing_order());
        assert_eq!(acts(&o), some, "Cancel gives them back");
    }

    /// Run 80 g: the accountant's pay button (zone 0x6A at (158, 182), tooltip 0x166) was missing from the port; the
    /// original (re/notes/r80g/item5.txt, item5b.txt): 0x418290 opens the editor `+0x38D9` with the offer `+0x4138` =
    /// his wage paid (194 on Week 25.011) and the button pressed (`+0x1456` 1); Increase (445, 517) zone 0x9E +1,
    /// Decrease (575, 517) 0x9F -1; the pay button again closes and commits (0x4172C0 -> 0x680250: wage `+0x7E` =
    /// the offer); a nav tab commits too (0x414BA0 case 7: 195 after one Increase); Orders and Sack keep it open.
    #[test]
    fn accountant_pay_editor_matches_the_original() {
        use crate::organiser::accountant::{accountant, AccBtn};
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let Some(a) = accountant(s) else { return };
        let paid = |s: &Session| sim::hoods::wage_state(&s.world, a).map_or(-1, |w| i32::from(w.paid));
        assert_eq!(paid(s), 194, "Week 25.011: the accountant's wage paid");
        let mut o = open(&art, s, &mut f, &[NEWS, ACC]);
        assert_eq!(o.hit(158, 182), Some(Btn::Acc(AccBtn::Pay)), "zone 0x6A");
        step(&mut o, &art, s, &mut f, 158, 182);
        assert_eq!((o.acc.pay, o.pay_edit), (true, Some((a, 194))));
        assert_eq!(o.hit(445, 517), Some(Btn::PayStep(1)), "0x9E");
        assert_eq!(o.hit(575, 517), Some(Btn::PayStep(-1)), "0x9F");
        step(&mut o, &art, s, &mut f, 445, 517);
        assert_eq!(o.pay_edit, Some((a, 195)));
        step(&mut o, &art, s, &mut f, 575, 517);
        assert_eq!(o.pay_edit, Some((a, 194)));
        step(&mut o, &art, s, &mut f, 445, 517);
        step(&mut o, &art, s, &mut f, ORDERS.0, ORDERS.1);
        step(&mut o, &art, s, &mut f, 81, 182);
        assert!(o.acc.pay && o.pay_edit == Some((a, 195)), "Orders and Sack keep the editor");
        // (the Sack question box takes the next clicks: start again)
        let mut o = open(&art, s, &mut f, &[NEWS, ACC, (158, 182), (445, 517)]);
        step(&mut o, &art, s, &mut f, 158, 182);
        assert_eq!((o.acc.pay, o.pay_edit, paid(s)), (false, None, 195), "the pay button commits");
        step(&mut o, &art, s, &mut f, 158, 182);
        step(&mut o, &art, s, &mut f, 575, 517);
        step(&mut o, &art, s, &mut f, LTS.0, LTS.1);
        assert_eq!((o.page, o.acc.pay, o.pay_edit, paid(s)), (Page::Lieutenants, false, None, 194), "a nav tab commits");
    }

    /// Run 80 j: the clipboard's row zones (re/notes/r80g/item4b.txt case rows: the Audit card's mode-2 list,
    /// x 222, y 355..480): the background (zone 9) to y 363, row 0 (0xB0) 364..385, then 21 lines a row from 386
    /// (0xB1 386..406, .., 0xB5 from 470). `Org_hit_clipboard` 0x5903D0 tests the rows from row 0 with
    /// `Org_rec_text_hit` 0x62A800 (y ..= y + h, first hit wins); the port had rows 1.. a line higher.
    #[test]
    fn clipboard_row_zones_match_the_original() {
        use crate::organiser::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let o = open(&art, &mut s, &mut f, &[NEWS, ACC, ORDERS, (347, 122), (348, 382)]);
        assert!(o.clip.open && o.clip.mode == 2);
        let n = o.clip.list().len();
        assert!(n >= 6, "the Audit list has {n} rows");
        for y in 355..=480 {
            let want = match y {
                ..=363 => Some(Btn::Clip(ClipBtn::Bg)),
                364..=385 => Some(Btn::Clip(ClipBtn::Row(0))),
                _ => Some(Btn::Clip(ClipBtn::Row(((y - 386) / 21 + 1) as usize))),
            };
            assert_eq!(o.hit(222, y), want, "y {y}");
        }
    }

    /// Run 80 j: the open clipboard's background zone 9 (re/notes/r80g/item4.txt case accclip, the zone grid): the
    /// original's `Org_hit_clipboard` 0x5903D0 ends with 0x62A670 = the sprite's 1-bit mask (0x6A1420), so the
    /// transparent top of file 26 #244 (y 275..295 of the grid) gives zone 0 and the page below, y 305 zone 9; the
    /// port's box took the whole rectangle.
    #[test]
    fn clipboard_background_zone_is_its_sprite_like_the_original() {
        use crate::organiser::clipboard::ClipBtn;
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let o = open(&art, &mut s, &mut f, &[NEWS, ACC, ORDERS, (347, 122), (348, 382)]);
        assert!(o.clip.open);
        for y in [275, 285] {
            for x in (55..=315).step_by(10) {
                assert_eq!(o.hit(x, y), None, "({x}, {y}): zone 0");
            }
        }
        for x in [55, 65, 75, 85, 95, 135, 145, 185, 225, 275] {
            assert_eq!(o.hit(x, 305), Some(Btn::Clip(ClipBtn::Bg)), "({x}, 305): zone 9");
        }
        for (x, y) in [(55, 595), (395, 595), (395, 315), (365, 455), (375, 505), (345, 555)] {
            assert_eq!(o.hit(x, y), Some(Btn::Clip(ClipBtn::Bg)), "({x}, {y}): zone 9");
        }
    }

    /// Run 80 j: the lieutenant card on left page 3 (re/notes/r80g/item3b.txt case plain, the zone grid): the card's
    /// body is zone 0 in the original (0x58F810 tests its buttons, the portrait 0xDA and the squad parts only); the
    /// port's card selected its lieutenant there. A press on it now changes nothing.
    #[test]
    fn lt_card_body_is_no_zone_like_the_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let mut o = open(&art, s, &mut f, &[NEWS, LTS]);
        for (x, y) in [(255, 105), (295, 75), (205, 145), (185, 95), (305, 195), (65, 55)] {
            assert_eq!(o.hit(x, y), None, "({x}, {y}): zone 0");
        }
        let before = (o.sel, o.lt, o.group.clone());
        step(&mut o, &art, s, &mut f, 255, 105);
        assert_eq!((o.sel, o.lt, o.group.clone()), before, "a press on the card body does nothing");
        // the card's buttons stay (0x65 Sack at (81, 182))
        assert_eq!(o.hit(81, 182), Some(Btn::Act(crate::organiser::Act::Sack)));
    }

    /// Run 80 j: the empty slots' lieutenant tabs (re/notes/r80g/item3b.txt case plain: six lieutenants on Week
    /// 25.011, zones 0x2CB at (15..55, 445..505) and 0x2CC at (15..55, 515..565) with tooltips 0x8A / 0x8B). The
    /// original's 0x58F810 hit-tests the whole tab list; the press 0x5E5E70 (zones 0x2C5..0x2CD) plays the click and
    /// calls `Org_lt_select_tab` 0x5EE200 only for a tab index below the slot count `+0x138`, so nothing happens.
    #[test]
    fn empty_lt_tabs_have_zones_and_do_nothing_like_the_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let mut o = open(&art, s, &mut f, &[NEWS, LTS]);
        for (x, y, i) in [(15, 445, 6u8), (55, 455, 6), (35, 475, 6), (15, 515, 7), (35, 535, 7), (55, 565, 7)] {
            assert_eq!(o.hit(x, y), Some(Btn::LtTabEmpty(i)), "({x}, {y}): zone 0x2C5 + {i}");
        }
        assert!(matches!(o.hit(35, 380), Some(Btn::Person(_))), "tab 5 (0x2CA) is a lieutenant's");
        let before = (o.sel, o.lt, o.group.clone(), o.page, o.right_page());
        step(&mut o, &art, s, &mut f, 35, 475);
        step(&mut o, &art, s, &mut f, 35, 535);
        assert_eq!((o.sel, o.lt, o.group.clone(), o.page, o.right_page()), before, "an empty tab does nothing");
    }

    /// The week-4 state of Week 25.011 (run 34, the original's week played in the emulator): report tab 5 (Recruit)
    /// enabled, two candidates in category 2.
    fn setup_week4() -> Option<(Art, Session)> {
        let (art, _) = setup()?;
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/extract/state/r34_week4_Week 25.011.sav");
        Some((art, Session::load(&g, p).ok()?))
    }

    /// Run 80 j: the Recruit page's run 78 h behaviours against the original on a save with report tab 5 enabled
    /// (re/notes/r80j/item0.txt, item1.txt, item2.txt; outputs .out; EmuOrg on r34_week4_Week 25.011.bin): tab 5
    /// (347, 337) opens right page 6 (`+0x14CC` 5, category `+0x36F8` 2); candidate 0's portrait (520, 100) selects
    /// him (`+0x36FC` 0, `+0x3700` set); squad row 0 (190, 365) drops him and releases the tab (`+0x14CC` -1) on the
    /// page; tab 5 then presses it again on the page (category 2), and once more goes back to right page 2; Orders
    /// (324, 68) leaves for right page 2 with the plan card; the current category tab (460, 170) changes nothing;
    /// candidate 1 (520, 180) is `+0x36FC` 1.
    #[test]
    fn recruit_page_matches_the_original_on_week4() {
        use crate::organiser::reports::RepBtn;
        let Some((art, mut s)) = setup_week4() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        const TAB5: (i32, i32) = (347, 337);
        // `+0x14CC` as the port keeps it: report tab 5 on the Recruit page is `rec_tab_off` (released) or pressed
        let tab = |o: &Organiser| if o.page == Page::Recruit { (!o.rec_tab_off).then_some(5) } else { o.rep.tab };
        let o = open(&art, s, &mut f, &[NEWS, LTS, REPORTS]);
        assert!(o.buttons.iter().any(|b| b.4 == Btn::Rep(RepBtn::Tab(5))), "tab 5 enabled");
        assert!(!o.buttons.iter().any(|b| b.4 == Btn::Rep(RepBtn::Tab(4))), "tab 4 disabled (item0.out zone 0xB)");
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, REPORTS, TAB5]);
        assert_eq!((o.page, tab(&o), o.rec_cat), (Page::Recruit, Some(5), 2), "tab 5: right page 6");
        let cands: Vec<_> = [(520, 100), (520, 180)].iter().map(|&(x, y)| o.hit(x, y)).collect();
        assert!(cands.iter().all(|b| matches!(b, Some(Btn::Person(_)))), "candidates 0xA6 / 0xA7: {cands:?}");
        step(&mut o, &art, s, &mut f, 520, 100);
        let Some(Btn::Person(c0)) = cands[0] else { unreachable!() };
        assert_eq!(o.sel, Some(c0), "candidate 0 selected");
        step(&mut o, &art, s, &mut f, 190, 365);
        assert_eq!((o.page, tab(&o)), (Page::Recruit, None), "a squad row releases tab 5 on the page");
        assert_ne!(o.sel, Some(c0), "and drops the candidate");
        step(&mut o, &art, s, &mut f, TAB5.0, TAB5.1);
        assert_eq!((o.page, tab(&o), o.rec_cat), (Page::Recruit, Some(5), 2), "tab 5 again: on the page");
        step(&mut o, &art, s, &mut f, TAB5.0, TAB5.1);
        assert_eq!((o.page, tab(&o), o.right_page()), (Page::Lieutenants, None, 2), "tab 5 once more: right page 2");
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, REPORTS, TAB5]);
        step(&mut o, &art, s, &mut f, ORDERS.0, ORDERS.1);
        assert_eq!((o.page, o.right_page(), o.ord.open, o.ord.view.is_some()), (Page::Lieutenants, 2, true, true), "Orders");
        let mut o = open(&art, s, &mut f, &[NEWS, LTS, REPORTS, TAB5]);
        step(&mut o, &art, s, &mut f, 460, 170);
        assert_eq!((o.page, tab(&o), o.rec_cat), (Page::Recruit, Some(5), 2), "the current category tab");
        step(&mut o, &art, s, &mut f, 520, 180);
        let Some(Btn::Person(c1)) = cands[1] else { unreachable!() };
        assert_eq!(o.sel, Some(c1), "candidate 1");
    }

    /// Run 80 j: the squad panel's rows on a mid-week save (re/notes/r80j/item3.txt, item4.txt, item5.txt; EmuOrg on
    /// r34_week4_Week 25.011.bin): `Org_lt_slots_build` 0x5FF5E0 takes the lieutenant's list `+0x1A0` (class 0x1D)
    /// and then his list `+0x1C0` (the hoods out on the streets, class 0x1C) with each element's `+0x114`; with no
    /// `+0x1A0` hoods in this save the slot counts `+0x20` are 9, 9, 6, 9, 3, 6 and squad rows 0x79 / 0x7A are at
    /// (190, 365) / (190, 386) on the plain page. The port took `+0x1A0` only (no rows at all here).
    #[test]
    fn squad_rows_take_the_street_list_like_the_original() {
        let Some((art, mut s)) = setup_week4() else { return };
        let mut f = Frame::new(800, 600);
        let s = &mut s;
        let lts = crate::organiser::reports::lt_slots(&s.world, crate::organiser::player_gang(s));
        let counts: Vec<usize> = lts.iter().map(|&l| crate::organiser::squad_rows(&s.world, l).len()).collect();
        assert_eq!(counts, [9, 9, 6, 9, 3, 6], "slot counts +0x20");
        let o = open(&art, s, &mut f, &[NEWS, LTS]);
        let rows = crate::organiser::squad_rows(&s.world, lts[0]);
        assert_eq!(o.hit(190, 365), Some(Btn::Person(rows[0])), "row 0x79");
        assert_eq!(o.hit(190, 386), Some(Btn::Person(rows[1])), "row 0x7A");
    }
}
