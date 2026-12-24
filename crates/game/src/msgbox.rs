// SPDX-License-Identifier: GPL-3.0-or-later
//! The game's message box (window type 0xE, ctor 0x4A5480, vtable 0x77EAF8) and the week-end box derived from it
//! (type 0x12, ctor 0x43DCE0, vtable 0x77E340): body text over a filled client and up to four buttons of
//! `Graphics\Buttons.spr`, in the `Sprites.spr` window frame of 0x736FA0 (winframe.rs).
//!
//! Layout, `MessageBox_set` 0x4A5830 (thiscall, 4 arguments: body text, title, button set, owner):
//! - button set (frames of `Buttons.spr`, left to right): 0 -> [10], 1 -> [10, 4], 3 -> [6, 8, 4], 4 -> [6, 8],
//!   5 -> [12, 4], 9000 -> [4], 9001 -> [10, 14], 9002 -> [14], 9003 -> none; `bw` = sum of the sprite widths,
//!   `gaps` = `+0x164` (8) x (n - 1);
//! - client width = the window's (rounded down to a multiple of 4 by 0x736B90), widened to
//!   `+0x158 + +0x15C + gaps + bw` (4 + 4 + …) when the buttons do not fit, and to the title width + 0x32 (title
//!   font `+0x168`);
//! - `hb` = height of frame 0 + `+0x154` (0x20) when there are buttons, else 0; the client height starts at `hb`
//!   and grows by the font's line height until `4 + lines x line` (`Text_height` 0x6A36C0, box from x 4 to
//!   w - 4, cursor y `+0x150` = 4) fits above `hb`: `h = hb + (lines + 1) x line`;
//! - buttons: one centred, `x = (w - 8 - bw) / 2 + 4`; several spread, `x0 = 4 + (w - 8 - bw) % (n - 1)`, step
//!   `(w - 8 - bw) / (n - 1)` + width; all at `y = +0x154 - +0x160 - hb + h` = h - frame 0 height - 4.
//!
//! Drawing, 0x4A5730 (slot 5): frame, then the client surface `+0x114` made by 0x4A5D80 (filled with palette
//! index `+0x148` = 0xF5, the body flowed by `Text_flow` 0x6A3380 in colour `+0x14C` = 0x4C from (4, 4)), then the
//! buttons, frame + 1 while pressed (`|0x80`). Hit test 0x4A5EE0: a pixel of button i -> zone 0x198 + i.
//!
//! The week-end box: `Window_open(0, 0x12, 0, 0, 200, 60)` (frame at the screen's top-left, client 200 wide),
//! style `+0x44` = 3 (corner frame 0x12, no close box), `WeekEndDialog_open` 0x43DDB0 sets the body
//! week-ended box with no title and button set 0 (OK); `WeekEndDialog_update` 0x43DE20 closes on the release
//! of zone 0x198 or on Enter. The glyph spacing (pen walk of 0x6A31E0 / 0x6A29A0) and the line breaks of `Text_flow`
//! 0x6A3380 are gfx.rs's (code-read, run 49 f9: not compared with a screenshot of the game).
//!
//! The message box ctor sets `+0x2C` = 1 (draggable by the title bar, base slots 12..14, windrag.rs) and every
//! derived box keeps it (week-end box, quit box, week-processing box); the front end drags the week-end box
//! ([`WEEK_END_OPEN`] gives its limits).

use crate::gfx::{Art, Frame};
use formats::spr::Sprite;

/// Client fill (`+0x148`) and text colour (`+0x14C`), palette indices of `game.pal`.
const FILL: usize = 0xF5;
const INK: usize = 0x4C;
/// Margins `+0x150` (top), `+0x158` / `+0x15C` (left / right), `+0x154` (space above the buttons), `+0x160`
/// (below them), `+0x164` (between them).
const TOP: i32 = 4;
const LEFT: i32 = 4;
const RIGHT: i32 = 4;
const ABOVE: i32 = 0x20;
const BELOW: i32 = 4;
const GAP: i32 = 8;

/// `Window_open`(x, y, w, h) of the week-end box (0x43DDB0's caller): its drag limits come from this size.
pub const WEEK_END_OPEN: (i32, i32, i32, i32) = (0, 0, 200, 60);

/// The `Buttons.spr` frames of a button set (third argument of 0x4A5830).
pub fn button_set(set: i32) -> &'static [usize] {
    match set {
        0 => &[10],
        1 => &[10, 4],
        3 => &[6, 8, 4],
        4 => &[6, 8],
        5 => &[12, 4],
        9000 => &[4],
        9001 => &[10, 14],
        9002 => &[14],
        _ => &[],
    }
}

/// Line height of a font (font ctor 0x6A2770: the largest glyph y + height, `+0x08` / `+0x28`).
pub fn line_height(font: &[Sprite]) -> i32 {
    font.iter().map(|g| i32::from(g.y) + i32::from(g.h)).max().unwrap_or(12).max(1)
}

/// Word wrap of 0x6A36C0 / 0x6A3380 (`gfx::flow`).
fn wrap(art: &Art, text: &str, width: i32) -> Vec<String> {
    crate::gfx::flow_lines(art, text, width)
}

/// A laid-out message box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgBox {
    /// Frame top-left (`+0x60/+0x64`).
    pub x: i32,
    pub y: i32,
    /// Client size (`+0x58/+0x5C`).
    pub w: i32,
    pub h: i32,
    /// Corner style `+0x44`.
    pub style: i32,
    pub lines: Vec<String>,
    /// (Buttons.spr frame, client x) per button; all at client y `button_y`.
    pub buttons: Vec<(usize, i32)>,
    pub button_y: i32,
    /// Button index held down (drawn as frame + 1).
    pub pressed: Option<usize>,
}

impl MsgBox {
    /// 0x4A5830 for a window opened at frame (x, y) with client width `w`.
    pub fn new(art: &Art, x: i32, y: i32, w: i32, style: i32, text: &str, set: i32) -> MsgBox {
        let buttons = &art.buttons;
        let frames = button_set(set);
        let width = |f: usize| buttons.get(f).map_or(0, |s| i32::from(s.w));
        let bw: i32 = frames.iter().map(|&f| width(f)).sum();
        let gaps = if frames.is_empty() { 0 } else { GAP * (frames.len() as i32 - 1) };
        // The printed buttons are smaller than the old ones. Don't let
        // them squeeze an auto-width question (e.g. Quit) into a column.
        let w = if art.print_ui && w == 0 { Self::fit_width(art, 300, text, None) } else { w };
        let mut w = w.max(0x20) & !3;
        if bw + gaps > w {
            w = LEFT + RIGHT + gaps + bw;
        }
        let hb = if frames.is_empty() { 0 } else { buttons.first().map_or(0, |s| i32::from(s.h)) + ABOVE };
        let line = line_height(&art.font);
        let lines = wrap(art, text, w - RIGHT - LEFT);
        let body = line * lines.len() as i32;
        let (h, button_y) = if art.print_ui {
            // Equal breathing room above and below the message. Reserve
            // the actual button row, not the original extra blank lines.
            let row = frames.iter().filter_map(|&fr| buttons.get(fr))
                .map(|s| i32::from(s.y) + i32::from(s.h)).max().unwrap_or(0);
            let y = body + 2 * GAP;
            (y + row + if frames.is_empty() { 0 } else { BELOW }, y)
        } else {
            let mut h = hb;
            while TOP + body > h - hb {
                h += line;
            }
            (h, ABOVE - BELOW - hb + h)
        };
        let room = w - RIGHT - LEFT - bw;
        let (mut bx, step) = if frames.len() < 2 { ((room >> 1) + LEFT, 0) } else { (LEFT + room % (frames.len() as i32 - 1), room / (frames.len() as i32 - 1)) };
        let mut placed = Vec::new();
        for &f in frames {
            placed.push((f, bx));
            bx += width(f) + step;
        }
        MsgBox { x, y, w, h, style, lines, buttons: placed, button_y, pressed: None }
    }

    /// Narrow a short printed notice without changing the wrapping limit
    /// for long messages or crowding the title's close button.
    pub fn fit_width(art: &Art, limit: i32, text: &str, title: Option<&str>) -> i32 {
        if !art.print_ui {
            return limit;
        }
        let body = text.lines().map(|l| Frame::text_width(art, l)).max().unwrap_or(0);
        let heading = title.map_or(0, |t| Frame::text_width(art, t) + 50);
        (((body + 4 * GAP).max(heading).max(96) + 3) & !3).min(limit)
    }

    /// The printed frame includes a title bar and narrow side borders.
    /// Keep the original client-based placement with the original art.
    pub fn centred(&self, art: &Art, (sw, sh): (i32, i32)) -> (i32, i32) {
        let (dw, dh) = if art.print_ui {
            (2 * crate::winframe::LEFT, crate::winframe::TOP + crate::winframe::LEFT)
        } else {
            (0, 0)
        };
        ((sw - self.w - dw) >> 1, (sh - self.h - dh) >> 1)
    }

    /// The week-end box of `WeekEndDialog_open` 0x43DDB0.
    pub fn week_end(art: &Art, text: &str) -> MsgBox {
        MsgBox::new(art, 0, 0, Self::fit_width(art, 200, text, None), 3, text, 0)
    }

    /// Client top-left on the screen (frame + left border / title height).
    pub fn client(&self) -> (i32, i32) {
        (self.x + crate::winframe::LEFT, self.y + crate::winframe::TOP)
    }

    /// 0x4A5730.
    pub fn draw(&self, f: &mut Frame, art: &Art) {
        let buttons = &art.buttons;
        let (cx, cy) = self.client();
        // `GOC_MSGBOX=1`: the laid-out box, for tools/ui_measure.py (which composes the frame, the fill and the
        // buttons from the install's art and compares them with the rendered picture)
        if std::env::var_os("GOC_MSGBOX").is_some() {
            let bs: Vec<String> = self.buttons.iter().map(|(f, bx)| format!("{f}:{bx}")).collect();
            println!("msgbox x={} y={} w={} h={} style={} button_y={} buttons={}", self.x, self.y, self.w, self.h, self.style, self.button_y, bs.join(","));
        }
        crate::winframe::draw(f, &art.rgb, &art.sprites, self.x, self.y, self.w, self.h, self.style);
        f.fill(cx, cy, self.w, self.h, art.rgb[FILL]);
        let line = line_height(&art.font);
        let ink = art.ink.replace(Some(art.rgb[INK]));
        f.set_clip(cx, cy, cx + self.w, cy + self.h);
        for (i, l) in self.lines.iter().enumerate() {
            let (x, y) = if art.print_ui {
                (((self.w - Frame::text_width(art, l)) / 2).max(LEFT), GAP)
            } else {
                (LEFT, TOP)
            };
            f.text(art, cx + x, cy + y + line * i as i32, l);
        }
        f.reset_clip();
        art.ink.set(ink);
        for (i, &(fr, bx)) in self.buttons.iter().enumerate() {
            let fr = if self.pressed == Some(i) { fr + 1 } else { fr };
            if let Some(sp) = buttons.get(fr) {
                f.sprite(&art.rgb, sp, cx + bx, cy + self.button_y);
            }
        }
    }

    /// 0x4A5EE0: the button under (x, y) (zone 0x198 + i), by the sprite's pixels.
    pub fn hit(&self, art: &Art, x: i32, y: i32) -> Option<usize> {
        let buttons = &art.buttons;
        let (cx, cy) = self.client();
        self.buttons.iter().position(|&(fr, bx)| {
            let Some(s) = buttons.get(fr) else { return false };
            let (px, py) = (x - cx - bx - i32::from(s.x), y - cy - self.button_y - i32::from(s.y));
            px >= 0 && py >= 0 && px < i32::from(s.w) && py < i32::from(s.h) && s.pixels[(py * i32::from(s.w) + px) as usize] != 0
        })
    }

    /// Frame rectangle (x, y, w, h) on the screen.
    #[cfg(test)]
    pub fn rect(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.w + 2 * crate::winframe::LEFT, self.h + crate::winframe::TOP + crate::winframe::LEFT)
    }

    /// The zone under (x, y) of 0x4A5EE0 for the cursor (cursor.rs; the box's cursor is the base 0x735F80) and the
    /// drags (windrag.rs): `Window_hit_test` 0x735820 (edges 1..8, the title bar 400 / 0x191 / 0x192 by the style),
    /// in its client (9) a button 0x198 + i; None off the box.
    pub fn zone(&self, art: &Art, x: i32, y: i32) -> Option<u32> {
        match crate::windrag::hit_test((self.x, self.y, self.w, self.h), crate::windrag::Borders::of(art), self.style, x, y) {
            0 => None,
            9 => Some(self.hit(art, x, y).map_or(9, |i| 0x198 + i as u32)),
            z => Some(z),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load() -> Option<Art> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        Art::load(&g).ok().filter(|a| a.buttons.len() > 10)
    }

    /// Button sets and their placement (0x4A5830) without art.
    #[test]
    fn button_sets() {
        assert_eq!(button_set(0), &[10]);
        assert_eq!(button_set(3), &[6, 8, 4]);
        assert!(button_set(9003).is_empty());
    }

    #[test]
    fn printed_notice_fits_the_body_and_centres_the_whole_frame() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let mut art = Art::load(&g).expect("window art");
        art.print_ui = true;
        let m = MsgBox::week_end(&art, "Test");
        assert!(m.w < 200);
        assert_eq!(m.button_y, line_height(&art.font) + 2 * GAP);
        assert_eq!(m.buttons[0].1, (m.w - i32::from(art.buttons[10].w)) / 2);
        let (_, _, w, h) = m.rect();
        for screen in [(640, 480), (800, 600)] {
            let (x, y) = m.centred(&art, screen);
            assert!((screen.0 - w - 2 * x).abs() <= 1);
            assert!((screen.1 - h - 2 * y).abs() <= 1);
        }
        assert_eq!(MsgBox::week_end(&art, &"Test ".repeat(30)).w, 200);
    }

    /// Headless render of the week-end box (Week 25.011 ends week 25): frame at the screen's top-left, client 200
    /// wide, the text in colour 0x4C on 0xF5 from (4, 4), the OK button (frame 10) centred 4 px above the client's
    /// bottom; a click on the button's pixels hits it, a click beside the box does not. Writes `week_end_box.png`
    /// to the temp dir.
    #[test]
    fn week_end_box_render() {
        let Some(art) = load() else { return };
        let b = art.buttons.clone();
        let m = MsgBox::week_end(&art, "Week 25 has ended.");
        let line = line_height(&art.font);
        assert_eq!((m.x, m.y, m.w), (0, 0, 200));
        assert_eq!(m.lines, vec!["Week 25 has ended.".to_string()]);
        let ok = &b[10];
        assert_eq!(m.h, i32::from(b[0].h) + 0x20 + 2 * line);
        assert_eq!(m.buttons, vec![(10, (200 - 8 - i32::from(ok.w)) / 2 + 4)]);
        assert_eq!(m.button_y + i32::from(b[0].h), m.h - 4);
        let mut f = Frame::new(800, 600);
        m.draw(&mut f, &art);
        let _ = std::fs::write(std::env::temp_dir().join("week_end_box.png"), platform::png::encode(&f.px, 800, 600));
        let (cx, cy) = m.client();
        let px = |x: i32, y: i32| f.px[(y * f.w + x) as usize];
        // client fill in the free corner, text pixels in the first line, nothing right of the frame
        assert_eq!(px(cx + m.w - 3, cy + 2), art.rgb[FILL]);
        let ink = (cx + 4..cx + 120).flat_map(|x| (cy + 4..cy + 4 + line).map(move |y| (x, y))).filter(|&(x, y)| px(x, y) == art.rgb[INK]).count();
        assert!(ink > 40, "text pixels: {ink}");
        let (_, _, fw, _) = m.rect();
        assert_eq!(px(fw + 3, 30), 0);
        // the OK button: a pixel of it hits button 0
        let (bx, by) = (cx + m.buttons[0].1 + i32::from(ok.x), cy + m.button_y + i32::from(ok.y));
        let (dx, dy) = (0..i32::from(ok.h)).flat_map(|y| (0..i32::from(ok.w)).map(move |x| (x, y))).find(|&(x, y)| ok.pixels[(y * i32::from(ok.w) + x) as usize] != 0).unwrap();
        assert_eq!(m.hit(&art, bx + dx, by + dy), Some(0));
        assert_eq!(m.hit(&art, 400, 300), None);
    }
}
