// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the front end (mainmenu.rs): pages drawn headless into a 640x480 frame and driven by clicks at the
//! original's positions. They skip without an install. None of them presses Clear / Yes (that writes the Hall of
//! Fame table).

use super::*;

fn setup() -> Option<(GameDir, Art)> {
    let g = GameDir::locate(&[]).ok()?;
    let art = Art::load(&g).ok()?;
    g.path("Graphics/Menu/Main Menu.bmp").is_file().then_some((g, art))
}

/// The set-up summary's resolution line from the exe's own template (0x7B5CDA) with `label` filled in.
fn res_line(label: &str) -> String {
    formats::tables::ui_text::fill(0x7B5CDA, label)
}

fn click(m: &mut Menu, x: i32, y: i32) -> Option<Launch> {
    m.press(x, y).or_else(|| m.release(x, y))
}

#[test]
fn starting_pressure_uses_signed_receipts_and_payroll() {
    assert_eq!(opening_summary(1234, 80, -30, 10, 90), "Starting cash $1,234\tIncome $30 short of payroll");
    assert!(opening_summary(0, 80, -30, 10, 60).contains("exactly"));
    assert!(opening_summary(0, 80, -30, 10, 40).contains("Income after payroll $20"));
}

#[test]
fn independent_advanced_preserves_inactive_preferences() {
    let mut menu = independent_menu();
    menu.advanced = [false, false, false, false, true];
    menu.open(Page::Advanced);
    assert_eq!(menu.buttons.iter().filter(|b| matches!(b.act, Act::Check(_))).count(), 1);
    assert!(menu.buttons.iter().any(|b| matches!(b.act, Act::Check(0))));
    click(&mut menu, 210, 300);
    assert!(menu.advanced[4]);
    menu.act(Act::AdvRestore);
    assert_eq!(menu.advanced, [true, false, false, false, true]);
}

fn independent_menu() -> Menu {
    let root = std::env::temp_dir().join("absent-menu-pack");
    let g = GameDir::new(&root).with_pack(&root, true).with_independent(vec![]);
    Menu::new(&g)
}

#[test]
fn independent_rules_explain_effects_and_fixed_skills() {
    let mut menu = independent_menu();
    menu.open(Page::GameRules);
    assert!(menu.labels.iter().any(|l| l.text == "Rival raids"));
    assert!(menu.labels.iter().any(|l| l.text.contains("Independent mode")));
    assert!(menu.labels.iter().all(|l| !l.text.contains("test game")));
    menu.act(Act::RivalRaids(true));
    assert!(menu.setup.rules.ga16);
}

#[test]
fn independent_seed_edit_and_size_reach_the_launch() {
    let Some((g, _)) = setup() else { return };
    let mut menu = Menu::new(&g);
    menu.open(Page::NewGame);
    assert!(menu.edits.is_empty());
    menu.g = g.with_pack(std::env::temp_dir().join("absent-city-pack"), false).with_independent(vec![]);
    menu.open(Page::NewGame);
    assert!(matches!(press_act(&mut menu, Act::Start), Some(Launch::NewCity { seed: None, huge: false, .. })));
    menu.open(Page::NewGame);
    let edit = &menu.edits[0];
    let (x, y) = (edit.x + 1, edit.y + 1);
    click(&mut menu, x, y);
    for c in "4294x967296".chars() { menu.char(c as u32); }
    assert_eq!(menu.city_seed, "4294967296");
    assert!(press_act(&mut menu, Act::Start).is_none());
    assert!(!menu.note.is_empty());
    click(&mut menu, x + 100, y);
    menu.key(8);
    menu.char('5' as u32);
    press_act(&mut menu, Act::Options);
    assert!(!menu.buttons.iter().any(|b| b.act == Act::CitySize));
    menu.huge = true; // A stale choice must not reach the launch.
    press_act(&mut menu, Act::OptionsOk);
    assert!(matches!(press_act(&mut menu, Act::Start), Some(Launch::NewCity { seed: Some(u32::MAX), huge: false, .. })));
}

fn draw(m: &Menu, art: &Art) -> Frame {
    let mut f = Frame::new(640, 480);
    m.render(&mut f, art);
    f
}

fn count(f: &Frame, x: i32, y: i32, w: i32, h: i32, c: u32) -> usize {
    (y..y + h).flat_map(|yy| (x..x + w).map(move |xx| (xx, yy))).filter(|&(xx, yy)| f.px[(yy * f.w + xx) as usize] == c).count()
}

#[test]
fn independent_opponent_text_centres_before_press() {
    let origin = |down, centred| button_text_origin(64, 16, 58, 12, down, centred);
    assert_eq!(origin(false, true), (3, 2));
    assert_eq!(origin(true, true), (4, 3));
    assert_eq!(origin(false, false), (2, 1));
    assert_eq!(origin(true, false), (3, 2));
}

#[test]
fn date_format() {
    let stamp = |independent, field, hour, minute| {
        format_stamp(platform::LocalTime { year: 2020, month: 2, day: 29, hour, minute }, independent, field)
    };
    for field in [DateField::LoadList, DateField::Slot] {
        assert_eq!(stamp(true, field, 0, 3), ("2020-02-29".into(), "00:03".into()));
    }
    assert_eq!(stamp(true, DateField::SmallSlot, 9, 7), ("20-02-29".into(), "09:07".into()));
    assert_eq!(stamp(false, DateField::Slot, 13, 45), ("29/02/20".into(), "13:45".into()));
    assert_eq!(stamp(false, DateField::LoadList, 23, 59), ("29/02/2020".into(), "23:59".into()));
}

/// The main menu: background art, the eight buttons of 0x635480 at (224, 87 + 40 i) 192x24 with their faces.
#[test]
fn main_menu_renders() {
    let Some((g, art)) = setup() else { return };
    let m = Menu::new(&g);
    assert_eq!(m.buttons.len(), 8);
    assert_eq!((m.buttons[7].x, m.buttons[7].y, m.buttons[7].w, m.buttons[7].h), (0xE0, 0x16F, 0xC0, 0x18));
    let f = draw(&m, &art);
    // the outline pixel of the first button (the page palette's nearest of 0x0A0A0A) and a non-black background
    assert_eq!(f.px[(0x57 * 640 + 0xE0) as usize], m.rgb[nearest_index(&m.rgb, 0x0A0A0A)]);
    assert!(f.px.iter().filter(|&&p| p != 0).count() > 100_000);
}

#[test]
fn revisiting_a_background_reuses_pixels_and_restores_its_palette() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    let first = draw(&m, &art);
    let path = m.bg_path.clone();
    m.background("New Game Menu.bmp");
    assert_eq!(m.backgrounds.len(), 2);
    // No backing files for a second read. Keep the button state unchanged.
    m.g = GameDir::new(std::env::temp_dir().join("no-menu-install"));
    m.background_path(&path);
    assert!(draw(&m, &art).px == first.px);
}

/// Run 50 f4: the bevel of `FE_draw_button` 0x642E40. A 192x24 button with its 189x21 face: normal = the dark frame,
/// the dark right / bottom two pixels wide, the face at (+1, +1); pressed = the frame, a shade frame inside, the face at
/// (+2, +2), and (focus) a dark frame 5 pixels in.
#[test]
fn button_bevel() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.enable(Act::Continue, true);
    let (shade, dark) = (m.rgb[nearest_index(&m.rgb, 0xDCDCDC)], m.rgb[nearest_index(&m.rgb, 0x0A0A0A)]);
    let at = |f: &Frame, x: i32, y: i32| f.px[(y * 640 + x) as usize];
    let (l, t) = (0xE0, 0x7F); // the resume button
    let f = draw(&m, &art);
    let (rgb, px0) = (m.rgb, m.sprites[0].pixels.clone());
    let s0 = |x: i32, y: i32| rgb[usize::from(px0[(y * 189 + x) as usize])];
    for x in [0, 1, 100, 191] {
        assert_eq!(at(&f, l + x, t), dark);
        assert_eq!(at(&f, l + x, t + 23), dark);
    }
    assert_eq!((at(&f, l + 190, t + 5), at(&f, l + 50, t + 22)), (dark, dark));
    assert_eq!((at(&f, l + 1, t + 1), at(&f, l + 189, t + 21)), (s0(0, 0), s0(188, 20)));
    m.press(l + 50, t + 10);
    let f = draw(&m, &art);
    assert_eq!((at(&f, l + 1, t + 5), at(&f, l + 50, t + 1), at(&f, l + 190, t + 5), at(&f, l + 50, t + 22)), (shade, shade, s0(188, 3), s0(48, 20)));
    assert_eq!((at(&f, l + 2, t + 2), at(&f, l + 5, t + 5), at(&f, l + 186, t + 18)), (s0(0, 0), dark, dark));
}

/// The print kit's cut corners must not cost the outer rows of the 0x642E40 bevel.
#[test]
fn printed_buttons_fill_the_hit_box_in_all_states() {
    let Some((g, mut art)) = setup() else { return };
    art.print_ui = true;
    let mut m = Menu::new(&g);
    let (x, y, w, h) = (224, 127, 192, 24);
    let dark = m.rgb[nearest_index(&m.rgb, 0x0A0A0A)];
    for (enabled, pressed) in [(false, false), (true, false), (true, true)] {
        m.enable(Act::Continue, enabled);
        if pressed {
            m.press(x + w / 2, y + h / 2);
        }
        let f = draw(&m, &art);
        for row in [y, y + h - 1] {
            assert_eq!(count(&f, x + 2, row, w - 4, 1, dark), (w - 4) as usize);
        }
        for col in [x, x + w - 1] {
            assert_eq!(count(&f, col, y + 2, 1, h - 4, dark), (h - 4) as usize);
        }
    }
}

#[test]
fn disabled_button_bevel() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.enable(Act::Continue, false);

    let f = draw(&m, &art);
    let (l, t) = (0xE0, 0x7F);
    let at = |x: i32, y: i32| f.px[((t + y) * f.w + l + x) as usize];
    let shade = m.rgb[nearest_index(&m.rgb, 0xDCDCDC)];
    let dark = m.rgb[nearest_index(&m.rgb, 0x0A0A0A)];
    assert_eq!((at(50, 0), at(0, 5), at(191, 5), at(50, 23)), (dark, dark, dark, dark));
    assert_eq!((at(50, 1), at(1, 5)), (shade, shade));

    let face = &m.sprites[15];
    assert_eq!(at(2, 2), m.rgb[usize::from(face.pixels[0])]);
    assert_eq!(at(190, 22), m.rgb[usize::from(*face.pixels.last().unwrap())]);

    assert_eq!(m.press(l + 50, t + 10), None);
    assert_eq!(m.pressed, None);
    assert_eq!(m.btn_focus, None);
    assert!(!m.clicked);
    assert_eq!(m.release(l + 50, t + 10), None);
}

#[test]
fn gu49_continue_uses_the_latest_local_autosave() {
    let own = std::path::Path::new("own");
    let entry = |dir: &str, slot, ms| SaveEntry {
        slot, name: String::new(), file: PathBuf::from(dir).join(format!("a.0{slot}")), time: Some(Duration::from_millis(ms)),
    };
    let pick = |saves: &[SaveEntry], latest| continue_entry(saves, own, latest, |_| true).map(|e| e.slot);
    let mut saves = vec![entry("own", 1, 990)];
    assert_eq!(pick(&saves, true), None);
    saves.push(entry("own", 11, 800));
    assert_eq!(pick(&saves, true), Some(11));
    assert_eq!(pick(&saves, false), None);
    saves.push(entry("own", 12, 700));
    assert_eq!(pick(&saves, true), Some(11));
    assert_eq!(pick(&saves, false), Some(12));
    for ms in [800, 900] {
        saves[2] = entry("own", 12, ms);
        assert_eq!(pick(&saves, true), Some(12));
    }
    saves[2] = entry("install", 12, 900);
    assert_eq!(pick(&saves, true), Some(11));
    assert_eq!(pick(&saves[2..], true), Some(12));
    // Missing or pre-epoch times stay tied with zero for Continue, but have no display date.
    saves[1] = entry("own", 11, 0);
    saves[2] = entry("own", 12, 0);
    saves[2].name = "Example".into();
    saves[2].time = None;
    assert_eq!(pick(&saves, true), Some(12));
    assert_eq!(save_line(&saves[2], false), "Example");
    assert!(save_line(&saves[1], true).starts_with('['));
    saves[2].time = Some(Duration::MAX);
    assert_eq!(save_line(&saves[2], true), "Example");
}

/// Load Game: the list holds the saves of `Saved Games`, a click selects, Load returns the file.
#[test]
fn load_list_selects_the_file_even_when_the_label_is_clipped() {
    let mut m = independent_menu();
    m.saves = (1..=2).map(|slot| SaveEntry {
        slot, name: "W".repeat(120), file: PathBuf::from(format!("example.0{slot}")),
        time: Some(Duration::from_secs(1_700_000_000)),
    }).collect();
    m.open(Page::Load);
    click(&mut m, LIST.0 + 5, LIST.1 + 4);
    assert_eq!(m.sel, Some(0));
    m.key(0x28);
    assert_eq!(m.key(0x0D), Some(Launch::Save(m.saves[1].file.clone())));
}

#[test]
fn continue_skips_the_other_mode_and_a_damaged_week() {
    use formats::save::{mode::SaveMode, write::write_packed_fan};
    let dir = std::env::temp_dir().join(format!("continue-mode-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let chunks = [formats::chunks::Chunk { id: 25, flags: 0, data: (0..=255).collect() }];
    let weekly = |name: &str, mode: Option<bool>| {
        let records = mode.map(|independent| {
            let mut bytes = Vec::new();
            SaveMode::new(independent, &0u8, &0u8).append(&mut bytes);
            bytes
        });
        let path = dir.join(name);
        std::fs::write(&path, write_packed_fan(&chunks, records.as_deref()).unwrap()).unwrap();
        path
    };
    let mut m = independent_menu();
    m.latest_autosave = true;
    let older = weekly("first.011", None);
    let newer = weekly("second.012", Some(false));
    m.saves = scan_saves_in(std::slice::from_ref(&dir));
    m.saves[0].time = Some(Duration::from_secs(1));
    m.saves[1].time = Some(Duration::from_secs(2));
    let pick = |m: &mut Menu| m.act(Act::Continue);
    assert_eq!(pick(&mut m), Some(Launch::Save(older.clone())));
    m.latest_autosave = false;
    assert_eq!(pick(&mut m), None, "the original only considers slot 12");
    m.latest_autosave = true;
    std::fs::write(&newer, b"unfinished").unwrap();
    assert_eq!(pick(&mut m), Some(Launch::Save(older.clone())));
    weekly("first.011", Some(false));
    assert_eq!(pick(&mut m), None);
    weekly("second.012", Some(true));
    assert_eq!(pick(&mut m), Some(Launch::Save(newer.clone())));
    for file in [older, newer] { std::fs::remove_file(file).unwrap(); }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn load_list_explains_a_foreign_slot_and_keeps_legacy_slots_available() {
    use formats::save::mode::{SaveMode, NEED_NORMAL};
    let dir = std::env::temp_dir().join(format!("save-mode-list-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut marker = Vec::new();
    SaveMode::new(false, &0u8, &0u8).append(&mut marker);
    let chunks = [formats::chunks::Chunk { id: 1, flags: 0, data: (0..=255).collect() }];
    for (file, fan) in [("foreign.01", Some(marker.as_slice())), ("older.02", None)] {
        std::fs::write(dir.join(file), formats::save::write::write_packed_fan(&chunks, fan).unwrap()).unwrap();
    }
    let mut m = independent_menu();
    m.saves = scan_saves_in(std::slice::from_ref(&dir));
    assert_eq!(m.saves.len(), 2);
    m.open(Page::Load);
    m.select(0);
    assert_eq!(m.save_desc, Some(Err(NEED_NORMAL)));
    assert_eq!(m.key(0x0D), None);
    assert_eq!(m.act(Act::LoadSave), None);
    m.select(1);
    assert_eq!(m.key(0x0D), Some(Launch::Save(dir.join("older.02"))));
    for entry in m.saves {
        std::fs::remove_file(entry.file).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn load_page_picks_a_save() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    if m.saves.is_empty() {
        return;
    }
    assert_eq!(click(&mut m, 0xE0 + 10, 0xA7 + 10), None);
    assert_eq!(m.page, Page::Load);
    assert_eq!(m.list.len(), m.saves.len());
    draw(&m, &art);
    m.press(0x50, 0x26 + 4);
    assert_eq!(m.sel, Some(0));
    assert_eq!(click(&mut m, 0x40 + 10, 0x1B8 + 10), Some(Launch::Save(m.saves[0].file.clone())));
}

/// New Game -> Game Options: Short Game -> Territory, its scrollbar (right arrow, track page), OK; Aggressive,
/// money right arrow, OK -> Start Game launches the new city with that set-up. Scenarios opens the scenario list
/// straight away (handler of `+0x1AAC`).
#[test]
fn new_game_options_and_short_game() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    assert_eq!(m.page, Page::NewGame);
    click(&mut m, 0x100 + 10, 0x150 + 10);
    assert_eq!(m.page, Page::Options);
    // Normal is the chosen game type: disabled
    assert!(!m.buttons.iter().find(|b| b.act == Act::TypeNormal).unwrap().enabled);
    click(&mut m, 0x1C0 + 10, 0x2E + 10);
    assert_eq!(m.page, Page::ShortGame);
    // objective 0: every scrollbar disabled, no goal text
    assert!(m.scrolls.iter().all(|s| !s.enabled));
    click(&mut m, 0x100 + 10, 0x114 + 10);
    assert_eq!(m.setup.objective, 1);
    assert!(m.scrolls.iter().find(|s| s.bar == Bar::Territory).unwrap().enabled);
    assert!(m.labels.iter().any(|l| !l.text.is_empty()));
    // the right arrow of the territory bar (0x9C + 0x100 - 8, 0x134 + 8): 100 -> 101; a track click right of the thumb: +1 (0x641EE0)
    click(&mut m, 0x9C + 0x100 - 8, 0x134 + 8);
    assert_eq!(m.setup.territory, 101);
    click(&mut m, 0x9C + 0xC0, 0x134 + 8);
    assert_eq!(m.setup.territory, 102);
    // a thumb drag to the right end
    let tx = m.thumb_x(&m.scrolls[2]);
    m.script(&format!("{},{}>{},{}", tx + 4, 0x134 + 8, 0x9C + 0x100, 0x134 + 8));
    assert_eq!(m.setup.territory, 500);
    draw(&m, &art);
    click(&mut m, 0x40 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::Options);
    assert!(m.labels.iter().any(|l| l.text.starts_with("You are about to play a short game. The winner will be the first Gang Leader to control 500 blocks.")));
    // Aggressive, money +1 (60 -> 61 x 100), 800x600
    click(&mut m, 0xA8 + 10, 0x144 + 8);
    click(&mut m, 0x186 + 0x80 - 8, 0xF0 + 8);
    click(&mut m, 0x86 + 10, 0xF0 + 8);
    assert_eq!((m.setup.opponents, m.setup.money, m.setup.res), (2, 6100, 800));
    let f = draw(&m, &art);
    // the money value edit (read-only, disabled) shows the number in `COLOR_GRAYTEXT` on its white fill
    assert!(count(&f, 0x20D, 0xF0, 0x40, 0x10, SYS_GRAYTEXT) > 10);
    assert!(count(&f, 0x20D, 0xF0, 0x40, 0x10, 0xFFFFFF) > 0x40 * 0x10 / 2);
    click(&mut m, 0x40 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::NewGame);
    match click(&mut m, 0x40 + 10, 0x1B8 + 10) {
        Some(Launch::NewCity { setup, .. }) => {
            assert_eq!((setup.objective, setup.territory, setup.opponents), (1, 500, 2));
            assert_eq!(setup.to_g25a8()[5], 2 << 8 | 1);
        }
        l => panic!("{l:?}"),
    }
    // Cancel on Game Options drops the changes; Restore Defaults sets Random
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x150 + 10);
    click(&mut m, 0x100 + 10, 0x164 + 10);
    assert_eq!(m.setup.opponents, 3);
    click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
    assert_eq!((m.page, m.setup.opponents), (Page::NewGame, 1));
    // Scenarios: the list, Load Scenario
    click(&mut m, 0x100 + 10, 0x150 + 10);
    click(&mut m, 0x100 + 10, 0x2E + 10);
    assert_eq!(m.page, Page::Scenarios);
    if m.scenarios.is_empty() {
        return;
    }
    m.press(0x50, 0x26 + 4);
    assert_eq!(click(&mut m, 0x40 + 10, 0x1B8 + 10), Some(Launch::Scenario { title: m.scenarios[0].0.clone(), rules: Default::default(), leader: m.leader.clone() }));
}

#[test]
fn leader_fields_accept_visible_symbols_and_fit_saved_names() {
    let Some((g, mut art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.open(Page::ChangeDetails);
    art.font[b'!' as usize].pixels.fill(0);
    m.enable_name_chars(&art);
    for i in 0..3 {
        m.focus = Some(i);
        m.focused_edit().unwrap().clear();
        m.caret = 0;
        m.anchor = 0;
        for ch in "A 7-!\n\u{2603}iiiiiiiiii".chars() { m.char(ch as u32); }
        assert_eq!(m.focused_edit().unwrap(), "A 7-iiiiiiiii");
    }
    let s = crate::session::Session::new_city(&g, &m.setup, &m.leader, 41).unwrap();
    let bytes = crate::save_out::file_bytes_copy(&s).unwrap();
    let (save, _) = formats::save::parse_fan(&bytes).unwrap();
    let loaded = sim::world::World::from_save(save, formats::tables::Tables::load(&g).unwrap());
    let d = sim::week::gang_data(&loaded, 0);
    for name in [d.first_name, d.nick_name, d.second_name] {
        assert_eq!(&name, b"A 7-iiiiiiiii\0");
    }
}

/// Change Details: the name edits take typed letters (13 at most, letters only), the arrows step the face, a colour
/// button picks the colour; OK keeps them, Cancel restores the record.
#[test]
fn change_details() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x90 + 10);
    assert_eq!(m.page, Page::ChangeDetails);
    // the first-name edit (the caret at the end: pressed right of the text): Backspace x 5, "Earl 1x" (space and
    // digit filtered)
    click(&mut m, 0x110 + 0x5C, 0xE4 + 4);
    for _ in 0..5 {
        m.key(0x08);
    }
    m.script("\"Earl 1x");
    assert_eq!(m.leader.first, "Earlx");
    m.script("\"abcdefghijklmnop");
    assert_eq!(m.leader.first.len(), 13);
    // face right arrow, colour 2, sex
    click(&mut m, 0x150 + 8, 0x84 + 8);
    assert_eq!(m.leader.face_bits & 0x3F, 1);
    click(&mut m, 0x140 + 8, 0x16D + 8);
    assert_eq!(m.leader.colour, 2);
    let f = draw(&m, &art);
    // the chosen colour button is grey, the others keep their colour; the flags and the portrait are drawn
    // (colour faces 27x27 inside the bevel, the page palette's nearest colours)
    let pal = |c: u32| m.rgb[nearest_index(&m.rgb, c)];
    assert_eq!(count(&f, 0x142, 0x16F, 27, 27, pal(0xC8C8C8)), 27 * 27);
    assert_eq!(count(&f, 0x102, 0x16F, 27, 27, pal(0xFF0000)), 27 * 27);
    click(&mut m, 0x40 + 10, 0x1A0 + 10);
    assert_eq!(m.page, Page::NewGame);
    assert!(m.labels.iter().any(|l| l.text == format!("Earlxabcdefgh \"{}\" {}", formats::tables::exe::ExeTexts::install().leader_nick, formats::tables::exe::ExeTexts::install().leader_second)));
    // Cancel restores
    click(&mut m, 0x100 + 10, 0x90 + 10);
    click(&mut m, 0x110 + 4, 0x138 + 4);
    m.script("\"Z");
    click(&mut m, 0x1C0 + 10, 0x1A0 + 10);
    assert_eq!(m.leader.last, formats::tables::exe::ExeTexts::install().leader_second);
    if let Some(Launch::NewCity { leader, .. }) = click(&mut m, 0x40 + 10, 0x1B8 + 10) {
        assert_eq!(leader.details().first_name, "Earlxabcdefgh");
    } else {
        panic!("no launch");
    }
}

/// Run 49 f: the sex button gives the first female face `+0xAA0` = the menu heads' male face count (0x21, not
/// 0x19, which is a male head); the left arrow from there wraps to 0x31 (0x63CD48). Writes `fe_female_face.png`.
#[test]
fn change_details_female_faces() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x90 + 10);
    assert_eq!(m.page, Page::ChangeDetails);
    click(&mut m, 0x110 + 10, 100 + 10);
    assert!(m.leader.female);
    assert_eq!(m.leader.face_bits & 0x3F, 0x21);
    let f = draw(&m, &art);
    let dir = std::env::var_os("GX_SHOT_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    std::fs::write(dir.join("fe_female_face.png"), platform::png::encode(&f.px, 640, 480)).unwrap();
    m.leader.step_face(-1);
    assert_eq!(m.leader.female_face, 0x31);
    m.leader.step_face(1);
    m.leader.step_face(1);
    assert_eq!(m.leader.female_face, 0x21);
}

/// Hall of Fame (page 2) and Top Gangsters (3) with the table, Clear asks the confirmation question (No goes back); the
/// player's rank after a game is red; Exit goes to the Main Menu.
#[test]
fn hall_of_fame_pages() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x11F + 10);
    assert_eq!(m.page, Page::HallOfFame);
    assert_eq!(m.faces.len(), 3);
    let first = m.hof.entries[0].first();
    assert!(m.labels.iter().any(|l| l.text == first));
    assert!(m.labels.iter().any(|l| l.text.starts_with("Score:\t\t\t")));
    let f = draw(&m, &art);
    // a portrait at (0x120, 0x28) when the menu heads load
    if crate::portrait::build_face(0, 0x1E, 0).is_some() {
        assert!(count(&f, 0x120, 0x28, 64, 64, 0) < 4096);
    }
    click(&mut m, 0x30 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::TopGangsters);
    assert_eq!(m.faces.len(), 8);
    draw(&m, &art);
    if m.buttons.iter().any(|b| b.act == Act::HofClear && b.enabled) {
        click(&mut m, 0x100 + 10, 0x1B8 + 10);
        assert!(m.labels.iter().any(|l| l.text == formats::tables::ui_text::exe(0x7B4554)));
        click(&mut m, 0x148 + 10, 0x1B8 + 10);
        assert_eq!(m.page, Page::TopGangsters);
        assert!(m.buttons.iter().any(|b| b.act == Act::HofClear));
    }
    click(&mut m, 0x1D0 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::Main);
    // after a won game ranked 1: the ending screen, then the Hall of Fame with entry 1 in red
    let mut m = Menu::after_game(&g, 5, 2, Some(1));
    assert_eq!(m.page, Page::Video);
    assert!(m.labels.iter().any(|l| l.text == formats::tables::ui_text::exe(0x7C0700)));
    draw(&m, &art);
    m.key(0x0D);
    assert_eq!(m.page, Page::HallOfFame);
    assert!(m.labels.iter().any(|l| l.ink == 0xFF0000));
    let f = draw(&m, &art);
    assert!(count(&f, 0x60, 0x120, 0x80, 0x30, 0xFF0000) > 20);
    // Fan "Hold the city" endings 16 / 17 (run 82 ac): their own text on the video page (the reused video's name
    // in the stand-in line), then the page after it
    for (code, title, video) in [(16, "You Hold the City", formats::tables::ui_text::exe(0x7C070C)), (17, "A Rival Holds the City", formats::tables::ui_text::exe(0x7C0768))] {
        let mut m = Menu::after_game(&g, code, 2, None);
        assert_eq!(m.page, Page::Video);
        assert!(m.labels.iter().any(|l| l.text == title), "{code}");
        assert!(m.labels.iter().any(|l| l.text.contains("60% of the city's businesses for 4 weeks in a row")));
        assert!(m.labels.iter().any(|l| l.text.contains(&format!("{video}.smk"))));
        draw(&m, &art);
        m.press(10, 10);
        assert_eq!(m.page, Page::HallOfFame);
    }
    // Quit Game (code 1): straight to the Main Menu
    let m = Menu::after_game(&g, 1, 0, None);
    assert_eq!(m.page, Page::Main);
}

/// The centre of the button of `act` on the page shown.
fn at(m: &Menu, act: Act) -> (i32, i32) {
    let b = m.buttons.iter().find(|b| b.act == act).unwrap_or_else(|| panic!("no button {act:?} on {:?}", m.page));
    (b.x + b.w / 2, b.y + b.h / 2)
}

fn press_act(m: &mut Menu, act: Act) -> Option<Launch> {
    let (x, y) = at(m, act);
    click(m, x, y)
}

/// The Game Rules page's controls and text: on the screen, text at most two lines, nothing overlapping.
fn check_rules_layout(m: &Menu) {
    // no two controls overlap, every one is on the screen, the text lines do not run past the right edge
    for (i, a) in m.buttons.iter().enumerate() {
        assert!(a.x >= 0 && a.y >= 0 && a.x + a.w <= 640 && a.y + a.h <= 480);
        for b in &m.buttons[i + 1..] {
            assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{:?} overlaps {:?}", a.act, b.act);
        }
    }
    // the text: at most two lines each, inside the screen, over no button and no other text
    let boxes: Vec<(i32, i32, i32, i32, String)> = m
        .labels
        .iter()
        .filter(|l| l.align == Align::Left)
        .map(|l| {
            let lines = wrap(&l.text, l.w);
            assert!(lines.len() <= 2 && l.x + l.w <= 640, "too long: {}", l.text);
            let w = lines.iter().map(|t| gdi_width(false, t)).max().unwrap_or(0);
            (l.x, l.y, w, LINE_H * lines.len() as i32, l.text.clone())
        })
        .chain(m.buttons.iter().map(|b| (b.x, b.y, b.w, b.h, format!("{:?}", b.act))))
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            assert!(a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1, "{} overlaps {}", a.4, b.4);
        }
    }
    // every line of text and every rule button sits inside a backing panel (OK / Restore / Cancel are below them)
    let inside = |b: &(i32, i32, i32, i32, String)| RULES_PANELS.iter().any(|&(x, y, w, h)| b.0 >= x + 2 && b.1 >= y + 2 && b.0 + b.2 <= x + w - 2 && b.1 + b.3 <= y + h - 2);
    for b in &boxes {
        if !["RulesOk", "RulesRestore", "Cancel"].contains(&b.4.as_str()) {
            assert!(inside(b), "{} is outside the panels", b.4);
        }
    }
}

/// Each preset sets the documented rules (docs/player/game-rules.md), each set of rules maps back to its preset, and
/// any other mix is Custom.
#[test]
fn game_rules_presets_map_to_their_rules() {
    use sim::city_rules::{CityRules, Detectives as D, Expansion as E, Witnesses as W};
    let want = [
        (RulesPreset::Classic, (D::Standard, E::Normal, W::Rare)),
        (RulesPreset::Standard, (D::Standard, E::Normal, W::Standard)),
        (RulesPreset::Easier, (D::Standard, E::Slow, W::Rare)),
        (RulesPreset::Harder, (D::Many, E::Fast, W::Common)),
    ];
    for (p, (detectives, expansion, witnesses)) in want {
        let r = p.rules();
        use sim::city_rules::Collection;
        let collection = if p == RulesPreset::Easier { Collection::Sides } else { Collection::Block };
        assert_eq!(r, CityRules { detectives, expansion, witnesses, collection, evaluate_block: p == RulesPreset::Easier, ..CityRules::STANDARD }, "{p:?}");
        assert_eq!(RulesPreset::of(r), Some(p));
    }
    // Standard is what a new game got before the page existed (the default rules, no bytes in a save)
    assert_eq!(RulesPreset::Standard.rules(), CityRules::default());
    assert_eq!(new_game_rules(false), RulesPreset::Standard.rules());
    assert_eq!(new_game_rules(true), RulesPreset::Classic.rules());
    // the 1998 values are 40 detectives, Normal expansion and the bar of 64
    assert_eq!((CityRules::CLASSIC.detectives.limit(), CityRules::CLASSIC.witnesses.min()), (40, sim::tick::crime_commit::WITNESS_MIN));
    let mut custom = CityRules::STANDARD;
    custom.detectives = D::More;
    assert_eq!(RulesPreset::of(custom), None);
    assert_eq!(preset_help(None), "Custom: your own mix of the settings below.");
}

/// The Game Rules page: Game Options' button opens it with Standard chosen; a preset sets every rule; editing one
/// rule shows Custom; Cancel (button or Esc) restores the rules of the opening; OK keeps them; Restore Defaults is
/// Standard; the Advanced Options page has only the original's check boxes now.
#[test]
fn game_rules_click_ok_cancel_and_restore() {
    use sim::city_rules::{CityRules, Detectives, Expansion, Witnesses};
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.open(Page::Options);
    press_act(&mut m, Act::Advanced);
    assert_eq!(m.page, Page::Advanced);
    assert!(!m.buttons.iter().any(|b| matches!(b.act, Act::Detectives(_) | Act::Expansion(_) | Act::Witnesses(_))));
    press_act(&mut m, Act::AdvOk);
    press_act(&mut m, Act::GameRules);
    assert_eq!(m.page, Page::GameRules);
    let rules: Vec<_> = m.buttons.iter().filter(|b| matches!(b.act, Act::Preset(_) | Act::Custom | Act::Detectives(_) | Act::Expansion(_) | Act::Witnesses(_))).collect();
    assert_eq!(
        rules.iter().map(|b| b.text).collect::<Vec<_>>(),
        ["Classic", "Standard", "Easier", "Harder", "40 (1998)", "60", "80", "Rare (1998)", "Standard", "Common", "Slow", "Normal (1998)", "Fast"]
    );
    assert_eq!(rules.iter().filter(|b| !b.enabled).map(|b| b.text).collect::<Vec<_>>(), ["Standard", "40 (1998)", "Standard", "Normal (1998)"]);
    assert!(rules.iter().all(|b| gdi_width_bold(false, b.text) < b.w));
    // the layout with each help line (Standard, Rare, Common) and the Custom button shown
    for w in [Witnesses::Standard, Witnesses::Rare, Witnesses::Common] {
        m.setup.rules = CityRules { witnesses: w, detectives: Detectives::More, ..CityRules::STANDARD };
        m.open(Page::GameRules);
        check_rules_layout(&m);
    }
    m.setup.rules = CityRules::STANDARD;
    m.open(Page::GameRules);
    check_rules_layout(&m);
    assert!(m.labels.iter().any(|l| l.text == "Choose Fixes and Extras in the launcher under Advanced."));
    draw(&m, &art);
    // Only a recognised G1 table offers the two extra rows.
    assert!(!m.buttons.iter().any(|b| matches!(b.act, Act::TopHoods(_) | Act::Businessmen(_))));
    m.hood_mix_available = true;
    m.open(Page::GameRules);
    press_act(&mut m, Act::RivalRaids(true));
    press_act(&mut m, Act::SkillOrder(true));
    assert!(m.buttons.iter().any(|b| b.act == Act::RivalRaids(true) && !b.enabled) && m.buttons.iter().any(|b| b.act == Act::SkillOrder(true) && !b.enabled));
    press_act(&mut m, Act::TopHoods(sim::city_rules::Frequency::Fewer));
    press_act(&mut m, Act::Businessmen(sim::city_rules::Frequency::More));
    assert_eq!(m.setup.rules, CityRules { g1: true, ga16: true, ..CityRules::STANDARD.with_hood_mix(1, 2) });
    assert_eq!(RulesPreset::of(m.setup.rules), None);
    check_rules_layout(&m);
    assert!(!m.setup.rules.civic_donations);
    press_act(&mut m, Act::CivicDonations(true));
    assert!(m.setup.rules.civic_donations);
    check_rules_layout(&m);
    assert!(!m.setup.rules.rival_donations);
    press_act(&mut m, Act::RivalDonations(true));
    assert!(m.setup.rules.rival_donations && m.setup.rules.civic_donations);
    assert!(m.labels.iter().any(|l| l.text.contains("26 weeks") && l.text.contains("50%") && l.text.contains("$50,000")));
    check_rules_layout(&m);
    press_act(&mut m, Act::CivicDonations(false));
    assert!(m.setup.rules.rival_donations);
    check_rules_layout(&m);
    assert!(!m.setup.rules.rival_bribes);
    press_act(&mut m, Act::RivalBribes(true));
    assert!(m.setup.rules.rival_bribes && m.setup.rules.rival_donations);
    assert!(m.labels.iter().any(|l| l.text.contains("8 weeks") && l.text.contains("$25,000")));
    assert!(m.buttons.iter().any(|b| b.text == "Bribe more: On" && b.act == Act::RivalBribes(false)));
    check_rules_layout(&m);
    press_act(&mut m, Act::RivalDonations(false));
    assert!(!m.setup.rules.rival_donations && m.setup.rules.rival_bribes);
    press_act(&mut m, Act::RivalCars(true));
    assert!(m.setup.rules.rival_cars && m.setup.rules.rival_bribes);
    assert!(m.labels.iter().any(|l| l.text.contains("not at the HQ")));
    check_rules_layout(&m);
    press_act(&mut m, Act::RivalCars(false));
    assert!(!m.setup.rules.rival_cars);
    press_act(&mut m, Act::RivalBribes(false));
    assert!(!m.setup.rules.rival_bribes);
    assert!(m.buttons.iter().any(|b| b.text == "Bribe more: Off" && b.act == Act::RivalBribes(true)));
    // No squealer tips (GTIP): off in every preset, its own help line, Custom when on
    assert!(!m.setup.rules.no_tips);
    let before = m.setup.rules;
    press_act(&mut m, Act::NoTips(true));
    assert_eq!(m.setup.rules, CityRules { no_tips: true, ..before });
    assert!(m.labels.iter().any(|l| l.text.contains("No squealer tips") && l.text.contains("police")));
    check_rules_layout(&m);
    m.original_bugs = true;
    m.open(Page::GameRules);
    assert!(!m.buttons.iter().any(|b| matches!(b.act, Act::Evaluate(_))));
    assert!(m.buttons.iter().any(|b| b.act == Act::NoTips(true) && !b.enabled));
    check_rules_layout(&m);
    m.original_bugs = false;
    press_act(&mut m, Act::NoTips(false));
    assert_eq!(m.setup.rules, before);
    assert!(!m.setup.rules.civic_donations);
    press_act(&mut m, Act::Evaluate(true));
    assert!(m.setup.rules.evaluate_block);
    press_act(&mut m, Act::Evaluate(false));
    assert!(!m.setup.rules.evaluate_block);
    press_act(&mut m, Act::Collection(sim::city_rules::Collection::Surrounding));
    assert_eq!(m.setup.rules.collection, sim::city_rules::Collection::Surrounding);
    assert_eq!(RulesPreset::of(m.setup.rules), None);
    check_rules_layout(&m);
    // a preset sets all rules
    press_act(&mut m, Act::Preset(RulesPreset::Harder));
    assert_eq!(m.setup.rules, CityRules::HARDER);
    assert!(!m.buttons.iter().find(|b| b.act == Act::Preset(RulesPreset::Harder)).unwrap().enabled);
    assert!(!m.buttons.iter().any(|b| b.act == Act::Custom));
    // one rule edited: Custom shows (disabled, as a chosen preset) and every preset can be clicked
    press_act(&mut m, Act::Witnesses(Witnesses::Rare));
    assert_eq!(m.setup.rules, CityRules { witnesses: Witnesses::Rare, ..CityRules::HARDER });
    assert!(!m.buttons.iter().find(|b| b.act == Act::Custom).expect("Custom shown").enabled);
    assert!(m.buttons.iter().filter(|b| matches!(b.act, Act::Preset(_))).all(|b| b.enabled));
    assert!(m.labels.iter().any(|l| l.text == preset_help(None)));
    draw(&m, &art);
    // Cancel: the rules of the opening (Standard)
    press_act(&mut m, Act::Cancel);
    assert_eq!((m.page, m.setup.rules), (Page::Options, CityRules::STANDARD));
    // Esc is Cancel
    press_act(&mut m, Act::GameRules);
    press_act(&mut m, Act::Detectives(Detectives::Many));
    m.key(0x1B);
    assert_eq!((m.page, m.setup.rules), (Page::Options, CityRules::STANDARD));
    // OK keeps the choice; Game Options' Cancel then drops it with the rest of the set-up
    press_act(&mut m, Act::GameRules);
    press_act(&mut m, Act::Detectives(Detectives::More));
    press_act(&mut m, Act::Expansion(Expansion::Slow));
    press_act(&mut m, Act::RulesOk);
    assert_eq!((m.page, m.setup.rules), (Page::Options, CityRules { detectives: Detectives::More, expansion: Expansion::Slow, ..CityRules::STANDARD }));
    // Restore Defaults = Standard
    press_act(&mut m, Act::GameRules);
    press_act(&mut m, Act::RulesRestore);
    assert_eq!(m.setup.rules, CityRules::STANDARD);
    // the chosen rules go with Start Game
    press_act(&mut m, Act::Preset(RulesPreset::Easier));
    press_act(&mut m, Act::RulesOk);
    press_act(&mut m, Act::OptionsOk);
    match press_act(&mut m, Act::Start) {
        Some(Launch::NewCity { setup, .. }) => assert_eq!(setup.rules, CityRules::EASIER),
        other => panic!("{other:?}"),
    }
}

/// The Game Rules page's narrow preset buttons end like the wide choice buttons (owner play-test 2026-12-20: only the
/// left corners were rounded, the 128-wide face was cut off on the right): the last eight columns of an enabled
/// preset button's face rows are those of an enabled choice button.
#[test]
fn game_rules_narrow_buttons_end_like_wide_ones() {
    use sim::city_rules::CityRules;
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.setup.rules = CityRules::STANDARD;
    m.open(Page::GameRules);
    let f = draw(&m, &art);
    let find = |a: Act| m.buttons.iter().find(|b| b.act == a && b.enabled).map(|b| (b.x, b.y, b.w, b.h)).unwrap();
    let narrow = find(Act::Preset(RulesPreset::Classic));
    let wide = find(Act::Detectives(sim::city_rules::Detectives::More));
    assert!(narrow.2 < wide.2 && narrow.3 == wide.3);
    let tail = |(x, y, w, h): (i32, i32, i32, i32)| -> Vec<u32> {
        (y + 3..y + h - 3).flat_map(|yy| (x + w - 8..x + w).map(move |xx| (xx, yy))).map(|(xx, yy)| f.px[(yy * f.w + xx) as usize]).collect()
    };
    assert_eq!(tail(narrow), tail(wide));
}

/// Under the launcher's "Use original behavior" a new game starts with the Classic preset (the player can still
/// change it) and the page's note says the original bugs are on.
#[test]
fn game_rules_original_behaviour_starts_with_classic() {
    use sim::city_rules::{CityRules, Witnesses};
    let Some((g, _art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.set_original_mode(true);
    assert_eq!(m.setup.rules, CityRules::CLASSIC);
    m.open(Page::Options);
    press_act(&mut m, Act::GameRules);
    assert!(!m.buttons.iter().find(|b| b.act == Act::Preset(RulesPreset::Classic)).unwrap().enabled);
    assert!(m.labels.iter().any(|l| l.text == "Original bugs are on (Use original behavior is ticked in the launcher)."));
    assert!(!m.buttons.iter().any(|b| matches!(b.act, Act::Evaluate(_))));
    press_act(&mut m, Act::Preset(RulesPreset::Easier));
    assert!(!m.setup.rules.evaluate_block);
    press_act(&mut m, Act::Preset(RulesPreset::Classic));
    press_act(&mut m, Act::Witnesses(Witnesses::Standard));
    press_act(&mut m, Act::RulesOk);
    assert_eq!(m.setup.rules, CityRules { witnesses: Witnesses::Standard, ..CityRules::CLASSIC });
    // normal mode keeps the rules it has (the remembered ones)
    let mut n = Menu::new(&g);
    n.setup.rules = CityRules::HARDER;
    n.set_original_mode(false);
    assert_eq!(n.setup.rules, CityRules::HARDER);
}

#[test]
fn independent_endings_explain_the_result_even_without_a_film() {
    let empty = std::env::temp_dir().join("no-ending-assets");
    let g = GameDir::new(&empty).with_pack(empty.join("pack"), true).with_independent(vec![]);
    for code in 2..=15 {
        let mut m = Menu::after_game(&g, code, 2, None);
        assert_eq!(m.page, Page::Video);
        assert_eq!(m.bg_path, crate::video::loading_bitmap(640, matches!(code, 10 | 11)));
        assert_eq!(m.labels.len(), 3);
        for label in &m.labels {
            assert!(!label.text.is_empty() && !label.text.contains("outcome") && !label.text.contains("Film"));
            assert_eq!(wrap(&label.text, 540).len(), 1);
        }
        assert_ne!(m.labels[0].text, m.video.0);
        m.act(Act::VideoDone);
        assert_eq!(m.page, Page::HallOfFame);
        assert_eq!(m.ending_code, 0);
    }
}

#[test]
fn independent_credits_scroll_without_a_film_and_reopen_at_the_top() {
    let mut m = independent_menu();
    m.videos = false;
    m.act(Act::Credits);
    assert_eq!(m.page, Page::Video);
    let first = m.labels[1].text.clone();
    assert_eq!(first, "Project contributors");
    assert!(m.labels.iter().any(|l| l.text == "Fonts"));
    click(&mut m, 470, 380);
    assert_ne!(m.labels[1].text, first);
    m.key(0x23);
    assert!(!m.buttons[2].enabled);
    m.key(0x24);
    assert_eq!(m.labels[1].text, first);
    m.key(0x28);
    assert_ne!(m.labels[1].text, first);
    click(&mut m, 320, 380);
    assert_eq!(m.page, Page::Main);
    m.act(Act::Credits);
    assert_eq!(m.labels[1].text, first);
    m.key(27);
    assert_eq!(m.page, Page::Main);
}

#[test]
fn credits_and_ending_rows_match_with_the_printed_desk() {
    let Some((g, _)) = setup() else { return };
    let mut m = Menu::new(&g);
    for code in [0, 16, 17] {
        m.ending_code = code;
        let mut rows = |printed| {
            m.labels.clear();
            m.video_labels("Test", printed);
            m.labels.iter().map(|l| (l.x, l.y, l.w, wrap(&l.text, l.w).len())).collect::<Vec<_>>()
        };
        assert_eq!(rows(false), rows(true));
    }
}

/// Credits: the video stand-in, then the Main Menu; Advanced Options check boxes and Cancel.
#[test]
fn credits_and_advanced() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x147 + 10);
    assert_eq!(m.page, Page::Video);
    assert!(m.labels.iter().any(|l| l.text.contains("Credits.smk")));
    m.press(10, 10);
    assert_eq!(m.page, Page::Main);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x150 + 10);
    click(&mut m, 0x100 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::Advanced);
    click(&mut m, 0xD0 + 2, 0x47 + 0x38 * 4 + 2);
    assert!(m.advanced[4]);
    draw(&m, &art);
    click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
    assert_eq!((m.page, m.advanced[4]), (Page::Options, false));
}

/// Tutorials (0x639D00): the Main Menu's fifth button opens it; the list of `Data\Tutorial.txt`, Load Tutorial
/// disabled until a line is picked, the description static under the list, Load Tutorial = launch mode 6 with
/// "Tutorials\<file>" and the menu's leader; Cancel back to the Main Menu; Enter loads the selected line.
#[test]
fn tutorials_page() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    assert_eq!(click(&mut m, 0xE0 + 10, 0x57 + 0x28 * 4 + 10), None);
    assert_eq!(m.page, Page::Tutorials);
    assert!(m.note.is_empty());
    assert_eq!(m.list.len(), 4);
    // the first line's title from the install's own tutorial list (read at run time)
    let t0 = formats::tables::Tables::load(&g).ok().and_then(|t| t.tutorials.into_iter().next()).map(|e| e.title);
    assert_eq!(Some(m.list[0].clone()), t0);
    let names: Vec<(&str, i32, bool)> = m.buttons.iter().map(|b| (b.text, b.x, b.enabled)).collect();
    assert_eq!(names, [(formats::tables::ui_text::exe(0x7B5038), 0x40, false), ("Cancel", 0x1C0, true), (formats::tables::ui_text::exe(0x7B5050), 0x100, true)]);
    // a disabled button does not act
    assert_eq!(click(&mut m, 0x40 + 10, 0x1B8 + 10), None);
    let before = draw(&m, &art);
    m.press(0x50, 0x26 + 4);
    assert_eq!(m.sel, Some(0));
    assert!(m.buttons[0].enabled);
    // the description static (0x40, 0xE2, 0x200 x 0x80) is drawn now
    let after = draw(&m, &art);
    let changed = (0xE2..0xE2 + 0x80).flat_map(|y| (0x40..0x240).map(move |x| (y * 640 + x) as usize)).filter(|&i| before.px[i] != after.px[i]).count();
    assert!(changed > 200, "description drawn ({changed} pixels)");
    m.leader.first = "Vito".into();
    match click(&mut m, 0x40 + 10, 0x1B8 + 10) {
        Some(Launch::Tutorial { file, leader }) => {
            assert!(file.replace('\\', "/").ends_with("Tutorials/Tutorial1.dat"), "{file}");
            assert!(std::path::Path::new(&file).is_file());
            assert_eq!(leader.first, "Vito");
        }
        l => panic!("{l:?}"),
    }
    // the second line by the arrow key, Enter loads it
    m.key(0x28);
    assert_eq!(m.sel, Some(1));
    assert!(matches!(m.key(0x0D), Some(Launch::Tutorial { file, .. }) if file.ends_with("Tutorial2.dat")));
    click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::Main);
    // the front end after a tutorial's stop (+0x16D1 = 6) and after a scenario's "new city" (1)
    assert_eq!(Menu::after_game(&g, 1, 6, None).page, Page::Tutorials);
    assert_eq!(Menu::after_game(&g, 1, 1, None).page, Page::Scenarios);
}

/// Overview (0x64A0E0 + the frame's buttons): the 50 slides of `Tutorials\Tutorial1.txt`, each a full-screen
/// picture whose narration plays with no button; when it ends Cancel / Next (and Previous after the first slide)
/// appear; Next after the last slide and Cancel return to the Tutorials page.
#[test]
fn tutorial_overview() {
    let Some((g, art)) = setup() else { return };
    let slides = overview_slides(&g, 0).expect("Tutorials\\Tutorial1.xtx");
    assert_eq!(slides.len(), 50);
    assert_eq!(slides[0], ("Tutorials\\BMP\\00000 Logo.bmp".to_string(), "Tutorials\\WAV\\00000.wav".to_string()));
    assert_eq!(slides[49].0, "Tutorials\\BMP\\00924 End.bmp");
    assert!(overview_slides(&g, 1).is_none(), "only Tutorial1 has an overview");
    let ms = wav_ms(&g, &slides[0].1.replace('\\', "/")).unwrap();
    assert!((5_000..20_000).contains(&ms), "{ms} ms");

    let mut m = Menu::new(&g);
    m.open(Page::Tutorials);
    m.press(0x50, 0x26 + 4 + LINE_H);
    click(&mut m, 0x100 + 10, 0x1B8 + 10);
    assert_eq!((m.page, m.overview.idx, m.overview.playing), (Page::Overview, 0, true));
    assert!(m.buttons.is_empty());
    assert_eq!(m.take_wav().as_deref(), Some("Tutorials\\WAV\\00000.wav"));
    assert_eq!(m.take_wav(), None);
    // no Cancel by Esc while the narration plays
    assert_eq!(m.key(0x1B), None);
    assert_eq!(m.page, Page::Overview);
    let f = draw(&m, &art);
    assert!(f.px.iter().filter(|&&p| p != 0).count() > 50_000, "the slide's picture");
    m.narration_done();
    let names: Vec<(&str, i32, i32)> = m.buttons.iter().map(|b| (b.text, b.x, b.w)).collect();
    assert_eq!(names, [("Cancel", 0x100, 0x82), ("Next", 0x1C0, 0x82)]);
    assert_eq!(m.buttons[0].face, 16);
    click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
    assert_eq!((m.overview.idx, m.overview.playing, m.buttons.len()), (1, true, 0));
    assert_eq!(m.take_wav().as_deref(), Some("Tutorials\\WAV\\00100.wav"));
    m.narration_done();
    assert_eq!(m.buttons.iter().map(|b| b.text).collect::<Vec<_>>(), [formats::tables::ui_text::exe(0x7B6444), "Cancel", "Next"]);
    click(&mut m, 0x40 + 10, 0x1B8 + 10);
    assert_eq!(m.overview.idx, 0);
    // through all slides with the script's `wait`; Next after the last one: the Tutorials page
    let script = vec!["wait;458,450"; 50].join(";");
    assert_eq!(m.script(&script), None);
    assert_eq!((m.page, m.sel), (Page::Tutorials, None));
    // Cancel after a narration: the Tutorials page
    click(&mut m, 0x100 + 10, 0x1B8 + 10);
    m.script("wait");
    click(&mut m, 0x100 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::Tutorials);
}

/// An independent pack's own Overview: its plain list, never the install's, and silent slides (`-`) whose
/// buttons come at once. A pack without the list keeps the note.
#[test]
fn independent_overview_uses_the_pack_slides() {
    let base = std::env::temp_dir().join(format!("opengoc-overview-{}", std::process::id()));
    let (empty, pack) = (base.join("no-install"), base.join("pack"));
    let list = pack.join("Tutorials/Tutorial1.txt");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    let g = GameDir::new(&empty).with_pack(&pack, true).with_independent(vec![]);
    assert!(overview_slides(&g, 0).is_none(), "no list in the pack");
    std::fs::write(&list, "# ours\n2\nGraphics\\Menu\\Lessons\\Lesson1.bmp\n-\nGraphics\\Menu\\Lessons\\Lesson2.bmp\n-\n").unwrap();
    let slides = overview_slides(&g, 0).expect("the pack's list");
    assert_eq!(slides.len(), 2);
    assert_eq!(slides[1], ("Graphics\\Menu\\Lessons\\Lesson2.bmp".to_string(), NO_NARRATION.to_string()));
    assert!(overview_slides(&g, 1).is_none());
    let mut menu = Menu::new(&g);
    menu.act(Act::Tutorial);
    assert_eq!(menu.page, Page::Overview);
    menu.act(Act::Cancel);
    assert_eq!(menu.page, Page::Main);
    menu.act(Act::Tutorial);
    menu.act(Act::Next);
    menu.act(Act::Next);
    assert_eq!(menu.page, Page::Main);
    menu.tutorials.push(TutorialEntry { title: "Practice".into(), description: String::new(), file: "lesson".into() });
    menu.act(Act::Tutorial);
    assert_eq!(menu.page, Page::Tutorials);
    if let Some((install, _)) = setup() {
        let mut m = Menu::new(&install);
        m.g = g.clone();
        m.open(Page::Tutorials);
        press_act(&mut m, Act::Overview);
        assert_eq!((m.page, m.overview.idx, m.overview.playing), (Page::Overview, 0, false));
        assert_eq!(m.take_wav(), None, "no narration to start");
        assert_eq!(m.buttons.iter().map(|b| b.text).collect::<Vec<_>>(), ["Cancel", "Next"]);
        click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
        assert_eq!((m.overview.idx, m.buttons.len()), (1, 3));
        click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
        assert_eq!(m.page, Page::Tutorials);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A tutorial from the menu starts with the menu's leader and the tutorial flag (game `+0x2EC2`).
#[test]
fn tutorial_launch_starts_the_game() {
    let Some((g, _art)) = setup() else { return };
    let mut m = Menu::new(&g);
    let Some(Launch::Tutorial { file, mut leader }) = m.script("300,255;80,42;74,450") else { panic!("no launch") };
    leader.first = "Vito".into();
    // `start`'s arm without its `hof::enable_recording` (a process-wide switch other tests rely on being off)
    let s = crate::session::Session::new_tutorial_with(&g, &file, leader.details()).unwrap();
    assert!(s.world.tutorial);
    assert!(s.source.ends_with("Tutorial1.dat"));
    assert_eq!(s.launch_leader.as_ref().map(|l| l.first_name.as_str()), Some("Vito"));
}

/// Run 35 E: the Load Game page's description of a save (0x6495F0): chunk 25's game type, economy and opponents.
#[test]
fn load_game_description() {
    let Some((g, _)) = setup() else { return };
    let p = g.path("Saved Games/Week 25.011");
    let Ok(d) = std::fs::read(&p) else { return };
    let set = formats::save::header::parse_settings(&formats::chunks::load_packed(&d).unwrap().into_iter().find(|c| c.id == 25).unwrap().data).unwrap();
    let t = save_description(&p, false).unwrap();
    let first = t.lines().next().unwrap();
    match set.g_25a8[0] & 0xFF {
        0 => assert_eq!(first, formats::tables::ui_text::exe(0x7B879C)),
        k => {
            // a short game: the exe's sentence for objective k, the same first word
            let want = [0x7B87B0, 0x7B87FC, 0x7B884C][(k - 1) as usize];
            assert_eq!(first.split_once(' '), formats::tables::ui_text::exe(want).split_once(' '), "{t}");
        }
    }
    let eco = crate::setup::ECONOMY[((set.g_25a8[5] & 0xFF) as usize).min(2)];
    let opp = crate::setup::OPPONENTS[((set.g_25a8[5] >> 8 & 0xFF) as usize).min(3)];
    assert!(t.contains(&formats::tables::ui_text::fill(0x7B88B9, eco)), "{t}");
    assert!(t.contains(&formats::tables::ui_text::fill(0x7B88EC, opp)), "{t}");
    assert_eq!(save_description(&g.path("Saved Games/no such file.01"), false).unwrap(), "");
    // selecting the line on the page makes the text
    let mut m = Menu::new(&g);
    m.open(Page::Load);
    if let Some(i) = m.saves.iter().position(|e| e.file == p) {
        m.select(i);
        assert_eq!(m.save_desc.as_ref(), Some(&Ok(t.clone())));
    }
    println!("{t}");
}

/// Run 36 G2: Start Game and Exit fade the screen out (`Palette_fade_out(10)` in 0x63C090) before the hand-over;
/// the other hand-overs (Continue, Load Game, scenarios, tutorials) do not.
#[test]
fn start_and_exit_fade() {
    let Some((g, _art)) = setup() else { return };
    let mut m = Menu::new(&g);
    assert_eq!(click(&mut m, 0xE0 + 10, 0x16F + 10), Some(Launch::Quit));
    assert_eq!(m.leave_fade, Some(10));
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    assert_eq!(m.page, Page::NewGame);
    assert_eq!(m.leave_fade, None);
    assert!(matches!(click(&mut m, 0x40 + 10, 0x1B8 + 10), Some(Launch::NewCity { .. })));
    assert_eq!(m.leave_fade, Some(10));
}

/// Run 36 G3: the name edits as a Windows edit control: no frame, black, the caret at the pressed character boundary,
/// a drag selects (drawn in `COLOR_HIGHLIGHT`), typing replaces the selection, and a character that would not fit
/// the format rectangle (no `ES_AUTOHSCROLL`) is refused.
#[test]
fn edit_caret_and_selection() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x90 + 10);
    assert_eq!(m.page, Page::ChangeDetails);
    let before = m.leader.first.clone();
    assert!(!before.is_empty());
    // the frame is gone: the edit's left / right columns are the black fill
    let f = draw(&m, &art);
    assert_eq!(count(&f, 0x110, 0xE4, 1, 0x10, 0), 0x10);
    assert_eq!(count(&f, 0x110 + 0x5F, 0xE4, 1, 0x10, 0), 0x10);
    // a press at the left margin puts the caret before the first character
    click(&mut m, 0x110 + 1, 0xE4 + 4);
    assert_eq!((m.caret, m.anchor), (0, 0));
    m.script("\"Q");
    assert_eq!(m.leader.first, format!("Q{before}"));
    // a drag over the whole text selects it; the selection is drawn in the highlight colour
    m.press(0x110 + 1, 0xE4 + 4);
    m.motion(0x110 + 0x5E, 0xE4 + 4);
    m.release(0x110 + 0x5E, 0xE4 + 4);
    assert_eq!(m.edit_sel(), (0, before.len() + 1));
    let f = draw(&m, &art);
    assert!(count(&f, 0x110, 0xE4, 0x60, 0x10, SYS_HIGHLIGHT) > 100);
    m.script("\"Z");
    assert_eq!(m.leader.first, "Z");
    // capital Ws fill the 0x60 - 2 x margin format rectangle before 13 characters
    m.script("\"WWWWWWWWWWWWW");
    let n = m.leader.first.chars().count();
    assert!(n < 13 && gdi_width(false, &m.leader.first) <= 0x60 - 2 * edit_margin(), "{n}");
    // Backspace takes the character before the caret
    m.key(0x08);
    assert_eq!(m.leader.first.chars().count(), n - 1);
}

/// Run 36 G3: the list box as Windows paints it: no frame, 11 items high, the selection in `COLOR_HIGHLIGHT`, and its
/// own vertical scrollbar (16 wide at the right) only when the items do not fit; the arrows and keys scroll it.
#[test]
fn list_box_scrollbar() {
    let Some((g, art)) = setup() else { return };
    let mut m = Menu::new(&g);
    m.open(Page::Scenarios);
    m.list = (0..5).map(|i| format!("Line {i}")).collect();
    let f = draw(&m, &art);
    // no scrollbar, no frame: the client is black over the full width and 176 high
    assert_eq!(count(&f, 0x40, 0x26, 0x200, 176, 0x808080), 0);
    assert_eq!(count(&f, 0x40 + 0x1FF, 0x26, 1, 176, 0), 176);
    m.list = (0..20).map(|i| format!("Line {i}")).collect();
    m.press(0x50, 0x26 + 4);
    assert_eq!(m.sel, Some(0));
    let f = draw(&m, &art);
    assert!(count(&f, 0x40, 0x26, 0x1F0, 16, SYS_HIGHLIGHT) > 0x1F0 * 10);
    // the scrollbar: arrow buttons at both ends, the thumb (11 of 20) below the up arrow
    let bx = 0x40 + 0x200 - 16;
    assert!(count(&f, bx, 0x26, 16, 16, SYS_FACE) > 100);
    assert!(count(&f, bx, 0x26 + 176 - 16, 16, 16, SYS_FACE) > 100);
    assert_eq!(m.list_thumb(), (0x26 + 16, 144 * 11 / 20));
    // the down arrow scrolls one line; a click on an item hits list_top + row
    m.press(bx + 8, 0x26 + 176 - 8);
    m.release(bx + 8, 0x26 + 176 - 8);
    assert_eq!(m.list_top, 1);
    m.press(0x50, 0x26 + 16 + 4);
    assert_eq!(m.sel, Some(2));
    // the track below the thumb pages down; the end is clamped to keep the box full
    let (ty, tl) = m.list_thumb();
    m.press(bx + 8, ty + tl + 2);
    assert_eq!(m.list_top, 9);
    // Up from the selected item 2 brings it back into view at the top
    m.key(0x26);
    assert_eq!((m.sel, m.list_top), (Some(1), 1));
}

/// Run 60 b (owner report R5): the Load Game list takes all 10 save slots and the 2 autosaves, from the port's own
/// `Saved Games` first and the install's after it (one file per slot, the first by name in the first folder that
/// has one; a folder named twice is read once).
#[test]
fn load_list_has_ten_slots_from_own_folder_first() {
    let base = std::env::temp_dir().join(format!("gx_r60b_saves_{}", std::process::id()));
    let (own, install) = (base.join("own"), base.join("install"));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::create_dir_all(&install).unwrap();
    for k in 1..=10 {
        std::fs::write(own.join(format!("game {k}.0{k}")), b"x").unwrap();
    }
    std::fs::write(own.join("Week 3.011"), b"x").unwrap();
    std::fs::write(install.join("Week 26.012"), b"x").unwrap();
    std::fs::write(install.join("old.01"), b"x").unwrap();
    std::fs::write(install.join("readme.txt"), b"x").unwrap();
    let saves = crate::mainmenu::scan_saves_in(&[own.clone(), install.clone(), own.clone()]);
    assert_eq!(saves.iter().map(|e| e.slot).collect::<Vec<_>>(), (1..=12).collect::<Vec<_>>());
    for e in &saves[..10] {
        assert_eq!(e.name, format!("game {}", e.slot));
        assert!(e.file.starts_with(&own));
    }
    assert_eq!((saves[10].name.as_str(), saves[11].name.as_str()), ("Week 3", "Week 26"));
    assert!(saves[11].file.starts_with(&install));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn save_list_empty_folder_order_and_long_names_use_temporary_files() {
    let base = std::env::temp_dir().join(format!("opengoc-save-list-cases-{}", std::process::id()));
    let (own, install, empty) = (base.join("own"), base.join("install"), base.join("empty"));
    let _ = std::fs::remove_dir_all(&base);
    for dir in [&own, &install, &empty] {
        std::fs::create_dir_all(dir).unwrap();
    }
    assert!(crate::mainmenu::scan_saves_in(&[empty.clone()]).is_empty());

    let long_name = "Long player save name ".repeat(5);
    std::fs::write(own.join(format!("{long_name}.01")), b"temporary save fixture").unwrap();
    std::fs::write(own.join("Zeta.02"), b"temporary save fixture").unwrap();
    std::fs::write(install.join("Installed.03"), b"temporary save fixture").unwrap();
    std::fs::write(install.join("Fallback.01"), b"lower-priority fixture").unwrap();

    let saves = crate::mainmenu::scan_saves_in(&[own.clone(), install.clone()]);
    assert_eq!(saves.iter().map(|save| save.slot).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(saves[0].name, long_name);
    assert!(saves[0].file.starts_with(&own), "user save takes precedence over the install copy");
    let local = platform::local_time(saves[0].time.unwrap().as_secs()).unwrap();
    let line = save_line(&saves[0], false);
    assert!(line.ends_with(&format!(" {:02}:{:02}] - {long_name}", local.hour, local.minute)));
    assert_eq!((saves[1].name.as_str(), saves[2].name.as_str()), ("Zeta", "Installed"));
    assert!(saves[2].file.starts_with(&install));
    let _ = std::fs::remove_dir_all(&base);
}

/// Run 71 b: Game Options of the Fan edition has a fourth size button (Desktop and wide sizes, edition.rs
/// `FAN_SIZES`): a click chooses its size, the next ones step through the list; one of the original three takes the
/// choice back; Cancel restores it; the summary shows the size; the launch asks for it. The Legacy page is
/// unchanged (no fourth button, same picture as before the Fan menu existed is checked by the `--menu-png` runs).
#[test]
#[cfg(feature = "fan-edition")]
fn fan_edition_screen_sizes() {
    use crate::edition::FanScreen;
    let Some((g, art)) = setup() else { return };
    let mut legacy = Menu::new(&g);
    click(&mut legacy, 0xE0 + 10, 0x57 + 10);
    click(&mut legacy, 0x100 + 10, 0x150 + 10);
    assert_eq!(legacy.page, Page::Options);
    assert!(!legacy.buttons.iter().any(|b| b.act == Act::FanRes));
    assert_eq!(legacy.res_choice(), "640");

    let mut m = Menu::new(&g);
    m.edition = crate::edition::Edition::Fan;
    m.fan = Some(FanScreen::default());
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x150 + 10);
    let b = m.buttons.iter().find(|b| b.act == Act::FanRes).expect("the Fan size button");
    assert_eq!((b.x, b.y, b.w, b.h, b.text), (0x10E, 0xF0, 0x50, 0x10, "Desktop"));
    // off: the original 640x480 is the chosen (disabled) one
    assert!(!m.buttons.iter().find(|b| b.act == Act::Res(640)).unwrap().enabled);
    click(&mut m, 0x10E + 10, 0xF0 + 8);
    assert_eq!(m.fan, Some(FanScreen { on: true, pick: 0 }));
    assert_eq!(m.res_choice(), "desktop");
    // all three original buttons enabled now; the summary names the Fan size
    assert!(m.buttons.iter().filter(|b| matches!(b.act, Act::Res(_))).all(|b| b.enabled));
    assert!(m.labels.iter().any(|l| l.text.contains(&res_line("Desktop"))));
    for _ in 0..7 {
        click(&mut m, 0x10E + 10, 0xF0 + 8);
    }
    assert_eq!(m.buttons.iter().find(|b| b.act == Act::FanRes).unwrap().text, "1920x1080");
    assert_eq!(m.res_choice(), "1920x1080");
    assert!(m.labels.iter().any(|l| l.text.contains(&format!("{}{}{}", res_line("1920x1080"), '\n', formats::tables::ui_text::fill(0x7B88B9, crate::setup::ECONOMY[1])))));
    // no focus frame through the text (the face is drawn as the others: `--menu-png` checked by eye)
    assert_eq!(m.btn_focus, None);
    let _ = draw(&m, &art);
    // OK keeps it: the New Game page's summary, Start Game's launch size
    click(&mut m, 0x40 + 10, 0x1B8 + 10);
    assert_eq!(m.page, Page::NewGame);
    assert!(m.labels.iter().any(|l| l.text.contains(&res_line("1920x1080"))));
    // 800x600 takes the choice back; Cancel restores the Fan size
    click(&mut m, 0x100 + 10, 0x150 + 10);
    click(&mut m, 0x86 + 10, 0xF0 + 8);
    assert_eq!((m.res_choice(), m.fan.unwrap().pick), ("800".to_string(), 7));
    assert_eq!(m.buttons.iter().find(|b| b.act == Act::FanRes).unwrap().text, "1920x1080");
    click(&mut m, 0x1C0 + 10, 0x1B8 + 10);
    assert_eq!(m.res_choice(), "1920x1080");
    // Restore Defaults: Desktop
    click(&mut m, 0x100 + 10, 0x150 + 10);
    click(&mut m, 0x100 + 10, 0x164 + 10);
    assert_eq!(m.res_choice(), "desktop");
}

/// The normal Game Options page contains no edition-specific display selectors.
#[test]
fn game_options_has_no_edition_selector() {
    let Some((g, _art)) = setup() else { return };
    let mut m = Menu::new(&g);
    click(&mut m, 0xE0 + 10, 0x57 + 10);
    click(&mut m, 0x100 + 10, 0x150 + 10);
    assert_eq!(m.page, Page::Options);
    assert!(!m.buttons.iter().any(|b| matches!(b.act, Act::UiScale | Act::FanRes)));
    assert_eq!(m.picked().res, "640");
}

/// The front end's button labels are the exe's own strings (docs/ui-parity.md "Other pages": every page's labels
/// read against the install's executable at test time). A button label that is built with a placeholder (`{}`, `%`)
/// or belongs to the Fan edition (Rival Gangs, the city size, the gang count) is not the 1998 exe's. Static texts are
/// not checked here: the Hall of Fame's and the summary's carry the save's own names and numbers.
/// Prints the count per run, never the texts.
#[test]
fn front_end_button_labels_are_the_exe_strings() {
    let Some((g, _art)) = setup() else { return };
    let Ok(exe) = g.read_executable() else { return };
    let has = |s: &str| {
        let mut b = s.as_bytes().to_vec();
        b.push(0);
        exe.windows(b.len()).any(|w| w == b)
    };
    let fan = ["Rival Gangs", "Number of Gangs", "City: Huge", "City: Original", "Gang merger", "Hold the city", "Huge", "Desktop"];
    let pages = [Page::Main, Page::HallOfFame, Page::TopGangsters, Page::NewGame, Page::ChangeDetails, Page::Options, Page::Scenarios, Page::ShortGame, Page::Advanced, Page::Load, Page::Tutorials];
    let mut checked = 0;
    let mut missing = 0;
    let mut pages_missing = Vec::new();
    for page in pages {
        let mut m = Menu::new(&g);
        m.open(page);
        for b in &m.buttons {
            let t = b.text;
            // OpenGOC's own: the Game Rules controls (game_rules_* tests) and the Sharp Text button (sharp_text_button).
            if matches!(b.act, Act::SharpText | Act::GameRules | Act::Preset(_) | Act::Custom | Act::Detectives(_) | Act::Expansion(_) | Act::Witnesses(_)) {
                continue;
            }
            if t.is_empty() || t.contains('{') || t.contains('%') || fan.contains(&t) {
                continue;
            }
            checked += 1;
            if !has(t) {
                missing += 1;
                pages_missing.push(page);
            }
        }
    }
    println!("front end: {checked} button labels checked, {missing} not found in the exe");
    assert!(checked >= 45, "labels checked ({checked})");
    assert_eq!(missing, 0, "labels missing on {pages_missing:?}");
}

/// The Sharp Text button of Game Options (docs/design/sharp-text.md): off at first, each click turns it, Cancel takes the
/// page's change back, OK keeps it, Restore Defaults turns it off. It overlaps no other button.
#[test]
fn sharp_text_button() {
    let Some((g, _art)) = setup() else { return };
    let mut m = Menu::new(&g);
    assert!(!m.sharp_text);
    m.script("320,99;320,345");
    let b = m.buttons.iter().position(|b| b.act == Act::SharpText).expect("the button");
    let (x, y, w, h) = (m.buttons[b].x, m.buttons[b].y, m.buttons[b].w, m.buttons[b].h);
    assert!(m.buttons.iter().enumerate().all(|(i, o)| i == b || o.x >= x + w || o.x + o.w <= x || o.y >= y + h || o.y + o.h <= y));
    let label = |m: &Menu| m.buttons.iter().find(|b| b.act == Act::SharpText).map(|b| b.text);
    assert_eq!(label(&m), Some("Sharp Text: Off"));
    click(&mut m, x + w / 2, y + h / 2);
    assert!(m.sharp_text && label(&m) == Some("Sharp Text: On"));
    m.act(Act::Cancel);
    assert!(!m.sharp_text, "Cancel");
    m.open(Page::Options);
    m.act(Act::SharpText);
    m.act(Act::OptionsOk);
    assert!(m.sharp_text, "OK");
    m.open(Page::Options);
    assert_eq!(label(&m), Some("Sharp Text: On"));
    m.act(Act::RestoreDefaults);
    assert!(!m.sharp_text && label(&m) == Some("Sharp Text: Off"));
}

/// `Sound_click` 0x6ABA10 on a button press (the window system 0x74DF90): `Menu::press` sets `clicked` only when an
/// owner-drawn button took the press - a press on the background, an edit, a scroll bar or the list does not click.
#[test]
fn a_button_press_plays_the_click() {
    let Some((g, _art)) = setup() else { return };
    let mut m = Menu::new(&g);
    let (bx, by, bw, bh) = (m.buttons[0].x, m.buttons[0].y, m.buttons[0].w, m.buttons[0].h);
    assert!(!m.clicked, "nothing pressed yet");
    m.press(bx + bw / 2, by + bh / 2);
    assert!(m.clicked, "an owner-drawn button press clicks");
    m.release(bx + bw / 2, by + bh / 2);
    // the background (the main menu's empty area, left of the buttons)
    m.press(10, 10);
    assert!(!m.clicked, "the background does not click");
    // a list line (the load page's list): a click, but not a window button
    m.open(Page::Load);
    let (lx, ly, lw, _) = LIST;
    m.press(lx + lw / 2, ly + 4);
    assert!(!m.clicked, "a list line is not a button");
}
