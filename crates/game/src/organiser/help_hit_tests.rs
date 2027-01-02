// SPDX-License-Identifier: GPL-3.0-or-later
//! Help mode over the organiser: each control gives its own help number (`Organiser::help_at`, the organiser's slot 30
//! 0x5FDEF0 = `+0x13BE`, which the hit tests set and clear, 0x58EFD0). The organiser's records lie in front of the map
//! windows, so the order verbs painted over the Rooftop window's left side answer with their own entry, not the
//! Rooftop window's 0x1F5; the Gangs page's five stance buttons answer 467..471 on every gang tab. They need the
//! install and a saved game and report a skip without them.
use super::reports::RepBtn;
use super::*;

/// The install's session on the Lieutenants / Gangs pages (the measured week-25 save when there, else a week-11 one).
fn setup() -> Option<(Art, Session)> {
    let g = formats::test_game_dir()?;
    org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    crate::rooftop::init(&g);
    let s = ["Week 25.011", "Week 11.011", "Week 12.012"].iter().find_map(|n| crate::testdata::has(&g, n).then(|| crate::testdata::session(&g, n)).flatten())?;
    Some((Art::load(&g).ok()?, s))
}

fn centre(o: &Organiser, b: Btn) -> Option<(i32, i32)> {
    o.buttons.iter().rev().find(|x| x.4 == b).map(|&(x, y, w, h, _)| (x + w / 2, y + h / 2))
}

fn press(o: &mut Organiser, s: &mut Session, f: &mut Frame, art: &Art, b: Btn) {
    o.draw(f, art, s);
    let (x, y) = centre(o, b).unwrap_or_else(|| panic!("{b:?} not drawn"));
    o.click(s, x, y);
    o.release(s, x, y);
    o.draw(f, art, s);
}

/// Our text exists for the help number (GU36's file), so the window shows more than the original's line.
fn has_more(id: i32) -> bool {
    crate::help_more::more_in(crate::help_more::default_table(), id).is_some()
}

/// The order verbs of every category: each, enabled or greyed, gives its own entry (the order guide row of GU31, or
/// the original's 182..193 / 384..396 with `--keep-bug GU31`) and never the Rooftop window's 0x1F5 behind it; the
/// paper strip around them gives no help line (the group's background sets none); the Rooftop client further right
/// still gives 0x1F5.
#[test]
fn order_verbs_give_their_own_help_not_the_rooftop_windows() {
    let Some((art, mut s)) = setup() else { return };
    if super::reports::recs().is_none() || crate::rooftop::art().is_none() {
        return;
    }
    let mut o = Organiser::new();
    o.page = Page::Lieutenants;
    let mut f = Frame::new(800, 600);
    o.draw(&mut f, &art, &s);
    press(&mut o, &mut s, &mut f, &art, Btn::Rep(RepBtn::Orders));
    let guide = crate::fixes::global().has("GU31");
    let mut seen = 0;
    for cat in 0..4u8 {
        press(&mut o, &mut s, &mut f, &art, Btn::Rep(RepBtn::Cat(cat)));
        let verbs: Vec<(u8, i32, i32)> = o
            .buttons
            .iter()
            .filter_map(|&(x, y, w, h, b)| match b {
                Btn::Rep(RepBtn::Verb(i)) => Some((i, x + w / 2, y + h / 2)),
                _ => None,
            })
            .collect();
        for (i, x, y) in verbs {
            let id = o.help_at(&art, &s, x, y);
            let ok = if guide { (0xE000..0xE000 + 61).contains(&id) } else { (182..=193).contains(&id) || (384..=396).contains(&id) };
            assert!(ok, "category {cat} verb {i}: help {id:#x}");
            assert!(has_more(id), "category {cat} verb {i}: help {id:#x} has no entry in help-more.md");
            seen += 1;
        }
        // the strip's rectangle: a greyed verb (not a button, but its record is hit) gives its own entry, the rest no
        // help line; never the Rooftop window's
        let strip = o.buttons.iter().find(|b| b.4 == Btn::Rep(RepBtn::VerbStrip)).copied().expect("the verb strip");
        let on_strip = (strip.0..strip.0 + strip.2).flat_map(|x| (strip.1..strip.1 + strip.3).map(move |y| (x, y))).filter(|&(x, y)| o.hit(x, y) == Some(Btn::Rep(RepBtn::VerbStrip)));
        let ids: std::collections::BTreeSet<i32> = on_strip.map(|(x, y)| o.help_at(&art, &s, x, y)).collect();
        assert!(ids.contains(&0), "category {cat}: strip help numbers {ids:?}");
        assert!(ids.iter().all(|&id| id != 0x1F5 && id != 500), "category {cat}: strip help numbers {ids:?}");
    }
    assert!(seen >= 4, "verbs were not exercised");
    // the Rooftop window itself, right of the strip
    let (x, y, w, h) = o.buttons.iter().find(|b| b.4 == Btn::LtMap(super::ltmap::MapBtn::Client)).map(|&(x, y, w, h, _)| (x, y, w, h)).expect("the Rooftop window");
    assert_eq!(o.help_at(&art, &s, x + w - 8, y + h / 2), 0x1F5);
}

#[test]
fn graph_and_report_colours_survive_a_save() {
    let Some(g) = formats::test_game_dir() else { return };
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let check = |w: &World| {
        let slots = colour_gangs(w);
        for gang in 0..w.gang_count() {
            let colour = crate::plan::gang_colour(w, gang);
            assert_eq!(slots[colour], Some(gang as u8));
            assert_eq!(gang_ink_index(w, gang), org_art::ink::ROWS4[colour]);
        }
    };
    check(&s.world);
    for choice in 0..4 {
        for (gang, colour) in sim::new_city::build::gang_colours(choice).into_iter().enumerate() {
            s.world.values.g_214[gang] = colour;
        }
        check(&s.world);
    }
    let save = s.world.to_save(s.raw.clone());
    let loaded = World::from_save(save, formats::tables::Tables::load(&g).unwrap());
    assert_eq!(colour_gangs(&loaded), colour_gangs(&s.world));
    check(&loaded);
}

/// 0x74EDA0: the boss, roster, clipboard and offer buttons follow the colour of the tab.
#[test]
fn gang_tabs_follow_saved_colours() {
    let Some(g) = formats::test_game_dir() else { return };
    org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let mut s = Session::new_game(&g, "Scene1.dat").unwrap();
    let mut o = Organiser::new();
    o.page = Page::Gangs;
    let mut f = Frame::new(800, 600);
    for (gang, colour) in [2, 3, 1, 0].into_iter().enumerate() {
        s.world.values.g_214[gang] = colour;
    }
    // The graph legend and both lieutenant reports use the same fixed artwork.
    assert_eq!(colour_gangs(&s.world), [Some(3), Some(2), Some(0), Some(1)]);
    for (tab, gang) in [(0, 3), (2, 0), (1, 2), (3, 1)] {
        o.fire(&mut s, Btn::GangTab(tab), None, 0, 0);
        o.draw(&mut f, &art, &s);
        assert_eq!(o.tab_gang(&s.world), gang);
        assert_eq!(o.clip.sub, usize::from(tab) + 2);
        assert_eq!(o.gangs_ids(&s), gangs_hoods(&s.world, gang, s.player(), 0));
        let offer = if gang == s.player() { Btn::OfferSelf(0) } else { Btn::Offer(gang as u8, 0) };
        assert!(centre(&o, offer).is_some());
    }
}

/// The Gangs page: the five stance buttons give 467..471 on a rival's tab and on the player's own, and the
/// unattached tab, which the original does not hit-test them on, gives none.
#[test]
fn stance_buttons_give_their_own_help_on_every_gang_tab() {
    let Some((art, mut s)) = setup() else { return };
    let mut o = Organiser::new();
    o.page = Page::Gangs;
    let mut f = Frame::new(800, 600);
    let (me, me_obj) = (s.player(), player_gang(&s));
    let (mut own, mut rival) = (0, 0);
    for tab in 0..5u8 {
        o.draw(&mut f, &art, &s);
        if centre(&o, Btn::GangTab(tab)).is_none() {
            continue;
        }
        press(&mut o, &mut s, &mut f, &art, Btn::GangTab(tab));
        let buttons: Vec<(usize, i32, i32, bool)> = o
            .buttons
            .iter()
            .filter_map(|&(x, y, w, h, b)| match b {
                Btn::Offer(_, k) => Some((usize::from(k), x + w / 2, y + h / 2, false)),
                Btn::OfferSelf(k) => Some((usize::from(k), x + w / 2, y + h / 2, true)),
                _ => None,
            })
            .collect();
        if tab == TAB_UNATTACHED {
            assert!(buttons.is_empty(), "the unattached tab hit-tests no stance button");
            continue;
        }
        for (k, x, y, is_own) in buttons {
            assert_eq!(o.help_at(&art, &s, x, y), 467 + k as i32, "tab {tab} stance {k}");
            assert!(has_more(467 + k as i32));
            assert_eq!(is_own, usize::from(tab) == crate::plan::gang_colour(&s.world, me));
            if is_own {
                // 0x74EF40 writes the selected gang's offer slot, including the player's own slot.
                let mut expected = s.world.clone();
                actions::set_offer(&mut expected, me_obj, me as u8, k as u8);
                o.click(&mut s, x, y);
                o.release(&mut s, x, y);
                assert_eq!(format!("{:?}", s.world.obj(me_obj).data), format!("{:?}", expected.obj(me_obj).data));
                own += 1;
            } else {
                rival += 1;
            }
        }
    }
    assert!(own >= 5 && rival >= 5, "own {own}, rival {rival}");
}

/// The Gangs page drawn on a fresh session before `org_art::init` (as the multiplayer smoke test's window did), then
/// the stance test after the usual set-up. Run by [`organiser_tables_do_not_depend_on_who_drew_first`] in a process of
/// its own: the organiser's record tables live as long as the process, so only a fresh one shows the order.
#[test]
#[ignore = "run in a process of its own by organiser_tables_do_not_depend_on_who_drew_first"]
fn gangs_page_drawn_before_init() {
    let Some(g) = formats::test_game_dir() else { return };
    let art = Art::load(&g).unwrap();
    let s = Session::shared_city(&g).unwrap();
    for page in [Page::Gangs, Page::Recruit, Page::Lieutenants] {
        let mut o = Organiser::new();
        o.page = page;
        o.draw(&mut Frame::new(800, 600), &art, &s);
    }
    stance_buttons_give_their_own_help_on_every_gang_tab();
}

/// An organiser drawn before the organiser art was set up left its record tables empty for the rest of the process
/// (the stance buttons, the recruit sort, the team strip and the clipboard's page arrow then failed in every later
/// test of the run). Now the tables come from the install either way.
#[test]
fn organiser_tables_do_not_depend_on_who_drew_first() {
    if formats::test_game_dir().is_none() || setup().is_none() {
        eprintln!("skipped: needs the install and a saved game");
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().expect("this test program"))
        .args(["organiser::help_hit_tests::gangs_page_drawn_before_init", "--exact", "--ignored", "--test-threads", "1"])
        .output()
        .expect("run the test program");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
}
