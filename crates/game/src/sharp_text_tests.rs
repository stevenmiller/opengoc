// SPDX-License-Identifier: GPL-3.0-or-later
//! The sharp text option (docs/design/sharp-text.md) against the pictures without it. Each screen is drawn twice into a
//! frame of its own size: as always, and with a text log. The log must have the same words, and its frame with the
//! words' old pixels put back where they can be seen must be the first picture, pixel by pixel. So no word is lost, none
//! is drawn where a later window covers it, and nothing but text changed. They skip without an install.

use super::*;
use platform::sharptext::{self, Log, Map, Shown};

/// `draw` without and with a text log on a `w` x `h` frame that will be shown twice as large; the runs.
fn same_picture(what: &str, (w, h): (i32, i32), mut draw: impl FnMut(&mut Frame)) -> Vec<Shown> {
    let mut plain = Frame::new(w, h);
    draw(&mut plain);
    let mut f = Frame::new(w, h);
    let mut log = Log::new(w, h, 2.0);
    log.keep_pixels();
    f.sharp = Some(Box::new(log));
    draw(&mut f);
    let log = f.sharp.take().expect("the log stays on the frame");
    let mut px = f.px.clone();
    log.restore(&mut px);
    let wrong: Vec<usize> = (0..px.len()).filter(|&i| px[i] != plain.px[i]).collect();
    if let Some(&i) = wrong.first() {
        panic!("{what} at {w}x{h}: {} pixels differ, the first at {},{}", wrong.len(), i as i32 % w, i as i32 / w);
    }
    let runs = log.overlay().runs();
    println!("{what} at {w}x{h}: {} runs, left to the pixels: {:?}", runs.len(), log.refused());
    assert!(log.refused().len() * 20 <= runs.len(), "{what}: too many words keep their pixels: {:?}", log.refused());
    runs
}

fn has(runs: &[Shown], word: &str) -> bool {
    runs.iter().any(|r| r.text.contains(word))
}

#[test]
fn every_organiser_page_keeps_its_words_and_places() {
    let Some((_, art, s)) = shell_tests::fixture() else { return };
    use organiser::Page;
    for size in [(640, 480), (800, 600), (1024, 768)] {
        portrait::set_small(size.0 == 640);
        for page in [Page::Lieutenants, Page::Recruit, Page::Accountant, Page::Gangs, Page::Lawyer, Page::Resources, Page::News, Page::Graphs, Page::Maps, Page::Options] {
            let mut o = organiser::Organiser::new();
            o.page = page;
            // the first draw settles the page (its lists and map windows)
            o.draw(&mut Frame::new(size.0, size.1), &art, &s);
            let runs = same_picture(&format!("{page:?}"), size, |f| o.draw(f, &art, &s));
            if matches!(page, Page::Accountant | Page::News | Page::Lieutenants | Page::Gangs) {
                assert!(runs.len() >= 3, "{page:?} at {size:?}: {} runs", runs.len());
            }
        }
    }
    portrait::set_small(false);
}

/// A dialog box over a page: the words under it are hidden, its own are there.
#[test]
fn a_box_hides_the_words_under_it() {
    let Some((_, art, s)) = shell_tests::fixture() else { return };
    let mut o = organiser::Organiser::new();
    o.page = organiser::Page::Accountant;
    let size = (800, 600);
    o.draw(&mut Frame::new(800, 600), &art, &s);
    let before = same_picture("a page", size, |f| o.draw(f, &art, &s));
    let m = msgbox::MsgBox::week_end(&art, "Week 1 has ended.");
    let after = same_picture("a page with a box", size, |f| {
        o.draw(f, &art, &s);
        m.draw(f, &art);
    });
    assert!(has(&after, "ended."), "{after:?}");
    let seen = |runs: &[Shown]| runs.iter().map(|r| r.seen).sum::<usize>();
    let boxed: Vec<Shown> = after.iter().filter(|r| !has(std::slice::from_ref(r), "ended.")).cloned().collect();
    assert!(boxed.len() <= before.len() && seen(&boxed) < seen(&before), "the box covers part of the page's words");
}

#[test]
fn every_menu_page_keeps_its_words_and_places() {
    let Ok(g) = formats::GameDir::locate(&[]) else { return };
    if !g.path("Graphics/Menu/Main Menu.bmp").is_file() {
        return;
    }
    let Ok(art) = Art::load(&g) else { return };
    // by their buttons: Main, New Game, Change Details, Game Options, Advanced, Game Rules, Scenarios, Load, Tutorials,
    // Hall of Fame, the next list, Short Game
    let walks = [
        "", "320,99", "320,99;320,151", "320,99;320,345", "320,99;320,345;320,451", "320,99;320,345;128,406", "320,99;320,345;320,54",
        "320,174", "320,254", "320,296", "320,296;80,451", "320,99;320,345;523,54",
    ];
    let mut words = 0;
    for walk in walks {
        let mut m = mainmenu::Menu::new(&g);
        m.script(walk);
        // `render` starts its own log from the option (off here): keep the one of the test
        let runs = same_picture(&format!("menu {walk:?}"), (640, 480), |f| m.draw_page(f, &art));
        words += runs.len();
    }
    assert!(words > 60, "{words} runs on the menu pages");
}

/// The message log, a tooltip on the City Plan's toolbar and the pointer over it.
#[test]
fn windows_tooltips_and_the_pointer() {
    let Some((g, art, mut s)) = shell_tests::fixture() else { return };
    msglog::init(&g);
    let boss = s.world.gangs[usize::from(s.world.values.g_505)].boss;
    if let Some(p) = sim::message_log::pos_of(&s.world, boss) {
        sim::message_log::fight(&mut s.world, boss, 0, p);
    }
    let mut log = msglog::LogUi::default();
    log.open(&s, &art, 0, (800, 600));
    log.update(&mut s, &art);
    let runs = same_picture("message log", (800, 600), |f| {
        f.fill(0, 0, 800, 600, 0x203040);
        log.draw(f, &art, &s);
    });
    assert!(!runs.is_empty());
    let mut tips = tooltip::Tooltips::load(&g);
    for now in [1, 1500] {
        tips.request(8, (200, 60));
        tips.update(now);
    }
    let draw_tip = |f: &mut Frame, pointer: bool| {
        tips.draw(f, &art.rgb);
        if pointer {
            cursor::draw(f, &art, cursor::ARROW, 205, 64);
        }
    };
    let bare = same_picture("tooltip", (800, 600), |f| draw_tip(f, false));
    let under = same_picture("tooltip under the pointer", (800, 600), |f| draw_tip(f, true));
    let seen = |r: &[Shown]| r.iter().map(|r| r.seen).sum::<usize>();
    assert!(!bare.is_empty() && seen(&under) < seen(&bare), "{bare:?} {under:?}");
}

/// The interface layer's words come out of the frame's log unchanged, and a later layer hides them where it drew.
#[test]
fn the_interface_layer_hands_its_words_on() {
    let Some((_, art, _)) = shell_tests::fixture() else { return };
    sharptext::set_on(true);
    let text = |f: &mut Frame| {
        f.fill(20, 20, 300, 40, 0xFFEEDD);
        f.text(&art, 30, 30, "Wide sample");
    };
    let mut alone = Frame::new(1280, 720);
    alone.start_text(1.5);
    text(&mut alone);
    let want = alone.text_overlay().expect("a run").runs();
    let mut f = Frame::new(1920, 1080);
    f.start_text(1.0);
    let map = Map::over((1280, 720), (1920, 1080));
    uiscale::with_ui_layer(1280, 720, map, &mut f, text, |f, l| f.blit_resampled(l, true));
    let got = f.text_overlay().expect("a run");
    assert_eq!(got.runs(), want);
    // painted: dark strokes inside the run's place in the frame, and nowhere else
    let bare = f.px.clone();
    let full = f.picture();
    let changed: Vec<(i32, i32)> = (0..bare.len()).filter(|&i| bare[i] != full[i]).map(|i| (i as i32 % 1920, i as i32 / 1920)).collect();
    let (ax, ay, aw, ah) = want[0].area;
    assert!(changed.len() > 200, "{}", changed.len());
    assert!(changed.iter().all(|&(x, y)| x >= ax * 3 / 2 - 1 && x <= (ax + aw) * 3 / 2 + 1 && y >= ay * 3 / 2 - 1 && y <= (ay + ah) * 3 / 2 + 1));
    // the pointer's layer over the left half
    let mut f2 = Frame::new(1920, 1080);
    f2.start_text(1.0);
    uiscale::with_ui_layer(1280, 720, map, &mut f2, text, |f, l| f.blit_resampled(l, true));
    uiscale::with_ui_layer(1280, 720, map, &mut f2, |l| l.fill(0, 0, 60, 720, 0), |f, l| f.blit_resampled(l, true));
    let hidden = f2.text_overlay().expect("a run").runs();
    assert!(hidden[0].seen > 0 && hidden[0].seen < want[0].seen);
    // at 1x nothing is written down
    let mut one = Frame::new(1280, 720);
    one.start_text(1.0);
    text(&mut one);
    assert!(one.text_overlay().is_none());
    let mut off = Frame::new(1280, 720);
    text(&mut off);
    assert_eq!(one.px, off.px, "1x is the picture without the option");
    sharptext::set_on(false);
}
