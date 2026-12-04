// SPDX-License-Identifier: GPL-3.0-or-later
//! The street camera mod: edge scrolling, WASD / arrow keys, middle-button drag and a mouse-wheel mode for the
//! street view's camera - **all off by default**, so a vanilla run keeps the original's controls exactly (the
//! original pans only on the right-button drag and its own keys; see `game::street_ui::Street::right_drag`).
//!
//! Like the street-zoom mod it only asks for a view-only command: [`Request::PanCamera`], a camera move in map
//! pixels that the host applies through the street view's own scroll path (`Street::scroll`, which clamps the
//! camera's centre to the map and rounds x to a multiple of 4). The mod never touches the sim, the save, the clock or
//! the random state, and the requests it declines cost the host nothing: the game asks only the enabled mods.
//!
//! The pan rules live in pure functions ([`key_pan`], [`edge_pan`], [`clamp_pan`], [`wheel_pan`]) so they are
//! unit tested without a window: the map clamp mirrors `StreetView::clamp`'s rule (the *centre* stays on the map).

use crate::overlay::{Hotkey, InputEvent, InputResult, Mod, Request, Settings, ViewKind, WorldSnapshot};
use crate::registry::SettingSpec;

/// Map pixels a key press, an edge frame or a wheel notch moves the camera by (the street scroll is in map
/// pixels; the original's right drag moves whole mouse pixels and rounds x to a multiple of 4).
pub const STEP: i32 = 8;
/// The band at the client's sides (client pixels) where edge scrolling starts.
pub const EDGE: i32 = 12;
/// Wheel units of one notch (the platform reports 120 a notch).
const NOTCH: i32 = 120;

/// The mod's settings: every switch's default is the first value ("off"), so the mod does nothing until the player
/// turns it on in the launcher or the in-game manager.
pub const CAMERA_SETTINGS: [SettingSpec; 4] = [
    SettingSpec { key: "edge_scroll", label: "edge scrolling", values: &["off", "on"], default: 0 },
    SettingSpec { key: "keys", label: "WASD / arrow keys", values: &["off", "on"], default: 0 },
    SettingSpec { key: "middle_drag", label: "middle-button drag", values: &["off", "on"], default: 0 },
    SettingSpec { key: "wheel", label: "mouse wheel", values: &["off", "zoom", "scroll"], default: 0 },
];

/// What the wheel does while the street view is shown: nothing (the zoom mod or the edition keeps it), a
/// horizontal camera move, or a vertical one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wheel {
    Off,
    ScrollX,
    ScrollY,
}

/// The camera move a key asks for (WASD and the arrow keys), or `None` for any other key.
pub fn key_pan(vk: u32) -> Option<(i32, i32)> {
    match vk & 0xFF {
        0x57 | 0x26 => Some((0, -STEP)), // W, Up
        0x53 | 0x28 => Some((0, STEP)),  // S, Down
        0x41 | 0x25 => Some((-STEP, 0)), // A, Left
        0x44 | 0x27 => Some((STEP, 0)),  // D, Right
        _ => None,
    }
}

/// The pan one frame of edge scrolling asks for while the pointer is inside the client and within `edge` pixels of
/// a side (also both at once in a corner); `None` away from the edges and outside the client (a dragged pointer
/// outside the window must not scroll).
pub fn edge_pan(pointer: (i32, i32), client: (i32, i32), edge: i32) -> Option<(i32, i32)> {
    let (x, y) = pointer;
    let (w, h) = client;
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x >= w || y >= h || edge <= 0 {
        return None;
    }
    let mut d = (0, 0);
    if x < edge {
        d.0 = -STEP;
    } else if x >= w - edge {
        d.0 = STEP;
    }
    if y < edge {
        d.1 = -STEP;
    } else if y >= h - edge {
        d.1 = STEP;
    }
    (d != (0, 0)).then_some(d)
}

/// The camera move the wheel asks for in a wheel mode; `None` for `off` and for turns below a notch.
pub fn wheel_pan(mode: Wheel, delta: i32) -> Option<(i32, i32)> {
    if delta.abs() < NOTCH {
        return None;
    }
    match mode {
        Wheel::Off => None,
        Wheel::ScrollX => Some((STEP * delta.signum(), 0)),
        Wheel::ScrollY => Some((0, STEP * delta.signum())),
    }
}

/// The delta a request may carry: the camera's *centre* (`centre` map pixels) stays on the map
/// (`0..=map`), the same rule `StreetView::clamp` applies (so the mod never asks for a move the host would cut).
pub fn clamp_pan(centre: (i32, i32), delta: (i32, i32), map: (i32, i32)) -> (i32, i32) {
    let c = ((centre.0 + delta.0).clamp(0, map.0), (centre.1 + delta.1).clamp(0, map.1));
    (c.0 - centre.0, c.1 - centre.1)
}

/// The street camera mod.
pub struct StreetCam {
    street: bool,
    /// The pointer in street-client pixels of the last frame, and the client size (edge scrolling).
    pointer: Option<(i32, i32)>,
    client: (i32, i32),
    /// The camera centre in map pixels and the map's pixel size (the clamp), copied on draw.
    centre: (i32, i32),
    map: (i32, i32),
    /// The middle-button drag anchor (client pixels), while the button is held.
    drag: Option<(i32, i32)>,
    edge: bool,
    keys: bool,
    middle: bool,
    wheel: Wheel,
}

impl StreetCam {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(StreetCam {
            street: false,
            pointer: None,
            client: (0, 0),
            centre: (0, 0),
            map: (0, 0),
            drag: None,
            edge: false,
            keys: false,
            middle: false,
            wheel: Wheel::Off,
        })
    }

    /// The settings of one profile entry (unknown values keep "off").
    fn settings(&mut self, settings: &Settings) {
        let on = |key: &str| settings.get(key).is_some_and(|v| v == "on");
        self.edge = on("edge_scroll");
        self.keys = on("keys");
        self.middle = on("middle_drag");
        // the declared choices are off / zoom / scroll ("scroll" = horizontal, the implementation-owned
        // "scroll_x" / "scroll_y" names the two axes)
        self.wheel = match settings.get("wheel").map(String::as_str) {
            Some("scroll") | Some("scroll_x") | Some("x") => Wheel::ScrollX,
            Some("scroll_y") | Some("y") => Wheel::ScrollY,
            _ => Wheel::Off,
        };
    }

    /// A pan request, clamped to the map when its size is known (the host clamps anyway).
    fn pan(&self, delta: (i32, i32)) -> InputResult {
        let d = if self.map.0 > 0 && self.map.1 > 0 { clamp_pan(self.centre, delta, self.map) } else { delta };
        if d == (0, 0) {
            InputResult::CONSUMED
        } else {
            InputResult::request(Request::PanCamera { dx: d.0, dy: d.1 })
        }
    }
}

impl Mod for StreetCam {
    fn hotkeys(&self) -> &'static [Hotkey] { &[
        Hotkey { keys: "WASD / arrows", description: "Pan (keys setting on)" },
    ] }

    fn init(&mut self, settings: &Settings) {
        self.settings(settings);
        self.drag = None;
    }

    fn input(&mut self, e: InputEvent) -> InputResult {
        if !self.street {
            // outside the street view every control stays the game's (and the mod's own state is dropped)
            self.drag = None;
            return InputResult::NONE;
        }
        match e {
            InputEvent::Key { vk, ctrl, repeat } => {
                if !self.keys || ctrl {
                    return InputResult::NONE;
                }
                match key_pan(vk) {
                    // a held key pans on every repeat (the app's own use of the key is not blocked while off)
                    Some(d) if repeat || !repeat => self.pan(d),
                    _ => InputResult::NONE,
                }
            }
            InputEvent::MiddleDrag { x, y, held } => {
                if !self.middle {
                    return InputResult::NONE;
                }
                match (held, self.drag) {
                    (true, None) => {
                        self.drag = Some((x, y));
                        InputResult::CONSUMED
                    }
                    (true, Some((px, py))) => {
                        let d = (x - px, y - py);
                        self.drag = Some((x, y));
                        self.pan(d)
                    }
                    (false, _) => {
                        self.drag = None;
                        InputResult::CONSUMED
                    }
                }
            }
            InputEvent::Wheel { delta, .. } => match wheel_pan(self.wheel, delta) {
                Some(d) => self.pan(d),
                None => InputResult::NONE,
            },
            _ => InputResult::NONE,
        }
    }

    /// Edge scrolling is the one control that needs the pointer every frame: the host calls this after the frame's
    /// draw, and only for the mods that are enabled.
    fn frame_request(&mut self, snap: &WorldSnapshot) -> Option<Request> {
        if !self.edge || !self.street {
            return None;
        }
        let p = snap.street.and_then(|c| c.pointer)?;
        let d = edge_pan(p, self.client, EDGE)?;
        let d = if self.map.0 > 0 && self.map.1 > 0 { clamp_pan(self.centre, d, self.map) } else { d };
        (d != (0, 0)).then_some(Request::PanCamera { dx: d.0, dy: d.1 })
    }

    fn wants_wheel(&self) -> bool {
        self.wheel != Wheel::Off
    }

    fn draw(&mut self, _ctx: &mut dyn crate::overlay::DrawContext, snap: &WorldSnapshot) {
        self.street = snap.view == ViewKind::Street;
        self.pointer = snap.street.and_then(|c| c.pointer);
        self.client = snap.street.map_or((0, 0), |c| c.client);
        if let Some(c) = snap.street {
            self.centre = (c.centre_tile.0 * 0x60, c.centre_tile.1 * 0x60);
        }
        // the map's pixel size from the copied tile grid (0 tiles, e.g. when the grid was not built: no clamp here)
        self.map = (snap.tiles.w.max(0) * 0x60, snap.tiles.h.max(0) * 0x60);
        if !self.street {
            self.drag = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::StreetCam as Cam;

    fn mod_with(settings: &[(&str, &str)]) -> StreetCam {
        let mut m = StreetCam {
            street: true,
            pointer: None,
            client: (792, 551),
            centre: (100 * 0x60, 50 * 0x60),
            map: (120 * 0x60, 100 * 0x60),
            drag: None,
            edge: false,
            keys: false,
            middle: false,
            wheel: Wheel::Off,
        };
        let mut s = Settings::new();
        for (k, v) in settings {
            s.insert((*k).into(), (*v).into());
        }
        m.settings(&s);
        m
    }

    fn key(vk: u32) -> InputEvent {
        InputEvent::Key { vk, ctrl: false, repeat: false }
    }

    /// Every control is off until the player turns it on: the default settings make the mod decline everything.
    #[test]
    fn off_by_default_declines_every_control() {
        let mut m = mod_with(&[]);
        assert!(!m.edge && !m.keys && !m.middle && m.wheel == Wheel::Off);
        for e in [key(0x57), key(0x26), InputEvent::MiddleDrag { x: 10, y: 10, held: true }, InputEvent::Wheel { x: 0, y: 0, delta: 120 }] {
            assert_eq!(m.input(e), InputResult::NONE, "{e:?}");
        }
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Street;
        snap.street = Some(Cam { centre_tile: (100, 50), zoom_quarters: 4, pointer: Some((1, 1)), client: (792, 551) });
        m.draw(&mut FakeCtx, &snap);
        assert_eq!(m.frame_request(&snap), None, "no edge scrolling while off");
        assert!(!m.wants_wheel(), "the game keeps the wheel to itself");
    }

    /// The key mapping: WASD and the arrows, one step a press and a step on every repeat of a held key; anything
    /// else (and Ctrl combinations) is the game's.
    #[test]
    fn keys_map_to_a_step_and_repeat() {
        assert_eq!(key_pan(0x57), Some((0, -STEP)));
        assert_eq!(key_pan(0x26), Some((0, -STEP)), "Up");
        assert_eq!(key_pan(0x53), Some((0, STEP)));
        assert_eq!(key_pan(0x28), Some((0, STEP)), "Down");
        assert_eq!(key_pan(0x41), Some((-STEP, 0)));
        assert_eq!(key_pan(0x25), Some((-STEP, 0)), "Left");
        assert_eq!(key_pan(0x44), Some((STEP, 0)));
        assert_eq!(key_pan(0x27), Some((STEP, 0)), "Right");
        assert_eq!(key_pan(0x51), None, "Q");
        let mut m = mod_with(&[("keys", "on")]);
        // a press and a repeat both pan (a held key keeps panning); the event is consumed either way
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Street;
        snap.tiles = crate::overlay::TileGrid { w: 120, h: 100, kind: Vec::new(), street_kind: Vec::new() };
        m.draw(&mut FakeCtx, &snap);
        assert_eq!(m.input(key(0x27)).request, Some(Request::PanCamera { dx: STEP, dy: 0 }));
        assert_eq!(m.input(InputEvent::Key { vk: 0x27, ctrl: false, repeat: true }).request, Some(Request::PanCamera { dx: STEP, dy: 0 }));
        assert_eq!(m.input(InputEvent::Key { vk: 0x27, ctrl: true, repeat: false }), InputResult::NONE, "Ctrl is the app's");
        assert_eq!(m.input(key(0x51)), InputResult::NONE, "Q is not a camera key");
    }

    /// Edge scrolling: the pointer inside one of the four bands asks for a step each frame, in the corners both
    /// axes; away from the edges, outside the client and without the pointer there is no move.
    #[test]
    fn edge_bands_pan_and_nothing_else_does() {
        let client = (792, 551);
        assert_eq!(edge_pan((0, 200), client, EDGE), Some((-STEP, 0)));
        assert_eq!(edge_pan((791, 200), client, EDGE), Some((STEP, 0)));
        assert_eq!(edge_pan((400, 0), client, EDGE), Some((0, -STEP)));
        assert_eq!(edge_pan((400, 550), client, EDGE), Some((0, STEP)));
        assert_eq!(edge_pan((0, 0), client, EDGE), Some((-STEP, -STEP)), "a corner pans both axes");
        assert_eq!(edge_pan((791, 550), client, EDGE), Some((STEP, STEP)));
        assert_eq!(edge_pan((396, 275), client, EDGE), None, "the middle");
        assert_eq!(edge_pan((12, 275), client, EDGE), None, "one past the band");
        assert_eq!(edge_pan((-1, 275), client, EDGE), None, "outside the client");
        assert_eq!(edge_pan((792, 275), client, EDGE), None);
        let mut m = mod_with(&[("edge_scroll", "on")]);
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Street;
        snap.tiles = crate::overlay::TileGrid { w: 120, h: 100, kind: Vec::new(), street_kind: Vec::new() };
        snap.street = Some(Cam { centre_tile: (100, 50), zoom_quarters: 4, pointer: Some((1, 1)), client });
        m.draw(&mut FakeCtx, &snap);
        assert_eq!(m.frame_request(&snap), Some(Request::PanCamera { dx: -STEP, dy: -STEP }));
        snap.street = Some(Cam { centre_tile: (100, 50), zoom_quarters: 4, pointer: Some((396, 275)), client });
        m.draw(&mut FakeCtx, &snap);
        assert_eq!(m.frame_request(&snap), None, "the middle of the view never scrolls");
    }

    /// Middle-button drag: the press anchors, every move asks for the moved distance, the release ends it; the
    /// total of the moves is the drag's whole distance.
    #[test]
    fn middle_drag_pans_by_the_moved_distance() {
        let mut m = mod_with(&[("middle_drag", "on")]);
        assert_eq!(m.input(InputEvent::MiddleDrag { x: 300, y: 200, held: true }), InputResult::CONSUMED);
        let mut sum = (0, 0);
        for (x, y) in [(310, 205), (320, 215), (325, 230)] {
            if let Some(Request::PanCamera { dx, dy }) = m.input(InputEvent::MiddleDrag { x, y, held: true }).request {
                sum.0 += dx;
                sum.1 += dy;
            }
        }
        assert_eq!(sum, (25, 30), "the whole drag");
        assert_eq!(m.input(InputEvent::MiddleDrag { x: 325, y: 230, held: false }), InputResult::CONSUMED);
        assert_eq!(m.input(InputEvent::MiddleDrag { x: 400, y: 400, held: true }), InputResult::CONSUMED, "a new press anchors again");
    }

    /// The wheel modes: off and the zoom mode decline (the zoom mod or the edition keeps the wheel), the two
    /// scroll modes move one step a notch in each direction; a fine wheel (below a notch) asks for nothing.
    #[test]
    fn wheel_modes() {
        assert_eq!(wheel_pan(Wheel::Off, 120), None);
        assert_eq!(wheel_pan(Wheel::ScrollX, 120), Some((STEP, 0)));
        assert_eq!(wheel_pan(Wheel::ScrollX, -120), Some((-STEP, 0)));
        assert_eq!(wheel_pan(Wheel::ScrollY, 240), Some((0, STEP)));
        assert_eq!(wheel_pan(Wheel::ScrollX, 60), None, "a fine turn below a notch");
        let mut m = mod_with(&[("wheel", "scroll")]);
        assert!(m.wants_wheel(), "the game sends wheel events while the mod uses them");
        assert_eq!(m.input(InputEvent::Wheel { x: 0, y: 0, delta: 120 }).request, Some(Request::PanCamera { dx: STEP, dy: 0 }));
        let mut z = mod_with(&[("wheel", "zoom")]);
        assert!(!z.wants_wheel());
        assert_eq!(z.input(InputEvent::Wheel { x: 0, y: 0, delta: 120 }), InputResult::NONE);
    }

    /// Pan clamping: the camera's centre never leaves the map - a move at the edge is shortened (to nothing at the
    /// corner), so the mod never asks for a pan the host would cut.
    #[test]
    fn pan_clamps_to_the_map() {
        let map = (120 * 0x60, 100 * 0x60);
        assert_eq!(clamp_pan((600, 600), (STEP, STEP), map), (STEP, STEP), "inside the map: unchanged");
        assert_eq!(clamp_pan((0, 600), (-STEP, STEP), map), (0, STEP), "the left edge: no x move");
        assert_eq!(clamp_pan((map.0, map.1), (STEP, STEP), map), (0, 0), "the bottom-right corner");
        assert_eq!(clamp_pan((map.0 - 3, 600), (STEP, 0), map), (3, 0), "shortened to the edge");
        let mut m = mod_with(&[("keys", "on")]);
        // at the map's left edge the request carries no x move (and a move of nothing is not a request)
        m.centre = (0, 600);
        assert_eq!(m.input(key(0x41)), InputResult::CONSUMED, "a pan into the edge is consumed, not requested");
        assert_eq!(m.input(key(0x27)).request, Some(Request::PanCamera { dx: STEP, dy: 0 }));
    }

    struct FakeCtx;
    impl crate::overlay::DrawContext for FakeCtx {
        fn width(&self) -> i32 {
            800
        }
        fn height(&self) -> i32 {
            600
        }
        fn fill(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _c: u32) {}
        fn rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _c: u32) {}
        fn text(&mut self, x: i32, _y: i32, _s: &str) -> i32 {
            x
        }
        fn text_width(&self, _s: &str) -> i32 {
            0
        }
    }
}
