// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::session::Session;
use formats::GameDir;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gx_feedback_{tag}_{}", std::process::id()));
    std::fs::create_dir(&d).expect("fresh temp dir");
    d
}

fn a_context() -> Context {
    Context {
        build: "abc1234".into(),
        version: "0.0.0".into(),
        taken: "2030-01-02_03-04-05".into(),
        screen: "street".into(),
        page: None,
        organiser_bank: None,
        popups: vec!["message log".into(), "person popups: 2".into()],
        mouse: Some((12, 34)),
        resolution: (800, 600),
        ui_scale: 1.0,
        game: Some(GameInfo { week: 3, tick_in_week: 5000, game_time: 123_456, speed: 4, paused: false, player_gang: 1, gangs: 4, source: "Scene1.dat".into() }),
        asset_mode: "mixed".into(),
        asset_pack: Some("C:\\packs\\new art".into()),
        fix_mode: "custom".into(),
        fixes_on: 90,
        fixes_off: vec!["GU3".into()],
        save: "game.sav".into(),
    }
}

#[test]
fn the_inbox_is_the_variable_and_only_a_real_value() {
    assert_eq!(inbox_of(None), None);
    assert_eq!(inbox_of(Some("".into())), None);
    assert_eq!(inbox_of(Some("   ".into())), None);
    assert_eq!(inbox_of(Some("C:\\feedback".into())), Some(PathBuf::from("C:\\feedback")));
}

#[test]
fn only_ctrl_f1_is_the_hotkey() {
    assert!(is_hotkey(0x70 | platform::KEY_CTRL));
    assert!(is_hotkey(0x70 | platform::KEY_CTRL | platform::KEY_SHIFT));
    assert!(!is_hotkey(0x70), "F1 alone stays the help key");
    assert!(!is_hotkey(0x71 | platform::KEY_CTRL));
    assert!(!is_hotkey(0x70 | platform::KEY_SHIFT));
    assert!(!is_hotkey(0x70 | platform::KEY_CTRL | platform::KEY_REPEAT), "a held key opens one box");
}

#[test]
fn the_stamp_is_the_folder_name() {
    assert_eq!(stamp((2026, 12, 7, 9, 5, 3)), "2026-12-07_09-05-03");
    assert_eq!(stamp((2031, 1, 31, 23, 59, 59)), "2031-01-31_23-59-59");
}

#[test]
fn a_report_folder_holds_the_four_files() {
    let inbox = tmp("files").join("inbox");
    let note = "Menü is wrong: \"quoted\" ünïcode ✓\nsecond line";
    let r = Report { png: b"\x89PNG-bytes", note, context: "{}\n", save: Some(b"SAVEBYTES") };
    let dir = write_report(&inbox, "2030-01-02_03-04-05", &r, None).unwrap();
    assert_eq!(dir, inbox.join("2030-01-02_03-04-05"));
    assert_eq!(std::fs::read(dir.join("screenshot.png")).unwrap(), b"\x89PNG-bytes");
    assert_eq!(std::fs::read(dir.join("note.txt")).unwrap(), note.as_bytes(), "note.txt is the note's UTF-8, unchanged");
    assert_eq!(std::fs::read_to_string(dir.join("context.json")).unwrap(), "{}\n");
    assert_eq!(std::fs::read(dir.join("game.sav")).unwrap(), b"SAVEBYTES");
    let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    names.sort();
    assert_eq!(names, ["context.json", "game.sav", "note.txt", "screenshot.png"]);
    let _ = std::fs::remove_dir_all(inbox.parent().unwrap());
}

#[test]
fn no_game_means_no_save_file() {
    let inbox = tmp("nosave");
    let r = Report { png: b"p", note: "", context: "{}", save: None };
    let dir = write_report(&inbox, "2030-01-02_03-04-05", &r, None).unwrap();
    assert!(!dir.join("game.sav").exists());
    assert_eq!(std::fs::read(dir.join("note.txt")).unwrap(), b"", "an empty note is still a note.txt");
    let _ = std::fs::remove_dir_all(&inbox);
}

#[test]
fn two_reports_in_one_second_do_not_overwrite_each_other() {
    let inbox = tmp("twice");
    let a = write_report(&inbox, "2030-01-02_03-04-05", &Report { png: b"p", note: "first", context: "{}", save: None }, None).unwrap();
    let b = write_report(&inbox, "2030-01-02_03-04-05", &Report { png: b"p", note: "second", context: "{}", save: None }, None).unwrap();
    let c = write_report(&inbox, "2030-01-02_03-04-05", &Report { png: b"p", note: "third", context: "{}", save: None }, None).unwrap();
    assert_eq!([a.file_name().unwrap(), b.file_name().unwrap(), c.file_name().unwrap()], ["2030-01-02_03-04-05", "2030-01-02_03-04-05-2", "2030-01-02_03-04-05-3"]);
    assert_eq!(std::fs::read_to_string(a.join("note.txt")).unwrap(), "first");
    assert_eq!(std::fs::read_to_string(b.join("note.txt")).unwrap(), "second");
    let _ = std::fs::remove_dir_all(&inbox);
}

#[test]
fn a_report_is_never_written_inside_the_install() {
    let install = tmp("install");
    let inside = install.join("player-data").join("feedback");
    let r = Report { png: b"p", note: "x", context: "{}", save: Some(b"s") };
    let e = write_report(&inside, "2030-01-02_03-04-05", &r, Some(&install)).unwrap_err();
    assert!(e.contains("inside the game install"), "{e}");
    assert!(!inside.join("2030-01-02_03-04-05").exists(), "nothing was written");
    // a sibling folder is fine
    let outside = tmp("outside");
    assert!(write_report(&outside, "2030-01-02_03-04-05", &r, Some(&install)).is_ok());
    let _ = std::fs::remove_dir_all(&install);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn json_text_round_trips() {
    let mut c = a_context();
    c.page = Some("a \"quoted\" page\nwith tabs\tand é".into());
    let v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
    assert_eq!(v["page"], c.page.unwrap());
}

#[test]
fn report_context_identifies_the_screen_and_session() {
    let v: serde_json::Value = serde_json::from_str(&a_context().to_json()).unwrap();
    assert_eq!(v["build"], "abc1234");
    assert_eq!(v["screen"], "street");
    assert!(v["page"].is_null());
    assert_eq!(v["popups"], json!(["message log", "person popups: 2"]));
    assert_eq!(v["mouse"], json!({"x": 12, "y": 34}));
    assert_eq!(v["resolution"]["width"], 800);
    assert_eq!(v["resolution"]["height"], 600);
    assert_eq!(v["game"]["week"], 3);
    assert_eq!(v["game"]["tick_in_week"], 5000);
    assert_eq!(v["game"]["player_gang"], 1);
    assert_eq!(v["assets"], json!({"mode":"mixed","pack":r"C:\packs\new art"}));
    assert_eq!(v["fixes"]["mode"], "custom");
    assert_eq!(v["fixes"]["off"], json!(["GU3"]));
    assert_eq!(v["save"], "game.sav");
    let menu = menu_context("now", "Options", (640, 480), (1, 2));
    let v: serde_json::Value = serde_json::from_str(&menu.to_json()).unwrap();
    assert_eq!(v["screen"], "menu");
    assert_eq!(v["page"], "Options");
    assert!(v["game"].is_null());
    assert_eq!(v["save"], "no game loaded");
}

#[test]
fn the_asset_mode_is_read_from_the_pack_variables() {
    assert_eq!(asset_mode(None, None), ("original".into(), None));
    assert_eq!(asset_mode(None, Some("packonly")), ("original".into(), None), "a mode without a pack is the install");
    assert_eq!(asset_mode(Some(""), None), ("original".into(), None));
    assert_eq!(asset_mode(Some("P"), None), ("mixed".into(), Some("P".into())));
    assert_eq!(asset_mode(Some("P"), Some("PackOnly")), ("packonly".into(), Some("P".into())));
    assert_eq!(asset_mode(Some("P"), Some("independent")), ("independent".into(), Some("P".into())));
    assert_eq!(asset_mode(Some("P"), Some("whatever")).0, "mixed");
}

#[test]
fn the_fix_summary_tells_all_original_and_custom_apart() {
    let all: Vec<&str> = crate::fixes::SWITCHES.to_vec();
    assert_eq!(fix_summary(&all), ("all fixes".into(), all.len(), vec![]));
    let (mode, on, off) = fix_summary(&[]);
    assert_eq!((mode.as_str(), on, off.len()), ("original behaviour", 0, all.len()));
    // --original-bugs keeps GL9 on (the Game Rules witnesses decide the bar): still "original behaviour"
    let original = crate::fixes::FixSet::for_game(&["x".to_string(), "--original-bugs".to_string()], None);
    assert_eq!(fix_summary(&original.ids().collect::<Vec<_>>()).0, "original behaviour");
    let some: Vec<&str> = all.iter().copied().filter(|i| *i != "GU3" && *i != "K7").collect();
    assert_eq!(fix_summary(&some), ("custom".into(), all.len() - 2, vec!["K7".to_string(), "GU3".to_string()]));
}

fn six(s: &str) -> i32 {
    s.chars().count() as i32 * 6
}

#[test]
fn text_wraps_at_spaces_inside_long_words_and_at_newlines() {
    assert_eq!(wrap_with("", 60, &six), [""]);
    assert_eq!(wrap_with("short", 60, &six), ["short"]);
    assert_eq!(wrap_with("aaa bbb ccc ddd", 60, &six), ["aaa bbb ", "ccc ddd"]);
    assert_eq!(wrap_with("a\n\nb", 60, &six), ["a", "", "b"]);
    assert_eq!(wrap_with("qwerty1984z1234", 60, &six), ["qwerty1984", "z1234"], "a word wider than a line is cut");
    assert_eq!(wrap_with("xx qwerty1984z1234", 60, &six), ["xx ", "qwerty1984", "z1234"]);
    assert_eq!(wrap_with("note ends here ", 90, &six), ["note ends here "], "a trailing space stays (the caret goes after it)");
    for l in wrap_with("the quick brown fox jumps over the lazy dog and more and more words", 84, &six) {
        assert!(six(l.trim_end()) <= 84, "{l:?}");
    }
}

#[test]
fn the_box_takes_text_edits_it_and_answers() {
    let mut b = FeedbackBox::new(true);
    for c in "Hi there".chars() {
        b.ch(c as u32);
    }
    assert_eq!(b.text, "Hi there");
    assert_eq!(b.key(0x08), Step::Open);
    assert_eq!(b.text, "Hi ther");
    // Shift+Enter and Ctrl+Enter make a new line; Enter sends
    assert_eq!(b.key(0x0D | platform::KEY_SHIFT), Step::Open);
    b.ch('x' as u32);
    assert_eq!(b.key(0x0D | platform::KEY_CTRL), Step::Open);
    assert_eq!(b.text, "Hi ther\nx\n");
    assert_eq!(b.key(0x0D), Step::Send);
    assert_eq!(b.key(0x1B), Step::Cancel);
    // the control characters the keys also produce (Enter 13, Backspace 8, Esc 27, Tab 9, Delete 127) are not typed
    let before = b.text.clone();
    for c in [13, 8, 27, 9, 127, 0] {
        b.ch(c);
    }
    assert_eq!(b.text, before);
    // other keys do nothing; letters arrive as characters
    assert_eq!(b.key(0x41), Step::Open);
    assert_eq!(b.key(0x70 | platform::KEY_CTRL), Step::Open);
    assert_eq!(b.text, before);
    // non-Latin letters are kept in the note (the font shows what it has)
    b.ch('ж' as u32);
    assert!(b.text.ends_with('ж'));
}

#[test]
fn the_note_has_a_length_limit() {
    let mut b = FeedbackBox::new(false);
    for _ in 0..MAX_NOTE + 50 {
        b.ch('a' as u32);
    }
    assert_eq!(b.text.chars().count(), MAX_NOTE);
}

#[test]
fn the_buttons_answer_a_click() {
    let b = FeedbackBox::new(false);
    let mid = |(x, y, w, h): (i32, i32, i32, i32)| (x + w / 2, y + h / 2);
    let (ox, oy) = mid(OK_RECT);
    assert_eq!(b.click(ox, oy), Step::Send);
    let (cx, cy) = mid(CANCEL_RECT);
    assert_eq!(b.click(cx, cy), Step::Cancel);
    assert_eq!(b.click(AREA.0 + 10, AREA.1 + 10), Step::Open, "the text area is not a button");
    assert_eq!(b.click(-5, -5), Step::Open);
    // the box lies inside the smallest frame the game has, and scales up for big ones
    assert_eq!(layout(640, 480, BOX_W, BOX_H), (1, 100, 115));
    assert_eq!(layout(1600, 1200, BOX_W, BOX_H), (2, 360, 350));
    assert_eq!(layout(3840, 2160, BOX_W, BOX_H).0, 3);
}

#[test]
fn the_box_is_composed_over_a_dimmed_frame() {
    let shot = vec![0xFFFFFF; 640 * 480];
    let mut panel = Frame::new(BOX_W, BOX_H);
    panel.fill(0, 0, BOX_W, BOX_H, 0x112233);
    let px = compose(&shot, 640, 480, &panel);
    assert_eq!(px[0], 0x7F7F7F, "outside the box the frame is dimmed");
    assert_eq!(px[(240 * 640 + 320) as usize], 0x112233, "the box is in the middle");
    assert_eq!(shot[0], 0xFFFFFF, "the frame itself is not changed");
}

/// The text box and the notice drawn with the install's font (skipped without an install).
#[test]
fn the_box_and_the_notice_draw_with_the_games_font() {
    let Ok(g) = GameDir::locate(&[]) else { return };
    let Ok(art) = Art::load(&g) else { return };
    let mut b = FeedbackBox::new(true);
    for c in "The organiser shows the wrong week".chars() {
        b.ch(c as u32);
    }
    let f = b.draw(&art, 0, 1);
    assert_eq!((f.w, f.h), (BOX_W, BOX_H));
    let lit = f.px.iter().filter(|p| **p == C_TEXT).count();
    assert!(lit > 150, "the note's text is drawn ({lit} text pixels)");
    assert!(f.px.iter().any(|p| *p == C_TITLE), "the title is drawn");
    let empty = FeedbackBox::new(false).draw(&art, 0, 1);
    assert!(empty.px.iter().filter(|p| **p == C_TEXT).count() < lit, "an empty note draws less than a typed one");
    let n = draw_notice(&art, "Feedback saved", "2030-01-02_03-04-05", 1);
    assert!(n.px.iter().any(|p| *p == C_TITLE) && n.px.iter().any(|p| *p == C_HINT));
    // the art's font state is as it was
    assert_eq!(art.ink.get(), None);
}

/// A report and the state of the game: Scene1 ticked 600 times, saved, a report taken (note, screenshot, `game.sav`),
/// saved again. The saves before and after are the same bytes, the report's `game.sav` is that save, the clock and
/// the C-runtime generator are as they were, and a second session that never had a report, ticked on together with
/// this one, stays byte-equal to it (skipped without the install's scenario).
#[test]
fn a_report_leaves_the_game_as_it_was() {
    let Ok(g) = GameDir::locate(&[]) else { return };
    let Some(mut s) = crate::testdata::session(&g, "Scene1.dat") else {
        eprintln!("skip: the feedback state check needs the first scenario");
        return;
    };
    let mut control = crate::testdata::session(&g, "Scene1.dat").expect("control session");
    let art = Art::load(&g).expect("scenario artwork");
    s.finish_file_launch(None);
    control.finish_file_launch(None);
    let play = |s: &mut Session, n: u32| {
        for _ in 0..n {
            if s.tick() {
                s.close_week_box();
                s.hit_the_streets();
            }
        }
    };
    play(&mut s, 600);
    play(&mut control, 600);
    let ui = crate::shell_tests::ui(&g, &art, &s, 1);
    let (clock, crt, week) = (s.tick.clock, s.world.crt, s.world.week());

    let before = crate::save_out::file_bytes_copy(&s).expect("save before");
    let inbox = tmp("state");
    let frame = Frame::new(800, 600);
    let dir = headless(&g, &inbox, Some((&s, &ui)), &frame, (400, 300), "", "the street looks wrong\\nsecond line").expect("report");
    let after = crate::save_out::file_bytes_copy(&s).expect("save after");

    assert!(before == after, "the saves before and after the report differ");
    assert_eq!(std::fs::read(dir.join("game.sav")).unwrap(), before, "game.sav is the save of that moment");
    assert_eq!(std::fs::read_to_string(dir.join("note.txt")).unwrap(), "the street looks wrong\nsecond line");
    assert!(std::fs::read(dir.join("screenshot.png")).unwrap().starts_with(b"\x89PNG"));
    let context = std::fs::read_to_string(dir.join("context.json")).unwrap();
    assert!(context.contains("\"screen\": \"street\"") && context.contains("\"x\": 400") && context.contains("\"loaded_from\": \"Scene1.dat\""), "{context}");
    // the saved file is a save the game reads back
    assert!(Session::load(&g, &dir.join("game.sav").to_string_lossy()).is_ok(), "the report's save loads");

    assert_eq!(s.tick.clock, clock, "the clock did not move");
    assert_eq!(s.world.crt, crt, "no random number was drawn");
    assert_eq!(s.world.week(), week);
    // the live game saves and plays on exactly as one that never had a report
    let live = crate::save_out::file_bytes(&mut s).expect("live save");
    let ctl = crate::save_out::file_bytes(&mut control).expect("control save");
    assert!(live == ctl, "the live save differs from a game that never had a report");
    play(&mut s, 300);
    play(&mut control, 300);
    let (a, b) = (crate::save_out::file_bytes(&mut s).unwrap(), crate::save_out::file_bytes(&mut control).unwrap());
    assert!(a == b, "the games drifted apart after the report");
    let _ = std::fs::remove_dir_all(&inbox);
}
