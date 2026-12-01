// SPDX-License-Identifier: GPL-3.0-or-later
//! The mod pack's panel stacking rule: every panel a mod asks for gets a place that overlaps no other panel and
//! stays inside the frame.
//!
//! Corners stack **inwards**: a top corner stacks downwards from the top edge, a bottom corner upwards from the
//! bottom edge, so the first panel of each corner keeps the corner itself and later ones line up beside the stack.
//! Panels are handed out in **registry order** (so the order is stable and documented: minimap, unit info, event
//! log), each `MARGIN` pixels from its frame edge and `GAP` from the panel it stacks against. The optional bottom
//! HUD's strip (`hud` pixels tall) is out of bounds for every panel.

use crate::overlay::{PanelCorner, PanelRect, PanelSpec};

/// The panel pack's margin from the frame's edges and the gap between two stacked panels.
pub const MARGIN: i32 = 6;
pub const GAP: i32 = 4;

/// Where the host puts the panels of `panels` (registry order: `(mod id, spec)`) in a `frame` x `hud` frame.
pub fn place_panels(frame: (i32, i32), hud: i32, panels: &[(&'static str, PanelSpec)]) -> Vec<PanelRect> {
    let (w, h) = (frame.0.max(1), frame.1.max(1));
    let bottom = (h - hud.max(0)).max(0);
    // the corner cursors: top corners grow downwards, bottom corners upwards; `col` is the column offset for a stack
    // that no longer fits (a very short frame)
    let mut top_y = [MARGIN, MARGIN];
    let mut bottom_y = [bottom - MARGIN, bottom - MARGIN];
    let mut col = [0, 0];
    let mut out = Vec::with_capacity(panels.len());
    for (id, spec) in panels {
        let (pw, ph) = (spec.w.max(1), spec.h.max(1));
        let right = matches!(spec.corner, PanelCorner::TopRight | PanelCorner::BottomRight);
        let top = matches!(spec.corner, PanelCorner::TopLeft | PanelCorner::TopRight);
        let c = usize::from(right);
        let (mut x, mut y);
        if top {
            if top_y[c] + ph > bottom {
                col[c] += pw + GAP;
                top_y[c] = MARGIN;
            }
            y = top_y[c];
            top_y[c] = y + ph + GAP;
            x = if right { w - MARGIN - pw } else { MARGIN } + col[c];
        } else {
            if bottom_y[c] - ph < h - bottom + MARGIN {
                col[c] += pw + GAP;
                bottom_y[c] = bottom - MARGIN;
            }
            y = bottom_y[c] - ph;
            bottom_y[c] = y - GAP;
            x = if right { w - MARGIN - pw } else { MARGIN } + col[c];
        }
        x = x.clamp(0, (w - pw).max(0));
        y = y.clamp(0, (h - ph).max(0));
        out.push(PanelRect { id: (*id).to_string(), x, y, w: pw, h: ph });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(w: i32, h: i32, corner: PanelCorner) -> PanelSpec {
        PanelSpec { w, h, corner }
    }

    /// The pack's default places: the minimap bottom-left, the unit info and the event log both *asking* for the
    /// top-right - and the rule puts them one under the other instead of on top of each other.
    #[test]
    fn the_default_pack_stacks_without_overlap() {
        let panels = [
            ("minimap", spec(64, 64, PanelCorner::BottomLeft)),
            ("unitinfo", spec(260, 96, PanelCorner::TopRight)),
            ("eventlog", spec(300, 120, PanelCorner::TopRight)),
        ];
        for &(w, h) in &[(800, 600), (1024, 768), (1920, 1080), (2560, 1440)] {
            for hud in [0, 40] {
                let placed = place_panels((w, h), hud, &panels);
                assert_eq!(placed.len(), 3);
                for p in &placed {
                    assert!(p.x >= 0 && p.y >= 0 && p.x + p.w <= w && p.y + p.h <= h, "{p:?} in {w}x{h} hud {hud}");
                    if hud > 0 {
                        assert!(p.y + p.h <= h - hud, "{p:?} over the bottom HUD in {w}x{h}");
                    }
                }
                for (i, a) in placed.iter().enumerate() {
                    for b in placed.iter().skip(i + 1) {
                        assert!(!a.overlaps(b), "{} and {} overlap in {w}x{h}: {a:?} {b:?}", a.id, b.id);
                    }
                }
                // the first panel of a corner keeps the corner
                let mm = placed.iter().find(|p| p.id == "minimap").unwrap();
                assert_eq!((mm.x, mm.y), (MARGIN, h - hud - MARGIN - 64), "the minimap keeps the bottom-left corner");
                let ui = placed.iter().find(|p| p.id == "unitinfo").unwrap();
                assert_eq!((ui.x, ui.y), (w - MARGIN - ui.w, MARGIN), "the unit info keeps the top-right corner");
                let ev = placed.iter().find(|p| p.id == "eventlog").unwrap();
                assert_eq!(ev.y, MARGIN + ui.h + GAP, "the event log stacks under the unit info");
            }
        }
    }

    /// Every corner stacks inwards, and all four panels together still never overlap at any of the sizes.
    #[test]
    fn each_corner_stacks_inwards() {
        let panels = [
            ("a", spec(100, 50, PanelCorner::TopLeft)),
            ("b", spec(100, 50, PanelCorner::TopLeft)),
            ("c", spec(100, 50, PanelCorner::TopRight)),
            ("d", spec(100, 50, PanelCorner::BottomLeft)),
            ("e", spec(100, 50, PanelCorner::BottomLeft)),
            ("f", spec(100, 50, PanelCorner::BottomRight)),
        ];
        let placed = place_panels((800, 600), 0, &panels);
        let at = |id: &str| placed.iter().find(|p| p.id == id).unwrap();
        assert_eq!((at("a").x, at("a").y), (MARGIN, MARGIN));
        assert_eq!(at("b").y, MARGIN + 50 + GAP, "the second of a corner stacks below the first");
        assert_eq!((at("c").x, at("c").y), (800 - MARGIN - 100, MARGIN));
        assert_eq!((at("f").x, at("f").y), (800 - MARGIN - 100, 600 - MARGIN - 50));
        assert_eq!(at("e").y, 600 - MARGIN - 50 - GAP - 50, "bottom corners stack upwards");
        for (i, a) in placed.iter().enumerate() {
            for b in placed.iter().skip(i + 1) {
                assert!(!a.overlaps(b), "{} and {} overlap: {a:?} {b:?}", a.id, b.id);
            }
        }
        // the bottom HUD pushes the bottom stacks up
        let with_hud = place_panels((800, 600), 40, &panels);
        let f = with_hud.iter().find(|p| p.id == "f").unwrap();
        assert_eq!(f.y, 600 - 40 - MARGIN - 50);
    }

    /// A frame too short for the stack wraps into a second column instead of running off the frame.
    #[test]
    fn a_full_stack_wraps_instead_of_leaving_the_frame() {
        let panels = [
            ("a", spec(100, 200, PanelCorner::TopLeft)),
            ("b", spec(100, 200, PanelCorner::TopLeft)),
            ("c", spec(100, 200, PanelCorner::TopLeft)),
        ];
        let placed = place_panels((800, 480), 0, &panels);
        for p in &placed {
            assert!(p.x >= 0 && p.y >= 0 && p.x + p.w <= 800 && p.y + p.h <= 480, "{p:?}");
        }
        for (i, a) in placed.iter().enumerate() {
            for b in placed.iter().skip(i + 1) {
                assert!(!a.overlaps(b), "{} and {} overlap: {a:?} {b:?}", a.id, b.id);
            }
        }
    }
}
