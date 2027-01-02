// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use super::super::Category;

const SIZES: [(i32, i32); 3] = [(640, 480), (800, 600), (1280, 720)];

fn sample(week: u32, level: Level, title: &str) -> Entry {
    Entry { week, ..Entry::new(level, Category::Crew, title).line("Report").at([(week as i32, 1)]) }
}

fn data<'a>(entries: &'a [Entry], rivals: &'a [Rival]) -> Data<'a> {
    Data { entries, read: 0, rivals, sources: &[], allow_full: true }
}

fn rival(slot: usize, sites: &[Place]) -> Rival {
    let sites = sites.iter().map(|&p| (p, "Sample site".into())).collect();
    Rival { slot, boss: Some(slot as u32), name: format!("Rival {slot}"), stance: 1, sites }
}

fn trace(slot: usize, pos: Place, who: &str, how: &str) -> Discovery {
    Discovery { slot, boss: Some(slot as u32), pos, week: 4, time: "Day three".into(), who: who.into(), how: how.into() }
}

fn art() -> Option<Art> {
    let Some(g) = formats::test_game_dir() else { eprintln!("skipped: needs font files"); return None };
    crate::org_art::init(&g);
    Some(Art::load(&g).unwrap())
}

fn opened(d: Data<'_>) -> State {
    let mut v = State::default();
    assert_eq!(v.open(d), Action::Opened);
    v
}

#[test]
fn a_week_opens_at_its_first_new_trouble_and_hidden_reports_do_not_show() {
    let entries = [
        sample(1, Level::Important, "Old"),
        sample(3, Level::Routine, "Books"),
        sample(3, Level::Urgent, "Read before"),
        sample(3, Level::Urgent, "New"),
        Entry { hidden: true, ..sample(3, Level::Urgent, "Private") },
        Entry { hidden: true, ..sample(4, Level::Urgent, "Private week") },
    ];
    let d = Data { read: 3, ..data(&entries, &[]) };
    assert_eq!(d.unread(), 1);
    let mut v = opened(d);
    assert_eq!((v.week, v.pick), (3, 3));
    assert_eq!((v.weeks(d), v.rows(3, d)), (vec![1, 3], vec![2, 3, 1]));
    // Up and down follow the page, and stop at its ends.
    for (key, pick) in [(0x26, 2), (0x26, 2), (0x28, 3), (0x23, 1), (0x28, 1), (0x24, 2)] {
        v.key(key, d);
        assert_eq!(v.pick, pick);
    }
    assert_eq!(v.key(0x0d, d), Action::Locate(vec![(3, 1)]));
    v.key(0x25, d);
    v.key(0x25, d);
    assert_eq!((v.week, v.pick), (1, 0));
    v.key(0x27, d);
    v.key(0x27, d);
    assert_eq!((v.week, v.pick), (3, 3));
    // The cheat adds its rows around the chosen one, and takes them away again.
    v.key(0x46, d);
    assert_eq!((v.pick, v.rows(3, d), v.weeks(d)), (3, vec![2, 3, 4, 1], vec![1, 3, 4]));
    v.key(0x27, d);
    assert_eq!((v.week, v.pick), (4, 5));
    v.key(0x46, d);
    assert_eq!((v.week, v.pick), (3, 3));
    v.key(0x46, d);
    v.close();
    assert!(!v.is_open() && !opened(d).is_full());
}

#[test]
fn private_facts_need_both_the_flag_and_the_view() {
    let entries = [
        Entry { rival: Some(4), ..sample(2, Level::Important, "Stance") },
        Entry { extended: Some("Whole story".into()), ..sample(3, Level::Urgent, "Known") },
        Entry { hidden: true, ..sample(5, Level::Urgent, "Private") },
    ];
    let rivals = [rival(1, &[]), rival(4, &[(8, 7), (9, 9)])];
    let sources = [trace(4, (9, 9), "The scout", "A visit.")];
    let allowed = Data { sources: &sources, ..data(&entries, &rivals) };
    let ordinary = Data { allow_full: false, ..allowed };
    let mut v = opened(ordinary);
    v.key(0x46, ordinary);
    assert!(!v.is_full());
    assert_eq!((v.weeks(ordinary), v.perform(Cmd::Pick(2), ordinary), v.pick), (vec![2, 3], Action::None, 1));
    v.key(0x09, ordinary);
    v.key(0x28, ordinary);
    for d in [ordinary, allowed] {
        assert!(v.watch && v.rival == 1 && v.page(d).is_none());
        assert_eq!(v.key(0x0d, d), Action::None);
    }
    v.key(0x46, allowed);
    let page = v.page(allowed).unwrap().into_owned();
    assert!(page.detail.contains("The scout") && page.detail.contains("No record"));
    assert_eq!(v.key(0x0d, allowed), Action::Locate(vec![(8, 7), (9, 9)]));
    // Without the flag there is no address left in the view.
    assert_eq!(v.key(0x0d, ordinary), Action::None);
    assert!(!v.is_full());
    // A report about a rival opens from his page.
    assert_eq!((v.perform(Cmd::Pick(0), ordinary), v.watch, v.week, v.pick), (Action::None, false, 2, 0));
}

#[test]
fn the_public_book_is_identical_when_rivals_learn_an_address() {
    let Some(a) = art() else { return };
    let known = [rival(1, &[]), rival(2, &[(3, 4)])];
    let unknown = [rival(1, &[]), rival(2, &[])];
    let public = [
        Entry { rival: Some(2), ..sample(2, Level::Important, "Stance") },
        sample(3, Level::Urgent, "Arson"),
    ];
    let mut entries = public.to_vec();
    entries[1].extended = Some("Report\nThe whole story".into());
    entries.push(Entry { hidden: true, rival: Some(2), ..sample(3, Level::Urgent, "Found") });
    entries.push(Entry { hidden: true, ..sample(4, Level::Urgent, "Found") });
    let sources = [trace(2, (3, 4), "Visitor", "A visit.")];
    for (w, h) in SIZES {
        for allow_full in [false, true] {
            let render = |v: &mut State, d, mouse, planning| {
                let mut f = Frame::ui(w, h);
                v.draw(&mut f, &a, d, mouse, planning);
                f.px
            };
            let d = Data { sources: &sources, allow_full, ..data(&entries, &known) };
            let blank = Data { allow_full, ..data(&public, &unknown) };
            let mut v = State::default();
            for plan in [true, false] {
                render(&mut v, d, (-1, -1), plan);
                let mouse = (v.tab.0 + 1, v.tab.1 + 1);
                assert!(render(&mut v, d, mouse, plan) == render(&mut v, blank, mouse, plan));
            }
            v.open(d);
            for key in [0x24, 0x25, 0x27, 0x09, 0x28] {
                v.key(key, d);
                assert!(render(&mut v, d, (-1, -1), true) == render(&mut v, blank, (-1, -1), true));
                assert_eq!(v.hits.iter().any(|h| h.1 == Cmd::Full), allow_full);
            }
            v.key(0x46, d);
            assert_eq!(render(&mut v, d, (-1, -1), true) != render(&mut v, blank, (-1, -1), true), allow_full);
        }
    }
}

#[test]
fn every_row_of_a_long_week_can_be_reached() {
    let Some(a) = art() else { return };
    let levels = [Level::Urgent, Level::Important, Level::Routine];
    let entries: Vec<_> = (0..70).map(|i| sample(1, levels[i % 3], &format!("Row {i}"))).collect();
    let d = data(&entries, &[]);
    for (w, h) in SIZES {
        let mut f = Frame::ui(w, h);
        let mut v = opened(d);
        let order = v.rows(1, d);
        let mut check = |v: &mut State| {
            v.draw(&mut f, &a, d, (-1, -1), true);
            let row = v.hits.iter().find(|h| h.1 == Cmd::Pick(v.pick)).expect("the chosen row is out of sight").0;
            assert!(row.0 >= 0 && row.1 >= 0 && row.0 + row.2 <= w && row.1 + row.3 <= h);
        };
        check(&mut v);
        for (key, seen) in [(0x28, order.clone()), (0x26, order.iter().rev().copied().collect())] {
            assert_eq!(v.pick, seen[0]);
            for &next in &seen[1..] {
                v.key(key, d);
                assert_eq!(v.pick, next);
                check(&mut v);
            }
        }
    }
}

#[test]
fn a_wide_figure_stays_on_the_report_page() {
    let Some(a) = art() else { return };
    for (w, h) in SIZES {
        let render = |figure: &str| {
            let entries = [sample(1, Level::Routine, "Books").line(format!("Total\t{figure}"))];
            let d = data(&entries, &[]);
            let mut f = Frame::ui(w, h);
            opened(d).draw(&mut f, &a, d, (-1, -1), true);
            f.px
        };
        let short = render("1");
        let long = render(&"Wide figure ".repeat(24));
        for (a, b) in short.chunks_exact(w as usize).zip(long.chunks_exact(w as usize)) {
            assert_eq!(&a[..w as usize / 2], &b[..w as usize / 2]);
        }
    }
}

#[test]
fn press_the_drawn_controls_at_every_size() {
    let Some(a) = art() else { return };
    let word = "W".repeat(30);
    let w = Frame::ctext_width(&a.font, &word) - 1;
    let rows = pages::lines(&a.font, &word, w);
    assert_eq!(rows.concat(), word);
    assert!(rows.iter().all(|row| Frame::ctext_width(&a.font, row) <= w));
    let mut long = Entry { rival: Some(1), ..sample(2, Level::Urgent, &"A very long title ".repeat(9)) };
    long.detail = format!("{}\n{}\tFigure\nShort\t{}", "A long report for the record. ".repeat(48), "Label ".repeat(30), "Long figure ".repeat(12));
    let entries = [sample(1, Level::Important, "First"), long, sample(2, Level::Routine, "Second")];
    let sites: Vec<_> = (0..12).map(|i| (i, 3)).collect();
    let rivals = [rival(1, &sites), rival(2, &[])];
    let sources = [trace(1, (0, 3), &"Very long name ".repeat(8), &"The rest follows on another sheet. ".repeat(10))];
    let d = Data { sources: &sources, ..data(&entries, &rivals) };
    for (w, h) in SIZES {
        let mut f = Frame::ui(w, h);
        let mut v = State::default();
        v.draw(&mut f, &a, d, (-1, -1), false);
        assert!(v.tab.0 > 436 && v.tab.0 + v.tab.2 <= w - 136);
        v.draw(&mut f, &a, d, (-1, -1), true);
        let Rect(x, y, tw, th) = v.tab;
        assert!(v.hit(x + tw/2, y + th/2) && !v.hit(w/2, h/2));
        assert!(y >= if w == 640 { 459 } else { (h - 600)/2 + 573 });
        v.open(d);
        let mut press = |v: &mut State, cmd| {
            v.draw(&mut f, &a, d, (-1, -1), true);
            let Rect(x, y, w, h) = v.hits.iter().find(|h| h.1 == cmd).unwrap_or_else(|| panic!("missing {cmd:?}")).0;
            assert!(x >= 0 && x + w <= f.w && y >= 0 && y + h <= f.h);
            v.click(x + w/2, y + h/2, d)
        };
        assert_eq!((v.week, v.pick), (2, 1));
        press(&mut v, Cmd::Leaf(1));
        assert_eq!((v.leaf, press(&mut v, Cmd::Locate)), (1, Action::Locate(vec![(2, 1)])));
        // The wheel turns the sheets on the right and the rows on the left.
        v.draw(&mut Frame::ui(w, h), &a, d, (w - 1, h/2), true);
        v.wheel(1, d);
        assert_eq!((v.leaf, v.pick), (0, 1));
        v.draw(&mut Frame::ui(w, h), &a, d, (1, h/2), true);
        v.wheel(-1, d);
        assert_eq!(v.pick, 2);
        press(&mut v, Cmd::Pick(1));
        press(&mut v, Cmd::Week(-1));
        assert_eq!((v.week, v.pick), (1, 0));
        press(&mut v, Cmd::Week(1));
        press(&mut v, Cmd::Watch(true));
        press(&mut v, Cmd::Rival(1));
        press(&mut v, Cmd::Rival(0));
        press(&mut v, Cmd::Full);
        assert!(v.watch && v.is_full());
        press(&mut v, Cmd::Leaf(1));
        assert_eq!((v.leaf, press(&mut v, Cmd::Locate)), (1, Action::Locate(sites.clone())));
        press(&mut v, Cmd::Full);
        press(&mut v, Cmd::Pick(1));
        assert!(!v.watch && !v.is_full() && v.pick == 1);
        press(&mut v, Cmd::Watch(true));
        press(&mut v, Cmd::Watch(false));
        assert_eq!(press(&mut v, Cmd::Close), Action::Close);
    }
}
