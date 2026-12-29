// SPDX-License-Identifier: GPL-3.0-or-later
//! A larger street view than the game's own frames, with the UI at 1:1 (prototype; **off by default**).
//!
//! `--view-size WxH` makes the frame (the surface the game draws) larger than 640x480 / 800x600 / 1024x768 while
//! keeping every control at its own pixel size: the street view's client grows (its visible-tile range is
//! `(w >> 5) + 7` columns by `(h >> 5) + 5` rows, `street_draw::draw_with`, so more of the city is on screen), the
//! toolbar strip stays 24 pixels tall across the frame's width, and the windows keep their sizes and dock to the
//! frame's edges ([`crate::windrag`] / [`crate::popups`] use the frame size). The design (what changes, what must not)
//! is `docs/design/hires-street.md`.
//!
//! Nothing here touches the simulation: the flag only chooses the drawing surface. With no flag the size is exactly
//! the game's own (640 / 800 / 1024), the Fan edition's UI scale is untouched and the street zoom is whatever the
//! edition decided, so every parity render is byte-identical ([`tests::no_flag_keeps_the_editions_size`],
//! [`tests::no_flag_keeps_the_ui_and_zoom_path`]).

use crate::edition::{Edition, UiScale};

/// The smallest / largest frame the prototype accepts. The lower bound is the game's own smallest frame (the 640 set's
/// art is laid out for it); the upper one is 8K (7680x4320), where the street client alone would hold
/// `(7672 >> 5) + 7` = 246 tile columns - far past the city's width, which the draw clamps to the map.
pub const MIN: (i32, i32) = (640, 480);
pub const MAX: (i32, i32) = (7680, 4320);

/// The street zoom in quarters that `--view-size` uses: 1x (4 quarters). A larger frame shows more of the city, not
/// bigger pixels; the Fan edition's automatic 2x zoom ([`crate::edition::street_zoom_auto`]) is for screens that show
/// a *small* frame blown up, which is the opposite of this.
pub const STREET_ZOOM_QUARTERS: i32 = 4;

/// `--view-size`'s value (`1920x1080`, also `1920X1080`, spaces around `x` allowed) clamped into [`MIN`]..[`MAX`];
/// `None` for anything that is not `WxH`, or for a size no larger than the original 1024x768 frame (that frame is
/// the game's own, so "larger" is the whole point and a smaller or equal one is refused rather than silently
/// accepted).
pub fn parse(s: &str) -> Option<(i32, i32)> {
    let v = s.trim().to_ascii_lowercase();
    let (a, b) = v.split_once('x')?;
    let w: i32 = a.trim().parse().ok()?;
    let h: i32 = b.trim().parse().ok()?;
    if w <= 0 || h <= 0 {
        return None;
    }
    if w <= 1024 && h <= 768 {
        return None;
    }
    Some((w.clamp(MIN.0, MAX.0), h.clamp(MIN.1, MAX.1)))
}

/// The frame size the program uses: `view_size` where given (`--view-size`), else the edition's own resolution
/// ([`Edition::screen`]'s answer, passed in). Kept as one function so the no-flag path has an equality test against
/// the edition.
pub fn frame_size(edition_size: (i32, i32), view_size: Option<(i32, i32)>) -> (i32, i32) {
    view_size.unwrap_or(edition_size)
}

/// Whether the Fan edition's UI scale is overridden to 1x: yes with `--view-size` (the UI must stay 1:1; the
/// optional hi-res UI scale is `uiscale`, its own layer, not the Fan edition's whole-frame factor), no otherwise.
pub fn forces_ui_1x(view_size: Option<(i32, i32)>) -> Option<UiScale> {
    view_size.map(|_| UiScale::X(1))
}

/// The street zoom in quarters for `--view-size` (1x, [`STREET_ZOOM_QUARTERS`]), or `None` where the edition's own
/// choice stands.
pub fn street_zoom(view_size: Option<(i32, i32)>) -> Option<i32> {
    view_size.map(|_| STREET_ZOOM_QUARTERS)
}

/// Whether `--view-size` is in use (the prototype's switch; the design doc's "off by default").
#[cfg(test)]
pub fn active(view_size: Option<(i32, i32)>) -> bool {
    view_size.is_some()
}

/// The edition the flag is allowed in: Legacy (the plain port). The Fan edition has its own, larger design
/// (`docs/fan_hires.md`: `--res WxH`, UI scale, street zoom), so the two are kept apart.
pub fn allowed(edition: Edition) -> bool {
    edition == Edition::Legacy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_size_parses_and_clamps() {
        assert_eq!(parse("1920x1080"), Some((1920, 1080)));
        assert_eq!(parse(" 2560 X 1440 "), Some((2560, 1440)));
        assert_eq!(parse("3840x2160"), Some((3840, 2160)));
        // no larger than the game's own biggest frame: refused
        assert_eq!(parse("1024x768"), None);
        assert_eq!(parse("800x600"), None);
        assert_eq!(parse("1920x700"), Some((1920, 700)));
        // clamped into the supported range
        assert_eq!(parse("100000x100000"), Some(MAX));
        assert_eq!(parse("1920x100"), Some((1920, MIN.1)));
        // not a size at all
        assert_eq!(parse(""), None);
        assert_eq!(parse("1920"), None);
        assert_eq!(parse("1920x"), None);
        assert_eq!(parse("axb"), None);
        assert_eq!(parse("-1920x1080"), None);
    }

    #[test]
    fn legacy_view_size_and_ui_scale_stay_available() {
        let args = ["--view-size", "1920x1080", "--ui-scale", "2"].map(String::from);
        let edition = Edition::from_args(&args).unwrap().unwrap_or_default();
        assert!(allowed(edition));
        let frame = frame_size(edition.screen(None).0, parse(&args[1]));
        assert_eq!(frame, (1920, 1080));
        let request = crate::uiscale::parse(&args, None);
        assert_eq!(request, Some(crate::uiscale::Request::X(2)));
        // GU32 keeps the full frame and falls back to Auto when 2x would leave only 960x540.
        assert_eq!(crate::uiscale::Scale::choose(frame, request, true).logical, (1280, 720));
    }

    #[test]
    fn no_flag_keeps_the_editions_size() {
        // with no --view-size the frame is exactly what the edition resolved (640 / 800 / 1024 / the Fan sizes),
        // so every existing render keeps its surface
        for size in [(640, 480), (800, 600), (1024, 768), (1280, 720), (1920, 1080)] {
            assert_eq!(frame_size(size, None), size);
        }
        assert_eq!(frame_size((800, 600), Some((1920, 1080))), (1920, 1080));
    }

    #[test]
    fn no_flag_keeps_the_ui_and_zoom_path() {
        // the two overrides are the flag's only other effects: with no flag they are absent, so main.rs runs the
        // edition's own UI scale and street zoom (bit for bit as before)
        assert_eq!(forces_ui_1x(None), None);
        assert_eq!(street_zoom(None), None);
        assert!(!active(None));
        assert_eq!(forces_ui_1x(Some((1920, 1080))), Some(UiScale::X(1)));
        assert_eq!(street_zoom(Some((1920, 1080))), Some(4));
        assert!(active(Some((1920, 1080))));
        assert!(allowed(Edition::Legacy));
        #[cfg(feature = "fan-edition")]
        assert!(!allowed(Edition::Fan));
    }

    /// The street client a larger frame gives, through the same toolbar layout the game uses: the toolbar strip is
    /// `Sprites.spr` frame 6's 24 pixels and the window frame 4 / 21, so the client grows by the frame's extra size
    /// and the strip stays at the top edge.
    #[test]
    fn the_client_grows_with_the_frame() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else {
            eprintln!("skipped: no game install (the art comes from it)");
            return;
        };
        let art = match crate::gfx::Art::load(&g) {
            Ok(a) => a,
            Err(_) => return,
        };
        if !g.has_executable() {
            return;
        }
        let base = crate::toolbar::Layout::new(&art, crate::toolbar::Kind::Street, 800, 600).client();
        assert_eq!(base, (4, 45, 792, 551));
        for &(w, h) in &[(1920, 1080), (2560, 1440)] {
            let l = crate::toolbar::Layout::new(&art, crate::toolbar::Kind::Street, w, h).client();
            assert_eq!(l, (4, 45, w - 8, h - 21 - 4 - 24), "{w}x{h}");
            // the strip is at the top edge, unchanged in height; the client gains exactly the frame's extra pixels
            assert_eq!(l.1, base.1);
            assert_eq!((l.2 - base.2, l.3 - base.3), (w - 800, h - 600));
        }
    }
}
