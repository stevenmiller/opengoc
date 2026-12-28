// SPDX-License-Identifier: GPL-3.0-or-later
//! GU48: the screen size changed during a game, from the organiser's Game Options page. Not in the original, which takes
//! its size from the front end and keeps it until the game ends.
//!
//! A size up to 1024x768 is one of the game's own frames; a larger one is the wide view of `--view-size` (hires.rs). The
//! choice only picks the drawing surface: no order, save or random number changes. It is kept in OpenGOC's own settings
//! ([`platform::display::VALUE_VIEW_SIZE`], shared with the launcher's View size) and, for the game's own frames, in
//! the menu's remembered resolution.

use crate::gfx::{Art, Frame};
use crate::org_art::{self, OrgArt};
use platform::display::{view_size_code, view_size_from_code, VALUE_VIEW_SIZE};
use std::sync::Mutex;

/// The sizes offered: the game's own three, then the launcher's list of wide views.
pub const SIZES: [(i32, i32); 15] = [
    (640, 480),
    (800, 600),
    (1024, 768),
    (1280, 720),
    (1280, 800),
    (1366, 768),
    (1440, 900),
    (1600, 900),
    (1680, 1050),
    (1920, 1080),
    (1920, 1200),
    (2560, 1080),
    (2560, 1440),
    (3440, 1440),
    (3840, 2160),
];

/// The button and the list under it, in the organiser's 800 x 600 coordinates: free of the page's other panels.
const BUTTON: (i32, i32, i32, i32) = (452, 61, 188, 57);
const LIST: (i32, i32, i32) = (452, 122, 188);
const ROW: i32 = 22;

const PAPER: u32 = 0xCBC79C;
const LIGHT: u32 = 0xE8E5C4;
const SHADE: u32 = 0x77734E;
const GLASS: u32 = 0x35566E;
const RIM: u32 = 0xB9B9B9;
const RIM_DOWN: u32 = 0xD01818;

/// This run's choice once made here: over `--view-size` and the stored one when the player starts another game.
static CHOSEN: Mutex<Option<Option<(i32, i32)>>> = Mutex::new(None);

/// Whether the page offers it. A multiplayer game takes back what an input changed, so it is left out there.
pub fn enabled() -> bool {
    allowed() && !crate::multiplayer::window::active()
}

fn allowed() -> bool {
    !crate::fixes::original_mode() && crate::fixes::global().has("GU48")
}

/// The wide view a size needs: none for the game's own frames.
pub fn view_of(size: (i32, i32)) -> Option<(i32, i32)> {
    (size.0 > 1024 || size.1 > 768).then_some(size)
}

/// The wide view of a game that starts now: this run's choice, else `given` (`--view-size`), else, when nothing on the
/// command line names a size, the stored one.
pub fn at_start(given: Option<(i32, i32)>, may_read: bool) -> Option<(i32, i32)> {
    if let Some(v) = *CHOSEN.lock().unwrap() {
        return v;
    }
    given.or_else(|| {
        let v = (may_read && allowed()).then(|| platform::registry::read_dword(crate::DISPLAY_KEY, VALUE_VIEW_SIZE))??;
        view_size_from_code(v).and_then(view_of)
    })
}

/// Keeps `size` for the next game and the next start.
pub fn remember(size: (i32, i32)) {
    let view = view_of(size);
    *CHOSEN.lock().unwrap() = Some(view);
    if !platform::registry::write_dwords(crate::DISPLAY_KEY, &[(VALUE_VIEW_SIZE, view_size_code(view))]) {
        eprintln!("settings: could not write HKEY_CURRENT_USER\\{}", crate::DISPLAY_KEY);
    }
    if view.is_none() {
        crate::prefs::update(|p| p.setup.res = size.0);
        crate::prefs::save();
    }
}

/// The rows for a monitor of that size: what fits it, and always the size in use.
fn offered(monitor: Option<(i32, i32)>, now: (i32, i32)) -> Vec<(i32, i32)> {
    let mut v: Vec<_> = SIZES.into_iter().filter(|&s| s == now || monitor.is_none_or(|m| s.0 <= m.0 && s.1 <= m.1)).collect();
    if !v.contains(&now) {
        v.push(now);
        v.sort();
    }
    v
}

/// The size the game is drawn at (the whole frame, not the enlarged interface's layer).
fn now(f: &Frame) -> (i32, i32) {
    let s = crate::uiscale::runtime();
    if s.logical == (f.w, f.h) { s.frame } else { (f.w, f.h) }
}

fn label((w, h): (i32, i32)) -> String {
    format!("{w} x {h}")
}

/// A place on the page and the size it picks; `None` is the button.
pub type Zone = ((i32, i32, i32, i32), Option<(i32, i32)>);

/// Draws the button, and the list when `open`, on the book at (`ox`, `oy`); returns where they can be pressed, in
/// drawing coordinates.
pub fn draw(f: &mut Frame, art: &Art, oa: &OrgArt, (ox, oy): (i32, i32), open: bool) -> Vec<Zone> {
    let old = art.ink.get();
    let size = now(f);
    let (x, y, w, h) = (ox + BUTTON.0, oy + BUTTON.1, BUTTON.2, BUTTON.3);
    f.fill(x, y, w, h, PAPER);
    f.rect(x, y, w, h, if open { RIM_DOWN } else { RIM });
    // a small screen inside a large one
    f.fill(x + 9, y + 9, 52, 39, SHADE);
    f.fill(x + 11, y + 11, 48, 35, LIGHT);
    f.fill(x + 11, y + 25, 28, 21, SHADE);
    f.fill(x + 11, y + 27, 26, 19, GLASS);
    for i in 0..10 {
        f.fill(x + 41 + i, y + 24 - i, 2, 2, RIM_DOWN);
    }
    f.fill(x + 45, y + 14, 8, 2, RIM_DOWN);
    f.fill(x + 51, y + 14, 2, 8, RIM_DOWN);
    art.ink.set(Some(oa.ink(org_art::ink::TEXT)));
    f.text(art, x + 72, y + 11, "Screen size");
    art.ink.set(Some(oa.ink(org_art::ink::HIGHLIGHT)));
    f.text(art, x + 72, y + 30, &label(size));
    let mut zones = vec![((x, y, w, h), None)];
    if open {
        let rows = offered(platform::win32::desktop_size().map(|d| (d.0, d.1)), size);
        let (x, y, w) = (ox + LIST.0, oy + LIST.1, LIST.2);
        let h = rows.len() as i32 * ROW + 8;
        f.fill(x, y, w, h, PAPER);
        f.fill(x, y, w, 1, LIGHT);
        f.fill(x, y, 1, h, LIGHT);
        f.fill(x, y + h - 1, w, 1, SHADE);
        f.fill(x + w - 1, y, 1, h, SHADE);
        for (i, &row) in rows.iter().enumerate() {
            let ry = y + 4 + i as i32 * ROW;
            if row == size {
                f.fill(x + 4, ry, w - 8, ROW, LIGHT);
            }
            art.ink.set(Some(oa.ink(if row == size { org_art::ink::HIGHLIGHT } else { org_art::ink::TEXT })));
            f.text(art, x + 16, ry + 3, &label(row));
            zones.push(((x + 1, ry, w - 2, ROW), Some(row)));
        }
    }
    art.ink.set(old);
    zones
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_fits_the_monitor_and_shows_the_size_in_use() {
        assert_eq!(offered(None, (800, 600)), SIZES);
        let hd = offered(Some((1920, 1080)), (800, 600));
        assert!(hd.contains(&(1920, 1080)) && hd.iter().all(|s| s.0 <= 1920 && s.1 <= 1080));
        // a larger one in use, and one typed in the launcher, stay in the list
        assert!(offered(Some((1920, 1080)), (2560, 1440)).contains(&(2560, 1440)));
        assert_eq!(offered(Some((1920, 1080)), (1500, 900)).iter().filter(|s| **s == (1500, 900)).count(), 1);
        assert_eq!(SIZES.iter().filter(|s| view_of(**s).is_none()).count(), 3);
        assert!(SIZES.iter().filter_map(|&s| view_of(s)).all(|(w, h)| crate::hires::parse(&format!("{w}x{h}")) == Some((w, h))));
    }

    #[test]
    fn the_command_line_size_is_used_until_one_is_chosen() {
        assert_eq!(at_start(Some((1920, 1080)), false), Some((1920, 1080)));
        assert_eq!(at_start(None, false), None);
    }

    /// Through every size and back, in a game: each view is laid out as a game started at that size has it and keeps its
    /// place, the list stays open on the size in use and its rows take the press, and the game itself does not change.
    /// (The interface at 1x: its scale is shared by the tests that run beside this one.) Skipped without the install.
    #[test]
    fn a_running_game_takes_every_size() {
        use crate::{map_client, organiser, render, resize_views, rooftop, street_view, toolbar::Kind};
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        crate::names::init(&g);
        crate::portrait::init(&g);
        rooftop::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = crate::session::Session::new_game(&g, "Scene1.dat").unwrap();
        let mut ui = crate::stress_tests::new_ui(&g, &art);
        ui.street = street_view(&g, &art, &s, 800, 600);
        ui.roof = Some(rooftop::Roof::new(&s.world, map_client(&art, Kind::Rooftop, (800, 600))));
        ui.roof.as_mut().unwrap().centre_on(60 * 96, 50 * 96, 0, 0);
        ui.street.as_mut().unwrap().centre_on_tile(&s, 60, 50);
        ui.log.open(&s, &art, 0, (800, 600));
        let mut o = organiser::Organiser::new();
        o.page = organiser::Page::Options;
        o.screen_size = true;
        ui.organiser = Some(o);
        let press = |s: &mut crate::session::Session, ui: &mut crate::Ui, name: &str| {
            let o = ui.organiser.as_mut().unwrap();
            let b = o.button_list().into_iter().find(|b| b.contains(name)).unwrap_or_else(|| panic!("no {name}"));
            let (x, y) = b.split(' ').next().and_then(|p| p.split_once(',')).unwrap();
            let (x, y) = (x.parse().unwrap(), y.parse().unwrap());
            o.click(s, x, y);
            o.release(s, x, y);
        };
        let id = (0..s.world.objects.len()).map(|i| sim::world::ObjId(i as u32))
            .find(|&id| !s.world.is_removed(id) && ui.persons.open(&art, &mut s, id, &[], (800, 600)))
            .expect("a person to follow");
        let before = crate::save_out::file_bytes(&mut s).unwrap();
        let mut f = Frame::new(800, 600);
        render(&mut f, &art, &s, &mut ui, &[]);
        press(&mut s, &mut ui, "OptPanel(Screen)");
        let mut frame = (800, 600);
        // the whole list is offered, whatever this PC's monitor is: each size is picked by its own press where it is shown
        for size in SIZES.into_iter().chain([(640, 480), (800, 600)]) {
            render(&mut f, &art, &s, &mut ui, &[]);
            let name = format!("Screen({}, {})", size.0, size.1);
            if ui.organiser.as_ref().unwrap().button_list().iter().any(|b| b.contains(&name)) {
                press(&mut s, &mut ui, &name);
                assert_eq!(ui.organiser.as_mut().unwrap().take_screen(), Some(size));
                assert_eq!(ui.organiser.as_mut().unwrap().take_screen(), None);
            }
            resize_views(&mut s, &mut ui, &art, size);
            f = Frame::new(size.0, size.1);
            render(&mut f, &art, &s, &mut ui, &[]);
            frame = size;
            let v = &ui.view;
            assert_eq!((v.x, v.y, v.w, v.h), map_client(&art, Kind::Plan, size), "{size:?}");
            let (st, fresh) = (ui.street.as_ref().unwrap(), street_view(&g, &art, &s, size.0, size.1).unwrap());
            assert_eq!((st.at, st.size, st.pct, st.view.w, st.view.h), (fresh.at, fresh.size, fresh.pct, fresh.view.w, fresh.view.h), "{size:?}");
            let (cx, cy) = st.view.centre();
            assert!((cx - 60 * 96).abs() < 200 && (cy - 50 * 96).abs() < 200, "{size:?}: the street is at {cx},{cy}");
            let r = ui.roof.as_ref().unwrap();
            assert_eq!((r.x, r.y, r.w, r.h), map_client(&art, Kind::Rooftop, size), "{size:?}");
            let l = ui.log.geom().unwrap();
            assert!(l.x >= 0 && l.x + l.w <= size.0 && l.y + l.h <= size.1, "{size:?}: the log is at {l:?}");
            assert_eq!(ui.clock.screen, size);
            assert_eq!(ui.persons.list[0].id, id);
        }
        assert_eq!(frame, (800, 600));
        assert!(crate::save_out::file_bytes(&mut s).unwrap() == before, "the game changed");
    }
}
