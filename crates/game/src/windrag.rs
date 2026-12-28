// SPDX-License-Identifier: GPL-3.0-or-later
//! Window drags and resizes of the base window (vtable 0x7822A8, docs/systems/ui.md "Window classes"): the hit test
//! `Window_hit_test` 0x735820 (slot 10) and the slots `Window_update` 0x7368C0 calls every frame:
//!
//! - slot 12 `Window_drag_begin` 0x7360C0, while the left button is held (`DAT_007B3B70`), no drag / right drag /
//!   resize runs (`+0x88` / `+0x8C` / `+0x90`) and the window can be dragged (`+0x2C`): when the window is active
//!   (`+0x0C`), the mouse is not captured (`DAT_007B3B7C`) and its zone `+0x94` is the title bar's 0x192, `+0x88` = 1,
//!   anchor `+0x98/+0x9C` = the mouse, capture on;
//! - slot 15 `Window_resize_begin` 0x7361E0 (same conditions with `+0x30`, resizable): zone 1..8 (an edge or a
//!   corner) -> `+0x90` = 1, anchor, capture;
//! - slot 13 `Window_drag_move` 0x736110 (every frame while `+0x88`): x = x − (anchor x & 0xFFFC) + mouse x, y = y −
//!   anchor y + mouse y, clamped to `+0x70..+0x74 − w` / `+0x68..+0x6C − h`, anchor = the mouse, then slot 9;
//! - slot 16 `Window_resize_move` 0x736230 (every frame while `+0x90`, [`resize_step`]);
//! - slot 14 `Window_drag_end` 0x7361B0 / slot 17 `Window_resize_end` 0x7366F0 once the button is up (the move of that
//!   frame runs first): `+0x88` / `+0x90` = 0, capture off; the resize end also puts the mouse on the anchor
//!   (0x62EB10 + `SetCursorPos`).
//!
//! Slot 9 (`Window_moved` 0x736B90, after every step) rounds x and the client width down to 4s for a sprite frame
//! (`+0x48` = −1), so a drag moves the window by whole 4s. The limits come from `Window_base_ctor` 0x736DA0:
//! y ≥ 0, y ≤ ctor h + screen h − h, x ≥ −ctor w, x ≤ ctor w + screen w − w.
//!
//! The building window (0x6B0380), person popup (0x4A89E0), message boxes (0x4A5480: the week-end box, the quit box,
//! the week-processing box) and the help window (0x589AA0) use these base slots (vtables 0x7811A8, 0x77EBC8,
//! 0x77EAF8 / 0x77E340 / 0x7802F8 / 0x782700, 0x77FEA8); the building window and the popup are also resizable
//! (`+0x30` = 1). The Tagged Characters window (ctor 0x68C320: `+0x2C` = 1, `+0x30` = 0) overrides slot 13 with
//! 0x68E980 (the base move, then its list child `+0x114` moved by the same delta through its slot +0x68 0x737D70)
//! and slot 16 with 0x68E9E0 (only a call of the base 0x736230; it is not resizable anyway). The message log
//! (vtable 0x781030) overrides slot 14 with 0x69CBD0: the base end, then 0x482E30 stores the frame's x / y in the
//! game's message-log object (game `+0x24D0` -> `+0xD0/+0xD4`), so the next log window opens there.


use crate::gfx::Art;

/// Border sizes of the sprite frame (`+0x48` = −1): left / right = widths of `Sprites.spr` frames 3 / 4, title =
/// height of frame 2, edge = height of frame 7 (the top / bottom edge band of the hit test).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Borders {
    pub left: i32,
    pub right: i32,
    pub title: i32,
    pub edge: i32,
}

impl Borders {
    pub const DEFAULT: Borders = Borders { left: 4, right: 4, title: 21, edge: 4 };

    pub fn of(art: &Art) -> Borders {
        let w = |i: usize, d: i32| art.sprites.get(i).map_or(d, |s| i32::from(s.w));
        let h = |i: usize, d: i32| art.sprites.get(i).map_or(d, |s| i32::from(s.h));
        Borders { left: w(3, 4), right: w(4, 4), title: h(2, 21), edge: h(7, 4) }
    }
}

/// The drag limits `+0x68` (min y), `+0x6C` (max y), `+0x70` (min x), `+0x74` (max x).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub min_y: i32,
    pub max_y: i32,
    pub min_x: i32,
    pub max_x: i32,
}

impl Limits {
    /// `Window_base_ctor` 0x736DA0 for a client of w x h (after its own clamps) on a screen of `screen`.
    pub fn new(w: i32, h: i32, screen: (i32, i32)) -> Limits {
        let (w, h) = ctor_size(w, h, screen);
        Limits { min_y: 0, max_y: h + screen.1, min_x: -w, max_x: w + screen.0 }
    }
}

/// 0x736DA0's size clamps: at least 0x20, a size above the screen's becomes the screen's − 0x20.
fn ctor_size(w: i32, h: i32, screen: (i32, i32)) -> (i32, i32) {
    let c = |v: i32, s: i32| if v < 0x20 { 0x20 } else if v > s { s - 0x20 } else { v };
    (c(w, screen.0), c(h, screen.1))
}

/// A window's frame top-left `+0x60/+0x64`, client size `+0x58/+0x5C` and limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geom {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub lim: Limits,
}

impl Geom {
    /// 0x736DA0 for `Window_open`(x, y, w, h): negative x / y become 0, the size clamps, the limits.
    pub fn new(x: i32, y: i32, w: i32, h: i32, screen: (i32, i32)) -> Geom {
        let (cw, ch) = ctor_size(w, h, screen);
        Geom { x: x.max(0), y: y.max(0), w: cw, h: ch, lim: Limits::new(w, h, screen) }
    }

    /// [`hit_test`] of this window.
    pub fn hit(&self, b: Borders, style: i32, mx: i32, my: i32) -> u32 {
        hit_test((self.x, self.y, self.w, self.h), b, style, mx, my)
    }

    /// GU40: keep the original list layout as the minimum. When dragging a left or top edge,
    /// keep the opposite edge fixed even when the pointer goes past the minimum.
    pub fn list_minimum(&mut self, old: (i32, i32), min: (i32, i32)) {
        if self.x != old.0 {
            self.x -= (min.0 - self.w).max(0);
        }
        if self.y != old.1 {
            self.y -= (min.1 - self.h).max(0);
        }
        self.w = self.w.max(min.0);
        self.h = self.h.max(min.1);
    }

    /// `Window_moved` 0x736B90 for a sprite frame: x and the client width rounded down to 4s.
    pub fn moved(&mut self) {
        self.x &= !3;
        self.w &= !3;
    }
}

/// The edge flags `+0x78` (left), `+0x7C` (right), `+0x80` (top), `+0x84` (bottom) of the hit test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub l: bool,
    pub r: bool,
    pub t: bool,
    pub b: bool,
}

impl Edges {
    /// The zone 1..8 of 0x735820 for these flags (0 for none): 1 left + top, 2 left + bottom, 3 right + top, 4 right +
    /// bottom, 5 left, 6 right, 7 top, 8 bottom.
    pub fn zone(self) -> u32 {
        match (self.l, self.r, self.t, self.b) {
            (true, _, true, _) => 1,
            (true, _, _, true) => 2,
            (_, true, true, _) => 3,
            (_, true, _, true) => 4,
            (true, ..) => 5,
            (_, true, ..) => 6,
            (_, _, true, _) => 7,
            (_, _, _, true) => 8,
            _ => 0,
        }
    }

    /// The flags of zone 1..8 (the hit test sets exactly these: a window is at least 0x20 wide and high).
    pub fn of_zone(zone: u32) -> Edges {
        let (l, r, t, b) = match zone {
            1 => (true, false, true, false),
            2 => (true, false, false, true),
            3 => (false, true, true, false),
            4 => (false, true, false, true),
            5 => (true, false, false, false),
            6 => (false, true, false, false),
            7 => (false, false, true, false),
            8 => (false, false, false, true),
            _ => (false, false, false, false),
        };
        Edges { l, r, t, b }
    }
}

/// `Window_hit_test` 0x735820 with no icon strip (`+0x40` = 0) for a window of corner style `style` (`+0x44`) and
/// the mouse at (mx, my), not captured: 0 outside (the frame and one pixel more on the right / bottom), an edge
/// zone 1..8 (left: the left border; right: the right border and the client's last 3 columns; top: the edge band of
/// the title bar; bottom: the bottom border and the client's last 3 rows), 9 the client, then in the title bar 400
/// (the close box, 0x19 wide from the left border; not for style 3), 0x191 (the next 0x19 for styles 0 / 1), else
/// the drag zone 0x192.
/// `r` = frame x, y and client w, h.
pub fn hit_test(r: (i32, i32, i32, i32), b: Borders, style: i32, mx: i32, my: i32) -> u32 {
    let (x, y, w, h) = r;
    if mx < x || mx > x + w + b.left + b.right || my < y || my > y + h + b.title + b.edge {
        return 0;
    }
    let e = Edges { l: mx < x + b.left, r: mx > x + w + b.left - 4, t: my < y + b.edge, b: my > y + h + b.title - 4 };
    match e.zone() {
        0 => {}
        z => return z,
    }
    if my >= y + b.title {
        return 9;
    }
    let lc = mx - x - b.left;
    if lc < 0x19 && style != 3 {
        400
    } else if lc < 0x32 && (style == 0 || style == 1) {
        0x191
    } else {
        0x192
    }
}

/// [`hit_test`] of a window with a title-bar button strip `+0x40` (`WindowIcons.spr` frame `+0x40 − 1`, of size
/// `strip` = (w, h), drawn at the client origin; `r`'s h is the whole client `+0x5C`, strip included): the client
/// zone 9 starts below the strip (my > y + title + strip h); on the strip row (y + title < my ≤ y + title + strip
/// h) lx = mx − x − left > strip w gives 0xB, else zone 100 + lx / 24 ([`strip_tip_pos`] is where its tooltip
/// goes, `+0x104/+0x108`). The edges, close box and title bar are tested first as without a strip.
pub fn hit_test_strip(r: (i32, i32, i32, i32), b: Borders, style: i32, strip: (i32, i32), mx: i32, my: i32) -> u32 {
    let (x, y, _, _) = r;
    let z = hit_test(r, b, style, mx, my);
    if !matches!(z, 9 | 400 | 0x191 | 0x192) {
        return z;
    }
    let (sw, sh) = strip;
    let lx = mx - x - b.left;
    if my > y + b.title + sh {
        9
    } else if my > y + b.title {
        if sw < lx {
            0xB
        } else {
            100 + (lx / 24) as u32
        }
    } else if lx < 0x19 && style != 3 {
        400
    } else if lx < 0x32 && (style == 0 || style == 1) {
        0x191
    } else {
        0x192
    }
}

/// The tooltip position 0x735820 stores for strip zone `zone`: `+0x104` = x + left + 24 (zone − 100), `+0x108` =
/// y + title + strip h + 0xF.
pub fn strip_tip_pos(x: i32, y: i32, b: Borders, strip_h: i32, zone: u32) -> (i32, i32) {
    (x + b.left + 24 * (zone as i32 - 100), y + b.title + strip_h + 0xF)
}

/// The front end's draggable windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The help text window (type 0xB).
    Help,
    /// The week-end box (type 0x12).
    WeekBox,
    /// Person popup i (type 6).
    Popup(usize),
    /// Building window i (type 10).
    Building(usize),
    /// The Tagged Characters window (type 8; its slot 13 is 0x68E980, the base move plus the list child's).
    Tagged,
    /// The quit box (type 0x11, a message box: base slots, not resizable).
    Quit,
    /// The message log window (type 0x15; slot 14 0x69CBD0 also stores where the next one opens, msglog.rs).
    Log,
    /// The map legend (type 0xC / 0x17; slot 13 0x544E90 moves its edit box and list too, legend.rs).
    Legend,
    /// The lieutenant list of Lieutenant's Area (type 3: draggable `+0x2C` = 1, not resizable, ctor 0x700590;
    /// organiser/mapwins.rs).
    LtList,
}

/// A drag or resize in progress: the kind and the anchor `+0x98/+0x9C`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drag {
    pub kind: Kind,
    pub anchor: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `+0x88`: moving by the title bar.
    Move,
    /// `+0x90`: resizing by these edges (a corner promotion of 0x736230 adds one).
    Resize(Edges),
    /// GU40: the pressed edges, original geometry and visible UI bounds stay fixed until release.
    ListResize { edges: Edges, start: Geom, bounds: (i32, i32, i32, i32) },
}

impl Drag {
    /// Slot 12 / 15 for a press on `zone` (the hit test's): the title bar 0x192 of a draggable window starts a move,
    /// an edge of a resizable one a resize; None otherwise.
    pub fn begin(zone: u32, draggable: bool, resizable: bool, mx: i32, my: i32) -> Option<Drag> {
        let kind = match zone {
            0x192 if draggable => Kind::Move,
            1..=8 if resizable => Kind::Resize(Edges::of_zone(zone)),
            _ => return None,
        };
        Some(Drag { kind, anchor: (mx, my) })
    }

    /// GU40 only. The original resize slot updates its anchor and can promote an edge to a
    /// corner. That assumes a relative mouse which the game can warp back to each limit.
    /// Our list windows use absolute pointer positions and their own layout minima instead.
    pub fn track_list(&mut self, start: Geom, bounds: (i32, i32, i32, i32)) {
        if let Kind::Resize(edges) = self.kind {
            self.kind = Kind::ListResize { edges, start, bounds };
        }
    }

    pub fn resizing(&self) -> bool {
        !matches!(self.kind, Kind::Move)
    }

    /// The zone the cursor shows while this runs (`DAT_0080CA10`, kept while the button is held; a corner promotion
    /// sets it): 0x192 for a move, the edges' zone for a resize.
    pub fn zone(&self) -> u32 {
        match self.kind {
            Kind::Move => 0x192,
            Kind::Resize(e) | Kind::ListResize { edges: e, .. } => e.zone(),
        }
    }

    /// One frame with the mouse at (mx, my): slot 13 or 16. Returns where the original puts the mouse (`SetCursorPos`)
    /// when it moves it.
    pub fn step(&mut self, g: &mut Geom, b: Borders, screen: (i32, i32), mx: i32, my: i32) -> Option<(i32, i32)> {
        match &mut self.kind {
            Kind::Move => {
                move_step(g, &mut self.anchor, mx, my);
                None
            }
            Kind::Resize(e) => resize_step(g, e, &mut self.anchor, b, screen, mx, my),
            Kind::ListResize { edges, start, bounds } => {
                *g = *start;
                let (left, top, right, bottom) = *bounds;
                // Round the displacement, not the pointer: a press anywhere in the grip
                // starts at zero. Keep the whole frame visible, including its borders.
                if edges.l || edges.r {
                    let dx = (mx - self.anchor.0 + 2) & !3;
                    let max = if edges.l { start.x + start.w - left } else { right - start.x - b.left - b.right };
                    g.w = (start.w + if edges.l { -dx } else { dx }).clamp(0, max.max(0) & !3);
                    if edges.l {
                        g.x += start.w - g.w;
                    }
                }
                if edges.t || edges.b {
                    let dy = my - self.anchor.1;
                    let max = if edges.t { start.y + start.h - top } else { bottom - start.y - b.title - b.edge };
                    g.h = (start.h + if edges.t { -dy } else { dy }).clamp(0, max.max(0));
                    if edges.t {
                        g.y += start.h - g.h;
                    }
                }
                // The list applies its current natural minimum (Geom::list_minimum).
                None
            }
        }
    }

    /// Slot 14 / 17 once the button is up: where the mouse goes (the resize end puts it on the anchor).
    pub fn end(self) -> Option<(i32, i32)> {
        matches!(self.kind, Kind::Resize(_)).then_some(self.anchor)
    }
}

/// `Window_drag_move` 0x736110 (with slot 9, [`Geom::moved`]).
pub fn move_step(g: &mut Geom, anchor: &mut (i32, i32), mx: i32, my: i32) {
    g.x = g.x - (anchor.0 & 0xFFFC) + mx;
    g.y = g.y - anchor.1 + my;
    if g.lim.max_x - g.w < g.x {
        g.x = g.lim.max_x - g.w;
    }
    if g.x < g.lim.min_x {
        g.x = g.lim.min_x;
    }
    if g.lim.max_y - g.h < g.y {
        g.y = g.lim.max_y - g.h;
    }
    if g.y < g.lim.min_y {
        g.y = g.lim.min_y;
    }
    *anchor = (mx, my);
    g.moved();
}

/// `Window_resize_move` 0x736230 (mouse x rounded down to 4s). First the corner promotions: while dragging the left
/// or right edge, a mouse at / below the frame's bottom (or at / above its top) adds the bottom (top) edge; while
/// dragging the top or bottom edge, a mouse at / left of the frame's left (at / right of its right) adds that edge;
/// the mouse is then put on the new corner, which becomes the anchor, and nothing else happens this frame.
/// Otherwise the dragged edges follow the mouse; a client narrower / lower than 0x60, or wider than screen w − 6 /
/// higher than screen h − 0x18 keeps that axis as it was and puts the mouse back on the anchor on it, else that
/// anchor coordinate becomes the mouse's. Slot 9 rounds x and w down to 4s.
pub fn resize_step(g: &mut Geom, e: &mut Edges, anchor: &mut (i32, i32), b: Borders, screen: (i32, i32), mx: i32, my: i32) -> Option<(i32, i32)> {
    let (x0, y0, w0, h0) = (g.x, g.y, g.w, g.h);
    let right = x0 + b.left + b.right + w0;
    let bottom = y0 + b.edge + b.title + h0;
    let mx = mx & 0xFFFC;
    let mut corner = |flag: &mut bool, at: (i32, i32)| {
        *flag = true;
        *anchor = at;
        Some(at)
    };
    if e.l {
        if !e.b && bottom <= my {
            return corner(&mut e.b, (x0, bottom));
        }
        if !e.t && my <= y0 {
            return corner(&mut e.t, (x0, y0));
        }
    }
    if e.r {
        if !e.b && bottom <= my {
            return corner(&mut e.b, (right, bottom));
        }
        if !e.t && my <= y0 {
            return corner(&mut e.t, (right, y0));
        }
    }
    if e.t {
        if !e.l && mx <= x0 {
            return corner(&mut e.l, (x0, y0));
        }
        if !e.r && right <= mx {
            return corner(&mut e.r, (right, y0));
        }
    }
    if e.b {
        if !e.l && mx <= x0 {
            return corner(&mut e.l, (x0, bottom));
        }
        if !e.r && right <= mx {
            return corner(&mut e.r, (right, bottom));
        }
    }
    let (ax, ay) = *anchor;
    if e.r {
        g.w += mx - ax;
    }
    if e.b {
        g.h += my - ay;
    }
    if e.l {
        g.x = mx - ax + x0;
        g.w += ax - mx;
    }
    if e.t {
        g.y = my - ay + y0;
        g.h += ay - my;
    }
    let (mut keep_x, mut keep_y) = (false, false);
    if g.w < 0x60 {
        (g.x, g.w, keep_x) = (x0, w0, true);
    }
    if g.h < 0x60 {
        (g.y, g.h, keep_y) = (y0, h0, true);
    }
    if screen.0 - 6 < g.w {
        (g.x, g.w, keep_x) = (x0, w0, true);
    }
    if screen.1 - 0x18 < g.h {
        (g.y, g.h, keep_y) = (y0, h0, true);
    }
    // 0x62EB30 / 0x62EB50: the mouse back on the anchor's x / y
    let warp = (keep_x || keep_y).then_some((if keep_x { ax } else { mx }, if keep_y { ay } else { my }));
    if !keep_x {
        anchor.0 = mx;
    }
    if !keep_y {
        anchor.1 = my;
    }
    g.moved();
    warp
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: (i32, i32) = (800, 600);

    fn bwin() -> Geom {
        // the building window's first place: frame (4, 47), client 224 x 259
        Geom::new(4, 47, 224, 259, S)
    }

    #[test]
    fn hit_test_zones() {
        let g = bwin();
        let b = Borders::DEFAULT;
        let z = |x, y| g.hit(b, 2, x, y);
        // outside, one pixel past the frame on the right / bottom still inside
        assert_eq!([z(3, 100), z(4 + 232 + 1, 100), z(100, 46), z(100, 47 + 284 + 1)], [0, 0, 0, 0]);
        assert_eq!(z(4 + 232, 100), 6);
        assert_eq!(z(100, 47 + 284), 8);
        // corners and edges
        assert_eq!([z(4, 47), z(5, 330), z(235, 48), z(235, 330), z(6, 200), z(233, 200), z(100, 50), z(100, 328)], [1, 2, 3, 4, 5, 6, 7, 8]);
        // the client's last 3 columns are the right edge, x + w + 4 - 4 = 228
        assert_eq!([z(228, 200), z(229, 200)], [9, 6]);
        // title bar: close box, then the drag zone (style 2 has no 0x191)
        assert_eq!([z(8, 60), z(8 + 0x18, 60), z(8 + 0x19, 60), z(8 + 0x30, 60), z(150, 67), z(150, 68)], [400, 400, 0x192, 0x192, 0x192, 9]);
        // styles 0 / 1: 0x191 for the next 0x19; style 3: no close box
        assert_eq!(g.hit(b, 0, 8 + 0x20, 60), 0x191);
        assert_eq!(hit_test((4, 47, 224, 259), b, 3, 8, 60), 0x192);
    }

    #[test]
    fn drag_moves_by_fours_and_clamps() {
        let mut g = bwin();
        assert_eq!(g.lim, Limits { min_y: 0, max_y: 259 + 600, min_x: -224, max_x: 224 + 800 });
        let mut d = Drag::begin(0x192, true, true, 103, 60).unwrap();
        // the frame of the press: x − (103 & ~3) + 103 = x + 3, rounded down to 4
        assert_eq!(d.step(&mut g, Borders::DEFAULT, S, 103, 60), None);
        assert_eq!((g.x, g.y, d.anchor), (4, 47, (103, 60)));
        // a still mouse does not creep (slot 9 rounds the 3 off again)
        for _ in 0..5 {
            d.step(&mut g, Borders::DEFAULT, S, 103, 60);
        }
        assert_eq!((g.x, g.y), (4, 47));
        d.step(&mut g, Borders::DEFAULT, S, 150, 75);
        assert_eq!((g.x, g.y), (52, 62));
        d.step(&mut g, Borders::DEFAULT, S, 151, 76);
        assert_eq!((g.x, g.y), (52, 63));
        // x ≤ screen w (max x − w), y ≤ screen h; x ≥ −w, y ≥ 0
        d.step(&mut g, Borders::DEFAULT, S, 5000, 5000);
        assert_eq!((g.x, g.y), (800, 600));
        d.step(&mut g, Borders::DEFAULT, S, 0, 0);
        assert_eq!((g.x, g.y), (-224, 0));
        assert_eq!(d.end(), None);
        // not on the title bar / not draggable: no drag
        assert_eq!(Drag::begin(9, true, true, 0, 0), None);
        assert_eq!(Drag::begin(0x192, false, true, 0, 0), None);
        assert_eq!(Drag::begin(6, true, false, 0, 0), None);
    }

    #[test]
    fn gu40_uses_the_press_not_the_previous_frame() {
        let start = Geom::new(120, 90, 160, 75, S);
        let b = Borders::DEFAULT;
        // A cropped view, a short list and a press not aligned to a four-pixel boundary.
        let bounds = (40, 30, 609, 420);
        for zone in 1..=8 {
            let e = Edges::of_zone(zone);
            let ax = if e.l { 121 } else if e.r { 287 } else { 201 };
            let ay = if e.t { 91 } else if e.b { 189 } else { 140 };
            assert_eq!(start.hit(b, 1, ax, ay), zone);
            let mut d = Drag::begin(zone, true, true, ax, ay).unwrap();
            d.track_list(start, bounds);
            let mut g = start;
            let mut frame = |dx, dy| {
                let old = (g.x, g.y);
                assert_eq!(d.step(&mut g, b, S, ax + dx, ay + dy), None);
                g.list_minimum(old, (132, 51));
                assert_eq!((d.zone(), d.anchor), (zone, (ax, ay)));
                assert_eq!(if e.l { g.x + g.w } else { g.x }, if e.l { 280 } else { 120 });
                assert_eq!(if e.t { g.y + g.h } else { g.y }, if e.t { 165 } else { 90 });
                g
            };
            assert_eq!(frame(0, 0), start);
            let (sx, sy) = (if e.l { -1 } else { 1 }, if e.t { -1 } else { 1 });
            let slow = frame(4 * sx, sy);
            assert_eq!(slow.w, if e.l || e.r { 164 } else { 160 });
            assert_eq!(slow.h, if e.t || e.b { 76 } else { 75 });
            assert_eq!(frame(4 * sx, sy), slow);
            let max = frame(2000 * sx, 2000 * sy);
            assert_eq!(max.w, if e.l { 240 } else if e.r { 480 } else { 160 });
            assert_eq!(max.h, if e.t { 135 } else if e.b { 305 } else { 75 });
            assert_eq!(frame(2000 * sx, 2000 * sy), max);
            let min = frame(-2000 * sx, -2000 * sy);
            assert_eq!(min.w, if e.l || e.r { 132 } else { 160 });
            assert_eq!(min.h, if e.t || e.b { 51 } else { 75 });
            assert_eq!(frame(-1900 * sx, -1900 * sy), min);
            assert_eq!(frame(4 * sx, sy), slow);
            assert_eq!(frame(0, 0), start);
            assert_eq!(d.end(), None);
        }
    }

    #[test]
    fn resize_edges_limits_and_corners() {
        let b = Borders::DEFAULT;
        let mut g = bwin();
        // the right edge: the width follows the mouse rounded down to 4s
        let mut d = Drag::begin(6, true, true, 232, 200).unwrap();
        assert_eq!(d.zone(), 6);
        assert_eq!(d.step(&mut g, b, S, 232, 200), None);
        assert_eq!((g.x, g.w), (4, 224));
        d.step(&mut g, b, S, 263, 210);
        assert_eq!((g.w, g.h, d.anchor), (252, 259, (260, 210)));
        // narrower than 0x60: the width stays, the mouse goes back to the anchor's x
        assert_eq!(d.step(&mut g, b, S, 40, 211), Some((260, 211)));
        assert_eq!((g.w, d.anchor), (252, (260, 211)));
        // below the frame's bottom (47 + 4 + 21 + 259 = 331): the bottom edge joins, the mouse on the corner
        assert_eq!(d.step(&mut g, b, S, 270, 340), Some((4 + 8 + 252, 331)));
        assert_eq!((d.zone(), d.anchor, g.h), (4, (264, 331), 259));
        d.step(&mut g, b, S, 284, 351);
        assert_eq!((g.w, g.h), (272, 279));
        assert_eq!(d.end(), Some((284, 351)));
        // the left edge moves x and keeps the right side
        let mut g = bwin();
        let mut d = Drag::begin(5, true, true, 4, 200).unwrap();
        d.step(&mut g, b, S, 4, 200);
        d.step(&mut g, b, S, 25, 200);
        assert_eq!((g.x, g.w), (24, 204));
        // the top edge: y and h
        let mut g = bwin();
        let mut d = Drag::begin(7, true, true, 100, 48).unwrap();
        d.step(&mut g, b, S, 100, 30);
        assert_eq!((g.y, g.h), (29, 277));
        // higher than screen h − 0x18 is refused
        let mut g = Geom::new(0, 0, 300, 560, S);
        let mut d = Drag::begin(8, true, true, 100, 583).unwrap();
        assert_eq!(d.step(&mut g, b, S, 100, 600), Some((100, 583)));
        assert_eq!(g.h, 560);
    }
}
