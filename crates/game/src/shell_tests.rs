// SPDX-License-Identifier: GPL-3.0-or-later
//! Focused headless shell checks. Run alone because UI scale and edition are process-global:
//! `cargo test -p game --release --features mods shell_tests -- --ignored --test-threads=1`
use super::*;

#[test]
fn shared_games_ignore_both_debug_switches() {
    let args = ["--debug-info".to_string(), "--people".to_string()];
    assert_eq!(debug_flags(&[], false), (false, false));
    assert_eq!(debug_flags(&args[..1], false), (true, false));
    assert_eq!(debug_flags(&args[1..], false), (false, true));
    assert_eq!(debug_flags(&args, true), (false, false));
}

/// Key D's dots pin the men inside every gang's headquarters: a normal game must not have them.
#[test]
fn people_dots_need_a_start_option() {
    let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a game install"); return };
    let art = Art::load(&g).unwrap();
    let s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
    let mut ui = ui(&g, &art, &s, 1);
    people_key(&mut ui);
    assert!(!ui.people);
    ui.people_aid = true;
    people_key(&mut ui);
    assert!(ui.people);
    people_key(&mut ui);
    assert!(!ui.people);
}

pub(super) fn ui(g: &GameDir, art: &Art, s: &Session, k: i32) -> Ui {
    let (w, h) = (800, 600);
    let (x, y, cw, ch) = toolbar::Layout::new(art, toolbar::Kind::Street, w, h).client();
    let mut street = street_ui::Street::new(g, s, cw * k, ch * k).unwrap();
    street.at = (x * k, y * k);
    Ui {
        view: View {
            x,
            y,
            w: cw,
            h: ch,
            sx: 0,
            sy: 0,
        },
        debug_info: false,
        rival: None,
        rival_ask: None,
        history: Default::default(),
        sel: None,
        people: false,
        people_aid: false,
        overlay: plan::Overlays::NONE,
        paused: false,
        plan_pick: None,
        roof: None,
        message: String::new(),
        notice: (String::new(), 0),
        pause_seen: (false, 0),
        organiser: None,
        left_held: false,
        ctrl: false,
        street_hold: None,
        picking: None,
        buildings: Vec::new(),
        clock: clock::ClockPanel::new(g, w, h),
        #[cfg(feature = "mods")]
        hud_clock_saved: None,
        #[cfg(feature = "mods")]
        hud_follow: None,
        #[cfg(feature = "mods")]
        hud_portrait: None,
        quit: None,
        merger: None,
        book: black_book::State::default(),
        notes: Default::default(),
        week_proc: None,
        layer_switch: None,
        leave: None,
        tb_pressed: None,
        tips: None,
        blink: false,
        ms: 0,
        legend: None,
        legend_pick: None,
        lt_list: None,
        lt_list_front: true,
        street: Some(street),
        in_street: true,
        log: msglog::LogUi::default(),
        area_drag: None,
        plan_drag: None,
        plan_label: None,
        box_pressed: false,
        orders: street_orders::Orders::new(art),
        persons: Default::default(),
        tagged: None,
        autosave: false,
        headless: true,
        cursor: cursor::ARROW,
        help: false,
        help_win: None,
        win_drag: None,
        week_at: None,
    }
}

pub(super) fn fixture() -> Option<(GameDir, Art, Session)> {
    let g = formats::test_game_dir()?;
    let name = std::env::var("UI_SCREEN_SAVE").unwrap_or_else(|_| "citybefore.01".into());
    let s = crate::testdata::session(&g, &name)?;
    let art = Art::load(&g).unwrap();
    Some((g, art, s))
}

#[test]
#[ignore = "isolated headless shell check; changes process-global UI scale"]
fn wheel_gate_hits_the_scaled_clock_and_column_not_the_map_beneath() {
    let Some((g, art, s)) = fixture() else { return };
    struct Reset(i32);
    impl Drop for Reset {
        fn drop(&mut self) {
            uiscale::set_scale(self.0);
        }
    }
    let _reset = Reset(uiscale::runtime_scale());
    for k in [1, 2] {
        uiscale::set_scale(k);
        let mut ui = ui(&g, &art, &s, k);
        assert!(
            wheel_on_street(&s, &ui, &art, 800 * k, 600 * k, 300 * k, 200 * k),
            "empty map at {k}x"
        );
        let clock = (ui.clock.x..ui.clock.x + ui.clock.w)
            .flat_map(|x| (ui.clock.y..ui.clock.y + ui.clock.h).map(move |y| (x, y)))
            .find(|&(x, y)| ui.clock.hit(&s, x, y) != 0)
            .expect("drawn clock hit pixel");
        assert!(
            !wheel_on_street(&s, &ui, &art, 800 * k, 600 * k, clock.0 * k, clock.1 * k),
            "clock blocks zoom at {k}x"
        );
        ui.orders.col.open_at(250, 200, (4, 45, 796, 596));
        assert!(
            !wheel_on_street(&s, &ui, &art, 800 * k, 600 * k, 260 * k, 209 * k),
            "column blocks zoom at {k}x"
        );
        ui.orders.col.close();
        let box_ = quitbox::QuitBox::open(&art, 800, 600);
        // A modal quit window blocks the wheel even away from its drawing.
        ui.quit = Some(box_);
        assert!(!wheel_on_street(
            &s,
            &ui,
            &art,
            800 * k,
            600 * k,
            300 * k,
            200 * k
        ));
    }
}


/// Help mode on the street view: the six order buttons of the column give their own help numbers (Kill .. Cancel =
/// 50..55), the strip's buttons and the map theirs (`help_at`, `help_win::street_help`).
#[test]
#[ignore = "isolated headless shell check; reads the process-global UI scale"]
fn help_on_the_street_orders_column_gives_each_button_its_entry() {
    let Some((g, art, s)) = fixture() else { return };
    let _reset = uiscale::runtime_scale();
    uiscale::set_scale(1);
    let mut ui = ui(&g, &art, &s, 1);
    ui.orders.col.open_at(250, 200, (4, 45, 796, 596));
    let c = ui.orders.col.clone();
    for i in 0..6 {
        let (x, y) = (c.x + 15, c.y + 15 + 22 * i);
        assert_eq!(help_at(&s, &ui, &art, x, y), 0x32 + i, "order button {i}");
    }
    // the map away from the column
    assert_eq!(help_at(&s, &ui, &art, 600, 450), 0x1F6);
    uiscale::set_scale(_reset);
}
