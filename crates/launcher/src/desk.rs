// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the desk picture and its sheet of paper sit in a launcher window of any size.
//!
//! The picture (tools/blender/launcher/render.py) is laid out in logical pixels: lamp, telephone and glass on the
//! left, a pen on the right, one sheet of paper between them. A larger window enlarges the whole picture. A wider
//! one stretches only the strip between the props, so nothing on the desk is distorted. A smaller window cuts off
//! the left and top edges first, which keeps the sheet large enough for the controls. Pure, so it is unit tested.

use crate::layout::Rect;

/// One desk picture: its size and the sheet's edges, in logical pixels. The file has two pixels for each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub w: f64,
    pub h: f64,
    pub paper: [f64; 4],
}

/// The simple launcher's desk.
pub const MAIN: Picture = Picture { w: 860.0, h: 600.0, paper: [207.0, 142.0, 798.0, 547.5] };
/// The larger desk of the mods window and the Individual fixes page.
pub const MODS: Picture = Picture { w: 1000.0, h: 800.0, paper: [207.0, 146.0, 938.0, 743.5] };

/// Never stretched: this much at the left (the props and the sheet's edge) and at the right (the pen).
const LEFT: f64 = 240.0;
const RIGHT: f64 = 100.0;
/// The most that may be cut off at each side.
const CROP_LEFT: f64 = 180.0;
const CROP_TOP: f64 = 96.0;
const CROP_BOTTOM: f64 = 30.0;

/// The picture placed in one window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Desk {
    pub picture: Picture,
    /// The window's client size (physical pixels).
    pub size: (i32, i32),
    /// The sheet of paper (physical pixels).
    pub paper: Rect,
    sx: f64,
    sy: f64,
    crop_left: f64,
    crop_top: f64,
}

impl Desk {
    /// Places `picture` in a client of `w` x `h` physical pixels. `need` is the sheet width the controls want
    /// (logical pixels). `close` starts with the left and top cut off, for a page that is all paper.
    pub fn new(picture: Picture, w: i32, h: i32, dpi: u32, need: i32, close: bool) -> Desk {
        let unit = f64::from(dpi.max(48)) / 96.0;
        let (lw, lh) = (f64::from(w) / unit, f64::from(h) / unit);
        let first = if close { CROP_TOP } else { 0.0 };
        let spare = picture.h - first - lh;
        let (mut crop_top, mut scale, mut squeeze) = (first, 1.0, 1.0);
        if spare <= 0.0 {
            scale = lh / (picture.h - first);
        } else {
            crop_top += spare.min(CROP_TOP - first);
            let rest = (spare - (CROP_TOP - first)).max(0.0);
            let bottom = rest.min(CROP_BOTTOM);
            // Below the smallest size the picture itself gives way a little.
            squeeze = (lh / (picture.h - crop_top - bottom)).min(1.0);
        }
        let [left, top, right, bottom] = picture.paper;
        let margins = left + picture.w - right;
        // A tall, narrow window widens the picture less than it heightens it, to leave the sheet its width.
        let across = scale.min(((lw - f64::from(need)) / (margins - CROP_LEFT)).max(1.0));
        let short = (f64::from(need) - (lw - margins * across)) / across;
        let crop_left = if close { CROP_LEFT } else { short.clamp(0.0, CROP_LEFT) };
        let (sx, sy) = (across * unit, scale * squeeze * unit);
        let x = ((left - crop_left) * sx).round() as i32;
        let y = ((top - crop_top) * sy).round() as i32;
        let paper = Rect {
            x,
            y,
            w: (f64::from(w) - (picture.w - right) * sx).round() as i32 - x,
            h: ((bottom - crop_top) * sy).round() as i32 - y,
        };
        Desk { picture, size: (w, h), paper, sx, sy, crop_left, crop_top }
    }

    /// The picture's horizontal position (logical pixels) at a window column edge.
    pub fn source_x(&self, x: f64) -> f64 {
        let (w, p) = (f64::from(self.size.0), &self.picture);
        let (left, right) = ((LEFT - self.crop_left) * self.sx, w - RIGHT * self.sx);
        if x <= left {
            x / self.sx + self.crop_left
        } else if x >= right {
            p.w - (w - x) / self.sx
        } else {
            LEFT + (x - left) / (right - left).max(1.0) * (p.w - RIGHT - LEFT)
        }
    }

    /// The picture's vertical position (logical pixels) at a window row edge.
    pub fn source_y(&self, y: f64) -> f64 {
        y / self.sy + self.crop_top
    }

    /// Physical pixels for one of the picture's own.
    pub fn scale(&self) -> f64 {
        self.sx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_natural_size_is_the_picture_itself() {
        for (p, need) in [(MAIN, 580), (MODS, 730)] {
            for dpi in [96u32, 120, 144, 192] {
                let u = f64::from(dpi) / 96.0;
                let d = Desk::new(p, (p.w * u) as i32, (p.h * u) as i32, dpi, need, false);
                for v in [0.0, 100.0, 300.0, p.w - 40.0, p.w] {
                    assert!((d.source_x(v * u) - v).abs() < 1e-6, "{v} at {dpi} dpi");
                }
                assert!((d.source_y(f64::from(d.paper.y)) - p.paper[1]).abs() < 1.0);
                assert!((d.source_x(f64::from(d.paper.right())) - p.paper[2]).abs() < 1.0);
            }
        }
    }

    #[test]
    fn every_window_size_stays_inside_the_picture_and_keeps_the_sheet_under_the_controls() {
        for (p, need, w0, h0) in [(MAIN, 580, 700, 480), (MODS, 730, 820, 620)] {
            for dpi in [96u32, 144, 192] {
                for (w, h) in [(w0, h0), (w0, 1000), (1100, h0), (1000, 800), (1920, 1040), (3000, 900)] {
                    let u = |n: i32| (n as i64 * dpi as i64 / 96) as i32;
                    let d = Desk::new(p, u(w), u(h), dpi, need, false);
                    let (mut last, mut edge) = (d.source_x(0.0), 0.0);
                    assert!(last >= -0.01 && d.source_x(f64::from(u(w))) <= p.w + 0.01);
                    assert!(d.source_y(0.0) >= -0.01 && d.source_y(f64::from(u(h))) <= p.h + 0.01, "{w}x{h}");
                    while edge < f64::from(u(w)) {
                        edge += 7.0;
                        let next = d.source_x(edge);
                        assert!(next > last, "the columns run left to right");
                        last = next;
                    }
                    // the sheet drawn by the picture and the sheet the controls use are the same one
                    for (at, want) in [(d.paper.x, p.paper[0]), (d.paper.right(), p.paper[2])] {
                        assert!((d.source_x(f64::from(at)) - want).abs() < 1.1, "{w}x{h} at {dpi}: {at}");
                    }
                    assert!((d.source_y(f64::from(d.paper.bottom())) - p.paper[3]).abs() < 1.1);
                }
            }
        }
    }

    #[test]
    fn a_page_of_paper_hides_the_props() {
        let d = Desk::new(MODS, 980, 700, 96, 730, true);
        assert!(d.paper.x < 40 && d.paper.y < 60);
        assert!(d.paper.w > 860 && d.paper.h > 580);
    }
}
