// SPDX-License-Identifier: GPL-3.0-or-later
//! The quit box, window type 0x11 (ctor 0x5A8C30, vtable 0x7802F8; a message box, msgbox.rs).
//!
//! `UI_open_quit_dialog` 0x738EB0 (Ctrl+Q in the street view, its close box zone 400, the organiser's quit): when
//! no type-0x11 window is open in the current layer, `Window_open(0x11, 0, 0, 0, 0)`, then 0x4A6010 centres it:
//! frame at ((screen w − client w) >> 1, (screen h − client h) >> 1) with the client size of 0x737E30, clamped by
//! 0x738FD0. Its `Open` 0x5A8D00 sets `+0x3C` = 1 and `MessageBox_set`(the quit confirmation, no title,
//! button set 4 = Yes [6] / No [8]); the corner style stays the message box's 2.
//!
//! `QuitBox_update` 0x5A8D40 (single player): Enter (scan 0x1C) held then released -> quit (game `+0x16D0` = 1,
//! 0x5D0030(10)); Esc (scan 1) closes; a left press on zone 0x198 / 0x199 shows that button pressed, its release
//! on the same zone quits (Yes) / closes (No).

use crate::gfx::{Art, Frame};
use crate::msgbox::MsgBox;

fn text() -> &'static str {
    crate::org_art::exe_text_at(0x7A_3E5C, 64).unwrap_or("")
}

/// What the box decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    None,
    Quit,
    Close,
}

pub struct QuitBox {
    pub mb: MsgBox,
    /// `+0x188`: a button press is in progress (the zone of the press).
    held: Option<usize>,
}

impl QuitBox {
    /// 0x738EB0 for a screen of `sw` x `sh`.
    pub fn open(art: &Art, sw: i32, sh: i32) -> QuitBox {
        let mut mb = MsgBox::new(art, 0, 0, 0, 2, text(), 4);
        let (x, y) = mb.centred(art, (sw, sh));
        mb.x = x.max(0);
        mb.y = y.max(0);
        QuitBox { mb, held: None }
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art) {
        self.mb.pressed = self.held;
        self.mb.draw(f, art);
    }

    /// Left press: a button press starts (the box is modal: every press goes to it).
    pub fn press(&mut self, art: &Art, x: i32, y: i32) {
        self.held = self.mb.hit(art, x, y);
    }

    /// Left release: Yes quits, No closes when the release is on the pressed button.
    pub fn release(&mut self, art: &Art, x: i32, y: i32) -> Answer {
        let held = self.held.take();
        match (held, self.mb.hit(art, x, y)) {
            (Some(0), Some(0)) => Answer::Quit,
            (Some(1), Some(1)) => Answer::Close,
            _ => Answer::None,
        }
    }

    /// Keys (virtual-key codes): Enter quits, Esc closes.
    pub fn key(&self, vk: u32) -> Answer {
        match vk {
            0x0D => Answer::Quit,
            0x1B => Answer::Close,
            _ => Answer::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Centred box with Yes / No (`quit_box.png` in the temp dir); Yes quits and No closes on their release.
    #[test]
    fn quit_box_layout_and_buttons() {
        let args = ["--game-dir".to_string(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").to_string()];
        let Some(art) = formats::GameDir::locate(&args).ok().and_then(|g| Art::load(&g).ok()).filter(|a| a.buttons.len() > 8) else { return };
        let mut q = QuitBox::open(&art, 800, 600);
        assert_eq!(q.mb.buttons.iter().map(|b| b.0).collect::<Vec<_>>(), [6, 8]);
        assert_eq!(q.mb.style, 2);
        assert_eq!((q.mb.x, q.mb.y), ((800 - q.mb.w) >> 1, (600 - q.mb.h) >> 1));
        let (cx, cy) = q.mb.client();
        let at = |i: usize| {
            let (fr, bx) = q.mb.buttons[i];
            let s = &art.buttons[fr];
            // a non-transparent pixel of the button
            let k = s.pixels.iter().position(|&p| p != 0).unwrap() as i32;
            (cx + bx + i32::from(s.x) + k % i32::from(s.w), cy + q.mb.button_y + i32::from(s.y) + k / i32::from(s.w))
        };
        let (yes, no) = (at(0), at(1));
        q.press(&art, yes.0, yes.1);
        assert_eq!(q.release(&art, no.0, no.1), Answer::None, "released off the pressed button");
        q.press(&art, no.0, no.1);
        assert_eq!(q.release(&art, no.0, no.1), Answer::Close);
        q.press(&art, yes.0, yes.1);
        let mut f = Frame::new(800, 600);
        q.draw(&mut f, &art);
        assert_eq!(q.release(&art, yes.0, yes.1), Answer::Quit);
        assert_eq!((q.key(0x0D), q.key(0x1B), q.key(0x41)), (Answer::Quit, Answer::Close, Answer::None));
        let _ = std::fs::write(std::env::temp_dir().join("quit_box.png"), platform::png::encode(&f.px, 800, 600));
    }
}
