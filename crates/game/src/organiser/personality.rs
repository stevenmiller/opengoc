// SPDX-License-Identifier: GPL-3.0-or-later
//! GU56 by woodk123 and mikeyslo. Names and descriptions by mikeyslo,
//! matched to the seven-byte profiles assigned at 0x6CAB20.

use crate::gfx::{Art, Frame};
use crate::org_rec;
use sim::gang_ai::PERSONALITIES;

// In the simulation's row order. A random start can draw from any of the three groups.
const PROFILES: [(&str, &str); PERSONALITIES.len()] = [
    ("Diplomat", "Calm and conciliatory. Naturally inclined towards maintaining peaceful relations with rival organisations."),
    ("Pragmatist", "Level-headed and moderately aggressive. Generally maintains a balanced diplomatic disposition."),
    ("Peacemaker", "Exceptionally calm and non-aggressive. Naturally inclined towards reducing tensions with rivals."),
    ("Iron Fist", "Highly aggressive but remarkably disciplined. Combines a forceful disposition with considerable diplomatic restraint."),
    ("Cautious", "Generally peaceful and restrained, although diplomatic behaviour can be unpredictable."),
    ("Professional", "Composed and moderately aggressive. Neither naturally hostile nor particularly conciliatory."),
    ("Conservative", "Restrained, non-aggressive and relatively predictable in diplomatic affairs."),
    ("Loose Cannon", "Extremely aggressive and unpredictable, with little natural restraint."),
    ("Gentleman", "Calm, non-aggressive and naturally conciliatory towards rival organisations."),
    ("Calculating", "Highly aggressive but composed. Considerable self-restraint moderates an otherwise hostile disposition."),
    ("Schemer", "Moderately aggressive and unpredictable, with a tendency towards fluctuating diplomatic relations."),
    ("Hardliner", "Aggressive and relatively predictable, with a natural inclination towards hostility."),
    ("Isolationist", "Non-aggressive and restrained, with a largely neutral diplomatic disposition."),
    ("Opportunist", "Moderately aggressive but naturally conciliatory. Diplomatic behaviour can be difficult to predict."),
    ("Silent Enemy", "Rarely aggressive by nature, but diplomatic relations tend to deteriorate over time."),
    ("Intimidator", "Aggressive and uncompromising, with little restraint and a naturally hostile disposition."),
    ("Moderate", "Relatively restrained and mildly aggressive, with a balanced diplomatic disposition."),
    ("Suspicious", "Non-aggressive but naturally inclined towards increasingly hostile relations."),
    ("Instigator", "Moderately aggressive and unpredictable, with a natural tendency towards hostility."),
    ("Relentless", "Highly aggressive and consistently hostile. Relatively predictable in diplomatic behaviour."),
    ("Warmonger", "Exceptionally aggressive, with little restraint and a strong natural inclination towards hostility."),
    ("Enforcer", "Highly aggressive and relatively predictable, with a naturally hostile disposition."),
    ("Wild Card", "Unpredictable and moderately aggressive, with an exceptionally strong tendency towards hostility."),
    ("Grudge Holder", "Non-aggressive by nature, but inclined towards steadily deteriorating diplomatic relations."),
];

// Match the saved bytes, including the unused field. Never guess from difficulty or colour.
fn profile(bytes: [u8; 7]) -> Option<(&'static str, &'static str)> {
    PERSONALITIES.iter().position(|&row| row == bytes).map(|i| PROFILES[i])
}

// succession::gang_profile draws in groups of eight. A scenario can supply a
// saved row, so identify the group without claiming to know the current setting.
fn group_hint(bytes: [u8; 7], hint: &str) -> String {
    let group = ["Passive group", "Normal group", "Aggressive group"][usize::from(bytes[6])];
    format!("{group}. {hint}")
}

/// GU57 by mikeyslo shares the space above the stance buttons with GU56.
pub(super) fn draw(
    f: &mut Frame,
    art: &Art,
    (x, y, w, h): (i32, i32, i32, i32),
    bytes: Option<[u8; 7]>,
    scores: Option<(u8, Option<i16>)>,
) {
    let personality = bytes.and_then(|row| profile(row).map(|entry| (row, entry)));
    let small = f.small;
    let size = |px| if small { org_rec::virt_640(px) } else { px };
    let width = |text: &str| size(Frame::text_width(art, text));
    let font_height = size(crate::msgbox::line_height(art.glyphs()));
    let line = if scores.is_some() { (font_height - 2).max(1) } else { font_height };
    let cx = x + w * 2 / 3;
    let mut top = y + h / 4 - (font_height - line) / 2;
    // At 640 the font keeps its physical size. Leave the caption out when
    // the weekly figures use the first two lines.
    if let Some((score, change)) = scores {
        top -= line + if personality.is_some() { line / 2 } else { 0 };
        let label = format!("Hostility: {score}");
        let delta = match change {
            None => "-".to_owned(),
            Some(0) => "0".to_owned(),
            Some(n) => format!("{n:+}"),
        };
        let prefix = "Last week: ";
        let span = width(&label).max(width(prefix) + width(&delta));
        f.text(art, cx - width(&label) / 2, top, &label);
        let left = cx - (width(prefix) + width(&delta)) / 2;
        let end = f.text(art, left, top + line, prefix);
        let ink = art.ink.get();
        match change {
            Some(n) if n > 0 => art.ink.set(Some(0xa01913)),
            Some(n) if n < 0 => art.ink.set(Some(0x106129)),
            _ => {}
        }
        f.text(art, end, top + line, &delta);
        art.ink.set(ink);
        tip(f, art, y, (cx - span / 2, top, span, 2 * line),
            "Higher hostility means more anger towards you. Last week shows the change. A dash means no record yet.".into());
        top += line * 2;
    }
    let Some((row, (name, hint))) = personality else { return };
    let label = format!("Personality: {name}");
    let lines: &[&str] = if !small && width(&label) <= w * 2 / 3 - 12 {
        &[&label]
    } else if scores.is_some() {
        &[name]
    } else {
        &["Personality", name]
    };
    let height = line * lines.len() as i32;
    if scores.is_none() {
        top -= height / 2;
    }
    let mut span = 0;
    for (i, text) in lines.iter().enumerate() {
        span = span.max(width(text));
        f.text(art, cx - width(text) / 2, top + line * i as i32, text);
    }
    tip(f, art, y, (cx - span / 2, top, span, height), group_hint(row, hint));
}

fn tip(f: &Frame, art: &Art, panel_top: i32, rect: (i32, i32, i32, i32), text: String) {
    // Anchor both hints above the whole panel so the figures stay visible.
    let (tx, ty) = f.map(rect.0, panel_top);
    let gap = if art.print_ui { 28 } else { 8 };
    let above = ty - 2 * crate::msgbox::line_height(&art.tip_font) - gap;
    org_rec::tip_push_text(rect, (tx, above), text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organiser::{Organiser, Page, Session, TAB_UNATTACHED};
    use sim::week;

    #[test]
    fn only_exact_profiles_get_a_unique_name_and_hint() {
        for (i, &row) in PERSONALITIES.iter().enumerate() {
            let (name, hint) = profile(row).unwrap();
            assert_eq!((name, hint), PROFILES[i]);
            assert_eq!(usize::from(row[6]), i / 8);
            assert!(!name.is_empty() && !hint.is_empty());
            assert!(PROFILES[..i].iter().all(|&(n, h)| n != name && h != hint));
        }
        let mut custom = PERSONALITIES[0];
        custom[3] ^= 1;
        assert_eq!(profile(custom), None);
    }

    fn game_dir() -> formats::GameDir {
        if let Some(pack) = std::env::var_os("OPENGOC_ASSET_PACK") {
            formats::GameDir::without_executable(std::path::PathBuf::new())
                .with_pack(pack, true).with_independent(vec![])
        } else {
            formats::test_game_dir().expect("set OPENGOC_GAME_DIR")
        }
    }

    #[test]
    #[ignore = "run separately with an install or OPENGOC_ASSET_PACK"]
    fn diplomacy_hint_follows_the_rival_without_moving_the_buttons() {
        let g = game_dir();
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
        let me = s.player();
        let rival = (0..s.world.gang_count())
            .find(|&i| i != me && week::gang_alive(&s.world, i) && week::gang_is_ai(&s.world, i))
            .unwrap();
        s.world.values.g_214.0.swap(me, rival);
        let tab = s.world.values.g_214[rival];
        let mut o = Organiser::new();
        o.page = Page::Gangs;
        for (w, h, mx, my) in [(640, 480, 184, 166), (800, 600, 231, 207), (1024, 768, 343, 291)] {
            let mut f = Frame::ui(w, h);
            let mut scaled = Frame::new(w * 2, h * 2);
            let hint_at = |o: &Organiser, y| o.org_tooltip(mx, y).and_then(|(_, text, _)| text);
            o.gang_tab = Some(tab);
            o.show_personalities = false;
            o.enhanced_diplomacy = false;
            o.draw(&mut f, &art, &s);
            let buttons = o.buttons.clone();
            assert_eq!(hint_at(&o, my), None);
            let screenshot = |f: &Frame, state: &str| {
                if let Some(dir) = std::env::var_os("GU57_PREVIEWS") {
                    let file = std::path::PathBuf::from(dir).join(format!("{w}-{state}.png"));
                    std::fs::write(file, platform::png::encode(&f.px, f.w as usize, f.h as usize)).unwrap();
                }
            };
            screenshot(&f, "before");
            o.show_personalities = true;
            for (&row, (name, hint)) in PERSONALITIES.iter().zip(PROFILES) {
                week::gang_data_mut(&mut s.world, rival).personality = row;
                o.enhanced_diplomacy = false;
                o.draw(&mut f, &art, &s);
                assert_eq!(hint_at(&o, my), Some(group_hint(row, hint)));
                assert_eq!(o.hit(mx, my), None);
                o.enhanced_diplomacy = true;
                s.diplomacy.change[rival] = Some(255);
                o.draw(&mut f, &art, &s);
                assert_eq!(o.buttons, buttons);
                let y = (my..my + 30).find(|&y| hint_at(&o, y) == Some(group_hint(row, hint))).unwrap();
                assert!(hint_at(&o, my).unwrap().starts_with("Higher hostility"));
                scaled.blit_scaled(&f, 2, false);
                // Every pixel in the card's text area should be a solid 2x2 block.
                for sy in my - 24..my + 24 {
                    for sx in mx - 60..mx + 60 {
                        let i = (2 * sy * scaled.w + 2 * sx) as usize;
                        let px = f.px[(sy * w + sx) as usize];
                        for offset in [i, i + scaled.w as usize] {
                            assert_eq!(scaled.px[offset..offset + 2], [px, px]);
                        }
                    }
                }
                if name == "Grudge Holder" {
                    screenshot(&scaled, "double");
                    for (state, change) in [("missing", None), ("zero", Some(0)), ("better", Some(-9)), ("worse", Some(12))] {
                        s.diplomacy.change[rival] = change;
                        o.draw(&mut f, &art, &s);
                        screenshot(&f, state);
                    }
                    let mut tips = crate::tooltip::Tooltips::load(&g);
                    let (_, text, at) = o.org_tooltip(mx, y).unwrap();
                    tips.request_text(text.unwrap(), at);
                    tips.print_pointer = art.print_ui.then_some((mx, y));
                    tips.update(1);
                    tips.update(1002);
                    tips.draw(&mut f, &art.rgb);
                    screenshot(&f, "hover");
                }
            }
            // An unknown profile still gets its hostility figures, with no guessed hint.
            week::gang_data_mut(&mut s.world, rival).personality = [u8::MAX; 7];
            o.draw(&mut f, &art, &s);
            assert!(hint_at(&o, my).unwrap().starts_with("Higher hostility"));
            assert!(!o.acc.tip_texts.iter().any(|t| t.contains(" group. ")));
            for (selected, shared) in [(s.world.values.g_214[me], false), (TAB_UNATTACHED, false), (tab, true)] {
                o.gang_tab = Some(selected);
                s.world.shared = shared;
                o.draw(&mut f, &art, &s);
                assert_eq!(hint_at(&o, my), None);
            }
            s.world.shared = false;
        }
    }

    #[test]
    #[ignore = "run separately with an install or OPENGOC_ASSET_PACK"]
    fn diplomacy_tracks_whole_weeks_outside_the_save() {
        let g = game_dir();
        crate::names::init(&g);
        let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 1).unwrap();
        let art = Art::load(&g).unwrap();
        crate::org_art::init(&g);
        crate::portrait::init(&g);
        let mut hidden = s.clone();
        let me = s.player();
        let rival = (0..s.world.gang_count())
            .find(|&i| i != me && week::gang_alive(&s.world, i) && week::gang_is_ai(&s.world, i))
            .unwrap();
        let score = |s: &Session| i16::from(week::gang_hostility(week::gang_data(&s.world, rival))[me]);
        let mut frame = Frame::new(800, 600);
        for n in 0..3 {
            for (session, enabled) in [(&s, true), (&hidden, false)] {
                let mut o = Organiser::new();
                o.page = Page::Gangs;
                o.gang_tab = Some(session.world.values.g_214[rival]);
                o.show_personalities = enabled;
                o.enhanced_diplomacy = enabled;
                o.draw(&mut frame, &art, session);
                assert_eq!(o.org_tooltip(231, 207).and_then(|(_, t, _)| t).is_some(), enabled);
            }
            let before = score(&s);
            let last = s.diplomacy.change[rival];
            assert!(s.hit_the_streets());
            assert_eq!(s.diplomacy.change[rival], last);
            s.end_week();
            assert_eq!(s.diplomacy.change[rival], Some(score(&s) - before));
            s.close_week_box();
            assert!(hidden.hit_the_streets());
            hidden.end_week();
            hidden.close_week_box();
            assert_eq!(hidden.diplomacy.change, s.diplomacy.change);
            // Even removing the hidden history entirely must leave the save unchanged.
            hidden.diplomacy = Default::default();
            let bytes = crate::save_out::file_bytes(&mut s).unwrap();
            assert!(bytes == crate::save_out::file_bytes(&mut hidden).unwrap());
            if n == 1 {
                let path = std::env::temp_dir().join(format!("gu57-{}.01", std::process::id()));
                let mut file = std::fs::File::create_new(&path).unwrap();
                std::io::Write::write_all(&mut file, &bytes).unwrap();
                drop(file);
                let back = Session::load(&g, &path.to_string_lossy());
                std::fs::remove_file(path).unwrap();
                s = back.unwrap();
                assert_eq!(s.diplomacy.change[rival], None);
                hidden = s.clone();
            }
        }
    }
}
