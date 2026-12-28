// SPDX-License-Identifier: GPL-3.0-or-later
//! Tooltips (the tooltip object of 0x42B0B0..0x42B8E0, window type 0x13 ctor 0x61B5E0 shows it; texts
//! `Help\Tooltips.idx` / `Tooltips.dat` via formats::help, font `graphics\TooltipFont.spr`).
//!
//! - Request 0x42B4C0(id, pos): every hit test that finds a zone with a tooltip sets the wanted id `+0x74` and the
//!   position `+0x78/+0x7C` (the toolbar: button left x, client top + 15) and drops a wanted text. 0x42B510(text,
//!   pos) wants a text instead (id 0, a fresh copy in `+0x84`; the organiser's lieutenant tabs, 0x58EFD0).
//! - Timer 0x42B600 (each UI frame, `UI_frame` step 4): nothing new while the wanted id and text equal the shown
//!   ones (`+0x64`, `+0x88`); otherwise, while no box is up (`+0x3C`) and no wait runs (`+0x70`) and `+0x6C` has
//!   passed, a 1000 ms wait starts (`+0x68`); once `+0x68` has passed the wanted one is shown at once (so with a box
//!   up, the next zone's tooltip replaces it, or no tooltip hides it, without waiting); hiding (wanted id 0, no
//!   text) sets `+0x6C` = now + 500, so within 500 ms the next one shows without waiting. The shown id's text
//!   comes from `Tooltips.dat` (no box for id 0, an id past the index or an empty entry). The texts are compared by
//!   pointer in the original (`+0x84` is freed and reallocated by every 0x42B510); here by content.
//! - Box 0x42B0B0: width search from 0x2C (a one-word text: the text width − 10; 0x6A3C10 returns 1 + the number
//!   of spaces, 0x42B0EF) in steps of 10 until the text, flowed in that width + 10, is at most two lines high; client
//!   `+0x54` = width + 0xE, `+0x58` = text height + 4; filled with palette 0xF7 (DDBLTFX fill colour), top row
//!   0xFB, bottom row 0xD5, left column 0xD5, right column 0xFB; the text flowed from (2, 2) in colour 9
//!   (0x6A3380(text, 0, 9)). Clamped to the screen (right / bottom, then 0).
//!
//! Glyphs: the CText metrics of 0x6A31E0 / 0x6A29A0 (`Frame::ctext`: pixel width + 1, space 4, no x offset).

use crate::gfx::Frame;
use formats::spr::Sprite;

const FILL: usize = 0xF7;
const LIGHT: usize = 0xFB;
const DARK: usize = 0xD5;
const INK: usize = 9;

pub struct Tooltips {
    idx: Vec<formats::help::Entry>,
    dat: Vec<u8>,
    font: Vec<Sprite>,
    /// Only the print kit moves a slip clear of the pointer.
    pub(crate) print_pointer: Option<(i32, i32)>,
    /// `+0x74` / `+0x84` / `+0x78`: wanted id, wanted text and position (set by `request` / `request_text`).
    want: u16,
    want_text: Option<String>,
    pos: (i32, i32),
    /// `+0x64` / `+0x88`: shown id and text; `+0x5C/+0x60` the position.
    shown: u16,
    shown_text: Option<String>,
    at: (i32, i32),
    /// `+0x4C`: the text in the box (`+0x3C`, None = no box).
    boxed: Option<String>,
    /// `+0x68`, `+0x70`, `+0x6C` (ms).
    show_at: u64,
    waiting: bool,
    quiet_until: u64,
}

impl Tooltips {
    pub fn load(g: &formats::GameDir) -> Tooltips {
        let idx = g.optional_resource("Help/Tooltips.idx").and_then(|d| formats::help::parse_index(&d).ok()).unwrap_or_default();
        let dat = g.optional_resource("Help/Tooltips.dat").unwrap_or_default();
        let font = g.read_cat(formats::AssetCategory::Fonts, "Graphics/TooltipFont.spr").ok().and_then(|d| formats::spr::parse(&d).ok()).unwrap_or_default();
        Tooltips { idx, dat, font, print_pointer: None, want: 0, want_text: None, pos: (0, 0), shown: 0, shown_text: None, at: (0, 0), boxed: None, show_at: 0, waiting: false, quiet_until: 0 }
    }

    pub fn text(&self, id: u16) -> Option<String> {
        formats::help::text(&self.idx, &self.dat, usize::from(id))
            .or_else(|| crate::help_win::order_fallback(i32::from(id)).map(|(tip, _)| tip.to_owned()))
    }

    /// 0x42B4C0: the zone under the mouse wants tooltip `id` (0 none) at `pos`.
    pub fn request(&mut self, id: u16, pos: (i32, i32)) {
        self.want = id;
        self.want_text = None;
        self.pos = pos;
    }

    /// 0x42B510: the zone under the mouse wants the tooltip `text` at `pos` (id 0).
    pub fn request_text(&mut self, text: String, pos: (i32, i32)) {
        self.want = 0;
        self.want_text = Some(text);
        self.pos = pos;
    }

    /// The id shown now (0 none).
    #[cfg(test)]
    pub fn shown(&self) -> u16 {
        self.shown
    }

    /// The text in the tooltip box, if one is up.
    pub fn boxed(&self) -> Option<&str> {
        self.boxed.as_deref()
    }

    /// 0x42B600 at time `now` (ms).
    pub fn update(&mut self, now: u64) {
        let same = self.want == self.shown && self.want_text == self.shown_text;
        // wanted nothing while a shown id carries a text: hidden at once (the original's first branch; 0x42B510 sets
        // id 0, so an id and a text are not shown together and this is not reached from the requests above)
        if self.want == 0 && self.shown != 0 && self.want_text.is_none() && self.shown_text.is_some() {
            self.shown = 0;
            self.shown_text = None;
            self.boxed = None;
            self.quiet_until = now + 500;
            return;
        }
        if !same && self.boxed.is_none() && !self.waiting && self.quiet_until < now {
            self.show_at = now + 1000;
            self.waiting = true;
            return;
        }
        if now < self.show_at {
            return;
        }
        self.waiting = false;
        if same {
            return;
        }
        self.shown = self.want;
        self.shown_text = self.want_text.clone();
        if self.want == 0 {
            self.quiet_until = now + 500;
        }
        self.at = self.pos;
        self.boxed = match &self.want_text {
            Some(t) => Some(t.clone()),
            None if self.want == 0 => None,
            None => self.text(self.want).filter(|t| !t.is_empty()),
        };
    }

    fn width(&self, s: &str) -> i32 {
        Frame::ctext_width(&self.font, s)
    }

    fn line(&self) -> i32 {
        crate::msgbox::line_height(&self.font)
    }

    /// Word wrap in `width`.
    fn wrap(&self, text: &str, width: i32) -> Vec<String> {
        let mut out = Vec::new();
        for para in text.split('\n') {
            let mut cur = String::new();
            for word in para.split(' ') {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if !cur.is_empty() && self.width(&cand) > width {
                    out.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                } else {
                    cur = cand;
                }
            }
            out.push(cur);
        }
        out
    }

    /// 0x42B0B0: client width, height and the flowed lines of `text`.
    pub fn layout(&self, text: &str) -> (i32, i32, Vec<String>) {
        let line = self.line();
        let mut w = if text.contains(' ') { 0x2C } else { self.width(text) - 10 };
        loop {
            let lines = self.wrap(text, w + 10);
            let h = line * lines.len() as i32;
            if h <= 2 * line || w > 2000 {
                return (w + 0xE, h + 4, lines);
            }
            w += 10;
        }
    }

    /// The shown tooltip, if any, clamped to the screen.
    pub fn draw(&self, f: &mut Frame, rgb: &[u32; 256]) {
        if self.font.is_empty() {
            return;
        }
        let Some(text) = &self.boxed else { return };
        let (w, h, lines) = self.layout(text);
        // 0x42B0B0 already includes both margins. The slip is a different border,
        // not a second layer of padding around the measured text.
        let (x, y) = if let Some(pointer) = self.print_pointer {
            let (x, y) = print_origin(self.at, pointer, (w, h), (f.w, f.h));
            f.print_slip(rgb, x, y, w, h);
            (x, y)
        } else {
            let x = self.at.0.min(f.w - w).max(0);
            let y = self.at.1.min(f.h - h).max(0);
            f.fill(x, y, w, h, rgb[FILL]);
            f.fill(x, y, w, 1, rgb[LIGHT]);
            f.fill(x, y + h - 1, w, 1, rgb[DARK]);
            f.fill(x, y + 1, 1, h - 2, rgb[DARK]);
            f.fill(x + w - 1, y + 1, 1, h - 2, rgb[LIGHT]);
            (x, y)
        };
        let line = self.line();
        for (k, l) in lines.iter().enumerate() {
            f.ctext(&self.font, rgb[INK], x + 2, y + 2 + line * k as i32, l);
        }
    }
}

fn print_origin(at: (i32, i32), (mx, my): (i32, i32), (w, h): (i32, i32), screen: (i32, i32)) -> (i32, i32) {
    let x = at.0.clamp(0, (screen.0 - w).max(0));
    let mut y = at.1.clamp(0, (screen.1 - h).max(0));
    if (x - 24..x + w + 24).contains(&mx) && (y - 24..y + h + 24).contains(&my) {
        y = if my + 28 + h <= screen.1 { my + 28 } else { (my - 28 - h).max(0) };
    }
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_box_clears_pointer_at_each_edge() {
        for screen in [(640, 480), (800, 600)] {
            for mx in [0, screen.0 - 1] {
                for my in [0, screen.1 - 1] {
                    let (x, y) = print_origin((mx, my), (mx, my), (112, 36), screen);
                    assert!(x >= 0 && x + 112 <= screen.0 && y >= 0 && y + 36 <= screen.1);
                    assert!(my + 24 < y || my > y + 36 + 24);
                }
            }
        }
    }

    #[test]
    fn print_and_plain_tips_share_ink_positions_and_extent() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let mut t = Tooltips::load(&g);
        if t.font.is_empty() {
            return;
        }
        t.boxed = Some("A test label".into());
        t.at = (4, 60);
        let rgb = std::array::from_fn(|i| i as u32);
        let mut plain = Frame::new(200, 100);
        let mut printed = Frame::new(200, 100);
        t.draw(&mut plain, &rgb);
        t.print_pointer = Some((10, 32));
        t.draw(&mut printed, &rgb);
        let ink = |f: &Frame| f.px.iter().map(|&p| p == rgb[INK]).collect::<Vec<_>>();
        assert_eq!(ink(&plain), ink(&printed));
        let (w, h, _) = t.layout(t.boxed().unwrap());
        assert!(printed.px.iter().enumerate().all(|(i, &p)| {
            p == 0 || ((4..4+w).contains(&(i as i32 % 200)) && (60..60+h).contains(&(i as i32 / 200)))
        }));
    }

    /// Timing of 0x42B600 and the box of 0x42B0B0 for the street view's Pause button (tooltip 39 "Pause"),
    /// rendered to `tooltip_pause.png` in the temp dir.
    #[test]
    fn tooltip_timer_and_box() {
        let args = ["--game-dir".to_string(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").to_string()];
        let Ok(g) = formats::GameDir::locate(&args) else { return };
        let Ok(art) = crate::gfx::Art::load(&g) else { return };
        let mut t = Tooltips::load(&g);
        if t.font.is_empty() || t.idx.is_empty() {
            return;
        }
        assert_eq!(t.text(39).as_deref(), Some("Pause"));
        assert_eq!(t.text(48).as_deref(), Some(formats::tables::ui_text::tip(48)));
        t.request(39, (4, 60));
        t.update(10_000);
        assert_eq!(t.shown(), 0, "waits a second");
        t.update(10_999);
        assert_eq!(t.shown(), 0);
        t.update(11_001);
        assert_eq!(t.shown(), 39);
        // leaving the button hides it at once; the next button within 500 ms shows without waiting
        t.request(0, (0, 0));
        t.update(11_100);
        assert_eq!(t.shown(), 0);
        t.request(40, (28, 60));
        t.update(11_200);
        assert_eq!(t.shown(), 40);
        t.request(39, (4, 60));
        t.update(11_300);
        let (w, h, lines) = t.layout("Pause");
        assert_eq!(lines, ["Pause"]);
        assert_eq!((w, h), (t.width("Pause") + 4, t.line() + 4));
        // more than one word: the search starts at 0x2C, so the box is at most two lines and 0x2C + 0xE wide or more
        let (w2, h2, l2) = t.layout(formats::tables::ui_text::tip(48));
        assert!(w2 >= 0x2C + 0xE && h2 <= 2 * t.line() + 4 && !l2.is_empty());
        assert!(w2 <= t.width(formats::tables::ui_text::tip(48)) + 4 + 10);
        t.update(12_400);
        assert_eq!(t.shown(), 39);
        let mut f = Frame::new(200, 100);
        t.draw(&mut f, &art.rgb);
        assert_eq!(f.px[(60 * 200 + 4) as usize], art.rgb[LIGHT], "top-left pixel is the top row");
        assert_eq!(f.px[((60 + h - 1) * 200 + 10) as usize], art.rgb[DARK]);
        assert!(f.px.iter().any(|&p| p == art.rgb[INK]));
        let _ = std::fs::write(std::env::temp_dir().join("tooltip_pause.png"), platform::png::encode(&f.px, 200, 100));
    }
}
