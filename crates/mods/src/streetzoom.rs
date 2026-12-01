// SPDX-License-Identifier: GPL-3.0-or-later
//! The street-zoom mod: the mouse wheel zooms the street view about the pointer, through the game's own
//! zoom code path (the same path the Fan edition's F9 / wheel use; see `game::street_ui::Street::zoom_at`
//! and docs/mods-design.md).
//!
//! The original-rules edition (the default) has no street zoom at all: `game::edition::street_zoom`
//! returns 1x for it, F9 does not act in its street view and it is given no wheel events. So this is the
//! one mod that adds a view control rather than showing carried data, and it is off by default: a vanilla
//! run has no wheel, no zoom and no change. It only ever asks for the app's existing `ZoomIn` / `ZoomOut`
//! requests; the app decides whether the view can take them and anchors them under the pointer. The mod
//! never touches the sim, the save, the clock or the random state.

use crate::overlay::{Hotkey, InputEvent, InputResult, Mod, Request, Settings, ViewKind, WorldSnapshot};
use crate::registry::SettingSpec;

/// Wheel units of one notch (the platform reports 120 a notch; finer wheels accumulate).
const NOTCH: i32 = 120;

/// The street-zoom mod.
pub struct StreetZoom {
    /// Wheel units not yet turned into a notch.
    acc: i32,
    /// Whether the last drawn view was the street view (its keys act only there).
    street: bool,
    /// The current view zoom, copied on draw and restored from this mod's profile when saved.
    zoom_q: i32,
    writes: Vec<(String, String)>,
}

/// The fractional zoom scaler follows the existing smooth default; integer zooms are unchanged.
pub const STREETZOOM_SETTINGS: [SettingSpec; 1] = [SettingSpec {
    key: "smooth_scale",
    label: "fractional zoom scaling",
    values: &["sharp", "smooth"],
    default: 1,
}];

const ZOOM_STEPS: [i32; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 10, 12];

fn zoom_step(q: i32, dir: i32) -> i32 {
    let i = ZOOM_STEPS.iter().position(|&step| step >= q).unwrap_or(ZOOM_STEPS.len() - 1) as i32;
    let i = if dir > 0 && ZOOM_STEPS[i as usize] > q { i - 1 } else { i };
    ZOOM_STEPS[(i + dir).clamp(0, ZOOM_STEPS.len() as i32 - 1) as usize]
}

impl StreetZoom {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(StreetZoom { acc: 0, street: false, zoom_q: 4, writes: Vec::new() })
    }
}

impl Mod for StreetZoom {
    fn hotkeys(&self) -> &'static [Hotkey] { &[
        Hotkey { keys: "+ / keypad +", description: "Street zoom in" },
        Hotkey { keys: "- / keypad -", description: "Street zoom out" },
        Hotkey { keys: "Home", description: "Reset Street zoom" },
    ] }

    fn init(&mut self, settings: &Settings) {
        self.acc = 0;
        self.street = false;
        self.zoom_q = settings
            .get("zoom")
            .and_then(|q| q.parse::<i32>().ok())
            .filter(|q| ZOOM_STEPS.contains(q))
            .unwrap_or(4);
        self.writes.clear();
    }

    fn input(&mut self, e: InputEvent) -> InputResult {
        let InputEvent::Wheel { delta, .. } = e else {
            // The keys: `+` / `-` step, Home resets, one step a press, only while the street view is shown and
            // without Ctrl (the app's own keys stay reachable). They exist because the owner asked for keys as
            // well as the wheel; with the mod off, `+` / `-` are the clock's speed keys as before.
            let InputEvent::Key { vk, ctrl, repeat } = e else { return InputResult::NONE };
            if ctrl || repeat || !self.street {
                return InputResult::NONE;
            }
            return match vk & 0xFFFF {
                0xBB | 0x6B => self.step(1),
                0xBD | 0x6D => self.step(-1),
                0x24 => self.set_zoom(4, Request::FitView),
                _ => InputResult::NONE,
            };
        };
        self.acc += delta;
        if self.acc >= NOTCH {
            // One event asks for one step and the rest of a big turn is dropped: a leftover notch used to
            // eat the next turn of the wheel in the other direction (the owner's "zoom stops working").
            self.acc = 0;
            return self.step(1);
        }
        if self.acc <= -NOTCH {
            self.acc = 0;
            return self.step(-1);
        }
        InputResult::CONSUMED
    }

    fn wants_wheel(&self) -> bool {
        true
    }

    fn draw(&mut self, _ctx: &mut dyn crate::overlay::DrawContext, snap: &WorldSnapshot) {
        self.street = snap.view == ViewKind::Street;
        if let Some(cam) = snap.street.filter(|_| self.street) {
            self.zoom_q = cam.zoom_quarters;
        }
    }

    fn settings_writes(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.writes)
    }
}

impl StreetZoom {
    fn step(&mut self, dir: i32) -> InputResult {
        let q = zoom_step(self.zoom_q, dir);
        self.set_zoom(q, if dir > 0 { Request::ZoomIn } else { Request::ZoomOut })
    }

    fn set_zoom(&mut self, q: i32, request: Request) -> InputResult {
        if q != self.zoom_q {
            self.zoom_q = q;
            self.writes.push(("zoom".to_string(), q.to_string()));
        }
        InputResult::request(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_notch_one_request() {
        let mut m = StreetZoom { acc: 0, street: true, zoom_q: 4, writes: Vec::new() };
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: 120 }), InputResult::request(Request::ZoomIn));
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: -120 }), InputResult::request(Request::ZoomOut));
        // A fine wheel adds up; below a notch the mod still takes the event (the game must not scroll).
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: 60 }), InputResult::CONSUMED);
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: 60 }), InputResult::request(Request::ZoomIn));
        // Other events are declined.
        assert_eq!(m.input(InputEvent::Key { vk: 0x41, ctrl: false, repeat: false }), InputResult::NONE);
    }

    /// The owner's report ("after one zoom in and one zoom out the zoom stops working"): every turn in the
    /// other direction after a request must still ask for a step, also when one event carries more than a
    /// notch (a fast wheel), which used to leave a full notch in the accumulator and eat the next turn.
    #[test]
    fn the_wheel_keeps_asking_for_a_step_in_every_direction() {
        let mut m = StreetZoom { acc: 0, street: true, zoom_q: 4, writes: Vec::new() };
        let mut asked = Vec::new();
        for d in [120, -120, 120, 120, -120, 120, -120, -120, 1, -1, 240, -120, 240, -240] {
            if let Some(r) = m.input(InputEvent::Wheel { x: 0, y: 0, delta: d }).request {
                asked.push(r);
            }
        }
        use Request::{ZoomIn, ZoomOut};
        assert_eq!(
            asked,
            vec![ZoomIn, ZoomOut, ZoomIn, ZoomIn, ZoomOut, ZoomIn, ZoomOut, ZoomOut, ZoomIn, ZoomOut, ZoomIn, ZoomOut],
            "a multi-notch turn asks once and must not leave a notch behind"
        );
        assert_eq!(m.acc, 0, "fine turns below a notch are kept, whole ones are not");
    }

    #[test]
    fn the_keys_step_and_reset_in_the_street_view_only() {
        let mut m = StreetZoom { acc: 0, street: false, zoom_q: 4, writes: Vec::new() };
        let key = |vk: u32| InputEvent::Key { vk, ctrl: false, repeat: false };
        assert_eq!(m.input(key(0xBB)), InputResult::NONE, "not in the street view: the clock's keys stay the clock's");
        m.street = true;
        assert_eq!(m.input(key(0xBB)), InputResult::request(Request::ZoomIn));
        assert_eq!(m.input(key(0x6B)), InputResult::request(Request::ZoomIn));
        assert_eq!(m.input(key(0xBD)), InputResult::request(Request::ZoomOut));
        assert_eq!(m.input(key(0x6D)), InputResult::request(Request::ZoomOut));
        assert_eq!(m.input(key(0x24)), InputResult::request(Request::FitView));
        assert_eq!(m.input(InputEvent::Key { vk: 0xBB, ctrl: true, repeat: false }), InputResult::NONE, "Ctrl is the app's");
        assert_eq!(m.input(InputEvent::Key { vk: 0xBB, ctrl: false, repeat: true }), InputResult::NONE, "a held key steps once");
        assert_eq!(m.input(key(0x41)), InputResult::NONE);
        // The drawn view decides where the keys act: after a Plan frame they are declined again.
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Plan;
        struct Ctx;
        impl crate::overlay::DrawContext for Ctx {
            fn width(&self) -> i32 { 800 }
            fn height(&self) -> i32 { 600 }
            fn fill(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _c: u32) {}
            fn rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _c: u32) {}
            fn text(&mut self, x: i32, _y: i32, _s: &str) -> i32 { x }
            fn text_width(&self, _s: &str) -> i32 { 0 }
        }
        let mut ctx = Ctx;
        m.draw(&mut ctx, &snap);
        assert_eq!(m.input(key(0xBB)), InputResult::NONE, "the plan view keeps its own keys");
    }

    #[test]
    fn fifty_in_out_zoom_cycles_never_lose_a_wheel_request() {
        let mut m = StreetZoom { acc: 0, street: true, zoom_q: 4, writes: Vec::new() };
        for cycle in 0..50 {
            let incoming = m.input(InputEvent::Wheel { x: 300, y: 300, delta: 120 });
            assert_eq!(incoming.request, Some(Request::ZoomIn), "cycle {cycle}: zoom in request");
            let outgoing = m.input(InputEvent::Wheel { x: 300, y: 300, delta: -120 });
            assert_eq!(outgoing.request, Some(Request::ZoomOut), "cycle {cycle}: zoom out request");
            assert_eq!(m.acc, 0, "cycle {cycle}: no stale wheel turn remains");
        }
    }

    #[test]
    fn smooth_fractional_scaling_defaults_on_and_can_be_disabled() {
        let mut settings = Settings::new();
        assert_eq!(STREETZOOM_SETTINGS[0].resolve(&settings), "smooth", "matches the display smooth default");
        settings.insert("smooth_scale".into(), "sharp".into());
        assert_eq!(STREETZOOM_SETTINGS[0].resolve(&settings), "sharp");
        settings.insert("smooth_scale".into(), "unknown".into());
        assert_eq!(STREETZOOM_SETTINGS[0].resolve(&settings), "smooth", "unknown choices use the declared default");
    }

    #[test]
    fn wheel_and_keys_persist_the_selected_zoom() {
        let mut m = StreetZoom { acc: 0, street: true, zoom_q: 4, writes: Vec::new() };
        assert_eq!(m.input(InputEvent::Wheel { x: 230, y: 150, delta: 120 }), InputResult::request(Request::ZoomIn));
        assert_eq!(m.settings_writes(), vec![("zoom".to_string(), "5".to_string())]);
        assert_eq!(m.input(InputEvent::Key { vk: 0xBB, ctrl: false, repeat: false }), InputResult::request(Request::ZoomIn));
        assert_eq!(m.settings_writes(), vec![("zoom".to_string(), "6".to_string())]);
        assert_eq!(m.input(InputEvent::Key { vk: 0x24, ctrl: false, repeat: false }), InputResult::request(Request::FitView));
        assert_eq!(m.settings_writes(), vec![("zoom".to_string(), "4".to_string())]);
        let settings: Settings = m.settings_writes().into_iter().collect();
        let mut restored = StreetZoom { acc: 0, street: false, zoom_q: 4, writes: Vec::new() };
        restored.init(&settings);
        assert_eq!(restored.zoom_q, 4);
        let saved: Settings = [("zoom".to_string(), "10".to_string())].into_iter().collect();
        restored.init(&saved);
        assert_eq!(restored.zoom_q, 10, "stored zoom is restored only from a declared level");
    }

    #[test]
    fn it_asks_for_the_wheel() {
        assert!(StreetZoom::new_boxed().wants_wheel());
        assert!(!StreetZoom::new_boxed().is_modal());
    }
}
