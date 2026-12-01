// SPDX-License-Identifier: GPL-3.0-or-later
//! The Save panel's name box (run 34 AF; docs/systems/ui.md "Organiser message boxes"): choosing a slot on the Save
//! panel (`OrgOptions_save_slot` 0x703E70) opens an edit box (window type 5, `Org_list_window` 0x62A1D0 at member
//! `+0x1410` record `+0x400`: (227, 214), capacity 12, 155 wide at 800 + the organiser origin; (196, 180 − 3),
//! 220 wide at 640; text colour 0x15, no border, no fill, transparent background) into `+0x41B8`, sets its case mode
//! 2 (`EditBox` `+0x150`, 0x5FBBE0) and gives it the focus (0x5FBB70, `DAT_007B3B80`). A used slot puts the slot's
//! name in it (0x5FB5F0: space-filled, cut to the capacity, the caret after it) and copies the name to `+0x4240`
//! (Accept on, `+0x41AF` = 0); an empty slot leaves `+0x4240` free and Accept off (`+0x41AF` = 2).
//!
//! Typing (`EditBox_update` 0x5FAAF0, the key codes of 0x765370): Enter / Return drop the focus; 0x83 / 0x84 move the
//! caret (right only up to the text's length), 0x80 / 0x85 to the start / end; 8 deletes before the caret
//! (0x5FB280), 0x89 at it (0x5FB400); a character ≥ 0x20 passes `EditBox_filter_char` 0x5FB7A0 (mode 2: only
//! "a..z", space, "A..Z", "0..9" of 0x7A5960, else dropped) and is inserted at the caret unless the text is full
//! (0x5FB110: `+0x148` = `+0x120`). Backspace, Delete and every character that passed the filter send event 9 with
//! the whole space-filled buffer `+0x124` to the organiser: `Org_save_name_changed` 0x703630 (this = organiser
//! `+0x4140`) compares it with 14 spaces (0x7BD9D4) — never equal to the 12-character buffer, so Accept goes on and
//! `+0x4240` becomes a copy of the buffer, trailing spaces and all. 0x703F80 cuts trailing spaces from the name
//! when it saves ([`super::pages::trim_save_name`]).

use crate::gfx::{Art, Frame};

/// The capacity (record `+0x400` word 2 at 800 and 640).
pub(super) const CAP: usize = 12;
/// 0x7A5960: the characters of case mode 2.
const MODE2: &[u8] = b"abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The edit box `+0x41B8`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct SaveEdit {
    /// The text `+0x124` without its space fill (`+0x148` bytes).
    pub text: Vec<u8>,
    /// `+0x128`.
    pub caret: usize,
    /// `+0x110`.
    pub focus: bool,
}

/// 0x5FB7A0 in case mode 2 (a character outside 0x7A5960 becomes 0, which is not inserted).
pub(super) fn filter(c: u8) -> Option<u8> {
    MODE2.contains(&c).then_some(c)
}

impl SaveEdit {
    /// 0x62A1D0 + 0x5FBB70 (focused), with 0x5FB5F0 of a used slot's name.
    pub fn open(name: Option<&str>) -> SaveEdit {
        let text: Vec<u8> = name.map_or(Vec::new(), |n| n.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).take(CAP).collect());
        SaveEdit { caret: text.len(), text, focus: true }
    }

    /// The space-filled buffer `+0x124` (event 9's text).
    pub fn buffer(&self) -> String {
        let mut b: String = self.text.iter().map(|&c| char::from(c)).collect();
        while b.len() < CAP {
            b.push(' ');
        }
        b
    }

    /// One key code of 0x765370 (0x5FAAF0); returns event 9's text when the key sent one.
    pub fn key(&mut self, c: u32) -> Option<String> {
        if !self.focus {
            return None;
        }
        match c {
            0x0A | 0x0D => self.focus = false,
            0x83 => self.caret = self.caret.saturating_sub(1),
            0x84 => {
                if self.caret < self.text.len() && self.caret < CAP {
                    self.caret += 1;
                }
            }
            0x80 => self.caret = 0,
            0x85 => self.caret = self.text.len(),
            8 => {
                if self.caret > 0 {
                    self.caret -= 1;
                    self.text.remove(self.caret);
                }
                return Some(self.buffer());
            }
            0x89 => {
                if self.caret < self.text.len() {
                    self.text.remove(self.caret);
                }
                return Some(self.buffer());
            }
            c if (0x20..0x100).contains(&c) => {
                let ch = filter(c as u8)?;
                if self.text.len() < CAP {
                    self.text.insert(self.caret.min(self.text.len()), ch);
                    self.caret += 1;
                }
                return Some(self.buffer());
            }
            _ => {}
        }
        None
    }

    /// `EditBox_draw` 0x5FA7B0 at (x, y) (drawing coordinates): the text in colour `ink`, the 2-pixel caret while
    /// focused (blinking every 500 ms after the last key; drawn on here).
    pub fn draw(&self, f: &mut Frame, art: &Art, x: i32, y: i32, ink: u32) {
        let prev = art.ink.replace(Some(ink));
        let t: String = self.text.iter().map(|&c| char::from(c)).collect();
        f.text(art, x, y, &t);
        if self.focus {
            let before: String = self.text[..self.caret.min(self.text.len())].iter().map(|&c| char::from(c)).collect();
            let cx = x + Frame::text_width(art, &before);
            let h = crate::msgbox::line_height(&art.font);
            f.fill(cx, y, 2, h, ink);
        }
        art.ink.set(prev);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mode 2 takes letters, space and digits only; 12 characters at most; Backspace / Delete / characters send the
    /// space-filled buffer; Enter drops the focus.
    #[test]
    fn typing_a_save_name() {
        let mut e = SaveEdit::open(None);
        assert!(e.focus);
        assert_eq!(e.key(u32::from(b'M')), Some("M           ".into()));
        assert_eq!(e.key(u32::from(b'!')), None);
        assert_eq!(e.key(u32::from(b'-')), None);
        for c in b"y Game 123456" {
            e.key(u32::from(*c));
        }
        assert_eq!(e.buffer(), "My Game 1234");
        assert_eq!(e.text.len(), CAP);
        // full: a character still sends the event, nothing is inserted
        assert_eq!(e.key(u32::from(b'x')), Some("My Game 1234".into()));
        e.key(0x80);
        e.key(0x89);
        assert_eq!(e.buffer(), "y Game 1234 ");
        e.key(0x85);
        e.key(8);
        assert_eq!(e.buffer(), "y Game 123  ");
        e.key(0x0D);
        assert!(!e.focus);
        assert_eq!(e.key(u32::from(b'a')), None);
        // a used slot's name: cut to the capacity, the caret after it
        let e = SaveEdit::open(Some("Week 25 of the long game"));
        assert_eq!(e.buffer(), "Week 25 of t");
        assert_eq!(e.caret, CAP);
    }
}
