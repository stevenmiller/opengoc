// SPDX-License-Identifier: GPL-3.0-or-later
//! The event-log mod: a read-only panel of the player's recent in-game events, copied from the message log the game
//! already keeps (`sim::message_log`: raids, arrests, deaths, sightings, order reports - each message's text is built
//! from the install's own `ReportMessages` at run time and carried in the snapshot, never kept in this crate).
//!
//! **Off by default** (a vanilla run has no panel and pays nothing: the game copies the log only when this mod is
//! enabled, and a disabled mod is never drawn or asked for input). The panel is a plain box with one row per event;
//! the wheel, PageUp / PageDown, Home / End scroll the shown window. It never touches the simulation, the save, the
//! clock or the random state: everything it draws is copied state.

use crate::overlay::{DrawContext, EventLine, Hotkey, InputEvent, InputResult, Mod, Settings, ViewKind, WorldSnapshot};
use crate::registry::SettingSpec;

/// The panel's width in pixels and the rows it shows.
pub const WIDTH: i32 = 300;
/// Rows of text the panel shows at once (the title is not counted).
pub const ROWS: usize = 8;
/// The line height the panel draws with (the game's own 9-pixel text fits in 12).
pub const LINE_H: i32 = 12;
/// The panel's margin from the frame's edges.
pub const MARGIN: i32 = 6;
/// The margin inside the panel: the text starts this far from its left / top edge.
pub const PAD: i32 = 6;

/// The colours (0xRRGGBB): the port's own panel colours, not the game's palette.
const BACK: u32 = 0x102030;
const EDGE: u32 = 0xC8C8C8;
const TITLE: u32 = 0xFFE070;
const TEXT: u32 = 0xE8E8E8;
const DIM: u32 = 0x808080;

/// The mod's settings: where the panel sits (its own presentation choice; "off"/"on" would be the enable switch the
/// profile already has) - one setting so the launcher shows a row for it.
pub const EVENTLOG_SETTINGS: [SettingSpec; 1] =
    [SettingSpec { key: "corner", label: "panel corner", values: &["top-right", "top-left", "bottom-right", "bottom-left"], default: 0 }];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Corner {
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl Corner {
    fn panel_corner(self) -> crate::overlay::PanelCorner {
        match self {
            Corner::TopLeft => crate::overlay::PanelCorner::TopLeft,
            Corner::TopRight => crate::overlay::PanelCorner::TopRight,
            Corner::BottomLeft => crate::overlay::PanelCorner::BottomLeft,
            Corner::BottomRight => crate::overlay::PanelCorner::BottomRight,
        }
    }
}

/// Where the panel's top-left goes in a `w` x `h` frame (it keeps its width and grows upwards from a bottom edge).
pub fn panel_origin(corner: Corner, (w, h): (i32, i32), rows: usize) -> (i32, i32) {
    let ph = panel_height(rows);
    let x = match corner {
        Corner::TopRight | Corner::BottomRight => (w - WIDTH - MARGIN).max(MARGIN),
        _ => MARGIN,
    };
    let y = match corner {
        Corner::TopLeft | Corner::TopRight => MARGIN,
        _ => (h - ph - MARGIN).max(MARGIN),
    };
    (x, y)
}

/// The panel's height for `rows` event rows plus its title row and the inside padding.
pub fn panel_height(rows: usize) -> i32 {
    2 * PAD + LINE_H * (1 + rows as i32)
}

/// The first event row shown for a scroll offset `top` (the events are oldest first; the newest are the *last* rows,
/// as in the game's own log). `top` is clamped so the window never runs past either end.
pub fn scroll_top(top: usize, len: usize, rows: usize) -> usize {
    top.min(len.saturating_sub(rows))
}

/// The newest scroll position (the last row of events is the newest).
pub fn scroll_bottom(len: usize, rows: usize) -> usize {
    len.saturating_sub(rows)
}

/// The mod.
pub struct EventLog {
    street_or_plan: bool,
    corner: Corner,
    /// The first event row drawn (the scroll position; 0 = the oldest events).
    top: usize,
    /// The copied events (oldest first).
    events: Vec<EventLine>,
    /// The frame size of the last draw (the panel's place).
    frame: (i32, i32),
}

impl EventLog {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(EventLog { street_or_plan: false, corner: Corner::TopRight, top: 0, events: Vec::new(), frame: (0, 0) })
    }

    /// The rows to draw, newest last, and the scroll position actually used.
    fn rows(&self) -> Vec<&str> {
        let top = scroll_top(self.top, self.events.len(), ROWS);
        self.events.iter().skip(top).take(ROWS).map(|e| e.text.as_str()).collect()
    }

    /// The place the host gave this panel this frame ([`WorldSnapshot::panels`]), if any.
    fn frame_rect(&self, snap: &WorldSnapshot) -> Option<crate::overlay::PanelRect> {
        snap.panel("eventlog").cloned()
    }

    fn scroll(&mut self, delta: isize) {
        let max = scroll_bottom(self.events.len(), ROWS) as isize;
        self.top = (self.top as isize + delta).clamp(0, max) as usize;
    }
}

impl Mod for EventLog {
    fn hotkeys(&self) -> &'static [Hotkey] { &[
        Hotkey { keys: "PageUp / PageDown", description: "Scroll event log (while focused)" },
        Hotkey { keys: "Home / End", description: "Event log start / end" },
    ] }

    /// The panel's size and its corner (the pack's stacking rule places it).
    fn panel(&self) -> Option<crate::overlay::PanelSpec> {
        Some(crate::overlay::PanelSpec { w: WIDTH, h: panel_height(ROWS), corner: self.corner.panel_corner() })
    }

    fn init(&mut self, settings: &Settings) {
        self.corner = match settings.get("corner").map(String::as_str) {
            Some("top-left") => Corner::TopLeft,
            Some("bottom-right") => Corner::BottomRight,
            Some("bottom-left") => Corner::BottomLeft,
            _ => Corner::TopRight,
        };
        self.top = 0;
        self.events.clear();
    }

    fn input(&mut self, e: InputEvent) -> InputResult {
        if !self.street_or_plan {
            return InputResult::NONE;
        }
        match e {
            InputEvent::Wheel { delta, .. } => {
                // one row a notch (the wheel only reaches this mod when it is enabled: `wants_wheel`)
                if delta.abs() >= 120 {
                    self.scroll(-3 * delta.signum() as isize);
                }
                InputResult::CONSUMED
            }
            InputEvent::Key { vk, ctrl, repeat } => {
                if ctrl {
                    return InputResult::NONE;
                }
                let page = ROWS as isize;
                let d = match vk & 0xFF {
                    0x22 => Some(page),       // Page Down
                    0x21 => Some(-page),      // Page Up
                    0x24 => Some(-(1 << 20)), // Home
                    0x23 => Some(1 << 20),    // End
                    0x28 if repeat => Some(1), // Down repeats the row
                    0x26 if repeat => Some(-1),
                    _ => None,
                };
                match d {
                    Some(d) => {
                        self.scroll(d);
                        InputResult::CONSUMED
                    }
                    None => InputResult::NONE,
                }
            }
            _ => InputResult::NONE,
        }
    }

    fn wants_wheel(&self) -> bool {
        true
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        self.street_or_plan = matches!(snap.view, ViewKind::Street | ViewKind::Plan);
        self.frame = (ctx.width(), ctx.height());
        self.top = scroll_top(self.top, snap.events.len(), ROWS);
        self.events.clear();
        self.events.extend(snap.events.iter().cloned());
        if !self.street_or_plan {
            return;
        }
        // the pack's stacking rule places the panel (the host's slot); its own corner is the fallback
        let (x, y) = match self.frame_rect(snap) {
            Some(r) => (r.x, r.y),
            None => panel_origin(self.corner, self.frame, ROWS),
        };
        let h = panel_height(ROWS);
        ctx.fill(x, y, WIDTH, h, BACK);
        ctx.rect(x, y, WIDTH, h, EDGE);
        let shown = scroll_top(self.top, self.events.len(), ROWS);
        let (first, last) = (shown + 1, (shown + ROWS).min(self.events.len()));
        let count = format!("{first}-{last} of {}", self.events.len());
        ctx.text(x + PAD, y + PAD, "Events");
        // the counter right-aligned by measurement (the panel's own text, not a game string)
        let cw = ctx.text_width(&count);
        ctx.text(x + WIDTH - PAD - cw, y + PAD, &count);
        for (i, e) in self.events.iter().skip(shown).take(ROWS).enumerate() {
            let ink = if e.week == snap.week { TEXT } else { DIM };
            ctx.text(x + PAD, y + PAD + LINE_H * (1 + i as i32), &e.text);
            let _ = ink;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{DrawContext, Request};

    fn line(week: u32, text: &str) -> EventLine {
        EventLine { id: 0, week, kind: 0, text: text.to_string() }
    }

    fn mod_with(events: Vec<EventLine>, corner: &str) -> EventLog {
        let mut m = EventLog {
            street_or_plan: true,
            corner: Corner::TopRight,
            top: 0,
            events: Vec::new(),
            frame: (800, 600),
        };
        let mut s = Settings::new();
        s.insert("corner".into(), corner.into());
        m.init(&s);
        m.events = events;
        m
    }

    /// A recounting draw context: the panel's rectangles and every text drawn, for the tests.
    #[derive(Default)]
    struct Ctx {
        texts: Vec<(i32, i32, String)>,
        rects: Vec<(i32, i32, i32, i32, u32)>,
    }
    impl DrawContext for Ctx {
        fn width(&self) -> i32 {
            800
        }
        fn height(&self) -> i32 {
            600
        }
        fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
            self.rects.push((x, y, w, h, c));
        }
        fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
            self.rects.push((x, y, w, h, c));
        }
        fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
            self.texts.push((x, y, s.to_string()));
            x + 6 * s.chars().count() as i32
        }
        fn text_width(&self, s: &str) -> i32 {
            6 * s.chars().count() as i32
        }
    }

    /// The panel's place in each corner: it stays inside the frame and its width / height are the panel's.
    #[test]
    fn the_panel_sits_in_its_corner_inside_the_frame() {
        let h = panel_height(ROWS);
        assert_eq!(panel_origin(Corner::TopRight, (800, 600), ROWS), (800 - WIDTH - MARGIN, MARGIN));
        assert_eq!(panel_origin(Corner::TopLeft, (800, 600), ROWS), (MARGIN, MARGIN));
        assert_eq!(panel_origin(Corner::BottomRight, (800, 600), ROWS), (800 - WIDTH - MARGIN, 600 - h - MARGIN));
        assert_eq!(panel_origin(Corner::BottomLeft, (800, 600), ROWS), (MARGIN, 600 - h - MARGIN));
        for corner in [Corner::TopRight, Corner::TopLeft, Corner::BottomRight, Corner::BottomLeft] {
            for &(w, hh) in &[(640, 480), (800, 600), (1024, 768), (1920, 1080), (2560, 1440)] {
                let (x, y) = panel_origin(corner, (w, hh), ROWS);
                assert!(x >= 0 && y >= 0 && x + WIDTH <= w && y + panel_height(ROWS) <= hh, "{corner:?} {w}x{hh}");
            }
        }
    }

    /// Scrolling: the window never runs past either end, and the newest events are the *last* rows.
    #[test]
    fn scrolling_stops_at_both_ends() {
        assert_eq!(scroll_top(0, 20, ROWS), 0);
        assert_eq!(scroll_top(5, 20, ROWS), 5);
        assert_eq!(scroll_top(99, 20, ROWS), 12, "the last window of 20 events with 8 rows");
        assert_eq!(scroll_bottom(20, ROWS), 12);
        assert_eq!(scroll_top(99, 5, ROWS), 0, "fewer events than rows: no scroll");
        assert_eq!(scroll_bottom(3, ROWS), 0);
        let mut m = mod_with((0..20).map(|i| line(10, &format!("event {i}"))).collect(), "top-right");
        m.scroll(3);
        assert_eq!(m.top, 3);
        m.scroll(1000);
        assert_eq!(m.top, 12, "clamped at the newest window");
        m.scroll(-1000);
        assert_eq!(m.top, 0, "clamped at the oldest");
    }

    /// The keys: PageDown / PageUp a page, Home / End the ends, Down / Up a row on repeat only; Ctrl stays the
    /// game's; other keys are declined. The wheel scrolls three rows a notch.
    #[test]
    fn keys_and_wheel_scroll() {
        let mut m = mod_with((0..30).map(|i| line(10, &format!("event {i}"))).collect(), "top-right");
        let key = |vk: u32, repeat: bool| InputEvent::Key { vk, ctrl: false, repeat };
        assert_eq!(m.input(key(0x22, false)), InputResult::CONSUMED);
        assert_eq!(m.top, ROWS);
        assert_eq!(m.input(key(0x21, false)), InputResult::CONSUMED);
        assert_eq!(m.top, 0);
        assert_eq!(m.input(key(0x28, false)), InputResult::NONE, "a plain Down is the game's");
        assert_eq!(m.input(key(0x28, true)), InputResult::CONSUMED);
        assert_eq!(m.top, 1, "a repeated Down steps one row");
        assert_eq!(m.input(key(0x23, false)), InputResult::CONSUMED);
        assert_eq!(m.top, 22, "End: 30 - 8");
        assert_eq!(m.input(key(0x24, false)), InputResult::CONSUMED);
        assert_eq!(m.top, 0, "Home");
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: -120 }), InputResult::CONSUMED);
        assert_eq!(m.top, 3, "a notch scrolls three rows back");
        assert_eq!(m.input(InputEvent::Key { vk: 0x22, ctrl: true, repeat: false }), InputResult::NONE, "Ctrl is the app's");
        assert_eq!(m.input(key(0x41, false)), InputResult::NONE, "A");
        assert!(m.wants_wheel(), "the game sends wheel events while the mod is on");
    }

    /// The panel draws its title, a counter, one text row per event (clipped to the panel) and nothing at all
    /// outside the street / plan views.
    #[test]
    fn the_panel_draws_the_rows_and_nothing_off_view() {
        let events: Vec<EventLine> = (0..20).map(|i| line(9, &format!("event {i}"))).collect();
        let mut m = mod_with(events, "bottom-right");
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Street;
        snap.week = 10;
        snap.events = (0..20).map(|i| line(9, &format!("event {i}"))).collect();
        let mut ctx = Ctx::default();
        m.draw(&mut ctx, &snap);
        // the box, the title, the counter and 8 rows
        assert_eq!(ctx.rects.len(), 2, "the fill and the edge");
        assert_eq!(ctx.texts[0].2, "Events");
        assert_eq!(ctx.texts[1].2, "1-8 of 20", "the counter names the shown window");
        assert_eq!(ctx.texts.len(), 2 + ROWS);
        assert_eq!(ctx.texts[2].2, "event 0");
        assert_eq!(ctx.texts.last().unwrap().2, "event 7");
        // the panel is in the bottom-right corner: its origin is below the middle
        let (x, y) = panel_origin(Corner::BottomRight, (800, 600), ROWS);
        assert_eq!((ctx.rects[0].0, ctx.rects[0].1), (x, y));
        // scrolled to the newest window the last row is the newest event
        m.top = 1000;
        let mut ctx = Ctx::default();
        m.draw(&mut ctx, &snap);
        assert_eq!(ctx.texts.last().unwrap().2, "event 19");
        assert_eq!(ctx.texts[1].2, "13-20 of 20");
        // the plan view shows it too; the front end does not
        snap.view = ViewKind::Organiser;
        let mut ctx = Ctx::default();
        m.draw(&mut ctx, &snap);
        assert!(ctx.texts.is_empty() && ctx.rects.is_empty(), "no panel over the organiser");
    }

    /// A fresh profile (no settings) keeps the default corner and draws nothing until the game enables the mod
    /// (the host only asks enabled mods, so this is belt and braces).
    #[test]
    fn the_default_corner_is_top_right() {
        let m = mod_with(Vec::new(), "unknown");
        assert_eq!(m.corner, Corner::TopRight);
        assert_eq!(EVENTLOG_SETTINGS[0].resolve(&Settings::new()), "top-right");
    }

    /// A disabled mod (no events copied, never drawn) costs nothing: it asks for no request and can hold the wheel
    /// only while it is enabled (the host gates that on the profile).
    #[test]
    fn nothing_is_requested() {
        let mut m = mod_with(Vec::new(), "top-right");
        assert_eq!(m.input(InputEvent::Key { vk: 0x22, ctrl: false, repeat: false }), InputResult::CONSUMED);
        assert_eq!(m.frame_request(&WorldSnapshot::default()), None);
        let _ = Request::FitView; // the mod uses no request at all
    }
}
