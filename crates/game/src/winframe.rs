// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame of the game's windows, `Window_draw_frame` 0x736FA0 (base class of the window types, ctor 0x736DA0),
//! in its sprite form (window `+0x48` = -1): pieces of `graphics\Sprites.spr` (global 0x80C818, loaded by
//! `UI_load_sprites` 0x62C6D0). The window's `+0x60/+0x64` = frame top-left, `+0x58/+0x5C` = client size; the border
//! is the width of frame 3 (4) on the left / right and the height of frame 2 (21) at the top, so the client starts at
//! (x + 4, y + 21) (`+0xB8/+0xBC`, set at the end of 0x736FA0) and the frame is (w + 8) x (h + 25).
//!
//! Pieces, in drawing order (each blitted with index 0 transparent, `Sprite_draw` 0x6A0820 at x + sprite x offset):
//! 1. top-left corner by the style `+0x44`: 0 -> frame 0x10, 1 -> 0, 2 -> 0x11 (building window), other -> 0x12;
//!    top-right frame 1 at (r - 32, y), bottom-left 5 at (x, b - 32), bottom-right 6 at (r - 32, b - 32), where
//!    r = x + 4 + w and b = y + 21 + h;
//! 2. the sides: frame 3 at x and frame 4 at r, from y + 21 every 32 pixels, `(h - 1) / 32` times (h % 32 == 0:
//!    h / 32 - 1, else h / 32);
//! 3. the top / bottom edges, clipped on the right at r - 32 (the top-right corner): from x + 36 every 32 pixels,
//!    `(w - 1) / 32 - 1` times; frame 7 (bottom) at b each time, frame 2 (top) at y from the second time on (the
//!    68-pixel top-left corner covers the first).
//!
//! Not ported: the plain form (`+0x48` >= 0: a filled rectangle 0x5D0240 of colour `+0x4C`, border `+0x48`), the
//! title text `+0xEC` (font 0x80C3CC, alignment `+0xF4`: 1 left, 2 right, else centred) and the icon strip `+0x40`
//! (frame `+0x40 - 1` of `WindowIcons.spr` 0x80CA24 at the client origin, then its frame 8 (32 x 24) repeated to
//! the right; the client then starts below it) with the zone highlights of `+0x94`. The building window's ctor
//! 0x6B0380 sets `+0x40` = 0; run 50 f found no writer of 7 and called its strip (and the 0x737990 button states
//! that 0x6B09B0 draws only when `+0x40` == 7) cut. **Run 70 f: that search missed the setters by window index**:
//! 0x62EA80 (`Window_set_strip`) stores through 0x7357C0 = window + 8, so its `[EAX+0x38]` is `+0x40`; its callers
//! include `Popups_add_person` (4: the person popup strip, now drawn, person_popup.rs) and `BuildingWindow_refresh`
//! 0x6B10A0 (7 at 0x6B1570 when `+0x150`, the player's gang controls the tile, else 0 at 0x6B1806; drawn since run
//! 70 h, building_win.rs). The other callers set the views' toolbars 1 / 2 / 3 (toolbar.rs) and the organiser's map
//! windows 0 (ui.md "`Window_set_strip` 0x62EA80 callers"). 0x62E5E0 (the organiser's) writes `+0x48`.

use crate::gfx::Frame;
use formats::spr::Sprite;

/// One piece: sprite frame, position, right clip (exclusive; `None` = the screen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub frame: usize,
    pub x: i32,
    pub y: i32,
    pub clip_right: Option<i32>,
}

/// Top-left corner frame of the style `+0x44`.
pub fn corner(style: i32) -> usize {
    match style {
        0 => 0x10,
        1 => 0,
        2 => 0x11,
        _ => 0x12,
    }
}

/// Left border (frame 3 width) and top border (frame 2 height) of `Sprites.spr`.
pub const LEFT: i32 = 4;
pub const TOP: i32 = 21;

/// The pieces of 0x736FA0 for a frame at (x, y) around a w x h client (border sizes `LEFT` / `TOP`).
pub fn pieces(x: i32, y: i32, w: i32, h: i32, style: i32) -> Vec<Piece> {
    let p = |frame, x, y| Piece { frame, x, y, clip_right: None };
    let r = x + LEFT + w;
    let b = y + TOP + h;
    let mut out = vec![p(corner(style), x, y), p(1, r - 32, y), p(5, x, b - 32), p(6, r - 32, b - 32)];
    // C division (towards zero) as the original's shifts with the sign fix.
    let sides = if h % 32 == 0 { h / 32 - 1 } else { h / 32 };
    for i in 0..sides.max(0) {
        out.push(p(3, x, y + TOP + 32 * i));
        out.push(p(4, r, y + TOP + 32 * i));
    }
    let clip = Some(r - 32);
    let n = if w % 32 == 0 { w / 32 - 2 } else { w / 32 - 1 };
    for i in 0..n.max(0) {
        let px = x + LEFT + 32 + 32 * i;
        if i > 0 {
            out.push(Piece { frame: 2, x: px, y, clip_right: clip });
        }
        out.push(Piece { frame: 7, x: px, y: b, clip_right: clip });
    }
    out
}

/// Draws the frame; does nothing when `Sprites.spr` is missing.
pub fn draw(f: &mut Frame, rgb: &[u32; 256], sprites: &[Sprite], x: i32, y: i32, w: i32, h: i32, style: i32) {
    if sprites.len() <= 0x12 {
        return;
    }
    let saved = f.clip;
    for pc in pieces(x, y, w, h, style) {
        f.clip = match pc.clip_right {
            Some(cr) => (saved.0, saved.1, saved.2.min(cr), saved.3),
            None => saved,
        };
        f.sprite(rgb, &sprites[pc.frame], pc.x, pc.y);
    }
    f.clip = saved;
}

/// The icon strip `+0x40` of 0x736FA0 for a frame at (fx, fy) with client width `cw`: `WindowIcons.spr` frame
/// `strip − 1` at (fx + 4, fy + 21), then its frame 8 (32 x 24) every 32 pixels from strip width / 32 to `cw` / 32
/// (inclusive unless `cw` is a multiple of 32), all clipped at the client's right edge (`+0xB0`); then the button
/// under the held mouse (`held`, see [`held_button`]).
pub fn draw_strip(f: &mut Frame, rgb: &[u32; 256], icons: &[Sprite], strip: usize, fx: i32, fy: i32, cw: i32, held: Option<u32>) {
    let Some(sp) = strip.checked_sub(1).and_then(|i| icons.get(i)) else { return };
    let saved = f.clip;
    f.clip = (saved.0, saved.1, saved.2.min(fx + LEFT + cw), saved.3);
    let (x0, y0) = (fx + LEFT, fy + TOP);
    f.sprite(rgb, sp, x0, y0);
    let (from, to) = (i32::from(sp.w) / 32, if cw % 32 == 0 { cw / 32 - 1 } else { cw / 32 });
    if let Some(t) = icons.get(8) {
        for k in from..=to {
            f.sprite(rgb, t, x0 + 32 * k, y0);
        }
    }
    if let Some((fr, z)) = held.and_then(|z| held_button(strip, z).map(|fr| (fr, z))) {
        if let Some(b) = icons.get(fr) {
            f.sprite(rgb, b, x0 + 24 * (z as i32 - 100), y0);
        }
    }
    f.clip = saved;
}

/// The title `+0xEC` of 0x736FA0 (text set by `Window_set_title` 0x7389C0(text, colour, align): rendered by
/// 0x7388B0 in the window font 0x80C3CC with fg palette `colour` on a colour-keyed surface): between l = fx +
/// width(corner) − 0x29 and r = fx + 4 + client w, left-aligned at l (align 1), right-aligned at r − text w (2),
/// else centred; y = fy + ((21 − line height) >> 1) + 2; clipped to the title bar from max(l, 0) to r.
pub fn draw_title(f: &mut Frame, art: &crate::gfx::Art, fx: i32, fy: i32, cw: i32, style: i32, text: &str, colour: usize, align: i32) {
    let corner = art.sprites.get(corner(style)).map_or(68, |sp| i32::from(sp.w));
    let (l, r) = (fx + corner - 0x29, fx + cw + LEFT);
    let tw = Frame::text_width(art, text);
    let tx = match align {
        1 => l,
        2 => r - tw,
        _ => ((r - tw - l) >> 1) + l,
    };
    let lh = crate::msgbox::line_height(&art.font);
    let saved = f.clip;
    f.set_clip(l.max(0), fy, r, fy + TOP);
    let title = if art.print_ui { 0x4C } else { colour & 0xFF };
    let ink = art.ink.replace(Some(art.rgb[title]));
    f.text(art, tx, ((TOP - lh) >> 1) + 2 + fy, text);
    art.ink.set(ink);
    f.clip = saved;
}

/// `Window_draw_strip_button` 0x737990 for the strips of the person popup (4), the building window (7), the legend
/// (8) and the message log (0x52): the `WindowIcons.spr` frame and the strip slot (0 = the zone-100 button) of button
/// `p`, None for none. 4: 100..0x68 frame p − 0x46 in its own slot, 0x69..0x6D frame p − 0x48 in slot p − 5 − 100;
/// 7: 100..0x67 frame p − 0x24 in its own slot, 0x68..0x6B the same frame number in slot p − 4 − 100; 8: 100..0x66 frame
/// p − 0x1C, 0x67..0x69 the same frame number in slot p − 3 − 100; 0x52: 0x65..0x6C frame p − 0x34 in slot p − 0x65,
/// 0x6D..0x74 in slot p − 0x6D, 0x75..0x7A frame p − 0x23 in slot p − 0x71.
pub fn strip_button(strip: usize, p: u32) -> Option<(usize, i32)> {
    let p = p as i32;
    let i = p - 100;
    let (n, slot) = match strip {
        4 if i < 5 => (p - 0x45, i),
        4 if i < 10 => (p - 0x47, p - 5 - 100),
        7 if i < 4 => (p - 0x23, i),
        7 if i < 8 => (p - 0x23, p - 4 - 100),
        8 if i < 3 => (p - 0x1B, i),
        8 if i < 6 => (p - 0x1B, p - 3 - 100),
        0x52 if p - 0x65 < 8 => (p - 0x33, p - 1 - 100),
        0x52 if p - 0x65 < 0x10 => (p - 0x33, p - 9 - 100),
        0x52 if p - 0x65 < 0x16 => (p - 0x22, p - 0xD - 100),
        _ => (0, 0),
    };
    (n > 0).then_some(((n - 1) as usize, slot))
}

/// The strip button 0x736FA0 draws for the zone under the held left mouse (`+0x94`, only while the window is
/// active and the mouse is not captured): strip 4 zones 100..0x67 frame zone − 0x46, 8 zones 100..0x66 frame zone
/// − 0x1C, 0x52 zones 100..0x67 frame zone − 0x33; None for the others.
pub fn held_button(strip: usize, zone: u32) -> Option<usize> {
    let z = zone as i32;
    let n = match strip {
        4 if (100..0x68).contains(&z) => z - 0x45,
        8 if (100..0x67).contains(&z) => z - 0x1B,
        0x52 if (100..0x68).contains(&z) => z - 0x32,
        _ => 0,
    };
    (n > 0).then_some((n - 1) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The building window's first place (`Popups_add_location` 0x752BD0): frame (4, 47), client 224 x 259.
    #[test]
    fn building_window_pieces() {
        let v = pieces(4, 47, 224, 259, 2);
        assert_eq!(v[0], Piece { frame: 0x11, x: 4, y: 47, clip_right: None });
        assert_eq!(v[1], Piece { frame: 1, x: 200, y: 47, clip_right: None });
        assert_eq!(v[2], Piece { frame: 5, x: 4, y: 295, clip_right: None });
        assert_eq!(v[3], Piece { frame: 6, x: 200, y: 295, clip_right: None });
        // 259 / 32 = 8 side pairs, 224 / 32 - 2 = 5 bottom pieces, 4 top pieces
        assert_eq!(v.iter().filter(|p| p.frame == 3).count(), 8);
        assert_eq!(v.iter().filter(|p| p.frame == 7).count(), 5);
        assert_eq!(v.iter().filter(|p| p.frame == 2).count(), 4);
        assert_eq!(v.iter().find(|p| p.frame == 2).map(|p| (p.x, p.clip_right)), Some((72, Some(200))));
        assert_eq!(v.iter().filter(|p| p.frame == 4).last().map(|p| (p.x, p.y)), Some((232, 47 + 21 + 7 * 32)));
    }

    #[test]
    fn not_multiple_of_32() {
        // w = 220 (a shifted building window): 220 / 32 - 1 = 5 bottom pieces; h = 64: one side pair
        let v = pieces(0, 0, 220, 64, 0);
        assert_eq!(v[0].frame, 0x10);
        assert_eq!(v.iter().filter(|p| p.frame == 7).count(), 5);
        assert_eq!(v.iter().filter(|p| p.frame == 3).count(), 1);
    }
}
