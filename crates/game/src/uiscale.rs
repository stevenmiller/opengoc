// SPDX-License-Identifier: GPL-3.0-or-later
//! The hi-res view's optional UI scale (`--view-size ... --ui-scale 2`; **off by default**).
//!
//! At 2560x1440 or 4K the game frame is large but every control keeps its original pixel size, so the HUD and the
//! windows look small. This module scales the **UI layer only** ([`crate::uiscale`]): the frame stays the chosen
//! view size, the world (street / City Plan) keeps 1:1 tiles and is drawn into the physical frame, while the UI -
//! the toolbar strip, windows, the organiser, the clock and the mods' HUD - is drawn into a smaller frame of
//! `frame / k` (its *logical* frame) and then blitted back at `k` times the size, centred. The result: the same UI
//! layout as a `frame / k` window (so every window is `k` times as big on screen, centred like a scaled window) with
//! the street's own tile scale.
//!
//! The scale is an integer, 1 (default) or 2. A requested factor is accepted only if its logical frame is at least
//! 800x600: that is the smallest frame used by the fixed-size 800 organiser art and windows. If the requested factor
//! would make the logical frame smaller, the largest factor that fits is used and the program prints why.
//!
//! With no `--ui-scale` (or `1`) the module is inert: [`Scale::none`] has `k == 1`, the frame is the view size, no
//! UI layer is allocated and every drawing call is the same call as before, so the parity renders are unchanged.

use std::sync::atomic::{AtomicI32, Ordering};

/// The minimum logical frame for a scaled UI: 800x600 is the organiser's fixed-size art and the baseline for other
/// fixed-size windows. The 640x480 native mode is handled separately by its dedicated 640 art set.
pub const MIN_LOGICAL: (i32, i32) = (800, 600);

/// The largest UI scale the option accepts (2: 4K's own HUD is already large enough at 2x; larger is out of scope).
pub const MAX_SCALE: i32 = 2;

/// The UI scale of one run: the factor and the two frame sizes it implies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    /// The factor: 1 (inert) or 2.
    pub k: i32,
    /// The frame (the drawing surface): the view size, unchanged by the scale.
    pub frame: (i32, i32),
    /// The UI layer's frame: `frame / k` (exact division).
    pub logical: (i32, i32),
}

impl Scale {
    /// The scale for a `frame` and a requested factor: `k` cut to [`MAX_SCALE`] and to what keeps the logical
    /// frame at least [`MIN_LOGICAL`] both ways; at least 1.
    pub fn new(frame: (i32, i32), k: i32) -> Scale {
        let (w, h) = (frame.0.max(1), frame.1.max(1));
        let mut k = k.clamp(1, MAX_SCALE);
        while k > 1 && (w / k < MIN_LOGICAL.0 || h / k < MIN_LOGICAL.1) {
            k -= 1;
        }
        Scale { k, frame: (w, h), logical: (w / k, h / k) }
    }

    /// No UI scale at all (factor 1 with the frame filled in): the inert case the no-flag path uses.
    pub fn none(frame: (i32, i32)) -> Scale {
        Scale { k: 1, frame, logical: frame }
    }

    /// Whether the UI layer is in use.
    pub fn active(self) -> bool {
        self.k > 1
    }

    /// A frame point in the UI layer's (logical) pixels: `x / k` (floor). The inverse of [`Scale::physical`] up
    /// to the pixel within a block: hit tests take the logical point they drew the control at.
    #[cfg(test)]
    pub fn logical_point(self, (x, y): (i32, i32)) -> (i32, i32) {
        (x.div_euclid(self.k), y.div_euclid(self.k))
    }

    /// A UI-layer point back in frame pixels (the block's top-left).
    #[cfg(test)]
    pub fn physical(self, (x, y): (i32, i32)) -> (i32, i32) {
        (x * self.k, y * self.k)
    }

    /// A UI-layer rectangle (x, y, w, h) in frame pixels.
    #[cfg(test)]
    pub fn physical_rect(self, (x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        (x * self.k, y * self.k, w * self.k, h * self.k)
    }
}

/// The run's UI scale, for the input paths (hit tests and window drags) that do not thread the frame size
/// through: set once by `main` after the command line ([`set_scale`]), 1 in tests and with no flag.
static RUNTIME_K: AtomicI32 = AtomicI32::new(1);

/// Set the run's factor (1 or 2, [`Scale::new`]'s answer).
pub fn set_scale(k: i32) {
    RUNTIME_K.store(k.clamp(1, MAX_SCALE), Ordering::Relaxed);
}

/// Whether the UI layer is blitted smoothly (the display's `smooth` setting: the port's existing choice, so a
/// player who turned smoothing off gets sharp UI pixels too); sharp by default, like the display's own default
/// before a settings store is read.
static SMOOTH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set the UI layer's sampling from the display's `smooth` setting.
pub fn set_smooth(smooth: bool) {
    SMOOTH.store(smooth, Ordering::Relaxed);
}

/// The UI layer's sampling: `true` for the display's smooth filter, `false` for nearest.
pub fn smooth() -> bool {
    SMOOTH.load(Ordering::Relaxed)
}

// A reusable UI layer, one per thread: the layer is the same size every frame, so it is allocated once and only
// emptied between frames (allocating and zeroing 4-18 MB a frame was most of the 2x cost, `--bench-frames`).
std::thread_local! {
    static LAYER: std::cell::RefCell<Option<crate::gfx::Frame>> = const { std::cell::RefCell::new(None) };
}

/// Run `draw` on the UI layer for a `w` x `h` logical frame, then hand it to `blit` (which receives the layer and the
/// destination frame) while it is still borrowed: the layer is reused next frame.
pub fn with_ui_layer<R>(w: i32, h: i32, f: &mut crate::gfx::Frame, draw: impl FnOnce(&mut crate::gfx::Frame), blit: impl FnOnce(&mut crate::gfx::Frame, &crate::gfx::Frame) -> R) -> R {
    LAYER.with(|cell| {
        let mut slot = cell.borrow_mut();
        let layer = match slot.as_mut() {
            Some(l) if l.w == w && l.h == h => l,
            _ => {
                *slot = Some(crate::gfx::Frame::ui(w, h));
                slot.as_mut().unwrap()
            }
        };
        layer.clear();
        draw(layer);
        blit(f, layer)
    })
}

/// The run's factor (1 unless `main` set a UI scale).
pub fn runtime_scale() -> i32 {
    RUNTIME_K.load(Ordering::Relaxed)
}

/// A frame point in the UI layer's pixels at the run's factor.
pub fn to_logical((x, y): (i32, i32)) -> (i32, i32) {
    let k = runtime_scale();
    (x.div_euclid(k), y.div_euclid(k))
}

/// A UI-layer point back in frame pixels at the run's factor.
pub fn to_physical((x, y): (i32, i32)) -> (i32, i32) {
    let k = runtime_scale();
    (x * k, y * k)
}

/// `--ui-scale 1|2` (also `1x` / `2x`), or `ui_scale = 2` in `opengoc.toml`; `None` when neither names one (then
/// the UI is 1x). Only 1 and 2 are accepted: a larger value is refused (out of scope, see [`MAX_SCALE`]).
pub fn parse(args: &[String], toml: Option<&str>) -> Option<i32> {
    let mut v = None;
    if let Some(t) = toml {
        for (k, val) in t.lines().filter_map(|l| l.split_once('=')) {
            if k.trim() == "ui_scale" {
                if let Some(n) = named(val) {
                    v = Some(n);
                }
            }
        }
    }
    for w in args.windows(2) {
        if w[0] == "--ui-scale" {
            if let Some(n) = named(&w[1]) {
                v = Some(n);
            }
        }
    }
    v
}

/// `1` / `1x` / `2` / `2x` (spaces and quotes trimmed).
pub fn named(s: &str) -> Option<i32> {
    let s = s.trim().trim_matches('"').to_ascii_lowercase();
    match s.trim_end_matches('x').trim().parse::<i32>() {
        Ok(n @ 1..=2) => Some(n),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_opt_in_and_two_x_only_when_it_fits() {
        // no flag: inert, the frame is the view size and the logical frame the same
        let n = Scale::none((2560, 1440));
        assert_eq!((n.k, n.frame, n.logical), (1, (2560, 1440), (2560, 1440)));
        assert!(!n.active());
        // 2x at 2560x1440 and 4K: 1280x720 and 1920x1080 logical frames
        let s = Scale::new((2560, 1440), 2);
        assert_eq!((s.k, s.logical), (2, (1280, 720)));
        assert!(s.active());
        assert_eq!(Scale::new((3840, 2160), 2).logical, (1920, 1080));
        // A scaled logical frame must fit the fixed 800x600 organiser and window layout.
        for frame in [(1280, 720), (1366, 768), (1440, 900), (1600, 900), (1920, 1080), (2560, 1080)] {
            let s = Scale::new(frame, 2);
            assert_eq!(s.k, 1, "{frame:?}");
            assert_eq!(s.logical, frame);
        }
        for frame in [(1600, 1200), (1920, 1200), (2560, 1440)] {
            let s = Scale::new(frame, 2);
            assert_eq!(s.k, 2, "{frame:?}");
            assert!(s.logical.0 >= MIN_LOGICAL.0 && s.logical.1 >= MIN_LOGICAL.1);
        }
        assert_eq!(Scale::new((640, 480), 2).k, 1);
        assert_eq!(Scale::new((800, 600), 2).k, 1);
        // odd frames: floor division, and 2x still only where both sides fit
        let o = Scale::new((2561, 1441), 2);
        assert_eq!((o.k, o.logical), (2, (1280, 720)));
        // values outside 1..=2 are cut into it
        assert_eq!(Scale::new((2560, 1440), 9).k, 2);
        assert_eq!(Scale::new((2560, 1440), 0).k, 1);
    }

    #[test]
    fn the_ui_layer_is_the_frame_divided_by_the_factor() {
        let s = Scale::new((2560, 1440), 2);
        // a 1280x720 logical layout fills the frame when scaled
        assert_eq!(s.physical_rect((0, 0, 1280, 720)), (0, 0, 2560, 1440));
        assert_eq!(s.physical_rect((4, 45, 1272, 671)), (8, 90, 2544, 1342));
        // the mouse maps into the UI layer and back to its block
        assert_eq!(s.logical_point((17, 91)), (8, 45));
        assert_eq!(s.logical_point((18, 92)), (9, 46));
        assert_eq!(s.physical(s.logical_point((17, 91))), (16, 90));
        // at 1x every mapping is the identity
        let n = Scale::none((800, 600));
        for p in [(0, 0), (17, 91), (799, 599)] {
            assert_eq!(n.logical_point(p), p);
            assert_eq!(n.physical(p), p);
        }
    }

    #[test]
    fn the_option_parses_and_defaults_to_none() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse(&a(&["game"]), None), None);
        assert_eq!(parse(&a(&["game", "--ui-scale", "2"]), None), Some(2));
        assert_eq!(parse(&a(&["game", "--ui-scale", "2x"]), None), Some(2));
        assert_eq!(parse(&a(&["game", "--ui-scale", "1"]), None), Some(1));
        // a later one wins, like the other options
        assert_eq!(parse(&a(&["game", "--ui-scale", "2", "--ui-scale", "1"]), None), Some(1));
        // toml, the command line over it
        assert_eq!(parse(&a(&["game"]), Some("ui_scale = 2")), Some(2));
        assert_eq!(parse(&a(&["game", "--ui-scale", "1"]), Some("ui_scale = 2")), Some(1));
        // refused values change nothing
        assert_eq!(parse(&a(&["game", "--ui-scale", "3"]), None), None);
        assert_eq!(parse(&a(&["game", "--ui-scale", "0"]), None), None);
        assert_eq!(parse(&a(&["game", "--ui-scale", "big"]), None), None);
        assert_eq!(named(" 2X "), Some(2));
        assert_eq!(named("2 "), Some(2));
        assert_eq!(named(""), None);
    }

    #[test]
    fn the_runtime_factor_is_the_identity_by_default() {
        // tests share the process: set and restore
        let old = runtime_scale();
        set_scale(1);
        assert_eq!(to_logical((17, 91)), (17, 91));
        assert_eq!(to_physical((17, 91)), (17, 91));
        set_scale(2);
        assert_eq!(to_logical((17, 91)), (8, 45));
        assert_eq!(to_physical((8, 45)), (16, 90));
        set_scale(old);
    }
}
