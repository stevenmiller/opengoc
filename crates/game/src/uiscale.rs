// SPDX-License-Identifier: GPL-3.0-or-later
//! The hi-res view's UI scale (`--view-size ... --ui-scale auto|1|2`).
//!
//! At 1920x1080, 2560x1440 or 4K the game frame is large but every control keeps its original pixel size, so the HUD
//! and the windows look small. This module scales the **UI layer only**: the frame stays the chosen view size, the
//! world (street / City Plan / Rooftop view) keeps 1:1 tiles and is drawn into the physical frame, while the UI - the
//! toolbar strip, windows, the organiser, the clock, the tooltips, the software cursor and the mods' HUD - is drawn
//! into a smaller frame (its *logical* frame) and then blitted back over the world, scaled to cover the whole frame.
//!
//! Two kinds of scale:
//! - **whole factors** (`--ui-scale 2`): the logical frame is `frame / k`; accepted only if it is at least
//!   [`MIN_LOGICAL`] (800x600, the fixed-size 800 organiser art and windows); the blit repeats each UI pixel in a
//!   k x k block.
//! - **"Auto"** (BUGS.md GU32, on by default): the largest factor in quarter steps whose logical frame still holds
//!   the organiser book (800x600) with 40 pixels on each side and 60 above and below ([`AUTO_ROOM`], 880x720):
//!   1.5 at 1920x1080 and 2 at 2560x1440 (both a 1280x720 layer), 3 at 3840x2160, 1.25 at 1600x900, 1.5 at
//!   1920x1200 (1280x800). A whole factor is the whole-factor blit; a fractional one is resampled with the display's
//!   sampling (smooth: area-weighted, so text stays crisp; sharp: nearest). Before the owner's play-test of
//!   2026-12-20 Auto aimed at a 768-high layer (1365x768 at 16:9: 1.406 at 1920x1080, 1.875 at 2560x1440), which
//!   left the book at about three quarters of the screen's height. A frame with no room for more than 1x keeps the
//!   UI at 1x (no shrinking). With GU32 off (`--keep-bug GU32` / `--original-bugs`) there is no Auto: the UI stays
//!   1x unless a whole factor is asked for, as before. `--ui-scale 1` (the launcher's 1x) keeps the original size.
//!
//! The mouse goes through the same mapping everywhere ([`Scale::to_logical`]: `floor(x * logical / frame)` per axis,
//! the formula the sharp blit samples with), so the control under the pointer is the control a click reaches.
//!
//! With no `--view-size` the module is inert: [`Scale::none`] has `logical == frame`, no UI layer is allocated and
//! every drawing call is the same call as before, so the parity renders are unchanged.

use platform::sharptext::{self, Map};
use std::sync::atomic::{AtomicI32, Ordering};

/// The minimum logical frame for a whole-factor UI scale: 800x600 is the organiser's fixed-size art and the baseline
/// for other fixed-size windows. The 640x480 native mode is handled separately by its dedicated 640 art set.
pub const MIN_LOGICAL: (i32, i32) = (800, 600);

/// The room the Auto scale (GU32) keeps for the organiser book: the book (800x600) with 40 logical pixels on each
/// side and 60 above and below. Auto takes the largest factor, in quarter steps, whose logical frame still holds
/// it (owner play-test 2026-12-20: the book looked small at 1920x1080 and 2560x1440).
pub const AUTO_ROOM: (i32, i32) = (880, 720);

/// The Auto factor's step: quarters (1.25, 1.5, 1.75, 2, ...). A whole factor is drawn by the whole-factor blit.
pub const AUTO_STEPS: i32 = 4;

/// The largest whole UI scale the option accepts (2: 4K's own HUD is already large enough at 2x; larger is out of
/// scope). The fractional Auto scale has no such cap.
pub const MAX_SCALE: i32 = 2;

/// What the player asked for: `--ui-scale auto|1|2` / `ui_scale = ...` in `opengoc.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The largest quarter-step factor that keeps the organiser book with its margins on the frame (GU32).
    Auto,
    /// A whole factor (1 or 2).
    X(i32),
}

/// The UI scale of one run: the frame and the UI layer's (logical) frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    /// The whole factor (1 when the scale is fractional or off).
    pub k: i32,
    /// The frame (the drawing surface): the view size, unchanged by the scale.
    pub frame: (i32, i32),
    /// The UI layer's frame: `frame / k`, or the fractional logical frame.
    pub logical: (i32, i32),
    /// The layer is scaled to the frame by a fractional factor (GU32's Auto) rather than a whole one.
    pub fractional: bool,
}

impl Scale {
    /// The scale for a `frame` and a requested whole factor: `k` cut to [`MAX_SCALE`] and to what keeps the logical
    /// frame at least [`MIN_LOGICAL`] both ways; at least 1.
    pub fn new(frame: (i32, i32), k: i32) -> Scale {
        let (w, h) = (frame.0.max(1), frame.1.max(1));
        let mut k = k.clamp(1, MAX_SCALE);
        while k > 1 && (w / k < MIN_LOGICAL.0 || h / k < MIN_LOGICAL.1) {
            k -= 1;
        }
        Scale { k, frame: (w, h), logical: (w / k, h / k), fractional: false }
    }

    /// The "Auto" scale (GU32) for a `frame`: the largest factor in steps of 1 / [`AUTO_STEPS`] whose logical frame
    /// (`frame / factor`, rounded to whole pixels) still holds [`AUTO_ROOM`] (the organiser book and its margins).
    /// 1.5 at 1920x1080 and 2 at 2560x1440 (both a 1280x720 layer), 3 at 3840x2160, 1.25 at 1600x900. A whole
    /// factor takes the whole-factor path (every UI pixel a k x k block); a fractional one is resampled with the
    /// display's sampling. A frame with no room for more than 1x gives no scale (the UI is never shrunk).
    pub fn auto(frame: (i32, i32)) -> Scale {
        let (w, h) = (frame.0.max(1), frame.1.max(1));
        let steps = (w * AUTO_STEPS / AUTO_ROOM.0).min(h * AUTO_STEPS / AUTO_ROOM.1);
        if steps <= AUTO_STEPS {
            return Scale::none((w, h));
        }
        let k = steps / AUTO_STEPS;
        if steps % AUTO_STEPS == 0 && w % k == 0 && h % k == 0 {
            return Scale { k, frame: (w, h), logical: (w / k, h / k), fractional: false };
        }
        let round = |v: i32| (2 * v * AUTO_STEPS + steps) / (2 * steps);
        Scale { k: 1, frame: (w, h), logical: (round(w), round(h)), fractional: true }
    }

    /// The scale a run uses for `frame` and the request (`None`: nothing asked for). `gu32` is BUGS.md GU32's switch:
    /// - on (the default): nothing / `auto` is [`Scale::auto`]; `1` is 1x; `2` is 2x where it fits, else Auto (a
    ///   bigger UI was asked for, and the fractional one is the bigger one that fits).
    /// - off (the original sizes, the scale as before GU32): nothing / `auto` is 1x; `2` is 2x where it fits, else 1x.
    pub fn choose(frame: (i32, i32), request: Option<Request>, gu32: bool) -> Scale {
        match (request, gu32) {
            (None | Some(Request::Auto), true) => Scale::auto(frame),
            (None | Some(Request::Auto), false) => Scale::none(frame),
            (Some(Request::X(k)), _) => {
                let s = Scale::new(frame, k);
                let auto = Scale::auto(frame);
                if gu32 && s.k < k.clamp(1, MAX_SCALE) && auto.active() && auto.factor() > f64::from(s.k) {
                    auto
                } else {
                    s
                }
            }
        }
    }

    /// No UI scale at all (factor 1 with the frame filled in): the inert case the no-flag path uses.
    pub fn none(frame: (i32, i32)) -> Scale {
        Scale { k: 1, frame, logical: frame, fractional: false }
    }

    /// A whole-factor scale with no fit check (tests).
    #[cfg(test)]
    pub fn whole(frame: (i32, i32), k: i32) -> Scale {
        let k = k.max(1);
        Scale { k, frame, logical: (frame.0 / k, frame.1 / k), fractional: false }
    }

    /// Whether the UI layer is in use.
    pub fn active(self) -> bool {
        self.k > 1 || self.fractional
    }

    /// The factor as a number (vertical; the horizontal one differs only by the logical width's rounding).
    pub fn factor(self) -> f64 {
        if self.fractional {
            f64::from(self.frame.1) / f64::from(self.logical.1.max(1))
        } else {
            f64::from(self.k)
        }
    }

    /// A frame point in the UI layer's (logical) pixels: `x / k` (floor) for a whole factor, `floor(x * logical /
    /// frame)` per axis for a fractional one (the sharp blit's own sampling, so the pixel under the pointer is the
    /// UI pixel shown there). Points outside the frame map outside the layer.
    pub fn to_logical(self, (x, y): (i32, i32)) -> (i32, i32) {
        if self.fractional {
            (floor_ratio(x, self.logical.0, self.frame.0), floor_ratio(y, self.logical.1, self.frame.1))
        } else {
            (x.div_euclid(self.k.max(1)), y.div_euclid(self.k.max(1)))
        }
    }

    /// A UI-layer point back in frame pixels: the first frame pixel that shows it (`x * k`, or `ceil(x * frame /
    /// logical)`), so `to_logical(to_physical(p)) == p`.
    pub fn to_physical(self, (x, y): (i32, i32)) -> (i32, i32) {
        if self.fractional {
            (ceil_ratio(x, self.frame.0, self.logical.0), ceil_ratio(y, self.frame.1, self.logical.1))
        } else {
            (x * self.k, y * self.k)
        }
    }

    /// A UI-layer rectangle (x, y, w, h) in frame pixels, rounded outwards: every frame pixel that shows any of it
    /// (the map views' client - the world is drawn under the whole of it, and the layer's edge pixels blend over
    /// it). Exact (`* k`) for a whole factor.
    pub fn rect_outer(self, (x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        if self.fractional {
            let (fw, fh, lw, lh) = (self.frame.0, self.frame.1, self.logical.0, self.logical.1);
            let (x0, y0) = (floor_ratio(x, fw, lw), floor_ratio(y, fh, lh));
            let (x1, y1) = (ceil_ratio(x + w, fw, lw), ceil_ratio(y + h, fh, lh));
            (x0, y0, x1 - x0, y1 - y0)
        } else {
            (x * self.k, y * self.k, w * self.k, h * self.k)
        }
    }

    /// A frame rectangle given as edges (left, top, right, bottom) in UI-layer edges, rounded inwards: the inverse
    /// of [`Scale::rect_outer`] for a rectangle made by it.
    pub fn edges_inner(self, (l, t, r, b): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        if self.fractional {
            let (fw, fh, lw, lh) = (self.frame.0, self.frame.1, self.logical.0, self.logical.1);
            (ceil_ratio(l, lw, fw), ceil_ratio(t, lh, fh), floor_ratio(r, lw, fw), floor_ratio(b, lh, fh))
        } else {
            let k = self.k.max(1);
            (l.div_euclid(k), t.div_euclid(k), r.div_euclid(k), b.div_euclid(k))
        }
    }
}

/// `floor(v * num / den)` without overflow (den > 0).
fn floor_ratio(v: i32, num: i32, den: i32) -> i32 {
    (i64::from(v) * i64::from(num)).div_euclid(i64::from(den.max(1))) as i32
}

/// `ceil(v * num / den)` without overflow (den > 0).
fn ceil_ratio(v: i32, num: i32, den: i32) -> i32 {
    let d = i64::from(den.max(1));
    (i64::from(v) * i64::from(num) + d - 1).div_euclid(d) as i32
}

/// The run's UI scale, for the input paths (hit tests and window drags) that do not thread the frame size
/// through: set once by `main` after the command line ([`set_runtime`]), inert in tests and with no flag.
/// Fields: whole factor, frame w / h, logical w / h, fractional (0 / 1); a frame of 0 means "no frame known" (the
/// whole-factor tests' [`set_scale`]).
static RUNTIME: [AtomicI32; 6] = [AtomicI32::new(1), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];

/// Set the run's scale ([`Scale::choose`]'s answer).
pub fn set_runtime(s: Scale) {
    let v = [s.k.max(1), s.frame.0, s.frame.1, s.logical.0, s.logical.1, i32::from(s.fractional)];
    for (a, v) in RUNTIME.iter().zip(v) {
        a.store(v, Ordering::Relaxed);
    }
}

/// The run's scale (a whole factor with no frame when only [`set_scale`] set it).
pub fn runtime() -> Scale {
    let v: [i32; 6] = std::array::from_fn(|i| RUNTIME[i].load(Ordering::Relaxed));
    Scale { k: v[0].max(1), frame: (v[1], v[2]), logical: (v[3], v[4]), fractional: v[5] != 0 && v[1] > 0 && v[3] > 0 && v[2] > 0 && v[4] > 0 }
}

/// Set a whole factor (1 or 2) with no frame (tests of the whole-factor paths).
#[cfg(test)]
pub fn set_scale(k: i32) {
    set_runtime(Scale { k: k.clamp(1, MAX_SCALE), frame: (0, 0), logical: (0, 0), fractional: false });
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
/// destination frame) while it is still borrowed: the layer is reused next frame. `map`: how `blit` places the layer
/// (for its sharp text, docs/design/sharp-text.md).
pub fn with_ui_layer<R>(w: i32, h: i32, map: Map, f: &mut crate::gfx::Frame, draw: impl FnOnce(&mut crate::gfx::Frame), blit: impl FnOnce(&mut crate::gfx::Frame, &crate::gfx::Frame) -> R) -> R {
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
        let scale = f64::from(map.den.1) / f64::from(map.num.1.max(1));
        layer.sharp = f.sharp.is_some().then(|| Box::new(sharptext::Log::new(w, h, scale * sharptext::shown())));
        draw(layer);
        let r = blit(f, layer);
        if let (Some(log), Some(under)) = (layer.sharp.take(), &mut f.sharp) {
            under.put_layer(map, *log, layer.mask.as_deref().unwrap_or(&[]));
        }
        r
    })
}

/// Draw one pass on the UI layer of the run's scale and put it over `f` (whole factor: the block blit; fractional:
/// the resampling blit with the display's sampling). Inactive scale: `pass` draws into `f` itself.
pub fn draw_scaled(f: &mut crate::gfx::Frame, pass: impl FnOnce(&mut crate::gfx::Frame)) {
    let s = runtime();
    if s.fractional && s.frame == (f.w, f.h) {
        with_ui_layer(s.logical.0, s.logical.1, Map::over(s.logical, s.frame), f, pass, |f, layer| f.blit_resampled(layer, smooth()));
    } else if s.k > 1 {
        let k = s.k;
        let (w, h) = (f.w / k, f.h / k);
        // (`Frame::blit_scaled` centres the blocks)
        let map = Map::whole(k, ((f.w - w * k).div_euclid(2), (f.h - h * k).div_euclid(2)));
        with_ui_layer(w, h, map, f, pass, |f, layer| f.blit_scaled(layer, k, smooth()));
    } else {
        pass(f);
    }
}

/// The run's whole factor (1 unless `main` set a whole UI scale; 1 for a fractional one too).
#[cfg(test)]
pub fn runtime_scale() -> i32 {
    runtime().k
}

/// The run's UI layer size for a frame of `frame` (the frame itself when the scale is off).
pub fn logical_size(frame: (i32, i32)) -> (i32, i32) {
    to_logical(frame)
}

/// A frame point in the UI layer's pixels at the run's scale.
pub fn to_logical(p: (i32, i32)) -> (i32, i32) {
    runtime().to_logical(p)
}

/// A UI-layer point back in frame pixels at the run's scale.
pub fn to_physical(p: (i32, i32)) -> (i32, i32) {
    runtime().to_physical(p)
}

/// `--ui-scale auto|1|2` (also `1x` / `2x`), or `ui_scale = ...` in `opengoc.toml`; `None` when neither names one.
/// Only `auto`, 1 and 2 are accepted: a larger value is refused (out of scope, see [`MAX_SCALE`]).
pub fn parse(args: &[String], toml: Option<&str>) -> Option<Request> {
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

/// `auto` / `1` / `1x` / `2` / `2x` (spaces, quotes and a `# comment` trimmed).
pub fn named(s: &str) -> Option<Request> {
    let s = s.split('#').next().unwrap_or("").trim().trim_matches('"').trim().to_ascii_lowercase();
    if s == "auto" {
        return Some(Request::Auto);
    }
    match s.trim_end_matches('x').trim().parse::<i32>() {
        Ok(n @ 1..=2) => Some(Request::X(n)),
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
        assert_eq!(s.rect_outer((0, 0, 1280, 720)), (0, 0, 2560, 1440));
        assert_eq!(s.rect_outer((4, 45, 1272, 671)), (8, 90, 2544, 1342));
        // the mouse maps into the UI layer and back to its block
        assert_eq!(s.to_logical((17, 91)), (8, 45));
        assert_eq!(s.to_logical((18, 92)), (9, 46));
        assert_eq!(s.to_physical(s.to_logical((17, 91))), (16, 90));
        // at 1x every mapping is the identity
        let n = Scale::none((800, 600));
        for p in [(0, 0), (17, 91), (799, 599)] {
            assert_eq!(n.to_logical(p), p);
            assert_eq!(n.to_physical(p), p);
        }
    }

    #[test]
    fn the_option_parses_and_defaults_to_none() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse(&a(&["game"]), None), None);
        assert_eq!(parse(&a(&["game", "--ui-scale", "2"]), None), Some(Request::X(2)));
        assert_eq!(parse(&a(&["game", "--ui-scale", "2x"]), None), Some(Request::X(2)));
        assert_eq!(parse(&a(&["game", "--ui-scale", "1"]), None), Some(Request::X(1)));
        // a later one wins, like the other options
        assert_eq!(parse(&a(&["game", "--ui-scale", "2", "--ui-scale", "1"]), None), Some(Request::X(1)));
        // toml, the command line over it
        assert_eq!(parse(&a(&["game"]), Some("ui_scale = 2")), Some(Request::X(2)));
        assert_eq!(parse(&a(&["game", "--ui-scale", "1"]), Some("ui_scale = 2")), Some(Request::X(1)));
        // refused values change nothing
        assert_eq!(parse(&a(&["game", "--ui-scale", "3"]), None), None);
        assert_eq!(parse(&a(&["game", "--ui-scale", "0"]), None), None);
        assert_eq!(parse(&a(&["game", "--ui-scale", "big"]), None), None);
        assert_eq!(named(" 2X "), Some(Request::X(2)));
        assert_eq!(named("2 "), Some(Request::X(2)));
        assert_eq!(named(""), None);
        // GU32: `auto` by name, in the file and on the command line
        assert_eq!(named(" Auto "), Some(Request::Auto));
        assert_eq!(named("\"auto\" # fill"), Some(Request::Auto));
        assert_eq!(parse(&a(&["game", "--ui-scale", "auto"]), Some("ui_scale = 2")), Some(Request::Auto));
        assert_eq!(parse(&a(&["game"]), Some("ui_scale = auto")), Some(Request::Auto));
    }

    /// GU32: the Auto scale's logical frame and factor at the common monitor sizes (owner play-test 2026-12-20: the
    /// book filled too little of 1920x1080 / 2560x1440). The largest quarter step that keeps the 800x600 book with
    /// 40 / 60 pixel margins; a frame with no room for more than 1x (1024x768, 1280x720, 1366x768) keeps 1x.
    #[test]
    fn gu32_auto_logical_frame_and_factor() {
        // frame, logical frame, active, whole factor (1 when fractional or off), factor
        let cases: [((i32, i32), (i32, i32), bool, i32, f64); 9] = [
            ((1024, 768), (1024, 768), false, 1, 1.0),
            ((1280, 720), (1280, 720), false, 1, 1.0),
            ((1366, 768), (1366, 768), false, 1, 1.0),
            ((1600, 900), (1280, 720), true, 1, 1.25),
            ((1920, 1080), (1280, 720), true, 1, 1.5),
            ((1920, 1200), (1280, 800), true, 1, 1.5),
            ((2560, 1440), (1280, 720), true, 2, 2.0),
            ((3840, 2160), (1280, 720), true, 3, 3.0),
            ((2560, 1080), (1707, 720), true, 1, 1.5),
        ];
        for (frame, logical, active, k, factor) in cases {
            let s = Scale::auto(frame);
            assert_eq!((s.frame, s.logical, s.active(), s.k, s.fractional), (frame, logical, active, k, active && k == 1), "{frame:?}");
            assert!((s.factor() - factor).abs() < 1e-9, "{frame:?}: {}", s.factor());
            // the book and its margins fit the layer, and the next quarter step would not
            assert!(s.logical.0 >= AUTO_ROOM.0.min(frame.0) && s.logical.1 >= AUTO_ROOM.1.min(frame.1), "{frame:?}");
            let next = factor + 1.0 / f64::from(AUTO_STEPS);
            assert!(f64::from(frame.0) / next < f64::from(AUTO_ROOM.0) || f64::from(frame.1) / next < f64::from(AUTO_ROOM.1), "{frame:?}");
            // the horizontal factor matches the vertical one to well under a pixel over the width
            let fx = f64::from(s.frame.0) / f64::from(s.logical.0);
            assert!((fx * f64::from(s.logical.0) - s.factor() * f64::from(s.logical.0)).abs() < 1.0, "{frame:?}");
        }
        // 4:3 and 5:4: the height decides; a whole factor of an odd frame is resampled, not cut short
        assert_eq!(Scale::auto((1280, 1024)).logical, (1024, 819));
        let w = Scale::auto((2048, 1536));
        assert_eq!((w.k, w.logical, w.fractional), (2, (1024, 768), false));
        assert_eq!(Scale::auto((1600, 1200)).logical, (1067, 800));
        let odd = Scale::auto((2561, 1441));
        assert_eq!((odd.k, odd.logical, odd.fractional), (1, (1281, 721), true));
        assert_eq!(Scale::auto((3440, 1440)).logical, (1720, 720));
    }

    /// GU32: the mouse maps into the layer and back; every UI pixel's first frame pixel maps to it, every frame pixel
    /// maps to a UI pixel inside the layer, and the mapping never goes backwards.
    #[test]
    fn gu32_mouse_mapping_round_trips() {
        for frame in [(1024, 768), (1280, 720), (1920, 1080), (2560, 1440), (3840, 2160), (2561, 1441), (1280, 1024)] {
            let s = Scale::auto(frame);
            let (lw, lh) = s.logical;
            for x in 0..lw {
                let p = s.to_physical((x, 0)).0;
                assert_eq!(s.to_logical((p, 0)).0, x, "{frame:?} column {x}");
                // the pixel before the first one is the UI pixel before
                if x > 0 {
                    assert_eq!(s.to_logical((p - 1, 0)).0, x - 1, "{frame:?} column {x}");
                }
            }
            for y in 0..lh {
                assert_eq!(s.to_logical((0, s.to_physical((0, y)).1)).1, y, "{frame:?} row {y}");
            }
            let mut last = (-1, -1);
            for p in 0..frame.0.max(frame.1) {
                let (x, y) = s.to_logical((p.min(frame.0 - 1), p.min(frame.1 - 1)));
                assert!(x >= last.0 && y >= last.1 && x < lw && y < lh, "{frame:?} at {p}");
                last = (x, y);
            }
            // the frame's far corner is the layer's far corner; outside the frame is outside the layer
            assert_eq!(s.to_logical((frame.0 - 1, frame.1 - 1)), (lw - 1, lh - 1));
            assert_eq!(s.to_logical((frame.0, frame.1)), (lw, lh));
            assert!(s.to_logical((-1, -1)).0 < 0);
        }
        // the owner's monitor at 1920x1080: the centre maps to the centre
        let s = Scale::auto((1920, 1080));
        assert_eq!(s.to_logical((960, 540)), (640, 360));
        assert_eq!(s.to_physical((640, 360)), (960, 540));
    }

    /// GU32: a UI rectangle (the street client below the toolbar) covers every frame pixel that shows it, and maps
    /// back to the same edges; whole factors are exact.
    #[test]
    fn gu32_client_rectangles_round_trip() {
        for frame in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let s = Scale::auto(frame);
            let (lw, lh) = s.logical;
            let client = (4, 45, lw - 8, lh - 49);
            let (x, y, w, h) = s.rect_outer(client);
            // outer: the first and last frame pixels touching the client lie inside the rectangle
            assert!(x <= s.to_physical((4, 45)).0 && y <= s.to_physical((4, 45)).1);
            assert!(x + w >= s.to_physical((lw - 4, lh - 4)).0 && y + h >= s.to_physical((lw - 4, lh - 4)).1);
            assert_eq!(s.edges_inner((x, y, x + w, y + h)), (4, 45, lw - 4, lh - 4), "{frame:?}");
            // the whole layer is the whole frame
            assert_eq!(s.rect_outer((0, 0, lw, lh)), (0, 0, frame.0, frame.1));
        }
        let two = Scale::new((2560, 1440), 2);
        assert_eq!(two.rect_outer((4, 45, 1272, 671)), (8, 90, 2544, 1342));
        assert_eq!(two.edges_inner((8, 90, 2552, 1432)), (4, 45, 1276, 716));
    }

    /// GU32's switch and the request: Auto by default, 1x and 2x on request, 2x falling back to Auto where it does
    /// not fit; with the switch off, the scale as before (1x unless 2x fits).
    #[test]
    fn gu32_choice_of_scale() {
        let auto = Some(Request::Auto);
        let (one, two) = (Some(Request::X(1)), Some(Request::X(2)));
        // on (default)
        assert_eq!(Scale::choose((1920, 1080), None, true), Scale::auto((1920, 1080)));
        assert_eq!(Scale::choose((1920, 1080), auto, true).logical, (1280, 720));
        assert_eq!(Scale::choose((1920, 1080), one, true), Scale::none((1920, 1080)));
        // the owner's launcher asks for 2x at 1920x1080: 960x540 does not fit, the Auto scale does
        assert_eq!(Scale::choose((1920, 1080), two, true), Scale::auto((1920, 1080)));
        // 2x where it fits stays 2x
        assert_eq!(Scale::choose((2560, 1440), two, true), Scale::new((2560, 1440), 2));
        assert_eq!(Scale::choose((1280, 720), two, true), Scale::none((1280, 720)));
        // off (`--keep-bug GU32` / `--original-bugs`)
        assert_eq!(Scale::choose((1920, 1080), None, false), Scale::none((1920, 1080)));
        assert_eq!(Scale::choose((1920, 1080), auto, false), Scale::none((1920, 1080)));
        assert_eq!(Scale::choose((1920, 1080), two, false), Scale::new((1920, 1080), 2));
        assert_eq!(Scale::choose((2560, 1440), two, false).k, 2);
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
